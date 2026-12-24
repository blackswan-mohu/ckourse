# 华尔街学堂 / 气球云加密视频下载方案

华尔街学堂（wallstreets.cn）是 EduSoho 站点，视频托管在**气球云（qiqiuyun）点播**。
本方案已实测跑通整个班级，可迁移、可复跑。

## 1. 结论：所谓 `ehls` 不是私有加密

抓包 + 逆向播放器内核后确认，它就是**标准 HLS + AES-128-CBC**，只是做了两层“迷惑”：

1. **密钥被混淆**：变体清单的 `#EXT-X-KEY` 指向 `.../hls_clef/<level>?token=<JWT>`，
   该接口返回 21 个 ASCII 字符，播放器按 JWT 里的 `hlsClefEncryptVersion`
   （线上实测出现 4/5/6/7/8/9/10，且同一节课不同次签发会变）用一张置换表重排出
   16 字节真实密钥。置换表已逐字移植到 [clef.py](clef.py)。
2. **每个分片独立 IV**：每个 `#EXT-X-KEY` 都带 `IV=0x...`，解密时逐片使用。

分片本身是标准 MPEG-TS（加密后首字节不是 `0x47`，解密后是），ffmpeg 可直接解密合并。

## 2. 完整链路

```
已登录浏览器（页面内，自动带 Cookie）
  │  fetch /course/<cid>/task/<tid>/activity_show?sign=no  → 内嵌 data-token(初始JWT)+resNo
  │  JSONP https://play.qiqiuyun.net/sdk_api/play?resNo&token → args.playlist（master m3u8）
  ▼
manifest JSON（每行一节课的 master 地址，约 10 分钟有效）
  ▼
download.py / batch.py（本机）
  curl master → 选最高带宽(shd 超清) → 变体 m3u8
  curl 变体 → 分片列表 + clef URI + 每片 IV
  curl clef → 21 字节混淆串 → clef.py 还原 16 字节 key
  并发 curl 加密分片（断点续传）
  ffmpeg 本地 AES-128 解密 + 流复制 → mp4 → ffprobe 时长校验
```

> 关键点：`sdk_api/play` 这一步**必须在登录页面上下文里用 JSONP 完成**；
> 直接用 curl 重放会返回 `40310005 A bad token` 或 `40400002 资源不存在`。
> 但拿到 master / 变体 / clef / 分片地址后，curl/ffmpeg 都能直接拉。

## 3. 文件说明

| 文件 | 作用 |
| --- | --- |
| `sign_in_browser.js` | 浏览器 Console 一键签发整门课清单 |
| `receive_server.py` | 可选：本机接收服务，浏览器直接 POST 清单落盘 |
| `clef.py` | 密钥置换还原（纯标准库，版本 4–10） |
| `download.py` | 单课下载/解密/合并，支持 `--master/--variant-url/--m3u8` |
| `batch.py` | 读清单批量下载、跳过已完成、续传、汇总 |
| `courses.example.json` | 课程 cid → 输出文件夹映射（本次 10 门课已填好） |
| `manifest.example.json` | 清单字段示例（占位假地址） |

## 4. 操作步骤

### 第 1 步：浏览器签发清单（每门课一次）

1. 用任意浏览器登录 wallstreets.cn。
2. 打开该课程任意一节课的播放页，确认右侧“课程目录”列出整门课，例如
   `https://wallstreets.cn/course/1337/task/16866/show`。
3. `F12` → Console，粘贴 [sign_in_browser.js](sign_in_browser.js) 全部内容，回车。
4. 脚本自动枚举目录里的视频课时（自动排除“课件下载”等非视频任务），
   完成后下载 `wallstreet_<cid>_manifest.json` 并复制到剪贴板。
5. 把 10 门课的清单统一放进 `manifests/`，命名为 `<cid>.json`
   （例如 `1337.json`）。`courses.example.json` 可复制为 `courses.json` 直接用。

