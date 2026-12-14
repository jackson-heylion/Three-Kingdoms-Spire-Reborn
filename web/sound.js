/* Opt-in procedural score. One resonant pluck, a filtered second harmonic and
 * occasional soft drum strokes. No recordings, downloads or autoplay. */
(() => {
  'use strict';
  const pentatonic=[0,2,4,7,9,12,14,16,19,21];
  const phrases=[
    [0,4,3,2,1,3,2,null,0,2,1,0,3,null,4,3],
    [2,1,0,3,5,4,3,null,2,1,0,1,4,2,1,null],
    [3,4,6,5,3,2,3,null,6,5,4,2,1,null,2,1],
    [4,5,7,6,4,3,1,null,2,4,3,2,1,0,null,null],
    [2,4,3,0,2,3,6,null,5,3,4,2,1,0,null,null]
  ];
  let ctx,out,enabled=false,vol=.45,combat=false,timer,step=0,act=0;
  function tone(freq,gain,duration,delay=0,wave='sine',end=freq){
    if(!enabled||!ctx||ctx.state!=='running')return;
    const o=ctx.createOscillator(),g=ctx.createGain(),t=ctx.currentTime+delay;
    o.type=wave;
    o.frequency.setValueAtTime(freq,t);
    o.frequency.exponentialRampToValueAtTime(end,t+Math.min(.14,duration));
    g.gain.setValueAtTime(.0001,t);
    g.gain.exponentialRampToValueAtTime(gain,t+.009);
    g.gain.exponentialRampToValueAtTime(.0001,t+duration);
    o.connect(g).connect(out);
    o.start(t);o.stop(t+duration+.01);
  }
  function pluck(note,delay=0,gain=.21){
    const f=196*2**(pentatonic[note]/12);
    tone(f,gain,1.84,delay,'triangle');
    tone(2.01*f,gain*.25,.45,delay);
    tone(f*1.005,gain*.21,1.26,delay+.127);
  }
  function beat(){
    if(enabled&&!document.hidden){
      const i=step++%16,n=phrases[act][i];
      if(n!=null)pluck(n,0,.127);
      if(i%4===0)tone(i===8?73.42:98,.15,2.45);
      if(combat&&i%2===0)tone(180,.26,.32,0,'sine',49);
    }
    timer=setTimeout(beat,combat?420:740);
  }
  function unlock(){
    if(!enabled)return;
    const Audio=globalThis.AudioContext||globalThis.webkitAudioContext;
    if(!Audio)throw new Error('此浏览器不支持合成声音');
    if(!ctx){
      ctx=new Audio();
      out=ctx.createGain();out.gain.value=vol;
      out.connect(ctx.destination);
      beat();
    }
    if(ctx.state==='suspended')ctx.resume().catch(()=>{});
  }
  function configure(p){
    enabled=!!p.sound;vol=Math.max(0,Math.min(1,Number(p.volume)/100));
    if(out)out.gain.setTargetAtTime(enabled?vol:0,ctx.currentTime,.03);
  }
  function impact(b){
    if(!enabled)return;
    if(b.block||b.protected){
      tone(812,.135,.17,0,'triangle',720);tone(1244,.07,.2,.018,'sine',1050);
    }
    if(b.hp<0)tone(162,.42,.23,b.block ? .026 : 0,'triangle',48);
    else if(b.hp>0||b.kind==='heal'){
      tone(392,.11,.25);tone(523,.09,.21,.05);
    }else if(!b.block&&!b.protected)tone(320,.13,.18,0,'sine',b.kind==='debuff'?170:508);
  }
  function play(event){
    if(!enabled)return;
    if(event==='won'||event==='reward'||event==='new'){
      [0,2,3,5,7].slice(0,event==='won'?5:3).forEach((n,i)=>pluck(n,i*.16));
    }else if(event==='lost'){
      [4,3,0].forEach((n,i)=>pluck(n,i*.22));
    }else if(event==='play'||event==='assault_gate'){
      tone(433,.26,.15,0,'triangle',124);tone(177,.37,.46,.075,'sine',48);
    }else if(event==='end_turn'||event==='combat')tone(169,.32,.57,0,'sine',51);
    else tone(680,.18,.125,0,'sine',379);
  }
  document.addEventListener('visibilitychange',()=>{
    if(!ctx)return;
    if(document.hidden)ctx.suspend().catch(()=>{});
    else if(enabled)unlock();
  });
  window.addEventListener('pagehide',()=>{if(ctx)ctx.suspend().catch(()=>{});});
  globalThis.SanGuoSound=Object.freeze({configure,unlock,play,impact,
    state:(a,inBattle)=>{act=Math.max(0,Math.min(4,a));combat=inBattle;}});
})();
