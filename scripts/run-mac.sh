#!/usr/bin/env bash
# Build this checkout and open its installed macOS application.
set -euo pipefail

PROJECT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
WORKSPACE_DIR="$(cd "$PROJECT_DIR/.." && pwd)"
APPLICATION="$HOME/Applications/Ckourse.app"
DATA_DIR="$WORKSPACE_DIR/Ckourse数据"
APP_DATA_LINK="$HOME/Library/Application Support/com.ckourse.app"
TOOLCHAIN_DIR="$HOME/.local/share/ckourse-dev"

cd "$PROJECT_DIR"

# Reuse this checkout's installed application when it is already open.
for pid in $(pgrep -x ckourse || true); do
  if [[ "$(ps -p "$pid" -o comm=)" == "$APPLICATION/Contents/MacOS/ckourse" ]]; then
    echo "Ckourse 已经打开。修改代码后，请先退出应用，再运行此命令更新。"
    open -W "$APPLICATION"
    exit 0
  fi
done

if [[ -x "$TOOLCHAIN_DIR/cargo/bin/cargo" ]]; then
  export CARGO_HOME="$TOOLCHAIN_DIR/cargo"
  export RUSTUP_HOME="$TOOLCHAIN_DIR/rustup"
  export PATH="$CARGO_HOME/bin:$PATH"
fi

command -v cargo >/dev/null || { echo "缺少 Rust 编译工具，请先完成项目开发环境安装。" >&2; exit 1; }
[[ -d node_modules ]] || { echo "缺少项目依赖，请先运行 npm ci。" >&2; exit 1; }

bash scripts/download-ffmpeg.sh
npm run tauri -- build --target aarch64-apple-darwin --bundles app \
  --config src-tauri/tauri.macos-local.conf.json

BUILT_APPLICATION="$PROJECT_DIR/src-tauri/target/aarch64-apple-darwin/release/bundle/macos/ckourse.app"
[[ -d "$BUILT_APPLICATION" ]] || { echo "未找到构建生成的 Mac 应用。" >&2; exit 1; }

mkdir -p "$DATA_DIR" "$HOME/Applications" "$(dirname "$APP_DATA_LINK")"
if [[ -L "$APP_DATA_LINK" ]]; then
  [[ "$(readlink "$APP_DATA_LINK")" == "$DATA_DIR" ]] || {
    echo "Ckourse 数据已指向其他位置，请先确认数据位置后再运行。" >&2
    exit 1
  }
elif [[ -e "$APP_DATA_LINK" ]]; then
  echo "发现已有 Ckourse 数据，请先备份并迁移后再运行。" >&2
  exit 1
else
  ln -s "$DATA_DIR" "$APP_DATA_LINK"
fi

ditto "$BUILT_APPLICATION" "$APPLICATION"
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister \
  -f "$APPLICATION"
echo "Ckourse 应用：$APPLICATION"
echo "Ckourse 数据：$DATA_DIR"
echo "正在打开 Ckourse…"
open -W "$APPLICATION"
