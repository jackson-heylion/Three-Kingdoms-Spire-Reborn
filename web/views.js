/* Pure screen rendering. Card faces, choices, encounter text, resources and
 * legal action previews come from the local Rust campaign, not a second game. */
(() => {
  'use strict';
  const {esc:e,ic,btn,tool,face,portrait,picture,bar,pair,empty,stage,kind,heroes}=Ink;
  const modes={campaign:'五幕征途',standard:'经典三幕',daily:'每日挑战',custom:'自由演武'};
  const terrain={road:'平道',supply:'补给',hazard:'险地',closed:'封路'};
  const nodeMarks={battle:'战',story:'遇',camp:'营',market:'市',elite:'精',boss:'帅'};
  const laneNames=['北道','中道','南道'];
  const statLabels={strength:'武勇',weak:'虚弱',poison:'中毒',vulnerable:'易伤',thorns:'反刺',wildfire:'灼伤',
    combo:'连段',momentum:'气势',scheme:'谋略',command:'统御',fury:'怒气',discard_tokens:'弃换',troops_hp:'援军',
    troops_attack:'军攻',next_turn_energy_penalty:'下轮减令'};
  const compact=(text,limit=36)=>text?.length>limit?text.slice(0,limit)+'…':text||'';
  const tags=b=>Object.entries(statLabels).filter(([key])=>b[key]).map(([key,label])=>label+' '+b[key]);
  const chapter=i=>'一二三四五'[i]||String(i+1);
  const warning=s=>s.problem?`<div class="warning" role="alert">${e(s.problem)} ${btn('warning-saves','存档管理','under')}</div>`:'';
  function make(C){
    const relics={军旗:'开战时获得 4 点护甲',...Object.fromEntries(C.relics)};
    const potions=Object.fromEntries(C.potions),boons=Object.fromEntries(C.boons);
    const hero=id=>C.heroes.find(h=>h.id===id);
    const rank=g=>C.tiers.find(t=>t.id===g.difficulty)?.name||modes[g.mode]+' · 飞升 '+g.ascension;
    const cardName=c=>c.title||c.name||C.cards[c.id]?.name||'未知牌';
    const names=ids=>ids.map(id=>C.cards[id]?.name||id).join('、');
    const traits=c=>{
      const d=C.cards[c.id];
      if(!d)return '';
      return [c.upgraded&&d.upgrade,c.enchantment,c.temporary&&'临时',d.exhaust&&'消耗',d.retain&&'保留',d.ethereal&&'虚无'].filter(Boolean).join(' · ');
    };
    function card(c,id,selected,price=null,disabled=false){
      const d=C.cards[c.id];
      if(!d)return '';
      const cost=c.cost??d.cost;
      const mark=traits(c),title=cardName(c),number=Number(id.split('-').at(-1));
      const label=`${number} · ${title} · 军令 ${cost<0?'X':cost} · ${d.description} ${mark}${price==null?'':' · '+price+'金'}`;
      return btn(id,`<span class="artwork">${picture(d)}<span class="cost">${cost<0?'X':cost}</span>
        <span class="suit">${kind[d.kind]}</span></span>
        <strong class="card-title">${e(title)}</strong>
        <span class="description">${e(d.description)}</span>
        ${mark?`<span class="trait">${e(mark)}</span>`:''}
        ${price!=null?`<span class="price">${ic('gold')} ${price} 金</span>`:''}`,
        'card '+d.kind+(c.upgraded?' upgraded':''),{tip:label,selected,disabled});
    }
    function row(c,action='',index=0,disabled=false){
      const d=C.cards[c.id];
      if(!d)return '';
      const cost=c.cost??d.cost;
      const badge=traits(c);
      const inner=`<span class="miniart ${d.kind}">${picture(d)}</span><span><b>${e(cardName(c))}</b>
        <small>${kind[d.kind]} · ${cost<0?'X':cost} 令${badge?' · '+e(badge):''}</small>
        <span>${e(d.description)}</span></span>`;
      return action?btn(action+'-'+index,inner+ic('next'),'item card-row',{disabled}):`<article class="item card-row">${inner}</article>`;
    }
    function top(s,setup=false){
      return `<div class="coverbar">${setup?btn('home','卷首','sub',{icon:'back'}):'<span class="mint">山河志 <i></i> 构筑战役</span>'}
        <nav>${tool('sound',s.prefs.sound?'sound':'mute',s.prefs.sound?'静音':'开启声音')}${tool('settings','settings','设置')}${tool('help','help','玩法指引')}</nav></div>`;
    }
    function home(s){
      const g=s.g;
      const ended=g&&['lost','won'].includes(g.stage);
      const text=g?`<small>${g.name} · ${g.floor}/${g.max_floor} 层 · ${stage[g.stage]}</small>`:'';
      return `${top(s)}<section class="cover">
        <div class="masthead"><div class="filigree">五幕山河 · 四十重关</div>
          <h1><img alt="三国：登塔录" src="${e(s.logo)}"></h1>
          <p>一卷山河，几度英雄。</p>
        </div>
        <div class="launch">${warning(s)}
          ${g?btn('continue',`<span>${ended?'重看战果':'继续征途'}${text}</span>${ic('next')}`,'launch-btn primary'):''}
          ${btn('new',`${ic('flag')}<span>起兵出征</span>${ic('next')}`,'launch-btn '+(g?'secondary':'primary'))}
          <div class="shortcuts">
            ${btn('daily','每日挑战','sub',{icon:'sun'})}
            ${btn('chronicle','战功簿','sub',{icon:'trophy'})}
            ${btn('saves','存档','sub',{icon:'save'})}
          </div>
        </div>
      </section>
      <div class="couplet" aria-hidden="true"><span>滚滚长江东逝水</span><span>浪花淘尽英雄</span><i>江</i></div>
      <footer><span>单人战役</span><span>五将 · 百十二策</span></footer>`;
    }
    function setup(s){
      const o=s.setup,h=hero(o.hero),d=heroes[o.hero],sig=C.cards[h.signature];
      const daily=o.mode==='daily',campaign=o.mode==='campaign';
      const cap=o.mode==='custom'?10:(s.profile.ascensions[h.name]||0);
      return `${top(s,true)}<section class="draft">
        <article class="chosen">
          <div class="hero-plate">${portrait(h.id)}<i>${d[0]}</i></div>
          <div class="identity"><p>${d[1]}</p><h1>${h.name}</h1><span>${ic('heart')} ${h.hp} 体力　·　${sig.name}</span>
          <p>${d[2]}</p>${btn('builds','查看战法','under')}</div>
        </article>
        <section class="panel roster">
          <div class="filigree">择将领兵</div>
          <div class="heroes">${C.heroes.map(k=>btn('hero-'+k.id,face(k.id)+`<span>${k.name}</span>`,'pick',{selected:k.id===h.id,disabled:daily})).join('')}</div>
          <div class="seg">${Object.entries(modes).map(([key,name])=>btn('mode-'+key,name,'',{selected:o.mode===key})).join('')}</div>
          ${campaign?`<div class="tiers">${C.tiers.map((t,i)=>btn('difficulty-'+t.id,`<i>${'◆'.repeat(i+1)}</i>${t.name}`,'',{selected:o.difficulty===t.id})).join('')}</div>
            <p class="muted">${e(C.tiers.find(t=>t.id===o.difficulty).rules)}。</p>`:
            daily?`<p>${e(o.date)} · 今日武将与山河种子固定，飞升三级。</p>`:
            `<label class="field">飞升等级 <select id="ascension" data-testid="ascension">${Array.from({length:cap+1},(_,i)=>`<option value="${i}" ${o.ascension===i?'selected':''}>${i}</option>`).join('')}</select></label><p class="muted">${o.mode==='custom'?'自由演武不参与排名，可在首层前调整挑战。':'经典三幕，胜利后解锁该武将更高飞升。'}</p>`}
          <div class="field seed"><label for="seed">山河种子</label>
            <input inputmode="numeric" autocomplete="off" id="seed" data-testid="seed" maxlength="20" value="${e(o.seed)}" ${daily?'readonly':''}>
            ${daily?'':tool('randomize','roll','随机种子')}</div>
          <div class="start-row">${btn('rules','战役说明','sub',{icon:'book'})}${btn('start','挥师出征','primary',{icon:'flag'})}</div>
        </section>
      </section>`;
    }
    function hud(s){
      const g=s.g;
      return `<header class="hud">
        <div class="commander">${btn('commander',face(g.hero)+'<strong>'+g.name+'</strong>','sub',{tip:g.name+' · 武将详情'})}
          <span class="life">${ic('heart')} <span class="current-hp">${g.hp}</span><small>/${g.max_hp}</small>${bar(g.hp,g.max_hp)}</span>
          <span class="coins">${ic('gold')} ${g.gold}</span>
        </div>
        <div class="waypoint"><b>第${chapter(g.act)}幕 · ${e(g.act_name)}</b><small>${g.floor} / ${g.max_floor} 层</small></div>
        <nav>${tool('map','map','行军图')}${tool('deck','deck','牌组 · '+g.deck.length+' 张')}${tool('inventory','bag','行囊')}
        ${tool('journal','book','战报')}${tool('menu','menu','菜单')}</nav>
      </header>${warning(s)}`;
    }
    function heading(above,title,sub=''){
      return `<div class="heading"><div class="filigree">${e(above)}</div><h1>${e(title)}</h1>${sub?`<p>${e(sub)}</p>`:''}</div>`;
    }
    function atlas(g,interactive=false){
      const m=g.act_map;
      if(!m?.rows?.length)return empty('此存档仅保留当前可选路线。');
      const row=g.stage==='map'?g.floor%g.rows:((Math.max(1,g.floor)-1)%g.rows)+1;
      const px=i=>55+i*656/(g.rows-1),py=j=>61+j*89;
      let paths='',points='';
      m.rows.forEach((nodes,i)=>{
        const x=px(i),n=1+i+g.act*g.rows;
        points+=`<text class="level ${i===row?'next-level':''}" x="${x}" y="18">${n}</text>`;
        nodes.forEach((mark,j)=>{
          const y=py(j);
          const here=i===row-1&&j===g.map_lane;
          const possible=g.stage==='map'&&i===row&&g.route.find(r=>r.lane===j);
          const ground=m.terrain?.[i]?.[j]||'road';
          const tint=possible?'available':here?'here':i<row?'past':'future';
          if(i<g.rows-1)m.rows[i+1].forEach((_,lane)=>{
            const mask=m.edges?.[i]?.[j];
            if(mask==null?Math.abs(lane-j)>1:!(mask&(1<<lane)))return;
            const u=px(i+1),v=py(lane);
            paths+=`<path class="${here?'highlight':''}" d="M${x} ${y} C${x+50} ${y} ${u-50} ${v} ${u} ${v}"/>`;
          });
          const clickable=possible&&interactive?` data-route="${possible.index}"`:'';
          points+=`<g class="point ${tint} ${mark}" transform="translate(${x} ${y})"${clickable}>
            <path d="M0-31L31 0 0 31-31 0Z"/><path class="inner" d="M0-25L25 0 0 25-25 0Z"/>
            <text y="8">${nodeMarks[mark]||'·'}</text>
            ${ground!=='road'?`<text class="ground ${ground}" x="25" y="-18">${terrain[ground]?.[0]||''}</text>`:''}
          </g>`;
        });
      });
      return `<svg class="atlas" viewBox="0 0 766 282" role="img" aria-label="当前一幕的分路图，金色标注可前往的地点">
        <g class="paths">${paths}</g>${points}</svg>
        <div class="map-key"><span>战 遭遇</span><span>精 精锐</span><span>营 营寨</span><span>市 军市</span><span>遇 奇遇</span><span>帅 主帅</span></div>`;
    }
    function march(g){
      const note={battle:'击退敌军，获得卡牌',story:'抉择改变将来的际遇',market:'交易、整备与精简牌组',camp:'休整、操练或锻造卡牌',elite:'迎战精锐，占领要道',boss:'决战本幕主帅'};
      return `<section class="march">
        ${heading('第'+chapter(g.act)+'幕 · '+g.act_name,'前往第 '+(g.floor+1)+' 层')}
        <div class="panel chart">${atlas(g,true)}
          <div class="ribbon"><span>${ic('pin')} 金色为可行路线</span>${btn('route-info','查看军情','under')}</div>
        </div>
        ${g.council_hint?`<div class="council">${e(compact(g.council_hint,76))}</div>`:''}
        <div class="routes">${g.route.map(r=>btn('choice-'+r.index,
          `<span class="seal">${nodeMarks[r.node]}</span>
           <span class="option"><small>${laneNames[r.lane]} · ${terrain[r.terrain]||'行军'}</small>
           <b>${e(r.name)}</b><span>${e(r.hint?compact(r.hint.replace('下一层须在','').split(/[：；。]/).slice(0,2).join(' · '),36):note[r.node])}</span></span>
           ${ic('next')}`,'route panel '+r.node)).join('')}</div>
        <div class="map-tail">${btn('doctrine','战法','sub',{icon:'swords'})}${g.floor===0?btn('variants','章节分支','sub',{icon:'map'}):''}
        ${btn('bonds','因缘','sub',{icon:'book'})}${btn('equipment','整备','sub',{icon:'bag'})}</div>
      </section>`;
    }
    function story(g){
      const x=g.story;
      const source=x.chapter?'演义 · 第 '+x.chapter+' 回':x.council?'幕府 · 军议':'行军 · 风闻';
      return `<article class="literature panel">
        ${heading(source,x.title,x.character)}
        ${x.premise?`<p class="prose">${e(x.premise)}</p>`:''}
        <div class="choices">${x.choices.map(choice=>{
          const [text,after]=choice.text.split(' · 架空抉择：');
          return btn('choice-'+choice.index,`<i>${chapter(choice.index-1)}</i><span>${e(text)}${after?`<small>${e(after)}</small>`:''}</span>${ic('next')}`,'option-row');
        }).join('')}</div>
        ${x.chapter?btn('chapter-'+x.chapter,'查看章回','under'):''}
      </article>`;
    }
    function supply(g){
      const reward=g.stage==='reward',market=g.stage==='market',camp=g.stage==='camp';
      if(camp){
        const gain=Math.min(g.max_hp-g.hp,Math.max(1,Math.floor(g.max_hp*.3))+(g.relics.includes('军粮')?8:0));
        return `<section class="goods">${heading('烽烟暂歇','安营扎寨','只能选一项，之后继续行军。')}
          <div class="goods-grid">${[
            ['choice-1','heart','休整',g.modifiers.includes('no_rest')?'行军不息，无法休整':`回复 ${gain} 点体力`,g.modifiers.includes('no_rest')],
            ['choice-3','shield','操练',`最大体力与当前体力 +${g.drill}`,false],
            ['upgrade','swords','指定升级','选择一张牌加以锻造',false],
            ['enchant','star','附魔','花费 35 金，赋予额外效果',g.gold<35],
            ['choice-2','deck','快速升级','锻造第一张可升级的牌',false]
          ].map(([id,icon,label,detail,disabled])=>btn(id,`<span><b>${label}</b><small>${detail}</small></span>`,'supply panel',{icon,disabled})).join('')}</div>
          <div class="actions">${btn('doctrine','调整战法','secondary')}</div></section>`;
      }
      if(!reward&&!market)return `<section class="treasure">${heading('过关斩将','先贤赐福','选择一种赐福，伴你走向下一幕。')}
        <div class="boons">${g.boon_choices.map((code,i)=>{
          const [name,note]=boons[code].split('：');
          return btn('choice-'+(i+1),`<i>${name[0]}</i><b>${name}</b><span>${note}</span>`,'boon panel');
        }).join('')}</div></section>`;
      const cards=reward?g.rewards:g.market;
      return `<section class="goods">
        ${reward?heading('战场告捷','择一入阵','选一张牌加入牌组，也可以轻装上阵。'):heading('商旅云集','辕门军市','点击购买，售出后其余牌会向前补位。')}
        ${reward&&g.log.length?`<p class="aftermath">${e(compact(g.log.at(-1),95))}</p>`:''}
        <div class="offers">${cards.map((c,i)=>card(c,'choice-'+(i+1),undefined,market?c.price:null,market&&c.price>g.gold)).join('')||empty('卡牌已售罄。')}</div>
        ${market?`<div class="goods-grid market">
          ${btn('choice-4','随机药剂 · 55 金','secondary',{icon:'bottle',disabled:g.gold<55||g.potions.length>=3})}
          ${btn('choice-5',g.shop_relic?`<span>${e(g.shop_relic)} · 155 金<small>${e(relics[g.shop_relic])}</small></span>`:'遗物已售罄','secondary',{icon:'bag',disabled:g.gold<155||!g.shop_relic})}
          ${btn('remove','指定移除 · '+g.removal_price+' 金','secondary',{disabled:g.gold<g.removal_price})}
          ${btn('choice-6','快捷移除 · '+g.removal_price+' 金','secondary',{disabled:g.gold<g.removal_price})}
          ${g.market_upgrade!=null?btn('choice-7','整训首张可升级牌 · '+g.market_upgrade+' 金','secondary',{disabled:g.gold<g.market_upgrade}):''}
        </div>`:''}
        <div class="actions">${btn('choice-0',market?'离开军市':'放弃奖励','secondary',{icon:'next'})}</div>
      </section>`;
    }
    function objective(b){
      if(b.siege)return `攻城 · 城门 ${b.siege.hp} · 还需破门 ${b.siege.needed} 次 · 余 ${b.siege.turns} 回合`;
      if(b.convoy_hp!=null){
        const cargo=b.objective?.includes('战船')?'战船':b.objective?.includes('水源')?'水源':'粮车';
        return `${cargo} ${b.convoy_hp}/12 · 掩护 ${b.convoy_cover||0}/8 · 预计受损 ${b.cargo_loss??0}`;
      }
      if(b.objective?.startsWith('突围'))return `突围 · 4 回合内歼敌，或本轮出牌 ${b.played_this_turn}/3、护甲 ${b.block}/12`;
      return compact(b.objective?.split(/[；。]/)[0],36)||'击退全部敌军';
    }
    function consequence(g,p){
      if(!p)return '';
      if(p.error)return p.error;
      if(p.stage==='lost')return '本次行动将导致败退';
      if(p.stage!=='combat')return '可结束战斗'+(p.hp_delta?' · 体力 '+(p.hp_delta>0?'+':'')+p.hp_delta:'');
      const changes=[];
      p.foes.forEach((f,i)=>{
        if(f.hit||f.guard)changes.push([g.battle.foes[i].name,f.hit?'体力 −'+f.hit:'',f.guard?'护甲 −'+f.guard:''].filter(Boolean).join(' '));
      });
      if(p.hp_delta)changes.push('体力 '+(p.hp_delta>0?'+':'')+p.hp_delta);
      if(p.block!==g.battle.block)changes.push('护甲 → '+p.block);
      if(p.troops!==g.battle.troops_hp)changes.push('援军 → '+p.troops);
      return changes.join(' · ')||'军令 → '+p.energy;
    }
    function endHint(s){
      const p=s.ending,b=s.g.battle;
      if(!p||p.error)return '';
      if(p.stage==='lost')return '结束回合将败退';
      if(p.stage!=='combat')return b.objective?.startsWith('突围')?'结束回合即可突围':'结束回合即可取胜';
      return p.hp_delta<0?`结束时体力 ${p.hp_delta}`:p.hp_delta>0?`结束时体力 +${p.hp_delta}`:'结束时不失体力';
    }
    function battle(s){
      const {g,target,slot,cardIndex,preview,secondary}=s,b=g.battle;
      const foe=b.foes[target-1],active=b.hand[cardIndex-1];
      const fact=C.cards[active?.id],brew=potions[g.potions[slot-1]];
      const aura=[...tags(b),...b.powers.map(p=>p.name+' '+(p.stacks||p.amount||''))].join(' · ');
      const choice=slot?brew:active?cardName(active)+' · '+fact.description+(traits(active)?' · '+traits(active):''):'';
      const nested=active?.secondary?.find(c=>c.index===secondary);
      const y=endHint(s),recent=s.recent[0];
      const readout=slot||active?consequence(g,preview):y;
      const threat=slot||active?preview?.stage==='lost'||preview?.error:s.ending?.stage==='lost';
      return `<section class="battle">
        <div class="battle-line"><strong>第 ${b.turn} 回合</strong>
        ${btn('objective',`<span>${e(objective(b))}</span>${ic('help')}`,'goal sub',{tip:(b.objective||'击败全部敌人')+' · 查看完整目标'})}</div>
        <div class="arena">
          ${btn('commander-info',`<span class="war-art">${portrait(g.hero)}</span>
            <span class="intent own">${ic('shield')} 护甲 ${b.block}</span>
            <span class="actor-label"><b>${g.name}</b><span>${g.hp}/${g.max_hp}</span></span>
            ${bar(g.hp,g.max_hp,'ally')}`,'actor ally',{tip:g.name+' · 护甲 '+b.block+' · '+aura})}
          <div class="clash" aria-hidden="true">${ic('swords')}</div>
          <div class="foes" data-count="${b.foes.length}">
            ${b.foes.map((f,i)=>{
              const hp=f.hp<=0?'已退':f.hp+'/'+f.max_hp;
              const info=tags(f).join(' · ');
              const forecast=f.hp>0?f.forecast:'已击退';
              return btn('enemy-'+(i+1),`<span class="war-art">${portrait(f.id)}</span>
                <span class="intent">${e(forecast)}</span>
                ${f.block>0?`<span class="guard-badge">${ic('shield')}${f.block}</span>`:''}
                <span class="actor-label"><b>${e(f.name)}</b><span>${hp}</span></span>${bar(f.hp,f.max_hp)}`,
                'actor foe'+(f.hp<=0?' fallen':''),{selected:i+1===target,disabled:f.hp<=0,
                  tip:`${i+1} · ${f.name} · ${hp} · 护甲 ${f.block} · ${forecast} ${info}`});
            }).join('')}
          </div>
        </div>
        <div class="forecast">
          ${btn('events',`<span>${e(recent?'战报 · '+(aura||'第 '+recent.turn+' 回合'):aura||'战斗记录')}</span>`,'sub',{icon:'book',tip:'军略与战斗记录：'+(recent?.summary||aura)})}
          ${foe?btn('intent',`<span>${e(foe.name)} · ${e(foe.forecast)}${tags(foe).length?' · '+e(tags(foe).join(' ')):''}${foe.transition?' · 转阶段':''}</span>${ic('eye')}`,'sub',{tip:'敌军详情'}):''}
        </div>
        <div class="combat-tools">
          <div class="energy" aria-label="剩余军令 ${b.energy}"><b>${b.energy}</b><span>军令</span></div>
          ${btn('piles',`<span>${b.draw.length}<small> / ${b.discard.length}</small></span>`,'pile-btn',{icon:'deck',tip:'抽牌堆 '+b.draw.length+'，弃牌堆 '+b.discard.length+'，消耗堆 '+b.exhausted.length})}
          <div class="flasks">${g.potions.map((id,i)=>btn('potion-'+(i+1),`<span>${e(potions[id]?.split('：')[0])}</span>`,'flask '+(id==='healing'?'heal':''),{icon:'bottle',selected:slot===i+1,tip:potions[id]})).join('')}</div>
          ${b.siege?btn('assault',`破门 <small>${b.siege.cost}令</small>`,'assault',{disabled:!b.siege.ready,tip:'攻城破门，造成 '+b.siege.damage+' 点城门伤害'}):''}
          ${btn('end','结束回合','secondary end'+(s.ending?.stage==='lost'?' caution':''))}
        </div>
        <div class="hand" role="group" aria-label="手牌，左右滑动查看更多">
          ${b.hand.map((c,i)=>card(c,'card-'+(i+1),cardIndex===i+1)).join('')||empty('手牌已用尽，可使用药剂或结束回合。')}
        </div>
        <div class="command ${threat?'danger':''}">
          <div class="readout" aria-live="polite">
            ${choice?`<b>${e(choice)}${nested?' → '+e(nested.name):''}</b>`:recent?`<b data-testid="combat-summary">${e(compact(recent.summary,36))}</b>`:'<b>点选手牌和敌军，或拖牌至目标</b>'}
            <span>${e(readout)}</span>
          </div>
          ${active&&b.discard_tokens>0?btn('discard','弃换 '+b.discard_tokens,'secondary'):''}
          ${active||brew?btn(brew?'use':'play',brew?'使用':'出牌','primary',{disabled:!!preview?.error&&!active?.secondary?.length}):btn('tips','指引','sub',{icon:'help'})}
        </div>
      </section>`;
    }
    function ending(g,recent){
      return `<article class="settlement panel ${g.stage}">
        ${heading(rank(g)+' · 第 '+g.floor+' 层',g.stage==='won'?'山河一统':'折戟沙场',g.name+' · '+g.act_name)}
        <p class="result">${e(g.defeat||g.log.at(-1))}</p>
        ${recent?`<p class="aftermath" data-testid="combat-summary">末次交锋：${e(recent.summary)}</p>`:''}
        <div class="renown"><span>战功</span><b>${g.score}</b></div>
        <div class="pairs">${pair('胜场',g.victories)}${pair('出牌',g.stats.cards_played)}${pair('体力',g.hp+'/'+g.max_hp)}${pair('金',g.gold)}${pair('牌组',g.deck.length)}${pair('因缘',g.bonds.length)}</div>
        ${g.endings.map(x=>`<p>${e(x.name+' · '+x.hint)}</p>`).join('')}
        <div class="actions">${btn('review','复盘','secondary',{icon:'history',disabled:g.history==null})}${btn('new','再战一局','primary',{icon:'flag'})}${btn('home','卷首','secondary',{icon:'home'})}</div>
      </article>`;
    }
    function render(s){
      if(s.screen==='start')return home(s);
      if(s.screen==='setup')return setup(s);
      const g=s.g;
      let content;
      switch(g.stage){
        case 'map':content=march(g);break;
        case 'story':content=story(g);break;
        case 'combat':content=battle(s);break;
        case 'won':case 'lost':content=ending(g,s.recent[0]);break;
        default:content=supply(g);
      }
      return hud(s)+content;
    }
    return {render,atlas,hero,rank,row,cardName,names,traits,endHint,objective,chapter,
      terrain,laneNames,statLabels,tags,potions,boons,relics};
  }
  globalThis.SanGuoViews=Object.freeze({make});
})();
