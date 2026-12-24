# 方方土 PriceAction · YouTube 下载方案

来源频道：[方方土PriceAction 官方频道](https://www.youtube.com/@LouiePriceAction)

方案基于成熟工具 **yt-dlp + ffmpeg + Node.js**，不自写抓取脚本。已在本机实测下载并整理完成。

## 1. 现状盘点（2026-12）

- 本地物理视频 **170 个去重文件**，约 **97.4 小时 / 20.6 GB**。
- 按 18 个主题文件夹归类；文件名统一为 `两位序号 - 标题 [YouTubeID].mp4`。
- `[YouTubeID]` 是去重关键：同一条视频被多个合集收录时，只保留一份物理文件，
  其它系列的 `课程目录.md` 用链接指向它（所以“目录条目数”会大于“文件夹内文件数”）。
- 各系列目录下有 `课程目录.md`（含时长、YouTube 链接、本地文件链接），
  根目录有 `总目录.md` 作为权威索引。
- Ckourse 里按 18 门课 / 222 课时导入，多出的课时是跨系列引用同一文件的条目，并非重复视频。

## 2. 13 个官方播放列表（脚本已内置映射）

完整机器可读映射见 [playlists.tsv](playlists.tsv)：

| 系列文件夹 | 播放列表 |
| --- | --- |
| 新手入门-踏上交易之路 | `PLrCXUGuTXtGJLqTddZNyZmMdW-YG1JqSA` |
| 信号K线专题 | `PLrCXUGuTXtGJq8Z9yMaIwlpwrATTLNk-L` |
| 突破专题 | `PLrCXUGuTXtGI5ppEZCwZ5LAEEgvsBn21O` |
| 缺口专题 | `PLrCXUGuTXtGK4F-DVQ_wcV5GgoxLhsaUV` |
| 止盈目标位 | `PLrCXUGuTXtGKK_R-8NX6f_uCFMGka0riH` |
| 反转形态 | `PLrCXUGuTXtGJsuV_t5RqXY00I5DkFpjqT` |
| 早盘交易策略 | `PLrCXUGuTXtGKe2mTwQsqItUZVSa-fa5_k` |
| 观众成交记录与答疑 | `PLrCXUGuTXtGLSYOxMeIjpALSzlsS8XH9r` |
| 交易理念 | `PLrCXUGuTXtGIPqRBnQ0KVyanuFxWmc44Z` |
| 实盘边做边讲 | `PLrCXUGuTXtGKclzS3MAwxXabiaqeOEqpt` |
| ES每日复盘 | `PLrCXUGuTXtGLWBu3toJ3X7oEynmtoA-nz` |
| 专题课 | `PLrCXUGuTXtGIFMUpj_BB6Uoa-xUOYEZDE` |
| 推荐优先观看 | `PLrCXUGuTXtGKrbsxteAGwDwVht1tghRe2` |

另有 5 类没有独立播放列表，直接来自频道的 `videos / streams / shorts` 标签页，
当时按主题人工归目录：`期权补充课`、`ES复盘补充课`、`其他价格行为讲解`、
`教学直播回放`（streams）、`交易教学短视频`（shorts）。
如需增量补这些，可对频道标签页用 yt-dlp：

```bash
yt-dlp -a <(printf '%s\n' \
  "https://www.youtube.com/@LouiePriceAction/videos" \
  "https://www.youtube.com/@LouiePriceAction/streams" \
  "https://www.youtube.com/@LouiePriceAction/shorts") \
  --download-archive 频道记录.txt -o "%(title)s [%(id)s].%(ext)s"
```

## 3. 怎么跑

```bash
# 依赖（一次性）
brew install ffmpeg node
uv tool install 'yt-dlp[default]'     # 或 brew install yt-dlp

# 全部 13 个系列，输出到指定根目录
FANGFANGTU_ROOT="/path/to/方方土视频课" ./download_all.sh

# 只跑一个系列
./download_playlist.sh "突破专题" \
  "https://www.youtube.com/playlist?list=PLrCXUGuTXtGI5ppEZCwZ5LAEEgvsBn21O" \
  "/path/to/方方土视频课"
```

脚本行为：

- 每个系列一个文件夹，序号按播放列表原始顺序（`--playlist-reverse` +
  `%(playlist_count+1-playlist_index)02d`），保证 `01、02…` 与官方顺序一致。
- 文件名 `标题 [YouTubeID].mp4`；`下载记录.txt` 记录已下视频 ID，**重跑自动跳过**，可断点续传。
- 优先 1080p、H.264(`avc1`) + AAC(`mp4a`) 的 MP4；取不到就退回最佳画质合并。
- 内置超时/重试/分片重试，`--abort-on-unavailable-fragments` 避免产出坏片。

通用参数在 [yt-dlp-common.conf](yt-dlp-common.conf)，与当年新手课目录里验证过的
`下载配置.conf` 等价（仅把新版 `-t mp4` 预设展开成显式格式参数，更耐版本变化）。

## 4. 增量更新 / 维护

- 频道更新后，重跑 `./download_all.sh` 即可：`下载记录.txt` 里已有的 ID 会跳过，只下新视频。
- YouTube 改版导致解析失败时，先升级 yt-dlp：`~/.local/bin/yt-dlp -U`（uv 安装则
  `uv tool upgrade yt-dlp`）。
- 若格式选择报错，编辑 `yt-dlp-common.conf`，删掉
  `--extractor-args "youtube:skip=hls,dash"` 那一行再试。
- 网络需要代理时，给 yt-dlp 加 `--proxy http://127.0.0.1:端口` 或设 `HTTPS_PROXY`。

## 5. 与 Ckourse 的衔接

下载/整理好后，直接用 Ckourse 的“导入文件夹”按讲师/系列导入即可；
文件名里的 `[YouTubeID]` 不影响导入，课程目录 `.md` 可作为课件/笔记参考。
视频体积大，按既有约定**不提交 Git**，只在本地保留。
