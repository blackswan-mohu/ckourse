#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
按签发清单批量下载华尔街学堂课程（可迁移，路径全部由参数指定）。

清单格式（JSON 数组，每行一节课；master 或旧版 url 二选一）：
[
  {"cid":1335,"tid":16861,"title":"第01讲 揭开尽职调查的面纱",
   "master":"https://play.qiqiuyun.net/sdk_api/video/hls_playlist.m3u8?...."}
]

用法：
  python3 batch.py --manifest-dir ./manifests \
      --courses ./courses.json \
      --out-root "/path/华尔街学堂/尽职调查-入门到精通" \
      --work-root ./work --direct

特性：已存在且时长合格的 mp4 跳过；失败不影响其它课；可重复运行续传；
成功后删除加密分片；最后打印成功/跳过/失败汇总。
"""

import argparse
import glob
import json
import os
import re
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ILLEGAL = re.compile(r'[/\\:*?"<>|\x00-\x1f]')


def safe_name(title):
    name = ILLEGAL.sub("_", title or "").strip().rstrip(".")
    name = re.sub(r"\s+", " ", name)
    return name[:120] or "untitled"


def ffprobe_duration(path):
    r = subprocess.run(
        ["ffprobe", "-v", "error", "-show_entries", "format=duration",
         "-of", "default=noprint_wrappers=1:nokey=1", path],
        capture_output=True, text=True)
    try:
        return float(r.stdout.strip())
    except Exception:
        return None


def load_rows(manifest_path):
    data = json.load(open(manifest_path, encoding="utf-8"))
    if isinstance(data, dict) and "rows" in data:
        data = data["rows"]
    return data


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--manifest", help="单个清单 JSON（数组）")
    ap.add_argument("--manifest-dir", help="目录下所有 *.json 清单（按文件名排序）")
    ap.add_argument("--courses", help="courses.json：cid -> {folder} 映射")
    ap.add_argument("--out-root", required=True, help="课程成品根目录")
    ap.add_argument("--work-root", default=os.path.join(HERE, "work"))
    ap.add_argument("--state", default=os.path.join(HERE, "batch_state.json"))
    ap.add_argument("--workers", type=int, default=10)
    ap.add_argument("--min-duration", type=float, default=30.0)
    ap.add_argument("--direct", action="store_true")
    ap.add_argument("--only", help="只处理这些 cid，逗号分隔")
    args = ap.parse_args()

    folder_by_cid = {}
    if args.courses and os.path.exists(args.courses):
        for c in json.load(open(args.courses, encoding="utf-8")):
            folder_by_cid[int(c["cid"])] = c.get("folder") or c.get("name") or str(c["cid"])

    files = []
    if args.manifest:
        files = [args.manifest]
    elif args.manifest_dir:
        files = sorted(glob.glob(os.path.join(args.manifest_dir, "*.json")))
    else:
        print("ERROR: 需要 --manifest 或 --manifest-dir", file=sys.stderr)
        return 2

    only = {int(x) for x in args.only.split(",") if x} if args.only else None
    os.makedirs(args.out_root, exist_ok=True)
    os.makedirs(args.work_root, exist_ok=True)

    state = {}
    if os.path.exists(args.state):
        try:
            state = json.load(open(args.state, encoding="utf-8"))
        except Exception:
            state = {}

    total = done = skipped = failed = 0
    failures = []
    t0 = time.time()

    for mf in files:
        try:
            rows = load_rows(mf)
        except Exception as e:
            print(f"[manifest] 读取失败 {mf}: {e}", file=sys.stderr)
            continue
        for row in rows:
            cid = int(row["cid"]); tid = str(row["tid"])
            if only and cid not in only:
                continue
            title = row.get("title") or tid
            total += 1
            if row.get("error") or not (row.get("master") or row.get("url")):
                failed += 1
                failures.append((cid, tid, title, "no-url:" + str(row.get("error"))))
                print(f"[FAIL-MINT] {cid}/{tid} {title}: {row.get('error')}", flush=True)
                continue

            folder = folder_by_cid.get(cid, str(cid))
            out_dir = os.path.join(args.out_root, folder, "视频")
            os.makedirs(out_dir, exist_ok=True)
            out_mp4 = os.path.join(out_dir, safe_name(title) + ".mp4")

            dur = ffprobe_duration(out_mp4) if os.path.exists(out_mp4) else None
            if dur and dur >= args.min_duration:
                skipped += 1
                state[f"{cid}/{tid}"] = {"status": "skip", "duration": dur}
                print(f"[SKIP] {cid}/{tid} {title} ({dur:.0f}s)", flush=True)
                continue

            workdir = os.path.join(args.work_root, f"{cid}_{tid}")
            os.makedirs(workdir, exist_ok=True)
            cmd = [sys.executable, "-u", os.path.join(HERE, "download.py"),
                   "--workdir", workdir, "--out", out_mp4,
                   "--workers", str(args.workers)]
            if args.direct:
                cmd.append("--direct")
            # 已解析过变体清单则直接复用（签名一次性 / 过期时仍可续传分片）
            local_variant = os.path.join(workdir, "variant.m3u8")
            if os.path.exists(local_variant):
                cmd += ["--m3u8", local_variant]
            elif row.get("master"):
                cmd += ["--master", row["master"]]
            else:
                cmd += ["--variant-url", row["url"]]

            print(f"\n=== [{total}] {cid}/{tid} {title} ===", flush=True)
            r = subprocess.run(cmd)
            dur = ffprobe_duration(out_mp4) if os.path.exists(out_mp4) else None
            if r.returncode == 0 and dur and dur >= args.min_duration:
                done += 1
                state[f"{cid}/{tid}"] = {"status": "ok", "duration": dur,
                                         "path": out_mp4}
                print(f"[OK] {cid}/{tid} {dur:.1f}s -> {out_mp4}", flush=True)
            else:
                failed += 1
                failures.append((cid, tid, title, f"exit={r.returncode} dur={dur}"))
                state[f"{cid}/{tid}"] = {"status": "fail", "exit": r.returncode}
                print(f"[FAIL] {cid}/{tid} exit={r.returncode} dur={dur}", flush=True)
            json.dump(state, open(args.state, "w", encoding="utf-8"),
                      ensure_ascii=False, indent=2)

    print("\n========== BATCH SUMMARY ==========")
    print(f"total={total} downloaded={done} skipped={skipped} "
          f"failed={failed} elapsed={time.time()-t0:.0f}s")
    for f in failures:
        print("FAIL", f)
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
