#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
气球云(qiqiuyun) ehls / clef 密钥还原 —— 纯标准库，可独立拷贝。

适用站点：华尔街学堂(wallstreets.cn) 等使用 EduSoho + 气球云点播的网站。

原理（从气球云播放器内核 media-core/hls/<ver>/index.js 逐字移植）：
  变体 m3u8 里有
    #EXT-X-KEY:METHOD=AES-128,URI=".../hls_clef/<level>?token=<JWT>",IV=0x...
  clef 接口返回 21 个 ASCII 字节（部分旧版本为 17/20 字节）。
  内核按 JWT 中的 hlsClefEncryptVersion 选择一张置换表：
      key = keyDecrypterList[version](clefBuffer)
  对 4..10 的 21 字节族：最后一个字节是选择器 '0'/'1'/'2'，前 20 字节按
  “版本 + 选择器”对应的 16 项置换表重排，得到 16 字节 ASCII 密钥，
  直接作为 AES-128 key 的原始字节（不是 hex 解码）。

已用线上真实课程验证版本：5 / 6 / 7 / 9 / 10（全部成功解密）。
"""

import base64
import json

# 每个版本三张置换表，分别对应 clef 最后一个字符选择器 0/1/2。
# 下标与内核 keyDecrypterList 的版本号一致（1..10）。
PERM_21 = {
    4: [
        [4, 13, 19, 14, 0, 3, 16, 18, 9, 2, 11, 6, 8, 1, 5, 12],
        [7, 15, 13, 4, 0, 9, 12, 17, 14, 16, 18, 3, 6, 11, 8, 2],
        [17, 0, 13, 3, 11, 6, 15, 2, 12, 14, 4, 1, 18, 10, 7, 19],
    ],
    5: [
        [18, 5, 6, 4, 16, 2, 12, 0, 15, 7, 9, 3, 13, 19, 17, 14],
        [1, 15, 0, 18, 7, 2, 5, 4, 11, 13, 14, 10, 12, 17, 6, 8],
        [19, 2, 12, 1, 18, 13, 5, 8, 7, 6, 9, 11, 0, 17, 10, 16],
    ],
    6: [
        [7, 8, 4, 0, 10, 14, 15, 16, 5, 18, 12, 1, 6, 13, 17, 9],
        [15, 0, 12, 2, 6, 10, 16, 11, 19, 18, 4, 17, 5, 8, 14, 1],
        [16, 18, 13, 6, 17, 0, 15, 3, 19, 10, 11, 12, 5, 2, 14, 4],
    ],
    7: [
        [2, 12, 16, 7, 3, 4, 18, 19, 8, 1, 15, 13, 9, 5, 17, 10],
        [1, 6, 9, 15, 8, 14, 16, 12, 3, 13, 4, 18, 5, 17, 7, 2],
        [15, 7, 10, 8, 17, 4, 14, 6, 18, 11, 0, 9, 12, 5, 3, 16],
    ],
    8: [
        [2, 17, 1, 11, 19, 13, 6, 3, 18, 4, 9, 16, 12, 15, 7, 0],
        [9, 4, 17, 1, 8, 2, 12, 0, 6, 7, 14, 19, 5, 11, 15, 13],
        [16, 8, 5, 3, 1, 6, 11, 12, 2, 7, 13, 0, 19, 18, 9, 4],
    ],
    9: [
        [5, 19, 15, 1, 17, 13, 12, 10, 16, 14, 7, 0, 18, 2, 6, 9],
        [13, 0, 5, 4, 1, 19, 2, 12, 18, 14, 9, 17, 10, 15, 8, 16],
        [12, 8, 0, 9, 19, 5, 1, 16, 10, 18, 13, 6, 17, 7, 15, 14],
    ],
    10: [
        [9, 10, 3, 19, 1, 12, 6, 4, 18, 14, 16, 15, 5, 2, 17, 8],
        [12, 13, 14, 3, 17, 19, 15, 7, 5, 10, 9, 6, 16, 11, 1, 0],
        [19, 15, 0, 4, 12, 1, 3, 2, 18, 7, 10, 6, 11, 14, 13, 5],
    ],
}


def derive_key(clef: bytes, version: int) -> bytes:
    """把 clef 接口原始响应还原为 16 字节 AES-128 密钥。"""
    clef = clef.strip()
    if version in PERM_21 and len(clef) == 21:
        selector = clef[20] - ord("0")
        if selector not in (0, 1, 2):
            raise ValueError(f"unexpected clef selector byte {clef[20]!r}")
        perm = PERM_21[version][selector]
        return bytes(clef[i] for i in perm)
    raise NotImplementedError(
        f"clef scheme version={version} len={len(clef)} not supported. "
        "若气球云升级了算法，需要重新从 media-core/hls 内核移植置换表。"
    )


def parse_jwt_payload(token: str) -> dict:
    part = token.split(".")[1]
    part += "=" * (-len(part) % 4)
    return json.loads(base64.urlsafe_b64decode(part))


def version_from_clef_url(uri: str) -> int:
    """从 clef URI 的 token JWT 中读取 hlsClefEncryptVersion。"""
    token = uri.split("token=", 1)[1].split("&", 1)[0]
    return int(parse_jwt_payload(token).get("hlsClefEncryptVersion", 0))
