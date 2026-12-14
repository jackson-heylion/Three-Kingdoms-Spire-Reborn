/* End-to-end checks use only the shipped UI, a temporary browser profile,
 * and the published CLI walkthrough. Requires Playwright for tests only. */
'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const http = require('node:http');
const path = require('node:path');
const {pathToFileURL} = require('node:url');
const playwright = require('playwright');

const root = path.resolve(__dirname, '../..');
const dir = path.join(root, 'dist/web');
const portable = pathToFileURL(path.join(root, 'dist/三国登塔录.html')).href;
const script = fs.readFileSync(path.join(root, 'tests/fixtures/campaign_guanyu_247510_warlords.txt'), 'utf8')
  .trim().split(/\r?\n/);
const engine = process.env.TKS_BROWSER || 'chromium';
const errors = [];
const media = {
  '.html':'text/html; charset=utf-8', '.wasm':'application/wasm', '.png':'image/png',
  '.webmanifest':'application/manifest+json', '.js':'text/javascript; charset=utf-8',
  '.svg':'image/svg+xml', '.css':'text/css; charset=utf-8'
};

// A subpath catches accidental root-absolute URLs before deployment.
const files = new Map(fs.readdirSync(dir).map(name => ['/play/'+name, path.join(dir, name)]));
files.set('/play/', files.get('/play/index.html'));
const host = http.createServer((req, res) => {
  const file = files.get(req.url.split('?')[0]);
  if (!file) return res.writeHead(404).end();
  res.writeHead(200, {'Content-Type':media[path.extname(file)], 'Cache-Control':'no-store'});
  fs.createReadStream(file).pipe(res);
});

async function player(browser, url, width, height, reducedMotion='reduce') {
  const touch = width < 1000;
  const ctx = await browser.newContext({
    viewport:{width, height}, hasTouch:touch, locale:'zh-CN', reducedMotion,
    ...(engine === 'firefox' ? {} : {isMobile:touch})
  });
  const p = await ctx.newPage();
  p.setDefaultTimeout(12000);
  p.on('pageerror', err => errors.push(err.message));
  p.on('request', req => {
    const u = new URL(req.url());
    if (/^https?:$/.test(u.protocol) && u.origin !== new URL(url).origin) errors.push(req.url());
  });
  const active = async () => p.locator('#game[aria-busy="false"]').waitFor({state:'attached'});
  const state = async () => {
    await active();
    return p.locator('#game').evaluate(el => ({...el.dataset}));
  };
  const at = async expected => {
    const current = await state();
    for (const [name, value] of Object.entries(expected))
      assert.equal(current[name], String(value), JSON.stringify({expected, current}));
    const extra = await p.evaluate(() => document.documentElement.scrollWidth - innerWidth);
    assert.ok(extra <= 1, 'page overflows by '+extra+' px at '+width+'×'+height+' '+current.phase);
  };
  const hit = async id => {
    await active();
    const scope = await p.locator('#drawer').isVisible() ? '#drawer' : '#game';
    const button = p.locator(scope).getByTestId(id);
    assert.ok(await button.isEnabled(), 'disabled: '+id+' '+JSON.stringify(await state()));
    if (touch) await button.tap();
    else await button.click();
    await active();
  };
  const confirm = async () => {
    if (await p.getByTestId('confirm').isVisible()) await hit('confirm');
  };
  const begin = async (hero, difficulty) => {
    await hit('new');
    await at({phase:'setup'});
    await hit('hero-'+hero);
    await hit('difficulty-'+difficulty);
    await p.getByTestId('seed').fill('247510');
    await hit('start');
    await confirm();
    await at({hero, phase:'map', revision:0, seed:'247510'});
  };
  await p.goto(url);
  await at({phase:'start'});
  return {ctx, p, hit, at, state, begin, confirm};
}

