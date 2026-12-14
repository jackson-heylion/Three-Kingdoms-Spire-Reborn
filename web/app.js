/* The sole write path is dispatch -> act -> accept. Everything else, including
 * previews, save inspection and replay navigation, leaves the live game intact. */
(() => {
  'use strict';
  const $=s=>document.querySelector(s), game=$('#game'),drawer=$('#drawer'),toast=$('#notice'),file=$('#import-file');
  const {btn,tool,esc}=Ink,ledger=SanGuoStore,audio=SanGuoSound,scene=SanGuoScene;
  const portable=!!$('#engine-bytes'),prefKey='sanguo-dengta:settings';
  const defaults={motion:matchMedia('(prefers-reduced-motion: reduce)').matches,sound:false,confirm:true,large:false,contrast:false,volume:46};
  let prefs={...defaults};
  try{
    const p=JSON.parse(localStorage.getItem(prefKey));
    for(const k of Object.keys(defaults))if(typeof p?.[k]===typeof defaults[k])prefs[k]=p[k];
  }catch{ /* Optional settings storage. */ }
  const s={screen:'start',prefs,logo:$('.splash img').getAttribute('src'),g:null,problem:'',latest:null,
    target:1,cardIndex:0,slot:0,secondary:0,preview:null,ending:null,view:null,profile:null,setup:null};
  let bytes,C,V,P,timer,queuedFile,busy=true,priorFocus=null;
  const stack=[];
  const current=()=>stack.at(-1);
  const byId=id=>document.querySelector('[data-testid="'+CSS.escape(id)+'"]');
  const phase=()=>s.screen==='play'?s.g.stage:s.screen;
  const val=id=>document.getElementById(id).value;
  function clearNotice(){
    clearTimeout(timer);
    for(const status of [toast,$('#panel-status')]){
      if(status){status.className='';status.textContent='';}
    }
  }
  function notify(message,bad=false){
    if(!message)return;
    const status=drawer.open?$('#panel-status'):toast;
    clearTimeout(timer);
    status.textContent=message;
    status.classList.toggle('bad',bad);
    status.classList.add('visible');
    timer=setTimeout(()=>{status.classList.remove('visible');status.textContent='';},bad?5400:2700);
  }
  function describe(error){
    return (error?.message||String(error))
      .replaceAll('输入 choose 0','选择放弃奖励').replaceAll('用 remove N 指定其他卡牌','请点“指定移除”')
      .replaceAll('输入 doctrine 查看可选战法','请选择当前武将的流派')
      .replaceAll('play N','选择一张牌').replaceAll('discard N','选择弃换');
  }
  function applyPrefs(){
    for(const k of ['motion','large','contrast'])document.body.classList.toggle(k,prefs[k]);
    audio.configure(prefs);
    try{localStorage.setItem(prefKey,JSON.stringify(prefs));}catch{ /* Optional. */ }
  }
  function view(data){
    s.view=data;s.g=data.game;s.profile=JSON.parse(data.chronicle);
    s.target=Math.max(1,(s.g?.battle?.foes.findIndex(f=>f.hp>0)??0)+1);
    reset();
    s.ending=s.g?.stage==='combat'?tryAction({type:'end_turn'}):null;
  }
  function reset(){s.cardIndex=0;s.slot=0;s.secondary=0;s.preview=null;}
  function tryAction(action){
    try{return s.vm.call({op:'preview',revision:s.g.revision,action});}
    catch(error){if(error instanceof WebAssembly.RuntimeError)throw error;return {error:describe(error)};}
  }
  function proposed(){
    if(s.slot)return {type:'use_potion_at',slot:s.slot,target:s.target};
    const action={type:'play',index:s.cardIndex,target:s.target};
    if(s.secondary){action.type='play_selected';action.selection=s.secondary;}
    return action;
  }
  function render(scroll=false){
    const hand=$('.hand')?.scrollLeft||0;
    const focus=document.activeElement?.dataset?.testid;
    const play=s.screen==='play',g=s.g;
    const picked=s.screen==='setup'?s.setup.hero:g?.hero||'guanyu';
    const a=play?g.act:0;
    document.documentElement.style.setProperty('--hero',Ink.heroes[picked][3]);
    document.body.dataset.phase=phase();
    scene.render(a,s.screen==='start',prefs.motion);
    audio.state(a,phase()==='combat');
    if(play&&(s.slot||s.cardIndex))s.preview=tryAction(proposed());
    game.innerHTML=V.render(s);
    Object.assign(game.dataset,{phase:phase(),revision:g?.revision||'0',floor:g?.floor||0,hp:g?.hp||0,
      gold:g?.gold||0,turn:g?.battle?.turn||0,seed:g?.seed||'',target:s.target,
      hero:g?.hero||'',score:g?.score||0,storage:s.store.type,saved:!s.problem});
    if(!scroll&&$('.hand'))$('.hand').scrollLeft=hand;
    if(!scroll&&focus&&!drawer.open)byId(focus)?.focus({preventScroll:true});
    if(scroll)window.scrollTo({top:0,behavior:'instant'});
  }
  function refreshPanel(keep=false){
    const x=current();
    if(!x)return;
    const offset=keep?drawer.scrollTop:0,focused=document.activeElement?.dataset?.testid;
    const [title,body]=P.show(s,x.id,x.arg);
    clearNotice();
    drawer.dataset.panel=x.id;
    drawer.innerHTML=`<header class="panel-head">${stack.length>1?tool('panel-back','back','返回上页'):'<span></span>'}
      <h2 id="panel-title">${esc(title)}</h2>${tool('close','close','关闭')}</header>
      <div id="panel-status" role="status"></div><div class="panel-body">${body}</div>`;
    if(!drawer.open)drawer.showModal();
    drawer.scrollTop=offset;
    if(keep&&focused&&drawer.querySelector('[data-testid="'+CSS.escape(focused)+'"]'))
      drawer.querySelector('[data-testid="'+CSS.escape(focused)+'"]').focus({preventScroll:true});
    else drawer.querySelector('[data-testid=close]').focus({preventScroll:true});
  }
  function panel(id,arg,replace=false){
    if(!drawer.open)priorFocus=document.activeElement?.dataset?.testid;
    if(replace&&stack.length)stack.pop();
    stack.push({id,arg});
    try{refreshPanel(replace);}catch(error){stack.pop();throw error;}
  }
  function close(){
    stack.length=0;
    if(drawer.open)drawer.close();
    drawer.innerHTML='';
    if(priorFocus)byId(priorFocus)?.focus({preventScroll:true});
    priorFocus=null;queuedFile=null;
  }
  function back(){
    if(stack.length<=1)return close();
    if(current().id==='confirm')queuedFile=null;
    stack.pop();refreshPanel();
  }
  const ask=(title,message,callback,label)=>panel('confirm',{title,message,callback,label});
  const report=(title,message)=>panel('result',{title,message});
  const today=()=>{const now=new Date();return [now.getFullYear(),now.getMonth()+1,now.getDate()].map(n=>String(n).padStart(2,'0')).join('-');};
  const randomSeed=()=>String(crypto.getRandomValues(new Uint32Array(1))[0]);
  async function persist(action){
    const checkpoint=!action||!s.latest||s.latest.actions.length>=512;
    const snapshot=checkpoint?await ledger.anchor(s.vm.call({op:'export'}).snapshot):s.latest.snapshot;
    const actions=checkpoint?[]:[...s.latest.actions,action];
    s.latest=ledger.pack(s.view,snapshot,actions);
    try{await s.store.write(s.latest);s.problem=s.store.warning;}
    catch(error){
      s.problem=error?.name==='QuotaExceededError'?'本机存档空间不足。退出前请先导出战役。':
        '未能保存：'+describe(error)+' 请导出战役。';
    }
  }
  function pulse(previous,action){
    if(prefs.motion||!action||!previous)return;
    const layer=$('#effects');layer.replaceChildren();
    function flash(el,text,cls){
      if(!el)return;
      el.animate?.([{filter:'brightness(1.58)'},{filter:'none'}],{duration:290});
      const r=el.getBoundingClientRect(),tag=document.createElement('strong');
      tag.style.left=(r.left+r.width/2)+'px';tag.style.top=(r.top+r.height*.49)+'px';
      tag.className='impact '+cls;tag.textContent=text;
      layer.appendChild(tag);setTimeout(()=>tag.remove(),860);
    }
    if(previous.stage==='combat'&&s.g.stage==='combat'){
      const delta=s.g.hp-previous.hp;
      if(delta)flash($('.actor.ally'),(delta>0?'+':'')+delta,delta>0?'heal':'hurt');
      else if(s.g.battle.block>previous.battle.block)flash($('.actor.ally'),'甲 +'+(s.g.battle.block-previous.battle.block),'heal');
      previous.battle.foes.forEach((f,i)=>{
        const n=s.g.battle.foes[i];
        if(n&&n.id===f.id&&n.hp<f.hp)flash(byId('enemy-'+(i+1)),String(n.hp-f.hp),'hurt');
      });
    }
  }
  async function accept(next,action=null,reopen=null){
    const prev=s.g;
    const change=!action||prev?.stage!==next.game.stage;
    const target=s.target;
    close();view(next);s.screen='play';
    if(!change&&s.g?.battle?.foes[target-1]?.hp>0)s.target=target;
    await persist(action);
    render(change);
    audio.play(change?s.g.stage:action?.type);
    pulse(prev,action);
    if(reopen)panel(reopen);
    else if(s.g.stage==='map'||s.g.stage==='market'){
      const line=next.messages?.at(-1);
      if(line&&line.length<=104)notify(line);
    }
  }
  async function act(action,reopen){
    const next=s.vm.call({op:'act',revision:s.g.revision,action});
    await accept(next,action,reopen);
  }
  function mode(name){
    const o=s.setup;
    if(o.mode==='daily'&&name!=='daily'){
      o.seed=randomSeed();o.hero=o.priorHero||'guanyu';
    }
    if(name==='daily'){
      if(o.mode!=='daily')o.priorHero=o.hero;
      o.date=today();Object.assign(o,s.vm.call({op:'daily',date:o.date}));
    }
    o.mode=name;o.ascension=name==='daily'?3:0;
  }
  function draft(name='campaign'){
    close();s.screen='setup';
    s.setup={hero:s.g?.hero||'guanyu',mode:'campaign',difficulty:s.g?.difficulty||'warlords',
      ascension:0,seed:randomSeed(),date:today()};
    mode(name);render(true);
  }
  async function begin(){
    const o=s.setup;
    if(o.mode!=='daily')o.seed=val('seed').trim();
    if(!/^[0-9]{1,20}$/.test(o.seed)||BigInt(o.seed)>18446744073709551615n){
      throw new Error('种子应为 0 到 18446744073709551615 之间的整数。');
    }
    const launch=()=>accept(s.vm.call({op:'new',hero:o.hero,seed:o.seed,run_id:'web-'+ledger.nonce(),
      mode:o.mode==='campaign'?'standard':o.mode,ascension:o.ascension,
      difficulty:o.mode==='campaign'?o.difficulty:null,date:o.date}));
    if(s.g&&!['won','lost'].includes(s.g.stage)){
      ask('另起一局？','新进度将替换自动档。若想长期保留当前战役，请先另存到手动槽位或导出。',launch,'开始新局');
    }else await launch();
  }
  function download(profile=false){
    const content=profile?s.vm.call({op:'profile'}).chronicle:s.vm.call({op:'export'}).snapshot;
    const link=document.createElement('a'),data=new Blob([content],{type:'application/json'});
    link.href=URL.createObjectURL(data);
    link.download=profile?'三国登塔录-战功簿.json':`三国登塔录-${s.g.name}-${s.g.floor}层-${s.g.seed}.json`;
    document.body.appendChild(link);link.click();link.remove();
    setTimeout(()=>URL.revokeObjectURL(link.href),60000);
  }
  function importFile(f){
    if(!f)return;
    if(f.size>32*1024*1024)throw new Error('请导入不超过 32 MB 的战役 JSON。');
    queuedFile=f;
    ask('导入战役？',f.name+' 将替换当前自动进度，不会改动手动槽位。',async()=>{
      const text=(await queuedFile.text()).replace(/^\uFEFF/,'');
      const data=s.vm.call({op:'restore',snapshot:text});
      await accept(data);
    },'校验并导入');
  }
  async function restore(key){
    // Refresh only on the explicitly chosen latest automatic slot. A stale
    // tab must not silently adopt another window's token on a failed load.
    if(key==='auto'){
      const fresh=s.store.type==='memory'?s.store:await ledger.open();
      try{
        const entry=fresh.ledger.auto;
        if(!entry)throw new Error('没有可用的自动进度。');
        const data=await ledger.unpack(s.vm,entry);
        if(fresh!==s.store)s.store.close();
        s.store=fresh;s.latest=entry;s.problem=fresh.warning;
        close();view(data);s.screen='play';render(true);
        return;
      }finally{if(fresh!==s.store)fresh.close();}
    }
    const entry=key==='previous'?s.store.ledger.previous:s.store.ledger.slots[Number(key)];
    const data=await ledger.unpack(s.vm,entry,true);
    await accept(data);
  }
  async function save(key){
    if(!s.latest)throw new Error('尚无战役');
    if(!await s.store.write(s.latest,key))throw new Error('本次仅在内存中保存。请另行导出战役。');
    refreshPanel(true);notify('已保存到手动档 '+(key+1));
  }
  async function selectCard(index,dragTarget=0){
    const card=s.g.battle.hand[index-1];
    if(!card)return;
    reset();s.cardIndex=index;
    if(dragTarget)s.target=dragTarget;
    if(card.secondary?.length){render();panel('secondary');return;}
    if(dragTarget){await act(proposed());return;}
    render();
    const node=byId('card-'+index);
    node?.scrollIntoView({block:'nearest',inline:'nearest'});
  }
  function sendTurn(){
    const b=s.g.battle;
    const canPlay=b.hand.some(c=>C.cards[c.id].kind!=='curse'&&(c.cost<=b.energy));
    if(prefs.confirm&&(canPlay||b.siege?.ready||s.ending?.stage==='lost'))
      return ask('结束第 '+b.turn+' 回合？',V.endHint(s)+'。'+(canPlay?'还有可用的手牌。':'')+(b.siege?.ready?'本轮仍可破门。':''),()=>act({type:'end_turn'}),'结束回合');
    return act({type:'end_turn'});
  }
  function applyRule(){
    const effect=val('react-effect');
    const listener={id:'rule-'+s.g.revision,kind:val('react-kind'),source:val('react-from'),target:val('react-to'),
      priority:Number(val('react-priority')),charges:Number(val('react-count')),
      effect:effect==='Cancel'?effect:{[effect]:Number(val('react-value'))}};
    if(![...drawer.querySelectorAll('input')].every(x=>x.reportValidity()))return;
    if(listener.source.startsWith('poison')&&listener.target==='hero')throw new Error('中毒效果只能选择敌方目标。');
    if((s.g.battle.reactions?.listeners||[]).filter(l=>!l.id.includes(':')).length>=16)throw new Error('已有 16 项自定响应，请先移除一项。');
    return act({type:'register_reaction',listener},'reactions');
  }
  const sheets=new Set(['menu','help','tips','rules','settings','saves','load','save','review','chronicle','codex','deck',
    'piles','upgrade','remove','enchant','commander','commander-info','inventory','equipment','journal','events',
    'reactions','objective','intent','map','route-info','builds','doctrine','variants','modifiers','bonds','chapters']);
  async function dispatch(id){
    if(sheets.has(id))return panel(id);
    const g=s.g;
    const i=Number(id.split('-').at(-1));
    switch(id){
      case 'home':close();reset();s.screen='start';return render(true);
      case 'new':return draft();
      case 'daily':return draft('daily');
      case 'continue':s.screen='play';return render(true);
      case 'randomize':s.setup.seed=randomSeed();return render();
      case 'start':return begin();
      case 'close':return close();
      case 'cancel':case 'panel-back':return back();
      case 'confirm':{
        const fn=current().arg.callback;
        stack.pop();
        if(stack.length)refreshPanel();
        else {drawer.close();drawer.innerHTML='';}
        try{return await fn();}finally{queuedFile=null;}
      }
      case 'export':return download();
      case 'export-profile':return download(true);
      case 'pick-file':file.value='';file.click();return;
      case 'warning-saves':return panel('saves');
      case 'verify':return report('重演一致','从初始种子重放了 '+s.vm.call({op:'verify'}).steps+' 步，与当前进度一致。');
      case 'prev-step':case 'next-step':
        return panel('review',Number(val('step'))+(id==='prev-step'?-1:1),true);
      case 'play':case 'use':{
        const c=g.battle.hand[s.cardIndex-1];
        if(c?.secondary?.length&&!s.secondary)return panel('secondary');
        return act(proposed());
      }
      case 'end':return sendTurn();
      case 'discard':return act({type:'discard',index:s.cardIndex});
      case 'assault':return act({type:'assault_gate'});
      case 'add-rule':return applyRule();
      case 'apply-variants':{
        const a={type:g.difficulty?'set_expanded_variants':'set_variants'};
        for(let j=0;j<(g.difficulty?5:3);j++)a['act'+(j+1)]=Number(val('branch-'+j));
        return act(a);
      }
      case 'sound':case 'pref-sound':case 'pref-motion':case 'pref-large':case 'pref-contrast':case 'pref-confirm':{
        const key=id.split('-').at(-1);
        prefs[key]=!prefs[key];applyPrefs();if(key==='sound')audio.unlock();
        render();if(drawer.open)refreshPanel(true);return;
      }
    }
    if(id.startsWith('save-')){
      if(s.store.ledger.slots[i])return ask('覆盖手动档 '+(i+1)+'？','此槽位原有战役会被替换。',()=>save(i));
      return save(i);
    }
    if(id.startsWith('load-'))return ask('读取战役？','将离开当前局面，读取所选进度。',()=>restore(id.slice(5)),'读取');
    if(id.startsWith('hero-')){
      s.setup.hero=id.slice(5);s.setup.ascension=0;return render();
    }
    if(id.startsWith('mode-')){mode(id.slice(5));return render();}
    if(id.startsWith('difficulty-')){s.setup.difficulty=id.slice(11);return render();}
    if(id.startsWith('choice-')){
      if(g.stage==='market'&&i===6)return ask('快捷移除？','花费 '+g.removal_price+' 金，优先移除军心涣散，其次为突刺或可移除的招架。',()=>act({type:'choose',index:i}));
      return act({type:'choose',index:i});
    }
    if(id.startsWith('enemy-')||id.startsWith('target-')){close();s.target=i;return render();}
    if(id.startsWith('card-'))return selectCard(i);
    if(id.startsWith('secondary-')){s.secondary=i;close();return render();}
    if(id.startsWith('potion-')){reset();s.slot=i;return render();}
    if(id.startsWith('pile-'))return panel('piles',id.slice(5),true);
    if(id.startsWith('codex-'))return panel('codex',id.slice(6),true);
    if(id.startsWith('chapter-'))return panel('chapter',i);
    if(id.startsWith('upgrade-'))return act({type:'upgrade',index:i});
    if(id.startsWith('remove-'))return ask('确认移除？','支付 '+g.removal_price+' 金，永久移除【'+g.deck[i-1].title+'】。',()=>act({type:'remove',index:i}));
    if(id.startsWith('enchant-'))return panel('runes',i);
    if(id.startsWith('apply-enchant-'))return act({type:'enchant',index:current().arg,kind:id.slice(14)});
    if(id.startsWith('doctrine-'))return act({type:'set_doctrine',id:id.slice(9)});
    if(id.startsWith('modifier-')){
      const code=id.slice(9);
      return act({type:'set_modifier',id:code,enabled:!g.modifiers.includes(code)},'modifiers');
    }
    if(id.startsWith('undo-rule-'))return act({type:'unregister_reaction',id:g.battle.reactions.listeners[i].id},'reactions');
  }
  async function guarded(callback){
    if(busy)return;
    clearNotice();
    busy=true;game.setAttribute('aria-busy','true');drawer.setAttribute('aria-busy','true');
    try{
      try{audio.unlock();}catch{prefs.sound=false;applyPrefs();}
      await callback();
    }catch(error){
      if(error instanceof WebAssembly.RuntimeError){
        try{
          const fresh=await SanGuoCore.instantiate(bytes);
          const saved=s.latest?await ledger.unpack(fresh,s.latest):fresh.call({op:'view'});
          s.vm=fresh;view(saved);close();render(true);
          notify('操作未完成，已回到上一次进度。请检查文件是否完整。',true);
        }catch{notify('引擎无法恢复，请重新打开游戏并选择上一步备份。',true);}
      }else notify(describe(error),true);
    }finally{
      busy=false;game.setAttribute('aria-busy','false');drawer.setAttribute('aria-busy','false');
    }
  }
  let drag=null,suppress=0;
  function clearDrag(){drag?.ghost?.remove();drag=null;$('.over')?.classList.remove('over');}
  game.addEventListener('pointerdown',event=>{
    const card=event.target.closest('.hand .card');
    if(!card||busy||!event.isPrimary||event.button!==0)return;
    drag={pointer:event.pointerId,idx:Number(card.dataset.testid.slice(5)),x:event.clientX,y:event.clientY,card};
  });
  document.addEventListener('pointermove',event=>{
    if(!drag||event.pointerId!==drag.pointer)return;
    const x=event.clientX,y=event.clientY;
    if(!drag.ghost){
      if(Math.abs(x-drag.x)>16&&Math.abs(x-drag.x)>Math.abs(y-drag.y))return clearDrag();
      if(y>drag.y-16)return;
      drag.card.setPointerCapture(drag.pointer);
      drag.ghost=drag.card.cloneNode(true);
      drag.ghost.removeAttribute('data-testid');
      drag.ghost.classList.add('ghost');drag.ghost.setAttribute('aria-hidden','true');
      drag.ghost.tabIndex=-1;$('#effects').appendChild(drag.ghost);
    }
    drag.ghost.style.transform=`translate3d(${x}px,${y}px,0) translate(-50%,-65%) rotate(-5deg)`;
    const hover=document.elementFromPoint(x,y)?.closest('.foe:enabled');
    $('.over')?.classList.remove('over');hover?.classList.add('over');
  });
  document.addEventListener('pointerup',event=>{
    if(!drag||event.pointerId!==drag.pointer)return;
    if(drag.ghost){
      const card=drag.idx;
      const foe=document.elementFromPoint(event.clientX,event.clientY)?.closest('.foe:enabled');
      const target=Number(foe?.dataset.testid.slice(6));
      suppress=performance.now()+180;
      clearDrag();
      if(target)guarded(()=>selectCard(card,target));
    }else clearDrag();
  });
  document.addEventListener('pointercancel',clearDrag);
  document.addEventListener('click',event=>{
    if(event.detail>0&&performance.now()<suppress)return;
    const route=event.target.closest('[data-route]'),button=event.target.closest('button[data-testid]');
    if(!route&&(!button||button.disabled))return;
    if(drawer.open&&!drawer.contains(event.target))return;
    const id=route?'choice-'+route.dataset.route:button.dataset.testid;
    guarded(()=>{audio.play('click');return dispatch(id);});
  });
  drawer.addEventListener('cancel',event=>{event.preventDefault();if(!busy)back();});
  drawer.addEventListener('click',event=>{
    if(event.target!==drawer||busy)return;
    const r=drawer.getBoundingClientRect();
    if(event.clientX<r.left||event.clientX>r.right||event.clientY<r.top||event.clientY>r.bottom)back();
  });
  file.addEventListener('change',()=>guarded(()=>importFile(file.files[0])));
  document.addEventListener('input',({target:t})=>{
    if(t.id==='seed')s.setup.seed=t.value;
    if(t.id==='volume'){prefs.volume=Number(t.value);applyPrefs();}
    if(t.id==='filter')for(const el of drawer.querySelectorAll('.codex-row'))el.hidden=!el.textContent.includes(t.value.trim());
  });
  document.addEventListener('change',({target:t})=>{
    if(t.id==='ascension')s.setup.ascension=Number(t.value);
    if(t.id==='step')guarded(()=>panel('review',Number(t.value),true));
    if(t.id==='react-kind')guarded(()=>panel('reactions',t.value,true));
  });
  document.addEventListener('keydown',event=>{
    if(busy||event.repeat||event.isComposing||event.ctrlKey||event.metaKey||event.altKey||drawer.open||event.target.matches('input,select,textarea'))return;
    const k=event.key.toLowerCase(),battle=phase()==='combat';
    let id;
    if(k==='escape'){
      if(s.cardIndex||s.slot){reset();render();return;}
      id=s.screen==='setup'?'home':s.screen==='play'?'menu':null;
    }else if(k==='h'){
      // During play the help button lives inside the closed menu.
      event.preventDefault();
      guarded(()=>dispatch('help'));
      return;
    }else if(k==='d'&&s.screen==='play')id='deck';
    else if(battle&&k==='t'){
      const foes=s.g.battle.foes;
      for(let i=0;i<foes.length;i++){
        const j=(s.target+i)%foes.length;
        if(foes[j].hp>0){id='enemy-'+(j+1);break;}
      }
    }else if(battle&&k==='enter'&&(s.slot||s.cardIndex)&&!event.target.matches('button:not(.card):not(.foe):not(.flask)'))id=s.slot?'use':'play';
    else if(battle&&k==='p')id='piles';
    else if(battle&&k==='e')id='end';
    else if(/^\d$/.test(k))id=battle?'card-'+(Number(k)||10):'choice-'+k;
    if(!id)return;
    const trigger=byId(id);
    if(trigger&&!trigger.disabled){event.preventDefault();trigger.click();}
  });
  async function boot(){
    applyPrefs();scene.render(0,true,prefs.motion);
    bytes=await SanGuoCore.loadBytes();
    [s.vm,s.store]=await Promise.all([SanGuoCore.instantiate(bytes),ledger.open()]);
    C=s.vm.call({op:'catalog'});V=SanGuoViews.make(C);P=SanGuoPanels.make(C,V);
    view(s.vm.call({op:'view'}));s.problem=s.store.warning;
    for(const entry of [s.store.ledger.auto,s.store.ledger.previous]){
      if(!entry)continue;
      try{
        view(await ledger.unpack(s.vm,entry));s.latest=entry;
        if(entry!==s.store.ledger.auto)s.problem='自动进度损坏，已恢复上一步。建议立即导出。';
        break;
      }catch(error){
        s.problem='自动进度读取失败，请尝试手动档或导入备份。';
        if(error instanceof WebAssembly.RuntimeError)s.vm=await SanGuoCore.instantiate(bytes);
      }
    }
    render(true);busy=false;game.setAttribute('aria-busy','false');
    if(!portable&&'serviceWorker'in navigator&&/^https?:$/.test(location.protocol)){
      navigator.serviceWorker.register('./sw.js').catch(()=>{/* Cache optional in embedded pages. */});
    }
  }
  boot().catch(error=>{
    game.dataset.phase='error';game.setAttribute('aria-busy','false');
    const block=document.createElement('article');block.className='splash';
    const msg=document.createElement('p');msg.textContent='加载失败：'+describe(error)+(location.protocol==='tks:'?' 请检查游戏安装是否完整。':' 请使用支持 WebAssembly 的浏览器，或打开完整离线版。');
    const retry=document.createElement('button');retry.textContent='重试';retry.className='secondary';retry.onclick=()=>location.reload();
    block.append(msg,retry);game.replaceChildren(block);
  });
})();
