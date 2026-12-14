'use strict';

// No local HTTP server, renderer-side Node privileges, preload or IPC bridge.
// The supplied HTML/WASM uses an application origin with persistent storage.
const {app, BrowserWindow, dialog, Menu, protocol, session, nativeImage, screen} = require('electron');
const fs = require('node:fs');
const path = require('node:path');
const {createHash} = require('node:crypto');
const {productName} = require('./package.json');
const {serve, origin} = require('./origin.cjs');

app.setName(productName);
if(process.platform === 'win32') app.setAppUserModelId('io.github.jackson-heylion.sanguo-dengta');
protocol.registerSchemesAsPrivileged([
  {scheme:'tks', privileges:{standard:true, secure:true, supportFetchAPI:true}}
]);

let main = null;
let assets;
function loadAssets(){
  const files = new Map();
  for(const [file, expected] of Object.entries(require('./assets.json'))){
    if(!/^[a-z0-9_.-]+$/.test(file)) throw new Error('无效资源名');
    const data = fs.readFileSync(path.join(__dirname, 'web', file));
    if(createHash('sha256').update(data).digest('hex') !== expected){
      throw new Error('资源校验失败：' + file);
    }
    files.set(file, data);
  }
  return files;
}

function installProtocol(){
  assets = loadAssets();
  protocol.handle('tks', request => serve(assets, request));
  const local = session.defaultSession;
  local.setPermissionCheckHandler(() => false);
  local.setPermissionRequestHandler((_contents, _permission, callback) => callback(false));
  local.webRequest.onBeforeRequest({
    urls:['http://*/*','https://*/*','ws://*/*','wss://*/*','file://*/*']
  }, (_request, callback) => callback({cancel:true}));
  local.on('will-download', (event, item, source) => {
    const file = item.getFilename();
    if(source !== main?.webContents || !item.getURL().startsWith('blob:'+origin)
      || !/^三国登塔录-[^/\\:*?"<>|]+\.json$/u.test(file) || item.getMimeType() !== 'application/json'){
      event.preventDefault();
      return;
    }
    // Ask where to put an export. Never overwrite a player file by default.
    item.setSaveDialogOptions({
      title:'导出存档',defaultPath:path.join(app.getPath('downloads'), file),
      filters:[{name:'战役与战功簿',extensions:['json']}]
    });
  });
}

function installMenu(){
  const mac = process.platform === 'darwin';
  app.setAboutPanelOptions({
    applicationName:productName, applicationVersion:app.getVersion(),
    version:'', copyright:'单人卡牌战役 · 离线桌面版'
  });
  const menu = [
    {label:productName, submenu:[
      {role:'about',label:'关于'+productName},
      ...mac ? [{type:'separator'},{role:'hide',label:'隐藏窗口'},{role:'unhide',label:'显示全部'}] : [],
      {type:'separator'},{role:'quit',label:'退出游戏'}
    ]},
    {label:'编辑',submenu:[
      {role:'undo',label:'撤销文字输入'},{role:'redo',label:'重做文字输入'},{type:'separator'},
      {role:'cut',label:'剪切'},{role:'copy',label:'复制'},{role:'paste',label:'粘贴'},
      {role:'selectAll',label:'全选'}
    ]},
    {label:'视图',submenu:[
      {role:'resetZoom',label:'实际大小'},{role:'zoomIn',label:'放大'},{role:'zoomOut',label:'缩小'},
      {type:'separator'},{role:'togglefullscreen',label:'全屏',accelerator:mac?'Ctrl+Command+F':'F11'},
      {role:'minimize',label:'最小化'},{role:'close',label:'关闭窗口'}
    ]},
    {label:'帮助',submenu:[{
      label:'操作与存档',accelerator:'F1',
      click:() => dialog.showMessageBox({
        type:'info',title:productName,message:'先看目标，再选牌和敌将',
        detail:'数字键选牌，T 换目标，Enter 出牌，E 结束回合，P 看牌堆，H 看玩法。Esc 取消选择或打开菜单。\n\n进度仅保存在当前系统用户的本机资料中。换设备、切换网页版或卸载前，请在菜单中导出战役 JSON。',
        buttons:['知道了']
      })
    }]}
  ];
  Menu.setApplicationMenu(Menu.buildFromTemplate(menu));
}

function showWindow(){
  if(main && !main.isDestroyed()){
    if(main.isMinimized()) main.restore();
    main.show(); main.focus();
    return;
  }
  // Virtual displays and reconnects can briefly report a 1×1 work area.
  const work = screen.getPrimaryDisplay().workAreaSize;
  const area = work.width>=320 && work.height>=240 ? work : {width:1180,height:720};
  const win = new BrowserWindow({
    title:productName, backgroundColor:'#081d21', show:false,
    width:Math.min(area.width,1440), height:Math.min(area.height,900),
    minWidth:Math.min(area.width,580), minHeight:Math.min(area.height,420),
    icon:nativeImage.createFromBuffer(assets.get('icon-512.png')),
    autoHideMenuBar:process.platform !== 'darwin',
    webPreferences:{nodeIntegration:false, contextIsolation:true, sandbox:true, webSecurity:true,
      webviewTag:false, allowRunningInsecureContent:false, navigateOnDragDrop:false}
  });
  main = win;
  const wc = win.webContents;
  wc.setWindowOpenHandler(() => ({action:'deny'}));
  for(const event of ['will-navigate','will-redirect','will-attach-webview']){
    wc.on(event, e => e.preventDefault());
  }
  wc.on('will-prevent-unload', event => {
    const result = dialog.showMessageBoxSync(win,{
      type:'warning', title:productName, message:'本局有尚未保存的进度。',
      detail:'可回到游戏，等待保存完成或手动导出战役。直接关闭可能丢失进度。',
      buttons:['回到游戏','仍然关闭'], defaultId:0, cancelId:0
    });
    if(result === 1) event.preventDefault();
  });
  win.once('ready-to-show', () => win.show());
  win.on('closed', () => { if(main===win) main=null; });
  wc.on('render-process-gone', (_event, details) => {
    if(details.reason==='clean-exit'||win.isDestroyed())return;
    const choice = dialog.showMessageBoxSync(win,{
      type:'error', title:productName, message:'战役窗口已中断。',
      detail:'重新打开后可从上一次保存的进度继续。',buttons:['重新打开','退出'],cancelId:1
    });
    if(choice===0) wc.reload(); else win.destroy();
  });
  win.loadURL(origin).catch(fatal);
}

function fatal(error){
  dialog.showErrorBox(productName, '启动失败，请重新安装完整的游戏包。\n'+error.message);
  app.exit(1);
}
function acquireProfile(){
  if(process.platform !== 'linux') return app.requestSingleInstanceLock();
  // Linux desktops can disallow Unix-domain listeners. Lock a separate, empty
  // local file instead. The OS releases the lock even after a crash; the game
  // itself remains stored by the unmodified IndexedDB adapter.
  const {DatabaseSync} = require('node:sqlite');
  const dir = app.getPath('userData');
  fs.mkdirSync(dir,{recursive:true});
  const marker = new DatabaseSync(path.join(dir,'campaign-window.sqlite'));
  try{
    marker.exec('BEGIN EXCLUSIVE');
  }catch(error){
    marker.close();
    if(error.errcode===5) return false; // SQLITE_BUSY: a window already owns it
    throw error;
  }
  app.once('will-quit',() => marker.close());
  return true;
}
if(!acquireProfile()){
  app.quit();
}else{
  app.on('second-instance', () => { if(assets) showWindow(); });
  app.whenReady().then(() => {
    installProtocol();
    installMenu();
    showWindow();
    app.on('activate',showWindow);
  }).catch(fatal);
  app.on('window-all-closed', () => { if(process.platform !== 'darwin') app.quit(); });
}
