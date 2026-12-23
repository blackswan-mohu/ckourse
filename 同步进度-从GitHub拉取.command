#!/usr/bin/env bash
# 双击运行：从 GitHub 拉取另一端的学习进度并智能合并到本机 Ckourse。
# 建议先退出正在运行的 Ckourse 应用，避免数据库同时写入。
cd "$(dirname "$0")"
echo "================================================"
echo "  从 GitHub 拉取学习进度 → 合并到本机"
echo "================================================"
./scripts/sync-learning.sh pull
echo
echo "合并完成。重新打开 Ckourse 即可看到最新进度。"
echo "如上方有报错，请截图发给 AI；正常可直接关闭本窗口。"
read -r -k 1 _ || true
