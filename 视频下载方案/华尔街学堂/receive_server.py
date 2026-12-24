#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
可选：本机清单接收服务。接收浏览器签发脚本 POST 来的课时 master 清单，
按课程落盘为 <out>/<cid>.json。只监听 127.0.0.1，不接触 Cookie。

用法：
  python3 receive_server.py --out ./manifests --port 8731
然后在浏览器 Console 里先执行：
  window.WS_RECEIVER = 'http://127.0.0.1:8731';
再粘贴 sign_in_browser.js。
"""

import argparse
import json
import os
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer


def make_handler(out_dir):
    os.makedirs(out_dir, exist_ok=True)

    class H(BaseHTTPRequestHandler):
        def _cors(self):
            self.send_header("Access-Control-Allow-Origin", "*")
            self.send_header("Access-Control-Allow-Methods", "GET,POST,OPTIONS")
            self.send_header("Access-Control-Allow-Headers", "content-type")
            self.send_header("Access-Control-Allow-Private-Network", "true")

        def do_OPTIONS(self):
            self.send_response(204)
            self._cors()
            self.end_headers()

        def do_GET(self):
            if self.path.startswith("/ping"):
                body = b"ok"
                self.send_response(200)
                self._cors()
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)
            else:
                self.send_response(404)
                self._cors()
                self.end_headers()

        def do_POST(self):
            cid = self.path.strip("/").split("/")[-1]
            if not cid.isdigit():
                self.send_response(400); self._cors(); self.end_headers(); return
            n = int(self.headers.get("Content-Length", "0"))
            try:
                rows = json.loads(self.rfile.read(n).decode("utf-8"))
                assert isinstance(rows, list)
            except Exception as e:
                self.send_response(400); self._cors()
                self.send_header("Content-Type", "application/json"); self.end_headers()
                self.wfile.write(json.dumps({"ok": False, "err": str(e)}).encode())
                return
            path = os.path.join(out_dir, f"{cid}.json")
            with open(path, "w", encoding="utf-8") as f:
                json.dump(rows, f, ensure_ascii=False, indent=2)
            body = json.dumps({"ok": True, "cid": cid, "n": len(rows)}).encode()
            self.send_response(200); self._cors()
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body))); self.end_headers()
            self.wfile.write(body)
            print(f"[receive] course {cid}: {len(rows)} lessons -> {path}", flush=True)

        def log_message(self, *a):
            pass

    return H


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=os.path.join(os.path.dirname(os.path.abspath(__file__)), "manifests"))
    ap.add_argument("--port", type=int, default=int(os.environ.get("WS_CHAIN_PORT", "8731")))
    args = ap.parse_args()
    srv = ThreadingHTTPServer(("127.0.0.1", args.port), make_handler(args.out))
    print(f"清单接收服务: http://127.0.0.1:{args.port}  ->  {args.out}", flush=True)
    srv.serve_forever()


if __name__ == "__main__":
    main()
