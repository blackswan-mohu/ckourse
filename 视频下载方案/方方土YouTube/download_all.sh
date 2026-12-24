#!/usr/bin/env bash
# 按 playlists.tsv 依次下载方方土全部 13 个官方播放列表。
# 已下载的视频由每个系列的“下载记录.txt”自动跳过，可随时中断重跑。
#
# 用法：
#   FANGFANGTU_ROOT="/path/to/方方土视频课" ./download_all.sh
#   或先 export FANGFANGTU_ROOT=... 再 ./download_all.sh
#
# 只想跑某几个系列：./download_all.sh 新手入门-踏上交易之路 突破专题

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TSV="$SCRIPT_DIR/playlists.tsv"
OUT_ROOT="${FANGFANGTU_ROOT:-./方方土视频课}"
mkdir -p "$OUT_ROOT"

# 允许命令行只跑指定系列（按文件夹名精确匹配）
WANT=("$@")

tail -n +2 "$TSV" | while IFS=$'\t' read -r folder pid url note; do
  [ -z "${folder:-}" ] && continue
  if [ "${#WANT[@]}" -gt 0 ]; then
    match=0
    for w in "${WANT[@]}"; do [ "$w" = "$folder" ] && match=1; done
    [ "$match" -eq 1 ] || continue
  fi
  echo
  echo "############################################################"
  echo "# $folder  ($pid)"
  echo "############################################################"
  "$SCRIPT_DIR/download_playlist.sh" "$folder" "$url" "$OUT_ROOT" || {
    echo "!! 系列失败：$folder（不影响其它系列，重跑本命令即可续传）" >&2
  }
done

echo
echo "全部系列处理结束。成品目录：$OUT_ROOT"
