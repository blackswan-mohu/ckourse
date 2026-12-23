# 学习进度 Git 同步

把 Ckourse 的**学习进度、收藏、课程收藏、笔记、活跃天数**导出成小文本文件
`progress.json`，随本仓库走 GitHub；换电脑/换终端时拉取并智能合并。
视频和字幕不依赖这个文件——字幕在 `../subtitles/`，视频仍在各机器本地。

## 它解决什么

数据库里原本存的是本机绝对路径和自增 ID，换电脑会对不上。
这里给每节课一个**跨机器稳定 key**：

- 方方土：`yt:<YouTubeID>`（文件名 `[xxxxxxxxxxx]`，全局唯一）
- 华尔街学堂：`ws:<课程ID>:<课时ID>`（后续导入时由来源映射补全）
- Tia 等：`file:<课程目录>/<规范文件名>`

同一物理视频被多个系列重复收录时，会按同一个 key 聚合，并回写到所有相关课时。

## 日常使用（推荐：双击）

- 学完想保存：在仓库根目录双击 **`同步进度-推送到GitHub.command`**。
- 换一台电脑：先 `git pull`（或双击拉取脚本），再双击
  **`同步进度-从GitHub拉取.command`**，然后打开 Ckourse。

> 拉取/导入前建议先退出 Ckourse，避免数据库同时写入。

## 命令行

```bash
# 本机：导出 + 重建字幕索引 + 提交 + 推送
./scripts/sync-learning.sh push

# 另一台：拉取 + 合并导入
./scripts/sync-learning.sh pull

# 只导出/只导入（不碰 git）
python3 scripts/learning_sync.py export
python3 scripts/learning_sync.py import --in learning/progress.json --mode merge

# 换机后按 key 重建字幕关联（pull 已自动执行）
python3 scripts/learning_sync.py link-subs
```

数据库默认自动探测：环境变量 `CKOURSE_DB`、工作区 `Ckourse数据/ckourse.db`、
`~/Library/Application Support/com.ckourse.app/ckourse.db`；也可用 `--db` 指定。

## 合并规则（merge，默认）

- 完成状态：本机或远端任一为已完成 → 已完成；
- 观看位置：取两者更远的位置，旧设备不会把进度回退；
- 收藏/课程收藏/活跃天数：并集去重；
- 笔记：按 课时+内容+时间 去重后追加。

如需完全以某一端为准，用 `--mode replace`（谨慎）。

## 另一台电脑的完整步骤

1. 安装 Ckourse、ffmpeg；`git clone git@github.com:blackswan-mohu/ckourse.git`。
2. 把同一批视频放到本机任意目录（文件名保持一致，方方土保留 `[YouTubeID]`）。
3. 在 Ckourse 里导入这些课程（生成对应的本地课时与路径）。
4. 双击 `同步进度-从GitHub拉取.command`（等价于 `git pull` + 合并导入 + 按 key 重新关联字幕）。
5. 打开 Ckourse：进度、收藏、笔记即对齐；字幕也已按 `subtitles/index.json`
   自动重新挂到本机仓库路径，可直接在播放器里切换字幕。

## 文件

- `progress.json`：进度数据包（可提交，不含账号密钥）。
- `../subtitles/index.json`：字幕文件 ↔ lesson_key 索引（脚本生成）。
- `../scripts/learning_sync.py`：导出/导入/索引内核（仅 Python 标准库）。
- `../scripts/sync-learning.sh`：Git 推送/拉取包装脚本。
