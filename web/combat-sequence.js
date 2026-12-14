/* A receipt for ONE accepted action. No intentions, attack power or residual
 * armor are used to guess damage. The engine reports individual, settled hits,
 * including counters, end-of-battle hits and moves that emit no journal entries. */
(() => {
  'use strict';
  const hero='commander-info',foe=i=>'enemy-'+(i+1);
  const actions=new Set(['play','play_selected','use_potion_at','discard','assault_gate','end_turn']);
  const status={weak:'虚弱',vulnerable:'易伤',poison:'中毒','poison:toxic_reversal':'余毒'};
  const hazards={blood_price:'血契',burning_camp:'焚营',fancheng_flood_exposure:'樊城水势',supply_exhaustion:'粮尽'};
  const counters={poison:'中毒',thorns:'反刺',troops:'援军',pierce:'穿透',arrows_on_discard:'飞羽追袭',feishi:'飞矢',fancheng_flood_counter:'水势反击'};
  const join=(...parts)=>parts.filter(Boolean).join(' · ');
  const delta=(name,n)=>n?name+(n>0?' +':' −')+Math.abs(n):'';
  const foeIndex=id=>id?.startsWith('foe:')?Number(id.slice(4)):-1;
  const caption=b=>join(b.actor+(b.from!==b.to&&b.target?' → '+b.target:''),b.title,
    b.hits>1?b.hit+'/'+b.hits+'击':'',b.detail);
  function compose(prev,next,action,C){
    const trace=next.combat,g=next.game;
    if(!trace||!prev?.battle||!actions.has(action?.type)||g.run_id!==prev.run_id||
        BigInt(g.revision)!==BigInt(prev.revision)+1n)return null;
    const {events,impacts,moves}=trace,b=prev.battle,ending=action.type==='end_turn';
    const impactAt=new Map(impacts.map(h=>[h.at,h]));
    const heroName=prev.name;
    const enemyName=i=>{
      const f=b.foes[i]||g.battle?.foes[i];
      if(!f)return '敌军';
      const name=f.name.split('·')[0];
      return b.foes.filter(x=>x.id===f.id).length>1?name+('①②③④'[i]||i+1):name;
    };
    const card=b.hand[action.index-1];
    const potion=action.slot&&Object.fromEntries(C.potions)[prev.potions[action.slot-1]];
    const title=potion?.split('：')[0]||(action.type==='discard'?'弃换':card?.title)||'破门';
    const beats=[];
    function add(attrs){
      const beat={side:'player',from:hero,to:hero,actor:heroName,target:heroName,kind:'skill',
        title,detail:'',hp:null,block:null,card:null,hit:1,hits:1,...attrs};
      beats.push(beat);
      return beat;
    }
    // Damage before, between and after enemy turns is not interchangeable:
    // thorns hit their attacker, poison bypasses armor, hazards have no caster.
    function damage(at,move){
      const e=events[at],h=impactAt.get(at);
      const hit={kind:'attack',hp:e.amount?-e.amount:0,block:h?.blocked?-h.blocked:null,
        protected:h?.protected||0,vitals:h,
        detail:join(h?.blocked&&'护甲挡 '+h.blocked,h?.protected&&'援军挡 '+h.protected,
          delta('体力',-e.amount)||'未伤体力')};
      if(e.kind==='damage_received'){
        const i=foeIndex(e.source);
        if(i>=0)return add({...hit,side:'enemy',from:foe(i),actor:enemyName(i),
          title:move?.title.split(/[ ：]/)[0]||'进攻'});
        return add({...hit,side:'field',from:null,actor:'战场',kind:'recoil',title:hazards[e.source]||'额外损耗'});
      }
      const i=foeIndex(e.target);
      if(i<0){
        if(e.target==='gate')return add({to:'objective',target:'城门',detail:delta('城防',-e.amount)});
        return;
      }
      const passive=ending||e.source==='thorns';
      return add({...hit,to:foe(i),target:enemyName(i),
        ...(passive?{title:counters[e.source]||'反击',side:e.source==='poison'?'field':'player',
          actor:e.source==='troops'?'援军':e.source==='poison'?'战场':heroName}:{}),
        detail:join(hit.detail,h?.hp===0&&'击退')});
    }
    function range(start,end,move){
      for(let at=start;at<end;at++){
        const e=events[at];
        if(e.kind==='damage_dealt'||e.kind==='damage_received')damage(at,move);
        else if(trace.cancelled?.includes(at)&&move){
          add({side:'enemy',from:foe(move.index),actor:enemyName(move.index),kind:'attack',
            title:move.title.split(/[ ：]/)[0],detail:'攻击被抵消',hp:0});
        }else if(e.kind==='foe_summoned'&&!move){
          add({side:'field',from:null,to:null,actor:'敌阵',target:'',title:'援军入阵',
            detail:(C.enemies[e.source]?.name||'援军')+' 到场'});
        }else if(e.kind==='enemy_technique'&&['convoy','water','fleet'].includes(e.target)&&e.amount>0){
          const target={convoy:'粮车',water:'水源',fleet:'战船'}[e.target];
          add({side:'field',from:'objective',to:'objective',actor:target,target,title:'遭袭',detail:delta('耐久',-e.amount)});
        }
      }
    }
    function moveBeats(m){
      const {before,after,index,start,end}=m,from=foe(index),actor=enemyName(index);
      const name=m.title.split(/[ ：]/)[0],effects=events.slice(start,end);
      const startBeat=beats.length;
      range(start,end,m);
      const attacks=beats.slice(startBeat).filter(x=>x.from===from);
      const changes=after.foes.flatMap((f,i)=>{
        const old=before.foes[i];
        if(!old)return [];
        const hp=f.hp-old.hp,block=f.block-old.block,strength=f.strength-old.strength;
        return hp>0||block>0||strength>0?[{i,hp,block,strength}]:[];
      });
      const statusEvents=effects.filter(e=>e.kind==='status_applied');
      const details=statusEvents.map(e=>join(e.target!=='hero'&&enemyName(foeIndex(e.target)),
        delta(status[e.source]||'状态',e.amount)));
      if(after.gold!==before.gold)details.push(delta('金',after.gold-before.gold));
      if(after.penalty!==before.penalty)details.push(delta('下轮军令',before.penalty-after.penalty));
      if(after.wildfire!==before.wildfire)details.push(delta('火势',after.wildfire-before.wildfire));
      if(after.hp>before.hp)details.push(delta('我方体力',after.hp-before.hp));
      if(effects.some(e=>e.kind==='foe_summoned'))details.push('召来援军');
      if(!attacks.length&&effects.some(e=>e.kind==='event_countered'))details.push('效果被抵消');
      if(attacks.length){
        attacks.forEach((a,i)=>Object.assign(a,{hit:i+1,hits:attacks.length}));
        const last=attacks.at(-1);
        last.detail=join(last.detail,...details);
      }else{
        const gain=changes[0],positive=!!gain;
        const reflected=statusEvents.length>0&&statusEvents.every(e=>foeIndex(e.target)>=0);
        const recipient=gain?.i??(reflected?foeIndex(statusEvents[0].target):-1);
        const detail=join(gain&&delta('体力',gain.hp),gain&&delta('护甲',gain.block),
          gain&&delta('武勇',gain.strength),changes.length>1&&changes.length+' 人获益',...details);
        const effect=add({side:'enemy',from,actor,title:name,
          kind:gain?.hp>0?'heal':gain?.block>0?'guard':positive?'buff':statusEvents.length?'debuff':'skill',
          to:recipient>=0?foe(recipient):hero,target:recipient>=0?enemyName(recipient):heroName,
          block:gain?.block||null,hp:gain?.hp||null,
          detail:detail||(!effects.length?'未追加效果':'招式已结算')});
        // A defensive counter can deal damage *during* a non-attack technique.
        // The caster must be announced first; never show its counter as its hit.
        if(beats.length>startBeat+1){beats.pop();beats.splice(startBeat,0,effect);}
      }
      beats[startBeat].before=before;
      beats.at(-1).after=after;
    }
    if(ending){
      let cursor=0;
      for(const [i,m] of moves.entries()){
        range(cursor,m.start);
        if(!i){
          m.before.foes.forEach((f,j)=>{
            if(b.foes[j]&&f.phase>b.foes[j].phase)
              add({side:'enemy',from:foe(j),to:foe(j),actor:enemyName(j),target:enemyName(j),
                kind:'buff',title:'转入二阶段',detail:f.block?'当前护甲 '+f.block:'变阵',after:m.before});
          });
        }
        moveBeats(m);
        cursor=m.end;
      }
      range(cursor,events.length);
      if(!beats.length)add({side:'field',actor:'战场',title:'回合结束',detail:g.stage==='lost'?'败退':g.battle?'整军':'过关'});
    }else{
      range(0,events.length);
      for(const e of events.filter(x=>x.kind==='status_applied')){
        const i=foeIndex(e.target);
        if(i<0)continue;
        const to=foe(i);
        const a=beats.findLast(x=>x.to===to)||add({to,target:enemyName(i),kind:'debuff'});
        a.detail=join(a.detail,delta(status[e.source]||'状态',e.amount));
      }
      const heroDelta=g.battle?g.hp-prev.hp:0,armor=g.battle?g.battle.block-b.block:0;
      const first=beats.find(x=>x.from===hero&&x.side==='player');
      if(!first){
        const power=events.find(e=>e.kind==='power_gained');
        const count=events.filter(e=>e.kind==='card_drawn').length;
        const energy=(g.battle?.energy??0)-b.energy;
        const gains=g.battle?Object.entries({strength:'武勇',troops_hp:'援军',thorns:'反刺',momentum:'气势',
          scheme:'谋略',command:'统御',fury:'怒气',discard_tokens:'弃换'})
          .map(([k,name])=>delta(name,g.battle[k]-b[k])):[];
        add({kind:heroDelta>0?'heal':armor>0?'guard':'buff',hp:heroDelta||null,block:armor||null,
          detail:join(delta('体力',heroDelta),delta('护甲',armor),power&&delta(power.source,power.amount),
            count&&'抽牌 '+count,energy>0&&delta('军令',energy),...gains,
            events.some(e=>e.kind==='event_countered')&&'效果被抵消')||'已结算'});
      }else{
        const same=beats.filter(x=>x.kind==='attack'&&x.to===first.to);
        same.forEach((a,i)=>Object.assign(a,{hit:i+1,hits:same.length}));
        first.detail=join(first.detail,heroDelta>0&&delta('我方体力',heroDelta),delta('我方护甲',armor));
      }
      const played=first||beats.at(-1);
      played.card=card?'card-'+action.index:potion?'potion-'+action.slot:'assault';
      if(g.battle)beats.at(-1).own={hp:g.hp,block:g.battle.block};
    }
    const strikes=beats.filter(a=>a.side==='enemy'&&a.kind==='attack');
    const sum=k=>strikes.reduce((n,a)=>n+Math.abs(a[k]||0),0);
    const actors=[...new Set(strikes.map(x=>x.actor))];
    const focus=ending?beats.find(a=>a.kind==='recoil')||beats.find(a=>a.side==='enemy'):beats.find(a=>a.card);
    const summary=strikes.length?join((actors.length>1?actors.length+' 名敌军':actors[0])+
        (strikes.length>1?' '+strikes.length+' 击':' '+strikes[0].title),
        sum('block')&&'护甲挡 '+sum('block'),sum('protected')&&'援军挡 '+sum('protected'),
        delta('体力',-sum('hp'))||(strikes.every(a=>a.detail.includes('攻击被抵消'))?'攻击被抵消':'未伤体力')):caption(focus||beats[0]);
    return {turn:b.turn,ending,beats,summary,lines:beats.map(caption)};
  }

  function update(id,hp,block,prev){
    const ally=id===hero,el=document.querySelector('#game [data-testid="'+id+'"]');
    if(!el)return;
    const max=ally?prev.max_hp:prev.battle.foes[Number(id.slice(6))-1]?.max_hp;
    if(hp!=null&&max){
      el.querySelector('.actor-label span').textContent=hp+'/'+max;
      el.querySelector('.bar i').style.width=hp*100/max+'%';
      if(ally){
        document.querySelector('.life .current-hp').textContent=hp;
        document.querySelector('.life .bar i').style.width=hp*100/max+'%';
      }
    }
    if(block==null)return;
    if(ally)el.querySelector('.intent.own').lastChild.textContent=' 护甲 '+block;
    else{
      let badge=el.querySelector('.guard-badge');
      if(!block){badge?.remove();return;}
      if(!badge){
        badge=document.createElement('span');
        badge.className='guard-badge';badge.innerHTML=Ink.ic('shield');
        badge.append(' ');el.appendChild(badge);
      }
      badge.lastChild.textContent=block;
    }
  }
  // The original arena remains mounted until all beats settle, including on
  // the final action. The authoritative next view is already saved by then.
  async function play(report,prev,game,reduced){
    const fx=globalThis.SanGuoCombatFX;
    if(!report||!fx||reduced||document.hidden||matchMedia('(prefers-reduced-motion: reduce)').matches)return;
    const {beats}=report,total=beats.length;
    const focus=document.activeElement?.dataset?.testid;
    const ctl=new AbortController(),{signal}=ctl;
    let timer,finish;
    function skip(){ctl.abort();clearTimeout(timer);finish?.();}
    function wait(ms){return new Promise(resolve=>{finish=resolve;timer=setTimeout(resolve,ms);});}
    function board(s){s?.foes.forEach((f,i)=>update(foe(i),f.hp,f.block,prev));}
    const duration=Math.max(275,Math.min(report.ending?(total===1?940:790):520,Math.floor(2800/total)));
    const impact=Math.round(duration*.44);
    try{
      document.addEventListener('keydown',e=>{
        if(!e.repeat&&!e.isComposing&&['Escape',' '].includes(e.key)){
          e.preventDefault();e.stopPropagation();skip();
        }
      },{signal,capture:true});
      document.addEventListener('visibilitychange',()=>{if(document.hidden)skip();},{signal});
      window.addEventListener('pagehide',skip,{signal});
      window.addEventListener('orientationchange',skip,{signal});
      game.inert=true;
      for(const [i,beat] of beats.entries()){
        if(signal.aborted)break;
        board(beat.before);
        fx.show(beat,{index:i+1,total,duration,impact,skip});
        if(signal.aborted)break;
        await wait(impact);
        if(signal.aborted)break;
        globalThis.SanGuoSound?.impact?.(beat);
        if(beat.vitals)update(beat.to,beat.vitals.hp,beat.vitals.block,prev);
        else if(beat.hp!=null&&!beat.after&&beat.to===hero&&!beat.own){
          const current=Number(document.querySelector('.life .current-hp').textContent);
          update(hero,current+beat.hp,null,prev);
        }
        board(beat.after);
        if(beat.after)update(hero,beat.after.hp,null,prev);
        if(beat.own)update(hero,beat.own.hp,beat.own.block,prev);
        await wait(duration-impact);
        fx.clear();
      }
    }finally{
      skip();game.inert=false;
      if(focus)game.querySelector('[data-testid="'+CSS.escape(focus)+'"]')?.focus({preventScroll:true});
      fx.clear();
    }
  }
  globalThis.SanGuoSequence=Object.freeze({compose,play});
})();
