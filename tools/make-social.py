#!/usr/bin/env python3
"""Draws the website's link preview picture (website/assets/social.png, 1200x630).

Discord, Reddit, X and the like show it when someone shares raven-suite.com (og:image in
website/index.html). It is the hub's logo, name and tagline over the six apps' tiles, in the
colours of src/theme.css, with the glyphs of website/index.html and the accents of
catalog/apps.json. Microsoft Edge draws it from a page made here; EDGE names Edge's program if
it is somewhere unusual.

It also marks og:image with the picture's checksum: those sites keep a picture by its address,
so a new address is what makes them show the new one.

    python tools/make-social.py
"""
import hashlib
import json
import os
import re
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SITE = ROOT / "website"
OUT = SITE / "assets" / "social.png"
EDGE = os.environ.get("EDGE", r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe")
GLYPHS = {"project": "cast", "connect": "players", "control": "gamepad", "manage": "folder", "read": "book", "calibrate": "stick"}


def mix(colour, to, t):
    rgb = [int(colour[i:i + 2], 16) for i in (1, 3, 5)]
    return "#" + "".join("%02x" % round(a + (b - a) * t) for a, b in zip(rgb, to))


def page():
    html = (SITE / "index.html").read_text(encoding="utf-8")
    logo = (SITE / "assets" / "logo.svg").read_text(encoding="utf-8")
    logo = logo.replace('width="1024" height="1024"', 'width="100%" height="100%"')
    apps = json.loads((ROOT / "catalog" / "apps.json").read_text(encoding="utf-8"))["apps"]
    tiles = ""
    for app in sorted(apps, key=lambda a: list(GLYPHS).index(a["id"])):
        glyph = GLYPHS[app["id"]]
        body = re.search(r'<symbol id="i-%s" viewBox="0 0 24 24">(.*?)</symbol>' % glyph, html, re.S).group(1)
        start, end = mix(app["accent"], (255, 255, 255), 0.24), mix(app["accent"], (0, 0, 0), 0.26)
        tiles += (f'<div class="app"><div class="tile" style="background:linear-gradient(140deg,{start},{end})">'
                  f'<svg viewBox="0 0 24 24">{body}</svg></div><span>{app["name"]}</span></div>')
    return f"""<!DOCTYPE html><html><head><meta charset="utf-8"><style>
html,body{{margin:0;width:1200px;height:630px;overflow:hidden;background:#07080c}}
body{{font-family:'Segoe UI Variable Display','Segoe UI',sans-serif;color:#eef0f6;position:relative}}
.glow{{position:absolute;inset:0;background:radial-gradient(45% 60% at 18% 8%,rgba(139,124,246,.30),transparent 70%),
 radial-gradient(40% 60% at 88% 20%,rgba(47,193,207,.20),transparent 70%),radial-gradient(60% 50% at 50% 115%,rgba(106,143,242,.22),transparent 70%)}}
.grid{{position:absolute;inset:0;background-image:linear-gradient(rgba(255,255,255,.035) 1px,transparent 1px),
 linear-gradient(90deg,rgba(255,255,255,.035) 1px,transparent 1px);background-size:30px 30px;mask-image:radial-gradient(closest-side,#000,transparent)}}
.wrap{{position:relative;display:flex;flex-direction:column;align-items:center;padding-top:58px}}
.logo{{width:112px;height:112px;filter:drop-shadow(0 14px 30px rgba(139,124,246,.45))}}
h1{{margin:22px 0 0;font-size:76px;font-weight:650;letter-spacing:-1.6px;line-height:1;
 background:linear-gradient(115deg,#fff 0%,#d9d4ff 45%,#b3a8fb 70%,#7fd8e0 100%);-webkit-background-clip:text;color:transparent}}
p{{margin:14px 0 0;font-size:28px;color:#adb3c4;font-weight:450}}
.apps{{display:flex;gap:34px;margin-top:46px}} .app{{display:flex;flex-direction:column;align-items:center;gap:11px}}
.tile{{width:84px;height:84px;border-radius:23.5px;display:grid;place-items:center;box-shadow:0 10px 24px -8px rgba(0,0,0,.7),inset 0 1px 0 rgba(255,255,255,.25)}}
.tile svg{{width:46px;height:46px;fill:none;stroke:#0b0d13;stroke-width:2;stroke-linecap:round;stroke-linejoin:round}}
.app span{{font-size:18px;color:#d6d9e4;font-weight:550}}
.foot{{margin-top:40px;font-size:18px;color:#7d8498;letter-spacing:.3px}} .foot b{{color:#b3a8fb;font-weight:600}}
</style></head><body><div class="glow"></div><div class="grid"></div><div class="wrap">
<div class="logo">{logo}</div><h1>Raven Suite</h1><p>Everything your PSP can do with a PC</p>
<div class="apps">{tiles}</div>
<div class="foot"><b>Free and open source</b> &nbsp;&middot;&nbsp; Windows, macOS and Linux &nbsp;&middot;&nbsp; raven-suite.com</div>
</div></body></html>"""


def main():
    with tempfile.TemporaryDirectory() as tmp:
        source = Path(tmp) / "social.html"
        source.write_text(page(), encoding="utf-8")
        subprocess.run([EDGE, "--headless=new", "--disable-gpu", "--hide-scrollbars", "--force-device-scale-factor=1",
                        "--window-size=1200,630", f"--user-data-dir={Path(tmp) / 'profile'}", f"--screenshot={OUT}",
                        source.as_uri()], check=True, capture_output=True, timeout=120)
    v = hashlib.sha256(OUT.read_bytes()).hexdigest()[:10]
    index = SITE / "index.html"
    html = index.read_text(encoding="utf-8")
    marked = re.sub(r'(<meta property="og:image" content="[^"?]*social\.png)(\?v=[0-9a-f]*)?"', rf'\1?v={v}"', html)
    if 'social.png?v=' not in marked:
        raise SystemExit("website/index.html has no og:image for social.png to mark.")
    if marked != html:
        index.write_text(marked, encoding="utf-8", newline="")
    print(f"{OUT.relative_to(ROOT)} drawn; og:image marked ?v={v}")


if __name__ == "__main__":
    main()
