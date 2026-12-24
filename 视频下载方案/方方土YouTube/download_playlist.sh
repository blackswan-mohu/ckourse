#!/usr/bin/env bash
# 下载方方土单个 YouTube 播放列表到指定系列文件夹（可重复运行、断点续传、按 ID 去重）。
#
# 用法：
#   ./download_playlist.sh "<系列文件夹名>" "<播放列表URL或ID>" [成品根目录]
#
# 例：
#   ./download_playlist.sh "新手入门-踏上交易之路" \
#       "https://www.youtube.com/playlist?list=PLrCXUGuTXtGJLqTddZNyZmMdW-YG1JqSA" \
#       "/path/to/方方土视频课"
#
# 成品根目录也可用环境变量 FANGFANGTU_ROOT 指定；默认 ./方方土视频课。

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CONF="$SCRIPT_DIR/yt-dlp-common.conf"

FOLDER="${1:?需要系列文件夹名}"
PLAYLIST="${2:?需要播放列表 URL 或 ID}"
OUT_ROOT="${3:-${FANGFANGTU_ROOT:-./方方土视频课}}"

# 优先使用 uv 安装的 yt-dlp，其次 PATH 中的
if [ -x "$HOME/.local/bin/yt-dlp" ]; then
  YT_DLP="$HOME/.local/bin/yt-dlp"
else
  YT_DLP="$(command -v yt-dlp)"
fi

OUT_DIR="$OUT_ROOT/$FOLDER"
mkdir -p "$OUT_DIR"

echo "==> 系列：$FOLDER"
echo "==> 输出：$OUT_DIR"
echo "==> 来源：$PLAYLIST"

# 文件名：两位顺序号 - 标题 [YouTubeID].mp4；顺序号按播放列表原顺序
"$YT_DLP" \
  --ignore-config \
  --config-locations "$CONF" \
  --playlist-reverse \
  --download-archive "$OUT_DIR/下载记录.txt" \
  -o "$OUT_DIR/%(playlist_count+1-playlist_index)02d - %(title)s [%(id)s].%(ext)s" \
  "$PLAYLIST"

echo "==> 完成：$FOLDER"
