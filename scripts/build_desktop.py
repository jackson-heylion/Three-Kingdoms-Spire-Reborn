#!/usr/bin/env python3
"""Build an unsigned, offline desktop package. No publishing or installation."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import urllib.request

sys.dont_write_bytecode = True
from build_web import ROOT, build as build_web, icon  # noqa: E402

APP = ROOT / 'desktop'
RUNTIME = json.loads((APP/'runtime.json').read_text(encoding='utf-8'))
PACKAGE = json.loads((APP/'package.json').read_text(encoding='utf-8'))
NAME = PACKAGE['name']
TITLE = PACKAGE['productName']
VERSION = PACKAGE['version']
CACHE = APP/'.cache'
OUTPUT = APP/'out'
FONT = APP/'node_modules/@fontsource-variable/noto-sans-sc'


def sha(path: Path) -> str:
    h = hashlib.sha256()
    with path.open('rb') as f:
        for block in iter(lambda: f.read(1024*1024), b''):
            h.update(block)
    return h.hexdigest()


def runtime(target: str):
    """Verify before extraction, including on a warm or pre-populated cache."""
    version = RUNTIME['version']
    expected = RUNTIME['sha256'][target]
    file = CACHE / f'electron-v{version}-{target}.zip'
    if not file.exists():
        url = f'https://github.com/electron/electron/releases/download/v{version}/{file.name}'
        with tempfile.TemporaryDirectory(dir=CACHE) as temp:
            download = Path(temp)/file.name
            print(f'Fetching Electron {version} for {target}', flush=True)
            with urllib.request.urlopen(url, timeout=180) as response, download.open('wb') as out:
                shutil.copyfileobj(response, out)
            if sha(download) != expected:
                raise RuntimeError('Electron download did not match the pinned SHA-256')
            download.replace(file)
    elif sha(file) != expected:
        raise RuntimeError(f'Unexpected runtime in cache: {file}; replace it with the verified release')


def icons(dest: Path):
    """Reuse the web seal at native sizes; no image tooling or network fonts."""
    pngs = {n:icon(n) for n in (16, 32, 48, 64, 128, 256, 512)}
    (dest/'seal.png').write_bytes(pngs[512])
    images = [16, 32, 48, 64, 128, 256]
    head = struct.pack('<HHH', 0, 1, len(images))
    offset = len(head) + 16*len(images)
    for n in images:
        head += struct.pack('<BBBBHHII', n % 256, n % 256, 0, 0, 1, 32, len(pngs[n]), offset)
        offset += len(pngs[n])
    (dest/'seal.ico').write_bytes(head+b''.join(pngs[n] for n in images))
    chunks = b''.join(code+struct.pack('>I', 8+len(pngs[n]))+pngs[n]
                      for code,n in [(b'icp4',16), (b'icp5',32), (b'icp6',64),
                                     (b'ic07',128), (b'ic08',256), (b'ic09',512)])
    (dest/'seal.icns').write_bytes(b'icns'+struct.pack('>I', 8+len(chunks))+chunks)


def fonts(web: Path):
    """Package local fallback glyphs for PCs that lack Chinese system fonts."""
    rules = (FONT/'index.css').read_text(encoding='utf-8')
    assets = re.findall(r'url\(\./files/([a-z0-9.-]+\.woff2)\)', rules)
    if not assets or len(assets) != rules.count('url('):
        raise RuntimeError('Unexpected local font stylesheet')
    for name in assets:
        shutil.copyfile(FONT/'files'/name, web/name)
    with (web/'ui.css').open('a', encoding='utf-8', newline='\n') as out:
        out.write('\n'+rules.replace('url(./files/', 'url(./'))


def notices(folder: Path):
    """Keep the game dependency and font notices next to the runtime license."""
    parts = ['Noto Sans SC · @fontsource-variable/noto-sans-sc',
             (FONT/'LICENSE').read_text(encoding='utf-8')]
    output = subprocess.check_output([
        'cargo','metadata','--offline','--locked','--manifest-path','web/engine/Cargo.toml',
        '--filter-platform','wasm32-unknown-unknown','--format-version=1'], cwd=ROOT)
    for crate in json.loads(output)['packages']:
        if crate['source'] is None:
            continue
        base = Path(crate['manifest_path']).parent
        parts.append(f"{crate['name']} {crate['version']}")
        primary = base/'LICENSE-MIT'
        if not primary.is_file():
            primary = base/'LICENSE'
        parts.append(primary.read_text(encoding='utf-8'))
        unicode_license = base/'LICENSE-UNICODE'
        if unicode_license.is_file():
            parts.append(unicode_license.read_text(encoding='utf-8'))
    (folder/'THIRD_PARTY_NOTICES.txt').write_text('\n\n'.join(parts), encoding='utf-8')


def assemble(stage: Path, os_name: str, arch: str, out: Path) -> Path:
    # Never glob the checkout or the developer's dist/. Only freshly built
    # static assets and the local protocol host are included in app.asar.
    source = stage/'source'
    build_web(source, offline=False)
    web = source/'web'
    fonts(web)
    shutil.copyfile(APP/'guard.js', web/'guard.js')
    page = web/'index.html'
    html = page.read_text(encoding='utf-8')
    if html.count('</body>') != 1:
        raise RuntimeError('Unexpected page template')
    page.write_text(html.replace('</body>', '<script src="./guard.js"></script>\n</body>'),
                    encoding='utf-8')
    files = {p.name:sha(p) for p in sorted(web.iterdir())}
    (source/'assets.json').write_text(json.dumps(files), encoding='utf-8')
    for name in ['main.cjs', 'origin.cjs']:
        shutil.copyfile(APP/name, source/name)
    pkg = {k:PACKAGE[k] for k in ('name','productName','version','main','description','license','private')}
    (source/'package.json').write_text(json.dumps(pkg, ensure_ascii=False), encoding='utf-8')
    icons(stage)
    icon_name = {'linux':'seal.png','win32':'seal.ico','darwin':'seal.icns'}[os_name]
    subprocess.run(['node', str(APP/'pack.mjs'), str(source), str(out), str(CACHE),
                    os_name, arch, str(stage/icon_name)], check=True)
    info = json.loads((out/'build.json').read_text(encoding='utf-8'))
    folder = Path(info['directory']).resolve()
    if folder.parent != out.resolve() or (info['platform'], info['arch']) != (os_name, arch):
        raise RuntimeError('Unexpected application directory')
    notices(folder)
    if os_name == 'darwin':
        resources = folder/f'{TITLE}.app'/'Contents/Resources'
        for filename in ('THIRD_PARTY_NOTICES.txt', 'LICENSE', 'LICENSES.chromium.html'):
            if (folder/filename).is_file():
                shutil.copyfile(folder/filename, resources/filename)
    return folder


def linux(folder: Path, stage: Path, dest: Path):
    pkg = stage/'debian'
    opt = pkg/'opt'/NAME
    shutil.copytree(folder, opt, symlinks=True)
    # Packager creates a private staging directory (0700). Installed files
    # belong to root, so normalize modes for regular desktop users. No setuid.
    for item in [opt, *opt.rglob('*')]:
        if not item.is_symlink():
            item.chmod(0o755 if item.is_dir() or item.stat().st_mode & 0o111 else 0o644)
    desc = pkg/'DEBIAN'
    desc.mkdir()
    size = sum((f.stat().st_size+1023)//1024 for f in opt.rglob('*') if f.is_file())
    (desc/'control').write_text(f'''Package: {NAME}
Version: {VERSION}
Architecture: amd64
Section: games
Priority: optional
Installed-Size: {size}
Maintainer: Three Kingdoms Spire Reborn <maintainers@example.invalid>
Depends: libc6 (>= 2.35), libgtk-3-0t64 | libgtk-3-0, libnss3, libnspr4, libxss1, libx11-6, libxcomposite1, libxdamage1, libxext6, libxfixes3, libxrandr2, libxkbcommon0, libdrm2, libgbm1, libasound2t64 | libasound2, libatk-bridge2.0-0t64 | libatk-bridge2.0-0, libatk1.0-0t64 | libatk1.0-0, libatspi2.0-0t64 | libatspi2.0-0, libcups2t64 | libcups2, libdbus-1-3, libpango-1.0-0, libcairo2, libxcb1
Recommends: fonts-noto-cjk
Description: Three Kingdoms deck-building campaign
 Single-player, offline Chinese strategy game powered by a Rust rules engine.
''', encoding='utf-8')
    share = pkg/'usr/share'
    launch = share/'applications'
    launch.mkdir(parents=True)
    (launch/f'{NAME}.desktop').write_text(f'''[Desktop Entry]
Type=Application
Name={TITLE}
GenericName=Three Kingdoms Spire Reborn
Comment=五幕山河，四十重关
Exec=/opt/{NAME}/{NAME}
Icon={NAME}
Terminal=false
Categories=Game;CardGame;
StartupWMClass={NAME}
''', encoding='utf-8')
    image = share/'icons/hicolor/512x512/apps'
    image.mkdir(parents=True)
    shutil.copyfile(stage/'seal.png', image/f'{NAME}.png')
    # Older dpkg-deb (including Ubuntu 22.04) rejects --threads-max; it
    # ignores this optional limit instead of aborting the whole installer.
    subprocess.run(['dpkg-deb','--root-owner-group','-Zxz','-z4',
                    '--build',str(pkg),str(dest)],check=True,
                   env={**os.environ, 'DPKG_DEB_THREADS_MAX':'2'})
    subprocess.run(['dpkg-deb','--field',str(dest),'Package','Version','Architecture'],check=True)


def mac(folder: Path, stage: Path, dest: Path):
    volume = stage/'volume'
    volume.mkdir()
    # ditto preserves the framework symlinks and original upstream binaries.
    subprocess.run(['ditto',str(folder/f'{TITLE}.app'),str(volume/f'{TITLE}.app')],check=True)
    for license_name in ('LICENSE','LICENSES.chromium.html'):
        if (folder/license_name).is_file():
            shutil.copyfile(folder/license_name, volume/license_name)
    (volume/'Applications').symlink_to('/Applications',target_is_directory=True)
    subprocess.run(['hdiutil','create','-ov','-format','UDZO','-volname',TITLE,
                    '-srcfolder',str(volume),str(dest)],check=True)
    subprocess.run(['hdiutil','verify',str(dest)],check=True)


def windows(folder: Path, stage: Path, dest: Path):
    nsis = shutil.which('makensis')
    if not nsis:
        installed = Path(os.environ.get('ProgramFiles(x86)', 'C:/Program Files (x86)'))/'NSIS/makensis.exe'
        if not installed.is_file():
            raise RuntimeError('NSIS 3 is required to create a Windows installer')
        nsis = str(installed)
    # Explicit uninstall list; never recursively remove an installation directory
    # that could also contain player files.
    paths = sorted(folder.rglob('*'),key=lambda f:len(f.parts),reverse=True)
    lines = []
    for f in paths:
        rel = str(f.relative_to(folder)).replace('/', '\\')
        if '$' in rel or '"' in rel or '\n' in rel:
            raise ValueError('Unexpected packaged filename')
        command = 'RMDir' if f.is_dir() else 'Delete'
        lines.append(f'{command} "$INSTDIR\\{rel}"')
    # Inline the generated whitelist: Windows makensis may resolve an
    # !include differently from the input files, even for "./remove.nsh".
    installer = stage/'installer.nsi'
    template = (APP/'installer.nsi').read_text(encoding='utf-8')
    marker = '  ; @REMOVE_GAME_FILES@'
    if template.count(marker) != 1:
        raise RuntimeError('Missing or ambiguous uninstall list marker')
    installer.write_text(template.replace(marker, '\n'.join(lines)), encoding='utf-8-sig')
    flag = '/' if sys.platform == 'win32' else '-'
    # Some Windows makensis builds decode /D arguments in the system code
    # page, turning Chinese paths into question marks. Use only ASCII relative
    # names on the command line. Keep the UI and shortcuts in Unicode.
    shutil.copytree(folder, stage/'payload')
    subprocess.run([nsis,flag+'V2',flag+'DVERSION='+VERSION,
                    flag+'DOUTPUT=sanguo-dengta.exe',installer.name],check=True,cwd=stage)
    (stage/'sanguo-dengta.exe').replace(dest)


def main():
    native = f"{sys.platform}-" + {'x86_64':'x64','amd64':'x64','arm64':'arm64','aarch64':'arm64'}.get(
        platform.machine().lower(), 'unknown')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--target',choices=sorted(RUNTIME['sha256']),default=native)
    parser.add_argument('--app-only',action='store_true',help='skip creation of an installer')
    args = parser.parse_args()
    if args.target not in RUNTIME['sha256']:
        parser.error('Unsupported native platform: '+native)
    if args.target.startswith('darwin-') and sys.platform != 'darwin' and not args.app_only:
        parser.error('Use a Mac to create and verify disk images.')
    os_name,arch = args.target.split('-')
    CACHE.mkdir(exist_ok=True)
    out = OUTPUT/args.target
    out.mkdir(parents=True,exist_ok=True)
    runtime(args.target)
    with tempfile.TemporaryDirectory(dir=CACHE) as directory:
        stage = Path(directory)
        folder = assemble(stage,os_name,arch,out)
        binary = {'linux':folder/NAME,'win32':folder/(NAME+'.exe'),
                  'darwin':folder/(TITLE+'.app')/'Contents/MacOS'/NAME}[os_name]
        if not binary.is_file():
            raise RuntimeError('Missing application binary: '+str(binary))
        print('App:',binary,flush=True)
        if not args.app_only:
            method,ext = {'linux':(linux,'deb'),'win32':(windows,'exe'),'darwin':(mac,'dmg')}[os_name]
            dest = out/f'{NAME}-{VERSION}-{args.target}.{ext}'
            method(folder,stage,dest)
            digest = sha(dest)
            (out/(dest.name+'.sha256')).write_text(f'{digest}  {dest.name}\n',encoding='ascii')
            print(f'{dest}: {digest}')


if __name__ == '__main__':
    main()
