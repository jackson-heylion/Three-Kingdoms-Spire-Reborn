//! Read-only projections for the graphical client.
use super::HEROES;
use game::{
    Action, Card, Difficulty, Game, Stage,
    archetypes::Doctrine,
    builds,
    challenges::ChallengeModifier,
    content::{self, Effect, Hero, card_spec},
    items, lore,
    progression::{self, Profile},
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub(super) fn code(h: Hero) -> &'static str {
    match h {
        Hero::GuanYu => "guanyu",
        Hero::ZhugeLiang => "zhuge",
        Hero::SunShangxiang => "sun",
        Hero::CaoCao => "cao",
        Hero::LuBu => "lubu",
    }
}
pub(super) fn narrative(line: &str) -> String {
    let mut out = line
        .replace(" assault ", "破门")
        .replace("输入 choose 0 跳过", "选择放弃奖励");
    if let Some((_, rest)) = line.split_once("结下【")
        && let Some((flag, _)) = rest.split_once('】')
        && let Some(beat) = lore::BEATS.iter().find(|b| b.flag == flag)
    {
        out = out.replace(
            &format!("结下【{flag}】"),
            &format!("与{}结缘", beat.character),
        );
    }
    out
}
fn card_face(id: &str) -> Value {
    use Effect::*;
    let Some(spec) = card_spec(id) else {
        return Value::Null;
    };
    let kind = match spec.effect {
        Guard(_) | GuardEnergy(_) | XGuard(_) | Thorns(_) => "guard",
        Power(_, _) => "power",
        Heal(_) | Companion(_) => "heal",
        Unplayable => "curse",
        Poison(_) | HitPoison(_, _) | WeakAll(_) | ApplyVulnerable(_) => "hex",
        All(_) => "sweep",
        hit if hit.requires_target() => "strike",
        _ => "scheme",
    };
    let upgrade = match spec.effect {
        Unplayable => "不可打出",
        Power(_, _) => "军略层数 +1",
        Strength(_) => "武勇 +1",
        Energy(_) => "军令 +1",
        Draw(_) | DrawEnergy(_, _) => "抽牌数 +1",
        XHit(_) | XGuard(_) => "每点军令效果 +2",
        Generate(_, _) => "临时牌数 +1",
        TutorAttack | CopyDiscard | Tactics(_) | WeakAll(_) | ApplyVulnerable(_) => "固定效果",
        _ => "主效果 +3",
    };
    json!({"id":id,"name":spec.name,"description":spec.description,"kind":kind,
   "cost":spec.cost,"target":spec.effect.requires_target(),"exhaust":spec.exhaust,
   "retain":spec.retain,"ethereal":spec.ethereal,"upgrade":upgrade})
}
fn cards(cards: &[Card]) -> Vec<Value> {
    cards
        .iter()
        .map(|c| {
            let mut info = json!(c);
            info["title"] = json!(c.name());
            if let Some(spec) = card_spec(&c.id) {
                info["cost"] = json!(spec.energy_cost(c.enchantment.as_deref(), -1));
            }
            info
        })
        .collect()
}

pub fn catalog() -> Value {
    let heroes=HEROES.map(|h|json!({"id":code(h),"key":h,"name":h.name(),"hp":h.max_hp(),"signature":h.signature(),
 "doctrines":Doctrine::for_hero(h).map(|d|json!({"id":d.id(),"name":d.label(),"members":d.members()})),
 "builds":builds::for_hero(h).map(|p|json!({"name":p.name,"core":p.core,"support":p.support,"counter":p.counterplay,"risk":p.risk})).collect::<Vec<_>>()}));
    let mut all = BTreeMap::new();
    for &id in ["strike", "defend", "quest_tulu", "quest_resolved", "cursed"]
        .iter()
        .chain(content::REWARD_POOL)
        .chain(content::NEUTRAL_POOL)
        .chain(HEROES.into_iter().flat_map(content::hero_pool))
    {
        all.insert(id, card_face(id));
    }
    let enemies = content::ENEMY_IDS
        .iter()
        .map(|&id| {
            (
                id,
                json!({"name":content::enemy_name(id),"hp":content::enemy_hp(id)}),
            )
        })
        .collect::<BTreeMap<_, _>>();
    let chapters = include_str!("../../../data/novel_chapters.tsv")
        .lines()
        .filter(|line| line.as_bytes().first().is_some_and(u8::is_ascii_digit))
        .filter_map(|line| line.split('\t').nth(1))
        .collect::<Vec<_>>();
    json!({"heroes":heroes,"tiers":Difficulty::ALL.map(|d|json!({"id":d.id(),"name":d.name(),"rules":d.rules_summary()})),
   "modifiers":ChallengeModifier::ALL.map(|m|json!({"id":m.id(),"name":m.name(),"description":m.description()})),
   "cards":all,"enemies":enemies,"relics":items::RELICS,"potions":items::POTIONS,
   "boons":items::BOONS,"chapters":chapters,"beats":lore::BEATS.len(),"bonds":lore::BONDS.len(),"endings":lore::EASTER_EGGS.len()})
}