// The game is never patched: observe the user-facing callouts and visible
// counters during a two-hit enemy turn, including the instant before impact.
async function exchanges(browser, url) {
  const {ctx, p, at, hit} = await player(browser, url, 390, 844, 'no-preference');
  p.on('console', m => { if (m.text().includes('演出已跳过')) errors.push(m.text()); });
  await hit('new'); await hit('hero-guanyu'); await hit('mode-custom');
  await p.getByTestId('seed').fill('1');
  await hit('start'); await hit('choice-1');
  await at({phase:'combat', revision:1, hp:80, turn:1});
  const fx=p.getByTestId('combat-fx');
  const skip=p.getByTestId('skip-combat');
  const actor=p.getByTestId('commander-info');
  const hp=p.locator('.life .current-hp');
  const end=async()=>{
    await hit('end');
    await p.locator('#drawer').getByTestId('confirm').tap();
    await fx.waitFor();
  };
  await hit('card-2');
  assert.equal(await fx.count(),0); // preview does not play
  await p.getByTestId('play').tap();
  await fx.waitFor();
  assert.equal(await fx.getAttribute('data-side'),'player');
  assert.match(await fx.innerText(),/突刺/);
  await at({revision:2, hp:80, turn:1});
  assert.match(await p.getByTestId('enemy-1').innerText(),/16\/23/);
  await end();
  assert.equal(await fx.getAttribute('data-side'),'enemy');
  assert.match(await fx.innerText(),/黄巾弓手.*关羽/s);
  assert.match(await fx.innerText(),/护甲挡 3/);
  assert.ok(await p.locator('#game').evaluate(el=>el.inert));
  await p.keyboard.press('e'); // no second turn
  await p.keyboard.press('h'); // no other UI during a hit
  assert.equal(await p.locator('#drawer').isVisible(),false);
  await actor.locator('.intent').filter({hasText:'护甲 1'}).waitFor();
  assert.equal(await hp.innerText(),'80');
  await fx.filter({hasText:'护甲挡 1'}).waitFor();
  await at({revision:3, hp:78, turn:2});
  assert.equal(await hp.innerText(),'78');
  assert.equal(await fx.count(),0);
  await hit('events');
  assert.match(await p.locator('#drawer').innerText(),/护甲挡 3.*未伤体力.*护甲挡 1.*体力 −2/s);
  await hit('close');
  await end(); await skip.tap();
  await at({revision:4, hp:71, turn:3});
  await end(); await p.keyboard.press('Escape');
  await at({revision:5, hp:64, turn:4});
  assert.equal(await p.locator('#drawer').isVisible(),false);
  await end(); await p.reload(); await hit('continue');
  await at({revision:6, hp:58, turn:5});
  assert.equal(await fx.count(),0);
  assert.equal(await p.getByTestId('combat-summary').count(),0); // no stale replay
  await hit('menu'); await hit('settings'); await hit('pref-motion'); await hit('close');
  await hit('end'); await hit('confirm');
  await at({revision:7, hp:58, turn:6});
  assert.equal(await fx.count(),0);
  assert.match(await p.getByTestId('combat-summary').innerText(),/聚势.*武勇/s);
  await ctx.close();
  console.log('Card → double hit · live HP/armor · reentry · skip · reload · reduced motion');
}

async function campaign(browser, url) {
  const {ctx, p, hit, at, state, begin, confirm} = await player(browser, url, 1360, 768);
  assert.equal(script[0], 'campaign guanyu 247510 warlords');
  assert.deepEqual(script.slice(304), ['verify', 'history-audit json', 'verify-events', 'quit']);
  await begin('guanyu', 'warlords');
  const phases = new Set();
  for (let rev = 1; rev <= 303; rev++) {
    const [op, i, target] = script[rev].trim().split(/\s+/);
    const current = await state();
    phases.add(current.phase);
    if (op === 'play' || op === 'use') {
      if (target && current.target !== target) await hit('enemy-'+target);
      await hit((op === 'play' ? 'card-' : 'potion-')+i);
      await at({revision:rev-1}); // preview never commits
      await hit(op);
    } else {
      assert.ok(['choose','end','assault'].includes(op), 'unhandled: '+script[rev]);
      await hit(op === 'choose' ? 'choice-'+i : op);
      await confirm();
    }
    await at({revision:rev, saved:true});
    if (rev === 3) assert.equal(await p.locator('#notice').textContent(), '');
    if (rev === 4 || rev === 158) {
      const {phase, floor, hp, gold} = await state();
      await p.reload();
      await hit('continue');
      await at({phase, floor, hp, gold, revision:rev});
    }
  }
  await at({phase:'won', floor:40, hp:121, gold:253, score:5422});
  await hit('menu'); await hit('verify');
  assert.match(await p.locator('#drawer').innerText(), /303 步/);
  await hit('close'); await hit('review'); await hit('prev-step');
  await at({phase:'won', revision:303});
  await ctx.close();
  console.log('303 moves · 40 floors · 5422 points · phases:', [...phases].join(', '));
}

