#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Ckourse 学习数据跨终端同步内核（仅标准库，可在 macOS / Linux 直接运行）。

设计目标：
  - 不依赖本机绝对路径或数据库自增 ID，改用稳定的 lesson_key；
  - 进度导出为仓库内 learning/progress.json（小文本，可 Git 同步）；
  - 在另一台机器导入并“智能合并”，不会用旧进度覆盖新进度；
  - 同时生成 subtitles/index.json，把每个字幕文件映射到同一个 lesson_key，
    换机器后只要视频就位、课程导入，就能按 key 重新挂上字幕。

lesson_key 规则（与机器/目录无关，只看源文件）：
  yt:<YouTubeID>                 文件名含 [11位ID]，方方土等，最稳
  file:<上级目录规范名>/<文件规范名>  无外部 ID 时的兜底（Tia 等）
  ws:<cid>:<tid>                华尔街学堂（由 source-map 提供，预留）

常用命令：
  python3 scripts/learning_sync.py export
  python3 scripts/learning_sync.py index
  python3 scripts/learning_sync.py import --in learning/progress.json --mode merge
  python3 scripts/learning_sync.py roundtrip --db /tmp/copy.db   # 自检用
"""
from __future__ import annotations

import argparse
import datetime as dt
import hashlib
import json
import os
import re
import shutil
import sqlite3
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(HERE)
WORKSPACE = os.path.dirname(REPO)

YT_RE = re.compile(r"\[([A-Za-z0-9_-]{11})\]")
KEEP_RE = re.compile(r"[^\u4e00-\u9fffA-Za-z0-9]")

FORMAT = "ckourse-learning"
VERSION = 2


# ---------------------------------------------------------------- identity

def norm(text: str) -> str:
    """归一化标题/路径片段：只保留中日韩文字与字母数字，小写。"""
    return KEEP_RE.sub("", (text or "").lower())


def lesson_key(video_path: str, title: str = "", source_map: dict | None = None) -> str:
    """从视频路径推导跨机器稳定键。source_map 可覆盖（如 ws cid/tid）。"""
    base = os.path.basename(video_path or "")
    m = YT_RE.search(base)
    if m:
        return "yt:" + m.group(1)
    # 显式来源映射（华尔街 cid/tid 等），key 形如 ws:1335:16861
    if source_map:
        hit = source_map.get(video_path) or source_map.get(base)
        if hit:
            return hit
    stem = os.path.splitext(base)[0]
    parent = os.path.basename(os.path.dirname(video_path or ""))
    if stem:
        return "file:" + norm(parent) + "/" + norm(stem)
    return "title:" + norm(title)


def resource_key(video_path: str) -> str:
    """Video-resource identity (YouTube id or path signature); see Rust resource_key_for."""
    return lesson_key(video_path, "", None)


def course_key(folder_path: str, title: str = "") -> str:
    base = os.path.basename((folder_path or "").rstrip("/"))
    return "course:" + (norm(base) or norm(title))


def sha256_file(path: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


# ---------------------------------------------------------------- db

def default_db_candidates():
    env = os.environ.get("CKOURSE_DB")
    cands = []
    if env:
        cands.append(env)
    cands += [
        os.path.join(WORKSPACE, "Ckourse数据", "ckourse.db"),
        os.path.join(REPO, "..", "Ckourse数据", "ckourse.db"),
        os.path.expanduser("~/Library/Application Support/com.ckourse.app/ckourse.db"),
        os.path.expanduser("~/Library/Application Support/ckourse/ckourse.db"),
    ]
    return [os.path.abspath(c) for c in cands]


def resolve_db(explicit: str | None) -> str:
    if explicit:
        if not os.path.exists(explicit):
            raise SystemExit(f"找不到数据库：{explicit}")
        return explicit
    for c in default_db_candidates():
        if os.path.exists(c):
            return c
    raise SystemExit("未找到 ckourse.db，请用 --db 指定，或设置 CKOURSE_DB。")


def connect(db_path: str) -> sqlite3.Connection:
    conn = sqlite3.connect(db_path, timeout=15)
    conn.row_factory = sqlite3.Row
    conn.execute("PRAGMA busy_timeout=8000")
    return conn


def load_source_map() -> dict:
    p = os.path.join(REPO, "learning", "source-map.json")
    if os.path.exists(p):
        try:
            return json.load(open(p, encoding="utf-8"))
        except Exception:
            return {}
    return {}


def fetch_lessons(conn, source_map):
    rows = conn.execute(
        """
        SELECT l.id, l.title, l.video_path, l.duration, l.completed,
               l.last_position, l.is_last_watched, l.section_id,
               l.lesson_key AS db_lesson_key, l.resource_key AS db_resource_key,
               s.course_id, c.title AS course_title, c.folder_path, c.author,
               c.course_key AS db_course_key
        FROM lessons l
        JOIN sections s ON s.id = l.section_id
        JOIN courses c ON c.id = s.course_id
        ORDER BY l.id
        """
    ).fetchall()
    out = []
    for r in rows:
        d = dict(r)
        # Prefer the stable config identity written by the app migration/upsert;
        # fall back to deriving one for older databases.
        d["lessonKey"] = d.get("db_lesson_key") or lesson_key(d["video_path"], d["title"], source_map)
        d["resourceKey"] = d.get("db_resource_key") or resource_key(d["video_path"])
        d["courseKey"] = d.get("db_course_key") or course_key(d["folder_path"], d["course_title"])
        out.append(d)
    return out


# ---------------------------------------------------------------- export

def build_payload(conn, device: str | None = None) -> dict:
    source_map = load_source_map()
    lessons = fetch_lessons(conn, source_map)

    fav_ids = {r["lesson_id"] for r in conn.execute("SELECT lesson_id FROM favorites")}
    bookmark_course_ids = {r["course_id"] for r in conn.execute("SELECT course_id FROM bookmarks")}

    lesson_by_id = {l["id"]: l for l in lessons}
    course_keys = {}
    for l in lessons:
        course_keys[l["course_id"]] = l["courseKey"]

    # v2: one record per course-lesson. Progress is independent of the video
    # resource, so the same video bound into several series keeps separate
    # progress per course lesson.
    lesson_out = []
    for l in lessons:
        lesson_out.append({
            "lessonKey": l["lessonKey"],
            "key": l["lessonKey"],  # back-compat alias for older importers
            "resourceKey": l["resourceKey"],
            "courseKey": l["courseKey"],
            "courseTitle": l["course_title"],
            "title": l["title"],
            "durationMin": l["duration"] or 0,
            "completed": bool(l["completed"]),
            "positionSec": round(float(l["last_position"] or 0.0), 2),
            "favorite": l["id"] in fav_ids,
            "lastWatched": bool(l["is_last_watched"]),
        })

    notes = []
    for n in conn.execute(
        "SELECT course_id, lesson_id, lesson_title, content, created_at, updated_at FROM notes ORDER BY id"
    ):
        l = lesson_by_id.get(n["lesson_id"])
        notes.append({
            "lessonKey": l["lessonKey"] if l else "title:" + norm(n["lesson_title"]),
            "key": l["lessonKey"] if l else "title:" + norm(n["lesson_title"]),
            "resourceKey": l["resourceKey"] if l else None,
            "courseKey": course_keys.get(n["course_id"], ""),
            "lessonTitle": n["lesson_title"],
            "content": n["content"],
            "createdAt": n["created_at"],
            "updatedAt": n["updated_at"],
        })

    activity = [r["date"] for r in conn.execute("SELECT date FROM activity_log ORDER BY date")]

    return {
        "format": FORMAT,
        "version": VERSION,
        "exportedAt": dt.datetime.now().isoformat(timespec="seconds"),
        "device": device or os.uname().nodename if hasattr(os, "uname") else "device",
        "lessons": lesson_out,
        "courseBookmarks": sorted({course_keys[cid] for cid in bookmark_course_ids if cid in course_keys}),
        "notes": notes,
        "activity": activity,
    }


def cmd_export(args):
    db = resolve_db(args.db)
    conn = connect(db)
    payload = build_payload(conn, args.device)
    conn.close()
    out = args.out or os.path.join(REPO, "learning", "progress.json")
    os.makedirs(os.path.dirname(out), exist_ok=True)
    with open(out, "w", encoding="utf-8") as f:
        json.dump(payload, f, ensure_ascii=False, indent=2)
    print(f"[export] {len(payload['lessons'])} lessons, {len(payload['notes'])} notes, "
          f"{len(payload['activity'])} active days -> {out}")
    print("[export] 含进度的课时：",
          sum(1 for l in payload["lessons"] if l["completed"] or l["positionSec"] > 1))


# ---------------------------------------------------------------- import / merge

def build_local_index(lessons):
    by_identity = {}
    by_title = {}
    for l in lessons:
        for k in (l.get("lessonKey"), l.get("resourceKey"), l.get("key")):
            if k:
                by_identity.setdefault(k, []).append(l)
        by_title.setdefault(norm(l["title"]), []).append(l)
    return by_identity, by_title


def match_lessons(remote, by_identity, by_title):
    """Return all local lesson rows matching a remote record.

    Priority: v2 lessonKey (course config identity) -> resourceKey/legacy key
    (video identity) -> normalized title (+duration).
    """
    candidates_keys = [remote.get("lessonKey"), remote.get("key"), remote.get("resourceKey")]
    seen = set()
    for k in candidates_keys:
        if k and k in by_identity:
            rows = by_identity[k]
            # De-duplicate rows reached via multiple keys.
            uniq = []
            for r in rows:
                if r["id"] not in seen:
                    seen.add(r["id"])
                    uniq.append(r)
            if uniq:
                return uniq, "key"
    t = norm(remote.get("title", ""))
    cands = by_title.get(t, [])
    dur = int(remote.get("durationMin") or 0)
    if dur:
        near = [c for c in cands if abs(int(c["duration"] or 0) - dur) <= 2]
        if near:
            return near, "title+duration"
    if cands:
        return cands, "title"
    return [], None


def match_lesson(remote, by_key, by_title):
    rows, how = match_lessons(remote, by_key, by_title)
    return (rows[0] if rows else None), how


def cmd_import(args):
    db = resolve_db(args.db)
    payload = json.load(open(args.input, encoding="utf-8"))
    if payload.get("format") != FORMAT:
        raise SystemExit(f"不是 {FORMAT} 进度包：{args.input}")
    conn = connect(db)
    conn.execute("PRAGMA foreign_keys=ON")
    source_map = load_source_map()
    lessons = fetch_lessons(conn, source_map)
    by_key, by_title = build_local_index(lessons)

    mode = args.mode  # merge | replace
    matched, unmatched = 0, []
    row_updates = comp_updates = fav_added = 0
    now = dt.datetime.now().strftime("%Y-%m-%dT%H:%M:%S")

    for r in payload.get("lessons", []):
        locals_, how = match_lessons(r, by_key, by_title)
        if not locals_:
            unmatched.append((r.get("key"), r.get("title")))
            continue
        matched += 1
        r_completed = 1 if r.get("completed") else 0
        r_pos = float(r.get("positionSec") or 0.0)
        for local in locals_:
            lid = local["id"]
            if mode == "replace":
                new_comp, new_pos = r_completed, r_pos
            else:
                new_comp = 1 if (local["completed"] or r_completed) else 0
                # 取更远的观看位置，避免旧设备回退进度
                new_pos = max(float(local["last_position"] or 0.0), r_pos)
            if new_comp != int(local["completed"]) or abs(new_pos - float(local["last_position"] or 0)) > 0.5:
                conn.execute(
                    "UPDATE lessons SET completed=?, last_position=? WHERE id=?",
                    (new_comp, new_pos, lid),
                )
                if new_comp != int(local["completed"]):
                    comp_updates += 1
                row_updates += 1
            if r.get("favorite"):
                cur = conn.execute("SELECT 1 FROM favorites WHERE lesson_id=?", (lid,)).fetchone()
                if not cur:
                    conn.execute("INSERT INTO favorites (lesson_id, created_at) VALUES (?,?)", (lid, now))
                    fav_added += 1

    # 课程收藏（bookmarks）
    course_by_key = {course_key(c["folder_path"], c["course_title"]): c["id"]
                     for c in conn.execute(
                         "SELECT id, title AS course_title, folder_path FROM courses").fetchall()}
    bm_added = 0
    for ck in payload.get("courseBookmarks", []):
        cid = course_by_key.get(ck)
        if not cid:
            continue
        if not conn.execute("SELECT 1 FROM bookmarks WHERE course_id=?", (cid,)).fetchone():
            conn.execute("INSERT INTO bookmarks (course_id, created_at) VALUES (?,?)", (cid, now))
            bm_added += 1

    # 笔记（按 课时+内容+时间 去重）
    note_added = 0
    for n in payload.get("notes", []):
        local, _ = match_lesson({"key": n.get("key"), "title": n.get("lessonTitle", "")},
                                by_key, by_title)
        if not local:
            continue
        exists = conn.execute(
            "SELECT 1 FROM notes WHERE lesson_id=? AND content=? AND created_at=?",
            (local["id"], n["content"], n.get("createdAt", "")),
        ).fetchone()
        if exists:
            continue
        conn.execute(
            "INSERT INTO notes (course_id, lesson_id, lesson_title, content, created_at, updated_at) "
            "VALUES (?,?,?,?,?,?)",
            (local["course_id"], local["id"], n.get("lessonTitle") or local["title"],
             n["content"], n.get("createdAt") or now, n.get("updatedAt") or now),
        )
        note_added += 1

    # 活跃日并集
    act_added = 0
    for d in payload.get("activity", []):
        cur = conn.execute("INSERT OR IGNORE INTO activity_log (date) VALUES (?)", (d,))
        act_added += cur.rowcount

    conn.commit()
    conn.close()
    print(f"[import:{mode}] 匹配视频 {matched}/{len(payload.get('lessons', []))} 个，"
          f"回写课时行 {row_updates}（完成态 {comp_updates}），收藏 +{fav_added}，"
          f"课程收藏 +{bm_added}，笔记 +{note_added}，活跃日 +{act_added}")
    if unmatched:
        print(f"[import] {len(unmatched)} 节课在本机未匹配（可能视频尚未就位）：")
        for k, t in unmatched[:20]:
            print("   -", k, t)
        if len(unmatched) > 20:
            print("   …")


# ---------------------------------------------------------------- subtitle index

def cmd_index(args):
    db = None
    try:
        db = resolve_db(args.db)
    except SystemExit:
        db = None
    conn = connect(db) if db else None
    source_map = load_source_map()

    # 现有 DB 里的字幕关联：subtitle 绝对路径 -> lesson key
    path_to_key = {}
    if conn is not None:
        for r in conn.execute(
            """
            SELECT sub.path AS sub_path, l.video_path, l.title
            FROM subtitles sub JOIN lessons l ON l.id = sub.lesson_id
            """
        ):
            path_to_key[os.path.abspath(r["sub_path"])] = lesson_key(
                r["video_path"], r["title"], source_map)

    sub_root = os.path.join(REPO, "subtitles")
    entries = []
    for dirpath, _dirs, files in os.walk(sub_root):
        for fn in files:
            if not fn.lower().endswith((".srt", ".vtt")):
                continue
            full = os.path.join(dirpath, fn)
            rel = os.path.relpath(full, REPO).replace(os.sep, "/")
            key = path_to_key.get(os.path.abspath(full))
            if not key:
                # 兜底：用文件名里的 YouTube ID；否则用字幕自身相对路径
                m = YT_RE.search(fn)
                key = ("yt:" + m.group(1)) if m else ("sub:" + norm(rel))
            entries.append({
                "key": key,
                "path": rel,
                "title": os.path.splitext(fn)[0],
                "lang": "zh-CN",
                "size": os.path.getsize(full),
                "sha256": sha256_file(full),
            })
    entries.sort(key=lambda e: e["path"])
    out = args.out or os.path.join(sub_root, "index.json")
    with open(out, "w", encoding="utf-8") as f:
        json.dump({"format": "ckourse-subtitle-index", "version": 1,
                   "generatedAt": dt.datetime.now().isoformat(timespec="seconds"),
                   "count": len(entries), "subtitles": entries},
                  f, ensure_ascii=False, indent=2)
    if conn:
        conn.close()
    yt = sum(1 for e in entries if e["key"].startswith("yt:"))
    print(f"[index] {len(entries)} 字幕 -> {out}（其中 yt 稳定键 {yt}）")


# ---------------------------------------------------------------- link subtitles

def cmd_link_subs(args):
    """按 lesson_key 把仓库 subtitles/index.json 里的字幕挂到本机课时。

    换机/换目录后，数据库里的绝对字幕路径会失效；本命令用稳定 key 重新解析到
    本机仓库中的真实文件，并写入/校正 subtitles 表，当前安装版 App 即可直接使用。
    """
    db = resolve_db(args.db)
    index_path = args.index or os.path.join(REPO, "subtitles", "index.json")
    sub_root = os.path.abspath(args.sub_root or REPO)
    idx = json.load(open(index_path, encoding="utf-8"))
    key_to_rel = {e["key"]: e["path"] for e in idx.get("subtitles", [])}

    conn = connect(db)
    source_map = load_source_map()
    lessons = fetch_lessons(conn, source_map)

    inserted = updated = missing_file = no_key = 0
    for l in lessons:
        # Index keys are resource identities (yt:ID / file:sig); fall back to
        # the course-scoped lesson key for completeness.
        rel = (
            key_to_rel.get(l.get("resourceKey"))
            or key_to_rel.get(l.get("lessonKey"))
            or key_to_rel.get(l.get("key"))
        )
        if not rel:
            no_key += 1
            continue
        abs_sub = os.path.join(sub_root, rel)
        if not os.path.exists(abs_sub):
            missing_file += 1
            continue
        abs_sub = os.path.abspath(abs_sub)
        row = conn.execute(
            "SELECT id, path FROM subtitles WHERE lesson_id=? ORDER BY id LIMIT 1",
            (l["id"],),
        ).fetchone()
        if row is None:
            if not args.dry_run:
                conn.execute(
                    "INSERT INTO subtitles (lesson_id, path, language, is_positional_match) "
                    "VALUES (?,?,?,1)",
                    (l["id"], abs_sub, "zh-CN"),
                )
            inserted += 1
        elif os.path.abspath(row["path"]) != abs_sub:
            if not args.dry_run:
                conn.execute("UPDATE subtitles SET path=? WHERE id=?", (abs_sub, row["id"]))
            updated += 1
    if not args.dry_run:
        conn.commit()
    conn.close()
    tag = "[dry-run] " if args.dry_run else ""
    print(f"[link-subs]{tag} 新增关联 {inserted}，校正路径 {updated}，"
          f"索引无对应 {no_key}，文件缺失 {missing_file}")
    if args.dry_run:
        print("（预演未写库；去掉 --dry-run 正式执行）")


# ---------------------------------------------------------------- roundtrip self-test

def cmd_roundtrip(args):
    src = resolve_db(args.db)
    tmp = args.db_copy or "/tmp/ckourse_sync_selftest.db"
    if os.path.exists(tmp):
        os.remove(tmp)
    # 用 backup API 得到包含 WAL 已提交内容的一致副本
    s = sqlite3.connect(src)
    d = sqlite3.connect(tmp)
    with d:
        s.backup(d)
    d.close(); s.close()
    conn = connect(tmp)
    payload = build_payload(conn)
    conn.close()
    pj = "/tmp/ckourse_sync_selftest.json"
    json.dump(payload, open(pj, "w", encoding="utf-8"), ensure_ascii=False)
    print(f"[roundtrip] 副本 {tmp}，导出 {len(payload['lessons'])} 课 -> {pj}")
    sys.argv = ["learning_sync.py", "import", "--db", tmp, "--in", pj]
    cmd_import(argparse.Namespace(db=tmp, input=pj, mode="merge"))
    print("[roundtrip] OK：导入合并在副本上执行成功，未触碰真实数据库。")


def main():
    ap = argparse.ArgumentParser(description="Ckourse 学习数据 Git 同步内核")
    sub = ap.add_subparsers(dest="cmd", required=True)

    e = sub.add_parser("export"); e.add_argument("--db"); e.add_argument("--out"); e.add_argument("--device")
    e.set_defaults(func=cmd_export)

    im = sub.add_parser("import"); im.add_argument("--db"); im.add_argument("--in", "--input", dest="input", required=True)
    im.add_argument("--mode", choices=["merge", "replace"], default="merge")
    im.set_defaults(func=cmd_import)

    ix = sub.add_parser("index"); ix.add_argument("--db"); ix.add_argument("--out")
    ix.set_defaults(func=cmd_index)

    lk = sub.add_parser("link-subs")
    lk.add_argument("--db"); lk.add_argument("--index"); lk.add_argument("--sub-root")
    lk.add_argument("--dry-run", action="store_true")
    lk.set_defaults(func=cmd_link_subs)

    rt = sub.add_parser("roundtrip"); rt.add_argument("--db"); rt.add_argument("--db-copy")
    rt.set_defaults(func=cmd_roundtrip)

    args = ap.parse_args()
    args.func(args)


if __name__ == "__main__":
    main()
