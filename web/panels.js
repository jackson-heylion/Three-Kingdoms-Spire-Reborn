/* Panels are generated on demand, not during every card or pointer action. */
(() => {
  'use strict';
  const desktop=globalThis.location?.protocol==='tks:';
  const {esc:e,ic,btn,tool,face,pair,empty,stage}=Ink;
  const opt=(value,label,current)=>`<option value="${e(value)}"${value===current?' selected':''}>${e(label)}</option>`;
  const options=(items,value)=>Object.entries(items).map(([id,name])=>opt(id,name,value)).join('');
  const group=(label,body)=>`<section class="group"><h3>${e(label)}</h3>${body}</section>`;
  const note=(label,body)=>`<article class="item"><b>${e(label)}</b><span>${e(body)}</span></article>`;
  const info=(label,items)=>group(label,items.length?items.join(''):empty('暂无'));
  const nav=(list,cls='menu-grid')=>`<div class="${cls}">${list.filter(Boolean).map(([id,label,icon,disabled])=>btn(id,label,'secondary',{icon,disabled})).join('')}</div>`;
  const number=(label,id,min,max,value)=>`<label class="field">${e(label)}<input id="${id}" type="number" min="${min}" max="${max}" value="${value}"></label>`;
  const actionLabel={choose:'抉择',play:'出牌',play_selected:'指定取牌',assault_gate:'破门',end_turn:'结束回合',use_potion_at:'药剂',upgrade:'升级',remove:'移除',enchant:'附魔',discard:'弃换',set_doctrine:'调整战法',set_modifier:'调整挑战',set_variants:'章节分支',set_expanded_variants:'五幕分支',register_reaction:'登记响应',unregister_reaction:'解除响应'};
  const eventLabel={
    card_played:'出牌',card_discarded:'弃牌',damage_dealt:'对敌伤害',damage_received:'受到伤害',
    power_gained:'获得军略',power_triggered:'军略发动',turn_ended:'回合结束',turn_started:'回合开始',
    card_resolved:'牌已结算',card_drawn:'抽牌',card_exhausted:'消耗卡牌',status_applied:'施加状态',
    foe_defeated:'击退',foe_summoned:'援兵出现',potion_used:'使用药剂',card_tutored:'检索',card_copied:'复制',
    card_generated:'生成临时牌',enemy_technique:'敌方特技',event_countered:'抵消',event_replaced:'替换',event_reduced:'削减',
    battle_ended:'战斗结束',battle_started:'战斗开始',foe_phase_changed:'转阶段'
  };
  const texts={
    rules:[
      ['五幕征途 · 四十层','每幕八层。每层只走一条路，走过的岔口不能折返。击败本幕主帅可获赐福，最后一幕后结算战功。'],
      ['经典三幕 · 二十一层','保留旧制战役。标准模式按武将解锁飞升；每日挑战固定日期、种子和武将；自由演武可选飞升 0–10，并在首层前设置已解锁的额外挑战。'],
      ['同一种子，不同抉择','种子控制开局与随机次序。武将、难度、分支和行动一致时，可按步重演。地图上的“章节分支”只可在进入首层前调整。'],
      ['本地保存',desktop?'自动档、上一步和三个手动槽位保存在当前系统用户的应用资料中。切换设备、切换网页版或重装系统前请导出战役 JSON。':'游戏不会上传进度。自动档、上一步和三个手动槽位保存在此浏览器；无痕模式、换域名、换设备或清除网站数据可能导致本机进度丢失，请定期导出 JSON。']
    ],
    tips:[
      ['先看这一关怎么赢','顶栏是本轮目标。点开查看完整期限和特殊条件。突围、破门、护送都可能在仍有体力时失败。'],
      ['再看对手打算做什么','每名敌将头顶是下轮行动。点选敌将切换目标，牌下方给出本次行动的试算；选中后再按“出牌”，也可把手牌向上拖至敌军。'],
      ['看懂交锋','招式按实际顺序结算，飘字区分护甲、援军和体力。点“跳过”或按空格、Esc 可立即看结果；设置中“减少动态”可关闭演出。点战报可回看最近交锋。'],
      ['军令与防守','左下军令支付牌费。X 牌消耗当前所有军令。护甲优先抵挡攻击，一般不会保留至下轮。若结束回合会导致败退，先试试用药或换牌。'],
      ['抽牌与弃换','抽牌堆用尽时洗入弃牌。消耗牌本场不再抽到，保留牌可跨回合。获得弃换次数后，选中手牌再点“弃换”。指定检索和复制牌可从对应牌堆选择。'],
      ['状态','武勇提高攻击。虚弱削弱输出，易伤增加承伤，中毒持续伤害。亲兵能代受伤害和攻击。军略在本场持续，点武将可查状态与层数。']
    ]
  };
  function make(C,V){
    const {rank,row,hero,names,tags,relics,boons,potions}=V;
    const powers=Object.fromEntries(Object.entries(C.cards).filter(([,d])=>d.kind==='power').map(([id,d])=>[id,d.name]));
    function markName(name,b){
      if(name==null)return '';
      if(name.startsWith('foe:'))return b.foes[Number(name.slice(4))]?.name||'敌军';
      return C.cards[name]?.name||C.enemies[name]?.name||potions[name]?.split('：')[0]||
        ({hero:'我方',all_foes:'敌军全体',troops:'援军',victory:'胜利',defeat:'败退',poison:'中毒',weak:'虚弱',vulnerable:'易伤',fire:'火攻',pierce:'穿透',thorns:'反刺'})[name]||name;
    }
    function reactionPanel(b,mode='damage_received'){
      const foes=Object.fromEntries(b.foes.map((f,i)=>['foe:'+i,(i+1)+' · '+f.name]).filter((_,i)=>b.foes[i].hp>0));
      const sources={
        damage_dealt:{hero:'武将',fire:'火攻',poison:'中毒',pierce:'穿透',troops:'援军',thorns:'反刺',arrows_on_discard:'飞羽追袭',feishi:'飞矢'},
        damage_received:foes,status_applied:{weak:'虚弱',vulnerable:'易伤',poison:'中毒','poison:toxic_reversal':'七擒余毒'},power_gained:powers
      };
      const targets=mode==='damage_dealt'?foes:{hero:'我方',...mode==='status_applied'?foes:{}};
      const all=b.reactions?.listeners||[];
      return `<p>仅当前自由演武战斗有效，按优先级响应。受击在护甲结算前处理。</p>
        ${all.map((l,i)=>`<div class="item"><b>${e(l.id)} · 余 ${l.charges} 次</b>${e(eventLabel[l.kind])} : ${e(markName(l.source,b))} → ${e(markName(l.target,b))}
          ${l.id.includes(':')?'':btn('undo-rule-'+i,'移除','under')}</div>`).join('')}
        <label class="field">响应类型<select id="react-kind">${options({damage_received:'受到伤害',damage_dealt:'造成伤害',status_applied:'施加状态',power_gained:'获得军略'},mode)}</select></label>
        <label class="field">来源<select id="react-from">${options(sources[mode])}</select></label>
        <label class="field">目标<select id="react-to">${options(targets)}</select></label>
        <label class="field">效果<select id="react-effect">${options({Cancel:'取消',Reduce:'减少',Replace:'替换'})}</select></label>
        ${number('数值（取消时忽略）','react-value',0,9999,1)}
        ${number('优先级','react-priority',-32768,32767,0)}
        ${number('次数','react-count',1,16,1)}
        ${btn('add-rule','登记响应','primary')}`;
    }
    function savePanel(s,mode){
      const data=s.store.ledger;
      function slot(x,key,label){
        const r=x?.label;
        const desc=r?`<span>${e(r.name)} · ${r.floor}/${r.max_floor} 层 · ${stage[r.stage]} · 体力 ${r.hp}</span>
          <small>${e(new Date(r.at).toLocaleString('zh-CN',{hour12:false}))}</small>`:'<span>空槽位</span>';
        return `<article class="slot"><div><b>${label}</b>${desc}</div><div>
          ${typeof key==='number'&&s.g&&mode!=='load'?btn('save-'+key,'保存','secondary'):''}
          ${mode!=='save'?btn('load-'+key,'读取','secondary',{disabled:!r}):''}
        </div></article>`;
      }
      return `<p>${e(s.problem||(desktop?'仅保存在本机。与网页端接力时，请手动导出和导入战役。':'进度仅保存在此浏览器。跨设备请导出战役文件再导入。'))}</p>
        ${mode==='save'?'':slot(data.auto,'auto','自动进度')+slot(data.previous,'previous','上一步备份')}
        ${data.slots.map((x,i)=>slot(x,i,'手动档 '+(i+1))).join('')}
        ${nav([['pick-file','导入战役','load'],s.g&&['export','导出战役','save'],['export-profile','导出战功簿','book']])}
        <p class="muted">战役文件兼容原版 JSON，不包含整本战功簿。战功簿单独导出供留存，不能作为战役导入。</p>`;
    }
    function inspectCard(c){
      const face=C.cards[c.id];
      return row(c)+note('升级',face.upgrade)+note('指向',face.target?'选择一名存活敌军':'无需指定单个目标');
    }
    function review(s,index){
      const total=s.g.history||0;
      const i=Math.min(total,Math.max(0,Number(index)||0)),state=s.vm.call({op:'review',revision:String(i)});
      const act=i?s.vm.call({op:'archive'}).history?.[i-1]:null;
      const title=act?(actionLabel[act.type]||'行动')+(act.index?' '+act.index:''):'开局';
      return `<div class="replay">
        <p>第 ${i} / ${total} 步 · ${e(title)}　<small>仅回顾，不改写现有进度</small></p>
        <div class="steps">${btn('prev-step','上一步','secondary',{disabled:i===0})}
        <input type="range" min="0" max="${total}" value="${i}" id="step" aria-label="历史步数">
        ${btn('next-step','下一步','secondary',{disabled:i===total})}</div>
        ${note(state.name+' · '+state.floor+' 层 · '+stage[state.stage],state.log.at(-1))}
        <div class="pairs">${pair('体力',state.hp+'/'+state.max_hp)}${pair('金',state.gold)}${pair('牌组',state.deck.length)}</div>
        ${state.stage==='map'?V.atlas(state):''}
        ${state.battle?note('第 '+state.battle.turn+' 回合 · '+state.battle.energy+' 令 · '+state.battle.block+' 甲',V.objective(state.battle))+
          state.battle.foes.map(f=>note(f.name+' · 体力 '+f.hp,f.forecast)).join('')+group('手牌',state.battle.hand.map(c=>row(c)).join('')):''}
        ${state.story?note(state.story.title,state.story.premise):''}
        ${state.rewards.map(c=>row(c)).join('')}
      </div>`;
    }
    function show(s,id,arg){
      const g=s.g,b=g?.battle,p=s.prefs;
      const h=hero(s.screen==='setup'?s.setup.hero:g?.hero||'guanyu');
      const archive=()=>s.vm.call({op:'archive'});
      const modify=g?.stage==='map'||g?.stage==='camp';
      const pre=g?.stage==='map'&&g.floor===0;
      const dossier=()=>`<div class="dossier">${face(g.hero)}<div><b>${g.name} · ${e(rank(g))}</b>
         <span>第 ${g.floor} / ${g.max_floor} 层 · ${stage[g.stage]}</span><small>种子 ${g.seed} · 第 ${g.revision} 步</small></div></div>`;
      switch(id){
        case 'menu':return ['行军令',dossier()+nav([
          ['save','保存','save'],['load','读取','load'],['export','导出战役','bag'],['pick-file','导入战役','load'],
          ['review','复盘','history',g.history==null],['verify','校验重演','check',g.history==null],
          ['commander','武将','shield'],['inventory','行囊','bag'],['doctrine','战法','swords'],
          ['builds','构筑','deck'],['map','行军图','map'],['bonds','因缘','book'],
          pre&&['variants','章节分支','flag'],pre&&g.mode==='custom'&&['modifiers','挑战','star'],
          b&&['events','战斗记录','history'],b&&g.mode==='custom'&&['reactions','战斗响应','star'],
          ['chronicle','战功簿','trophy'],['codex','图鉴','eye'],['settings','设置','settings'],
          ['help','指引','help'],['home','返回卷首','home']
        ])];
        case 'help':case 'tips':case 'rules':
          return [id==='rules'?'战役说明':'上阵指引', [...(id==='rules'?[]:texts.tips),...(id==='tips'?[]:texts.rules)].map(([t,d])=>note(t,d)).join('')+
            note('键盘','1–9、0 选牌或抉择，T 切换目标，Enter 出牌，E 结束回合，P 牌堆，D 牌组，H 帮助，Esc 取消或打开菜单。')+
            nav([['codex','图鉴','eye'],['chapters','演义回目','book']])];
        case 'settings':return ['设置',[
          ['sound','音乐与音效','点击开启，切换到后台时暂停'],
          ['motion','减少动态','关闭飘雪、流光与战斗动效'],
          ['contrast','高对比度','加深卷轴和战场底色'],
          ['large','放大文字','加大牌面与正文，窄屏可滚动查看'],
          ['confirm','回合确认','还能出牌或存在致败风险时先确认']
        ].map(([key,name,note])=>btn('pref-'+key,`<span>${name}<small>${note}</small></span><b>${p[key]?'已开':'已关'}</b>`,'toggle',{selected:p[key]})).join('')+
          `<label class="field">音量 <input id="volume" type="range" min="0" max="100" value="${p.volume}"></label>`];
        case 'save':case 'load':case 'saves':return [id==='save'?'手动保存':id==='load'?'读取进度':'存档管理',savePanel(s,id)];
        case 'review':return ['战役复盘',review(s,arg??g.history)];
        case 'chronicle':{
          const a=archive(),z=s.profile;
          return ['战功簿',`<div class="pairs">${pair('出征',z.started)}${pair('获胜',z.wins)}${pair('败退',z.losses)}${pair('最佳层数',z.best_floor)}${pair('最高战功',z.best_score)}${pair('成就',a.achievements.filter(r=>r[3]).length+'/'+a.achievements.length)}</div>`+
            nav([['codex','图鉴','eye'],['chapters','演义回目','book'],['export-profile','导出战功簿','save']])+
            info('成就',a.achievements.map(([,name,hint,yes])=>note((yes?'◆ ':'◇ ')+name,hint)))+
            info('近战记录',a.records.map(r=>note((r.won?'胜 · ':'负 · ')+r.name+' · '+rank(r),r.floor+' 层 · '+r.score+' 战功 · 种子 '+r.seed)))];
        }
        case 'codex':{
          const seen=s.profile,scope=arg||'cards';
          const buttons=[['cards','卡牌'],['foes','敌军'],['relics','遗物'],['items','药剂与赐福']];
          const list=scope==='cards'?Object.values(C.cards).map(c=>({name:c.name,html:row(c),yes:seen.seen_cards.includes(c.id)})):
            scope==='foes'?Object.entries(C.enemies).map(([key,f])=>({name:f.name,yes:seen.seen_enemies.includes(key),html:`<div class="item dossier">${face(key)}<b>${f.name}</b>　基础体力 ${f.hp}</div>`})):
            scope==='relics'?Object.entries(relics).map(([name,desc])=>({name,yes:seen.discovered_relics.includes(name),html:note(name,desc)})):
            [...C.potions,...C.boons].map(([,line])=>({name:line,yes:true,html:note(...line.split('：'))}));
          return ['图鉴',`<div class="seg">${buttons.map(([k,n])=>btn('codex-'+k,n,'',{selected:scope===k})).join('')}</div>
            <label class="field">筛选<input id="filter" type="search" placeholder="输入名称或效果"></label>
            ${scope!=='items'?empty('已见 '+list.filter(z=>z.yes).length+' / '+list.length+' · ◇ 尚未遇见'):''}
            <div class="catalog">${list.map(x=>`<div class="codex-row ${x.yes?'':'unknown'}">${x.html}</div>`).join('')}</div>`];
        }
        case 'deck':return ['牌组 · '+g.deck.length+' 张',g.deck.map(c=>row(c)).join('')+nav([['builds','流派构筑','swords']])];
        case 'piles':{
          const zone=arg||'draw';
          return ['战斗牌堆',`<div class="seg">${[['draw','抽牌'],['discard','弃牌'],['exhausted','消耗']].map(([key,name])=>btn('pile-'+key,name+' '+b[key].length,'',{selected:key===zone})).join('')}</div>`+
          empty('由上至下，第一张为堆顶。')+(b[zone].map(c=>row(c)).join('')||empty('此牌堆为空。'))];
        }
        case 'secondary':{
          const c=b.hand[s.cardIndex-1];
          return [c.title+' · 选择目标牌',inspectCard(c)+group('牌堆位置',c.secondary.map(k=>row(k,'secondary',k.index)).join(''))+
            (b.discard_tokens?btn('discard','弃换此牌','secondary'):'')];
        }
        case 'upgrade':case 'remove':case 'enchant':{
          const name={upgrade:'选择升级牌',remove:'选择移除牌 · '+g.removal_price+' 金',enchant:'选择附魔牌 · 35 金'};
          return [name[id],g.deck.map((c,i)=>{
            const invalid=id==='upgrade'?(c.upgraded||c.id==='cursed'||(g.expanded&&C.cards[c.id]?.kind==='curse')):
              id==='enchant'?(!!c.enchantment||['cursed','quest_tulu'].includes(c.id)):false;
            return row(c,id,i+1,invalid);
          }).join('')];
        }
        case 'runes':return ['铭刻附魔',inspectCard(g.deck[arg-1])+Object.entries({
          迅捷:'固定费用减少 1，最低为 0',锐锋:'适用的主效果提高 3',护身:'打出后获得 4 护甲',明悟:'打出后额外抽 1 张牌'
        }).map(([k,d])=>btn('apply-enchant-'+k,`<b>${k}</b><span>${d}</span>`,'option-row')).join('')];
        case 'commander':case 'commander-info':return ['武将详情',dossier()+
          `<div class="pairs">${pair('体力',g.hp+'/'+g.max_hp)}${pair('金',g.gold)}${pair('战功',g.score)}${pair('胜场',g.victories)}${pair('出牌',g.stats.cards_played)}${pair('完成回合',g.stats.turns_completed)}</div>`+
          (b?info('阵中状态',[pair('护甲',b.block),...Object.entries(V.statLabels).filter(([k])=>b[k]).map(([k,t])=>pair(t,b[k]))])+
            info('持续军略',b.powers.map(u=>note(u.name+' ×'+u.stacks,u.description))):'')+
          nav([['builds','流派构筑','deck'],['doctrine','调整战法','swords'],['bonds','因缘','book']])];
        case 'inventory':case 'equipment':return ['行囊',info('遗物',g.relics.map(id=>note(id,relics[id])))+
          info('药剂 · '+g.potions.length+'/3',g.potions.map(id=>note(...potions[id].split('：'))))+
          info('先贤赐福',g.boons.map(id=>note(...boons[id].split('：'))))+
          nav([['deck','牌组','deck'],['commander','武将','shield']])];
        case 'journal':return ['战报',dossier()+info('近十二条',g.log.slice().reverse().map(line=>`<p class="entry">${e(line)}</p>`))+
          nav([['bonds','因缘','book'],['review','复盘','history',g.history==null],b&&['events','战斗记录','book']])];
        case 'events':return ['战斗记录',
          (s.recent.length?info('最近交锋 · 最新在前',s.recent.map(x=>note('第 '+x.turn+' 回合 · '+(x.ending?'敌方行动':'我方行动'),
            x.lines.join('；')))):'')+
          info('阵中军略',b.powers.map(u=>note(u.name+' ×'+u.stacks,u.description)))+
          (g.mode==='custom'?btn('reactions','自定响应','secondary'):'')+
          info('本场 · 最近 80 条',b.events.slice(-80).reverse().map(a=>pair(a.seq+' · '+(eventLabel[a.kind]||'战况'),
            markName(a.source,b)+(a.target?' → '+markName(a.target,b):'')+' '+a.amount)))];
        case 'reactions':return ['自定战斗响应',reactionPanel(b,arg)];
        case 'objective':return ['战场目标',note('第 '+b.turn+' 回合',b.objective||'击败全部存活敌军。')+
          (b.siege?note('破门',b.siege.cost+' 军令 / 次，城门受损 '+b.siege.damage+' 点。'+(b.siege.ready?'当前可破门。':'当前条件未满足。')):'')+
          note('若现在结束回合',V.endHint(s))+nav([['intent','敌军详情','eye'],['tips','战斗指引','help']])];
        case 'intent':return ['敌情',b.foes.map((f,i)=>`<div class="item dossier">${face(f.id)}
          <div><b>${e(f.name)} · ${f.hp}/${f.max_hp}　护甲 ${f.block}</b>
          <p>${e(f.hp>0?f.forecast:'已击退')} ${e(tags(f).join(' · '))}</p>
          ${f.transition?`<small>${e(f.transition)}</small>`:''}</div>
          ${btn('target-'+(i+1),'瞄准','secondary',{disabled:f.hp<=0,selected:s.target===i+1})}</div>`).join('')];
        case 'map':case 'route-info':return ['行军图',dossier()+V.atlas(g)+
          (g.council_hint?note('军议',g.council_hint):'')+
          g.route.map(x=>note(V.laneNames[x.lane]+' · '+x.name+' · '+(V.terrain[x.terrain]||'行军'),x.hint||'常规行军。')).join('')+
          nav([pre&&['variants','章节分支','map'],['doctrine','战法','swords'],['rules','战役说明','book']])];
        case 'builds':return [h.name+' · 三路构筑',h.builds.map(x=>group(x.name,
          note('核心',names(x.core))+note('配合',names(x.support))+note('取舍',x.risk)+note('应对',x.counter))).join('')];
        case 'doctrine':return ['战法流派',empty(modify?'流派可在地图和营寨调整。':'地图及营寨可调整流派，当前仅供查看。')+
          [{id:'auto',name:'顺势而为',members:[]},...h.doctrines].map(x=>btn('doctrine-'+x.id,`<span><b>${x.name}${x.id===g.effective?' · 生效中':''}</b>
          <small>${e(x.members.length?names(x.members):'按牌组自动判断')}</small></span>`,'toggle',{disabled:!modify,selected:(g.doctrine||'auto')===x.id})).join('')+
          nav([['builds','构筑建议','deck'],pre&&g.mode==='custom'&&['modifiers','挑战','star']])];
        case 'variants':{
          const choices=g.difficulty?['乱世起兵','群雄逐鹿','赤壁风云','三分天下','汉祚余响']:['黄巾乱世 / 江东烽烟','关中风云 / 群雄会盟','冢虎之谋 / 奇门斗法'];
          const variants=g.variants;
          return ['章节分支',empty('每幕有两种分支，影响后续战局。进入第一层后不可再改。')+
            choices.map((x,i)=>{
              const v=variants?i<2?variants[i]:variants[2]&8?(variants[2]>>(i-2))&1:variants[2]:Number((BigInt(g.seed)>>BigInt(i*11))&1n);
              return `<label class="field">${x}<select id="branch-${i}">${opt(0,'甲线',v)}${opt(1,'乙线',v)}</select></label>`;
            }).join('')+btn('apply-variants','确定分支','primary')+(g.mode==='custom'?btn('modifiers','调整挑战','secondary'):'')];
        }
        case 'modifiers':return ['额外挑战',C.modifiers.map(m=>{
          const active=g.modifiers.includes(m.id);
          const index=C.modifiers.indexOf(m);
          const locked=![s.profile.achievements.includes('first_battle'),s.profile.achievements.includes('first_clear'),s.profile.wins>=3][index];
          return btn('modifier-'+m.id,`<span>${m.name}<small>${m.description}</small></span><b>${active?'已开':locked?['首胜一场','首次通关','通关三次'][index]:'已关'}</b>`,'toggle',{selected:active,disabled:!active&&locked});
        }).join('')];
        case 'bonds':return ['因缘纪事',info('已结因缘',g.bonds.map(x=>note(x.name+' · '+x.relation,x.note)))+
          info('已见故事',archive().seen.map(x=>note((x.vow?'◆ ':'')+'第 '+x.chapter+' 回 · '+x.name,x.premise)))+
          info('隐藏结局',g.endings.map(x=>note(x.name,x.hint)))+btn('chapters','演义回目','secondary')];
        case 'chapters':return ['演义回目',C.chapters.map((text,i)=>btn('chapter-'+(i+1),'第 '+(i+1)+' 回 · '+e(text),'chapter-link')).join('')];
        case 'chapter':return ['第 '+arg+' 回',note('《三国演义》回目',C.chapters[arg-1])+
          info('此局已见',archive().seen.filter(x=>x.chapter===arg).map(x=>note(x.name,x.premise)))+btn('chapters','全部回目','secondary')];
        case 'confirm':return [arg.title,`<p>${e(arg.message)}</p><div class="actions">${btn('cancel','取消','secondary')}${btn('confirm',e(arg.label||'确认'),'primary')}</div>`];
        case 'result':return [arg.title,`<p>${e(arg.message)}</p>`];
        default:throw new Error('无法打开这页，请重试。');
      }
    }
    return {show};
  }
  globalThis.SanGuoPanels=Object.freeze({make});
})();