> 想免下载文件：粘贴脚本前先执行 `window.WS_RECEIVER='http://127.0.0.1:8731'`，
> 并在另一个终端运行 `python3 receive_server.py --out ./manifests`，清单会直接落盘。

### 第 2 步：批量下载

```bash
cd 华尔街学堂
python3 batch.py \
  --manifest-dir ./manifests \
  --courses ./courses.json \
  --out-root "/你的根目录/华尔街学堂/尽职调查-入门到精通" \
  --work-root ./work --direct
```

- 已存在且时长 ≥ 30 秒的 mp4 自动跳过；中断后重跑即可续传。
- `--direct` 给 curl 加 `--noproxy *`，在本机有代理时更稳；网络需要代理时去掉它。
- 只跑某几门课：`--only 1335,1337`。
- 成功后自动删除大体积加密分片，只留清单/key（便于复查）。

### 单课手动下载

```bash
python3 download.py --master "粘贴 master 地址" \
  --workdir ./work/16861 --out "./第01讲.mp4" --direct
# 或已有本地变体清单：
python3 download.py --m3u8 variant.m3u8 --clef clef.bin \
  --workdir ./w --out out.mp4
```

## 5. 清单字段

```json
{
  "cid": 1335,
  "tid": 16861,
  "title": "第01讲 揭开尽职调查的面纱",
  "length": 3949,
  "version": 6,
  "master": "https://play.qiqiuyun.net/sdk_api/video/hls_playlist.m3u8?...."
}
```

`batch.py` 同时兼容旧字段 `url`（直接是某清晰度变体地址）。

## 6. 校验口径

- 每个 mp4 用 `ffprobe` 读时长，与网站标注 / play 接口 `resource.length` 对比。
- 可对全部文件做尾部解码抽检：
  `ffmpeg -v error -sseof -12 -i 文件.mp4 -f null -`
- 密钥算法已对本次 60 个留存 key、版本 4–10 全部回归一致。

## 7. 常见问题

| 现象 | 原因 / 处理 |
| --- | --- |
| `play 响应缺少 playlist` / `A bad token` | 初始 token 被消费或过期；重新在页面跑签发脚本（每次 fetch activity_show 都是新 token） |
| curl 拉清单报代理错误 | 加 `--direct`；或反过来检查代理环境变量 |
| `clef scheme version=xx not supported` | 气球云升级了算法；从最新 `media-core/hls/<ver>/index.js` 重新移植置换表到 `clef.py` |
| 某节课分片失败 | 直接重跑同一命令，已完成且 16 字节对齐的分片会复用 |
| 目录里少了某节课 | 确认播放页右侧目录已展开加载；或用 `window.WS_TASKS=[{tid,title}]` 手动指定后再跑 |
| 清晰度不是超清 | master 会按 BANDWIDTH 选最高；老课可能只有 shd/hd/sd 中的几档，属正常 |

## 8. 本次班级成果（cid / 课程 / 节数）

| cid | 课程文件夹 | 节数 | 时长 |
| --- | --- | ---: | ---: |
| 1335 | 01 尽职调查操作指南 | 2 | 2.10h |
| 1336 | 02 尽职调查关键点及案例解析 | 2 | 2.07h |
| 1337 | 03 投融资尽职调查 | 13 | 8.93h |
| 1338 | 04 尽职调查实务案例解析 | 12 | 8.36h |
| 2414 | 05 IPO尽职调查实务专题 | 4 | 3.39h |
| 2415 | 06 并购交易法律要点解析 | 4 | 3.58h |
| 2417 | 07 基础设施并购尽调专题 | 3 | 2.68h |
| 2416 | 08 并购估值建模专题 | 5 | 4.75h |
| 1340 | 09 债券尽职调查实务详解 | 14 | 7.01h |
| 2418 | 10 不良资产处置常见问题及案例分析 | 2 | 1.65h |

合计 61 节、44.51 小时、约 4.8 GB，全部通过时长与解码校验。
