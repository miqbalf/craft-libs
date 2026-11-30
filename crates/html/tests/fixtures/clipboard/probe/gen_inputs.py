#!/usr/bin/env python3
"""Writes the CP-W0 probe inputs: sample-source.html (with an embedded 24x16 PNG)
and screenshot.png (64x40 gradient). Standard library only; output is our own work."""
import base64, struct, sys, zlib
from pathlib import Path

def png(w, h, px):
    raw = b"".join(b"\x00" + b"".join(bytes(px(x, y)) for x in range(w)) for y in range(h))
    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))

def two_tone(x, y):
    if x in (0, 23) or y in (0, 15):
        return (32, 32, 32)
    return (0, 128, 128) if x < 12 else (255, 140, 0)

out = Path(sys.argv[1] if len(sys.argv) > 1 else ".")
img = png(24, 16, two_tone)
(out / "sample-image.png").write_bytes(img)
(out / "screenshot.png").write_bytes(png(64, 40, lambda x, y: (x * 4, y * 6, 128)))
b64 = base64.b64encode(img).decode()
(out / "sample-source.html").write_text(f'''<!DOCTYPE html>
<html><head><meta charset="utf-8"><title>CP-W0 rich sample</title></head>
<body>
<h1>Clipboard Sample Heading</h1>
<p>Plain, <b>bold</b>, <i>italic</i>, <u>underline</u> and <b><i><u>all three</u></i></b>.</p>
<p><span style="font-family:'Courier New'; font-size:14pt; color:#c00000">Courier 14pt dark red</span> then <span style="font-family:Georgia; font-size:9pt; color:#1f4e79">Georgia 9pt blue</span>.</p>
<p>A link: <a href="https://example.com/craft">example.com/craft</a>.</p>
<ul><li>Bullet one</li><li>Bullet two<ul><li>Nested bullet</li></ul></li></ul>
<ol><li>Number one</li><li>Number two</li></ol>
<table border="1" cellspacing="0" cellpadding="4"><tr><td>A1</td><td><b>B1 bold</b></td></tr><tr><td>A2</td><td>B2</td></tr></table>
<p>Inline image: <img src="data:image/png;base64,{b64}" width="24" height="16" alt="two-tone"> after image.</p>
</body></html>''')
