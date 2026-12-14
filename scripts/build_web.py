#!/usr/bin/env python3
"""Build the static website and portable, offline HTML. No npm runtime needed."""
from __future__ import annotations

import base64
import hashlib
import json
import math
import os
from pathlib import Path
import re
import shutil
import struct
import subprocess
import zlib

ROOT = Path(__file__).resolve().parents[1]
SRC = ROOT / "web"
DIST = ROOT / "dist"
TARGET = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")).resolve()
WASM = TARGET / "wasm32-unknown-unknown" / "release" / "tks_web.wasm"


def icon(size: int) -> bytes:
    """Paint the seal using the standard library, including its own PNG wrapper."""
    gold = bytes.fromhex("ffdc91")
    def pixel(x, y):
        r = math.hypot(x, y)
        if .727 < r < .75:
            return gold
        if r > .68:
            return bytes.fromhex("081d21")
        if abs(x) < .015 and -.55 < y < -.33:
            return gold
        for n in range(3):
            w = .25 + .065*n
            top = -.39 + n*.223
            if (abs(x) <= w and top+abs(x)/w*.118 < y < top+.155-.044*(abs(x)/w)**4 or
                    top+.12 < y <= top+.231 and w*.46 < abs(x) < w*.63):
                return gold
        if y > .27 and y < .35 and abs(x)<.43:
            return gold
        return bytes((159+int(16*y), 56+int(8*y), 33))
    def chunk(name, data):
        return (struct.pack(">I",len(data)) + name + data +
                struct.pack(">I",zlib.crc32(name+data)))
    raw = b''.join(b'\0'+b''.join(pixel((x+.5)*2/size-1, (y+.5)*2/size-1)
        for x in range(size)) for y in range(size))
    return (b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR',struct.pack('>IIBBBBB',size,size,8,2,0,0,0))
            +chunk(b'IDAT',zlib.compress(raw,9))+chunk(b'IEND',b''))


def encoded(data: bytes) -> str:
    return base64.b64encode(data).decode("ascii")


def build(dist=DIST, *, offline=True):
    """Write one self-contained site. The desktop target supplies a fresh dist."""
    os.chdir(ROOT)
    out = dist / "web"
    env = dict(os.environ)
    # Avoid embedding user home and absolute checkout paths in release panics.
    # Cargo's unit separator keeps spaces in OS and workspace paths intact.
    cargo_home = Path(env.get("CARGO_HOME", Path.home() / ".cargo")).resolve()
    encoded_flags = env.get("CARGO_ENCODED_RUSTFLAGS", "")
    flags = encoded_flags.split("\x1f") if encoded_flags else env.get("RUSTFLAGS", "").split()
    flags.extend([f"--remap-path-prefix={ROOT}=tks",
                  f"--remap-path-prefix={cargo_home}=cargo"])
    env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(flags)
    subprocess.run(["cargo", "build", "--locked", "--release",
        "--target", "wasm32-unknown-unknown", "--manifest-path",
        "web/engine/Cargo.toml", "--target-dir", str(TARGET)], check=True, env=env)
    out.mkdir(parents=True, exist_ok=True)
    html = (SRC / "index.html").read_text(encoding="utf-8")
    scripts = re.findall(r'<script src="\./([\w-]+\.js)"></script>',html)
    files = ["index.html", "title.svg", "ui.css", "app.webmanifest", *scripts]
    for name in files:
        shutil.copyfile(SRC / name, out / name)
    shutil.copyfile(WASM, out / WASM.name)
    files.append(WASM.name)
    for n in [192,512]:
        name=f"icon-{n}.png"
        (out / name).write_bytes(icon(n))
        files.append(name)

    sw=(SRC / "sw.js").read_text(encoding="utf-8")
    digest=hashlib.sha256(sw.encode())
    for name in files:
        digest.update(name.encode())
        digest.update((out / name).read_bytes())
    (out / "sw.js").write_text(sw.replace("__FILES__", json.dumps(files)).replace(
        "__HASH__", digest.hexdigest()[:18]), encoding="utf-8")

    print(f"Static site: {out} ({digest.hexdigest()[:18]})")
    if not offline:
        return

    portable=re.sub(r'<link rel="(manifest|icon|apple-touch-icon)"[^>]+>','',html)
    portable=portable.replace('<link rel="stylesheet" href="./ui.css">',
        '<style>\n'+(SRC/"ui.css").read_text(encoding="utf-8")+'\n</style>')
    portable=portable.replace('src="title.svg"', 'src="data:image/svg+xml;base64,'+
        encoded((SRC/"title.svg").read_bytes())+'"')
    portable=portable.replace("<!-- ENGINE -->",
        '<script type="application/wasm" id="engine-bytes">'+encoded(WASM.read_bytes())+'</script>')
    for name in scripts:
        code=(SRC/name).read_text(encoding="utf-8")
        if '</script' in code.lower():
            raise ValueError(f"{name}: inline script boundary")
        portable=portable.replace(f'<script src="./{name}"></script>',f'<script>\n{code}\n</script>')
    file=dist / "三国登塔录.html"
    file.write_text(portable,encoding="utf-8")
    print(f"Offline: {file} ({file.stat().st_size:,} bytes)")


if __name__ == "__main__":
    build()