fn story(g: &Game) -> Value {
    if g.stage != Stage::Story {
        return Value::Null;
    }
    let hint = g.lore_hint();
    let mut lines = hint.lines();
    let heading = lines.next().unwrap_or_default();
    let beat = g
        .lore_current
        .as_deref()
        .and_then(lore::beat)
        .filter(|_| !g.in_council());
    let (title, premise, chapter, character) = if g.in_council() {
        let (title, detail) = heading
            .strip_prefix('【')
            .unwrap_or(heading)
            .split_once('】')
            .unwrap_or((heading, ""));
        (title, detail, None, "")
    } else if let Some(beat) = beat {
        (beat.title, beat.premise, Some(beat.chapter), beat.character)
    } else {
        (
            g.story_options().split('：').next().unwrap_or("奇遇"),
            "",
            None,
            "",
        )
    };
    let mut choices = BTreeMap::new();
    if beat.is_none() && !g.in_council() {
        for (i, label) in g.story_choice_labels().iter().enumerate() {
            choices.insert(
                i + 1,
                label.split_once(' ').map_or(*label, |(_, tail)| tail),
            );
        }
    }
    for line in lines {
        if let Some((prefix, text)) = line.trim().split_once(". ")
            && let Ok(index) = prefix.parse::<usize>()
            && (1..=5).contains(&index)
        {
            choices.insert(index, text);
        }
    }
    if let Some(label) = g.story_fourth_option() {
        choices.entry(4).or_insert(label);
    }
    if let Some(label) = g.story_fifth_option() {
        choices.entry(5).or_insert(label);
    }
    let options = choices
        .into_iter()
        .map(|(index, text)| json!({"index":index,"text":text}))
        .collect::<Vec<_>>();
    json!({"title":title,"premise":premise,"chapter":chapter,"character":character,
        "choices":options,"council":g.in_council(),"event":g.event_id})
}

fn battle(g: &Game) -> Value {
    let Some(b) = &g.battle else {
        return Value::Null;
    };
    let mut obj = json!(b);
    let mut hand = cards(&b.hand);
    for (i, card) in hand.iter_mut().enumerate() {
        if let Ok(Some(opts)) = g.secondary_choices(i + 1) {
            card["secondary"] = json!(
                opts.iter()
                    .map(|(index, c)| json!({"index":index,"name":c.name(),"id":c.id}))
                    .collect::<Vec<_>>()
            );
        }
    }
    obj["hand"] = json!(hand);
    obj["draw"] = json!(cards(&b.draw).into_iter().rev().collect::<Vec<_>>());
    obj["discard"] = json!(cards(&b.discard).into_iter().rev().collect::<Vec<_>>());
    obj["exhausted"] = json!(cards(&b.exhausted).into_iter().rev().collect::<Vec<_>>());
    for (i, f) in b.foes.iter().enumerate() {
        obj["foes"][i]["name"] = json!(f.name());
        obj["foes"][i]["forecast"] = json!(f.intent.label());
        obj["foes"][i]["transition"] = json!(g.phase_transition_hint(i));
    }
    for (i, p) in b.powers.iter().enumerate() {
        obj["powers"][i]["name"] = json!(p.id.name());
        obj["powers"][i]["description"] = json!(p.id.description());
    }
    obj["objective"] = json!(g.tactical_objective().as_deref().map(narrative));
    obj["cargo_loss"] = json!(g.projected_cargo_loss());
    obj["siege"]=json!(b.siege_status().map(|s|json!({"hp":s.gate_hp,"defenders":s.defenders,
   "damage":s.damage_per_breach,"needed":s.breaches_needed,"turns":s.turns_left,"cost":s.cost,"ready":s.can_assault})));
    obj
}

/// No future deck order or next rewards in a trial action.
pub fn preview(g: &Game, next: &Game) -> Value {
    let start = g.battle.as_ref().expect("accepted battle action");
    let end = next.battle.as_ref();
    let foes = start
        .foes
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let after = end.and_then(|b| b.foes.get(i)).filter(|n| n.id == f.id);
            json!({"hit":after.map(|n|(f.hp-n.hp).max(0)).unwrap_or(0),
     "guard":after.map(|n|(f.block-n.block).max(0)).unwrap_or(0)})
        })
        .collect::<Vec<_>>();
    json!({"stage":next.stage,"hp":next.hp,"hp_delta":next.hp-g.hp,"foes":foes,
    "block":end.map(|b|b.block),"energy":end.map(|b|b.energy),"troops":end.map(|b|b.troops_hp),
    "gate":end.and_then(|b|b.siege_gate_hp)})
}

