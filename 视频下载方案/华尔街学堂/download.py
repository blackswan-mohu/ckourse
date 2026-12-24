#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
华尔街学堂 / 气球云 单课时 HLS 下载、解密、合并工具（可迁移，仅依赖标准库 + curl + ffmpeg）。

输入三选一：
  --master URL     浏览器签发脚本得到的 hls_playlist.m3u8 主控地址（推荐）
  --variant URL    已选定清晰度的 hls_stream/<level>.m3u8 地址
  --m3u8 FILE      已保存到本地的变体清单

流程：
  master -> 选最高带宽清晰度 -> 变体清单
  -> 解析每个分片前的 EXT-X-KEY(独立 IV) 与 clef URI
  -> 并发下载加密分片（断点续传，已下载且 16 字节对齐的分片跳过）
  -> clef 响应经 clef.derive_key 还原 16 字节密钥
  -> 生成本地解密清单 -> ffmpeg AES-128 解密并流复制为 mp4 -> ffprobe 校验时长

示例：
  python3 download.py --master "$MASTER_URL" --workdir ./work/16862 --out "./第02讲.mp4"
  python3 download.py --m3u8 variant.m3u8 --clef clef.bin --workdir ./w --out out.mp4
"""

import argparse
import concurrent.futures as cf
import os
import re
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from clef import derive_key, version_from_clef_url  # noqa: E402

KEY_RE = re.compile(r'#EXT-X-KEY:METHOD=AES-128,URI="([^"]+)"(?:,IV=(0x[0-9a-fA-F]+))?')
STREAM_RE = re.compile(
    r'#EXT-X-STREAM-INF[^\n]*?BANDWIDTH=(\d+)[^\n]*\n([^\n]+)', re.IGNORECASE
)
DEFAULT_UA = ("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) "
              "AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0 Safari/537.36")


def curl(url, out_path=None, retries=3, timeout=300, referer=None,
         ua=DEFAULT_UA, direct=False):
    """下载到文件；out_path 为 None 时返回文本。返回 (ok, data_or_err)。"""
    cmd = ["curl", "-sS", "--fail", "--max-time", str(timeout), "-A", ua]
    if direct:
        cmd += ["--noproxy", "*"]
    if referer:
        cmd += ["-e", referer]
    if out_path:
        cmd += [url, "-o", out_path]
    else:
        cmd += [url]
    r = subprocess.run(cmd, capture_output=True, text=True)
    if r.returncode != 0:
        return False, (r.stderr or "curl failed").strip()[:300]
    if out_path:
        if os.path.exists(out_path) and os.path.getsize(out_path) > 0:
            return True, "ok"
        return False, "empty file"
    return True, r.stdout


def fetch_text(url, referer, direct):
    ok, data = curl(url, retries=3, timeout=120, referer=referer, direct=direct)
    return data if ok else None


def choose_variant(master_text, level="best"):
    """从 master 清单选变体 URL。level: best|shd|hd|sd。"""
    streams = [(int(bw), u.strip()) for bw, u in STREAM_RE.findall(master_text)]
    if not streams:
        return None
    if level == "best":
        return sorted(streams, key=lambda x: x[0], reverse=True)[0][1]
    for _bw, u in streams:
        if f"/{level}." in u or u.rstrip("/").endswith(f"/{level}.m3u8"):
            return u
    # 退化为按带宽排序后取最接近要求的档
    return sorted(streams, key=lambda x: x[0], reverse=True)[0][1]


def resolve_url(base, maybe_relative):
    if maybe_relative.startswith("http"):
        return maybe_relative
    # 简单处理相对路径（气球云实际都是绝对地址，这里仅兜底）
    m = re.match(r"(https?://[^/]+)", base)
    return m.group(1) + maybe_relative if m else maybe_relative


def parse_variant(text):
    """返回 [(iv_hex_or_None, url)] 与首个 clef URI。"""
    segments, cur_iv, clef_uri = [], None, None
    for raw in text.splitlines():
        line = raw.strip()
        if not line:
            continue
        if line.startswith("#EXT-X-KEY"):
            m = KEY_RE.search(line)
            if m:
                if clef_uri is None:
                    clef_uri = m.group(1)
                cur_iv = m.group(2)[2:] if m.group(2) else None
        elif line.startswith("http") or (line and not line.startswith("#")):
            segments.append((cur_iv, line))
    return segments, clef_uri


def download_segment(url, out_path, referer, direct, retries=4):
    if os.path.exists(out_path) and os.path.getsize(out_path) > 0:
        if os.path.getsize(out_path) % 16 == 0:
            return True, "cached"
    tmp = out_path + ".part"
    last = ""
    for attempt in range(retries):
        ok, info = curl(url, tmp, retries=1, timeout=300,
                        referer=referer, direct=direct)
        if ok:
            sz = os.path.getsize(tmp)
            if sz > 0 and sz % 16 == 0:
                os.replace(tmp, out_path)
                return True, "ok"
            last = f"size not block-aligned: {sz}"
        else:
            last = info
        time.sleep(1.2 * (attempt + 1))
    return False, last


def ffprobe_duration(path):
    r = subprocess.run(
        ["ffprobe", "-v", "error", "-show_entries", "format=duration",
         "-of", "default=noprint_wrappers=1:nokey=1", path],
        capture_output=True, text=True)
    try:
        return float(r.stdout.strip())
    except Exception:
        return None


def build_local_playlist(segments, playlist_path, key_name="key.bin"):
    lines = ["#EXTM3U", "#EXT-X-VERSION:3", "#EXT-X-TARGETDURATION:20",
             "#EXT-X-MEDIA-SEQUENCE:0"]
    for i, (iv, _url) in enumerate(segments):
        if iv:
            lines.append(f'#EXT-X-KEY:METHOD=AES-128,URI="{key_name}",IV=0x{iv}')
        else:
            lines.append(f'#EXT-X-KEY:METHOD=AES-128,URI="{key_name}"')
        lines.append("#EXTINF:10.0,")
        lines.append(f"seg/seg_{i:05d}.ts")
    lines.append("#EXT-X-ENDLIST")
    with open(playlist_path, "w", encoding="utf-8") as f:
        f.write("\n".join(lines) + "\n")


def main():
    ap = argparse.ArgumentParser(description="气球云 ehls 下载解密合并")
    ap.add_argument("--master", help="hls_playlist.m3u8 主控 URL")
    ap.add_argument("--variant-url", help="hls_stream/<level>.m3u8 变体 URL")
    ap.add_argument("--m3u8", help="本地变体清单路径")
    ap.add_argument("--clef", help="本地 clef 原始响应文件(21 字节)")
    ap.add_argument("--key-hex", help="直接给已还原 key 的 hex")
    ap.add_argument("--version", type=int, help="clef 版本；默认从 clef URI JWT 解析")
    ap.add_argument("--level", default="best", choices=["best", "shd", "hd", "sd"])
    ap.add_argument("--workdir", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--workers", type=int, default=10)
    ap.add_argument("--referer", default="https://wallstreets.cn/")
    ap.add_argument("--direct", action="store_true",
                    help="curl 直连(加 --noproxy *)；本机有代理导致失败时使用")
    ap.add_argument("--keep-ts", action="store_true")
    args = ap.parse_args()

    os.makedirs(args.workdir, exist_ok=True)
    seg_dir = os.path.join(args.workdir, "seg")
    os.makedirs(seg_dir, exist_ok=True)
    out_abs = os.path.abspath(args.out)
    os.makedirs(os.path.dirname(out_abs), exist_ok=True)

    # 1) 得到变体清单文本
    variant_path = os.path.join(args.workdir, "variant.m3u8")
    if args.master:
        master = fetch_text(args.master, args.referer, args.direct)
        if master is None:
            print("ERROR: 拉取 master 失败（token 可能过期或已被消费，请重新签发）",
                  file=sys.stderr)
            return 5
        variant_url = choose_variant(master, args.level)
        if not variant_url:
            print("ERROR: master 中没有解析到清晰度", file=sys.stderr)
            return 2
        variant_url = resolve_url(args.master, variant_url)
        print(f"[master] 选择清晰度: {variant_url.split('/')[-1].split('?')[0]}")
        args.variant_url = variant_url

    if args.variant_url:
        text = fetch_text(args.variant_url, args.referer, args.direct)
        if text is None:
            print("ERROR: 拉取变体清单失败（签名可能过期/一次性）", file=sys.stderr)
            return 5
        with open(variant_path, "w", encoding="utf-8") as f:
            f.write(text)
        args.m3u8 = variant_path

    if not args.m3u8 or not os.path.exists(args.m3u8):
        print("ERROR: 需要 --master / --variant-url / --m3u8 之一", file=sys.stderr)
        return 2

    text = open(args.m3u8, encoding="utf-8").read()
    segments, clef_uri = parse_variant(text)
    if not segments:
        print("ERROR: 清单里没有分片", file=sys.stderr)
        return 2
    print(f"[parse] {len(segments)} segments")

    # 2) 还原密钥
    if args.key_hex:
        key = bytes.fromhex(args.key_hex)
        version = args.version or 0
    else:
        clef_path = args.clef or os.path.join(args.workdir, "clef.bin")
        if not os.path.exists(clef_path):
            if not clef_uri:
                print("ERROR: 清单无 clef URI 且未提供 --clef", file=sys.stderr)
                return 2
            ok, info = curl(clef_uri, clef_path, retries=3, timeout=120,
                            referer=args.referer, direct=args.direct)
            if not ok:
                print(f"ERROR: 拉取 clef 失败: {info}", file=sys.stderr)
                return 6
        clef = open(clef_path, "rb").read()
        version = args.version
        if version is None:
            version = version_from_clef_url(clef_uri) if clef_uri else 6
        key = derive_key(clef, version)
    if len(key) != 16:
        print(f"ERROR: key 长度异常 {len(key)}", file=sys.stderr)
        return 2
    with open(os.path.join(args.workdir, "key.bin"), "wb") as f:
        f.write(key)
    print(f"[key] version={version} key={key.hex()}")

    # 3) 并发下载分片
    t0, failures, done = time.time(), [], 0
    with cf.ThreadPoolExecutor(max_workers=args.workers) as ex:
        futs = {}
        for i, (_iv, url) in enumerate(segments):
            out = os.path.join(seg_dir, f"seg_{i:05d}.ts")
            futs[ex.submit(download_segment, url, out, args.referer, args.direct)] = i
        for fut in cf.as_completed(futs):
            i = futs[fut]
            ok, info = fut.result()
            done += 1
            if not ok:
                failures.append((i, info))
            if done % 25 == 0 or done == len(segments):
                print(f"[download] {done}/{len(segments)} fail={len(failures)} "
                      f"elapsed={time.time()-t0:.0f}s")
    if failures:
        print(f"[download] {len(failures)} 片失败，前 5 个: {failures[:5]}",
              file=sys.stderr)
        print("可直接重跑本命令，已完成分片会复用。", file=sys.stderr)
        return 3

    # 4) 本地解密清单 + ffmpeg 解密封装
    local_pl = os.path.join(args.workdir, "local.m3u8")
    build_local_playlist(segments, local_pl)
    cmd = ["ffmpeg", "-y", "-v", "error", "-allowed_extensions", "ALL",
           "-protocol_whitelist", "file,crypto,data", "-i", local_pl,
           "-c", "copy", "-bsf:a", "aac_adtstoasc", out_abs]
    print("[ffmpeg] decrypt + remux ...")
    r = subprocess.run(cmd, capture_output=True, text=True)
    if r.returncode != 0:
        cmd2 = ["ffmpeg", "-y", "-v", "error", "-allowed_extensions", "ALL",
                "-protocol_whitelist", "file,crypto,data", "-i", local_pl,
                "-c", "copy", out_abs]
        r = subprocess.run(cmd2, capture_output=True, text=True)
        if r.returncode != 0:
            print(r.stderr[-3000:], file=sys.stderr)
            return 4

    dur = ffprobe_duration(out_abs)
    print(f"[done] {out_abs} duration={dur:.1f}s" if dur else f"[done] {out_abs}")
    if not args.keep_ts:
        # 分片体积大，合并成功后删除；保留 variant/key/local 清单便于排查
        subprocess.run(["rm", "-rf", seg_dir])
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
