/** Run the exact WebAssembly shipped to browsers. No simulated game rules. */
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import '../bridge.js';
import '../store.js';
import '../combat-sequence.js';

const wasm=readFileSync(process.argv[2]||'dist/web/tks_web.wasm');
const vm=await SanGuoCore.instantiate(wasm);
const run=(op,data={})=>vm.call({op,...data});
let current;
const start=(id,opts)=>current=run('new',{hero:'guanyu',difficulty:'warlords',seed:'247510',run_id:id,...opts});
const step=action=>current=run('act',{revision:current.game.revision,action});
const status=()=>run('export').snapshot;
const catalog=run('catalog');
assert.equal(catalog.heroes.length,5);
assert.equal(catalog.chapters.length,120);
assert.equal(Object.keys(catalog.enemies).length,35);
assert.equal(Object.keys(catalog.cards).length,112);
assert.ok(Object.values(catalog.cards).every(c=>c?.name&&c.description));

for(const h of catalog.heroes){
  for(const d of catalog.tiers){
    start('matrix-'+h.id+'-'+d.id,{hero:h.id,difficulty:d.id,seed:'18446744073709551615'});
    assert.equal(current.game.hero,h.id);
    assert.equal(current.game.difficulty,d.id);
    assert.equal(current.game.max_floor,40);
    assert.equal(current.game.seed,'18446744073709551615');
    step({type:'choose',index:1});
    assert.equal(current.game.stage,'combat');
    const untouched=status();
    assert.throws(()=>step({type:'play',index:77,target:1}));
    assert.throws(()=>run('act',{action:{type:'end_turn'},revision:'0'}));
    assert.throws(()=>run('restore',{snapshot:'{bad'}));
    assert.throws(()=>run('restore',{snapshot:untouched,expected:'7'}));
    assert.equal(status(),untouched);
    assert.equal(run('verify').steps,1);
  }
}

for(const [i,mode] of ['daily','custom','standard'].entries()){
  start('legacy-'+i,{mode,date:'2026-12-14',difficulty:null});
  assert.equal(current.game.max_floor,21);
  assert.equal(current.game.mode,mode);
  if(mode==='custom')assert.throws(()=>step({type:'set_modifier',id:'thin_supplies',enabled:true}));
  step({type:'set_variants',act1:0,act2:1,act3:0});
  step({type:'choose',index:1});
  for(let n=0;n<60&&current.game.stage==='combat';n++)step({type:'end_turn'});
  assert.equal(current.game.stage,'lost');
  assert.equal(run('verify').steps,Number(current.game.revision));
  const losses=JSON.parse(current.chronicle).losses;
  const restored=run('restore',{snapshot:status(),chronicle:current.chronicle});
  assert.equal(JSON.parse(restored.chronicle).losses,losses);
}
start('boundary',{difficulty:'destiny'});
step({type:'set_expanded_variants',act1:1,act2:1,act3:0,act4:1,act5:1});
step({type:'set_doctrine',id:'guan_oath'});
assert.equal(current.game.doctrine,'guan_oath');
assert.equal(run('verify').steps,2);

const fixture=new URL('../../tests/fixtures/campaign_guanyu_247510_warlords.txt',import.meta.url);
const actions=readFileSync(fixture,'utf8').split(/\r?\n/).flatMap(line=>{
  const [type,...args]=line.trim().split(' ');
  const [index,target]=args.map(Number);
  if(type==='choose')return [{type,index}];
  if(type==='play')return [{type,index,target}];
  if(type==='use')return [{type:'use_potion_at',slot:index,target}];
  if(type==='end')return [{type:'end_turn'}];
  if(type==='assault')return [{type:'assault_gate'}];
  return [];
});
assert.equal(actions.length,303);
const phases=new Set();
start('natural-game');
const anchor=status();
for(const [i,action] of actions.entries()){
  const g=current.game;phases.add(g.stage);
  let preview;
  if(g.stage==='combat'){
    preview=run('preview',{revision:g.revision,action});
    assert.equal(run('view').game.revision,String(i));
    assert.equal(preview.combat,undefined);
  }
  step(action);
  assert.equal(current.game.revision,String(i+1));
  if(preview){
    assert.equal(current.game.stage,preview.stage);
    assert.equal(current.game.hp,preview.hp);
    const report=SanGuoSequence.compose(g,current,action,catalog);
    assert.ok(report.beats.length>0);
    assert.equal(SanGuoSequence.compose(current.game,current,action,catalog),null);
    const {events,impacts,moves}=current.combat;
    assert.deepEqual(report.beats.filter(b=>b.vitals).map(b=>b.vitals),impacts);
    for(const b of report.beats.filter(b=>b.vitals)){
      const event=events[b.vitals.at];
      assert.equal(Math.abs(b.hp),event.amount);
      assert.equal(Math.abs(b.block||0),b.vitals.blocked);
      assert.equal(b.protected,b.vitals.protected);
      if(event.kind==='damage_received')assert.equal(b.from,'enemy-'+(Number(event.source.slice(4))+1));
      else assert.equal(b.to,'enemy-'+(Number(event.target.slice(4))+1));
    }
    for(const m of moves)assert.ok(report.beats.some(b=>b.from==='enemy-'+(m.index+1)&&b.before===m.before));
    if(i+1===61)assert.match(report.summary,/张角 雷咒.*护甲挡 6.*未伤体力/);
    if(i+1===97)assert.deepEqual(report.beats.map(b=>[b.from,b.block,b.hp]),[['enemy-1',-11,0],['enemy-2',-4,-7]]);
    if(i+1===101)assert.deepEqual(report.beats.map(b=>b.title),['进攻','反刺','防御']);
    if(i+1===156)assert.deepEqual(report.beats.map(b=>b.title),['诡计','进攻']);
    if(i+1===227)assert.deepEqual(report.beats.map(b=>b.title),['焚营','转入二阶段','防御']);
  }
  if(i===49||i===179){
    const full=status();
    current=run('restore',{snapshot:anchor,chronicle:current.chronicle,
      actions:actions.slice(0,i+1),expected:String(i+1)});
    assert.equal(status(),full);
    assert.equal(current.combat,undefined);
  }
}
assert.equal(current.game.stage,'won');
assert.equal(current.game.floor,40);
assert.equal(current.game.hp,121);
assert.equal(current.game.gold,253);
assert.equal(current.game.score,5422);
assert.equal(run('verify').steps,303);
const final=status(),profile=current.chronicle;
assert.equal(JSON.parse(profile).wins,1);
assert.equal(run('review',{revision:'0'}).floor,0);
assert.equal(run('review',{revision:'4'}).stage,'combat');
assert.equal(status(),final);
current=run('restore',{snapshot:final,chronicle:profile});
assert.equal(status(),final);
assert.equal(current.chronicle,profile);
const packed=SanGuoStore.pack(current,await SanGuoStore.anchor(final),[]);
await SanGuoStore.unpack(vm,packed);
assert.equal(status(),final);
await assert.rejects(()=>SanGuoStore.unpack(vm,{...packed,expected:'304'}));
current=run('restore',{snapshot:anchor,chronicle:profile,actions,expected:'303'});
assert.equal(status(),final);
assert.equal(current.chronicle,profile);
console.log('WASM: 5 heroes × 3 tiers, legacy, rollback, preview, saves, replay, defeat and victory.',
   {phases:[...phases],hp:current.game.hp,gold:current.game.gold,points:current.game.score,
    bytes:wasm.length,saveBytes:Buffer.byteLength(final),checkpoint:packed.snapshot.length});
