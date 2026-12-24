/*
 * 华尔街学堂 / 气球云 —— 浏览器内签发脚本（可迁移，不读取 Cookie 数据库）
 * ---------------------------------------------------------------------------
 * 用法：
 *   1. 用任意现代浏览器（Chrome/Edge/Arc…）登录 wallstreets.cn；
 *   2. 打开目标课程的任意一节课播放页，例如
 *      https://wallstreets.cn/course/1335/task/16861/show
 *      （右侧“课程目录”能看到整门课即可）；
 *   3. F12 打开开发者工具 → Console，把本文件全部内容粘贴进去回车；
 *   4. 脚本会自动枚举整门课的视频课时，逐节换取新鲜 master 地址，
 *      完成后自动下载 wallstreet_<课程ID>_manifest.json，并尝试复制到剪贴板。
 *
 * 可选：在粘贴本脚本“之前”，先在 Console 执行下面任一行做定制：
 *   window.WS_CID = 1335;                 // 手动指定课程 ID（默认从网址解析）
 *   window.WS_RECEIVER = 'http://127.0.0.1:8731';  // 同时 POST 给本机接收服务
 *
 * 安全说明：脚本只在你已登录的页面里发起同源请求，凭据由浏览器自带，
 *           不导出/不读取 Cookie；生成的地址约 10 分钟过期，请随即用 batch.py 下载。
 */
