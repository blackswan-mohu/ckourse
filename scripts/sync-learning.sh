#!/usr/bin/env bash
# Ckourse 学习进度 / 字幕索引的 Git 同步一键脚本。
#
# 用法：
#   ./scripts/sync-learning.sh push [--db /path/ckourse.db]
#       导出本机进度 -> learning/progress.json，重建字幕索引，
#       提交并推送到 origin/main（只提交 learning/ 与 subtitles/index.json）。
#
#   ./scripts/sync-learning.sh pull [--db /path/ckourse.db]
#       先 git pull --rebase 拿到另一端的 learning/progress.json，
#       再把进度智能合并导入本机数据库（不会覆盖更远的观看位置）。
#
# 数据库位置默认自动探测（工作区 Ckourse数据、~/Library/Application Support/com.ckourse.app），
# 也可用环境变量 CKOURSE_DB 或 --db 指定。导入前建议先退出 Ckourse 应用。

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SYNC="$ROOT/scripts/learning_sync.py"
PY="${PYTHON:-python3}"

cd "$ROOT"

CMD="${1:-}"
shift || true

case "$CMD" in
  push)
    echo "==> 导出学习进度与字幕索引"
    "$PY" "$SYNC" export "$@"
    "$PY" "$SYNC" index "$@"
    git add learning/progress.json subtitles/index.json scripts/learning_sync.py scripts/sync-learning.sh
    if git diff --cached --quiet; then
      echo "没有需要提交的学习数据变化。"
    else
      AI_COMMIT=1 git commit -m "🔄 sync: 更新学习进度与字幕索引" \
        -m "由 scripts/learning_sync.py 从本机 ckourse.db 导出，按稳定 lesson_key 跨设备合并。" \
        -m "Co-Authored-By: TRAE <noreply@trae.cn>"
      echo "==> 推送到 origin/main"
      git push origin main
    fi
    ;;
  pull)
    echo "==> 拉取远端最新学习数据"
    git pull --rebase origin main
    echo "==> 合并导入本机数据库"
    "$PY" "$SYNC" import --in "$ROOT/learning/progress.json" --mode merge "$@"
    echo "==> 按稳定 key 重新关联字幕到本机路径"
    "$PY" "$SYNC" link-subs "$@"
    ;;
  *)
    cat <<EOF
用法: $0 {push|pull} [--db /path/ckourse.db]

  push  导出本机进度并提交推送到 fork 仓库
  pull  拉取仓库进度并合并导入本机
EOF
    exit 1
    ;;
esac
