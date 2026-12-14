/* Launch the packaged executable itself, not a browser pointed at a URL.
 * This is also run against the extracted/installed payload of each installer. */
'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const {_electron} = require('playwright-core');
const runtime = require('../runtime.json');
const pkg = require('../package.json');

const binary = path.resolve(process.argv[2] || '');
const full = process.argv.includes('--full');
const headless = process.argv.includes('--headless');
const walk = fs.readFileSync(path.join(__dirname, '../../tests/fixtures/campaign_guanyu_247510_warlords.txt'), 'utf8')
  .trim().split(/\r?\n/).slice(1,304);
const failures = [];

async function launch(dir){
  const profile = path.join(dir,'profile');
  const app = await _electron.launch({
    executablePath:binary,
    chromiumSandbox:true, timeout:30000,
    args:['--user-data-dir='+profile, ...(headless?['--ozone-platform=headless','--disable-gpu']:[])]
  });
  try{
    const p = await app.firstWindow({timeout:25000});
    if(headless){
      await app.evaluate(({BrowserWindow})=>BrowserWindow.getAllWindows()[0].setContentSize(1320,800));
    }
    p.setDefaultTimeout(12000);
    p.on('pageerror', e => failures.push(e.message));
    p.on('request', r => { if(/^https?:/.test(r.url())) failures.push('remote: '+r.url()); });
    await p.getByTestId('new').waitFor();
    const env = await app.evaluate(({app,BrowserWindow})=>{
      const window=BrowserWindow.getAllWindows()[0];
      const prefs=window.webContents.getLastWebPreferences();
      return {packaged:app.isPackaged, name:app.name, data:app.getPath('userData'),
        origin:window.webContents.getURL(), version:app.getVersion(), electron:process.versions.electron,
        sandbox:prefs.sandbox, contextIsolation:prefs.contextIsolation, node:prefs.nodeIntegration};
    });
    assert.equal(env.packaged,true);
    assert.equal(env.name,pkg.productName);
    assert.equal(env.version,pkg.version);
    assert.equal(env.electron,runtime.version);
    assert.equal(env.origin,'tks://campaign/');
    assert.equal(fs.realpathSync(env.data),fs.realpathSync(profile));
    assert.deepEqual([env.sandbox,env.contextIsolation,env.node],[true,true,false]);
    assert.deepEqual(await p.evaluate(() => [typeof require,typeof process,typeof Buffer]),
      ['undefined','undefined','undefined']);
    await p.locator('h1 img').evaluate(img=>img.decode());
    assert.ok(await p.evaluate(async()=>{
      const faces=await document.fonts.load('16px "Noto Sans SC Variable"', '三国登塔录关羽');
      return faces.length>0 && faces.every(font=>font.status==='loaded');
    }), 'Offline Chinese fallback typeface unavailable');
    const g=p.locator('#game');
    const idle=()=>p.locator('#game[aria-busy=false]').waitFor({state:'attached'});
    const state=async()=>{await idle();return g.evaluate(n=>({...n.dataset}));};
    const hit=async id=>{
      await idle();
      const panel=await p.locator('#drawer').isVisible()?'#drawer':'#game';
      await p.locator(panel).getByTestId(id).click();
      await idle();
    };
    const check=async expected=>{
      const now=await state();
      for(const [key,value] of Object.entries(expected)){
        assert.equal(now[key],String(value),JSON.stringify({expected,now}));
      }
      assert.equal(now.saved,'true');
      assert.equal(now.storage,'idb');
    };
    const act=async n=>{
      const [op,i,target]=walk[n-1].split(/\s+/);
      if(op==='play'||op==='use'){
        if(target!==(await state()).target) await hit('enemy-'+target);
        await hit((op==='play'?'card-':'potion-')+i);
        await check({revision:n-1});
        if(n===4){ // H also works over a selected card without cancelling it.
          await p.keyboard.press('h');
          await p.locator('#drawer[data-panel="help"]').waitFor();
          await p.keyboard.press('Escape');
          await p.locator('#drawer').waitFor({state:'hidden'});
          await check({phase:'combat',revision:n-1});
        }
        await hit(op);
      }else{
        await hit(op==='choose'?'choice-'+i:op);
        if(await p.getByTestId('confirm').isVisible())await hit('confirm');
      }
      await check({revision:n});
    };
    return {app,p,hit,check,act};
  }catch(e){await app.close();throw e;}
}

async function run(dir){
  const save = path.join(dir,'test-export.json');
  {
    const {app,p,hit,check,act}=await launch(dir);
    try{
      await hit('new'); await hit('hero-guanyu'); await hit('difficulty-warlords');
      await p.getByTestId('seed').fill('247510'); await hit('start');
      await check({phase:'map',revision:0,hero:'guanyu',seed:247510});
      for(let i=1;i<=4;i++)await act(i);
      await check({phase:'combat',revision:4,floor:2});
      assert.ok(await p.locator('.actor img, .hand .card img').evaluateAll(async imgs=>{
        await Promise.all(imgs.map(im=>im.decode()));
        return imgs.length>=3;
      }), 'Expected decoded portraits and cards');
      await hit('menu'); await hit('save'); await hit('save-0'); await hit('close');
      // In the isolated test profile only, choose a temp file instead of
      // waiting for a human in the OS save dialog. Exercise the real Blob link.
      await app.evaluate(({session},out)=>{
        session.defaultSession.once('will-download',(event,item)=>{
          if(!event.defaultPrevented) item.setSavePath(out);
        });
      },save);
      await hit('menu'); await hit('export');
      for(let i=0;i<100 && !fs.existsSync(save);i++)await p.waitForTimeout(40);
      assert.ok(fs.existsSync(save),'The game did not export its local JSON');
      const object=JSON.parse(fs.readFileSync(save,'utf8'));
      assert.equal(object.revision,4);
      await hit('close');
      await act(5);
    }finally{await app.close();}
  }
  {
    const {app,p,hit,check,act}=await launch(dir);
    try{
      await hit('continue');
      await check({phase:'combat',revision:5});
      await hit('menu'); await hit('load'); await hit('load-0'); await hit('confirm');
      await check({phase:'combat',revision:4});
      await hit('menu');
      await p.getByTestId('import').setInputFiles(save);
      await hit('confirm'); await check({phase:'combat',revision:4});
      const count=full?303:7;
      for(let i=5;i<=count;i++)await act(i);
      if(full)await check({phase:'won',floor:40,hp:121,gold:253,score:5422});
      await hit('menu'); await hit('verify');
      assert.match(await p.locator('#drawer').innerText(),new RegExp(count+' 步'));
      await hit('close');
      if(process.env.TKS_SCREENSHOT) await p.screenshot({path:path.resolve(process.env.TKS_SCREENSHOT)});
      assert.deepEqual(failures,[]);
      console.log('Verified packaged Electron',runtime.version,process.platform,process.arch,
        '| native restart, import/export, save slots, images, sandbox | actions:',count);
    }finally{await app.close();}
  }
}

(async()=>{
  assert.ok(fs.statSync(binary).isFile(),'Provide an installed application executable');
  const dir=fs.mkdtempSync(path.join(os.tmpdir(),'tks-isolated-'));
  try{await run(dir);}finally{fs.rmSync(dir,{recursive:true,force:true,maxRetries:3});}
})().catch(e=>{console.error(e,failures);process.exitCode=1;});