async function mobile(browser, url) {
  const {ctx, p, hit, at, begin, confirm} = await player(browser, url, 320, 568);
  await begin('guanyu', 'warlords');
  await hit('menu'); await hit('save'); await hit('save-0'); await hit('close');
  await hit('choice-2'); await hit('choice-1'); await hit('choice-1');
  await at({phase:'combat', revision:3});
  const downloading = p.waitForEvent('download');
  await hit('menu'); await hit('export');
  const download = await downloading;
  const save = fs.readFileSync(await download.path());
  await hit('load'); await hit('load-0'); await hit('confirm');
  await at({phase:'map', revision:0});
  await hit('menu');
  await p.getByTestId('import').setInputFiles({name:'bad.json', mimeType:'application/json', buffer:Buffer.from('not JSON')});
  await hit('confirm'); await at({phase:'map', revision:0});
  assert.ok((await p.locator('#panel-status').innerText()).length > 0);
  await p.getByTestId('import').setInputFiles({name:'flight.json', mimeType:'application/json', buffer:save});
  await hit('confirm');
  await at({phase:'combat', revision:3});
  await hit('card-4'); await hit('play');
  await at({revision:4, saved:true});
  if (engine === 'chromium') {
    await p.waitForFunction(() => navigator.serviceWorker.controller !== null);
    await ctx.setOffline(true);
    await p.reload(); await hit('continue');
    await at({phase:'combat', revision:4});
  }
  await hit('menu'); await hit('home'); await begin('sun', 'destiny');
  await hit('choice-1');
  for (let i=0; i<4; i++) { await hit('end'); await confirm(); }
  await at({phase:'lost', revision:5, floor:1, hp:28});
  await ctx.close();
  console.log('320 px touch · slots · JSON round trip · invalid import · objective defeat');
}

async function singleFile(browser) {
  const {ctx, p, hit, at, begin} = await player(browser, portable, 390, 844);
  await begin('guanyu', 'warlords');
  const help = async revision => {
    await p.keyboard.press('h');
    await p.locator('#drawer[data-panel="help"]').waitFor();
    await p.keyboard.press('Escape');
    await p.locator('#drawer').waitFor({state:'hidden'});
    await at({revision});
  };
  await help(0);
  await hit('choice-2'); await hit('choice-1'); await hit('choice-1');
  await p.setViewportSize({width:844, height:390});
  await at({phase:'combat', revision:3});
  await help(3);
  await hit('card-4');
  await help(3);
  await hit('play');
  await at({phase:'combat', revision:4});
  await p.keyboard.press('p'); await p.locator('#drawer[data-panel="piles"]').waitFor();
  await p.keyboard.press('h'); // Never replace an existing sheet.
  assert.equal(await p.locator('#drawer').getAttribute('data-panel'), 'piles');
  await p.keyboard.press('Escape'); await p.locator('#drawer').waitFor({state:'hidden'});
  await ctx.close();
  console.log('390 px · rotate to 844 px · offline single file · H/Esc, selection and piles hotkeys');
}

(async () => {
  assert.ok(['chromium', 'webkit', 'firefox'].includes(engine));
  const browser = await playwright[engine].launch({executablePath:process.env.TKS_BROWSER_PATH || undefined});
  try {
    await new Promise(resolve => host.listen(0, '127.0.0.1', resolve));
    const url = 'http://127.0.0.1:'+host.address().port+'/play/';
    await exchanges(browser, url);
    await singleFile(browser);
    await mobile(browser, url);
    await campaign(browser, url);
    assert.deepEqual(errors, []);
    console.log(engine+' browser checks passed.');
  } finally {
    host.close();
    await browser.close();
  }
})().catch(err => {console.error(err, errors); process.exitCode=1;});