pub fn game(g: &Game) -> Value {
    let rows = g.campaign_rows();
    let act = if g.stage == Stage::Map {
        g.floor / rows
    } else {
        g.floor.saturating_sub(1) / rows
    };
    let mut route = Vec::new();
    if g.stage == Stage::Map {
        let row = usize::from(g.floor % rows);
        for (i, node) in g.route.iter().enumerate() {
            let lane = g.route_lanes.get(i).copied().unwrap_or(i as u8);
            let map = g.act_map.as_ref();
            route.push(json!({"index":i+1,"lane":lane,"node":node,"name":node.name(),
     "hint":g.route_option_hint(i+1).as_deref().map(narrative),
     "terrain":map.map(|m|m.terrain_at(row,lane)),"score":map.map(|m|m.score_route(row,lane,g.hp,g.max_hp,g.gold))}));
        }
    }
    let bonds=g.active_bonds().iter().map(|b|json!({"name":b.companion,"relation":b.relation.name(),"note":b.note,"chapter":b.chapter})).collect::<Vec<_>>();
    let endings = lore::EASTER_EGGS
        .iter()
        .filter(|e| g.easter_unlocked.iter().any(|s| s == e.id))
        .map(|e| json!({"name":e.name,"hint":e.hint,"chapters":e.chapters}))
        .collect::<Vec<_>>();
    let mut market = cards(&g.market);
    for (i, offer) in market.iter_mut().enumerate() {
        offer["price"] = json!(Game::market_card_price(i + 1));
    }
    let mut result = json!({
      "hero":code(g.hero),"name":g.hero.name(),"seed":g.seed.to_string(),"revision":g.revision.to_string(),
      "run_id":g.run_id,"mode":g.mode,"difficulty":g.difficulty,"ascension":g.ascension,
      "stage":g.stage,"floor":g.floor,"rows":rows,"max_floor":g.campaign_max_floor(),
      "act":act,"act_name":g.act_title(act),"last_node":g.last_node,"map_lane":g.map_lane,
      "route":route,"act_map":g.act_map,"council_hint":g.uncommitted_council_hint(),
      "hp":g.hp,"max_hp":g.max_hp,"gold":g.gold,"victories":g.victories,
      "deck":cards(&g.deck),"relics":g.relics,"potions":g.potion_bag,"boons":g.boons,
      "battle":battle(g),"rewards":cards(&g.rewards),"boon_choices":g.boon_choices,
      "market":market,"shop_relic":g.shop_relic,"removal_price":g.card_removal_price(),
      "drill":g.camp_drill_hp_gain(),"story":story(g)
    });
    result["market_upgrade"] = json!(g.market_upgrade_price().filter(|_| !g.market_upgraded));
    result["stats"] = json!(g.telemetry.totals);
    result["score"] = json!(progression::score(g));
    result["log"] = json!(g.log.iter().map(|line| narrative(line)).collect::<Vec<_>>());
    result["defeat"] = json!(g.defeat_diagnosis());
    result["bonds"] = json!(bonds);
    result["endings"] = json!(endings);
    result["doctrine"] = json!(g.doctrine);
    result["effective"] = json!(g.effective_doctrine().map(Doctrine::id));
    result["variants"] = json!(g.variants);
    result["modifiers"] = json!(g.modifiers);
    result["expanded"] = json!(g.has_expanded_history_rules());
    result["history"] = json!(g.action_history.as_ref().map(Vec::len));
    result
}

pub fn archive(profile: &Profile, current: Option<&Game>) -> Value {
    let seen = current
        .into_iter()
        .flat_map(|g| g.lore_seen.iter().filter_map(|id| lore::beat(id)))
        .map(|beat| {
            json!({"name":beat.title,"character":beat.character,"chapter":beat.chapter,
    "premise":beat.premise,"vow":current.is_some_and(|g|g.lore_flags.iter().any(|f|f==beat.flag))})
        })
        .collect::<Vec<_>>();
    let history = current
        .and_then(|g| g.action_history.as_ref())
        .map(|steps| {
            steps
                .iter()
                .map(|a| match a {
                    Action::RegisterReaction { .. } => json!({"type":"register_reaction"}),
                    _ => json!(a),
                })
                .collect::<Vec<_>>()
        });
    let records=profile.records.iter().rev().map(|r|json!({
   "hero":code(r.hero),"name":r.hero.name(),"floor":r.floor,"score":r.score,"mode":r.mode,"difficulty":r.difficulty,
   "won":r.won,"seed":r.seed.to_string(),"ascension":r.ascension,"deck_size":r.deck_size
 })).collect::<Vec<_>>();
    json!({"seen":seen,"history":history,"records":records,"achievements":profile.achievement_progress()})
}
