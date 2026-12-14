// Thin packaging layer. The stock Electron runtime is checksum-pinned by
// scripts/build_desktop.py before this helper sees it. No application code
// or platform binaries are downloaded by the packager.
import {packager} from '@electron/packager';
import {readFile, writeFile} from 'node:fs/promises';
import {dirname, join} from 'node:path';

const [stage, out, cache, platform, arch, icon] = process.argv.slice(2);
const pkg = JSON.parse(await readFile(new URL('./package.json', import.meta.url)));
const runtime = JSON.parse(await readFile(new URL('./runtime.json',import.meta.url)));
if(!Object.hasOwn(runtime.sha256,platform+'-'+arch)) throw Error('Unsupported target');

const installs = await packager({
  // Isolate build scratch space from other simultaneous platform builds.
  dir: stage, out, tmpdir:dirname(stage), name: pkg.productName, appVersion: pkg.version,
  executableName: pkg.name, appBundleId:'io.github.jackson-heylion.sanguo-dengta',
  electronVersion:runtime.version, electronZipDir:cache, platform, arch,
  appCategoryType:'public.app-category.card-games', darwinDarkModeSupport:true,
  win32metadata:{CompanyName:'Three Kingdoms Spire Reborn', ProductName:pkg.productName},
  asar:true, prune:false, overwrite:true, icon,
  // Never modify or re-sign the upstream macOS framework. There are no
  // signing identities, entitlements, notarization or store uploads here.
  asarIntegrityDigest:platform !== 'darwin'
});
if(installs.length!==1) throw Error('Expected one native application');
await writeFile(join(out, 'build.json'), JSON.stringify({directory:installs[0],platform,arch},null,2));
