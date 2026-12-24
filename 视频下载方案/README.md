# 视频课程下载解决方案（可迁移工具包）

这套东西把两类课程的下载方法沉淀成了**不依赖本机绝对路径、不含账号凭据**的独立工具包。
整个 `视频下载方案/` 文件夹可以直接拷到另一台 Mac / 另一个目录使用。

- `华尔街学堂/` —— 华尔街学堂（EduSoho + 气球云点播，加密 HLS）的签发 + 解密下载方案
- `方方土YouTube/` —— 方方土 PriceAction 的 YouTube 播放列表批量下载方案（yt-dlp）

> 适用系统：macOS / Linux（脚本用 bash + python3 + curl + ffmpeg）。Windows 可用 WSL。

---

## 一、环境准备（一次性）

| 依赖 | 用途 | 安装（macOS） |
| --- | --- | --- |
| Python 3.9+ | 下载/解密/批量编排 | 系统自带或 `brew install python` |
| ffmpeg / ffprobe | 解密合并、时长校验 | `brew install ffmpeg` |
| curl | 拉清单与分片 | 系统自带 |
| Node.js（仅方方土需要） | yt-dlp 解析 YouTube 签名 | `brew install node` |
| yt-dlp（仅方方土需要） | YouTube 下载 | `uv tool install 'yt-dlp[default]'` 或 `brew install yt-dlp` |

校验：

```bash
python3 --version
ffmpeg -version | head -1
~/.local/bin/yt-dlp --version   # 或 yt-dlp --version
node --version
```

---

## 二、两条路线速查

### 路线 A：华尔街学堂（登录态 + 加密 HLS）

```bash
cd 华尔街学堂

# 1) 浏览器登录后，在课程播放页 Console 粘贴 sign_in_browser.js
#    → 得到 wallstreet_<课程ID>_manifest.json（master 地址，约 10 分钟有效）
#    把它放进 manifests/ 目录，可改名 <课程ID>.json

# 2) 批量下载（地址过期也没关系：已解析的清单/分片会续传）
python3 batch.py \
  --manifest-dir ./manifests \
  --courses ./courses.json \
  --out-root "/你的成品根目录/尽职调查-入门到精通" \
  --work-root ./work --direct
```

原理、逐节命令、常见报错见 [华尔街学堂/README.md](华尔街学堂/README.md)。

### 路线 B：方方土 YouTube（公开播放列表）

```bash
cd 方方土YouTube

# 下载全部 13 个官方播放列表到指定根目录（可中断重跑、按视频 ID 去重）
FANGFANGTU_ROOT="/你的成品根目录/方方土视频课" ./download_all.sh

# 只下某一个系列
./download_playlist.sh "突破专题" \
  "https://www.youtube.com/playlist?list=PLrCXUGuTXtGI5ppEZCwZ5LAEEgvsBn21O" \
  "/你的成品根目录/方方土视频课"
```

13 个播放列表与文件夹映射、编号/去重规则见 [方方土YouTube/README.md](方方土YouTube/README.md)。

---

## 三、迁移到新机器 / 新目录要做什么

1. 拷贝整个 `视频下载方案/` 文件夹（脚本与密钥算法都在里面，无绝对路径）。
2. 装好上面的依赖。
3. 华尔街学堂：用**新机器上自己的浏览器**重新登录账号，重新跑一次 `sign_in_browser.js`
   签发新清单（旧清单里的签名地址会过期，且属于临时凭据，本工具包不附带真实清单）。
4. 方方土：YouTube 公开视频无需登录，直接跑脚本即可。
5. 成品输出目录通过 `--out-root` / `FANGFANGTU_ROOT` 指定，跟工具包位置无关。

> 安全：工具包内**不含任何 Cookie、账号密码或真实 token**；`*.example.json` 只是字段示例。
> 真实签发的清单含约 10 分钟有效的临时地址，属敏感临时文件，建议放在本地、不要提交 Git。

---

## 四、本次（2026-12）已验证的成果

- 华尔街学堂「尽职调查-入门到精通」班级 10 门课 **61 个视频全部下载并校验通过**，
  合计约 **44.5 小时 / 4.8 GB**，输出在
  `华尔街学堂/尽职调查-入门到精通/<NN 课程名>/视频/`。
- 方方土频道 **170 个去重视频**（约 97 小时 / 20.6 GB）已按 18 个系列文件夹整理，
  文件名带 `[YouTubeID]`，跨系列重复视频共用同一份文件。
- 密钥还原算法对线上 **60 节课、clef 版本 4–10** 的保存样本逐一回归一致；
  用本工具包新写的 `download.py` 对最短一节课做了独立端到端复跑，时长分秒一致。
