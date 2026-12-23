#!/usr/bin/env bash
# 双击运行：把本机学习进度导出并提交推送到 GitHub fork。
cd "$(dirname "$0")"
echo "================================================"
echo "  Ckourse 学习进度 → 提交并推送到 GitHub"
echo "================================================"
./scripts/sync-learning.sh push
echo
echo "处理结束。如上方有报错，请截图发给 AI；正常可直接关闭本窗口。"
read -r -k 1 _ || true