(async function () {
  'use strict';

  const CID = window.WS_CID || (location.pathname.match(/\/course\/(\d+)/) || [])[1];
  if (!CID) {
    console.error('[WS] 没能从网址解析课程 ID，请先 window.WS_CID = 课程ID; 再运行。');
    return;
  }

  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

  // 1) 从右侧课程目录 DOM 收集整门课的 taskId + 标题
  function collectCatalog() {
    const map = new Map();
    document.querySelectorAll('a[href*="/task/"][href*="/show"]').forEach((a) => {
      const m = a.getAttribute('href').match(/\/task\/(\d+)\/show/);
      if (!m) return;
      const id = m[1];
      let title = (a.innerText || '').replace(/\s+/g, ' ').trim();
      title = title.replace(/^课时\s*\d+\s*[:：]\s*/, '').trim();
      if (!map.has(id) || (!map.get(id) && title)) map.set(id, title);
    });
    return [...map.entries()].map(([tid, title]) => ({ tid, title }));
  }

  // 2) 拉取 activity_show 原始 HTML（不执行播放器，内嵌 token 未被消费）
  async function fetchActivity(tid) {
    const url = `/course/${CID}/task/${tid}/activity_show?sign=no`;
    const resp = await fetch(url, { credentials: 'include' });
    if (!resp.ok) throw new Error('activity_show HTTP ' + resp.status);
    return await resp.text();
  }

  function extractToken(html) {
    const m = html.match(/data-token="([A-Za-z0-9._-]+)"/);
    if (!m) return null; // 非视频任务（如“课件下载”）
    return m[1];
  }

  function jwtPayload(token) {
    const b64 = token.split('.')[1].replace(/-/g, '+').replace(/_/g, '/');
    return JSON.parse(atob(b64));
  }

  // 3) JSONP 调用 sdk_api/play（跨域、需页面来源，curl 直连会被拒）
  function jsonpPlay(resNo, token) {
    return new Promise((resolve, reject) => {
      const cb = '__ws_cb_' + Date.now() + '_' + Math.floor(Math.random() * 1e6);
      const timer = setTimeout(() => { cleanup(); reject(new Error('play 超时')); }, 15000);
      function cleanup() { clearTimeout(timer); try { delete window[cb]; } catch (e) { window[cb] = undefined; } s.remove(); }
      window[cb] = (data) => { cleanup(); resolve(data); };
      const s = document.createElement('script');
      s.onerror = () => { cleanup(); reject(new Error('play JSONP 加载失败')); };
      s.src = 'https://play.qiqiuyun.net/sdk_api/play'
        + '?resNo=' + encodeURIComponent(resNo)
        + '&token=' + encodeURIComponent(token)
        + '&ssl=1&sdkType=js&lang=zh-CN&callback=' + cb;
      document.body.appendChild(s);
    });
  }

  async function signOne(item) {
    const html = await fetchActivity(item.tid);
    const token = extractToken(html);
    if (!token) return { cid: Number(CID), tid: Number(item.tid), title: item.title, skip: 'non-video' };
    const payload = jwtPayload(token);
    const resNo = payload.no;
    const play = await jsonpPlay(resNo, token);
    if (!play || !play.args || !play.args.playlist) {
      throw new Error('play 响应缺少 playlist: ' + JSON.stringify(play).slice(0, 200));
    }
    const resName = (play.args.resource && play.args.resource.name) || '';
    const title = (item.title || resName.replace(/\.(mov|mp4|m4v|flv)$/i, '')).trim();
    return {
      cid: Number(CID),
      tid: Number(item.tid),
      title,
      length: Number(play.args.resource && play.args.resource.length || 0),
      version: play.version,
      master: play.args.playlist
    };
  }

  // 4) 简单并发池
  async function runPool(items, limit, worker) {
    const out = new Array(items.length);
    let idx = 0;
    const runners = Array.from({ length: Math.min(limit, items.length) }, async () => {
      while (idx < items.length) {
        const i = idx++;
        try { out[i] = await worker(items[i], i); }
        catch (e) { out[i] = { cid: Number(CID), tid: Number(items[i].tid), title: items[i].title, error: String(e && e.message || e) }; }
      }
    });
    await Promise.all(runners);
    return out;
  }

  console.log(`[WS] 课程 ${CID}：读取目录…`);
  let items = window.WS_TASKS || collectCatalog();
  if (!items.length) {
    console.error('[WS] 目录为空。请确认当前在播放页且右侧目录已展开加载，或用 window.WS_TASKS=[{tid,title}] 指定。');
    return;
  }
  console.log(`[WS] 共发现 ${items.length} 个任务，开始签发（并发 4）…`);

  const rows = await runPool(items, 4, signOne);
  const videos = rows.filter((r) => r.master);
  const skipped = rows.filter((r) => r.skip);
  const errors = rows.filter((r) => r.error);

  const manifest = {
    cid: Number(CID),
    exportedAt: new Date().toISOString(),
    count: videos.length,
    rows: videos
  };
  const json = JSON.stringify(videos, null, 2);

  // 5a) 下载 JSON 文件
  try {
    const blob = new Blob([json], { type: 'application/json' });
    const a = document.createElement('a');
    a.href = URL.createObjectURL(blob);
    a.download = `wallstreet_${CID}_manifest.json`;
    document.body.appendChild(a); a.click(); a.remove();
    setTimeout(() => URL.revokeObjectURL(a.href), 4000);
  } catch (e) { console.warn('[WS] 自动下载失败，请用 copy() 结果：', e); }

  // 5b) 复制到剪贴板（DevTools Console 内置 copy）
  try { if (typeof copy === 'function') copy(json); } catch (e) {}

  // 5c) 可选：POST 到本机接收器
  if (window.WS_RECEIVER) {
    try {
      const resp = await fetch(`${window.WS_RECEIVER.replace(/\/$/, '')}/chains/${CID}`, {
        method: 'POST', headers: { 'content-type': 'application/json' },
        body: json
      });
      console.log('[WS] 已 POST 到接收器：', resp.status);
    } catch (e) { console.warn('[WS] POST 接收器失败（可改用下载的 JSON）：', e); }
  }

  console.log(`[WS] 完成：视频 ${videos.length}，非视频跳过 ${skipped.length}，失败 ${errors.length}`);
  if (skipped.length) console.log('[WS] 非视频任务：', skipped.map((r) => r.tid));
  if (errors.length) console.warn('[WS] 失败明细：', errors);
  console.log('[WS] 清单已下载并复制到剪贴板。地址约 10 分钟过期，请尽快运行 batch.py。');
  window.WS_MANIFEST = videos; // 便于在 Console 里检查
})();
