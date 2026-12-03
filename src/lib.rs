//! UI-free deterministic game engine. Safe to reuse from Swift/UniFFI and wasm.
//! Every authoritative mutation goes through Game::apply(Action).
pub mod archetypes;
pub mod builds;
pub mod combat;
pub mod event_stack;
pub mod resource_events;
pub mod rng_events;
mod rng_runtime;
pub mod event_parent;
mod combat_dispatch;
pub mod combat_resource_events;
pub mod foe_board_events;
pub mod card_zone_events;
pub mod combat_effect_events;
pub mod campaign_authority;
pub mod telemetry;
pub mod telemetry_authority;
pub use telemetry::{CombatCounters, CombatTelemetry, TurnTelemetry, MAX_RECENT_TURN_METRICS};
#[cfg(test)]
mod boss_reward_regression_tests;
mod game_setup;
mod game_validation;
pub mod battle_runtime_events;
mod action_commit;
mod replay;
pub mod challenges;
pub mod difficulty;
pub use difficulty::Difficulty;
pub mod content;
pub mod items;
pub mod lore;
pub mod map;
pub mod progression;
pub mod persistence;

use combat::{CombatEvent, EventKind, MAX_RECENT_EVENTS, PowerId, PowerStack};
use challenges::ChallengeModifier;
use content::{Effect, Hero, REWARD_POOL, NEUTRAL_POOL, hero_pool, card_spec, enemy_name, enemy_hp};
use serde::{Deserialize, Serialize};

pub const SAVE_VERSION: u32 = 2;
/// V2 is the serialization format; this independent epoch selects expanded
/// campaign rules. An omitted epoch retains the already shipped rules.
pub const EXPANDED_RULES_REVISION: u8 = 1;

pub(crate) fn is_baseline_expanded_rules(revision: &u8) -> bool {
    *revision == 0
}
pub const MAX_FLOOR: u8 = 21;
pub const EXPANDED_MAX_FLOOR: u8 = 40;
const BREAKOUT_TURN_LIMIT: u32 = 4;
const SIEGE_TURN_LIMIT: u32 = 5;
const SIEGE_GATE_MAX_HP: u8 = 12;
const SIEGE_ASSAULT_COST: i32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunMode {
    #[default] Standard,
    Daily,
    Custom,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Card {
    pub id: String,
    pub upgraded: bool,
    #[serde(default)] pub enchantment: Option<String>,
    #[serde(default)] pub quest_progress: u8,
    #[serde(default)] pub temporary: bool,
}
impl Card {
    pub fn new(id: &str) -> Self {
        Self { id: id.into(), upgraded: false, enchantment: None, quest_progress: 0, temporary: false }
    }
    pub fn name(&self) -> String {
        let base = card_spec(&self.id).map_or("未知牌", |s| s.name);
        let upgraded = if self.upgraded { "+" } else { "" };
        let enchant = self.enchantment.as_ref().map_or(String::new(), |kind| format!("·{kind}"));
        let temporary = if self.temporary { "·临时" } else { "" };
        format!("{base}{upgraded}{enchant}{temporary}")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage { Map, Combat, Reward, Camp, Market, Story, Ancient, Won, Lost }

/// Optional Wuchao war council for opt-in 40-floor campaigns only.
/// A pending plan is paid for during act II and settles on the first act-III battle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WuchaoPlan {
    Council,
    RaidPending,
    FortifyPending,
    DeclinePending,
    RaidResolved,
    FortifyResolved,
    DeclineResolved,
}

/// Red Cliffs decision: act-III battle and act-IV aftermath settle separately.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChibiPlan {
    Council,
    FirePending, FleetPending, DeclinePending,
    FireBattleResolved, FleetBattleResolved, DeclineBattleResolved,
    FireSettled, FleetSettled, DeclineSettled,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JietingPlan {
    Council,
    WaterPending, HillPending, RetreatPending,
    WaterResolved, HillResolved, RetreatResolved,
    WaterSettled, HillSettled, RetreatSettled,
}

/// Lu Bu's mid-to-late Xiapi breakthrough tactical council (act III/IV -> boss).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum XiapiPlan {
    Council,
    SplitPending, DefensePending, ChargePending,
    SplitResolved, DefenseResolved, ChargeResolved,
    SplitSettled, DefenseSettled, ChargeSettled,
}

/// Guan Yu's Act-IV Xiangfan flood & Jingzhou dike tactical council.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum XiangfanPlan {
    Council,
    FloodPending, DikePending, HoldPending,
    FloodResolved, DikeResolved, HoldResolved,
    FloodSettled, DikeSettled, HoldSettled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Node { Battle, Elite, Camp, Market, Story, Boss }
impl Node {
    pub fn name(self) -> &'static str {
        match self {
            Self::Battle => "遭遇战", Self::Elite => "精英战", Self::Camp => "营寨",
            Self::Market => "军市", Self::Story => "奇遇", Self::Boss => "关底统帅",
        }
    }
}

/// Boss signatures are serialized as intent data, not inferred only at execution.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BossMove {
    Thunder(i32),      // 张角：雷咒，实际伤血后虚弱
    TigerRush(i32),    // 孙坚：多段虎袭
    TyrantLevy(i32),   // 董卓：进攻兼军资劫掠
    GrandAlliance(i32),// 袁绍：在场友军列阵护卫
    HiddenScheme(u8),  // 司马懿：削减下回合军令
    Mirage(i32),       // 左慈：回复并立盾
    FireCamp(u8),      // 陆逊：积累可用防御牌扑灭的焚营火势
    WhiteClothes,      // 吕蒙：按回合末护甲判定是否识破白衣伏兵
    NorthernExpedition(u8), // 姜维：兵粮封锁，可用护甲识破并反制
    StarOmen(u8),           // 左慈：星象幻阵，防守可反制
    YinpingFlank(u8),       // 邓艾：阴平偷渡，可用连贯出牌截击
}
impl BossMove {
    pub fn label(&self) -> String {
        match self {
            Self::Thunder(n) => format!("雷咒 {n}伤害，伤血施加虚弱"),
            Self::TigerRush(n) => format!("虎袭 {n}×2（进阶3段）"),
            Self::TyrantLevy(n) => format!("暴政 {n}伤害，并掠夺金钱"),
            Self::GrandAlliance(n) => format!("盟军列阵 全军护甲+{n}"),
            Self::HiddenScheme(n) => format!("暗度陈仓 下回合军令-{n}"),
            Self::Mirage(n) => format!("幻身遁甲 回复{n}并获得护甲"),
            Self::FireCamp(n) => format!("焚营火攻：增添{n}层火势（每层回合末灼伤2体力；打出防御牌可扑灭）"),
            Self::WhiteClothes => "白衣渡江：回合末护甲至少8可识破伏兵并使吕蒙易伤；否则下回合军令-1".into(),
            Self::NorthernExpedition(n) => format!("北伐断粮：回合末护甲至少{}可守住粮道并使姜维易伤；否则下回合军令-1并混入军心涣散", 8 + i32::from(*n) * 2),
            Self::StarOmen(phase) => format!("星象幻阵：回合末护甲至少{}可识破幻象并使左慈易伤；否则左慈加甲且弃牌堆混入军心涣散", 9 + i32::from(*phase) * 2),
            Self::YinpingFlank(phase) => format!("阴平偷渡：本回合打出至少{}张牌或回合末护甲达到{}可截击并对邓艾造成{}点无视护甲伤害、使其易伤；仅靠护甲封锁还能令邓艾下回合攻击虚弱；否则损失至多{}金且敌军加甲{}", 3 + u32::from(*phase), 10 + 2 * i32::from(*phase), 4 + 2 * i32::from(*phase), 10 + 5 * i32::from(*phase > 0), if *phase > 0 { "；二阶段首次失守还会召集援兵（下回合才行动）；存活援军在偶数回合预告协同护阵、为邓艾加甲，可先击杀；已有援军时护甲达10可牵制援军；未牵制的存活援军会额外掠金至多5（未截击仍会失金）" } else { "" }),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Intent {
    Attack(i32),
    MultiAttack(i32, u8),
    Hex(u8, u8),
    Guard(i32),
    Rally(i32),
    Assist(i32),
    Boss(BossMove),
}
impl Intent {
    pub fn label(&self) -> String {
        match self {
            Self::Attack(n) => format!("进攻 {n}"),
            Self::MultiAttack(n, hits) => format!("连击 {n}×{hits}"),
            Self::Hex(weak, vuln) => format!("诡计 虚弱{weak}/易伤{vuln}"),
            Self::Guard(n) => format!("防御 {n}"),
            Self::Rally(n) => format!("聚势 +{n}"),
            Self::Assist(n) => format!("协同护阵 友军护甲+{n}"),
            Self::Boss(action) => action.label(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Foe {
    pub id: String,
    pub hp: i32,
    pub max_hp: i32,
    pub block: i32,
    pub strength: i32,
    pub poison: i32,
    pub vulnerable: u8,
    #[serde(default)]
    pub weak: u8,
    pub intent: Intent,
    #[serde(default)] pub phase: u8,
}
impl Foe {
    pub fn name(&self) -> &'static str { enemy_name(&self.id) }

    fn has_second_phase(&self) -> bool {
        matches!(self.id.as_str(), "zhangjiao" | "sunjian" | "dongzhuo" | "yuanshao"
            | "simayi" | "zuoci" | "luxun" | "lumeng" | "jiangwei" | "dengai"
            | "elite" | "war_elephant" | "royal_guard" | "tiger_general" | "sacred_beast")
    }

    fn phase_transition_pending(&self) -> bool {
        self.hp > 0 && self.phase == 0 && self.hp * 2 <= self.max_hp
            && self.has_second_phase()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Battle {
    pub foes: Vec<Foe>,
    pub draw: Vec<Card>,
    pub hand: Vec<Card>,
    pub discard: Vec<Card>,
    pub exhausted: Vec<Card>,
    pub energy: i32,
    pub block: i32,
    pub strength: i32,
    pub weak: u8,
    #[serde(default)] pub vulnerable: u8,
    #[serde(default)] pub momentum: i32,
    #[serde(default)] pub scheme: i32,
    #[serde(default)] pub combo: i32,
    #[serde(default)] pub command: i32,
    #[serde(default)] pub fury: i32,
    #[serde(default)] pub thorns: i32,
    #[serde(default)] pub played: u32,
    #[serde(default)] pub played_this_turn: u8,
    #[serde(default)] pub last_turn_cards: u8,
    #[serde(default)] pub next_turn_energy_penalty: u8,
    #[serde(default)] pub wildfire: u8,
    /// Cargo exists only for the expanded second-floor convoy encounter.
    #[serde(default, skip_serializing_if = "Option::is_none")] pub convoy_hp: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub convoy_cover: Option<u8>,
    #[serde(default)] pub troops_hp: i32,
    #[serde(default)] pub troops_attack: i32,
    #[serde(default)] pub discard_tokens: i32,
    #[serde(default)] pub powers: Vec<PowerStack>,
    #[serde(default)] pub events: Vec<CombatEvent>,
    #[serde(default)] pub event_seq: u64,
    #[serde(default, skip_serializing_if = "event_stack::Stack::is_empty")] pub reactions: event_stack::Stack,
    #[serde(default)] pub thought_used: bool,
    /// Set only by real blockable damage that breaks the ambush vanguard shield.
    #[serde(default)] pub ambush_armor_broken: bool,
    /// Fourth-floor siege objective: breach the gate by the end of turn five.
    #[serde(default, skip_serializing_if = "Option::is_none")] pub siege_gate_hp: Option<u8>,
    pub turn: u32,
}

/// Read-only view used by the terminal. It is not serialized or replayed.
#[derive(Debug, PartialEq, Eq)]
pub struct SiegeStatus {
    pub gate_hp: u8,
    pub defenders: usize,
    pub damage_per_breach: u8,
    pub breaches_needed: u8,
    /// Includes the current turn.
    pub turns_left: u32,
    pub cost: i32,
    pub can_assault: bool,
}

impl Battle {
    fn siege_breach_damage(&self) -> u8 {
        if self.foes.iter().all(|foe| foe.hp == 0) { 6 } else { 4 }
    }

    pub fn siege_status(&self) -> Option<SiegeStatus> {
        let gate_hp = self.siege_gate_hp.filter(|&hp| hp > 0)?;
        let damage_per_breach = self.siege_breach_damage();
        Some(SiegeStatus {
            gate_hp,
            defenders: self.foes.iter().filter(|foe| foe.hp > 0).count(),
            damage_per_breach,
            breaches_needed: gate_hp.div_ceil(damage_per_breach),
            turns_left: (SIEGE_TURN_LIMIT + 1).saturating_sub(self.turn),
            cost: SIEGE_ASSAULT_COST,
            can_assault: self.energy >= SIEGE_ASSAULT_COST,
        })
    }

    /// Poll events after a *current-battle* sequence number. Never mutates RNG or state.
    /// Gaps from the 80-event ring are reported, not silently hidden.
    pub fn events_after(&self, cursor: u64, limit: usize) -> combat::EventPage<'_> {
        let latest = self.event_seq;
        let oldest_available = self.events.first()
            .map_or(latest.saturating_add(1), |event| event.seq);
        if cursor > latest {
            return combat::EventPage {
                entries: &[], oldest_available, latest, missed: 0,
                next_cursor: latest, has_more: false, reset: true,
            };
        }
        let start = self.events.partition_point(|event| event.seq <= cursor);
        let end = start.saturating_add(limit.clamp(1, MAX_RECENT_EVENTS)).min(self.events.len());
        let entries = &self.events[start..end];
        let missed = oldest_available.saturating_sub(cursor.saturating_add(1));
        let next_cursor = entries.last().map_or(latest.max(cursor), |event| event.seq);
        combat::EventPage {
            entries, oldest_available, latest, missed, next_cursor,
            has_more: end < self.events.len(), reset: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Game {
    pub version: u32,
    pub revision: u64,
    pub seed: u64,
    pub rng_state: u64,
    /// Opt-in offline RNG call trace; never saved, never enabled during play.
    #[serde(skip)]
    pub(crate) rng_trace: Option<Vec<rng_events::RngCall>>,
    /// Transient synchronous dispatch parent; not part of V2 save bytes.
    #[serde(skip)]
    pub(crate) dispatch_parent: Option<event_parent::EventCoordinate>,
    /// Offline-only parent-edge trace; never enabled during normal gameplay.
    #[serde(skip)]
    pub(crate) event_parent_trace: Option<Vec<event_parent::EventParentRecord>>,
    /// Action-boundary RNG snapshots; absent in old V2 saves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rng_history: Option<Vec<rng_events::RngEvent>>,
    pub hero: Hero,
    pub hp: i32,
    pub max_hp: i32,
    pub gold: i32,
    pub floor: u8,
    pub stage: Stage,
    pub last_node: Option<Node>,
    pub route: Vec<Node>,
    pub deck: Vec<Card>,
    pub relics: Vec<String>,
    pub potions: u8,
    pub battle: Option<Battle>,
    /// Complete authoritative successful-action journal for new campaigns.
    /// Old V2 saves lack a journal and remain playable with None.
    #[serde(default, skip_serializing_if="Option::is_none")]
    pub action_history: Option<Vec<Action>>,
    /// Full ordered combat event stream for new campaigns; None for legacy saves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event_history: Option<Vec<event_stack::RunEvent>>,
    /// Versioned, action-boundary authority journal for persistent HP/max HP/gold.
    /// Old V2 saves omit it; missing history is never fabricated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource_history: Option<Vec<resource_events::ResourceEvent>>,
    /// Per-action combat energy/block/turn transitions; absent in legacy V2.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub battle_resource_history: Option<Vec<combat_resource_events::BattleResourceEvent>>,
    /// Full committed enemy board at each action boundary; absent in legacy V2.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub foe_board_history: Option<Vec<foe_board_events::FoeBoardEvent>>,
    /// Ordered card zones at successful action boundaries; absent in old V2.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_zone_history: Option<Vec<card_zone_events::CardZoneEvent>>,
    /// Action-boundary power stacks and dynamic listeners; absent in old V2 saves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub combat_effect_history: Option<Vec<combat_effect_events::CombatEffectEvent>>,
    /// Remaining active Battle scalars and bounded event window, absent in old V2.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub battle_runtime_history: Option<Vec<battle_runtime_events::BattleRuntimeEvent>>,
    /// Noncombat campaign authority; absent from pre-upgrade V2 saves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub campaign_history: Option<Vec<campaign_authority::CampaignEvent>>,
    /// Run-wide telemetry journal, absent in legacy V2 saves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub telemetry_history: Option<Vec<telemetry_authority::TelemetryEvent>>,
    /// Custom-only stable difficulty switches; omitted in old V2 saves.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modifiers: Vec<ChallengeModifier>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doctrine: Option<archetypes::Doctrine>,
    #[serde(default)] pub telemetry: CombatTelemetry,
    pub rewards: Vec<Card>,
    pub market: Vec<Card>,
    pub log: Vec<String>,
    #[serde(default)] pub ascension: u8,
    /// Explicit new-era three-tier campaign; None preserves original ascension rules.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub difficulty: Option<Difficulty>,
    #[serde(default, skip_serializing_if = "is_baseline_expanded_rules")]
    pub(crate) expanded_rules_revision: u8,
    #[serde(default)] pub event_id: u8,
    #[serde(default)] pub potion_bag: Vec<String>,
    #[serde(default)] pub shop_relic: Option<String>,
    #[serde(default)] pub relic_history: Vec<String>,
    #[serde(default)] pub victories: u32,
    #[serde(default)] pub boons: Vec<String>,
    #[serde(default)] pub boon_choices: Vec<String>,
    #[serde(default)] pub variants: Option<[u8; 3]>,
    #[serde(default)] pub mode: RunMode,
    #[serde(default)] pub run_id: String,
    /// Opt-in receipt for CLI campaigns whose separate chronicle start can be
    /// recovered after save.json committed but chronicle.json did not.
    /// Older V2 snapshots default to false and are never re-counted on load.
    #[serde(default)] pub profile_start_receipt: bool,
    #[serde(default)] pub act_map: Option<map::ActMap>,
    #[serde(default)] pub map_lane: Option<u8>,
    #[serde(default)] pub route_lanes: Vec<u8>,
    #[serde(default)] pub lore_flags: Vec<String>,
    #[serde(default)] pub lore_seen: Vec<String>,
    #[serde(default)] pub lore_current: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wuchao_plan: Option<WuchaoPlan>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chibi_plan: Option<ChibiPlan>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jieting_plan: Option<JietingPlan>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub xiapi_plan: Option<XiapiPlan>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub xiangfan_plan: Option<XiangfanPlan>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub market_upgraded: bool,
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub card_removals: u8,
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub camp_drills: u8,
    #[serde(default)] pub easter_unlocked: Vec<String>,
}

pub(crate) fn is_zero_u8(value: &u8) -> bool {
    *value == 0
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    Choose { index: usize },
    Play { index: usize, target: usize },
    PlaySelected { index: usize, target: usize, selection: usize },
    EndTurn,
    AssaultGate,
    UsePotion,
    UsePotionAt { slot: usize, target: usize },
    Upgrade { index: usize },
    Remove { index: usize },
    Enchant { index: usize, kind: String },
    Discard { index: usize },
    SetVariants { act1: u8, act2: u8, act3: u8 },
    /// New-campaign five-act branch selection; packed in existing three-byte save field.
    SetExpandedVariants { act1: u8, act2: u8, act3: u8, act4: u8, act5: u8 },
    SetDoctrine { id: String },
    SetModifier { id: String, enabled: bool },
    /// Explicit, replayable modding action. Only available in unranked custom battles.
    RegisterReaction { listener: event_stack::Listener },
    /// Remove a listener by its stable ID. Unranked custom battles only.
    UnregisterReaction { id: String },
}

struct ExpandedEchoRule {
    flag: &'static str,
    source: &'static str,
    hero: Option<Hero>,
    floors: &'static [u8],
    node: Node,
    active: bool,
    weak: i32,
    vuln: i32,
    pierce: i32,
    cover_gain: u8,
    route_note: &'static str,
    combat_note: &'static str,
    trigger_msg: &'static str,
}

impl Game {
    pub fn has_expanded_history_rules(&self) -> bool {
        self.difficulty.is_some() && self.expanded_rules_revision == EXPANDED_RULES_REVISION
    }

    pub fn market_upgrade_price(&self) -> Option<i32> {
        self.has_expanded_history_rules().then_some(110)
    }

    pub fn card_removal_price(&self) -> i32 {
        if self.has_expanded_history_rules() && self.card_removals >= 3 {
            (75 + i32::from(self.card_removals - 2) * 25).min(175)
        } else {
            75
        }
    }

    pub fn camp_drill_hp_gain(&self) -> i32 {
        if !self.has_expanded_history_rules() || self.camp_drills < 5 {
            2
        } else if self.camp_drills < 8 {
            1
        } else {
            0
        }
    }

    pub fn market_card_price(index: usize) -> Option<i32> {
        (1..=3).contains(&index).then(|| 45 + (index - 1) as i32 * 15)
    }

    pub fn in_council(&self) -> bool {
        self.jieting_plan == Some(JietingPlan::Council)
            || self.chibi_plan == Some(ChibiPlan::Council)
            || self.wuchao_plan == Some(WuchaoPlan::Council)
            || self.xiapi_plan == Some(XiapiPlan::Council)
            || self.xiangfan_plan == Some(XiangfanPlan::Council)
    }

    // Resolve the older plan state only for the new rules epoch. Both map
    // previews and the actual Yinping entry consume the same decision.
    fn yinping_entry_plan(&self) -> Option<JietingPlan> {
        match self.jieting_plan {
            Some(JietingPlan::WaterResolved | JietingPlan::HillResolved | JietingPlan::RetreatResolved)
                if !self.has_expanded_history_rules() => None,
            plan => plan,
        }
    }

    fn xiapi_route_hint(&self, node: Node) -> Option<&'static str> {
        if !self.has_expanded_history_rules() || self.hero != Hero::LuBu
            || !matches!(node, Node::Battle | Node::Elite | Node::Boss)
        {
            return None;
        }
        let boss_floor = node == Node::Boss && matches!(self.floor + 1, 24 | 32 | 40);
        match (self.xiapi_plan, boss_floor) {
            (Some(XiapiPlan::SplitPending), false) => Some("下邳军议·策反离间：下战首敌开场损血并虚弱2层，后续关底再削血6点"),
            (Some(XiapiPlan::DefensePending), false) => Some("下邳军议·结营固守：下战入阵护甲+12、武勇+1，后续关底再固守"),
            (Some(XiapiPlan::ChargePending), false) => Some("下邳军议·孤骑突围：下战暴怒+6（敌军+8甲），后续关底再暴怒+4"),
            (Some(XiapiPlan::SplitPending | XiapiPlan::SplitResolved), true) => Some("下邳决战·离间余威：关底首敌开场损血6点"),
            (Some(XiapiPlan::DefensePending | XiapiPlan::DefenseResolved), true) => Some("下邳决战·固守余威：关底入阵护甲+10、武勇+1"),
            (Some(XiapiPlan::ChargePending | XiapiPlan::ChargeResolved), true) => Some("下邳决战·突围余威：关底暴怒+4（敌军+6甲）"),
            _ => None,
        }
    }

    fn xiangfan_route_hint(&self, node: Node) -> Option<&'static str> {
        if !self.has_expanded_history_rules() || self.hero != Hero::GuanYu
            || !(24..=31).contains(&self.floor)
            || !matches!(node, Node::Battle | Node::Elite | Node::Boss)
        {
            return None;
        }
        let boss = node == Node::Boss && self.floor == 31;
        match (self.xiangfan_plan, boss) {
            (Some(XiangfanPlan::FloodPending), false) => Some("襄樊水防·引汉水破阵：下战首敌开场损血并虚弱2层"),
            (Some(XiangfanPlan::DikePending), false) => Some("襄樊水防·筑堤固守：下战开场护甲+12"),
            (Some(XiangfanPlan::HoldPending), false) => Some("襄樊水防·按兵待机：下战敌首领开场护甲+8"),
            (Some(XiangfanPlan::FloodPending | XiangfanPlan::FloodResolved), true) => Some("襄樊水防·关底决堤：首领虚弱2层并耗10金军资"),
            (Some(XiangfanPlan::DikePending | XiangfanPlan::DikeResolved), true) => Some("襄樊水防·关底筑堤：开场护甲+14并得反刺3层"),
            (Some(XiangfanPlan::HoldPending | XiangfanPlan::HoldResolved), true) => Some("襄樊水防·关底强攻：敌首领加甲8、武勇+1"),
            _ => None,
        }
    }

    /// Unopened historical council available within the current expanded act.
    pub fn uncommitted_council_hint(&self) -> Option<&'static str> {
        let target_floor = self.floor + u8::from(self.stage == Stage::Map);
        if self.difficulty.is_none() || self.stage == Stage::Won || self.stage == Stage::Lost {
            return None;
        }
        match self.hero {
            Hero::CaoCao if (9..=15).contains(&target_floor) && self.wuchao_plan.is_none() =>
                Some("驿道军议待启：可于本幕驿道召开乌巢战术军议，影响第16层关底与第19层水陆战"),
            Hero::ZhugeLiang if (17..=23).contains(&target_floor) && self.chibi_plan.is_none() =>
                Some("驿道军议待启：可于本幕驿道议定赤壁东风与水军部署，影响第19层与第32层"),
            Hero::ZhugeLiang if (25..=30).contains(&target_floor) && self.jieting_plan.is_none() =>
                Some("驿道军议待启：可于本幕驿道召开街亭供水与退路军议，影响第四/五幕战场"),
            Hero::SunShangxiang if (17..=23).contains(&target_floor) && self.chibi_plan.is_none() =>
                Some("驿道军议待启：可于本幕驿道议定赤壁东风与水军部署，影响第19层与第32层"),
            Hero::LuBu if self.has_expanded_history_rules() && (17..=31).contains(&target_floor)
                && self.xiapi_plan.is_none() =>
                Some("驿道军议待启：可于驿道召开下邳破围军议，提供下战及关底余波"),
            Hero::GuanYu if self.has_expanded_history_rules() && (25..=31).contains(&target_floor)
                && self.xiangfan_plan.is_none() =>
                Some("驿道军议待启：可于驿道议定襄樊水防军议，影响第四幕战局"),
            _ => None,
        }
    }

    /// True when the active Story scene can directly open an expanded tactical council.
    pub fn can_open_expanded_council(&self) -> bool {
        self.can_open_wuchao_council()
            || self.can_open_chibi_council()
            || self.can_open_jieting_council()
            || self.can_open_xiapi_council()
            || self.can_open_xiangfan_council()
    }

    fn hero_echo_rules(&self, played: u8, block: i32, fury: i32, cover: u8) -> Vec<ExpandedEchoRule> {
        vec![
            ExpandedEchoRule {
                flag: "taoyuan_oath", source: "taoyuan_oath_wall",
                hero: Some(Hero::GuanYu), floors: &[8], node: Node::Boss,
                active: played >= 2 && block >= 6,
                weak: 0, vuln: 0, pierce: 4, cover_gain: 0,
                route_note: "史事回响·桃园旧誓：首回合实打2牌并守6甲，回合末穿透敌将4点",
                combat_note: "史事回响·桃园旧誓：首回合实打2牌且保持6护甲，回合末穿透4点",
                trigger_msg: "桃园旧誓：连贯布防反击，穿透敌将4点",
            },
            ExpandedEchoRule {
                flag: "longzhong_plan", source: "longzhong_plan_foresight",
                hero: Some(Hero::ZhugeLiang), floors: &[8], node: Node::Boss,
                active: played >= 2 && block >= 6,
                weak: 0, vuln: 2, pierce: 4, cover_gain: 0,
                route_note: "史事回响·隆中对策：首回合实打2牌并守6甲，令敌易伤2层并穿透4点",
                combat_note: "史事回响·隆中对策：首回合实打2牌且保持6护甲，令敌易伤2层并穿透4点",
                trigger_msg: "隆中对策：先算制敌，令其易伤2层并穿透4点",
            },
            ExpandedEchoRule {
                flag: "sun_father_dispatch", source: "sun_father_vanguard_echo",
                hero: Some(Hero::SunShangxiang), floors: &[8], node: Node::Boss,
                active: played >= 2 && block >= 6,
                weak: 0, vuln: 0, pierce: 4, cover_gain: 0,
                route_note: "史事回响·江东遣将：首回合实打2牌并守6甲，穿透敌将4点",
                combat_note: "史事回响·江东遣将：首回合实打2牌且保持6护甲，穿透敌将4点",
                trigger_msg: "江东遣将：连贯布阵反击，穿透敌将4点",
            },
            ExpandedEchoRule {
                flag: "xu_capital", source: "xu_capital_court_command",
                hero: Some(Hero::CaoCao), floors: &[8], node: Node::Boss,
                active: played >= 2 && block >= 6,
                weak: 2, vuln: 0, pierce: 4, cover_gain: 0,
                route_note: "史事回响·许都号令：首回合实打2牌并守6甲，令敌虚弱2层并穿透4点",
                combat_note: "史事回响·许都号令：首回合实打2牌且保持6护甲，令敌虚弱2层并穿透4点",
                trigger_msg: "许都号令：先声夺人，令其虚弱2层并穿透4点",
            },
            ExpandedEchoRule {
                flag: "red_hare", source: "red_hare_charge_impact",
                hero: Some(Hero::LuBu), floors: &[8], node: Node::Boss,
                active: played >= 2,
                weak: 0, vuln: 0, pierce: 4, cover_gain: 0,
                route_note: "史事回响·赤兔飞将：首回合实打2牌，回合末穿透敌将4点",
                combat_note: "史事回响·赤兔飞将：首回合实打2牌，回合末穿透敌将4点",
                trigger_msg: "赤兔飞将：连携冲阵，穿透敌将4点",
            },
            ExpandedEchoRule {
                flag: "sevenstar_vow", source: "sevenstar_assassination_strike",
                hero: Some(Hero::CaoCao), floors: &[16], node: Node::Boss,
                active: played >= 2,
                weak: 0, vuln: 0, pierce: 5, cover_gain: 0,
                route_note: "史事回响·七星宝刀：首回合实打2牌，可穿透敌首领5点",
                combat_note: "史事回响·七星宝刀：首回合实打2牌，回合末穿透敌首领5点",
                trigger_msg: "七星宝刀：首回合伺机突刺敌首领5点",
            },
            ExpandedEchoRule {
                flag: "guandu_grain", source: "guandu_grain_reserve_receipt",
                hero: Some(Hero::CaoCao), floors: &[16], node: Node::Boss,
                active: played >= 2,
                weak: 2, vuln: 0, pierce: 4, cover_gain: 0,
                route_note: "史事回响·官渡筹粮：首回合实打2牌，令敌首领虚弱2层并穿透4点",
                combat_note: "史事回响·官渡筹粮：首回合实打2牌，令敌首领虚弱2层并穿透4点",
                trigger_msg: "官渡筹粮：削弱敌首领2层并穿透4点",
            },
            ExpandedEchoRule {
                flag: "huarong_mercy", source: "huarong_mercy_release",
                hero: Some(Hero::GuanYu), floors: &[16], node: Node::Boss,
                active: played >= 2 && block >= 8,
                weak: 2, vuln: 0, pierce: 4, cover_gain: 0,
                route_note: "史事回响·华容旧义：首回合实打2牌并守8甲，令敌首领虚弱2层并穿透4点",
                combat_note: "史事回响·华容旧义：首回合实打2牌且保持8护甲，令敌虚弱2层并穿透4点",
                trigger_msg: "华容旧义：稳守8甲慑敌，虚弱2层并穿透4点",
            },
            ExpandedEchoRule {
                flag: "phoenix_pavilion", source: "phoenix_pavilion_intrigue",
                hero: Some(Hero::LuBu), floors: &[16], node: Node::Boss,
                active: played >= 2,
                weak: 2, vuln: 0, pierce: 0, cover_gain: 0,
                route_note: "史事回响·凤仪旧隙：首回合实打2牌，令敌首领虚弱2层",
                combat_note: "史事回响·凤仪旧隙：首回合实打2牌，令敌首领虚弱2层",
                trigger_msg: "凤仪旧隙：动摇敌首领军心，令其虚弱2层",
            },
            ExpandedEchoRule {
                flag: "jiangdong_covenant", source: "jiangdong_covenant_volleys",
                hero: Some(Hero::SunShangxiang), floors: &[19], node: Node::Battle,
                active: played >= 2 && (block >= 6 || cover >= 4),
                weak: 0, vuln: 0, pierce: 5, cover_gain: 2,
                route_note: "史事回响·江东盟约：首回合实打2牌且守6甲或4掩护，穿透前锋5点并额外稳固2掩护",
                combat_note: "史事回响·江东盟约：首回合实打2牌且守6甲或4掩护，穿透前锋5点并稳固2掩护",
                trigger_msg: "江东盟约：矢石齐发，穿透前锋5点并稳固2点掩护",
            },
            ExpandedEchoRule {
                flag: "jiangdong_covenant", source: "jiangdong_covenant_volleys",
                hero: Some(Hero::SunShangxiang), floors: &[24], node: Node::Boss,
                active: played >= 2 && block >= 6,
                weak: 0, vuln: 0, pierce: 5, cover_gain: 0,
                route_note: "史事回响·江东盟约：首回合实打2牌并守6甲，穿透关底5点",
                combat_note: "史事回响·江东盟约：首回合实打2牌且保持6护甲，穿透关底5点",
                trigger_msg: "江东盟约：矢石齐发，穿透关底5点",
            },
            ExpandedEchoRule {
                flag: "halberd_shot", source: "halberd_shot_deterrence",
                hero: Some(Hero::LuBu), floors: &[24, 32], node: Node::Boss,
                active: played >= 1 && (played >= 2 || fury >= 6),
                weak: 0, vuln: 0, pierce: 6, cover_gain: 0,
                route_note: "史事回响·辕门射戟：首回合实打2牌（或实打1牌且6怒气），穿透首领6点",
                combat_note: "史事回响·辕门射戟：首回合实打2牌（或实打1牌且6怒气），穿透首领6点",
                trigger_msg: "辕门射戟：威慑强攻，穿透首领6点",
            },
            ExpandedEchoRule {
                flag: "river_divide", source: "river_divide_interception",
                hero: Some(Hero::SunShangxiang), floors: &[32], node: Node::Boss,
                active: played >= 2 && block >= 8,
                weak: 2, vuln: 0, pierce: 5, cover_gain: 0,
                route_note: "史事回响·江淮分水：首回合实打2牌并守8甲，令关底虚弱2层并穿透5点",
                combat_note: "史事回响·江淮分水：首回合实打2牌且保持8护甲，令关底虚弱2层并穿透5点",
                trigger_msg: "江淮分水：守备8甲反制关底，虚弱2层并穿透5点",
            },
            ExpandedEchoRule {
                flag: "anxi_seal", source: "anxi_seal_integrity",
                hero: Some(Hero::GuanYu), floors: &[24], node: Node::Boss,
                active: played >= 2 && block >= 6,
                weak: 0, vuln: 2, pierce: 5, cover_gain: 0,
                route_note: "史事回响·安喜断印：首回合实打2牌并守6甲，令关底易伤2层并穿透5点",
                combat_note: "史事回响·安喜断印：首回合实打2牌且保持6护甲，令关底易伤2层并穿透5点",
                trigger_msg: "安喜旧志：凛然守正，令敌首领易伤2层并穿透5点",
            },
            ExpandedEchoRule {
                flag: "wenjiu_oath", source: "wenjiu_vanguard_strike",
                hero: Some(Hero::GuanYu), floors: &[24], node: Node::Boss,
                active: played >= 2,
                weak: 0, vuln: 0, pierce: 5, cover_gain: 0,
                route_note: "史事回响·温酒斩将：首回合实打2牌，穿透关底5点",
                combat_note: "史事回响·温酒斩将：首回合实打2牌，回合末穿透关底5点",
                trigger_msg: "温酒余威：趁势急袭，穿透敌首领5点",
            },
            ExpandedEchoRule {
                flag: "maicheng_supply", source: "maicheng_supply_discipline",
                hero: Some(Hero::GuanYu), floors: &[32, 40], node: Node::Boss,
                active: played >= 2 && block >= 8,
                weak: 2, vuln: 0, pierce: 6, cover_gain: 0,
                route_note: "史事回响·麦城整备：首回合实打2牌并守8甲，令关底虚弱2层并穿透6点",
                combat_note: "史事回响·麦城整备：首回合实打2牌且保持8护甲，令关底虚弱2层并穿透6点",
                trigger_msg: "麦城警策：严整后勤军纪，令敌首领虚弱2层并穿透6点",
            },
            ExpandedEchoRule {
                flag: "liaodong_letter", source: "liaodong_foresight_strike",
                hero: Some(Hero::CaoCao), floors: &[32, 40], node: Node::Boss,
                active: played >= 2 && block >= 6,
                weak: 0, vuln: 2, pierce: 6, cover_gain: 0,
                route_note: "史事回响·辽东遗策：首回合实打2牌并守6甲，令关底易伤2层并穿透6点",
                combat_note: "史事回响·辽东遗策：首回合实打2牌且保持6护甲，令关底易伤2层并穿透6点",
                trigger_msg: "郭嘉遗策：料敌机先，令敌首领易伤2层并穿透6点",
            },
            ExpandedEchoRule {
                flag: "yiling_ashes", source: "yiling_ashes_counter",
                hero: Some(Hero::SunShangxiang), floors: &[32, 40], node: Node::Boss,
                active: played >= 2,
                weak: 0, vuln: 2, pierce: 5, cover_gain: 0,
                route_note: "史事回响·夷陵余烬：首回合实打2牌，令关底易伤2层并穿透5点",
                combat_note: "史事回响·夷陵余烬：首回合实打2牌，令关底易伤2层并穿透5点",
                trigger_msg: "夷陵借火：审时反击，令敌首领易伤2层并穿透5点",
            },
            ExpandedEchoRule {
                flag: "yiling_bridge", source: "yiling_bridge_rescue",
                hero: Some(Hero::SunShangxiang), floors: &[40], node: Node::Boss,
                active: played >= 2 && block >= 6,
                weak: 2, vuln: 0, pierce: 6, cover_gain: 0,
                route_note: "史事回响·八阵渡火：首回合实打2牌并守6甲，令第五幕关底虚弱2层并穿透6点",
                combat_note: "史事回响·八阵渡火：首回合实打2牌且保持6护甲，令关底虚弱2层并穿透6点",
                trigger_msg: "八阵护渡：护持退路，令敌首领虚弱2层并穿透6点",
            },
            ExpandedEchoRule {
                flag: "successor_scroll", source: "successor_scroll_command",
                hero: Some(Hero::ZhugeLiang), floors: &[32], node: Node::Boss,
                active: played >= 2 && block >= 6,
                weak: 0, vuln: 2, pierce: 5, cover_gain: 0,
                route_note: "史事回响·天水传书：首回合实打2牌并守6甲，令第四幕关底易伤2层并穿透5点",
                combat_note: "史事回响·天水传书：首回合实打2牌且保持6护甲，令关底易伤2层并穿透5点",
                trigger_msg: "天水传书：授策布阵，令敌首领易伤2层并穿透5点",
            },
            ExpandedEchoRule {
                flag: "jieting_accountability", source: "jieting_accountability_guard",
                hero: Some(Hero::ZhugeLiang), floors: &[40], node: Node::Boss,
                active: played >= 2 && block >= 8,
                weak: 2, vuln: 0, pierce: 6, cover_gain: 0,
                route_note: "史事回响·街亭明法：首回合实打2牌并守8甲，令第五幕关底虚弱2层并穿透6点",
                combat_note: "史事回响·街亭明法：首回合实打2牌且保持8护甲，令关底虚弱2层并穿透6点",
                trigger_msg: "街亭明法：整肃军令，令敌首领虚弱2层并穿透6点",
            },
            ExpandedEchoRule {
                flag: "white_gate", source: "white_gate_reckoning",
                hero: Some(Hero::LuBu), floors: &[40], node: Node::Boss,
                active: played >= 2,
                weak: 0, vuln: 2, pierce: 7, cover_gain: 0,
                route_note: "史事回响·白门余雪：首回合实打2牌，令第五幕关底易伤2层并穿透7点",
                combat_note: "史事回响·白门余雪：首回合实打2牌，令关底易伤2层并穿透7点",
                trigger_msg: "白门醒悟：奋威突阵，令敌首领易伤2层并穿透7点",
            },
            ExpandedEchoRule {
                flag: "seven_captures", source: "seven_captures_pacification",
                hero: None, floors: &[32], node: Node::Boss,
                active: played >= 2 && block >= 6,
                weak: 2, vuln: 0, pierce: 5, cover_gain: 0,
                route_note: "史事回响·七擒安边：首回合实打2牌并守6甲，令第四幕关底虚弱2层并穿透5点",
                combat_note: "史事回响·七擒安边：首回合实打2牌且保持6护甲，令关底虚弱2层并穿透5点",
                trigger_msg: "南中安边：攻心折冲，令敌首领虚弱2层并穿透5点",
            },
            ExpandedEchoRule {
                flag: "wooden_ox", source: "wooden_ox_logistics_surge",
                hero: None, floors: &[40], node: Node::Boss,
                active: played >= 2 && block >= 6,
                weak: 0, vuln: 0, pierce: 6, cover_gain: 0,
                route_note: "史事回响·木牛流马：首回合实打2牌并守6甲，穿透第五幕关底6点",
                combat_note: "史事回响·木牛流马：首回合实打2牌且保持6护甲，穿透关底6点",
                trigger_msg: "流马转运：后勤助战，穿透敌首领6点",
            },
        ]
    }

    fn hero_echo_route_notes(&self, node: Node) -> Vec<&'static str> {
        if !self.has_expanded_history_rules() || self.stage != Stage::Map {
            return Vec::new();
        }
        let next_floor = self.floor.saturating_add(1);
        self.hero_echo_rules(0, 0, 0, 0)
            .into_iter()
            .filter(|rule| rule.hero.is_none_or(|required| required == self.hero)
                && rule.node == node
                && rule.floors.contains(&next_floor)
                && self.lore_flags.iter().any(|entry| entry == rule.flag))
            .map(|rule| rule.route_note)
            .collect()
    }

    /// Read-only structured diagnosis of why a campaign ended in defeat.
    pub fn defeat_diagnosis(&self) -> Option<String> {
        if self.stage != Stage::Lost {
            return None;
        }
        let mode_label = self.difficulty.map_or("旧制", Difficulty::name);
        let floor = self.floor.max(1);
        let mut last_encounter = Vec::new();
        if let Some(history) = self.event_history.as_deref() {
            let final_enc = history.last().map(|r| r.encounter);
            for record in history {
                if Some(record.encounter) == final_enc {
                    last_encounter.push(&record.event);
                }
            }
        }
        let last_was_defeat = last_encounter.iter()
            .any(|e| e.kind == EventKind::BattleEnded && e.source == "defeat");
        let cause = if self.hp > 0 {
            if last_encounter.iter().any(|e| e.source == "breakout_timeout") {
                format!("第{floor}层突围超时：第4回合末未击退围军，亦未以3牌+12护甲结阵脱围")
            } else if last_encounter.iter().any(|e| e.source == "water_raided") {
                format!("第{floor}层街亭水源失守：水源耐久被敌军劫尽")
            } else if last_encounter.iter().any(|e| e.source == "naval_hull_raided") {
                format!("第{floor}层水陆阵战失利：战船耐久耗尽覆没")
            } else if last_encounter.iter().any(|e| e.source == "convoy_raided") {
                format!("第{floor}层粮道失守：粮车耐久被劫尽")
            } else if self.difficulty.is_some() && self.floor == 4 && self.last_node == Some(Node::Battle) {
                "第4层攻城超时：第5回合仍未能破除城门".to_string()
            } else {
                format!("第{floor}层特殊战局目标失败")
            }
        } else if self.last_node == Some(Node::Story) {
            format!("第{floor}层驿道抉择消耗体力至归零")
        } else {
            let fatal_hit = if last_was_defeat {
                last_encounter.iter().rev()
                    .find(|e| e.kind == EventKind::DamageReceived && e.amount > 0)
            } else {
                None
            };
            match fatal_hit {
                Some(hit) if hit.source == "supply_exhaustion" =>
                    format!("第{floor}层持久战粮尽（第40+回合耗损{}点体力）", hit.amount),
                Some(hit) if hit.source == "burning_camp" =>
                    format!("第{floor}层焚营火势灼烧致死（{}点）", hit.amount),
                Some(hit) if hit.source == "fancheng_flood_exposure" =>
                    format!("第{floor}层樊城水势未足8护甲抵御（{}点）", hit.amount),
                Some(hit) if hit.source.starts_with("foe:") =>
                    format!("第{floor}层遭敌军致命打击{}点", hit.amount),
                _ => format!("第{floor}层战役体力归零"),
            }
        };
        Some(format!(
            "【{}·{}】{}｜终局：第{}层｜残余{}金 · 药{} · {}牌 · 史事{}则",
            self.hero.name(),
            mode_label,
            cause,
            floor,
            self.gold,
            self.potions,
            self.deck.len(),
            self.lore_seen.len()
        ))
    }

    /// Route-index-aware preview for the visible map options. The fourth-act
    /// opener uses the real entry action on a disposable copy so the selected
    /// lane and seeded first-turn enemy intentions are previewed exactly.
    pub fn route_option_hint(&self, index: usize) -> Option<String> {
        let node = *self.route.get(index.checked_sub(1)?)?;
        let other = self.route_objective_hint(node);
        if self.stage != Stage::Map || self.difficulty.is_none() || self.floor != 24 {
            return other;
        }
        let opener = match node {
            Node::Battle | Node::Elite => {
                let mut preview = self.clone();
                if preview.apply(Action::Choose { index }).is_ok()
                    && let Some(battle) = preview.battle.as_ref()
                {
                    let first_turn = battle.foes.iter()
                        .filter(|foe| foe.hp > 0)
                        .map(|foe| format!("{}（{}）", enemy_name(&foe.id), foe.intent.label()))
                        .collect::<Vec<_>>().join("、");
                    format!("先备防御与药剂：第四幕首战，敌军首回合：{first_turn}")
                } else {
                    "先备防御与药剂：即将进入第四幕首战。".to_owned()
                }
            }
            Node::Story => "第四幕奇遇：避开本层遭遇战，低体力时可选；后续仍可能交战。".to_owned(),
            _ => return other,
        };
        Some(match other {
            Some(hint) => format!("{opener}\n{hint}"),
            None => opener,
        })
    }

    /// Visible objective for the first new-tier encounter. Derived entirely
    /// from committed campaign/battle state, so saves and replay need no new schema.
    /// Read-only convoy warning before committing to a route.
    pub fn route_objective_hint(&self, node: Node) -> Option<String> {
        if self.stage != Stage::Map || self.difficulty.is_none() {
            return None;
        }
        let mut parts: Vec<&'static str> = Vec::new();
        // Act-IV's independent Jieting decision is still observable at the
        // *alternative* fifth-act commander. This is a read-only route warning:
        // simply inspecting the map never advances RNG or commits an effect.
        if node == Node::Boss && self.floor == 39 && self.act_variant(4) == 1 {
            match self.yinping_entry_plan() {
                Some(JietingPlan::WaterResolved | JietingPlan::WaterSettled) =>
                    parts.push("邓艾·阴平：街亭守水责任延续；入阵我军护甲+10，邓艾虚弱2层（回合末衰减）；亲自击败山道援军可夺回4点护甲"),
                Some(JietingPlan::HillResolved | JietingPlan::HillSettled) =>
                    parts.push("邓艾·阴平：街亭据山暴露山道；邓艾武勇+2、护甲+10，我军武勇+1；亲自击败山道援军可反击8点"),
                Some(JietingPlan::RetreatResolved | JietingPlan::RetreatSettled) =>
                    parts.push("邓艾·阴平：街亭撤退保全先机；入阵军令+1，邓艾护甲+6；成功截击阴平偷渡额外反击2点；亲自击败山道援军并伤及邓艾可回收1点军令（至多5点）"),
                _ => {}
            }
            parts.push("邓艾·阴平：偷渡可用合法出牌3/4张或实际护甲10/12（街亭开场免费护甲不计入10/12门槛）反制；未截击将掠夺军资，第二阶段首次失守召援");
            if let Some(xiapi) = self.xiapi_route_hint(node) { parts.push(xiapi); }
            parts.extend(self.hero_echo_route_notes(node));
            return Some(parts.join("\n"));
        }
        if node == Node::Boss && self.floor == 39 && self.act_variant(4) == 0 {
            match self.jieting_plan {
                Some(JietingPlan::WaterResolved | JietingPlan::WaterSettled) =>
                    parts.push("姜维·北伐：街亭守水的补给旧部在关底加护甲8并使姜维虚弱2层；防守姜维断粮意图还能让其易伤"),
                Some(JietingPlan::HillResolved | JietingPlan::HillSettled) =>
                    parts.push("姜维·北伐：街亭据山导致姜维武勇+2、护甲+8，我军也获武勇+1；需预留反制牌突破封锁"),
                Some(JietingPlan::RetreatResolved | JietingPlan::RetreatSettled) =>
                    parts.push("姜维·北伐：街亭撤退保留机动，入阵额外军令+1、护甲+4，但姜维护甲+6；需把军令投入对抗断粮"),
                _ => {}
            }
            if self.has_expanded_history_rules() && self.hero == Hero::ZhugeLiang
                && self.lore_flags.iter().any(|flag| flag == "star_lantern")
            {
                parts.push("姜维·北伐：五丈原军心旧策；首回合实际出牌至少2张并保持8护甲，守住断粮可回复至多6体力");
            }
            parts.push("姜维·北伐：守粮需护甲8/10点，失败将封锁下回合军令并混入军心涣散；守住则暴露阵线");
            if let Some(xiapi) = self.xiapi_route_hint(node) { parts.push(xiapi); }
            parts.extend(self.hero_echo_route_notes(node));
            return Some(parts.join("\n"));
        }
        if node == Node::Boss && self.floor == 23 {
            if self.has_expanded_history_rules() && self.act_variant(2) == 0
                && self.lore_flags.iter().any(|flag| flag == "empty_city")
            {
                parts.push("司马懿关底：空城旧策可反制暗度陈仓；回合内实际出牌1–2张并保持10护甲，可抵消军令封锁与诅咒");
            }
            if let Some(xiapi) = self.xiapi_route_hint(node) { parts.push(xiapi); }
            parts.extend(self.hero_echo_route_notes(node));
            return (!parts.is_empty()).then(|| parts.join("\n"));
        }
        if node == Node::Boss && self.floor == 31 {
            if self.has_expanded_history_rules() && self.hero == Hero::ZhugeLiang {
                match self.jieting_plan {
                    Some(JietingPlan::WaterPending) => parts.push("第四幕关底兼街亭水源战：守水预留4点掩护，水源12；每名存活敌军劫水4点，水源耗尽即战败"),
                    Some(JietingPlan::HillPending) => parts.push("第四幕关底兼街亭水源战：据山先失4点水源；主动攻击可以掩护水源，亲自击败敌军可夺回水源"),
                    Some(JietingPlan::RetreatPending) => parts.push("第四幕关底兼街亭水源战：撤退预留2点掩护，水源12；有效防御可以抢救水源"),
                    _ => {}
                }
            }
            if matches!(self.hero, Hero::ZhugeLiang | Hero::SunShangxiang) {
                match self.chibi_plan {
                    Some(ChibiPlan::FireBattleResolved | ChibiPlan::FireSettled) => parts.push(
                        if self.has_expanded_history_rules() && self.act_variant(3) == 0 {
                            "赤壁火攻余波：第四幕关底敌统帅开场虚弱2层；陆逊焚营前实际出牌并保持12点护甲可少引燃1层火势；仍承担此前后勤债务"
                        } else {
                            "赤壁火攻余波：第四幕关底敌统帅开场虚弱2层，可乘势突击；该效果不抵销此前火攻后勤债务"
                        }
                    ),
                    Some(ChibiPlan::FleetBattleResolved | ChibiPlan::FleetSettled) => parts.push(
                        if self.has_expanded_history_rules() && self.act_variant(3) == 1 {
                            "赤壁稳守旧部：第四幕关底我军开场护甲+8、军令+1；吕蒙白衣渡江前实际出牌且保持12护甲，额外反击4点无视护甲伤害"
                        } else {
                            "赤壁稳守旧部：第四幕关底我军开场护甲+8、军令+1，护阵可以反制关底致命意图"
                        }
                    ),
                    Some(ChibiPlan::DeclineBattleResolved | ChibiPlan::DeclineSettled) =>
                        parts.push("赤壁失机余波：第四幕关底敌统帅武勇+1、护甲+10；需先破阵或蓄力输出"),
                    _ => {}
                }
            }
            if self.has_expanded_history_rules() && self.act_variant(3) == 1
                && self.hero == Hero::GuanYu && self.lore_flags.iter().any(|flag| flag == "jingzhou_warning")
            {
                parts.push("吕蒙关底：荆州警戒使主动布防的军队识破白衣潜袭；实际出牌并保持8护甲可额外使吕蒙虚弱2层");
            }
            if let Some(xiangfan) = self.xiangfan_route_hint(node) { parts.push(xiangfan); }
            if let Some(xiapi) = self.xiapi_route_hint(node) { parts.push(xiapi); }
            parts.extend(self.hero_echo_route_notes(node));
            return (!parts.is_empty()).then(|| parts.join("\n"));
        }
        // The act-II alternate commander is a coalition, not a solo
        // armor sponge. A visible officer can shield Yuan Shao and restrict
        // next-turn command, but can be eliminated by actual player attacks.
        if node == Node::Boss && self.floor == 15 && self.act_variant(1) == 1 {
            parts.push(match self.wuchao_plan {
                Some(WuchaoPlan::RaidPending) => "官渡关底：袁绍亲卫军官护阵；乌巢夜袭将削弱亲卫并损其体力，优先击败军官可断援、破统帅护阵及下回合军令封锁",
                Some(WuchaoPlan::FortifyPending) => "官渡关底：袁绍亲卫军官护阵；乌巢守粮令我军进场获得10点护甲，击败亲卫可断援和军令封锁",
                Some(WuchaoPlan::DeclinePending) => "官渡关底：袁绍亲卫军官护阵；未干预乌巢会强化敌方军官武勇与护甲，击败亲卫可断援和军令封锁",
                _ => "官渡关底：袁绍携亲卫军官护阵并可压制下回合军令；先击败军官能削弱统帅并断绝第二阶段援军",
            });
            parts.extend(self.hero_echo_route_notes(node));
            return Some(parts.join("\n"));
        }
        // The other act-II commander must not discard the optional Wuchao decision.
        if self.has_expanded_history_rules() && node == Node::Boss && self.floor == 15 && self.hero == Hero::CaoCao
            && self.act_variant(1) == 0
        {
            match self.wuchao_plan {
                Some(WuchaoPlan::RaidPending) => parts.push("董卓关底：乌巢夜袭破坏敌方补给，董卓入阵损失8体力并虚弱2层；第三幕夜袭效果仍保留"),
                Some(WuchaoPlan::FortifyPending) => parts.push("董卓关底：乌巢固守粮道，我军开场获得10护甲；暴政造成伤害前实际出牌且保持至少12护甲，掠金至多减半"),
                Some(WuchaoPlan::DeclinePending) => parts.push("董卓关底：未干预粮道，董卓入阵武勇+2、护甲+8；第三幕失机后果仍保留"),
                _ => {}
            }
            parts.extend(self.hero_echo_route_notes(node));
            return (!parts.is_empty()).then(|| parts.join("\n"));
        }
        if node == Node::Boss && self.floor == 15 {
            parts.extend(self.hero_echo_route_notes(node));
            if !parts.is_empty() {
                return Some(parts.join("\n"));
            }
        }
        // A pending Jieting plan must have the same water objective when
        // the first encounter is an elite instead of a regular battle.
        if self.has_expanded_history_rules() && node == Node::Elite && (25..=30).contains(&self.floor)
            && self.hero == Hero::ZhugeLiang
        {
            match self.jieting_plan {
                Some(JietingPlan::WaterPending) => parts.push("街亭精英水源战：水源12，守水预留4掩护；水源耗尽即战败"),
                Some(JietingPlan::HillPending) => parts.push("街亭精英水源战：据山使水源先损4点；可主动进攻夺回水源"),
                Some(JietingPlan::RetreatPending) => parts.push("街亭精英水源战：撤退预留2掩护；防御牌可抢修水源"),
                _ => {}
            }
        }
        if node != Node::Battle {
            if node == Node::Story
                && let Some(council) = self.uncommitted_council_hint()
            {
                parts.push(council);
            }
            if self.has_expanded_history_rules() && self.hero == Hero::ZhugeLiang
                && (25..=30).contains(&self.floor)
                && matches!(node, Node::Camp | Node::Market | Node::Story)
                && matches!(self.jieting_plan, Some(JietingPlan::WaterPending
                    | JietingPlan::HillPending | JietingPlan::RetreatPending))
            {
                parts.push("暂缓街亭水源战：本路线不消耗军议计划，下一场实际战斗（最迟第四幕关底）仍须应对水源风险");
            }
            if let Some(xiangfan) = self.xiangfan_route_hint(node) { parts.push(xiangfan); }
            if let Some(xiapi) = self.xiapi_route_hint(node) { parts.push(xiapi); }
            parts.extend(self.hero_echo_route_notes(node));
            return (!parts.is_empty()).then(|| parts.join("\n"));
        }
        // The optional act-II Wuchao bargain is paid again in the act-III
        // crossing. Forecast its risk before the route is committed.
        if self.floor == 18 {
            if self.hero == Hero::CaoCao {
                match self.wuchao_plan {
                    Some(WuchaoPlan::RaidPending | WuchaoPlan::RaidResolved) => parts.push(
                        if self.has_expanded_history_rules() {
                            "水陆阵战：战船12耐久；乌巢夜袭余威使劫船前锋虚弱2层，前锋存活且虚弱期间每回合少劫船2点。偶数回合逆流2/4/6点"
                        } else {
                            "水陆阵战：战船12耐久；乌巢夜袭余威使劫船前锋虚弱2层，可趁机护送或击退敌军。偶数回合逆流2/4/6点"
                        }
                    ),
                    Some(WuchaoPlan::FortifyPending | WuchaoPlan::FortifyResolved) =>
                        parts.push("水陆阵战：乌巢守粮军资为战船先提供4点掩护，船体12；偶数回合逆流2/4/6点，掩护可反制劫船"),
                    Some(WuchaoPlan::DeclinePending | WuchaoPlan::DeclineResolved) =>
                        parts.push("水陆阵战：乌巢失机导致后勤短缺，战船入阵先损2点耐久；偶数回合逆流2/4/6点，可通过掩护与击退敌军应对"),
                    _ => {}
                }
            }
            if self.has_expanded_history_rules() && self.hero == Hero::ZhugeLiang
                && self.lore_flags.iter().any(|flag| flag == "mist_arrows")
            {
                parts.push("水陆阵战：雾江借箭旧策，偶数回合实际出牌并建立至少4点掩护、成功抵御劫船且船体未沉时，可向存活前锋反击4点无视护甲伤害");
            }
            if self.has_expanded_history_rules() && matches!(self.hero, Hero::ZhugeLiang | Hero::SunShangxiang) {
                match self.chibi_plan {
                    Some(ChibiPlan::FirePending | ChibiPlan::FireBattleResolved) =>
                        parts.push("水陆阵战：赤壁火攻灼伤敌前锋，己船耐久先损2点且至少1层火势；防御牌可扑灭火势并在有效掩护时抢修船体。偶数回合逆流2/4/6点"),
                    Some(ChibiPlan::FleetPending | ChibiPlan::FleetBattleResolved) =>
                        parts.push("水陆阵战：赤壁稳守为战船预留4点掩护；守住12耐久的船体并抵御偶数回合逆流2/4/6点"),
                    Some(ChibiPlan::DeclinePending | ChibiPlan::DeclineBattleResolved) =>
                        parts.push("水陆阵战：赤壁失机使敌前锋开场加甲4点；护航或歼敌，警惕偶数回合逆流2/4/6点"),
                    _ => {}
                }
            }
            parts.push("水陆阵战：下一层护送12点耐久的战船；敌军回合末劫船，偶数回合逆流随难度加压2/4/6点。出防御牌可掩护4点，主动攻击造成实际伤害可掩护2点；亲自击败敌人可抢修2点船身。歼敌胜利，或坚守至第4回合劫船结算后战船仍有至少6点耐久且本回合建立有效掩护，即可完成护航");
            if let Some(xiapi) = self.xiapi_route_hint(node) { parts.push(xiapi); }
            parts.extend(self.hero_echo_route_notes(node));
            return Some(parts.join("\n"));
        }
        if self.has_expanded_history_rules() && self.floor == 26 && self.hero == Hero::GuanYu
            && self.lore_flags.iter().any(|flag| flag == "fancheng_flood_record")
        {
            parts.push("樊城水势推演：偶数回合敌军行动后，若保有8护甲可借水势反击前锋6点无视护甲伤害；否则己军失去3体力");
        }
        // The map cursor is the last completed floor; a route enters floor + 1.
        // Keep forecasts aligned with authoritative combat objectives.
        match self.floor {
            0 => parts.push("突围：下一层须在第4回合结束前击退围军；或同回合合法打出至少3张牌并保持12点护甲结阵脱围，未做到则战败"),
            1 => parts.push("粮道保卫：下一层护粮，敌军每回合劫粮4点，新三档在偶数回合额外劫粮0/2/4点；防御牌或真实玩家攻击可掩护2点，亲自击败劫粮敌人回收2点粮车耐久；三回合后粮车至少余4点且当回合掩护至少4点可完成护送"),
            2 => parts.push("伏击：下一层前锋护甲随三档难度分别为8/10/12点；亲自攻破前锋护甲可使其虚弱2层，破甲后赢得战斗另获16金反制赏金"),
            3 => parts.push("攻城：下一层须在第5回合前以 assault 指令消耗2军令攻城；守军尚存时破门4点，先击退全部守军可每次破门6点；城门破即获胜"),
            25..=30 if self.hero == Hero::ZhugeLiang && matches!(self.jieting_plan, Some(JietingPlan::WaterPending | JietingPlan::HillPending | JietingPlan::RetreatPending)) => {
                if self.jieting_plan == Some(JietingPlan::HillPending) {
                    parts.push("街亭据山：下一场水源战开场先损失4点水源；敌军每回合劫水，防御牌可护水，水源耗尽立即战败");
                } else if self.jieting_plan == Some(JietingPlan::WaterPending) {
                    parts.push("街亭守水：下一层守住水源；防御掩护实际抵消劫水且水源未耗尽时，可在回合末抢修至多2点水源");
                } else {
                    parts.push("街亭水源：下一层守住水源；敌军每回合劫水，防御牌可掩护水源，水源耗尽立即战败");
                }
            },
            _ => {}
        }
        if let Some(xiangfan) = self.xiangfan_route_hint(node) { parts.push(xiangfan); }
        if let Some(xiapi) = self.xiapi_route_hint(node) { parts.push(xiapi); }
        parts.extend(self.hero_echo_route_notes(node));
        (!parts.is_empty()).then(|| parts.join("\n"))
    }

    /// In grain protection, enemy sabotage targets the convoy every even
    /// turn. The displayed tier pressure and the committed raid share one
    /// calculation, so the player can counter it without hidden rolls.
    fn grain_raid_pressure(&self, turn: u32) -> u8 {
        if self.difficulty.is_none() || self.floor != 2
            || self.last_node != Some(Node::Battle) || !turn.is_multiple_of(2)
        { return 0; }
        match self.difficulty {
            Some(Difficulty::Warlords) => 0,
            Some(Difficulty::Conqueror) => 2,
            Some(Difficulty::Destiny) => 4,
            None => 0,
        }
    }

    /// Extra river-current threat scales with the named new-campaign tier.
    /// One read-only authority feeds both the forecast and EndTurn damage;
    /// legacy 21-floor runs and other battles have no added tide hazard.
    fn naval_tide_pressure(&self, turn: u32) -> u8 {
        if self.floor != 19 || self.last_node != Some(Node::Battle)
            || !turn.is_multiple_of(2)
        { return 0; }
        match self.difficulty {
            Some(Difficulty::Warlords) => 2,
            Some(Difficulty::Conqueror) => 4,
            Some(Difficulty::Destiny) => 6,
            None => 0,
        }
    }

    /// The paid Wuchao raid disrupts the actual cargo raid while the
    /// vanguard remains alive and weak. The HUD and settlement share this.
    fn wuchao_naval_raid_reduction(&self, battle: &Battle) -> u8 {
        if self.has_expanded_history_rules() && self.floor == 19
            && self.last_node == Some(Node::Battle) && self.hero == Hero::CaoCao
            && self.wuchao_plan == Some(WuchaoPlan::RaidResolved)
            && battle.foes.first().is_some_and(|foe| foe.hp > 0 && foe.weak > 0)
        { 2 } else { 0 }
    }

    // Compute the same immediate pressure for route feedback, external
    // players and committed EndTurn. Enemy actions may change the forecast
    // before settlement, so EndTurn recalculates after their actions.
    fn cargo_raid_projection(&self, battle: &Battle) -> Option<(u8, u8, u8, u8)> {
        let hp = battle.convoy_hp?;
        let cover = battle.convoy_cover?;
        let living = battle.foes.iter().filter(|foe| foe.hp > 0).count() as u8;
        let current = self.naval_tide_pressure(battle.turn)
            .saturating_add(self.grain_raid_pressure(battle.turn));
        let disruption = self.wuchao_naval_raid_reduction(battle);
        let pressure = living.saturating_mul(4).saturating_add(current);
        let undisrupted = pressure.saturating_sub(cover).min(hp);
        let actual = pressure.saturating_sub(disruption).saturating_sub(cover).min(hp);
        Some((current, disruption, undisrupted, actual))
    }

    /// Current cargo loss if all presently living raiders survive their
    /// actions. None means this encounter does not have a cargo objective.
    /// This read-only preview consumes no RNG and mutates no journals.
    pub fn projected_cargo_loss(&self) -> Option<u8> {
        self.battle.as_ref().and_then(|b| self.cargo_raid_projection(b))
            .map(|(_, _, _, actual)| actual)
    }

    fn fancheng_flood_active(&self) -> bool {
        self.has_expanded_history_rules() && self.floor == 27 && self.last_node == Some(Node::Battle)
            && self.hero == Hero::GuanYu
            && self.lore_flags.iter().any(|flag| flag == "fancheng_flood_record")
    }

    pub fn tactical_objective(&self) -> Option<String> {
        let mut out = self.tactical_objective_core();
        let mut notes: Vec<&str> = [self.xiangfan_combat_note(), self.xiapi_combat_note()]
            .into_iter().flatten().collect();
        notes.extend(self.hero_echo_combat_notes());
        for note in notes {
            match &mut out {
                Some(existing) if !existing.contains(note) => {
                    existing.push('\n');
                    existing.push_str(note);
                }
                None => out = Some(note.to_owned()),
                _ => {}
            }
        }
        out
    }

    fn hero_echo_combat_notes(&self) -> Vec<&'static str> {
        if self.stage != Stage::Combat || !self.has_expanded_history_rules() {
            return Vec::new();
        }
        let Some(b) = self.battle.as_ref() else { return Vec::new(); };
        if b.turn != 1 {
            return Vec::new();
        }
        let Some(node) = self.last_node else { return Vec::new(); };
        self.hero_echo_rules(0, 0, 0, 0)
            .into_iter()
            .filter(|rule| rule.hero.is_none_or(|required| required == self.hero)
                && rule.node == node
                && rule.floors.contains(&self.floor)
                && self.lore_flags.iter().any(|entry| entry == rule.flag))
            .map(|rule| rule.combat_note)
            .collect()
    }

    fn tactical_objective_core(&self) -> Option<String> {
        if self.stage == Stage::Combat && self.fancheng_flood_active() {
            let b = self.battle.as_ref().expect("battle");
            return Some(format!("樊城水势推演：第{}回合；偶数回合敌军行动后保有8护甲可反击前锋6点无视护甲伤害，否则己军失去3体力。", b.turn));
        }
        if self.stage == Stage::Combat && self.has_expanded_history_rules() && self.floor == 24
            && self.lore_flags.iter().any(|flag| flag == "empty_city")
            && self.battle.as_ref().is_some_and(|b| b.foes.first().is_some_and(|f| f.id == "simayi"))
        {
            return Some("空城旧策：暗度陈仓发动时实际出牌1–2张且保持10护甲，可阻止军令封锁及诅咒，并令司马懿易伤2层。".into());
        }
        if self.stage == Stage::Combat && self.has_expanded_history_rules() && self.floor == 32
            && self.hero == Hero::GuanYu && self.lore_flags.iter().any(|flag| flag == "jingzhou_warning")
            && self.battle.as_ref().is_some_and(|b| b.foes.first().is_some_and(|f| f.id == "lumeng"))
        {
            return Some("荆州警戒：实际出牌并保持8护甲识破白衣渡江，可令吕蒙额外虚弱2层。".into());
        }
        if self.stage == Stage::Combat && self.difficulty.is_some()
            && self.floor == 40 && self.last_node == Some(Node::Boss)
            && self.battle.as_ref().is_some_and(|b|
                b.foes.first().is_some_and(|f| f.id == "jiangwei"))
        {
            let history = match self.jieting_plan {
                Some(JietingPlan::WaterSettled) =>
                    "街亭守水：入阵护甲+8且姜维虚弱2层",
                Some(JietingPlan::HillSettled) =>
                    "街亭据山：姜维武勇+2、护甲+8，我军武勇+1",
                Some(JietingPlan::RetreatSettled) =>
                    "街亭撤退：军令+1、护甲+4，姜维护甲+6",
                _ => "未有街亭下游责任",
            };
            let lantern = if self.has_expanded_history_rules() && self.hero == Hero::ZhugeLiang
                && self.lore_flags.iter().any(|flag| flag == "star_lantern") {
                "；五丈原旧策：首回合实际出牌至少2张并守住断粮可恢复至多6体力"
            } else { "" };
            return Some(format!("北伐史诗关底：{history}；姜维的预告断粮需护甲8/10点反制，失败将损失下一回合军令并混入军心涣散{lantern}。"));
        }
        if self.stage == Stage::Combat && self.difficulty.is_some()
            && self.floor == 32 && self.last_node == Some(Node::Boss)
            && matches!(self.hero, Hero::ZhugeLiang | Hero::SunShangxiang)
        {
            let effect = match self.chibi_plan {
                Some(ChibiPlan::FireBattleResolved | ChibiPlan::FireSettled) =>
                    if self.has_expanded_history_rules() && self.battle.as_ref()
                        .is_some_and(|b| b.foes.first().is_some_and(|f| f.id == "luxun"))
                    {
                        "赤壁火攻：敌统帅入阵虚弱2层；陆逊焚营前实际出牌并保持12点护甲可少引燃1层火势"
                    } else { "赤壁火攻：敌统帅入阵虚弱2层，抓住反击窗口" },
                Some(ChibiPlan::FleetBattleResolved | ChibiPlan::FleetSettled) =>
                    if self.has_expanded_history_rules() && self.battle.as_ref()
                        .is_some_and(|b| b.foes.first().is_some_and(|f| f.id == "lumeng"))
                    {
                        "赤壁稳守：我军入阵护甲+8且多1点军令；吕蒙潜袭前实际出牌且保持12护甲可额外反击4点"
                    } else { "赤壁稳守：我军入阵护甲+8且多1点军令" },
                Some(ChibiPlan::DeclineBattleResolved | ChibiPlan::DeclineSettled) =>
                    "赤壁失机：敌统帅入阵武勇+1并获得10点护甲，先破盾",
                _ => "未携带赤壁军议后果",
            };
            // A late council can make this boss a water-defense encounter.
            if let Some(b) = self.battle.as_ref()
                && let (Some(water), Some(cover)) = (b.convoy_hp, b.convoy_cover)
            {
                let raid = self.projected_cargo_loss().unwrap_or(0);
                let tactic = match self.jieting_plan {
                    Some(JietingPlan::WaterResolved) => "守水：非致命劫水后可抢修2点",
                    Some(JietingPlan::HillResolved) => "据山：主动攻击掩护2点、击败敌军夺回4点",
                    Some(JietingPlan::RetreatResolved) => "撤退：有效防御抢救2点水源",
                    _ => "防御牌掩护4点",
                };
                return Some(format!("第四幕史诗关底：{effect}。街亭水源{water}/12，掩护{cover}/8，本回合预计失水{raid}点；{tactic}。水源耗尽即战败；敌方关底意图仍生效。"));
            }
            return Some(format!("第四幕史诗关底：{effect}。阶段意图仍以敌方预告为准。"));
        }
        if self.stage == Stage::Combat && self.difficulty.is_some() && self.floor == 16
            && self.last_node == Some(Node::Boss)
            && self.battle.as_ref().is_some_and(|b|
                b.foes.first().is_some_and(|f| f.id == "yuanshao"))
        {
            let officer_alive = self.battle.as_ref().expect("battle").foes.iter()
                .any(|f| f.id == "officer" && f.hp > 0);
            let tax = if self.difficulty == Some(Difficulty::Destiny)
                && self.battle.as_ref().expect("battle").foes[0].phase > 0 { 2 } else { 1 };
            return Some(format!(
                "官渡盟军关底：{}；袁绍列阵时若亲卫存活，下回合军令减少{tax}（天命二阶段-2）；亲自击败亲卫可打断封粮、令袁绍易伤并击破至多6点护甲，已歼灭亲卫则第二阶段无法再次召援。当前亲卫{}。",
                if self.hero == Hero::CaoCao { match self.wuchao_plan {
                    Some(WuchaoPlan::RaidPending) => "乌巢夜袭已削弱亲卫",
                    Some(WuchaoPlan::FortifyPending) => "乌巢守粮使我军先得10护甲",
                    Some(WuchaoPlan::DeclinePending) => "放弃乌巢令亲卫更强",
                    _ => "无乌巢军议支援",
                }} else { "观察军令并集中火力截断盟军供给" },
                if officer_alive { "存活" } else { "已败" }
            ));
        }
        if self.stage == Stage::Combat && self.has_expanded_history_rules()
            && self.floor == 16 && self.hero == Hero::CaoCao
            && self.battle.as_ref().is_some_and(|b|
                b.foes.first().is_some_and(|f| f.id == "dongzhuo"))
            && self.wuchao_plan == Some(WuchaoPlan::FortifyPending)
        {
            return Some("乌巢固守粮道：董卓暴政结算前实际出牌且保持12点护甲，可令本次军资掠夺减半；护甲仍承受其攻击。".into());
        }
        if self.stage == Stage::Combat && self.difficulty.is_some() && self.floor == 40
            && let Some(battle) = self.battle.as_ref()
            && battle.foes.first().is_some_and(|f| f.id == "dengai")
        {
            let free = self.yinping_free_water_cover(battle);
            let first_threshold = 10 + free;
            let second_threshold = 12 + free;
            let jieting = match self.jieting_plan {
                Some(JietingPlan::WaterSettled) => "街亭守水军需兑现：入阵获10护甲、邓艾虚弱2层；亲自击败山道援军可夺回4点护甲",
                Some(JietingPlan::HillSettled) => "街亭据山旧债兑现：邓艾武勇+2与护甲+10，我军武勇+1；亲自击败山道援军可反击8点",
                Some(JietingPlan::RetreatSettled) => "街亭撤退先机兑现：额外军令+1、邓艾护甲+6；成功截击阴平偷渡额外反击2点；亲自击败山道援军并伤及邓艾可回收1点军令（至多5点）",
                _ => "未携带街亭军议后果",
            };
            return Some(format!("阴平史诗关底：回合末出牌至少3/4张或护甲达{first_threshold}/{second_threshold}可截击（本回合街亭免费护甲排除{free}点）；第二阶段护甲达{second_threshold}且未凑够4牌可截击并压制援军；未满足截击条件但护甲至少10，仍可牵制已有援军、削弱其当回合协同护阵并阻止追加掠金，但邓艾基础掠金仍生效；未牵制的存活援军会额外掠金至多5；存活援军在偶数回合会预告协同护阵，玩家可优先击杀；击败真实援军可截断山道并重创邓艾。{jieting}。"));
        }
        if self.stage == Stage::Combat
            && let Some(siege) = self.battle.as_ref().and_then(Battle::siege_status)
        {
            let SiegeStatus { gate_hp, defenders, damage_per_breach, breaches_needed,
                turns_left, cost, can_assault } = siege;
            let state = if can_assault { "" } else { "；当前军令不足" };
            return Some(format!(
                "攻城：剩{turns_left}回合（含本回合），还需破门{breaches_needed}次。城门耐久{gate_hp}/{SIEGE_GATE_MAX_HP}；存活守军{defenders}名；每次 assault 消耗{cost}军令、当前破门{damage_per_breach}点（清除守军后提升至6点）{state}；第{SIEGE_TURN_LIMIT}回合结束前须破门。"
            ));
        }
        if self.stage == Stage::Combat
            && let Some(b) = self.battle.as_ref()
            && let (Some(hp), Some(cover)) = (b.convoy_hp, b.convoy_cover)
        {
            let living = b.foes.iter().filter(|foe| foe.hp > 0).count();
            let naval = self.difficulty.is_some() && self.floor == 19 && self.last_node == Some(Node::Battle);
            let (current, disruption, _, raid) = self.cargo_raid_projection(b)
                .expect("cargo and cover present");
            if naval {
                let warning = if hp > 0 && raid >= hp { "警告：回合末战船即将覆没！请攻击、守护或击退敌人。" } else { "" };
                let class_hint = match self.hero {
                    Hero::CaoCao => "曹操亲兵补给牌可为战船增加4点掩护；",
                    Hero::SunShangxiang => "孙尚香实际消耗弃换次数可为战船增加2点掩护；",
                    _ => "",
                };
                let wuchao = if self.hero == Hero::CaoCao {
                    match self.wuchao_plan {
                        Some(WuchaoPlan::RaidResolved) => if self.has_expanded_history_rules() {
                            "乌巢夜袭后续：存活的虚弱前锋少劫船2点；"
                        } else { "乌巢夜袭后续：劫船前锋虚弱2层；" },
                        Some(WuchaoPlan::FortifyResolved) => "乌巢守粮后续：入阵预留4点舰队掩护；",
                        Some(WuchaoPlan::DeclineResolved) => "乌巢失机旧债：舰船入阵短缺2点耐久；",
                        _ => "",
                    }
                } else { "" };
                let chibi = match self.chibi_plan {
                    Some(ChibiPlan::FleetBattleResolved) => "赤壁稳守水军：入阵额外4点舰队掩护；",
                    Some(ChibiPlan::FireBattleResolved) => if self.has_expanded_history_rules() {
                        "赤壁火攻旧议：火攻灼伤敌前锋3层、己方战船先损2点且起火；"
                    } else { "赤壁火攻旧议：火攻灼伤敌前锋3层、己方战船先损2点；" },
                    Some(ChibiPlan::DeclineBattleResolved) => "赤壁不介入旧债：敌军前锋加甲4点；",
                    _ => "",
                };
                let arrows = if self.has_expanded_history_rules() && self.hero == Hero::ZhugeLiang
                    && self.lore_flags.iter().any(|flag| flag == "mist_arrows")
                { "雾江借箭：偶数回合实际出牌且掩护至少4点、抵御劫船并存活时反击前锋4点；" } else { "" };
                let disruption_hint = if self.has_expanded_history_rules() {
                    format!("、夜袭牵制-{disruption}")
                } else { String::new() };
                return Some(format!(
                    "水陆阵战：{wuchao}{chibi}{class_hint}{arrows}战船耐久{hp}/12；存活敌军{living}名各劫船4点，偶数回合逆流按难度额外+2/+4/+6（本回合逆流+{current}{disruption_hint}）；防御牌提供4点掩护，攻击实际扣除敌军体力可提供2点掩护（本回合已护{cover}/8）；亲自击败敌军可抢修2点；本回合预计失船{raid}点。{warning}战船覆没即战败；击退敌军或在第4回合劫船结算后耐久至少6且本回合有掩护，即可护航成功。"
                ));
            }
            if (26..=32).contains(&self.floor) {
                let lethal_warning = if hp > 0 && raid >= hp {
                    "警告：本回合水源将被夺！请击退敌人或打出防御牌。"
                } else {
                    ""
                };
                let high_ground = match self.jieting_plan {
                    Some(JietingPlan::WaterResolved) =>
                        "；守水布防若掩护成功且本回合水源未耗尽，劫水后抢修至多2点水源",
                    Some(JietingPlan::HillResolved) =>
                        "；据山进攻命中敌军可额外掩护水源2点，亲自击败敌军还能夺回至多4点水源",
                    Some(JietingPlan::RetreatResolved) =>
                        "；撤退布防每次实际增加掩护时可抢救2点水源（上限12）",
                    _ => "",
                };
                return Some(format!(
                    "街亭水源：水源剩余{hp}/12；每名存活敌军回合末劫水4点，防御牌每张掩护水源4点（本回合已护{cover}点，上限8点）{high_ground}；本回合预计失水{raid}点。{lethal_warning}水源耗尽立即战败，击退所有敌人即可守住水源。"
                ));
            }
            let lethal_warning = if hp > 0 && raid >= hp {
                "警告：本回合粮车将被毁！请击退敌人或打出防御牌。"
            } else {
                ""
            };
            let class_hint = match self.hero {
                Hero::CaoCao => "曹操付费亲兵补给牌可增加2点护粮掩护；",
                Hero::SunShangxiang => "孙尚香实际耗费弃换次数可增加2点护粮掩护；",
                _ => "",
            };
            return Some(format!(
                "粮道保卫：{class_hint}第{}回合，粮车剩余{hp}/12体力；存活敌军{living}名每名劫粮4点，偶数回合三档补给失序额外+0/+2/+4（本回合+{current}）。防御牌或实际攻击命中均可掩护2点（本回合已护{cover}点，上限8点），亲自击败敌军可收回2点耐久；本回合预计劫粮{raid}点。{lethal_warning}粮车耗尽立即战败；全歼敌军，或第三回合劫粮后粮车剩余至少4点且本回合掩护至少4点，即完成护送。", b.turn
            ));
        }
        if self.difficulty.is_some() && self.floor == 3
            && self.last_node == Some(Node::Battle) && self.stage == Stage::Combat
        {
            return self.battle.as_ref().map(|b| format!(
                "伏击：前锋初始护甲随难度为8/10/12点；当前护甲{}点。亲自打破前锋护甲可使其虚弱2层，战斗获胜另得16金反制赏金。",
                b.foes.first().map_or(0, |foe| foe.block)
            ));
        }
        if self.difficulty.is_some() && self.floor == 1
            && self.last_node == Some(Node::Battle) && self.stage == Stage::Combat
        {
            self.battle.as_ref().map(|b| format!(
                "突围：须在第{BREAKOUT_TURN_LIMIT}回合结束前击退围军，或本回合打出至少3张牌且护甲达到12便可结阵脱围；当前第{}回合，已出牌{}张，护甲{}。超时即战败。",
                b.turn, b.played_this_turn, b.block
            ))
        } else {
            None
        }
    }

    fn xiangfan_combat_note(&self) -> Option<&'static str> {
        if !self.has_expanded_history_rules() || self.stage != Stage::Combat
            || self.hero != Hero::GuanYu || !(25..=32).contains(&self.floor)
        {
            return None;
        }
        match self.xiangfan_plan {
            Some(XiangfanPlan::FloodResolved) => Some("襄樊水防·引汉水破阵：本战已削弱首敌兵力，4幕关底将再引汉水并耗至多10金"),
            Some(XiangfanPlan::DikeResolved) => Some("襄樊水防·筑堤固守：本战已备守御，4幕关底再得护甲与反刺"),
            Some(XiangfanPlan::HoldResolved) => Some("襄樊水防·按兵待机：敌首领已加甲试探，注意破防节奏"),
            Some(XiangfanPlan::FloodSettled) => Some("襄樊水防·关底决堤：吕蒙/陆逊已损血并虚弱2层（水运耗至多10金）"),
            Some(XiangfanPlan::DikeSettled) => Some("襄樊水防·关底筑堤：入阵已得14护甲与3层反刺"),
            Some(XiangfanPlan::HoldSettled) => Some("襄樊水防·关底强攻：敌首领入阵获8护甲与1武勇"),
            _ => None,
        }
    }

    fn xiapi_combat_note(&self) -> Option<&'static str> {
        if !self.has_expanded_history_rules() || self.stage != Stage::Combat
            || self.hero != Hero::LuBu || self.floor < 17
        {
            return None;
        }
        match self.xiapi_plan {
            Some(XiapiPlan::SplitResolved) => Some("下邳破围·离间兑现：首敌已失血虚弱，自身仍带1层易伤并获2暴怒；后续关底将再削血6点"),
            Some(XiapiPlan::DefenseResolved) => Some("下邳破围·固守兑现：入阵已获12护甲与1武勇；后续关底将再获护甲10与武勇1"),
            Some(XiapiPlan::ChargeResolved) => Some("下邳破围·孤骑突围：暴怒+6且多抽1牌，敌全军护甲+8；后续关底再获4暴怒"),
            Some(XiapiPlan::SplitSettled) => Some("下邳决战·离间余威：关底首敌已开场失血6点"),
            Some(XiapiPlan::DefenseSettled) => Some("下邳决战·固守余威：入阵已得10护甲与1武勇"),
            Some(XiapiPlan::ChargeSettled) => Some("下邳决战·突围余威：入阵已得4暴怒（敌军+6甲）"),
            _ => None,
        }
    }

    pub fn campaign_rows(&self) -> u8 {
        if self.difficulty.is_some() { map::EXPANDED_ROWS as u8 } else { map::ROWS as u8 }
    }
    pub fn campaign_max_floor(&self) -> u8 {
        if self.difficulty.is_some() { EXPANDED_MAX_FLOOR } else { MAX_FLOOR }
    }
    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }
    pub fn from_json(raw: &str) -> Result<Self, String> {
        let mut g: Self = serde_json::from_str(raw).map_err(|e| format!("存档解析失败: {e}"))?;
        if g.version == 1 {
            g.version = SAVE_VERSION;
            if g.potion_bag.is_empty() {
                for _ in 0..g.potions { g.potion_bag.push("healing".into()); }
            }
            if g.relic_history.is_empty() { g.relic_history = g.relics.clone(); }
        }
        if g.version != SAVE_VERSION {
            return Err(format!("存档版本 {} 不兼容当前版本 {}", g.version, SAVE_VERSION));
        }
        g.validate()?;
        g.verify_rules_epoch_anchor()?;
        Ok(g)
    }
    pub fn effective_doctrine(&self) -> Option<archetypes::Doctrine> {
        self.doctrine.or_else(|| archetypes::inferred(self.hero,&self.deck))
    }
    pub fn doctrine_status(&self) -> String {
        let options=archetypes::Doctrine::for_hero(self.hero);
        let selection=self.doctrine.map_or("自动识别".to_owned(),|d|d.label().to_owned());
        let effective=self.effective_doctrine().map_or("尚未形成".to_owned(),
            |d|format!("{}（{}）",d.label(),d.id()));
        let guidance = if self.has_expanded_history_rules() {
            " 手动选择流派后，新奖励或军市至多替换一个选项，优先提供尚未拥有的流派牌；已有奖励不会重抽。"
        } else { "" };
        format!("战法偏好：{selection}；当前流派：{effective}。可选：{}（{}）、{}（{}）、auto；仅在地图或营寨可切换。{guidance}",
            options[0].label(),options[0].id(),options[1].label(),options[1].id())
    }
    // Explicitly choosing a doctrine is a meaningful commitment, not a
    // promise to reroll an existing reward. At most one freshly generated
    // offer is replaced, and an already owned member cannot satisfy a
    // request for a missing component. Inferred preferences retain 70%.
    fn guide_expanded_rewards(&mut self, choices: &mut [Card]) {
        let Some(focus) = self.effective_doctrine() else { return };
        let missing = |id: &str| focus.contains(id)
            && !self.deck.iter().any(|card| card.id == id);
        if choices.iter().any(|card| missing(&card.id)) { return; }
        let candidates = focus.members().iter().copied()
            .filter(|id| missing(id)).collect::<Vec<_>>();
        if candidates.is_empty() || choices.is_empty() { return; }
        if self.doctrine.is_none() && self.random(100) >= 70 { return; }
        let pick = candidates[self.random(candidates.len())];
        let slot = self.random(choices.len());
        choices[slot] = Card::new(pick);
    }

    fn pick_reward_cards(&mut self) -> Vec<Card> {
        let own = hero_pool(self.hero);
        let mut choices: Vec<Card> = vec![];
        while choices.len() < 3 {
            let roll = self.random(100);
            let id = if roll < 62 {
                own[self.random(own.len())]
            } else if roll < 85 {
                NEUTRAL_POOL[self.random(NEUTRAL_POOL.len())]
            } else {
                REWARD_POOL[self.random(REWARD_POOL.len())]
            };
            let card = Card::new(id);
            if !choices.iter().any(|c| c.id == card.id) { choices.push(card); }
        }
        if self.has_expanded_history_rules() {
            self.guide_expanded_rewards(&mut choices);
            return choices;
        }
        // Draft guidance is optional: at most ONE of three randomly generated
        // rewards is exchanged, with a 70% roll. Two slots remain untouched.
        // Without an explicit preference or two distinct owned synergies this
        // method consumes exactly the legacy RNG sequence.
        if let Some(focus)=self.effective_doctrine()
            && !choices.iter().any(|card|focus.contains(&card.id))
            && self.random(100)<70
        {
            let candidates=focus.members().iter().copied()
                .filter(|id| !choices.iter().any(|c|c.id==*id)
                    && !self.deck.iter().any(|c|c.id==*id))
                .collect::<Vec<_>>();
            if !candidates.is_empty() {
                let pick=candidates[self.random(candidates.len())];
                let replaced=self.random(choices.len());
                choices[replaced]=Card::new(pick);
            }
        }
        choices
    }

    pub fn act_name(&self) -> &'static str {
        let act = self.floor.saturating_sub(1) / self.campaign_rows();
        let branch = self.act_variant(act);
        if self.difficulty.is_some() {
            return match act {
                0 => "乱世起兵",
                1 => "群雄逐鹿",
                2 => "赤壁风云",
                3 => "三分天下",
                _ => "汉祚余响",
            };
        }
        match (act.min(2), branch) {
            (0, 0) => "黄巾乱世", (0, _) => "江东烽烟",
            (1, 0) => "关中风云", (1, _) => "群雄会盟",
            (2, 0) => "冢虎之谋", _ => "奇门斗法",
        }
    }
    fn act_variant(&self, act: u8) -> u64 {
        self.variants.map_or(
            self.seed.rotate_right(act as u32 * 11) & 1,
            |v| {
                if act < 2 {
                    u64::from(v[usize::from(act)])
                } else if v[2] & 8 == 0 {
                    u64::from(v[2])
                } else {
                    u64::from((v[2] >> (act.min(4) - 2)) & 1)
                }
            },
        )
    }
    fn generate_foes(&mut self, node: Node) -> Vec<Foe> {
        let act = self.floor.saturating_sub(1) / self.campaign_rows();
        let branch = self.act_variant(act);
        let ids: Vec<&str> = match node {
            Node::Boss => vec![match (act, branch) {
                (0,0) => "zhangjiao", (0,_) => "sunjian",
                (1,0) => "dongzhuo", (1,_) => "yuanshao",
                (2,0) => "simayi", (3,0) if self.difficulty.is_some() => "luxun",
                (3,_) if self.difficulty.is_some() => "lumeng",
                (4,0) if self.difficulty.is_some() => "jiangwei",
                (4,_) if self.difficulty.is_some() => "dengai",
                _ => "zuoci",
            }],
            Node::Elite => {
                let elites = ["elite", "war_elephant", "royal_guard", "tiger_general", "sacred_beast"];
                vec![elites[self.random(elites.len())]]
            }
            _ => {
                let band = match (act, branch) {
                    (0,0) => ["bandit", "archer", "yellow_turban", "pyromancer", "spearman"],
                    (0,_) => ["archer", "cuirass", "sling", "raider", "crossbowman"],
                    (1,0) => ["officer", "raider", "wolf", "horse_archer", "cuirass"],
                    (1,_) => ["officer", "crossbowman", "tactician", "assassin", "iron_guard"],
                    (2,0) => ["shaman", "tomb_guard", "tactician", "witch", "panther"],
                    (2,_) => ["shaman", "firelancer", "assassin", "witch", "iron_guard"],
                    // New campaign acts IV and V must not silently inherit the
                    // old act-III pool. These use existing foes and mechanics;
                    // distinct late-act bosses and objectives remain separate work.
                    (3,0) if self.has_expanded_history_rules() => ["officer", "pyromancer", "crossbowman", "wolf", "raider"],
                    (3,_) if self.has_expanded_history_rules() => ["officer", "cuirass", "crossbowman", "iron_guard", "tactician"],
                    (3,_) => ["officer", "wolf", "crossbowman", "raider", "cuirass"],
                    // The fifth act has its own enemy pressure and route identity.
                    // Keep the existing five-entry draw and RNG calls unchanged;
                    // only expanded campaigns reach act 4.
                    (4,0) if self.difficulty.is_some() => ["tactician", "tomb_guard", "horse_archer", "raider", "officer"],
                    (4,_) if self.difficulty.is_some() => ["shaman", "witch", "firelancer", "raider", "panther"],
                    _ => ["shaman", "witch", "panther", "firelancer", "tomb_guard"],
                };
                let first = band[self.random(band.len())];
                if self.floor > 2 && self.random(100) < 40 {
                    let second = band[self.random(band.len())];
                    vec![first, second]
                } else { vec![first] }
            }
        };
        // Only new campaigns' act-II Yuan Shao formation deploys with a
        // visible officer from turn one. Existing 21-floor boss seeds retain
        // their original single-enemy encounter and RNG sequence.
        let ids = if self.difficulty.is_some() && node == Node::Boss
            && act == 1 && branch == 1
        {
            vec!["yuanshao", "officer"]
        } else { ids };
        ids.into_iter().map(|id| {
            let hp = enemy_hp(id);
            Foe {
                id: id.to_string(), hp, max_hp: hp, block: 0, strength: 0,
                poison: 0, vulnerable: 0, weak: 0, intent: Intent::Attack(6), phase: 0,
            }
        }).collect()
    }
    fn roll_intents(&mut self) {
        let difficulty = self.difficulty;
        let expanded_history = self.has_expanded_history_rules();
        let count = self.battle.as_ref().map_or(0, |b| b.foes.len());
        for i in 0..count {
            // Consume the same seed-driven roll for every enemy, including scripted
            // bosses, so RNG state remains reproducible through a saved turn.
            let roll = self.random(100);
            let act = (self.floor.saturating_sub(1) / self.campaign_rows()) as i32;
            let b = self.battle.as_mut().expect("battle");
            let turn = b.turn;
            let last_turn_cards = b.last_turn_cards;
            let living = b.foes.iter().filter(|foe|foe.hp > 0).count();
            // Deng Ai's summoned mountain vanguard is a battlefield choice,
            // not just a gold tax: on even turns it visibly prepares cover for
            // its commander. The player can intercept by defeating the raider
            // before its displayed intent executes. Other assassins and legacy
            // campaigns retain their regular deterministic intent policy.
            let yinping_supply_guard = difficulty.is_some() && self.floor == 40
                && b.foes[i].id == "assassin"
                && b.foes.iter().any(|foe| foe.id == "dengai" && foe.hp > 0);
            let foe = &mut b.foes[i];
            if foe.hp == 0 { continue; }
            // Round up so ascension 1 already changes enemy attacks.
            let attack = 6 + act * 3 + foe.strength + (self.ascension as i32 + 2) / 3
                + difficulty.map_or(0, Difficulty::attack_bonus)
                + match foe.id.as_str() {
                    "dongzhuo" => 7, "simayi" => 6, "zuoci" => 5, "tiger_general" => 5,
                    "archer" | "assassin" => 1, _ => 0,
                };
            let spellcaster = matches!(foe.id.as_str(),
                "shaman" | "pyromancer" | "tactician" | "witch"
                | "zhangjiao" | "simayi" | "zuoci");
            let swift = matches!(foe.id.as_str(),
                "archer" | "crossbowman" | "horse_archer" | "assassin" | "panther");
            // Every boss has a predictable signature on the first turn and each
            // third turn. The two late-act schemers additionally counter card
            // spam on the next telegraphed turn.
            let signature = turn % 3 == 1
                || (foe.id == "simayi" && last_turn_cards >= 4)
                || (foe.id == "zuoci" && last_turn_cards >= 5);
            let second = i32::from(foe.phase > 0);
            let boss_move = if signature {
                match foe.id.as_str() {
                    "zhangjiao" => Some(BossMove::Thunder((attack-2).max(3)+second*2)),
                    "sunjian" => Some(BossMove::TigerRush((attack/2).max(3)+second)),
                    "dongzhuo" => Some(BossMove::TyrantLevy((attack-3).max(3)+second*2)),
                    "yuanshao" => Some(BossMove::GrandAlliance(7+act*2+second*4)),
                    "simayi" => Some(BossMove::HiddenScheme(1+foe.phase.min(1))),
                    "zuoci" if difficulty.is_some() && act == 2 && expanded_history
                        && last_turn_cards < 5 && (foe.phase > 0 || turn > 1)
                        => Some(BossMove::StarOmen(foe.phase)),
                    "zuoci" => Some(BossMove::Mirage(7+act*2+second*3)),
                    "luxun" => Some(BossMove::FireCamp(2+foe.phase)),
                    "lumeng" => Some(BossMove::WhiteClothes),
                    "jiangwei" => Some(BossMove::NorthernExpedition(foe.phase)),
                    "dengai" => Some(BossMove::YinpingFlank(foe.phase)),
                    _ => None,
                }
            } else { None };
            foe.intent = if let Some(action) = boss_move {
                Intent::Boss(action)
            } else if foe.phase > 0 && foe.id == "tiger_general" && turn.is_multiple_of(2) {
                Intent::MultiAttack((attack / 2).max(4), 3)
            } else if foe.phase > 0 && foe.id == "war_elephant" && turn.is_multiple_of(3) {
                Intent::Guard(12 + act * 3)
            } else if foe.phase > 0 && foe.id == "sacred_beast" && turn.is_multiple_of(3) {
                Intent::Hex(2, 1)
            } else if foe.phase > 0 && foe.id == "royal_guard" && living > 1 && turn.is_multiple_of(2) {
                Intent::Assist(8 + act * 2)
            } else if yinping_supply_guard && living > 1 && turn.is_multiple_of(2) {
                Intent::Assist(6 + difficulty.map_or(0, Difficulty::support_bonus))
            } else if foe.phase > 0 && foe.id == "elite" && turn.is_multiple_of(3) {
                Intent::Rally(3)
            } else if living > 1
                && matches!(foe.id.as_str(),"officer"|"tactician"|"royal_guard")
                && match difficulty {
                    Some(Difficulty::Warlords) => turn.is_multiple_of(2),
                    Some(Difficulty::Conqueror) => turn >= 2,
                    Some(Difficulty::Destiny) => true,
                    None => turn % 3 == 2,
                }
            {
                Intent::Assist(4 + act * 2 + difficulty.map_or(0, Difficulty::support_bonus))
            } else if foe.phase > 0 && matches!(foe.id.as_str(), "sunjian" | "dongzhuo") {
                Intent::MultiAttack((attack / 2).max(3), 2)
            } else if spellcaster && (roll < 26 || turn.is_multiple_of(4)) {
                Intent::Hex(1 + u8::from(act > 0), u8::from(act > 0))
            } else if swift && roll < 45 {
                Intent::MultiAttack((attack / 2).max(2), 2 + u8::from(act > 0))
            } else if roll < 68 {
                Intent::Attack(attack)
            } else if roll < 86 {
                Intent::Guard(6 + act * 4 + (self.ascension as i32 + 1) / 2
                    + difficulty.map_or(0, Difficulty::support_bonus))
            } else {
                Intent::Rally(2 + i32::from(act > 0))
            };
        }
    }

    fn draw_cards(&mut self, count: usize) {
        for _ in 0..count {
            if self.battle.as_ref().expect("battle").hand.len() >= 10 { return; }
            if self.battle.as_ref().expect("battle").draw.is_empty() {
                let mut discard = std::mem::take(&mut self.battle.as_mut().expect("battle").discard);
                if discard.is_empty() { return; }
                self.shuffle(&mut discard);
                self.battle.as_mut().expect("battle").draw = discard;
            }
            let drawn = {
                let b = self.battle.as_mut().expect("battle");
                let card = b.draw.pop();
                if let Some(card) = &card { b.hand.push(card.clone()); }
                card
            };
            if let Some(card) = drawn {
                self.combat_event(EventKind::CardDrawn,&card.id,1,Some("hero".into()));
            }
        }
    }
    fn is_convoy_battle(&self, node: Node) -> bool {
        let new_history_rules = self.has_expanded_history_rules();
        self.difficulty.is_some()
            && ((node == Node::Battle && (self.floor == 2 || self.floor == 19))
                || ((node == Node::Battle && (26..=31).contains(&self.floor)
                    || new_history_rules && (node == Node::Elite && (26..=31).contains(&self.floor)
                        || node == Node::Boss && self.floor == 32))
                    && self.hero == Hero::ZhugeLiang
                    && matches!(self.jieting_plan, Some(JietingPlan::WaterPending
                        | JietingPlan::HillPending | JietingPlan::RetreatPending))))
    }
    fn start_battle(&mut self, node: Node) {
        let new_history_rules = self.has_expanded_history_rules();
        let mut foes = self.generate_foes(node);
        for foe in &mut foes {
            // Round up so ascension 1 already increases enemy HP.
            let extra = (self.ascension as i32 + 1) / 2 * (1 + (self.floor as i32 / i32::from(self.campaign_rows())))
                + self.difficulty.map_or(0, Difficulty::enemy_hp_bonus);
            foe.hp += extra;
            foe.max_hp += extra;
            if self.modifiers.contains(&ChallengeModifier::IronLegion) {
                foe.block = foe.block.saturating_add(8);
            }
        }
        // Expanded third-floor ambush: a visible, breakable first-turn shield.
        // This is only granted at encounter creation, never on save restoration.
        if self.difficulty.is_some() && self.floor == 3 && node == Node::Battle
            && let Some(front) = foes.first_mut()
        {
            // The displayed ambush shield scales mechanically by tier.
            // Breaking it also weakens the vanguard's impending attack;
            // old ascension/21-floor battles never receive this change.
            let extra = 2 * self.difficulty.map_or(0, Difficulty::support_bonus);
            front.block = front.block.saturating_add(8 + extra);
        }
        let mut draw = self.deck.clone();
        self.shuffle(&mut draw);
        self.telemetry.current_turn = CombatCounters::default();
        self.record_metric(|c| c.battles_started = c.battles_started.saturating_add(1));
        self.battle = Some(Battle {
            foes, draw, hand: vec![], discard: vec![], exhausted: vec![],
            energy: 3 - i32::from(self.modifiers.contains(&ChallengeModifier::ThinSupplies)), block: 0, strength: if self.hero == Hero::GuanYu { 1 } else { 0 },
            weak: 0, vulnerable: 0, momentum: 0, scheme: 0,
            combo: 0, command: 0, fury: 0, thorns: 0, played: 0,
            played_this_turn: 0, last_turn_cards: 0, next_turn_energy_penalty: 0,
            wildfire: 0,
            convoy_hp: self.is_convoy_battle(node).then_some(12),
            convoy_cover: self.is_convoy_battle(node).then_some(0),
            troops_hp: if self.hero == Hero::CaoCao { 12 } else { 0 },
            troops_attack: if self.hero == Hero::CaoCao { 2 } else { 0 },
            discard_tokens: 0,
            powers: vec![], events: vec![], event_seq: 0, reactions: event_stack::Stack::default(), thought_used: false,
            ambush_armor_broken: false,
            siege_gate_hp: (self.difficulty.is_some() && self.floor == 4 && node == Node::Battle).then_some(SIEGE_GATE_MAX_HP),
            turn: 1,
        });
        if self.difficulty.is_some() && (25..=32).contains(&self.floor)
            && self.jieting_plan == Some(JietingPlan::HillPending)
            && let Some(front) = self.battle.as_mut().and_then(|b| b.foes.first_mut())
        {
            front.strength += 1;
        }
        // Strength is part of the generated first-turn enemy intent. Apply
        // the act-IV strategic setback BEFORE rolling, never after preview.
        if self.difficulty.is_some()
            && (25..=32).contains(&self.floor)
            && self.chibi_plan == Some(ChibiPlan::DeclineBattleResolved)
            && let Some(front) = self.battle.as_mut().and_then(|b| b.foes.first_mut())
        {
            front.strength += 1;
        }
        // Cao Cao's optional act-II Wuchao council changes Yuan Shao's
        // playable coalition immediately, without prematurely consuming the
        // separate, one-shot act-III historical responsibility.
        if self.difficulty.is_some() && self.hero == Hero::CaoCao
            && self.floor == 16 && node == Node::Boss
            && self.battle.as_ref().is_some_and(|b|
                b.foes.first().is_some_and(|f| f.id == "yuanshao"))
        {
            let effect = {
                let b = self.battle.as_mut().expect("Yuan Shao coalition");
                match self.wuchao_plan {
                    Some(WuchaoPlan::RaidPending) => {
                        let officer = &mut b.foes[1];
                        let lost = (officer.hp - 1).min(8);
                        officer.hp -= lost;
                        officer.weak = officer.weak.saturating_add(2);
                        Some(("wuchao_coalition_raid", lost))
                    }
                    Some(WuchaoPlan::FortifyPending) => {
                        b.block += 10;
                        Some(("wuchao_coalition_fortified", 10))
                    }
                    Some(WuchaoPlan::DeclinePending) => {
                        let officer = &mut b.foes[1];
                        officer.strength += 2;
                        officer.block += 8;
                        Some(("wuchao_coalition_unchecked", 8))
                    }
                    _ => None,
                }
            };
            if let Some((source, amount)) = effect {
                self.combat_event(EventKind::PowerTriggered,
                    source, amount, Some("guandu".into()));
            }
        }
        // Alternate act-II branch: the same paid choice changes the tyrant's
        // actual combat entry without consuming its separate act-III settlement.
        if new_history_rules && self.hero == Hero::CaoCao
            && self.floor == 16 && node == Node::Boss
            && self.battle.as_ref().is_some_and(|b|
                b.foes.first().is_some_and(|f| f.id == "dongzhuo"))
        {
            let effect = {
                let b = self.battle.as_mut().expect("Dong Zhuo encounter");
                match self.wuchao_plan {
                    Some(WuchaoPlan::RaidPending) => {
                        let front = &mut b.foes[0];
                        let lost = (front.hp - 1).clamp(0, 8);
                        front.hp -= lost;
                        front.weak = front.weak.saturating_add(2);
                        Some(("wuchao_tyrant_raid", lost))
                    }
                    Some(WuchaoPlan::FortifyPending) => {
                        b.block += 10;
                        Some(("wuchao_tyrant_fortified", 10))
                    }
                    Some(WuchaoPlan::DeclinePending) => {
                        b.foes[0].strength += 2;
                        b.foes[0].block += 8;
                        Some(("wuchao_tyrant_unchecked", 8))
                    }
                    _ => None,
                }
            };
            if let Some((source, amount)) = effect {
                self.combat_event(EventKind::PowerTriggered, source, amount, Some("dongzhuo".into()));
            }
        }
        // Red Cliffs' optional act-III choice follows the fleet into the
        // independent act-IV commander. Its early act-IV payoff remains
        // separate and once-only; the boss effect is applied on battle entry
        // from existing settled plan identity, without introducing save fields.
        if self.difficulty.is_some() && self.floor == 32 && node == Node::Boss
            && matches!(self.hero, Hero::ZhugeLiang | Hero::SunShangxiang)
        {
            let effect = {
                let b = self.battle.as_mut().expect("act IV commander");
                match self.chibi_plan {
                    Some(ChibiPlan::FireBattleResolved | ChibiPlan::FireSettled) => {
                        b.foes[0].weak = b.foes[0].weak.saturating_add(2);
                        Some(("chibi_fourth_act_fire", 2))
                    }
                    Some(ChibiPlan::FleetBattleResolved | ChibiPlan::FleetSettled) => {
                        b.block += 8;
                        b.energy += 1;
                        Some(("chibi_fourth_act_fleet", 8))
                    }
                    Some(ChibiPlan::DeclineBattleResolved | ChibiPlan::DeclineSettled) => {
                        b.foes[0].strength += 1;
                        b.foes[0].block += 10;
                        Some(("chibi_fourth_act_declined", 10))
                    }
                    _ => None,
                }
            };
            if let Some((source, amount)) = effect {
                self.combat_event(EventKind::PowerTriggered,
                    source, amount, Some("act_four_boss".into()));
            }
        }
        self.roll_intents();
        let extra_draw = usize::from(self.relics.iter().any(|r| r == "虎翼"));
        let boon_draw = usize::from(self.boons.iter().any(|b| b == "strategist")) * 2;
        let xiapi_draw = usize::from(new_history_rules && self.hero == Hero::LuBu
            && matches!(self.xiapi_plan, Some(XiapiPlan::ChargePending))
            && !(node == Node::Boss && matches!(self.floor, 24 | 32 | 40)));
        self.draw_cards(5 + extra_draw + boon_draw + xiapi_draw);
        if let Some(b) = &mut self.battle {
            if self.relics.iter().any(|r| r == "铁骑") { b.block += 8; }
            if self.boons.iter().any(|id| id == "veteran") { b.block += 6; }
            if self.boons.iter().any(|id| id == "war_drum") { b.energy += 1; }
            if self.boons.iter().any(|id| id == "blood_oath") { b.strength += 2; }
            if self.boons.iter().any(|id| id == "formation") { b.command += 2; }
            if self.relics.iter().any(|r| r == "璇玑") { b.energy += 1; }
            if self.relics.iter().any(|r| r == "军旗") { b.block += 4; }
            if self.relics.iter().any(|r| r == "虎符") { b.strength += 1; }
            if self.relics.iter().any(|r| r == "兵书") { b.scheme += 1; }
            // Relationship rewards live in the same battle snapshot, no separate UI logic.
            if self.hero == Hero::GuanYu && self.lore_flags.iter().any(|f| f == "taoyuan_oath") {
                b.block += 6;
            }
            if self.hero == Hero::GuanYu && self.lore_flags.iter().any(|f| f == "huarong_mercy") {
                b.strength += 1;
            }
            // Chapter V's voluntary accounting for the coalition's supplies
            // pays off only if the chapter LXXV Jingzhou vigilance vow was
            // also kept. It never gates the original main story.
            if self.hero == Hero::GuanYu
                && self.lore_flags.iter().any(|f| f == "wenjiu_oath")
                && self.lore_flags.iter().any(|f| f == "jingzhou_warning") {
                b.block += 3;
            }
            if self.hero == Hero::ZhugeLiang && self.lore_flags.iter().any(|f| f == "longzhong_plan") {
                b.scheme += 2;
            }
            if self.hero == Hero::ZhugeLiang && self.lore_flags.iter().any(|f| f == "star_lantern") {
                b.energy += 1;
            }
            if self.hero == Hero::SunShangxiang && self.lore_flags.iter().any(|f| f == "jiangdong_covenant") {
                b.combo += 2;
            }
            if self.hero == Hero::SunShangxiang && self.lore_flags.iter().any(|f| f == "river_divide") {
                b.thorns += 3;
            }
            if self.hero == Hero::CaoCao && self.lore_flags.iter().any(|f| f == "xu_capital") {
                b.command += 2;
            }
            if self.hero == Hero::CaoCao && self.lore_flags.iter().any(|f| f == "guandu_grain") {
                b.block += 7;
                // Chapter 4's acknowledgement of Chen Gong's warning pays off
                // only after the chapter 14 court arc and chapter 30 Guandu arc.
                // This is an alternate player choice, not the novel's history.
                if self.lore_flags.iter().any(|f| f == "sevenstar_vow") {
                    b.command += 1;
                }
            }
            if self.hero == Hero::LuBu && self.lore_flags.iter().any(|f| f == "red_hare") {
                b.fury += 3;
            }
            if self.hero == Hero::LuBu && self.lore_flags.iter().any(|f| f == "phoenix_pavilion") {
                b.strength += 1;
            }
        }
        // Lu Bu's Xiapi breakthrough council: applies an immediate battle
        // transition and a later Act Boss follow-up, omitting old epoch 0 saves.
        if new_history_rules && self.hero == Hero::LuBu {
            let boss_floor = node == Node::Boss && matches!(self.floor, 24 | 32 | 40);
            let transition = {
                let b = self.battle.as_mut().expect("Xiapi battle");
                match (self.xiapi_plan, boss_floor) {
                    (Some(XiapiPlan::SplitPending), false) => {
                        let lost = (b.foes[0].hp - 1).clamp(0, 8);
                        b.foes[0].hp -= lost;
                        b.foes[0].weak = b.foes[0].weak.saturating_add(2);
                        b.vulnerable = b.vulnerable.saturating_add(1);
                        b.fury += 2;
                        Some((XiapiPlan::SplitResolved, "xiapi_split_battle", lost.max(2)))
                    }
                    (Some(XiapiPlan::DefensePending), false) => {
                        b.block += 12;
                        b.strength += 1;
                        Some((XiapiPlan::DefenseResolved, "xiapi_camp_defense", 12))
                    }
                    (Some(XiapiPlan::ChargePending), false) => {
                        b.fury += 6;
                        for foe in &mut b.foes { foe.block += 8; }
                        Some((XiapiPlan::ChargeResolved, "xiapi_lone_charge", 6))
                    }
                    (Some(XiapiPlan::SplitPending | XiapiPlan::SplitResolved), true) => {
                        let lost = (b.foes[0].hp - 1).clamp(0, 6);
                        b.foes[0].hp -= lost;
                        Some((XiapiPlan::SplitSettled, "xiapi_split_boss", lost.max(2)))
                    }
                    (Some(XiapiPlan::DefensePending | XiapiPlan::DefenseResolved), true) => {
                        b.block += 10;
                        b.strength += 1;
                        Some((XiapiPlan::DefenseSettled, "xiapi_camp_boss", 10))
                    }
                    (Some(XiapiPlan::ChargePending | XiapiPlan::ChargeResolved), true) => {
                        b.fury += 4;
                        for foe in &mut b.foes { foe.block += 6; }
                        Some((XiapiPlan::ChargeSettled, "xiapi_charge_boss", 4))
                    }
                    _ => None,
                }
            };
            if let Some((plan, source, amount)) = transition {
                self.xiapi_plan = Some(plan);
                self.combat_event(EventKind::PowerTriggered, source, amount, Some("xiapi".into()));
            }
        }
        // Guan Yu's Act-IV Xiangfan flood & Jingzhou dike tactical council.
        if new_history_rules && self.hero == Hero::GuanYu && (25..=32).contains(&self.floor) {
            let boss = node == Node::Boss && self.floor == 32;
            let (transition, flood_cost) = {
                let b = self.battle.as_mut().expect("Xiangfan battle");
                match (self.xiangfan_plan, boss) {
                    (Some(XiangfanPlan::FloodPending), false) => {
                        let lost = (b.foes[0].hp - 1).clamp(0, 10);
                        b.foes[0].hp -= lost;
                        b.foes[0].weak = b.foes[0].weak.saturating_add(2);
                        (Some((XiangfanPlan::FloodResolved, "xiangfan_flood_battle", lost.max(2))), 0)
                    }
                    (Some(XiangfanPlan::DikePending), false) => {
                        b.block += 12;
                        (Some((XiangfanPlan::DikeResolved, "xiangfan_dike_battle", 12)), 0)
                    }
                    (Some(XiangfanPlan::HoldPending), false) => {
                        b.foes[0].block += 8;
                        (Some((XiangfanPlan::HoldResolved, "xiangfan_hold_battle", 8)), 0)
                    }
                    (Some(XiangfanPlan::FloodPending | XiangfanPlan::FloodResolved), true) => {
                        let lost = (b.foes[0].hp - 1).clamp(0, 10);
                        b.foes[0].hp -= lost;
                        b.foes[0].weak = b.foes[0].weak.saturating_add(2);
                        let cost = self.gold.min(10);
                        (Some((XiangfanPlan::FloodSettled, "xiangfan_flood_boss", lost.max(2))), cost)
                    }
                    (Some(XiangfanPlan::DikePending | XiangfanPlan::DikeResolved), true) => {
                        b.block += 14;
                        b.thorns += 3;
                        (Some((XiangfanPlan::DikeSettled, "xiangfan_dike_boss", 14)), 0)
                    }
                    (Some(XiangfanPlan::HoldPending | XiangfanPlan::HoldResolved), true) => {
                        b.foes[0].block += 8;
                        b.foes[0].strength += 1;
                        (Some((XiangfanPlan::HoldSettled, "xiangfan_hold_boss", 8)), 0)
                    }
                    _ => (None, 0),
                }
            };
            if flood_cost > 0 { self.gold -= flood_cost; }
            if let Some((plan, source, amount)) = transition {
                self.xiangfan_plan = Some(plan);
                self.combat_event(EventKind::PowerTriggered, source, amount, Some("xiangfan".into()));
            }
        }
        // The standard fifth-act commander also reacts to the earlier
        // Jieting decision. Distinct moves preserve the player's agency:
        // supply defense disrupts the commander, hill pressure raises both
        // offense and threat, and retreat trades extra resources for armor.
        if self.difficulty.is_some() && self.hero == Hero::ZhugeLiang
            && self.floor == 40 && node == Node::Boss
            && self.battle.as_ref().is_some_and(|b|
                b.foes.first().is_some_and(|f| f.id == "jiangwei"))
        {
            let effect = {
                let b = self.battle.as_mut().expect("north expedition final");
                match self.jieting_plan {
                    Some(JietingPlan::WaterResolved | JietingPlan::WaterSettled) => {
                        b.block += 8;
                        b.foes[0].weak = b.foes[0].weak.saturating_add(2);
                        Some(("jieting_jiangwei_wells", 8))
                    }
                    Some(JietingPlan::HillResolved | JietingPlan::HillSettled) => {
                        b.foes[0].strength += 2;
                        b.foes[0].block += 8;
                        b.strength += 1;
                        Some(("jieting_jiangwei_hills", 8))
                    }
                    Some(JietingPlan::RetreatResolved | JietingPlan::RetreatSettled) => {
                        b.energy += 1;
                        b.block += 4;
                        b.foes[0].block += 6;
                        Some(("jieting_jiangwei_retreat", 1))
                    }
                    _ => None,
                }
            };
            if let Some((source, amount)) = effect {
                self.combat_event(EventKind::PowerTriggered,
                    source, amount, Some("north_expedition".into()));
            }
        }
        // A real act-IV Jieting choice continues into the alternate fifth-act
        // historical commander. Resolved or settled plan identity is the durable
        // receipt: no extra save field, no repeated reward from reload, and no
        // effect in other commanders or the legacy 21-floor campaign.
        if self.difficulty.is_some() && self.hero == Hero::ZhugeLiang
            && self.floor == 40 && node == Node::Boss
            && self.battle.as_ref().is_some_and(|b|
                b.foes.first().is_some_and(|f| f.id == "dengai"))
        {
            let plan = self.yinping_entry_plan();
            let effect = {
                let b = self.battle.as_mut().expect("historical final battle");
                match plan {
                    Some(JietingPlan::WaterResolved | JietingPlan::WaterSettled) => {
                        b.block += 10;
                        // Two stacks survive this Yinping signature's
                        // EndTurn tick, so the next genuine attack is weaker.
                        b.foes[0].weak = b.foes[0].weak.saturating_add(2);
                        Some(("jieting_yinping_wells", 10))
                    }
                    Some(JietingPlan::HillResolved | JietingPlan::HillSettled) => {
                        b.foes[0].strength += 2;
                        b.foes[0].block += 10;
                        b.strength += 1;
                        Some(("jieting_yinping_hills", 10))
                    }
                    Some(JietingPlan::RetreatResolved | JietingPlan::RetreatSettled) => {
                        b.energy += 1;
                        b.foes[0].block += 6;
                        Some(("jieting_yinping_retreat", 1))
                    }
                    _ => None,
                }
            };
            if let Some((source, amount)) = effect {
                // Actual cross-act consequences are journaled once with the
                // same authoritative battle entry as the changed resources.
                self.combat_event(EventKind::PowerTriggered, source, amount,
                    Some("yinping".into()));
            }
        }
        // Pay off the optional act-II Wuchao decision only when a later battle
        // actually begins in act III (floors 17–24). Never defer a missed
        // act-III opportunity into a historically unrelated later act.
        // This is a one-shot state transition, not a HUD bonus.
        if self.difficulty.is_some() && (17..=24).contains(&self.floor) {
            let resolved = match self.wuchao_plan {
                Some(WuchaoPlan::RaidPending) => {
                    let lost = {
                        let b = self.battle.as_mut().expect("act-III battle");
                        let front = &mut b.foes[0];
                        let lost = (front.hp - 1).clamp(0, 10);
                        front.hp -= lost;
                        front.block = 0;
                        b.vulnerable = 1;
                        lost
                    };
                    Some((WuchaoPlan::RaidResolved, "wuchao_act_three_raid", lost))
                }
                Some(WuchaoPlan::FortifyPending) => {
                    self.battle.as_mut().expect("act-III battle").block += 12;
                    Some((WuchaoPlan::FortifyResolved, "wuchao_act_three_fortify", 12))
                }
                Some(WuchaoPlan::DeclinePending) => {
                    self.battle.as_mut().expect("act-III battle").foes[0].block += 12;
                    Some((WuchaoPlan::DeclineResolved, "wuchao_act_three_decline", 12))
                }
                _ => None,
            };
            if let Some((plan, source, amount)) = resolved {
                self.wuchao_plan = Some(plan);
                if new_history_rules && amount > 0 {
                    self.combat_event(EventKind::PowerTriggered, source, amount, None);
                }
            }
        }
        // A real act-III battle consumes the fleet plan. Act-IV consequences
        // settle exactly once on that act's first actual combat.
        if self.difficulty.is_some() {
            let before_gold = self.gold;
            let before_front_hp = self.battle.as_ref().expect("battle").foes[0].hp;
            let resolved = match (self.floor, self.chibi_plan) {
                (17..=24, Some(ChibiPlan::FirePending)) => {
                    if let Some(b) = self.battle.as_mut() {
                        if let Some(front) = b.foes.first_mut() {
                            front.hp = (front.hp - 8).max(1);
                            front.vulnerable = front.vulnerable.saturating_add(2);
                        }
                        // The player can extinguish this fire with guard cards.
                        b.wildfire = b.wildfire.saturating_add(1);
                    }
                    Some(ChibiPlan::FireBattleResolved)
                }
                (17..=24, Some(ChibiPlan::FleetPending)) => {
                    if let Some(b) = self.battle.as_mut() {
                        b.block += 12;
                        if let Some(front) = b.foes.first_mut() {
                            front.weak = front.weak.saturating_add(1);
                        }
                    }
                    Some(ChibiPlan::FleetBattleResolved)
                }
                (17..=24, Some(ChibiPlan::DeclinePending)) => {
                    if let Some(front) = self.battle.as_mut().and_then(|b| b.foes.first_mut()) {
                        front.block += 12;
                    }
                    Some(ChibiPlan::DeclineBattleResolved)
                }
                (25..=32, Some(ChibiPlan::FireBattleResolved)) => {
                    self.gold = (self.gold - 12).max(0);
                    Some(ChibiPlan::FireSettled)
                }
                (25..=32, Some(ChibiPlan::FleetBattleResolved)) => {
                    if let Some(b) = self.battle.as_mut() { b.block += 6; }
                    Some(ChibiPlan::FleetSettled)
                }
                (25..=32, Some(ChibiPlan::DeclineBattleResolved)) => {
                    Some(ChibiPlan::DeclineSettled)
                }
                _ => None,
            };
            if let Some(plan) = resolved {
                self.chibi_plan = Some(plan);
                let (source, amount) = match plan {
                    ChibiPlan::FireBattleResolved => ("chibi_act_three_fire",
                        before_front_hp - self.battle.as_ref().expect("battle").foes[0].hp),
                    ChibiPlan::FleetBattleResolved => ("chibi_act_three_fleet", 12),
                    ChibiPlan::DeclineBattleResolved => ("chibi_act_three_decline", 12),
                    ChibiPlan::FireSettled => ("chibi_act_four_debt", before_gold - self.gold),
                    ChibiPlan::FleetSettled => ("chibi_act_four_supply", 6),
                    ChibiPlan::DeclineSettled => ("chibi_act_four_setback", 1),
                    _ => ("", 0),
                };
                if new_history_rules && amount > 0 {
                    self.combat_event(EventKind::PowerTriggered, source, amount, None);
                }
            }
        }
        // The Red Cliffs player decision has a second observable stake in
        // the third-act water-land crossing, even when another earlier battle
        // already spent the immediate one-shot fleet tactic. The choice
        // remains exactly once in the persistent ChibiPlan; no new history
        // flags, save fields, or fictional archival claims are needed.
        if self.difficulty.is_some() && self.floor == 19
            && node == Node::Battle && self.hero == Hero::CaoCao
        {
            // Wuchao's act-II choice persists after its first act-III
            // settlement. These are fixed, one-time entry consequences on
            // the later fleet objective, not repeatable story rewards.
            match self.wuchao_plan {
                Some(WuchaoPlan::RaidResolved) => {
                    if let Some(front) = self.battle.as_mut()
                        .and_then(|b| b.foes.first_mut())
                    {
                        front.weak = front.weak.saturating_add(2);
                    }
                    self.combat_event(EventKind::PowerTriggered,
                        "wuchao_naval_raid_disruption", 2, Some("foe:0".into()));
                }
                Some(WuchaoPlan::FortifyResolved) => {
                    let gained = {
                        let b = self.battle.as_mut().expect("fleet");
                        let old = b.convoy_cover.unwrap_or(0);
                        let next = old.saturating_add(4).min(8);
                        b.convoy_cover = Some(next);
                        next - old
                    };
                    if gained > 0 {
                        self.combat_event(EventKind::PowerTriggered,
                            "wuchao_naval_supply_screen", i32::from(gained),
                            Some("fleet".into()));
                    }
                }
                Some(WuchaoPlan::DeclineResolved) => {
                    let lost = {
                        let b = self.battle.as_mut().expect("fleet");
                        let hull = b.convoy_hp.as_mut().expect("ship hull");
                        let old = *hull;
                        *hull = hull.saturating_sub(2);
                        old - *hull
                    };
                    if lost > 0 {
                        self.combat_event(EventKind::EnemyTechnique,
                            "wuchao_naval_supply_shortage", i32::from(lost),
                            Some("fleet".into()));
                    }
                }
                _ => {}
            }
        }
        if self.difficulty.is_some() && self.floor == 19 && node == Node::Battle {
            match self.chibi_plan {
                Some(ChibiPlan::FleetBattleResolved) => {
                    let gained = {
                        let b = self.battle.as_mut().expect("naval crossing");
                        let old = b.convoy_cover.unwrap_or(0);
                        b.convoy_cover = Some(old.saturating_add(4).min(8));
                        b.convoy_cover.unwrap_or(0) - old
                    };
                    if gained > 0 {
                        self.combat_event(EventKind::PowerTriggered,
                            "chibi_naval_fleet_screen", i32::from(gained), Some("fleet".into()));
                    }
                }
                Some(ChibiPlan::FireBattleResolved) => {
                    // Burning an enemy skiff also risks the player's hull;
                    // committed damage is carried by the existing convoy HP.
                    let lost = {
                        let b = self.battle.as_mut().expect("naval crossing");
                        // The fire spreads on this crossing even if the
                        // first act-III battle already consumed the tactic.
                        // A same-floor initial fire is not stacked twice.
                        if new_history_rules { b.wildfire = b.wildfire.max(1); }
                        let hull = b.convoy_hp.as_mut().expect("ship hull");
                        let old = *hull;
                        *hull = hull.saturating_sub(2);
                        old - *hull
                    };
                    if lost > 0 {
                        self.combat_event(EventKind::EnemyTechnique,
                            "chibi_naval_fire_spread", i32::from(lost), Some("fleet".into()));
                    }
                    self.apply_foe_status(0, "poison", 3);
                }
                Some(ChibiPlan::DeclineBattleResolved) => {
                    if let Some(front) = self.battle.as_mut().and_then(|b| b.foes.first_mut()) {
                        front.block = front.block.saturating_add(4);
                    }
                    self.combat_event(EventKind::EnemyTechnique,
                        "chibi_naval_declined_cover", 4, Some("foe:0".into()));
                }
                _ => {}
            }
        }
        if self.difficulty.is_some() {
            let before_gold = self.gold;
            let before_hp = self.hp;
            let resolved = match (self.floor, self.jieting_plan) {
                (25..=32, Some(JietingPlan::WaterPending)) => {
                    if let Some(b) = self.battle.as_mut() {
                        b.block += 14;
                        // Guarding the wells also protects the actual water objective,
                        // not just the hero's health. The cover is consumed by raids.
                        if (26..=32).contains(&self.floor) && b.convoy_hp.is_some() {
                            b.convoy_cover = Some(4);
                        }
                        if let Some(front) = b.foes.first_mut() { front.weak = front.weak.saturating_add(1); }
                    }
                    Some(JietingPlan::WaterResolved)
                }
                (25..=32, Some(JietingPlan::HillPending)) => {
                    let mut lost_water = 0;
                    if let Some(b) = self.battle.as_mut() {
                        b.block += 20;
                        // Holding the heights protects soldiers but leaves the
                        // wells exposed. The water loss is settled once, on entry,
                        // through the authoritative battle action.
                        if (26..=32).contains(&self.floor)
                            && let Some(hp) = b.convoy_hp.as_mut()
                        {
                            let before = *hp;
                            *hp = (*hp).saturating_sub(4);
                            lost_water = before - *hp;
                        }
                    }
                    if lost_water > 0 {
                        self.combat_event(EventKind::EnemyTechnique,
                            "jieting_hill_abandons_wells", i32::from(lost_water),
                            Some("water".into()));
                    }
                    Some(JietingPlan::HillResolved)
                }
                (25..=32, Some(JietingPlan::RetreatPending)) => {
                    if let Some(b) = self.battle.as_mut() {
                        b.block += 6;
                        if let Some(front) = b.foes.first_mut() { front.block += 8; }
                        // A planned retreat evacuates a small water reserve before
                        // the enemy raid. Unlike guarding the wells (+4 cover),
                        // retreat preserves only +2 and gives the foe +8 armor.
                        // The ordinary end-turn objective still decides victory.
                        if (26..=32).contains(&self.floor) && b.convoy_hp.is_some() {
                            b.convoy_cover = Some(2);
                        }
                    }
                    Some(JietingPlan::RetreatResolved)
                }
                (33..=40, Some(JietingPlan::WaterResolved)) => {
                    if let Some(b) = self.battle.as_mut() { b.block += 8; }
                    if new_history_rules && self.floor == 40 && node == Node::Boss
                        && self.battle.as_ref().is_some_and(|b|
                            b.foes.first().is_some_and(|f| f.id == "dengai"))
                    {
                        self.combat_event(EventKind::PowerTriggered,
                            "jieting_late_water_settlement", 8, Some("hero".into()));
                    }
                    Some(JietingPlan::WaterSettled)
                }
                (33..=40, Some(JietingPlan::HillResolved)) => {
                    self.gold = (self.gold - 12).max(0);
                    Some(JietingPlan::HillSettled)
                }
                (33..=40, Some(JietingPlan::RetreatResolved)) => {
                    self.hp = (self.hp + 8).min(self.max_hp);
                    Some(JietingPlan::RetreatSettled)
                }
                _ => None,
            };
            if let Some(plan) = resolved {
                self.jieting_plan = Some(plan);
                let (source, amount) = match plan {
                    JietingPlan::WaterResolved => ("jieting_act_four_water", 14),
                    JietingPlan::HillResolved => ("jieting_act_four_hill", 20),
                    JietingPlan::RetreatResolved => ("jieting_act_four_retreat", 6),
                    JietingPlan::WaterSettled => ("jieting_act_five_water", 8),
                    JietingPlan::HillSettled => ("jieting_act_five_debt", before_gold - self.gold),
                    JietingPlan::RetreatSettled => ("jieting_act_five_recovery", self.hp - before_hp),
                    _ => ("", 0),
                };
                if new_history_rules && amount > 0 {
                    self.combat_event(EventKind::PowerTriggered, source, amount, None);
                }
            }
        }
        self.stage = Stage::Combat;
    }
    fn finish_scene(&mut self) {
        self.stage = Stage::Map;
        self.last_node = None;
        self.rewards.clear();
        self.market.clear();
        self.shop_relic = None;
        self.market_upgraded = false;
        self.boon_choices.clear();
        self.lore_current = None;
        self.refresh_route();
    }
    fn choose_route(&mut self, index: usize) -> Result<String, String> {
        let node = *self.route.get(index.checked_sub(1).ok_or("路线编号从1开始")?)
            .ok_or("无效路线编号")?;
        if let Some(lane) = self.route_lanes.get(index - 1) {
            self.map_lane = Some(*lane);
        }
        self.floor += 1;
        self.last_node = Some(node);
        let ground=self.act_map.as_ref().and_then(|map|
            self.map_lane.map(|lane|map.terrain_at(usize::from((self.floor-1)%self.campaign_rows()),lane)))
            .unwrap_or(map::Terrain::Road);
        let mut msg = format!("第{}层：{}（{}）", self.floor, node.name(),ground.label());
        match ground {
            map::Terrain::Supply => {
                self.gold=self.gold.saturating_add(12);
                msg.push_str("；收集辎重，获得12金");
            }
            map::Terrain::Hazard => {
                let lost=(self.hp-1).clamp(0,3);
                self.hp-=lost;
                msg.push_str(&format!("；穿越险地，消耗{lost}体力"));
            }
            map::Terrain::Road|map::Terrain::Closed => {}
        }
        match node {
            Node::Battle | Node::Elite | Node::Boss => {
                let awaiting_wuchao = matches!(
                    self.wuchao_plan,
                    Some(WuchaoPlan::RaidPending | WuchaoPlan::FortifyPending | WuchaoPlan::DeclinePending)
                );
                let previous_chibi = self.chibi_plan;
                let previous_jieting = self.jieting_plan;
                self.start_battle(node);
                if previous_jieting != self.jieting_plan {
                    msg.push_str(match self.jieting_plan {
                        Some(JietingPlan::WaterResolved) => "；街亭守水：我军护甲+14、敌前锋虚弱",
                        Some(JietingPlan::HillResolved) => "；街亭据山：我军护甲+20、敌前锋武勇+1；水源战开场先失水4点",
                        Some(JietingPlan::RetreatResolved) => "；街亭撤退：我军护甲+6、敌前锋护甲+8；本场水源战预留掩护2点",
                        Some(JietingPlan::WaterSettled) => "；街亭守水兑现：第五幕护甲+8",
                        Some(JietingPlan::HillSettled) => "；街亭断水债务：损失至多12金",
                        Some(JietingPlan::RetreatSettled) => "；街亭撤退兑现：恢复至多8体力",
                        _ => "",
                    });
                }
                if self.floor == 40 && self.hero == Hero::ZhugeLiang
                    && self.battle.as_ref().is_some_and(|b|
                        b.foes.first().is_some_and(|f| f.id == "jiangwei"))
                {
                    msg.push_str(match self.jieting_plan {
                        Some(JietingPlan::WaterSettled) =>
                            "；街亭守水北伐兑现：入阵护甲+8、姜维虚弱2层",
                        Some(JietingPlan::HillSettled) =>
                            "；街亭据山北伐旧债：姜维武勇+2、护甲+8，我军武勇+1",
                        Some(JietingPlan::RetreatSettled) =>
                            "；街亭撤退北伐先机：军令+1、护甲+4，姜维护甲+6",
                        _ => "",
                    });
                }
                if self.floor == 40 && self.hero == Hero::ZhugeLiang
                    && self.battle.as_ref().is_some_and(|b|
                        b.foes.first().is_some_and(|f| f.id == "dengai"))
                {
                    msg.push_str(match self.jieting_plan {
                        Some(JietingPlan::WaterSettled) => "；街亭守水远期兑现：入阵护甲+10、邓艾虚弱2层",
                        Some(JietingPlan::HillSettled) => "；街亭据山远期债务：邓艾武勇+2、护甲+10，我军武勇+1；击溃山道援军可额外反击8点",
                        Some(JietingPlan::RetreatSettled) => "；街亭撤退远期先机：军令+1、邓艾护甲+6",
                        _ => "",
                    });
                }
                if self.difficulty.is_some() && self.floor == 32
                    && matches!(self.hero, Hero::ZhugeLiang | Hero::SunShangxiang)
                    && node == Node::Boss
                {
                    msg.push_str(match self.chibi_plan {
                        Some(ChibiPlan::FireBattleResolved | ChibiPlan::FireSettled) =>
                            "；赤壁火攻余波兑现：敌统帅虚弱2层",
                        Some(ChibiPlan::FleetBattleResolved | ChibiPlan::FleetSettled) =>
                            "；赤壁稳守余波兑现：入阵护甲+8、军令+1",
                        Some(ChibiPlan::DeclineBattleResolved | ChibiPlan::DeclineSettled) =>
                            "；赤壁失机余波兑现：敌统帅武勇+1、护甲+10",
                        _ => "",
                    });
                }
                if self.difficulty.is_some() && self.floor == 16
                    && self.hero == Hero::CaoCao
                    && node == Node::Boss
                    && (!self.has_expanded_history_rules() || self.battle.as_ref().is_some_and(|b|
                        b.foes.first().is_some_and(|f| f.id == "yuanshao")))
                {
                    msg.push_str(match self.wuchao_plan {
                        Some(WuchaoPlan::RaidPending) => "；乌巢夜袭前线兑现：亲卫失去8点体力并虚弱2层",
                        Some(WuchaoPlan::FortifyPending) => "；乌巢守粮前线兑现：我军护甲+10",
                        Some(WuchaoPlan::DeclinePending) => "；乌巢放任前线代价：敌方亲卫武勇+2、护甲+8",
                        _ => "",
                    });
                }
                if self.has_expanded_history_rules() && self.floor == 16
                    && self.hero == Hero::CaoCao && node == Node::Boss
                    && self.battle.as_ref().is_some_and(|b|
                        b.foes.first().is_some_and(|f| f.id == "dongzhuo"))
                {
                    msg.push_str(match self.wuchao_plan {
                        Some(WuchaoPlan::RaidPending) => "；乌巢夜袭前线兑现：董卓损8体力并虚弱2层",
                        Some(WuchaoPlan::FortifyPending) => "；乌巢固守粮道：我军护甲+10，实际出牌且保持12护甲可反制暴政掠金",
                        Some(WuchaoPlan::DeclinePending) => "；乌巢失机：董卓武勇+2、护甲+8",
                        _ => "",
                    });
                }
                if self.difficulty.is_some() && self.floor == 19
                    && self.hero == Hero::CaoCao
                    && (!self.has_expanded_history_rules() || node == Node::Battle)
                {
                    msg.push_str(match self.wuchao_plan {
                        Some(WuchaoPlan::RaidResolved) => "；乌巢夜袭余威：舰队敌前锋虚弱2层",
                        Some(WuchaoPlan::FortifyResolved) => "；乌巢守粮军需：入阵战船掩护+4",
                        Some(WuchaoPlan::DeclineResolved) => "；乌巢失机：入阵战船耐久-2",
                        _ => "",
                    });
                }
                if previous_chibi != self.chibi_plan {
                    let outcome = match self.chibi_plan {
                        Some(ChibiPlan::FireBattleResolved) =>
                            "；赤壁东风：敌前锋受火攻易伤，己方火势可用防御扑灭",
                        Some(ChibiPlan::FleetBattleResolved) =>
                            "；赤壁稳守：我军获12护甲，敌前锋虚弱",
                        Some(ChibiPlan::DeclineBattleResolved) =>
                            "；赤壁失机：敌前锋获12护甲",
                        Some(ChibiPlan::FireSettled) =>
                            "；赤壁后勤债务兑现：军资最多减少12金",
                        Some(ChibiPlan::FleetSettled) =>
                            "；舰队保全：第四幕首战额外获6护甲",
                        Some(ChibiPlan::DeclineSettled) =>
                            "；失机后果：第四幕敌前锋武勇+1",
                        _ => "",
                    };
                    msg.push_str(outcome);
                }
                if awaiting_wuchao {
                    let explanation = match self.wuchao_plan {
                        Some(WuchaoPlan::RaidResolved) => "；乌巢夜袭兑现：敌前锋受损且失甲，己方暴露易伤1",
                        Some(WuchaoPlan::FortifyResolved) => "；乌巢守粮兑现：本战额外获得12护甲",
                        Some(WuchaoPlan::DeclineResolved) => "；乌巢未备军粮：敌前锋获得12护甲",
                        _ => "",
                    };
                    msg.push_str(explanation);
                }
            }

            Node::Camp => self.stage = Stage::Camp,
            Node::Market => {
                self.market = self.pick_reward_cards();
                self.shop_relic = self.select_relic();
                self.stage = Stage::Market;
            }
            Node::Story => {
                for card in &mut self.deck {
                    if card.id == "quest_tulu" {
                        card.quest_progress = card.quest_progress.saturating_add(1);
                        if card.quest_progress >= 3 {
                            card.id = "quest_resolved".into();
                            card.quest_progress = 0;
                        }
                    }
                }
                self.event_id = self.random(12) as u8;
                // The literary ledger is deterministic for any saved seed and visited flags.
                // Original generic chance events remain when no eligible authored beat exists.
                let raw_act = self.floor.saturating_sub(1) / self.campaign_rows();
                self.lore_current = if self.has_expanded_history_rules() {
                    lore::next_expanded_beat(self.hero, raw_act, &self.lore_flags, &self.lore_seen)
                } else {
                    lore::next_beat(self.hero, raw_act.min(2), &self.lore_flags, &self.lore_seen)
                }.map(|beat| beat.id.to_owned());
                self.stage = Stage::Story;
            },
        }
        Ok(msg)
    }
    fn target_index(&self, requested: usize) -> Result<usize, String> {
        let battle = self.battle.as_ref().ok_or("当前不在战斗中")?;
        let idx = requested.checked_sub(1).ok_or("目标编号从1开始")?;
        if battle.foes.get(idx).is_none_or(|f| f.hp <= 0) {
            Err("无效目标：敌军不存在或已阵亡".into())
        } else { Ok(idx) }
    }


    fn record_metric(&mut self, action: impl Fn(&mut CombatCounters)) {
        action(&mut self.telemetry.totals);
        action(&mut self.telemetry.current_turn);
    }

    fn capture_turn_metrics(&mut self, completed: bool) {
        let Some(b) = &self.battle else { return };
        let turn=b.turn;
        let troop_hp=b.troops_hp;
        if completed {
            self.record_metric(|c| c.turns_completed = c.turns_completed.saturating_add(1));
        }
        let entry=TurnTelemetry {
            floor: self.floor, turn, completed,
            hero_hp_after: self.hp, troop_hp_after: troop_hp,
            counters: std::mem::take(&mut self.telemetry.current_turn),
        };
        self.telemetry.recent_turns.push(entry);
        if self.telemetry.recent_turns.len()>MAX_RECENT_TURN_METRICS {
            self.telemetry.recent_turns.remove(0);
        }
    }

    fn power_stacks(&self, id: PowerId) -> i32 {
        self.battle.as_ref().map_or(0, |b|
            b.powers.iter().find(|p| p.id == id).map_or(0, |p| p.stacks))
    }
    fn gain_power(&mut self, id: PowerId, stacks: i32) {
        if stacks <= 0 { return; }
        // A power already at cap has no proposed delta. Do not consume
        // listeners on an effect that could not change the actual state.
        let capacity=(99-self.power_stacks(id)).max(0);
        if capacity==0 {return;}
        let proposed=stacks.min(capacity);
        let Some(adjusted)=self.preflight_event(
            EventKind::PowerGained,id.key(),"hero",proposed) else {return;};
        // An external Replace can exceed remaining room; only actual gain is
        // journalled, and the power never exceeds its original cap.
        let gain=adjusted.min(capacity);
        let applied = {
            let b = self.battle.as_mut().expect("battle");
            if let Some(existing) = b.powers.iter_mut().find(|p| p.id == id) {
                let gained = gain.min(99 - existing.stacks);
                existing.stacks += gained;
                gained
            } else {
                let gained = gain.min(99);
                b.powers.push(PowerStack { id, stacks: gained });
                gained
            }
        };
        if applied > 0 {
            self.combat_event(EventKind::PowerGained, id.name(), applied, None);
        }
    }
    fn trigger_granary(&mut self) {
        let stacks = self.power_stacks(PowerId::GranarySupport);
        if stacks == 0 { return; }
        let b = self.battle.as_mut().expect("battle");
        if b.troops_hp == 0 { return; }
        let restored = (40 - b.troops_hp).max(0).min(stacks * 4);
        b.troops_hp += restored;
        if restored > 0 {
            self.combat_event(EventKind::PowerTriggered, "granary_support", restored, None);
        }
    }


    /// Resolve a proposed status or enemy-damage delta BEFORE settlement.
    /// Each consumed rule writes its own audit event in deterministic order.
    /// The proposal is NOT the post-block DamageDealt event stored in the journal.
    fn preflight_event(&mut self, kind:EventKind, source:&str, target:&str, amount:i32) -> Option<i32> {
        if amount<=0 {return None;}
        let proposed=CombatEvent{
            seq:0,kind,
            source:source.into(),amount,target:Some(target.into()),
        };
        let outcome=self.battle.as_mut().expect("battle").reactions.resolve(&proposed);
        for step in &outcome.steps {
            if step.cancelled || step.after==0 {
                self.combat_event(EventKind::EventCountered,&step.listener_id,step.before,
                    Some(target.into()));
            } else if step.after!=step.before {
                self.combat_event(EventKind::EventReplaced,&step.listener_id,
                    step.before-step.after,Some(target.into()));
            }
        }
        (!outcome.cancelled && outcome.amount>0).then_some(outcome.amount)
    }
    fn preflight_status(&mut self, status:&str, target:&str, amount:i32) -> Option<i32> {
        self.preflight_event(EventKind::StatusApplied,status,target,amount)
    }

    /// Saturating hero-debuff application after all registered observers have
    /// had an opportunity to cancel, reduce or replace the incoming duration.
    fn apply_hero_status(&mut self, status: &str, amount: u8) {
        if !matches!(status,"weak"|"vulnerable") {return;}
        // Status already capped: no effect is proposed, therefore an
        // untriggered one-shot listener must not lose a charge.
        let saturated=self.battle.as_ref().is_some_and(|b|match status {
            "weak"=>b.weak==u8::MAX,
            "vulnerable"=>b.vulnerable==u8::MAX,
            _=>false,
        });
        if saturated {return;}
        let Some(amount)=self.preflight_status(status,"hero",i32::from(amount)) else {return;};
        let amount=amount.clamp(0,255) as u8;
        let applied = {
            let b = self.battle.as_mut().expect("battle");
            match status {
                "weak" => {
                    let before = b.weak;
                    b.weak = b.weak.saturating_add(amount);
                    b.weak - before
                }
                "vulnerable" => {
                    let before = b.vulnerable;
                    b.vulnerable = b.vulnerable.saturating_add(amount);
                    b.vulnerable - before
                }
                _ => unreachable!("status prevalidated"),
            }
        };
        if applied>0 {
            self.combat_event(EventKind::StatusApplied,status,i32::from(applied),
                Some("hero".into()));
        }
    }

    /// Enemy debuffs, including potion applications, use the SAME interception
    /// stack. A missing or defeated target must not consume a reaction charge.
    fn apply_foe_status(&mut self, idx: usize, status: &str, amount: i32) {
        if !matches!(status,"poison"|"weak"|"vulnerable")
            || self.battle.as_ref().is_none_or(|b|
                b.foes.get(idx).is_none_or(|foe|foe.hp<=0)) {return;}
        let exhausted_capacity=self.battle.as_ref().is_some_and(|b| {
            let foe=&b.foes[idx];
            match status {
                "poison"=>foe.poison>=9999,
                "weak"=>foe.weak==u8::MAX,
                "vulnerable"=>foe.vulnerable==u8::MAX,
                _=>false,
            }
        });
        // Reserve the rule for the next *effective* status application.
        if exhausted_capacity {return;}
        let target=format!("foe:{idx}");
        let Some(amount)=self.preflight_status(status,&target,amount) else {return;};
        let actual = {
            let b = self.battle.as_mut().expect("battle");
            let foe=&mut b.foes[idx];
            match status {
                "poison" => {
                    let old=foe.poison;
                    foe.poison=foe.poison.saturating_add(amount).min(9999);
                    foe.poison-old
                }
                "weak" => {
                    let old=foe.weak;
                    foe.weak=foe.weak.saturating_add(amount.min(255) as u8);
                    i32::from(foe.weak-old)
                }
                "vulnerable" => {
                    let old=foe.vulnerable;
                    foe.vulnerable=foe.vulnerable.saturating_add(amount.min(255) as u8);
                    i32::from(foe.vulnerable-old)
                }
                _ => unreachable!("status prevalidated"),
            }
        };
        if actual>0 {
            self.combat_event(EventKind::StatusApplied,status,actual,Some(target));
        }
    }


    /// Played attack cards alone inherit hero strength, weakness and class buffs.
    /// Potions and discard-triggered effects are flat, blockable damage and never
    /// inherit the attacker's card-only modifiers.
    fn damage_enemy(&mut self, idx: usize, base: i32) {
        let damage = {
            let b = self.battle.as_ref().expect("battle");
            let raw = base.saturating_add(b.strength)
                .saturating_add(if self.hero == Hero::GuanYu { b.momentum / 3 } else { 0 })
                .saturating_add(if self.hero == Hero::LuBu { b.fury / 4 } else { 0 })
                .max(0);
            let weakened = if b.weak > 0 { raw.saturating_mul(3) / 4 } else { raw };
            let foe = &b.foes[idx];
            if foe.vulnerable > 0 { weakened.saturating_mul(3) / 2 } else { weakened }
        };
        let actual = self.deal_enemy_damage(idx, damage, "hero");
        self.suppress_jieting_water(idx, actual);
        self.suppress_grain_raiders(idx, actual);
        self.board_naval_raiders(idx, actual);
        self.reclaim_siege_equipment(idx, actual);
        self.sever_yuanshao_escort(idx, actual);
        self.cut_yinping_supply(idx, actual);
    }

    /// Direct player attacks, including armor-piercing cards, can break the
    /// vanguard. Non-card sources (poison, potions, thorns, allies) cannot.
    fn cut_yinping_supply(&mut self, idx: usize, actual: i32) {
        // A player who focuses and defeats Deng Ai's real summoned
        // assassin severs the infiltration route and strikes the commander.
        // This cannot be farmed: dead foes cannot take damage twice, and only
        // the fifth-act alternate boss encounter offers this chain.
        // Poison ticks, troop attacks and passive reflections do not count
        // as the player's direct raid against the vanguard.
        let commander = if actual > 0 && self.difficulty.is_some()
            && self.floor == 40 && self.last_node == Some(Node::Boss)
        {
            self.battle.as_ref().and_then(|b| {
                if b.foes[idx].id != "assassin" || b.foes[idx].hp > 0 {
                    return None;
                }
                b.foes.iter().position(|foe| foe.id == "dengai" && foe.hp > 0)
            })
        } else { None };
        // Recover stolen supplies when the player personally defeats the
        // exposed escort, even if the commander has already fallen or the
        // supply-cut counterstrike cannot damage him. This is a distinct
        // player objective from counterattacking Deng Ai. A dead raider
        // cannot be defeated again, so the payout remains one-shot.
        let recoverable = if actual > 0 && self.difficulty.is_some()
            && self.floor == 40 && self.last_node == Some(Node::Boss)
        {
            self.battle.as_ref().and_then(|battle| {
                let raider = battle.foes.get(idx)?;
                if raider.id != "assassin" || raider.hp > 0 || raider.vulnerable == 0
                    || !battle.foes.iter().any(|foe| foe.id == "dengai")
                { return None; }
                // The 80-entry battle window is only a UI/debug trace.
                // It can evict a real levy long before a patient player
                // finally defeats the escort. New campaigns persist a full,
                // encounter-scoped event archive: consult that authoritative
                // record for the recoverable amount instead of silently
                // denying the player's earned reward after a long fight.
                // Legacy saves with no archive retain their bounded window;
                // they cannot ordinarily contain the new Deng Ai encounter.
                let levy = if let Some(history) = &self.event_history {
                    history.iter().rev().find(|record|
                        record.encounter == self.telemetry.totals.battles_started
                            && record.floor == self.floor
                            && record.event.kind == EventKind::EnemyTechnique
                            && record.event.source == "yinping_raider_escort_levy"
                    ).map(|record| record.event.amount)
                } else {
                    battle.events.iter().rev().find(|event|
                        event.kind == EventKind::EnemyTechnique
                            && event.source == "yinping_raider_escort_levy"
                    ).map(|event| event.amount)
                };
                levy.map(|gold| gold.clamp(0, 5))
            }).unwrap_or(0)
        } else { 0 };
        if recoverable > 0 {
            self.gold = self.gold.saturating_add(recoverable);
            self.combat_event(EventKind::PowerTriggered,
                "yinping_escort_gold_recovered", recoverable,
                Some("gold".into()));
        }
        if let Some(boss_idx) = commander {
            // The Jieting high-ground decision exposes the pass but also
            // teaches Zhuge Liang's troops its flank. The commander gained
            // strength/armor on entry; a player who actively defeats the
            // summoned guard now turns that earlier risk into a real 8-point
            // supply-line reprisal (ordinary campaigns still deal 6).
            let counter = if self.hero == Hero::ZhugeLiang
                && self.jieting_plan == Some(JietingPlan::HillSettled)
            { 8 } else { 6 };
            let inflicted = self.deal_enemy_damage_unblockable(
                boss_idx, counter, "yinping_supply_cut");
            if inflicted > 0 {
                self.combat_event(EventKind::PowerTriggered,
                    "yinping_vanguard_broken", inflicted,
                    Some(format!("foe:{boss_idx}")));
                // Water-defense veterans reclaim their screen when the
                // player personally defeats the flanking raider. The bonus
                // is awarded only after a real commander hit and is capped
                // by the single raider's death, never by passive poison.
                if self.hero == Hero::ZhugeLiang
                    && self.jieting_plan == Some(JietingPlan::WaterSettled)
                {
                    self.battle.as_mut().expect("active Deng Ai battle").block += 4;
                    self.combat_event(EventKind::PowerTriggered,
                        "jieting_yinping_water_screen", 4, Some("hero".into()));
                }
                // The troops saved at Jieting can immediately exploit a
                // severed Yinping supply route. The player must personally
                // kill a real raider and actually damage Deng Ai; passive
                // deaths and a blocked counterattack award no command.
                if self.hero == Hero::ZhugeLiang
                    && self.jieting_plan == Some(JietingPlan::RetreatSettled)
                {
                    let gained = {
                        let battle = self.battle.as_mut().expect("active Deng Ai battle");
                        let before = battle.energy;
                        battle.energy = battle.energy.saturating_add(1).min(5);
                        battle.energy - before
                    };
                    if gained > 0 {
                        self.combat_event(EventKind::PowerTriggered,
                            "jieting_yinping_retreat_command", gained,
                            Some("hero".into()));
                    }
                }
            }
        }
    }

    /// Direct player attacks that defeat the final siege defender
    /// recover a command point for the next breach. Poison, potions,
    /// troop damage and passive thorns do not earn the player's reward.
    /// The final defender dies once, so the refund cannot be farmed.
    fn reclaim_siege_equipment(&mut self, idx: usize, actual: i32) {
        if actual <= 0 || self.difficulty.is_none() || self.floor != 4
            || self.last_node != Some(Node::Battle)
            || !self.battle.as_ref().is_some_and(|b|
                b.siege_gate_hp.is_some() && b.foes.get(idx).is_some_and(|f| f.hp == 0)
                    && b.foes.iter().all(|f| f.hp == 0))
        { return; }
        let restored = {
            let b = self.battle.as_mut().expect("siege battle");
            let before = b.energy;
            // Never *reduce* an already larger energy pool to the rebate
            // cap. Above five, the player gets no additional energy but
            // keeps every point earned by earlier legal card effects.
            if before < 5 { b.energy = b.energy.saturating_add(1); }
            b.energy - before
        };
        if restored > 0 {
            self.combat_event(EventKind::PowerTriggered, "siege_engine_reclaimed",
                restored, Some("gate".into()));
        }
    }

    /// A paid player attack against Yuan Shao's coalition officer can sever
    /// the supply line, open the commander for follow-up damage and prevent
    /// any new second-phase officer. Non-card sources can kill the officer
    /// but never receive this active breach bonus.
    fn sever_yuanshao_escort(&mut self, idx: usize, actual: i32) {
        if actual <= 0 || self.difficulty.is_none() || self.floor != 16
            || self.last_node != Some(Node::Boss)
        { return; }
        let commander = self.battle.as_ref().and_then(|b| {
            if b.foes.get(idx).is_none_or(|f| f.id != "officer" || f.hp > 0) {
                return None;
            }
            b.foes.iter().position(|f| f.id == "yuanshao" && f.hp > 0)
        });
        if let Some(boss_idx) = commander {
            let broken = {
                let b = self.battle.as_mut().expect("coalition");
                let boss = &mut b.foes[boss_idx];
                let removed = boss.block.min(6);
                boss.block -= removed;
                removed
            };
            self.apply_foe_status(boss_idx, "vulnerable", 3);
            self.combat_event(EventKind::PowerTriggered,
                "yuanshao_escort_severed", broken + 1,
                Some(format!("foe:{boss_idx}")));
        }
    }

    /// In the third-act water-land crossing, direct attacks may guard the
    /// fleet as well as defeat the enemy: a hit pins down an enemy skiff,
    /// and a direct kill frees a crew to repair the hull. Passive poison,
    /// troop damage and thorns cannot earn these player-led countermeasures.
    /// The same durable convoy fields are intentionally reused for fleet
    /// durability/cover; old saves and unrelated stage rules are unaffected.
    /// Only direct player attacks can pin down a grain raider and reclaim
    /// provisions on its defeat. Automatic allies, poison and potions do not
    /// receive a player-led escort reward.
    fn suppress_grain_raiders(&mut self, idx: usize, actual: i32) {
        if actual <= 0 || self.difficulty.is_none() || self.floor != 2
            || self.last_node != Some(Node::Battle)
            || !self.battle.as_ref().is_some_and(|b| b.convoy_hp.is_some())
        { return; }
        let (cover, recovered) = {
            let b = self.battle.as_mut().expect("grain convoy");
            let before = b.convoy_cover.unwrap_or(0);
            let after = before.saturating_add(2).min(8);
            b.convoy_cover = Some(after);
            let recovered = if b.foes[idx].hp == 0 {
                let cargo = b.convoy_hp.as_mut().expect("grain cargo");
                let old = *cargo;
                *cargo = cargo.saturating_add(2).min(12);
                *cargo - old
            } else { 0 };
            (after - before, recovered)
        };
        if cover > 0 {
            self.combat_event(EventKind::PowerTriggered, "grain_raider_suppressed",
                i32::from(cover), Some("convoy".into()));
        }
        if recovered > 0 {
            self.combat_event(EventKind::PowerTriggered, "grain_provisions_recaptured",
                i32::from(recovered), Some("convoy".into()));
        }
    }

    fn board_naval_raiders(&mut self, idx: usize, actual: i32) {
        if actual <= 0 || self.difficulty.is_none() || self.floor != 19
            || self.last_node != Some(Node::Battle)
            || !self.battle.as_ref().is_some_and(|b| b.convoy_hp.is_some())
        { return; }
        let (cover, repaired) = {
            let battle = self.battle.as_mut().expect("naval battle");
            let old_cover = battle.convoy_cover.unwrap_or(0);
            let new_cover = old_cover.saturating_add(2).min(8);
            battle.convoy_cover = Some(new_cover);
            let repaired = if battle.foes[idx].hp == 0 {
                let hull = battle.convoy_hp.as_mut().expect("ship hull");
                let previous = *hull;
                *hull = hull.saturating_add(2).min(12);
                *hull - previous
            } else { 0 };
            (new_cover - old_cover, repaired)
        };
        if cover > 0 {
            self.combat_event(EventKind::PowerTriggered, "naval_boarding_cover",
                i32::from(cover), Some("fleet".into()));
        }
        if repaired > 0 {
            self.combat_event(EventKind::PowerTriggered, "naval_boarding_repair",
                i32::from(repaired), Some("fleet".into()));
        }
    }

    /// Only real player attack damage pins down Jieting water raiders.
    /// Standard and piercing attacks share the same cover cap and event trail;
    /// poison ticks, potions, and other passive damage do not trigger this.
    fn suppress_jieting_water(&mut self, idx: usize, actual: i32) {
        // The high ground controls raider routes only inside a real Jieting
        // water encounter, never in ordinary combat or legacy campaigns.
        if actual > 0 && self.difficulty.is_some()
            && self.hero == Hero::ZhugeLiang
            && (26..=32).contains(&self.floor)
            && self.jieting_plan == Some(JietingPlan::HillResolved)
            && self.battle.as_ref().is_some_and(|b|
                b.convoy_hp.is_some() && b.convoy_cover.is_some())
        {
            let (gained, recovered) = {
                let b = self.battle.as_mut().expect("battle");
                let old = b.convoy_cover.unwrap_or(0);
                let next = old.saturating_add(2).min(8);
                b.convoy_cover = Some(next);
                // Only a player attack that ACTUALLY defeats a raider can
                // recapture its diverted water. No round-end poison or ally
                // attack may claim the same supply. Saturate at the original 12.
                let recovered = if b.foes[idx].hp == 0 {
                    if let Some(water) = b.convoy_hp.as_mut() {
                        let prior = *water;
                        *water = water.saturating_add(4).min(12);
                        *water - prior
                    } else { 0 }
                } else { 0 };
                (next - old, recovered)
            };
            if gained > 0 {
                self.combat_event(EventKind::PowerTriggered, "jieting_hill_suppression",
                    i32::from(gained), Some("water".into()));
            }
            if recovered > 0 {
                self.combat_event(EventKind::PowerTriggered, "jieting_hill_recaptured_wells",
                    i32::from(recovered), Some("water".into()));
            }
        }
    }

    /// Flat non-attack damage retains armor, defeat and power-trigger semantics,
    /// but cannot borrow hero strength, weakness or foe vulnerability.
    fn damage_enemy_fixed(&mut self, idx: usize, amount: i32, source: &str) {
        self.deal_enemy_damage(idx, amount.max(0), source);
    }

    /// Central settlement for every damage source that targets an enemy.
    /// Piercing, poison and thorns bypass armor; all other sources consume
    /// armor first. A defeated enemy cannot take damage or die twice.
    fn settle_foe_damage(&mut self, idx: usize, damage: i32, source: &str, ignores_block: bool) -> i32 {
        // Dead targets never consume a charge. Active reactions see the raw hit
        // before armor, so cancelling a hit cannot secretly strip enemy block.
        if self.battle.as_ref().expect("battle").foes[idx].hp <= 0 { return 0; }
        let damage = if damage > 0 {
            self.preflight_event(EventKind::DamageDealt,source,&format!("foe:{idx}"),damage)
                .unwrap_or(0)
        } else { 0 };
        let new_history_rules = self.has_expanded_history_rules();
        let (actual, killed, ambush_shattered) = {
            let b = self.battle.as_mut().expect("battle");
            let foe = &mut b.foes[idx];
            if foe.hp <= 0 { return 0; }
            let incoming = damage.max(0);
            let blocked = if ignores_block { 0 } else { incoming.min(foe.block) };
            foe.block -= blocked;
            let first_ambush_break = idx == 0 && blocked > 0 && foe.block == 0
                && self.difficulty.is_some() && self.floor == 3
                && self.last_node == Some(Node::Battle)
                && !b.ambush_armor_broken;
            // The advertised player-led ambush counter requires an actual
            // player attack for both the tactical effect and the bounty.
            // Automatic troops or potions may break armor but cannot
            // manufacture the player's historical counterattack reward.
            let ambush_shattered = first_ambush_break && source == "hero";
            if first_ambush_break && (!new_history_rules || ambush_shattered) {
                b.ambush_armor_broken = true;
            }
            let actual = foe.hp.min(incoming.saturating_sub(blocked));
            foe.hp -= actual;
            (actual, actual > 0 && foe.hp == 0, ambush_shattered && foe.hp > 0)
        };
        self.combat_event(EventKind::DamageDealt, source, actual, Some(format!("foe:{idx}")));
        if ambush_shattered {
            self.apply_foe_status(idx, "weak", 2);
            self.combat_event(EventKind::PowerTriggered, "ambush_vanguard_reeling", 2,
                Some(format!("foe:{idx}")));
        }
        if killed {
            self.combat_event(EventKind::FoeDefeated, source, 1, Some(format!("foe:{idx}")));
        }
        actual
    }

    fn deal_enemy_damage(&mut self, idx: usize, damage: i32, source: &str) -> i32 {
        self.settle_foe_damage(idx, damage, source, false)
    }

    fn deal_enemy_damage_unblockable(&mut self, idx: usize, damage: i32, source: &str) -> i32 {
        self.settle_foe_damage(idx, damage, source, true)
    }
    fn assault_gate(&mut self) -> Result<String, String> {
        if self.stage != Stage::Combat { return Err("仅攻城战斗中可破门".into()); }
        let b = self.battle.as_mut().ok_or("当前没有战斗")?;
        let hp = b.siege_gate_hp.ok_or("当前并非攻城关卡")?;
        if b.energy < SIEGE_ASSAULT_COST { return Err(format!("破门需要{SIEGE_ASSAULT_COST}点军令")); }
        b.energy -= SIEGE_ASSAULT_COST;
        // Players can rush the gate under fire or first eliminate the
        // defenders to double down on the breach. This creates a real
        // target-order choice without creating a second combat objective.
        let breach = b.siege_breach_damage();
        let remaining = hp.saturating_sub(breach);
        b.siege_gate_hp = Some(remaining);
        let actual = hp - remaining;
        self.combat_event(EventKind::DamageDealt, "siege_gate", i32::from(actual), Some("gate".into()));
        if remaining == 0 { Ok(format!("城门已破！{}", self.win_battle())) }
        else { Ok(format!("攻城破门{actual}点{}，城门剩余{remaining}/{SIEGE_GATE_MAX_HP}耐久。",
            if breach == 6 { "（守军溃散，攻城加速）" } else { "" })) }
    }
    fn defeated(&self) -> bool {
        self.battle.as_ref().is_some_and(|b| b.siege_gate_hp.is_none() && b.foes.iter().all(|f| f.hp <= 0))
    }

    fn select_relic(&mut self) -> Option<String> {
        let available: Vec<&str> = items::RELICS.iter().map(|(id, _)| *id)
            .filter(|id| !self.relic_history.iter().any(|r| r == *id)).collect();
        if available.is_empty() { None }
        else { Some(available[self.random(available.len())].to_string()) }
    }
    fn grant_relic(&mut self) {
        if let Some(id) = self.select_relic() {
            if id == "厚甲" { self.max_hp += 8; self.hp += 8; }
            self.relic_history.push(id.clone());
            self.relics.push(id);
        } else {
            self.gold += 50;
        }
    }
    /// Combined passive healing per victory (神医、百草、济世仁心).
    /// The long campaign keeps the early recovery budget, then reduces
    /// stacked healing by act. Active cards, potions, camp and boss HP growth
    /// are independent. Baseline rules have no combined limit.
    pub fn victory_recovery_cap(&self) -> Option<i32> {
        if !self.has_expanded_history_rules() { return None; }
        let act = usize::from((self.floor.saturating_sub(1) / self.campaign_rows()).min(4));
        Some([16, 14, 12, 10, 8][act])
    }

    fn passive_victory_recovery(&self) -> i32 {
        let total = 6 * i32::from(self.relics.iter().any(|r| r == "神医"))
            + 2 * i32::from(self.relics.iter().any(|r| r == "百草"))
            + 8 * i32::from(self.boons.iter().any(|id| id == "renewal"));
        total.min(self.victory_recovery_cap().unwrap_or(i32::MAX))
    }

    fn win_battle(&mut self) -> String {
        // Emit a final boundary while the battle journal still exists.
        // Legacy archives without this marker remain readable, but cannot be
        // certified as sealed by the event-only projection.
        self.combat_event(EventKind::BattleEnded, "victory", 1, None);
        let node = self.last_node.unwrap_or(Node::Battle);
        self.record_metric(|c| c.battles_won = c.battles_won.saturating_add(1));
        self.capture_turn_metrics(false);
        // Save cargo preservation before clearing the battle, rewarding actual protection.
        let convoy_hp = self.battle.as_ref().and_then(|b| b.convoy_hp);
        // The ambush bounty requires breaking the vanguard shield before victory.
        // Poison bypass, zero-block snapshots and shield regeneration cannot forge the counterattack history.
        let ambush_countered = self.difficulty.is_some() && self.floor == 3
            && node == Node::Battle && self.battle.as_ref().is_some_and(|b|
                b.ambush_armor_broken);
        self.battle = None;
        let payout = match node { Node::Boss => 100, Node::Elite => 60, _ => 24 + self.random(15) as i32 };
        let payout = payout.saturating_sub(self.difficulty.map_or(0, Difficulty::supply_toll));
        let payout = if self.has_expanded_history_rules() && self.floor > 24 && self.gold >= 900 {
            (payout / 2).max(10)
        } else {
            payout
        };
        self.gold += payout;
        let convoy_note = if let Some(hp) = convoy_hp {
            let bonus = i32::from(hp) * 2; // Never more than 24, once per victory.
            self.gold += bonus;
            format!("保住{}{hp}/12，额外获得{bonus}金，",
                if self.difficulty.is_some() && self.floor == 19 { "战船" }
                else if (26..=32).contains(&self.floor) && self.hero == Hero::ZhugeLiang { "水源" }
                else { "粮车" })
        } else {
            String::new()
        };
        let ambush_note = if ambush_countered {
            self.gold += 16;
            "伏击反制成功，额外获得16金，"
        } else { "" };
        if self.relics.iter().any(|r| r == "铜雀") { self.gold += 12; }
        let recovery = self.passive_victory_recovery();
        self.hp = self.hp.saturating_add(recovery).min(self.max_hp);
        if node == Node::Elite || node == Node::Boss {
            self.grant_relic();
            if node == Node::Boss {
                self.max_hp += 5;
                self.hp = (self.hp + 5).min(self.max_hp);
            }
        }
        let chance = if self.relics.iter().any(|r| r == "药囊") { 60 } else { 32 };
        if self.potions < 3 && self.random(100) < chance {
            let pool = ["healing", "fire", "shield", "energy", "poison", "strength", "insight", "weak", "cleanse", "blood"];
            let potion = pool[self.random(pool.len())];
            self.potion_bag.push(potion.into());
            self.potions = self.potion_bag.len() as u8;
        }
        if self.floor >= self.campaign_max_floor() {
            self.victories = self.victories.saturating_add(1);
            self.stage = Stage::Won;
            return if self.difficulty.is_some() { "三军凯旋！五幕征程全部通关。".into() } else { "三军凯旋！三幕征程全部通关。".into() };
        }
        self.rewards = self.pick_reward_cards();
        self.stage = Stage::Reward;
        format!("战斗胜利！获得{payout}金，{convoy_note}{ambush_note}选择一张战利品，或输入 choose 0 跳过。")
    }
    /// Keep the read-only card picker and the authoritative resolver in sync.
    fn eligible_pile_card(card: &Card, attack_only: bool) -> bool {
        card_spec(&card.id).is_some_and(|spec| {
            !matches!(spec.effect, Effect::Unplayable | Effect::CopyDiscard)
                && (!attack_only || Self::attack_effect(spec.effect))
        })
    }

    /// Returns legal 1-based secondary choices, top of pile first, for a hand card.
    /// None means this card needs no secondary choice. Reading never changes RNG or the save.
    pub fn secondary_choices(&self, hand_number: usize)
        -> Result<Option<Vec<(usize, Card)>>, String>
    {
        let b = self.battle.as_ref().ok_or("当前不在战斗中")?;
        let idx = hand_number.checked_sub(1).ok_or("手牌编号从1开始")?;
        let card = b.hand.get(idx).ok_or("无效手牌编号")?;
        let spec = card_spec(&card.id).ok_or("未知卡牌")?;
        let (pile, attack_only) = match spec.effect {
            Effect::TutorAttack => (&b.draw, true),
            Effect::CopyDiscard => (&b.discard, false),
            _ => return Ok(None),
        };
        Ok(Some(pile.iter().rev().enumerate()
            .filter(|(_, card)| Self::eligible_pile_card(card, attack_only))
            .map(|(idx, card)| (idx + 1, card.clone())).collect()))
    }

    /// Pile choices use 1-based visual order, top first.
    fn choose_pile_card(cards: &[Card], selection: Option<usize>, attack_only: bool)
        -> Result<Option<usize>, String>
    {
        if let Some(number) = selection {
            let idx = number.checked_sub(1)
                .and_then(|n| cards.len().checked_sub(n+1))
                .ok_or("选牌编号超出当前牌堆")?;
            if !Self::eligible_pile_card(&cards[idx], attack_only) {
                return Err("所选卡牌不符合检索条件".into());
            }
            Ok(Some(idx))
        } else {
            Ok(cards.iter().rposition(|card| Self::eligible_pile_card(card, attack_only)))
        }
    }

    /// Temporary copies and generated cards leave combat when used or on turn end.
    fn add_temporary_to_hand(&mut self, card: Card, kind: EventKind) -> bool {
        let id = card.id.clone();
        let b = self.battle.as_mut().expect("battle");
        if b.hand.len() >= 10 { return false; }
        b.hand.push(Card { temporary: true, ..card });
        self.combat_event(kind,&id,1,Some("hero".into()));
        true
    }

    fn play(&mut self, index: usize, target: usize, selection: Option<usize>) -> Result<String, String> {
        let b = self.battle.as_ref().ok_or("当前不在战斗中")?;
        let block_before = b.block;
        let cover_before = b.convoy_cover.unwrap_or(0);
        let water_before = b.convoy_hp.unwrap_or(0);
        let event_before = b.event_seq;
        let hand_idx = index.checked_sub(1).ok_or("手牌编号从1开始")?;
        let card = b.hand.get(hand_idx).ok_or("无效手牌编号")?.clone();
        let spec = card_spec(&card.id).ok_or("未知卡牌")?;
        if matches!(spec.effect, Effect::Unplayable) { return Err("这张牌无法打出".into()); }
        // X cards spend all available energy. Swift never discounts an X cost.
        let cost = if spec.cost == -1 { b.energy } else if card.enchantment.as_deref() == Some("迅捷") {
            (spec.cost - 1).max(0)
        } else { spec.cost };
        if b.energy < cost { return Err("军令不足".into()); }
        if self.has_expanded_history_rules()
            && let Effect::BloodPrice(loss, _) = spec.effect
            && self.hp <= loss
        {
            return Err(format!("血价需要支付{loss}点体力并存活，当前体力不足"));
        }
        let requires_target = matches!(
            spec.effect, Effect::Hit(_) | Effect::HitDraw(_, _) | Effect::HitTwice(_)
                | Effect::Poison(_) | Effect::HitWeak(_, _) | Effect::HitVulnerable(_, _)
                | Effect::MomentumStrike(_) | Effect::SchemeStrike(_) | Effect::ComboStrike(_)
                | Effect::CommandStrike(_) | Effect::FuryStrike(_) | Effect::BloodPrice(_, _)
                | Effect::Leech(_) | Effect::HitPoison(_, _) | Effect::Pierce(_)
                | Effect::DiscardStrike(_) | Effect::XHit(_)
        );
        // A failed pile choice never spends energy or consumes a card.
        let chosen = match spec.effect {
            Effect::TutorAttack => Self::choose_pile_card(&b.draw, selection, true)?,
            Effect::CopyDiscard => Self::choose_pile_card(&b.discard, selection, false)?,
            _ => {
                if selection.is_some() { return Err("此卡牌不需要副选项编号".into()); }
                None
            }
        };
        let target_idx = if requires_target { Some(self.target_index(target)?) } else { None };
        {
            let b = self.battle.as_mut().expect("battle");
            b.energy -= cost;
            b.hand.remove(hand_idx);
        }
        self.record_metric(|c| c.cards_played = c.cards_played.saturating_add(1));
        self.combat_event(EventKind::CardPlayed, &card.id, cost, None);
        let bonus = if card.upgraded { 3 } else { 0 }
            + if card.enchantment.as_deref() == Some("锐锋") { 3 } else { 0 };
        match spec.effect {
            Effect::Hit(n) => self.damage_enemy(target_idx.expect("target"), n + bonus),
            Effect::HitDraw(n, draw) => {
                self.damage_enemy(target_idx.expect("target"), n + bonus);
                self.draw_cards(draw);
            }
            Effect::HitTwice(n) => {
                for _ in 0..2 { self.damage_enemy(target_idx.expect("target"), n + bonus); }
            }
            Effect::All(n) => {
                let count = self.battle.as_ref().expect("battle").foes.len();
                let extra = if self.relics.iter().any(|r| r == "朱雀") { 3 } else { 0 }
                    + if self.boons.iter().any(|id| id == "flaming_sky") { 4 } else { 0 };
                for i in 0..count {
                    if self.battle.as_ref().expect("battle").foes[i].hp > 0 {
                        self.damage_enemy(i, n + bonus + extra);
                    }
                }
            }
            Effect::Guard(n) => self.battle.as_mut().expect("battle").block += n + bonus,
            Effect::GuardEnergy(n) => {
                let b = self.battle.as_mut().expect("battle");
                b.block += n + bonus;
                b.energy += 1;
            }
            Effect::Poison(n) =>
                self.apply_foe_status(target_idx.expect("target"),"poison",n+bonus),
            Effect::Draw(n) => self.draw_cards(n + usize::from(card.upgraded)),
            Effect::Strength(n) => self.battle.as_mut().expect("battle").strength += n + i32::from(card.upgraded),
            Effect::Heal(n) => self.hp = (self.hp + n + bonus).min(self.max_hp),
            Effect::HitWeak(n, turns) => {
                let idx = target_idx.expect("target");
                self.damage_enemy(idx, n + bonus);
                self.apply_foe_status(idx,"weak",i32::from(turns));
            }
            Effect::HitVulnerable(n, turns) => {
                let idx = target_idx.expect("target");
                self.damage_enemy(idx, n + bonus);
                self.apply_foe_status(idx,"vulnerable",i32::from(turns));
            }
            Effect::WeakAll(turns) => {
                let count = self.battle.as_ref().expect("battle").foes.len();
                for i in 0..count { self.apply_foe_status(i,"weak",i32::from(turns)); }
            }
            Effect::ApplyVulnerable(turns) => {
                let count = self.battle.as_ref().expect("battle").foes.len();
                for i in 0..count { self.apply_foe_status(i,"vulnerable",i32::from(turns)); }
            }
            Effect::GainMomentum(n) => self.battle.as_mut().expect("battle").momentum += n + bonus,
            Effect::MomentumStrike(n) => {
                let boost = self.battle.as_ref().expect("battle").momentum * 3;
                self.damage_enemy(target_idx.expect("target"), n + bonus + boost);
                self.battle.as_mut().expect("battle").momentum = 0;
            }
            Effect::Scheme(n) => self.battle.as_mut().expect("battle").scheme += n + bonus,
            Effect::SchemeStrike(n) => {
                let boost = self.battle.as_ref().expect("battle").scheme * 4;
                self.damage_enemy(target_idx.expect("target"), n + bonus + boost);
                self.battle.as_mut().expect("battle").scheme = 0;
            }
            Effect::ComboStrike(n) => {
                let boost = self.battle.as_ref().expect("battle").combo * 3;
                self.damage_enemy(target_idx.expect("target"), n + bonus + boost);
            }
            Effect::Command(n) => self.battle.as_mut().expect("battle").command += n + bonus,
            Effect::CommandStrike(n) => {
                let boost = self.battle.as_ref().expect("battle").command * 3;
                self.damage_enemy(target_idx.expect("target"), n + bonus + boost);
                self.battle.as_mut().expect("battle").command = 0;
            }
            Effect::Fury(n) => self.battle.as_mut().expect("battle").fury += n + bonus,
            Effect::FuryStrike(n) => {
                let boost = self.battle.as_ref().expect("battle").fury * 3;
                self.damage_enemy(target_idx.expect("target"), n + bonus + boost);
                self.battle.as_mut().expect("battle").fury = 0;
            }
            Effect::BloodPrice(loss, power) => {
                let actual = loss.min((self.hp-1).max(0));
                self.hp -= actual;
                self.battle.as_mut().expect("battle").fury += actual;
                if actual > 0 {
                    self.combat_event(EventKind::DamageReceived,"blood_price",actual,Some("hero".into()));
                }
                self.damage_enemy(target_idx.expect("target"), power + bonus);
            }
            Effect::Thorns(n) => self.battle.as_mut().expect("battle").thorns += n + bonus,
            Effect::Leech(n) => {
                let idx = target_idx.expect("target");
                let before = self.battle.as_ref().expect("battle").foes[idx].hp;
                self.damage_enemy(idx, n + bonus);
                let after = self.battle.as_ref().expect("battle").foes[idx].hp;
                self.hp = (self.hp + (before - after) / 3).min(self.max_hp);
            }
            Effect::HitPoison(n, poison) => {
                let idx = target_idx.expect("target");
                self.damage_enemy(idx, n + bonus);
                self.apply_foe_status(idx,"poison",poison);
            }
            Effect::Pierce(n) => {
                let idx = target_idx.expect("target");
                let actual = self.deal_enemy_damage_unblockable(idx, n.saturating_add(bonus), "pierce");
                self.suppress_jieting_water(idx, actual);
                self.suppress_grain_raiders(idx, actual);
                // Armor-piercing is still a direct paid player attack;
                // don't deny its fleet suppression/repair counterplay.
                self.board_naval_raiders(idx, actual);
                self.reclaim_siege_equipment(idx, actual);
                self.sever_yuanshao_escort(idx, actual);
                self.cut_yinping_supply(idx, actual);
            }
            Effect::DrawEnergy(n, energy) => {
                self.battle.as_mut().expect("battle").energy += energy;
                self.draw_cards(n + usize::from(card.upgraded));
            }
            Effect::Energy(n) => self.battle.as_mut().expect("battle").energy += n + i32::from(card.upgraded),
            Effect::Companion(amount) => {
                let grain_command = self.difficulty.is_some() && self.floor == 2
                    && self.last_node == Some(Node::Battle) && self.hero == Hero::CaoCao;
                let naval_command = self.difficulty.is_some() && self.floor == 19
                    && self.last_node == Some(Node::Battle) && self.hero == Hero::CaoCao;
                let screen = {
                    let b = self.battle.as_mut().expect("battle");
                    b.troops_hp += amount + bonus;
                    b.troops_attack += (amount / 4).max(1);
                    // A paid Cao Cao logistics card can protect the actual
                    // fleet even when a defensive guard was not drawn. The
                    // passive troop attack itself never grants free cover.
                    if naval_command || grain_command {
                        if let Some(old) = b.convoy_cover {
                            let next = old.saturating_add(if grain_command { 2 } else { 4 }).min(8);
                            b.convoy_cover = Some(next);
                            next - old
                        } else { 0 }
                    } else { 0 }
                };
                if screen > 0 {
                    self.combat_event(EventKind::PowerTriggered,
                        if grain_command { "cao_grain_troop_screen" }
                        else { "cao_naval_troop_screen" },
                        i32::from(screen),
                        Some(if grain_command { "convoy" } else { "fleet" }.into()));
                }
            }
            Effect::Tactics(amount) => {
                self.battle.as_mut().expect("battle").discard_tokens += amount;
            }
            Effect::DiscardStrike(amount) => {
                self.damage_enemy(target_idx.expect("target"), amount + bonus);
            }
            Effect::XHit(per_energy) => {
                let invested=cost+i32::from(self.relics.iter().any(|r|r=="玄机炉"));
                if invested>0 {
                    self.damage_enemy(target_idx.expect("target"),
                        (per_energy + 2*i32::from(card.upgraded))*invested
                        + if card.enchantment.as_deref() == Some("锐锋") { 3 } else { 0 });
                }
            }
            Effect::XGuard(per_energy) => {
                let invested=cost+i32::from(self.relics.iter().any(|r|r=="玄机炉"));
                let amount = (per_energy + 2*i32::from(card.upgraded))*invested;
                self.battle.as_mut().expect("battle").block += amount;
            }
            Effect::TutorAttack => {
                if let Some(idx) = chosen
                    && self.battle.as_ref().expect("battle").hand.len() < 10
                {
                    let b = self.battle.as_mut().expect("battle");
                    let found = b.draw.remove(idx);
                    let id = found.id.clone();
                    b.hand.push(found);
                    self.combat_event(EventKind::CardTutored,&id,1,Some("hero".into()));
                }
            }
            Effect::CopyDiscard => {
                if let Some(idx) = chosen {
                    let found = self.battle.as_ref().expect("battle").discard[idx].clone();
                    self.add_temporary_to_hand(found,EventKind::CardCopied);
                }
            }
            Effect::Generate(id, number) => {
                for _ in 0..(number + usize::from(card.upgraded)) {
                    if !self.add_temporary_to_hand(Card::new(id),EventKind::CardGenerated) { break; }
                }
            }
            Effect::Power(id, stacks) => {
                self.gain_power(id, stacks + i32::from(card.upgraded));
            }
            Effect::Unplayable => unreachable!(),
        }
        // Defense cards protect cargo as well as the hero. Log the real gain,
        // not fictional protection when the cap has been reached.
        if matches!(spec.effect, Effect::Guard(_) | Effect::GuardEnergy(_) | Effect::XGuard(_))
            && self.battle.as_ref().is_some_and(|b|
                b.convoy_cover.is_some() && b.block > block_before)
        {
            // A Jieting guard counters one four-point water raid; ordinary
            // floor-two grain protection retains its original two-point rate.
            let fleet_battle = self.difficulty.is_some() && self.floor == 19
                && self.last_node == Some(Node::Battle);
            let water_battle = self.difficulty.is_some()
                && self.hero == Hero::ZhugeLiang
                && (26..=32).contains(&self.floor)
                && self.battle.as_ref().is_some_and(|b| b.convoy_hp.is_some());
            let gained = {
                let b = self.battle.as_mut().expect("battle");
                let old = b.convoy_cover.unwrap_or(0);
                let next = old.saturating_add(if water_battle || fleet_battle { 4 } else { 2 }).min(8);
                b.convoy_cover = Some(next);
                next - old
            };
            if gained > 0 {
                self.combat_event(EventKind::PowerTriggered,
                    if fleet_battle { "naval_guard_cover" } else { "convoy_cover" },
                    i32::from(gained), Some(if fleet_battle { "fleet" } else { "convoy" }.into()));
            }
            // Red Cliffs fire burns our own fleet on entry, but paid
            // defense may extinguish the burning rigging and recover one
            // hull point per effective guard. Cover saturates at 8, so
            // redundant guards do not mint unlimited ship repairs.
            if fleet_battle && gained > 0
                && self.chibi_plan == Some(ChibiPlan::FireBattleResolved)
            {
                let repaired = {
                    let battle = self.battle.as_mut().expect("naval battle");
                    let hull = battle.convoy_hp.as_mut().expect("naval hull");
                    let old = *hull;
                    *hull = hull.saturating_add(1).min(12);
                    *hull - old
                };
                if repaired > 0 {
                    self.combat_event(EventKind::PowerTriggered,
                        "chibi_naval_fire_contained", i32::from(repaired), Some("fleet".into()));
                }
            }
            // A retreating army can salvage abandoned water only while its
            // guards actually establish fresh cover. Capped cover cannot be
            // spammed for free supplies; the same authoritative battle state
            // drives EndTurn raids, rewards, saves and replay.
            if water_battle && gained > 0
                && self.jieting_plan == Some(JietingPlan::RetreatResolved)
            {
                let restored = {
                    let b = self.battle.as_mut().expect("battle");
                    let water = b.convoy_hp.as_mut().expect("water battle");
                    let old = *water;
                    *water = water.saturating_add(2).min(12);
                    *water - old
                };
                if restored > 0 {
                    self.combat_event(EventKind::PowerTriggered,
                        "jieting_retreat_water_salvaged", i32::from(restored),
                        Some("water".into()));
                }
            }
        }
        // Guard cards provide an explicit way to extinguish Lu Xun's campfire.
        if matches!(spec.effect, Effect::Guard(_) | Effect::GuardEnergy(_) | Effect::XGuard(_))
            && self.battle.as_ref().is_some_and(|b| b.wildfire > 0)
        {
            self.battle.as_mut().expect("battle").wildfire -= 1;
            self.combat_event(EventKind::PowerTriggered, "fire_extinguished", 1,
                Some("hero".into()));
        }
        if card.enchantment.as_deref() == Some("护身") {            self.battle.as_mut().expect("battle").block += 4;
        }
        if card.enchantment.as_deref() == Some("明悟") { self.draw_cards(1); }
        let attack = requires_target || matches!(spec.effect, Effect::All(_));
        {
            let b = self.battle.as_mut().expect("battle");
            b.played += 1;
            b.played_this_turn = b.played_this_turn.saturating_add(1);
            match self.hero {
                Hero::GuanYu if attack => b.momentum += 1,
                Hero::ZhugeLiang if !attack => b.scheme += 1,
                Hero::SunShangxiang if attack => b.combo += 1,
                Hero::CaoCao if !attack => b.command += 1,
                _ => {}
            }
        }
        // A four-card Yinping interception must break the visible escort's
        // armor when the fourth paid card resolves. Enemy armor is normally
        // cleared at the START of EndTurn; delaying this break until the
        // boss intent executes would always report zero and provide no
        // player-facing tactical value. Keep the existing EndTurn exposure
        // and counterattack, but commit the shield break at the actual
        // Game::apply(Action::Play) boundary, before another card may target
        // the now-unshielded raider. Existing save/event journals persist it.
        let yinping_armor_target = if self.difficulty.is_some() && self.floor == 40 {
            self.battle.as_ref().and_then(|b| {
                let boss = b.foes.iter().find(|f| f.id == "dengai" && f.hp > 0)?;
                if boss.phase == 0 || b.played_this_turn != 4
                    || !matches!(boss.intent, Intent::Boss(BossMove::YinpingFlank(_))) {
                    return None;
                }
                b.foes.iter().position(|f| f.id == "assassin" && f.hp > 0 && f.block > 0)
            })
        } else { None };
        if let Some(raider_idx) = yinping_armor_target {
            let broken = {
                let b = self.battle.as_mut().expect("battle");
                let foe = &mut b.foes[raider_idx];
                let broken = foe.block.min(6);
                foe.block -= broken;
                broken
            };
            if broken > 0 {
                self.combat_event(EventKind::PowerTriggered,
                    "yinping_raider_armor_broken", broken,
                    Some(format!("foe:{raider_idx}")));
            }
        }
        if self.hero == Hero::ZhugeLiang && self.battle.as_ref().expect("battle").scheme >= 3 {
            self.battle.as_mut().expect("battle").scheme -= 3;
            self.battle.as_mut().expect("battle").energy += 1;
            self.draw_cards(1);
        }
        if self.hero == Hero::SunShangxiang && attack
            && self.battle.as_ref().expect("battle").combo % 3 == 0 {
            // Combo mobility: the every-third-attack card draw now also gives
            // a small guard. This rewards active combat without raising HP.
            self.battle.as_mut().expect("battle").block += 3;
            self.record_metric(|c| {
                c.sun_combo_procs = c.sun_combo_procs.saturating_add(1);
                c.sun_combo_block = c.sun_combo_block.saturating_add(3);
            });
            self.combat_event(EventKind::PowerTriggered,"sun_combo_guard",3,None);
            let old_len=self.battle.as_ref().expect("battle").hand.len();
            self.draw_cards(1);
            let added=self.battle.as_ref().expect("battle").hand.len().saturating_sub(old_len) as u64;
            self.record_metric(|c| c.sun_combo_draws = c.sun_combo_draws.saturating_add(added));
        }
        if self.hero == Hero::CaoCao && self.battle.as_ref().expect("battle").command >= 4 {
            let b = self.battle.as_mut().expect("battle");
            b.command -= 4;
            b.block += 5;
            b.energy += 1;
            self.record_metric(|c| {
                c.command_procs = c.command_procs.saturating_add(1);
                c.command_energy = c.command_energy.saturating_add(1);
                c.command_block = c.command_block.saturating_add(5);
            });
        }
        if self.relics.iter().any(|r| r == "百战") && attack {
            self.battle.as_mut().expect("battle").strength += 1;
        }
        self.combat_event(EventKind::CardResolved,&card.id,0,None);
        let suppressed = if attack
            && self.jieting_plan == Some(JietingPlan::HillResolved)
            && self.difficulty.is_some()
            && self.hero == Hero::ZhugeLiang
            && (26..=32).contains(&self.floor)
        {
            self.battle.as_ref().and_then(|b| b.convoy_cover)
                .unwrap_or(0).saturating_sub(cover_before)
        } else { 0 };
        let recovered_water = if attack
            && self.jieting_plan == Some(JietingPlan::HillResolved)
            && self.difficulty.is_some()
            && self.hero == Hero::ZhugeLiang
            && (26..=32).contains(&self.floor)
        {
            self.battle.as_ref().and_then(|b| b.convoy_hp)
                .unwrap_or(0).saturating_sub(water_before)
        } else { 0 };
        let mut msg = format!("使用了【{}】。", card.name());
        if self.difficulty.is_some() && self.floor == 19
            && self.last_node == Some(Node::Battle)
        {
            let fleet_cover = self.battle.as_ref().and_then(|b| b.convoy_cover)
                .unwrap_or(0).saturating_sub(cover_before);
            let fleet_repair = self.battle.as_ref().and_then(|b| b.convoy_hp)
                .unwrap_or(0).saturating_sub(water_before);
            if fleet_cover > 0 {
                msg.push_str(&format!("舰队掩护+{fleet_cover}。"));
            }
            if fleet_repair > 0 {
                msg.push_str(&format!("抢修战船{fleet_repair}点（接舷驱敌或扑灭火势）。"));
            }
        }
        if self.difficulty.is_some() && self.floor == 2
            && self.last_node == Some(Node::Battle)
        {
            let gained = self.battle.as_ref().and_then(|b| b.convoy_cover)
                .unwrap_or(0).saturating_sub(cover_before);
            let recovered = self.battle.as_ref().and_then(|b| b.convoy_hp)
                .unwrap_or(0).saturating_sub(water_before);
            if gained > 0 { msg.push_str(&format!("护粮掩护+{gained}。")); }
            if recovered > 0 { msg.push_str(&format!("夺回粮车补给{recovered}点。")); }
        }
        let escort_severed = self.battle.as_ref().is_some_and(|b| b.events.iter()
            .any(|e| e.seq > event_before && e.source == "yuanshao_escort_severed"));
        if escort_severed {
            msg.push_str("截断袁绍盟军粮道：亲卫溃败，统帅失去护甲并易伤，第二阶段不能再征召亲卫。");
        }
        let siege_reclaimed = self.battle.as_ref().map_or(0, |b| b.events.iter()
            .filter(|e| e.seq > event_before && e.source == "siege_engine_reclaimed")
            .map(|e| e.amount).sum::<i32>());
        if siege_reclaimed > 0 {
            msg.push_str(&format!("击溃最后守军，收复攻城器械，军令+{siege_reclaimed}。"));
        }
        let ambush_weak = self.battle.as_ref().is_some_and(|b| b.events.iter()
            .any(|e| e.seq > event_before && e.source == "ambush_vanguard_reeling"));
        if ambush_weak {
            msg.push_str("伏兵盾阵被突破，前锋虚弱2层。");
        }
        // The commander suffers a visible consequence when a real card
        // defeats his summoned vanguard. Count only this action's combat
        // events; restored actions produce the same bounded event stream.
        let pass_cut = self.battle.as_ref().map_or(0, |b| b.events.iter()
            .filter(|e| e.seq > event_before && e.source == "yinping_supply_cut"
                && e.kind == EventKind::DamageDealt)
            .map(|e| e.amount).sum::<i32>());
        if pass_cut > 0 {
            msg.push_str(&format!("夺回阴平山道，邓艾遭反击{pass_cut}点无视护甲伤害。"));
        }
        let water_screen = self.battle.as_ref().map_or(0, |b| b.events.iter()
            .filter(|e| e.seq > event_before && e.source == "jieting_yinping_water_screen"
                && e.kind == EventKind::PowerTriggered)
            .map(|e| e.amount).sum::<i32>());
        if water_screen > 0 {
            msg.push_str(&format!("街亭守水旧部夺回掩护，护甲+{water_screen}。"));
        }
        let retreat_command = self.battle.as_ref().map_or(0, |b| b.events.iter()
            .filter(|e| e.seq > event_before && e.source == "jieting_yinping_retreat_command"
                && e.kind == EventKind::PowerTriggered)
            .map(|e| e.amount).sum::<i32>());
        if retreat_command > 0 {
            msg.push_str(&format!("街亭撤退旧部截断山道，回收军令+{retreat_command}。"));
        }
        if !attack && self.jieting_plan == Some(JietingPlan::RetreatResolved)
            && self.difficulty.is_some() && self.hero == Hero::ZhugeLiang
            && (26..=32).contains(&self.floor)
        {
            let salvaged = self.battle.as_ref().and_then(|b| b.convoy_hp)
                .unwrap_or(0).saturating_sub(water_before);
            if salvaged > 0 {
                msg.push_str(&format!("撤退布防抢救水源{salvaged}点。"));
            }
        }
        if suppressed > 0 {
            msg.push_str(&format!("据山攻击压制劫水敌军，水源掩护+{suppressed}点。"));
        }
        if recovered_water > 0 {
            msg.push_str(&format!("夺回被劫水源{recovered_water}点。"));
        }
        if spec.exhaust || card.temporary {
            self.combat_event(EventKind::CardExhausted,&card.id,1,None);
            self.battle.as_mut().expect("battle").exhausted.push(card);
        } else {
            self.battle.as_mut().expect("battle").discard.push(card);
        }
        if self.defeated() { Ok(format!("{msg} {}", self.win_battle())) } else { Ok(msg) }
    }
    fn discard_card(&mut self, index: usize) -> Result<String, String> {
        if self.stage != Stage::Combat { return Err("仅战斗中可弃换".into()); }
        let idx = index.checked_sub(1).ok_or("手牌编号从1开始")?;
        let battle = self.battle.as_ref().expect("battle");
        if battle.discard_tokens == 0 { return Err("没有弃换次数；需先打出换阵类卡牌".into()); }
        if idx >= battle.hand.len() { return Err("无效手牌编号".into()); }
        let card = self.battle.as_mut().expect("battle").hand.remove(idx);
        let auto = card.id == "feishi";
        let temporary = card.temporary;
        let card_id = card.id.clone();
        self.combat_event(EventKind::CardDiscarded, &card.id, 1, None);
        let mut msg = if auto { format!("弃换【{}】：触发策应攻击", card.name()) }
                  else { format!("弃换【{}】", card.name()) };
        {
            let b = self.battle.as_mut().expect("battle");
            b.discard_tokens -= 1;
            if temporary { b.exhausted.push(card); } else { b.discard.push(card); }
            if self.hero == Hero::SunShangxiang {
                b.combo += 1;
                b.block += 2;
            }
        }
        if self.hero == Hero::SunShangxiang {
            self.record_metric(|c| {
                c.sun_discards = c.sun_discards.saturating_add(1);
                c.sun_discard_block = c.sun_discard_block.saturating_add(2);
            });
            self.combat_event(EventKind::PowerTriggered,"sun_discard_guard",2,None);
        }
        // Sun Shangxiang's deliberate formation swap can screen a naval
        // raid, but only after a real paid tactics card earned discard
        // tokens and Action::Discard actually consumes one. Discard-triggered
        // flat damage is still ineligible for damage-based boarding bonuses.
        if self.hero == Hero::SunShangxiang && self.difficulty.is_some()
            && matches!(self.floor, 2 | 19)
            && self.last_node == Some(Node::Battle)
        {
            let grain = self.floor == 2;
            let gained = {
                let b = self.battle.as_mut().expect("naval battle");
                if let Some(old) = b.convoy_cover {
                    let next = old.saturating_add(2).min(8);
                    b.convoy_cover = Some(next);
                    next - old
                } else { 0 }
            };
            if gained > 0 {
                self.combat_event(EventKind::PowerTriggered,
                    if grain { "sun_grain_redeployment" }
                    else { "sun_naval_redeployment" }, i32::from(gained),
                    Some(if grain { "convoy" } else { "fleet" }.into()));
                msg.push_str(&format!("；换阵掩护{}+{gained}",
                    if grain { "粮车" } else { "战船" }));
            }
        }
        if temporary {
            self.combat_event(EventKind::CardExhausted,&card_id,1,None);
        }
        if auto {
            let target = self.battle.as_ref().expect("battle").foes
                .iter().position(|foe| foe.hp > 0);
            if let Some(target) = target { self.damage_enemy_fixed(target, 7, "feishi"); }
        }
        self.draw_cards(1);
        if self.defeated() { Ok(format!("{msg}。{}", self.win_battle())) }
        else { Ok(msg) }
    }


    fn troop_attack(&mut self) {
        let b = self.battle.as_ref().expect("battle");
        if b.troops_hp <= 0 || b.troops_attack <= 0 { return; }
        let attack = b.troops_attack;
        let target = b.foes.iter().position(|foe| foe.hp > 0);
        if let Some(idx) = target {
            let dealt = self.deal_enemy_damage(idx, attack, "troops");
            self.record_metric(|counter| {
                counter.troop_attacks = counter.troop_attacks.saturating_add(1);
                counter.troop_damage = counter.troop_damage.saturating_add(dealt as u64);
            });
        }
    }

    fn enemy_attack(&mut self, foe_idx: usize, power: i32) -> i32 {
        // First compute a proposed enemy hit WITHOUT mutating hero armor or
        // troops. An unranked custom listener may cancel or replace this raw
        // value before the normal block -> troop -> HP settlement.
        if self.battle.as_ref().expect("battle").foes.get(foe_idx)
            .is_none_or(|foe|foe.hp<=0) {return 0;}
        let modified = {
            let b = self.battle.as_ref().expect("battle");
            let reduced = if b.foes[foe_idx].weak > 0 { power * 3 / 4 } else { power };
            if b.vulnerable > 0 { reduced * 3 / 2 } else { reduced }
        };
        let modified = if modified>0 {
            match self.preflight_event(EventKind::DamageReceived,
                &format!("foe:{foe_idx}"),"hero",modified) {
                Some(value) => value,
                // Cancelled enemy attacks never strip armor or troops, never
                // inflict HP damage, and cannot trigger an on-hit follow-up.
                None => return 0,
            }
        } else { modified };
        let (damage, protected, reflected) = {
            let b = self.battle.as_mut().expect("battle");
            let blocked = modified.min(b.block);
            b.block -= blocked;
            let incoming = (modified - blocked).max(0);
            let protected = incoming.min(b.troops_hp);
            b.troops_hp -= protected;
            let damage = self.hp.min(incoming - protected);
            self.hp -= damage;
            if self.hero == Hero::LuBu { b.fury += damage / 2; }
            (damage, protected, b.thorns)
        };
        self.record_metric(|counter| {
            counter.hero_hp_damage = counter.hero_hp_damage.saturating_add(damage as u64);
            counter.troop_absorbed = counter.troop_absorbed.saturating_add(protected as u64);
        });
        // A received hit is observed before its reflected damage, even when
        // the reflector kills the attacker. The common settlement awards any
        // ensuing death exactly once and dispatches VictoryDrum.
        self.combat_event(EventKind::DamageReceived, &format!("foe:{foe_idx}"),
            damage, Some("hero".into()));
        if reflected > 0 {
            self.deal_enemy_damage_unblockable(foe_idx, reflected, "thorns");
        }
        damage
    }
    fn ally_support(&mut self, foe_idx: usize, armor: i32) -> String {
        let (origin, recipients, shielding, disrupted) = {
            let b = self.battle.as_mut().expect("battle");
            let origin = b.foes[foe_idx].id.clone();
            // A guarded or weakened Yinping vanguard cannot provide full
            // escort cover. Weak can be applied earlier in the SAME EndTurn
            // by Deng Ai's intercepted signature; resolve actual support
            // only after observing that committed status, not at intent roll.
            // Other assassins, support enemies and legacy saves are unchanged.
            let disrupted = self.difficulty.is_some() && self.floor == 40
                && origin == "assassin" && b.foes[foe_idx].weak > 0
                && b.foes.iter().any(|foe| foe.id == "dengai" && foe.hp > 0);
            let effective_armor = if disrupted { armor.saturating_mul(3) / 4 } else { armor };
            let partners = b.foes.iter().enumerate()
                .filter(|(idx,foe)| *idx != foe_idx && foe.hp > 0)
                .map(|(idx,_)| idx).collect::<Vec<_>>();
            let targets = if partners.is_empty() { vec![foe_idx] } else { partners };
            for idx in &targets { b.foes[*idx].block += effective_armor; }
            let count = targets.len() as i32;
            (origin,targets.len(),count*effective_armor,disrupted)
        };
        self.combat_event(EventKind::EnemyTechnique,&origin,shielding,Some("allies".into()));
        format!("{}为{}名友军布阵，累计护甲+{}{}",
            enemy_name(&origin),recipients,shielding,
            if disrupted { "；援军遭虚弱牵制，护阵减弱" } else { "" })
    }

    // The visible interception threshold and authoritative settlement share
    // the same exclusion of first-turn historical armor.
    fn yinping_free_water_cover(&self, b: &Battle) -> i32 {
        if self.hero == Hero::ZhugeLiang
            && self.floor == 40
            && self.jieting_plan == Some(JietingPlan::WaterSettled)
            && b.turn == 1
        {
            // The recent-event ring can evict the opening receipt
            // during a long first-turn combo. Prefer the durable
            // encounter archive; older snapshots without it retain
            // their existing ring-based fallback.
            let late_grant = if !self.has_expanded_history_rules() { 0 }
            else if let Some(history) = &self.event_history {
                let encounter = self.telemetry.totals.battles_started;
                history.iter().filter(|record|
                    record.encounter == encounter
                    && record.event.source == "jieting_late_water_settlement")
                    .map(|record| record.event.amount).sum::<i32>()
            } else {
                b.events.iter().filter(|event|
                    event.source == "jieting_late_water_settlement")
                    .map(|event| event.amount).sum::<i32>()
            };
            10 + late_grant
        } else { 0 }
    }

    fn boss_signature(&mut self, idx: usize, technique: BossMove) -> String {
        let (id,phase) = {
            let foe = &self.battle.as_ref().expect("battle").foes[idx];
            (foe.id.clone(),foe.phase)
        };
        // An intent is committed before the hit: thorns can defeat the caster
        // during DamageReceived, before any dependent technique effects resolve.
        self.combat_event(EventKind::EnemyTechnique,&id,1,Some(format!("foe:{idx}")));
        match technique {
            BossMove::Thunder(attack) => {
                let hit = self.enemy_attack(idx,attack);
                let caster_alive = self.battle.as_ref().is_some_and(|b| b.foes[idx].hp > 0);
                if hit > 0 && caster_alive {
                    let turns = 2+u8::from(phase > 0);
                    self.apply_hero_status("weak", turns);
                }
                format!("雷咒命中，损失{hit}生命{}",
                    if !caster_alive {"；施术者遭反击阵亡，虚弱效果中断"}
                    else if hit>0 {"并遭虚弱"} else {"，被护阵抵挡"})
            }
            BossMove::TigerRush(attack) => {
                let hits = 2+usize::from(phase > 0);
                let mut sum = 0;
                for _ in 0..hits {
                    if self.hp == 0 || self.battle.as_ref().expect("battle").foes[idx].hp == 0 {break}
                    sum += self.enemy_attack(idx,attack);
                }
                format!("虎袭连击{hits}段，损失{sum}生命")
            }
            BossMove::TyrantLevy(attack) => {
                let supply_guarded = self.has_expanded_history_rules() && self.floor == 16
                    && self.hero == Hero::CaoCao && id == "dongzhuo"
                    && self.wuchao_plan == Some(WuchaoPlan::FortifyPending)
                    && self.battle.as_ref().is_some_and(|b| b.played_this_turn > 0 && b.block >= 12);
                let damage = self.enemy_attack(idx,attack);
                let caster_alive = self.battle.as_ref().is_some_and(|b| b.foes[idx].hp > 0);
                let levy = 10 + 5 * i32::from(phase > 0);
                let limit = if supply_guarded { levy / 2 } else { levy };
                let taken = if caster_alive { self.gold.min(limit) } else { 0 };
                let saved = if caster_alive && supply_guarded { self.gold.min(levy) - taken } else { 0 };
                self.gold -= taken;
                if saved > 0 {
                    self.combat_event(EventKind::PowerTriggered,
                        "wuchao_tyrant_supply_saved", saved, Some("hero".into()));
                }
                if caster_alive {
                    format!("暴政施压损失{damage}生命，军资被掠夺{taken}金{}",
                        if saved > 0 { format!("；守粮反制保住{saved}金") } else { String::new() })
                } else {
                    format!("暴政施压损失{damage}生命；施术者遭反击阵亡，掠夺中断")
                }
            }
            BossMove::GrandAlliance(armor) => {
                let coalition = self.difficulty.is_some() && self.floor == 16
                    && id == "yuanshao";
                let destiny = self.difficulty == Some(Difficulty::Destiny);
                let (count, tax) = {
                    let b = self.battle.as_mut().expect("battle");
                    let mut count = 0;
                    for foe in &mut b.foes {
                        if foe.hp>0 {
                            foe.block += armor;
                            if phase>0 && foe.id!="yuanshao" {foe.strength += 1}
                            count +=1;
                        }
                    }
                    // The officer coordinates the supply interdiction.
                    // Defeating him before this telegraphed signature means
                    // the commander can still guard but cannot tax command.
                    let tax = if coalition && b.foes.iter().any(|f|
                        f.id == "officer" && f.hp > 0) {
                        let penalty = if destiny && phase > 0 { 2 } else { 1 };
                        b.next_turn_energy_penalty =
                            b.next_turn_energy_penalty.max(penalty);
                        penalty
                    } else { 0 };
                    (count,tax)
                };
                if tax > 0 {
                    self.combat_event(EventKind::EnemyTechnique,
                        "yuanshao_supply_interdiction", i32::from(tax),
                        Some("hero".into()));
                }
                format!("四世三公列阵，{count}名敌军护甲+{armor}{}{}",
                    if phase>0 {"，援军武勇+1"} else {""},
                    if tax > 0 { format!("；亲卫封锁粮道，下回合军令-{tax}") }
                    else if coalition { "；亲卫被歼，封粮中断".into() }
                    else { String::new() })
            }
            BossMove::HiddenScheme(penalty) => {
                let deception = self.has_expanded_history_rules() && self.floor == 24 && id == "simayi"
                    && self.lore_flags.iter().any(|flag| flag == "empty_city")
                    && self.battle.as_ref().is_some_and(|b|
                        (1..=2).contains(&b.played_this_turn) && b.block >= 10);
                if deception {
                    self.apply_foe_status(idx, "vulnerable", 2);
                    self.combat_event(EventKind::PowerTriggered,
                        "empty_city_scheme_countered", i32::from(penalty), Some("hero".into()));
                    return "空城旧策识破暗度陈仓：本次军令封锁与诅咒未生效，司马懿易伤2层".into();
                }
                let b = self.battle.as_mut().expect("battle");
                b.next_turn_energy_penalty = b.next_turn_energy_penalty.max(penalty).min(2);
                let curses = b.draw.iter().chain(b.hand.iter()).chain(b.discard.iter())
                    .filter(|c|c.id=="cursed").count();
                if curses < 4 { b.discard.push(Card::new("cursed")); }
                format!("暗度陈仓，下回合军令-{}{}",penalty,
                    if curses<4 {"并混入军心涣散"} else {""})
            }
            BossMove::FireCamp(layers) => {
                // Prior experience with the Red Cliffs fire grants an extra
                // counter only when the player commits cards and holds a shield.
                let trained = self.has_expanded_history_rules() && self.floor == 32 && id == "luxun"
                    && matches!(self.hero, Hero::ZhugeLiang | Hero::SunShangxiang)
                    && self.chibi_plan == Some(ChibiPlan::FireSettled)
                    && self.battle.as_ref().is_some_and(|b| b.played_this_turn > 0 && b.block >= 12);
                let (current, prevented) = {
                    let b = self.battle.as_mut().expect("battle");
                    let full = b.wildfire.saturating_add(layers).min(6);
                    b.wildfire = b.wildfire.saturating_add(layers.saturating_sub(u8::from(trained))).min(6);
                    (b.wildfire, full - b.wildfire)
                };
                if prevented > 0 {
                    self.combat_event(EventKind::PowerTriggered,
                        "chibi_luxun_firebreak", i32::from(prevented), Some("hero".into()));
                }
                format!("陆逊引燃连营，当前火势{current}层；防御牌可逐层扑灭{}",
                    if prevented > 0 { "；赤壁经验反制，少引燃1层" } else { "" })
            }
            BossMove::WhiteClothes => {
                // The initial military-banner shield grants only 4 block;
                // players must reinforce the formation to at least 8 to expose the raid.
                let ready = self.battle.as_ref().is_some_and(|b| b.block >= 8);
                if ready {
                    // One stack expires at the current turn boundary. The two
                    // remaining stacks give the player a genuine attack window.
                    self.apply_foe_status(idx, "vulnerable", 3);
                    let reserve = self.has_expanded_history_rules() && self.floor == 32 && id == "lumeng"
                        && matches!(self.hero, Hero::ZhugeLiang | Hero::SunShangxiang)
                        && self.chibi_plan == Some(ChibiPlan::FleetSettled)
                        && self.battle.as_ref().is_some_and(|b| b.played_this_turn > 0 && b.block >= 12);
                    let counter = if reserve {
                        self.deal_enemy_damage_unblockable(idx, 4, "chibi_lumeng_counterattack")
                    } else { 0 };
                    let vigilance = self.has_expanded_history_rules() && self.floor == 32 && id == "lumeng"
                        && self.hero == Hero::GuanYu
                        && self.lore_flags.iter().any(|flag| flag == "jingzhou_warning")
                        && self.battle.as_ref().is_some_and(|b| b.played_this_turn > 0);
                    if vigilance {
                        self.apply_foe_status(idx, "weak", 2);
                        self.combat_event(EventKind::PowerTriggered,
                            "jingzhou_vigilance_countered", 2, Some(format!("foe:{idx}")));
                    }
                    if counter > 0 {
                        format!("白衣渡江被识破：吕蒙露出破绽，易伤持续到后续回合；赤壁水军反击{counter}点无视护甲伤害")
                    } else if vigilance {
                        "白衣渡江被识破：荆州警戒令吕蒙额外虚弱2层".into()
                    } else {
                        "白衣渡江被识破：吕蒙露出破绽，易伤持续到后续回合".into()
                    }
                } else {
                    let b = self.battle.as_mut().expect("battle");
                    b.next_turn_energy_penalty = b.next_turn_energy_penalty.max(1);
                    "白衣渡江潜袭成功：下回合军令-1".into()
                }
            }
            BossMove::NorthernExpedition(phase) => {
                // This is a committed intent: the player sees the shield
                // threshold before ending the turn. A successful defense
                // opens a counterattack window; failure taxes next-turn energy.
                let required = 8 + i32::from(phase) * 2;
                let guarded = self.battle.as_ref().is_some_and(|b| b.block >= required);
                if guarded {
                    self.apply_foe_status(idx, "vulnerable", 3);
                    let lantern = self.has_expanded_history_rules() && self.floor == 40 && id == "jiangwei"
                        && self.hero == Hero::ZhugeLiang
                        && self.lore_flags.iter().any(|flag| flag == "star_lantern")
                        && self.battle.as_ref().is_some_and(|b| b.turn == 1 && b.played_this_turn >= 2);
                    let restored = if lantern { (self.max_hp - self.hp).clamp(0, 6) } else { 0 };
                    if restored > 0 {
                        self.hp += restored;
                        self.combat_event(EventKind::PowerTriggered,
                            "wuzhang_morale_recovered", restored, Some("hero".into()));
                    }
                    format!("北伐粮道守住（护甲至少{required}）：姜维阵线暴露，获得易伤{}",
                        if restored > 0 { format!("；五丈原旧策恢复{restored}体力") } else { String::new() })
                } else {
                    let b = self.battle.as_mut().expect("battle");
                    b.next_turn_energy_penalty = b.next_turn_energy_penalty.max(1);
                    if b.draw.iter().chain(b.hand.iter()).chain(b.discard.iter())
                        .filter(|c| c.id == "cursed").count() < 4 {
                        b.discard.push(Card::new("cursed"));
                    }
                    format!("北伐断粮成功（需护甲{required}）：下回合军令-1，军心受扰")
                }
            }
            BossMove::YinpingFlank(phase) => {
                // This defensive window is expressed entirely in actions:
                // played_this_turn counts cards committed through Game::apply,
                // so a resumed battle cannot invent or lose the counterplay.
                let required = 3 + u32::from(phase);
                let played = u32::from(self.battle.as_ref().expect("battle").played_this_turn);
                // A defensive build can also seal the mountain pass. Unlike
                // the former post-enemy-turn block reward, this check consumes
                // actual armor earned by legal cards before the turn reset.
                // Streeting's ten-point starting cover is a historical grant,
                // not armor actively raised to intercept this raid. On the opening
                // turn exclude it from the defense-only threshold; later turns use
                // the full player-held block after the normal end-turn reset.
                let guarded = self.battle.as_ref().is_some_and(|b| {
                    let free_water_cover = self.yinping_free_water_cover(b);
                    b.block >= 10 + 2 * i32::from(phase) + free_water_cover
                });
                if played >= required || guarded {
                    self.apply_foe_status(idx, "vulnerable", 3);
                    // A defense-first player takes a real alternate route:
                    // sealing the pass without meeting the card-count threshold
                    // disrupts Deng Ai's next attack. Two weak stacks are applied
                    // before EndTurn decrements one, leaving one for the next
                    // actual enemy action. Existing status/event/foe-board
                    // journaling covers save, restore and replay.
                    let defense_only = guarded && played < required;
                    if defense_only {
                        self.apply_foe_status(idx, "weak", 2);
                    }
                    // A solo boss has no other enemy intent after this raid:
                    // end_turn clears hero block before the next player turn.
                    // Settling real piercing damage here (rather than awarding
                    // immediately-expiring cover) makes interception an actual
                    // tactical consequence, recorded in the authoritative
                    // combat event stream and replayed from legal card actions.
                    // The Jieting retreat preserves a mobile reserve. The extra
                    // opening command is useful even before the signature;
                    // spending real cards or guarding the pass now also
                    // turns that historical decision into a stronger counter.
                    // No bonus is awarded on a failed interception.
                    let retreat_reserve = self.hero == Hero::ZhugeLiang
                        && self.jieting_plan == Some(JietingPlan::RetreatSettled)
                        && self.floor == 40 && self.difficulty.is_some()
                        && self.battle.as_ref().is_some_and(|b|
                            b.foes[idx].id == "dengai");
                    let counter = 4 + 2 * i32::from(phase)
                        + if retreat_reserve { 2 } else { 0 };
                    let inflicted = self.deal_enemy_damage_unblockable(
                        idx, counter, "yinping_interception");
                    // A successful phase-two defense can pin an existing
                    // mountain raider as well as Deng Ai. This is a real
                    // alternative to racing four cards: the player must
                    // build the displayed armor threshold with legal actions.
                    // The raider is already visible, so no hidden intent or
                    // RNG is rewritten. Two weak stacks leave one after the
                    // current EndTurn status decay, preserving a counterplay
                    // window on its next actual attack.
                    let pinned_raider = if defense_only && phase > 0 {
                        self.battle.as_ref().and_then(|b| b.foes.iter()
                            .position(|foe| foe.id == "assassin" && foe.hp > 0))
                    } else { None };
                    if let Some(raider_idx) = pinned_raider {
                        self.apply_foe_status(raider_idx, "weak", 2);
                        self.combat_event(EventKind::PowerTriggered,
                            "yinping_raider_pinned", 1,
                            Some(format!("foe:{raider_idx}")));
                    }
                    // The offensive alternative is not another free shield:
                    // four actual player cards reveal the living escort's
                    // position, exposing it to a follow-up direct strike.
                    // The defense-only path instead weakens its next action.
                    // Both use the same already-summoned foe and authoritative
                    // status/event stream, so save/replay needs no new field.
                    let exposed_raider = if phase > 0 && played >= required {
                        self.battle.as_ref().and_then(|b| b.foes.iter()
                            .position(|foe| foe.id == "assassin" && foe.hp > 0))
                    } else { None };
                    // The offensive interception also opens the escort's
                    // actual shield line. Removing existing armor here makes
                    // the four-card route useful against an already fortified
                    // raider, without inventing an attack, a new resource, or
                    // a persistent flag. This is committed only after legal
                    // cards have satisfied the displayed raid threshold.
                    let broken_raider_armor = if let Some(raider_idx) = exposed_raider {
                        self.apply_foe_status(raider_idx, "vulnerable", 3);
                        self.combat_event(EventKind::PowerTriggered,
                            "yinping_raider_exposed", 1,
                            Some(format!("foe:{raider_idx}")));
                        let broken = {
                            let battle = self.battle.as_mut().expect("battle");
                            let foe = &mut battle.foes[raider_idx];
                            let broken = foe.block.min(6);
                            foe.block -= broken;
                            broken
                        };
                        if broken > 0 {
                            self.combat_event(EventKind::PowerTriggered,
                                "yinping_raider_armor_broken", broken,
                                Some(format!("foe:{raider_idx}")));
                        }
                        broken
                    } else { 0 };
                    format!("阴平偷渡被截击：本回合出牌{played}/{required}{}，反击造成{inflicted}点无视护甲伤害，邓艾阵线暴露并易伤{}{}{}",
                        if guarded { "，护阵封锁山道" } else { "" },
                        if defense_only { "；坚守扰乱偷渡军，下回合邓艾攻击虚弱" } else { "" },
                        if pinned_raider.is_some() { "；山道援军也被压制，下次攻击虚弱" } else { "" },
                        if exposed_raider.is_some() { format!("；连环出牌识破山道援军，援军易伤，击破现有护甲{broken_raider_armor}，可优先击破") } else { String::new() })
                } else {
                    // A failed interception is not an all-or-nothing defense.
                    // On the resource-starved turn after an earlier raid, two
                    // actual defense cards can still raise ten armor. If an
                    // existing raider is visible, that shield screens its
                    // forthcoming attack even though Deng Ai still steals gold.
                    // Check BEFORE summoning; unseen reinforcements may not
                    // receive a retroactive counterplay effect.
                    let screened_raider = if phase > 0
                        && self.battle.as_ref().is_some_and(|b| b.block >= 10)
                    {
                        self.battle.as_ref().and_then(|b| b.foes.iter()
                            .position(|foe| foe.id == "assassin" && foe.hp > 0))
                    } else { None };
                    if let Some(raider_idx) = screened_raider {
                        self.apply_foe_status(raider_idx, "weak", 2);
                        self.combat_event(EventKind::PowerTriggered,
                            "yinping_raider_screened", 1,
                            Some(format!("foe:{raider_idx}")));
                    }
                    // A surviving vanguard can escort stolen supplies out
                    // of the pass. This is an extra, bounded consequence of
                    // leaving a visible target alive, not an unavoidable tax:
                    // defeating the raider or raising ten armor stops the
                    // escort even if Deng Ai's main interception still fails.
                    let base_stolen = self.gold.min(10 + 5 * i32::from(phase > 0));
                    let raider_escort = phase > 0 && screened_raider.is_none()
                        && self.battle.as_ref().is_some_and(|b| b.foes.iter()
                            .any(|foe| foe.id == "assassin" && foe.hp > 0));
                    let escort_stolen = if raider_escort {
                        (self.gold - base_stolen).min(5)
                    } else { 0 };
                    let stolen = base_stolen + escort_stolen;
                    self.gold -= stolen;
                    if escort_stolen > 0 {
                        self.combat_event(EventKind::EnemyTechnique,
                            "yinping_raider_escort_levy", escort_stolen,
                            Some("gold".into()));
                        // Carrying stolen supplies exposes the raider's flank:
                        // the player can punish the failed defense next turn.
                        // Apply before the normal turn-end status tick so the
                        // surviving vulnerability remains replayable.
                        if let Some(raider_idx) = self.battle.as_ref().and_then(|battle|
                            battle.foes.iter().position(|foe|
                                foe.id == "assassin" && foe.hp > 0))
                        {
                            self.apply_foe_status(raider_idx, "vulnerable", 2);
                        }
                    }
                    let shield = 6 + 3 * i32::from(phase);
                    // The phase-two failure can divert a mountain vanguard to
                    // the battlefield, once per encounter. Defeated reinforcements
                    // remain in the foe list, preventing unlimited respawns.
                    // EndTurn captured enemy intents before this action, so a
                    // summoned raider cannot attack until its intent is shown
                    // to the player on the following turn.
                    let raider_hp = enemy_hp("assassin")
                        + i32::from(self.floor / self.campaign_rows()) * 2
                        + self.difficulty.map_or(0, Difficulty::enemy_hp_bonus);
                    let summoned = {
                        let b = self.battle.as_mut().expect("battle");
                        b.foes[idx].block = b.foes[idx].block.saturating_add(shield);
                        if phase > 0 {
                            b.next_turn_energy_penalty = b.next_turn_energy_penalty.max(1);
                        }
                        if phase > 0 && b.foes.len() < 4
                            && !b.foes.iter().any(|foe| foe.id == "assassin")
                        {
                            let new_index = b.foes.len();
                            b.foes.push(Foe {
                                id: "assassin".into(), hp: raider_hp, max_hp: raider_hp,
                                block: 0, strength: 0, poison: 0, vulnerable: 0, weak: 0,
                                intent: Intent::Guard(4), phase: 0,
                            });
                            Some(new_index)
                        } else { None }
                    };
                    if let Some(new_index) = summoned {
                        self.combat_event(EventKind::FoeSummoned, "assassin", 1,
                            Some(format!("foe:{new_index}")));
                    }
                    format!("阴平偷渡得手：本回合出牌{played}/{required}，失去{stolen}金，邓艾护甲+{shield}{}{}{}{}",
                        if phase > 0 { "，下回合军令-1" } else { "" },
                        if summoned.is_some() { "，山道援兵已出现（下回合才行动）" } else { "" },
                        if screened_raider.is_some() { "，护阵牵制已有山道援军，攻击虚弱且阻止追加掠金" } else { "" },
                        if escort_stolen > 0 { format!("，山道援军协同多掠金{escort_stolen}，负重暴露破绽（易伤）") } else { String::new() })
                }
            }
            BossMove::StarOmen(phase) => {
                let required = 9 + i32::from(phase) * 2;
                if self.battle.as_ref().is_some_and(|b| b.block >= required) {
                    self.apply_foe_status(idx, "vulnerable", 3);
                    format!("星象幻阵被护阵识破（护甲达到{required}）：左慈显露破绽")
                } else {
                    let b = self.battle.as_mut().expect("battle");
                    b.foes[idx].block = b.foes[idx].block.saturating_add(8 + i32::from(phase) * 4);
                    // Cap the entire active curse pool, not only discard: a
                    // reshuffle must not let repeated omens create unlimited curses.
                    let curses = b.draw.iter().chain(b.hand.iter()).chain(b.discard.iter())
                        .filter(|c| c.id == "cursed").count();
                    if curses < 4 {
                        b.discard.push(Card::new("cursed"));
                    }
                    format!("星象幻阵生效（需护甲{required}）：左慈获得护甲{}",
                        if curses < 4 { "，弃牌堆混入军心涣散" } else { "，军心涣散已达上限" })
                }
            }
            BossMove::Mirage(amount) => {
                let b = self.battle.as_mut().expect("battle");
                let foe = &mut b.foes[idx];
                let restored = amount.min(foe.max_hp-foe.hp);
                foe.hp += restored;
                foe.block += amount/2;
                format!("遁甲幻身回复{restored}生命，护甲+{}",amount/2)
            }
        }
    }

    /// Read-only second-phase warning. Use the same threshold predicate
    /// as EndTurn; do not roll an intent or mutate a journal when displaying it.
    pub fn phase_transition_hint(&self, index: usize) -> Option<String> {
        if self.difficulty.is_none() || self.stage != Stage::Combat { return None; }
        let battle = self.battle.as_ref()?;
        let foe = battle.foes.get(index)?;
        if foe.hp <= 0 || foe.phase != 0 || !foe.has_second_phase() { return None; }
        let change = match foe.id.as_str() {
            "zhangjiao" if battle.foes.len() >= 4 => "战场编制已满，无法召黄巾援军",
            "zhangjiao" => "召黄巾援军（下回合才行动）",
            "yuanshao" if self.floor == 16
                && !battle.foes.iter().any(|f| f.id == "officer" && f.hp > 0) =>
                "亲卫已亡，无法召援",
            "yuanshao" if battle.foes.len() >= 4 => "战场编制已满，无法召亲卫援军",
            "yuanshao" => "召亲卫援军（先歼亲卫可断援；下回合才行动）",
            "zuoci" if battle.foes.len() >= 4 => "回复至多18体力；战场编制已满，无法召援",
            "zuoci" => "回复至多18体力并召援（下回合才行动）",
            "sunjian" => "武勇+4、护甲+8，虎袭升级为三段",
            "dongzhuo" => "武勇+3、我军虚弱2层并损失至多30金",
            "simayi" => "混入2张军心涣散、我军易伤2层",
            "luxun" => "武勇+2、护甲+10，后续火势加剧",
            "lumeng" => "武勇+2、护甲+10；保持8护甲反制白衣渡江",
            "jiangwei" => "武勇+2、护甲+10，后续断粮需10护甲",
            "dengai" => "武勇+2、护甲+8；后续偷渡需4牌或12护甲，首次失守召援",
            "elite" => "武勇+2、护甲+6",
            "war_elephant" => "武勇+2、护甲+14",
            "royal_guard" => "武勇+1、自身护甲+10、友军护甲+5",
            "tiger_general" => "武勇+3、护甲+5，后续三连虎袭",
            "sacred_beast" => "回复至多12体力、护甲+6",
            _ => return None,
        };
        let threshold = foe.max_hp / 2;
        let timing = if foe.phase_transition_pending() {
            "本回合结束若仍存活"
        } else {
            "体力降至半血后"
        };
        Some(format!("{timing}进入二阶段（≤{threshold}体力）：{change}"))
    }

    fn boss_phase_transitions(&mut self) -> Vec<String> {
        let changes: Vec<(usize,String)> = self.battle.as_ref().expect("battle").foes
            .iter().enumerate().filter(|(_,foe)| foe.phase_transition_pending())
            .map(|(i,foe)| (i,foe.id.clone())).collect();
        let mut messages = vec![];
        for (idx,id) in changes {
            let yuan_support_cut = self.difficulty.is_some()
                && self.floor == 16 && id == "yuanshao"
                && !self.battle.as_ref().expect("battle").foes.iter()
                    .any(|foe| foe.id == "officer" && foe.hp > 0);
            let b = self.battle.as_mut().expect("battle");
            let mut summoned: Option<(&'static str, usize)> = None;
            b.foes[idx].phase = 1;
            match id.as_str() {
                "zhangjiao" | "yuanshao" | "zuoci" => {
                    let ally = match id.as_str() {
                        "zhangjiao" => "yellow_turban",
                        "yuanshao" => "officer", _ => "shaman",
                    };
                    if b.foes.len() < 4 && !yuan_support_cut {
                        let hp = enemy_hp(ally);
                        let new_index = b.foes.len();
                        b.foes.push(Foe {
                            id: ally.into(), hp, max_hp: hp, block: 0, strength: 0,
                            poison: 0, vulnerable: 0, weak: 0,
                            intent: Intent::Guard(4), phase: 0,
                        });
                        summoned = Some((ally, new_index));
                    }
                    if id == "zuoci" {
                        let foe = &mut b.foes[idx];
                        foe.hp = (foe.hp + 18).min(foe.max_hp);
                    }
                    messages.push(format!("{}进入第二阶段{}",
                        enemy_name(&id),
                        if summoned.is_some() {"并呼叫援军（援军下回合开始行动）"}
                        else if yuan_support_cut {"，亲卫被歼，粮道断绝无法再召援军"}
                        else {"，但战场编制已满，无法增援"}));
                }
                "lumeng" => {
                    b.foes[idx].strength += 2;
                    b.foes[idx].block += 10;
                    messages.push("吕蒙整顿白衣精兵：武勇+2、护甲+10；继续留意敌军伏袭预告".into());
                }
                "jiangwei" => {
                    b.foes[idx].strength += 2;
                    b.foes[idx].block += 10;
                    messages.push("姜维北伐进入第二阶段：武勇+2、护甲+10；守粮所需护甲升至10".into());
                }
                "dengai" => {
                    b.foes[idx].strength += 2;
                    b.foes[idx].block += 8;
                    messages.push("邓艾阴平奇袭进入第二阶段：武勇+2、护甲+8；下次偷渡需打出4张牌或护甲12截击，否则首次失守将召援军".into());
                }
                "luxun" => {
                    b.foes[idx].strength += 2;
                    b.foes[idx].block += 10;
                    messages.push("陆逊收束火阵，武勇+2、护甲+10；后续火势加剧".into());
                }
                "sunjian" => {
                    b.foes[idx].strength += 4;
                    b.foes[idx].block += 8;
                    messages.push("孙坚激发虎威，获得4武勇和8护甲".into());
                }
                "dongzhuo" => {
                    b.foes[idx].strength += 3;
                    b.weak += 2;
                    self.gold = (self.gold - 30).max(0);
                    messages.push("董卓暴虐：我军虚弱两回合并损失最多30金".into());
                }
                "simayi" => {
                    b.discard.push(Card::new("cursed"));
                    b.discard.push(Card::new("cursed"));
                    b.vulnerable += 2;
                    messages.push("司马懿奇袭：两张军心涣散混入弃牌堆，我军易伤两回合".into());
                }
                "elite" => {
                    b.foes[idx].strength += 2;
                    b.foes[idx].block += 6;
                    messages.push("精锐校尉下令死战：武勇+2、护甲+6".into());
                }
                "war_elephant" => {
                    b.foes[idx].strength += 2;
                    b.foes[idx].block += 14;
                    messages.push("战象披甲冲阵：武勇+2、护甲+14".into());
                }
                "royal_guard" => {
                    b.foes[idx].strength += 1;
                    b.foes[idx].block += 10;
                    for (ally_index, ally) in b.foes.iter_mut().enumerate() {
                        if ally_index != idx && ally.hp > 0 { ally.block += 5; }
                    }
                    messages.push("禁卫整备铁壁：自身护甲+10，存活友军护甲+5".into());
                }
                "tiger_general" => {
                    b.foes[idx].strength += 3;
                    b.foes[idx].block += 5;
                    messages.push("虎将奋威：武勇+3、护甲+5，后续预告三连虎袭".into());
                }
                "sacred_beast" => {
                    let foe = &mut b.foes[idx];
                    let heal = (foe.max_hp - foe.hp).min(12);
                    foe.hp += heal;
                    foe.block += 6;
                    messages.push(format!("灵兽回生：恢复{heal}生命、护甲+6，后续加强诡术"));
                }
                _ => {}
            }
            if let Some((ally, new_index)) = summoned {
                self.combat_event(EventKind::FoeSummoned, ally, 1,
                    Some(format!("foe:{new_index}")));
            }
            if matches!(id.as_str(), "elite"|"war_elephant"|"royal_guard"|"tiger_general"|"sacred_beast") {
                self.combat_event(EventKind::EnemyTechnique, &format!("{id}_phase_two"), 1,
                    Some(format!("foe:{idx}")));
            }
        }
        messages
    }
    fn apply_expanded_historical_echo(&mut self) -> Vec<String> {
        if !self.has_expanded_history_rules() {
            return Vec::new();
        }
        let Some((turn, played, block, fury, cover)) = self.battle.as_ref().map(|b| {
            (b.turn, b.played_this_turn, b.block, b.fury, b.convoy_cover.unwrap_or(0))
        }) else {
            return Vec::new();
        };
        if turn != 1 {
            return Vec::new();
        }
        let Some(current_node) = self.last_node else {
            return Vec::new();
        };
        let rules = self.hero_echo_rules(played, block, fury, cover);
        let mut messages = Vec::new();
        for spec in rules {
            if !spec.hero.is_none_or(|required| required == self.hero)
                || spec.node != current_node
                || !spec.floors.contains(&self.floor)
                || !spec.active
                || !self.lore_flags.iter().any(|entry| entry == spec.flag)
            {
                continue;
            }
            let already_fired = self.battle.as_ref().is_some_and(|b|
                b.events.iter().any(|event| event.source == spec.source));
            let Some(idx) = self.battle.as_ref().and_then(|b| b.foes.iter().position(|f| f.hp > 0)) else {
                break;
            };
            if already_fired {
                continue;
            }
            self.combat_event(EventKind::PowerTriggered, spec.source,
                (spec.weak + spec.vuln + spec.pierce).max(1), Some("hero".into()));
            if spec.weak > 0 { self.apply_foe_status(idx, "weak", spec.weak); }
            if spec.vuln > 0 { self.apply_foe_status(idx, "vulnerable", spec.vuln); }
            if spec.pierce > 0 { self.deal_enemy_damage_unblockable(idx, spec.pierce, "pierce"); }
            if spec.cover_gain > 0
                && let Some(b) = self.battle.as_mut()
                && let Some(existing) = b.convoy_cover.as_mut()
            {
                *existing = existing.saturating_add(spec.cover_gain).min(8);
            }
            messages.push(spec.trigger_msg.to_string());
        }
        messages
    }

    fn end_turn(&mut self) -> Result<String, String> {
        if self.stage != Stage::Combat { return Err("当前不在战斗中".into()); }
        self.combat_event(EventKind::TurnEnded, "hero", 0, None);
        // Retain stays in hand. Ethereal cards that were not played are exhausted;
        // other unplayed cards go to discard. Exhaust and discard are distinct events.
        let expirations = {
            let b = self.battle.as_mut().expect("battle");
            let mut retained = Vec::new();
            let mut exhausted = Vec::new();
            for card in std::mem::take(&mut b.hand) {
                if card.temporary || card_spec(&card.id).is_some_and(|spec| spec.ethereal) {
                    exhausted.push(card.id.clone());
                    b.exhausted.push(card);
                } else if card_spec(&card.id).is_some_and(|spec| spec.retain) {
                    retained.push(card);
                } else {
                    b.discard.push(card);
                }
            }
            b.hand = retained;
            exhausted
        };
        for card_id in expirations {
            self.combat_event(EventKind::CardExhausted,&card_id,1,None);
        }

        let poison_events = {
            let b = self.battle.as_mut().expect("battle");
            let mut pending = Vec::new();
            for (idx, foe) in b.foes.iter_mut().enumerate() {
                if foe.hp > 0 && foe.poison > 0 {
                    pending.push((idx, foe.poison));
                    foe.poison -= 1;
                }
            }
            pending
        };
        for (idx, damage) in poison_events {
            self.deal_enemy_damage_unblockable(idx, damage, "poison");
        }
        if self.defeated() { return Ok(self.win_battle()); }
        self.troop_attack();
        if self.defeated() { return Ok(self.win_battle()); }
        // A timed breakout need not force an attack-only deck: a player who
        // pays for three cards and maintains a 12-point shield can retreat
        // in formation before the enemy gets another strike. Both conditions
        // come exclusively from legal Game::apply(Action::Play) actions and
        // the authoritative player block snapshot at EndTurn. It is a full
        // victory settlement, not free escape on an unplayed starting shield.
        let formation_escape = self.difficulty.is_some() && self.floor == 1
            && self.last_node == Some(Node::Battle)
            && self.battle.as_ref().is_some_and(|b|
                b.played_this_turn >= 3 && b.block >= 12);
        if formation_escape {
            self.combat_event(EventKind::PowerTriggered,
                "breakout_formation_escape", 1, Some("hero".into()));
            return Ok(format!("突围结阵成功：连贯出牌并以12点护甲护送全军脱围。{}",
                self.win_battle()));
        }
        // The fire first ignites during a telegraphed enemy action; damage
        // arrives next turn, after the player could use defense to extinguish it.
        let fire = self.battle.as_ref().expect("battle").wildfire;
        if fire > 0 {
            self.battle.as_mut().expect("battle").wildfire = fire - 1;
            let burn = (i32::from(fire) * 2).min(self.hp);
            self.hp -= burn;
            self.record_metric(|c| {
                c.hero_hp_damage = c.hero_hp_damage.saturating_add(burn as u64);
            });
            self.combat_event(EventKind::DamageReceived, "burning_camp", burn,
                Some("hero".into()));
            if self.hp == 0 {
                self.record_metric(|c| c.battles_lost = c.battles_lost.saturating_add(1));
                self.capture_turn_metrics(true);
                self.combat_event(EventKind::BattleEnded, "defeat", 0, None);
                self.stage = Stage::Lost;
                self.battle = None;
                return Ok("焚营火势吞没全军，征途结束。".into());
            }
        }
        // Remove armor earned in earlier rounds, then let a phase transition
        // grant fresh armor which remains effective during the next player turn.
        if let Some(b) = self.battle.as_mut() {
            for f in &mut b.foes { f.block = 0; }
        }
        // Never execute a newly summoned foe's intent before the player has
        // seen that intent on the next turn. Existing foes act normally.
        let echo_messages = self.apply_expanded_historical_echo();
        if self.defeated() {
            return Ok(if echo_messages.is_empty() {
                self.win_battle()
            } else {
                format!("{}。{}", echo_messages.join("；"), self.win_battle())
            });
        }
        let existing_foes = self.battle.as_ref().expect("battle").foes.len();
        let phase_messages = self.boss_phase_transitions();
        let intents: Vec<(usize, Intent)> = self.battle.as_ref().expect("battle").foes.iter()
            .enumerate().filter(|(idx, f)| *idx < existing_foes && f.hp > 0)
            .map(|(i, f)| (i, f.intent.clone())).collect();
        let mut messages = echo_messages;
        messages.extend(phase_messages);
        for (i, intent) in intents {
            if self.battle.as_ref().is_some_and(|b| b.foes[i].hp == 0) { continue; }
            let name = self.battle.as_ref().expect("battle").foes[i].name().to_string();

            match intent {
                Intent::Attack(power) => {
                    let damage = self.enemy_attack(i, power);
                    messages.push(format!("{name}进攻，受到{damage}点伤害"));
                }
                Intent::MultiAttack(power, hits) => {
                    let mut total = 0;
                    for _ in 0..hits {
                        if self.hp == 0 || self.battle.as_ref().expect("battle").foes[i].hp == 0 { break; }
                        total += self.enemy_attack(i, power);
                    }
                    messages.push(format!("{name}连续进攻{hits}次，受到{total}点伤害"));
                }
                Intent::Hex(weak, vulnerable) => {
                    self.apply_hero_status("weak", weak);
                    self.apply_hero_status("vulnerable", vulnerable);
                    messages.push(format!("{name}施放诡计：虚弱{weak}/易伤{vulnerable}"));
                }
                Intent::Guard(amount) => {
                    self.battle.as_mut().expect("battle").foes[i].block += amount;
                    messages.push(format!("{name}增加{amount}护甲"));
                }
                Intent::Rally(amount) => {
                    self.battle.as_mut().expect("battle").foes[i].strength += amount;
                    messages.push(format!("{name}聚势+{amount}"));
                }
                Intent::Assist(armor) => {
                    messages.push(self.ally_support(i,armor));
                }
                Intent::Boss(technique) => {
                    messages.push(format!("{name}：{}",self.boss_signature(i,technique)));
                }
            }
            if self.hp == 0 {
                self.record_metric(|c| c.battles_lost = c.battles_lost.saturating_add(1));
                self.capture_turn_metrics(true);
                self.combat_event(EventKind::BattleEnded, "defeat", 0, None);
                self.stage = Stage::Lost;
                self.battle = None;
                return Ok(format!("{}。将星陨落，征途结束。", messages.join("；")));
            }
        }
        // A lethal thorn counterattack can defeat the final foe during its own
        // action. Resolve victory after hero death checks but BEFORE attrition,
        // draw, TurnStarted, or another roll of enemy intents. This also makes
        // simultaneous lethal damage remain a player loss.
        if self.defeated() {
            return Ok(format!("{}。反击清场！{}", messages.join("；"), self.win_battle()));
        }
        // The recorded Fancheng flood unlocks an optional terrain tactic in
        // expanded act IV. It is a game adaptation, not a new historical claim.
        if self.fancheng_flood_active()
            && self.battle.as_ref().is_some_and(|b| b.turn.is_multiple_of(2))
        {
            let guarded = self.battle.as_ref().is_some_and(|b| b.block >= 8);
            if guarded {
                let target = self.battle.as_ref().and_then(|b| b.foes.iter().position(|f| f.hp > 0));
                if let Some(idx) = target {
                    let damage = self.deal_enemy_damage_unblockable(idx, 6, "fancheng_flood_counter");
                    messages.push(format!("樊城水势反击前锋{damage}点"));
                    if self.defeated() {
                        return Ok(format!("{}。{}", messages.join("；"), self.win_battle()));
                    }
                }
            } else {
                let lost = self.hp.min(3);
                self.hp -= lost;
                self.record_metric(|c| c.hero_hp_damage = c.hero_hp_damage.saturating_add(lost as u64));
                self.combat_event(EventKind::DamageReceived, "fancheng_flood_exposure", lost, Some("hero".into()));
                messages.push(format!("樊城水势失守，损失{lost}体力"));
                if self.hp == 0 {
                    self.record_metric(|c| c.battles_lost = c.battles_lost.saturating_add(1));
                    self.capture_turn_metrics(true);
                    self.combat_event(EventKind::BattleEnded, "defeat", 0, None);
                    self.stage = Stage::Lost;
                    self.battle = None;
                    return Ok(format!("{}。征途结束。", messages.join("；")));
                }
            }
        }
        // Only surviving enemies threaten cargo. Guard cards cancel part of
        // the raid; running out of cargo resolves through canonical combat defeat.
        if let Some(hp) = self.battle.as_ref().expect("battle").convoy_hp {
            let battle = self.battle.as_ref().expect("battle");
            let cover = battle.convoy_cover.unwrap_or(0);
            let fleet_objective = self.difficulty.is_some() && self.floor == 19
                && self.last_node == Some(Node::Battle);
            let (adverse_current, _, without_disruption, actual) = self.cargo_raid_projection(battle)
                .expect("cargo and cover present");
            let saved = without_disruption - actual;
            if saved > 0 {
                self.combat_event(EventKind::PowerTriggered,
                    "wuchao_naval_raid_countered", i32::from(saved), Some("fleet".into()));
                messages.push(format!("乌巢夜袭牵制劫船前锋，保住{saved}点船体"));
            }
            {
                let b = self.battle.as_mut().expect("battle");
                b.convoy_hp = Some(hp - actual);
                b.convoy_cover = Some(0);
            }
            let water_objective = self.difficulty.is_some() && (26..=32).contains(&self.floor)
                && self.hero == Hero::ZhugeLiang;
            self.combat_event(EventKind::EnemyTechnique,
                if water_objective { "water_raided" }
                else if fleet_objective { "naval_hull_raided" }
                else { "convoy_raided" },
                i32::from(actual), Some(if water_objective { "water" }
                    else if fleet_objective { "fleet" } else { "convoy" }.into()));
            messages.push(if water_objective {
                format!("水源遭劫{actual}点，剩余{}点", hp - actual)
            } else if fleet_objective {
                format!("水陆阵战：{}敌船突袭，战船失去{actual}点耐久，剩余{}点",
                    if adverse_current > 0 { "逆流中" } else { "" }, hp - actual)
            } else {
                format!("粮车遭劫{actual}体力（本回合补给失序额外+{adverse_current}），剩余{}体力", hp - actual)
            });
            if actual == hp {
                self.record_metric(|c| c.battles_lost = c.battles_lost.saturating_add(1));
                self.capture_turn_metrics(true);
                self.combat_event(EventKind::BattleEnded, "defeat", 0, None);
                self.stage = Stage::Lost;
                self.battle = None;
                return Ok(format!("{}。{}，征途结束。", messages.join("；"),
                    if water_objective { "街亭水源保卫失败，水源耗尽" }
                    else if fleet_objective { "水陆阵战失败，战船覆没" }
                    else { "粮道保卫失败，粮车被毁" }));
            }
            // The mist-arrow tactic requires actual card play, useful cover,
            // an even-turn raid, and surviving the cargo settlement. It cannot
            // revive a sunk ship or award free attacks for starting cover.
            let mist_counter = self.has_expanded_history_rules() && fleet_objective && self.hero == Hero::ZhugeLiang
                && self.lore_flags.iter().any(|flag| flag == "mist_arrows")
                && adverse_current > 0 && cover >= 4
                && self.battle.as_ref().is_some_and(|b| b.played_this_turn > 0);
            if mist_counter {
                let target = self.battle.as_ref().and_then(|b| b.foes.iter().position(|f| f.hp > 0));
                if let Some(idx) = target {
                    let damage = self.deal_enemy_damage_unblockable(idx, 4, "mist_arrows_naval_counter");
                    messages.push(format!("雾江借箭反击前锋{damage}点"));
                    if self.defeated() {
                        return Ok(format!("{}。{}", messages.join("；"), self.win_battle()));
                    }
                }
            }
            // A genuine escort victory needs three resolved raiding turns,
            // intact cargo and cover earned in the final turn. It is never
            // awarded before enemy attacks or for a sinking convoy.
            let grain_objective = self.difficulty.is_some() && self.floor == 2
                && self.last_node == Some(Node::Battle);
            if grain_objective && cover >= 4
                && self.battle.as_ref().is_some_and(|b|
                    b.turn >= 3 && b.convoy_hp.is_some_and(|cargo| cargo >= 4))
            {
                self.combat_event(EventKind::PowerTriggered,
                    "grain_convoy_escorted", 1, Some("convoy".into()));
                messages.push("粮道护送完成：三回合保护辎重并抵达营寨".into());
                return Ok(format!("{}。{}", messages.join("；"), self.win_battle()));
            }
            // A defense- or control-heavy deck can escort the fleet without
            // exterminating every raider. The exit is earned only after four
            // fully resolved enemy turns, the hull still has >=6 durability,
            // and the player actually established fresh cover this turn.
            // This cannot be claimed from a preloaded shield, short-circuit
            // the enemy attack, or bypass a lethal hull raid. Use the normal
            // battle seal and payout, retaining replay/save determinism.
            if fleet_objective && cover > 0
                && self.battle.as_ref().is_some_and(|b|
                    b.turn >= 4 && b.convoy_hp.is_some_and(|hull| hull >= 6))
            {
                self.combat_event(EventKind::PowerTriggered,
                    "naval_escort_delivered", 1, Some("fleet".into()));
                messages.push("水陆护航：四回合交锋后舰队仍完整，成功突围渡江".into());
                return Ok(format!("{}。{}", messages.join("；"), self.win_battle()));
            }
            // Only the paid Jieting water-defense plan can repair its wells.
            // A guard must have contributed cover to a real nonlethal raid;
            // water lost to a lethal raid is never retroactively restored.
            // This is a committed EndTurn effect, not a UI-only forecast.
            if water_objective && self.jieting_plan == Some(JietingPlan::WaterResolved)
                && cover > 0 && actual > 0
            {
                let repaired = {
                    let water = self.battle.as_mut().expect("battle").convoy_hp
                        .as_mut().expect("Jieting water");
                    let before = *water;
                    *water = water.saturating_add(2).min(12);
                    *water - before
                };
                if repaired > 0 {
                    self.combat_event(EventKind::PowerTriggered,
                        "jieting_water_wells_repaired", i32::from(repaired),
                        Some("water".into()));
                    messages.push(format!("守水布防抢修水源{repaired}点"));
                }
            }
        }
        // A siege is won by breaching the gate, not merely clearing defenders.
        // The fifth turn deadline is visible before the player commits to the route.
        if self.battle.as_ref().is_some_and(|b| b.siege_gate_hp.is_some() && b.turn >= SIEGE_TURN_LIMIT) {
            self.record_metric(|c| c.battles_lost = c.battles_lost.saturating_add(1));
            self.capture_turn_metrics(true);
            self.combat_event(EventKind::BattleEnded, "defeat", 0, None);
            self.stage = Stage::Lost;
            self.battle = None;
            return Ok("攻城超时，城门未破，征途结束。".into());
        }
        // The first new-tier encounter is a timed breakout, not an ordinary
        // attrition battle. Defeat is settled through the same authoritative
        // event, metric, and action commit flow as combat death. The announced
        // deadline leaves four full player turns for attack or control.
        if self.difficulty.is_some() && self.floor == 1
            && self.last_node == Some(Node::Battle)
            && self.battle.as_ref().is_some_and(|b| b.turn >= BREAKOUT_TURN_LIMIT)
        {
            self.record_metric(|c| c.battles_lost = c.battles_lost.saturating_add(1));
            self.capture_turn_metrics(true);
            self.combat_event(EventKind::EnemyTechnique, "breakout_timeout", 1, None);
            self.combat_event(EventKind::BattleEnded, "defeat", 0, None);
            self.stage = Stage::Lost;
            self.battle = None;
            return Ok(format!("{}。突围失败：四回合内未击退围军，征途结束。", messages.join("；")));
        }
        // Very long battles can deadlock under entirely defensive decks:
        // Zuo Ci can repeatedly heal while both armies take no net damage.
        // Starting on enemy turn 40, supply exhaustion is an explicitly
        // logged, armor-bypassing battlefield hazard with rising cost.
        // Normal-duration battles (1..39 turns) are mechanically unchanged.
        let turn=self.battle.as_ref().expect("battle").turn;
        if turn>=40 {
            let depletion=1+((turn-40)/4) as i32;
            let actual=depletion.min(self.hp);
            self.hp-=actual;
            self.combat_event(EventKind::DamageReceived,"supply_exhaustion",actual,
                Some("hero".into()));
            messages.push(format!("持久战粮尽（第{turn}回合），失去{actual}体力"));
            if self.hp==0 {
                self.record_metric(|c| c.battles_lost = c.battles_lost.saturating_add(1));
                self.capture_turn_metrics(true);
                self.combat_event(EventKind::BattleEnded, "defeat", 0, None);
                self.stage=Stage::Lost;
                self.battle=None;
                return Ok(format!("{}。军粮枯竭，征途结束。",messages.join("；")));
            }
        }
        self.capture_turn_metrics(true);
        {
            let b = self.battle.as_mut().expect("battle");
            b.block = 0;
            b.weak = b.weak.saturating_sub(1);
            b.vulnerable = b.vulnerable.saturating_sub(1);
            let base_energy = 3 - i32::from(self.modifiers.contains(&ChallengeModifier::ThinSupplies))
                + i32::from(self.relics.iter().any(|r| r == "玉玺"));
            b.energy = (base_energy - i32::from(b.next_turn_energy_penalty)).max(0);
            b.next_turn_energy_penalty = 0;
            b.last_turn_cards = b.played_this_turn;
            b.played_this_turn = 0;
            b.combo = 0;
            b.discard_tokens = 0;
            b.thought_used = false;
            b.turn += 1;
            for foe in &mut b.foes {
                foe.vulnerable = foe.vulnerable.saturating_sub(1);
                foe.weak = foe.weak.saturating_sub(1);
            }
        }
        self.roll_intents();
        self.draw_cards(5 + usize::from(self.relics.iter().any(|r| r == "虎翼")));
        self.combat_event(EventKind::TurnStarted, "hero", 0, None);
        if self.defeated() { return Ok(self.win_battle()); }
        Ok(format!("回合结束：{}。", messages.join("；")))
    }
    fn choose_reward(&mut self, index: usize) -> Result<String, String> {
        let result = if index == 0 {
            "放弃卡牌奖励。".into()
        } else {
            let card = self.rewards.get(index - 1).ok_or("无效奖励编号")?.clone();
            let msg = format!("加入卡牌【{}】。", card.name());
            self.deck.push(card);
            msg
        };
        if self.last_node == Some(Node::Boss) {
            self.boon_choices = self.choose_boons();
            self.stage = Stage::Ancient;
        } else { self.finish_scene(); }
        Ok(result)
    }
    fn choose_boons(&mut self) -> Vec<String> {
        let new_rules = self.has_expanded_history_rules();
        let mut pool: Vec<&str> = items::BOONS.iter().map(|(id,_)| *id)
            .filter(|id| !self.boons.iter().any(|owned| owned == id))
            .filter(|id| !new_rules || match *id {
                "herb_garden" => self.potion_bag.len() < 3,
                "arsenal" => self.deck.iter().any(|card| Self::upgrade_eligible(card, true)),
                _ => true,
            }).collect();
        let mut picks = vec![];
        while !pool.is_empty() && picks.len() < 3 {
            let idx = self.random(pool.len());
            picks.push(pool.remove(idx).to_string());
        }
        picks
    }
    fn choose_boon(&mut self, index: usize) -> Result<String, String> {
        if self.stage != Stage::Ancient { return Err("当前不在先贤赐福场景".into()); }
        let idx = index.checked_sub(1).ok_or("赐福编号从1开始")?;
        let id = self.boon_choices.get(idx).ok_or("无效赐福编号")?.clone();
        match id.as_str() {
            "imperial_seal" => { self.max_hp += 12; self.hp += 12; }
            "blood_oath" => { self.max_hp = (self.max_hp - 8).max(1); self.hp = self.hp.min(self.max_hp).max(1); }
            "caravan" => self.gold += 140,
            "arsenal" => {
                let mut eligible: Vec<usize> = self.deck.iter().enumerate()
                    .filter(|(_,c)| !c.upgraded && c.id != "cursed" && c.id != "quest_tulu")
                    .map(|(i,_)| i).collect();
                for _ in 0..3 {
                    if eligible.is_empty() { break; }
                    let index = self.random(eligible.len());
                    let picked = eligible.remove(index);
                    self.deck[picked].upgraded = true;
                }
            }
            "herb_garden" => {
                // The advertised grant is two bottles, not an unlimited
                // refill. Preserve the shipped refill semantics for old runs.
                let grant = if self.has_expanded_history_rules() { 2 } else { 3 };
                for _ in 0..grant {
                    if self.potion_bag.len() >= 3 { break; }
                    self.potion_bag.push("healing".into());
                }
                self.potions = self.potion_bag.len() as u8;
            }
            "founder" => self.grant_relic(),
            _ => {}
        }
        self.boons.push(id.clone());
        self.finish_scene();
        Ok(format!("获得先贤赐福：{}", items::boon_name(&id)))
    }

    fn enchant_card(&mut self, index: usize, kind: &str) -> Result<String, String> {
        if self.stage != Stage::Camp { return Err("附魔必须在营寨进行".into()); }
        if !matches!(kind, "迅捷" | "锐锋" | "护身" | "明悟") {
            return Err("附魔类型：迅捷 / 锐锋 / 护身 / 明悟".into());
        }
        let idx = index.checked_sub(1).ok_or("牌组编号从1开始")?;
        let card = self.deck.get(idx).ok_or("无效牌组编号")?;
        if card.enchantment.is_some() || matches!(card.id.as_str(), "cursed" | "quest_tulu") {
            return Err("此卡无法附魔".into());
        }
        if self.gold < 35 { return Err("附魔需要35金".into()); }
        self.gold -= 35;
        self.deck[idx].enchantment = Some(kind.to_owned());
        let message = format!("附魔【{}】，获得{kind}效果。", self.deck[idx].name());
        self.finish_scene();
        Ok(message)
    }
    // Use one eligibility rule for explicit, automatic and story upgrades.
    // The unfinished quest is not a playable card and cannot consume a paid
    // upgrade until it transforms. Old campaign action semantics are frozen.
    fn upgrade_eligible(card: &Card, new_rules: bool) -> bool {
        !card.upgraded && card.id != "cursed"
            && (!new_rules || card_spec(&card.id).is_some_and(|spec|
                !matches!(spec.effect, Effect::Unplayable)))
    }

    fn upgrade_card(&mut self, index: usize) -> Result<String, String> {
        if self.stage != Stage::Camp { return Err("只能在营寨升级卡牌".into()); }
        let idx = index.checked_sub(1).ok_or("卡牌编号从1开始")?;
        let new_rules = self.has_expanded_history_rules();
        let card = self.deck.get_mut(idx).ok_or("无效卡牌编号")?;
        if !Self::upgrade_eligible(card, new_rules) { return Err("此卡不可升级".into()); }
        card.upgraded = true;
        let msg = format!("升级【{}】。", card.name());
        self.finish_scene();
        Ok(msg)
    }
    fn remove_card(&mut self, index: usize) -> Result<String, String> {
        if self.stage != Stage::Market { return Err("只能在军市移除卡牌".into()); }
        if self.deck.len() <= 1 { return Err("至少保留一张卡牌".into()); }
        let idx = index.checked_sub(1).ok_or("卡牌编号从1开始")?;
        if idx >= self.deck.len() { return Err("无效卡牌编号".into()); }
        // Prevent an expanded campaign from paying to remove its last
        // playable permanent card and being left with only curses.
        if self.has_expanded_history_rules() && !self.deck.iter().enumerate().any(|(i, card)|
            i != idx && card_spec(&card.id).is_some_and(|spec|
                !matches!(spec.effect, Effect::Unplayable)))
        {
            return Err("移牌后须至少保留一张可打出的牌".into());
        }
        let cost = self.card_removal_price();
        if self.gold < cost { return Err(format!("移牌需要{cost}金")); }
        self.gold -= cost;
        if self.has_expanded_history_rules() {
            self.card_removals = self.card_removals.saturating_add(1);
        }
        let card = self.deck.remove(idx);
        Ok(format!("消耗{cost}金移除【{}】。", card.name()))
    }
    fn choose_camp(&mut self, index: usize) -> Result<String, String> {
        let msg = match index {
            1 => {
                if self.modifiers.contains(&ChallengeModifier::NoRest) {
                    return Err("行军不息挑战禁止营寨休息，可选择升级或操练".into());
                }
                let extra = if self.relics.iter().any(|r| r == "军粮") { 8 } else { 0 };
                let heal = (self.max_hp * 30 / 100).max(1) + extra;
                let actual = heal.min(self.max_hp - self.hp);
                self.hp += actual;
                format!("休整回复{actual}点体力。")
            }
            2 => {
                let index = self.deck.iter().position(|c|
                    Self::upgrade_eligible(c, self.has_expanded_history_rules()))
                    .ok_or("没有可升级的卡牌")? + 1;
                return self.upgrade_card(index);
            }
            3 => {
                let gain = self.camp_drill_hp_gain();
                if self.has_expanded_history_rules() && gain > 0 {
                    self.camp_drills = self.camp_drills.saturating_add(1);
                }
                if gain > 0 {
                    self.max_hp += gain;
                    self.hp += gain;
                    format!("操练兵卒：最大体力+{gain}。")
                } else {
                    "操练军心已臻饱和：士气稳固，最大体力不再叠加。".into()
                }
            }
            _ => return Err("营寨：choose 1 休整、choose 2 升级首张可升级牌、choose 3 操练；升级指定牌用 upgrade N".into()),
        };
        self.finish_scene();
        Ok(msg)
    }
    fn choose_market(&mut self, index: usize) -> Result<String, String> {
        if index == 0 { self.finish_scene(); return Ok("离开军市。".into()); }
        if (1..=3).contains(&index) {
            let idx = index - 1;
            let cost = Self::market_card_price(index).ok_or("军市选项不存在")?;
            if self.gold < cost { return Err(format!("需要{cost}金")); }
            let card = self.market.get(idx).ok_or("该商品已售出")?.clone();
            self.gold -= cost;
            self.market.remove(idx);
            // Market cards are permanent acquisitions, just like reward cards.
            // Never charge and remove a stock item without granting the card.
            let name = card.name();
            self.deck.push(card);
            return Ok(format!("购得【{name}】，花费{cost}金，已加入永久牌组。"));
        }
        match index {
            4 => {
                if self.gold < 55 || self.potions >= 3 { return Err("药剂55金；最多携带3瓶".into()); }
                self.gold -= 55;
                let id = items::POTIONS[self.random(items::POTIONS.len())].0;
                self.potion_bag.push(id.to_owned());
                self.potions = self.potion_bag.len() as u8;
                Ok(format!("购得药剂：{}", items::potion_name(id)))
            }
            5 => {
                let id = self.shop_relic.as_ref().ok_or("遗物已售罄")?.clone();
                if self.gold < 155 { return Err("遗物价格155金".into()); }
                self.gold -= 155;
                if id == "厚甲" { self.max_hp += 8; self.hp += 8; }
                self.relics.push(id.clone()); self.relic_history.push(id.clone());
                self.shop_relic = None;
                Ok(format!("购得遗物【{}】：{}", id, items::relic_name(&id)))
            }
            6 => {
                let idx = self.deck.iter().position(|c| c.id == "cursed")
                    .or_else(|| self.deck.iter().position(|c| c.id == "strike"))
                    .or_else(|| self.has_expanded_history_rules()
                        .then(|| self.deck.iter().position(|c| c.id == "defend")).flatten())
                    .ok_or("无可快捷移除卡牌，用 remove N 指定其他卡牌")? + 1;
                self.remove_card(idx)
            }
            7 => {
                let cost = self.market_upgrade_price().ok_or("军市选项不存在")?;
                if self.market_upgraded {
                    return Err("本处军市整训名额已用完".into());
                }
                let idx = self.deck.iter().position(|c|
                    Self::upgrade_eligible(c, true) && c.id != "quest_tulu")
                    .ok_or("牌组内没有可整训升级的卡牌")?;
                if self.gold < cost { return Err(format!("军市整训升级需要{cost}金")); }
                self.gold -= cost;
                self.deck[idx].upgraded = true;
                self.market_upgraded = true;
                Ok(format!("消耗{cost}金整训升级【{}】。", self.deck[idx].name()))
            }
            _ => Err("军市选项不存在".into()),
        }
    }

    pub fn story_options(&self) -> &'static str {
        match self.event_id {
            0 => "驿站筹粮：1 购粮恢复 / 2 火攻古卷附诅咒 / 3 劫军资",
            1 => "破庙祭祀：1 损血得遗物 / 2 恢复 / 3 离开",
            2 => "渡江船工：1 购粮 / 2 损血赚金 / 3 专属牌",
            3 => "流民投靠：1 买药 / 2 获金 / 3 中立牌",
            4 => "军师论道：1 付费升级 / 2 专属牌 / 3 离开",
            5 => "古战场：1 损血得遗物 / 2 金币附诅咒 / 3 离开",
            6 => "雨夜守寨：1 恢复 / 2 损血增加最大生命 / 3 获金币",
            7 => "奇门阵：1 免费升级 / 2 专属牌附诅咒 / 3 离开",
            8 => "粮道纠纷：1 购粮 / 2 损血换金币 / 3 领药",
            9 => "铁匠相逢：1 付费升级 / 2 中立牌 / 3 离开",
            10 => "故旧重逢：1 恢复 / 2 增加最大生命 / 3 专属牌",
            _ => "星象异变：1 损血得遗物 / 2 获金币 / 3 恢复",
        }
    }

    pub fn story_choice_labels(&self) -> [&'static str; 3] {
        match self.event_id {
            0 => ["1 购粮恢复", "2 火攻古卷附诅咒", "3 劫军资"],
            1 => ["1 损血得遗物", "2 恢复", "3 离开"],
            2 => ["1 购粮", "2 损血赚金", "3 专属牌"],
            3 => ["1 买药", "2 获金", "3 中立牌"],
            4 => ["1 付费升级", "2 专属牌", "3 离开"],
            5 => ["1 损血得遗物", "2 金币附诅咒", "3 离开"],
            6 => ["1 恢复", "2 损血增加最大生命", "3 获金币"],
            7 => ["1 免费升级", "2 专属牌附诅咒", "3 离开"],
            8 => ["1 购粮", "2 损血换金币", "3 领药"],
            9 => ["1 付费升级", "2 中立牌", "3 离开"],
            10 => ["1 恢复", "2 增加最大生命", "3 专属牌"],
            _ => ["1 损血得遗物", "2 获金币", "3 恢复"],
        }
    }
    pub fn active_bonds(&self) -> Vec<&'static lore::Bond> {
        lore::bonds_for(self.hero, &self.lore_flags)
    }
    // Optional, player-initiated alternative at a *real* third-act Story node.
    // Never replace the default scene: existing V1/V2 action replays must retain
    // their historical choice sequence, including Jiang Wei and Wuzhang.
    /// An optional act-II Story-node branch, with three different downstream
    /// tactics. It cannot replace literary decisions or appear in legacy runs.
    fn can_open_wuchao_council(&self) -> bool {
        self.difficulty.is_some()
            && self.hero == Hero::CaoCao
            && self.stage == Stage::Story
            && (self.floor.saturating_sub(1) / self.campaign_rows()) == 1
            && self.wuchao_plan.is_none()
    }

    /// One typed source of truth for the optional fourth Story choice in both
    /// plain CLI and keyboard TUI. Council subchoices are already options 1–3.
    fn can_open_chibi_council(&self) -> bool {
        self.difficulty.is_some()
            && matches!(self.hero, Hero::ZhugeLiang | Hero::SunShangxiang)
            && self.stage == Stage::Story
            && (17..=24).contains(&self.floor)
            && self.chibi_plan.is_none()
    }

    pub fn story_fourth_option(&self) -> Option<&'static str> {
        // Council subchoices exclusively own indices 1–3. Do not leak a
        // historical fourth choice into TUI while the council is active:
        // choose_story would reject it, despite the button being visible.
        if self.in_council() {
            return None;
        }
        if self.optional_responsibility_successor().is_some() {
            Some("保留责任并继续核审")
        } else if self.can_open_yizhou_archive() {
            Some("改查西川责任案卷")
        } else if self.can_open_wuchao_council() {
            Some("召开乌巢军议")
        } else if self.can_open_chibi_council() {
            Some("议定赤壁东风与水军部署")
        } else if self.can_open_jieting_council() {
            Some("召开街亭供水与退路军议")
        } else if self.can_open_xiapi_council() {
            Some("召开下邳破围军议")
        } else if self.can_open_xiangfan_council() {
            Some("议定襄樊水防军议")
        } else {
            None
        }
    }

    fn can_open_xiapi_council(&self) -> bool {
        self.has_expanded_history_rules() && self.hero == Hero::LuBu
            && self.stage == Stage::Story && (17..=31).contains(&self.floor)
            && self.xiapi_plan.is_none()
    }

    fn can_open_xiangfan_council(&self) -> bool {
        self.has_expanded_history_rules() && self.hero == Hero::GuanYu
            && self.stage == Stage::Story && (25..=31).contains(&self.floor)
            && self.xiangfan_plan.is_none()
    }

    /// Preserve an existing literary fourth choice while exposing an independent
    /// historical council in the fifth slot. Council subchoices only use 1–3.
    pub fn story_fifth_option(&self) -> Option<&'static str> {
        let literary_fourth = self.optional_responsibility_successor().is_some()
            || self.can_open_yizhou_archive();
        if !literary_fourth { return None; }
        if self.can_open_chibi_council() {
            Some("议定赤壁东风与水军部署")
        } else if self.can_open_jieting_council() {
            Some("召开街亭供水与退路军议")
        } else {
            None
        }
    }
    fn can_open_jieting_council(&self) -> bool {
        self.difficulty.is_some() && self.hero == Hero::ZhugeLiang
            && self.stage == Stage::Story && (25..=30).contains(&self.floor)
            && self.jieting_plan.is_none()
    }
    fn can_open_yizhou_archive(&self) -> bool {
        self.stage == Stage::Story && self.hero == Hero::ZhugeLiang
            && self.lore_flags.iter().any(|flag| flag == "leiyang_case_record")
            && !self.lore_seen.iter().any(|id| id == "yizhou_map_audit")
            && self.lore_current.as_deref().is_some_and(|id| {
                id != "yizhou_map_audit"
                    && lore::beat(id).is_some_and(|beat| beat.act == 2)
            })
    }
    // An explicit fourth decision retains this ledger and opens the next one
    // at the SAME naturally reached third-act Story node. Choices 1/2/3 keep
    // their old exit semantics; no map/RNG/save-schema changes are needed.
    fn optional_responsibility_successor(&self) -> Option<&'static str> {
        if self.stage != Stage::Story || self.hero != Hero::ZhugeLiang { return None; }
        let current = self.lore_current.as_deref()?;
        let next = match current {
            "yizhou_map_audit" => "fu_pass_review",     // 060 -> 062; 061 is a parallel river plot.
            "fu_pass_review" => "luofeng_mourning",   // 062 -> 063
            "luofeng_mourning" => "jinyan_bridge_review", // 063 -> 064
            // Optional Southern Campaign responsibility archive: every hop has
            // a separate decision, and the current beat's instant reward is
            // forfeited to avoid multiplying cards/gold at one map node.
            "fishbelly_eightfold_report" => "yongan_regency_register", // 084 -> 085
            "yongan_regency_register" => "dengzhi_alliance_dispatch", // 085 -> 086
            "dengzhi_alliance_dispatch" => "nanzhong_yongchang_memorial", // 086 -> 087
            "nanzhong_yongchang_memorial" => "nanzhong_first_release_ledger", // 087 -> 087
            "nanzhong_first_release_ledger" => "lushui_ferry_care", // 087 -> 088
            "lushui_ferry_care" => "xier_spring_civilian_water", // 088 -> 089
            "xier_spring_civilian_water" => "nanzhong_vine_fire_account", // 089 -> 090
            "nanzhong_vine_fire_account" => "nanzhong_local_governance", // 090 -> 090
            _ => return None,
        };
        let beat = lore::beat(current)?;
        let successor = lore::beat(next)?;
        if beat.act != 2 || successor.act != 2
            || successor.prerequisite != Some(beat.flag)
            || self.lore_seen.iter().any(|id| id == current || id == next)
            || beat.prerequisite.is_some_and(|required|
                !self.lore_flags.iter().any(|flag| flag == required))
        { return None; }
        Some(next)
    }
    pub fn lore_hint(&self) -> String {
        if self.xiangfan_plan == Some(XiangfanPlan::Council) {
            return "【襄樊水防·军议】以下均为游戏架空战术推演：\n  1. 乘汛决堤淹七军：耗16金；下战及第四幕关底敌前锋损10血并虚弱2层；第四幕关底支付至多10金水运军资\n  2. 筑堰护民兼顾荆襄：耗6体力；下战我军获12护甲、第四幕关底获14护甲并得3点反击\n  3. 按兵守渡：保留当前资源；下战及第四幕关底敌前锋增8护甲且关底武勇+1".into();
        }
        if self.xiapi_plan == Some(XiapiPlan::Council) {
            return "【下邳破围·军议】以第019回下邳困局为背景的架空战术抉择：\n  1. 分兵夹击突围：耗16金；下战敌前锋损8血、虚弱2并助涨2怒（我军暴露易伤1），下个关底再损6血\n  2. 陷阵营死守：耗6体力；下战获12护甲及武勇+1，下个关底再获10护甲与武勇+1\n  3. 赤兔孤骑冲阵：零耗费；下战怒气+6且首回合多抽1牌（敌全军+8护甲），关底再+4怒（敌+6护甲）".into();
        }
        if self.jieting_plan == Some(JietingPlan::Council) {
            return "【街亭失守·军议】游戏虚构战术推演：\n  1. 扼守水源：耗20金，第四幕下战获14护甲、敌前锋虚弱；有掩护且劫水后未败可抢修至多2点水源；第五幕首战护甲+8\n  2. 上山据险：耗8体力，第四幕下战获20护甲、敌前锋武勇+1；水源战开场先损失4点水源，命中敌军可掩护2点水源、亲自击败敌军可夺回至多4点水源；第五幕首战损失至多12金\n  3. 及时撤退：第四幕下战我军护甲+6、敌前锋护甲+8；若为下一场水源战则预留2点掩护，防御牌实际增加掩护时抢救2点水源；第五幕首战恢复至多8体力".into();
        }
        if self.chibi_plan == Some(ChibiPlan::Council) {
            return "【赤壁东风·水陆军议】以下为游戏架空战术抉择：\n  1. 借东风火攻：耗20金；第三幕下次战斗敌前锋损8体力并易伤2，己军承担1层可扑灭火势；第四幕首战耗至多12金\n  2. 稳守水军：耗8体力；第三幕下次战斗我军获12护甲，敌前锋虚弱1；第四幕首战获6护甲\n  3. 不介入：第三幕下次战斗敌前锋获12护甲，第四幕首战敌前锋武勇+1".into();
        }
        if self.wuchao_plan == Some(WuchaoPlan::Council) {
            return "【官渡乌巢·战术军议】以第030回小说中的袭粮之议为背景；以下均为游戏架空抉择，不改史实。\n  1. 夜袭粮仓：耗20金；下一幕首战前锋失10体力及全部护甲，我军暴露易伤1\n  2. 固守粮道：耗8体力；下一幕首战获得12护甲\n  3. 不介入：保留当前资源，但下一幕首战敌前锋增加12护甲".into();
        }
        if let Some(id) = &self.lore_current
            && let Some(b) = lore::beat(id) {
            let alternative = if self.optional_responsibility_successor().is_some() {
                "\n  4. 保留本卷责任并接续核审下一卷（放弃本卷即时奖励，下一卷仍须独立选择）"
            } else if self.can_open_yizhou_archive() {
                "\n  4. 改查西川图责任案卷（先换卷，再独立选择1/2/3）"
            } else if self.can_open_wuchao_council() {
                "\n  4. 召开乌巢军议（转入有代价的三选一，原事件不领取奖励）"
            } else if self.can_open_chibi_council() {
                "\n  4. 议定赤壁东风与水军部署（独立三选一，放弃本卷即时奖励）"
            } else if self.can_open_jieting_council() {
                "\n  4. 召开街亭供水与退路军议（独立三选一，放弃本卷即时奖励）"
            } else if self.can_open_xiapi_council() {
                "\n  4. 召开下邳破围军议（独立三选一，放弃本卷即时奖励）"
            } else if self.can_open_xiangfan_council() {
                "\n  4. 议定襄樊水防与荆襄军略（独立三选一，放弃本卷即时奖励）"
            } else { "" };
            let fifth = match self.story_fifth_option() {
                Some(label) => format!("\n  5. {label}（保留第4项历史责任选择）"),
                None => String::new(),
            };
            return format!("【演义残卷·第{}回】{}——{}：{}\n  1. {}（结缘并记下因果）\n  2. {}（获得金银，错过羁绊）\n  3. 不介入{}{}",
                b.chapter,b.title,b.character,b.premise,b.vow,b.bargain,alternative,fifth);
        }
        let mut hint = self.story_options().to_string();
        if self.can_open_wuchao_council() {
            hint.push_str("\n  4. 召开乌巢军议（转入有代价的三选一）");
        } else if self.can_open_chibi_council() {
            hint.push_str("\n  4. 议定赤壁东风与水军部署（独立三选一）");
        } else if self.can_open_jieting_council() {
            hint.push_str("\n  4. 召开街亭供水与退路军议（独立三选一）");
        } else if self.can_open_xiapi_council() {
            hint.push_str("\n  4. 召开下邳破围军议（独立三选一）");
        } else if self.can_open_xiangfan_council() {
            hint.push_str("\n  4. 议定襄樊水防与荆襄军略（独立三选一）");
        }
        if let Some(label) = self.story_fifth_option() {
            hint.push_str(&format!("\n  5. {label}（保留第4项历史责任选择）"));
        }
        hint
    }
    fn choose_lore(&mut self, index: usize) -> Result<String, String> {
        let continuation = if index == 4 { self.optional_responsibility_successor() } else { None };
        if !(1..=3).contains(&index) && continuation.is_none() {
            return Err("演义事件请选1、2或3；仅明确开放连审时可选4".into());
        }
        let id = self.lore_current.as_deref().ok_or("没有当前演义章节")?;
        let b = lore::beat(id).ok_or("不存在的演义章节")?;
        let result = match index {
            1 | 4 => {
                if !self.lore_flags.iter().any(|f| f == b.flag) {
                    self.lore_flags.push(b.flag.into());
                }
                // Continuation is an accountable trade-off, not a free source
                // of three extra cards, gold and healing at a single map node.
                // Original choice 1 remains byte-for-byte equivalent in effect.
                let mut narration = if index == 1 {
                    self.hp = (self.hp + b.reward_heal).min(self.max_hp);
                    self.gold += b.reward_gold;
                    self.deck.push(Card::new(b.reward_card));
                    format!("{}：结下【{}】，获得{}金、恢复{}体力并得到【{}】。原著参考第{}回。",
                        b.title,b.flag,b.reward_gold,b.reward_heal,card_spec(b.reward_card).map_or("未知",|spec| spec.name),b.chapter)
                } else {
                    format!("{}：保存【{}】并继续核审下一卷；放弃本卷即时金钱、恢复和卡牌。", b.title,b.flag)
                };
                for egg in lore::newly_completed_eggs(self.hero,&self.lore_flags,&self.easter_unlocked) {
                    self.easter_unlocked.push(egg.id.into());
                    self.gold += egg.reward_gold;
                    self.hp = (self.hp + egg.reward_heal).min(self.max_hp);
                    narration.push_str(&format!(" 隐藏结局【{}】：{}（额外{}金、回复{}体力）",
                        egg.name,egg.hint,egg.reward_gold,egg.reward_heal));
                }
                narration
            }
            2 => {
                // Alternate choice pays immediately but never completes a future foreshadowing key.
                let loot = 30 + b.reward_gold;
                self.hp = (self.hp - 6).max(0);
                if self.has_expanded_history_rules() && self.hp == 0 {
                    format!("{}：逐利耗尽体力，未能取走军资，征途结束。", b.title)
                } else {
                    self.gold += loot;
                    format!("{}：取走{}金，失去6体力；相关后续因果不会因此解锁。",b.title,loot)
                }
            }
            _ => format!("{}：不介入，因果暂且埋入尘埃。",b.title),
        };
        self.lore_seen.push(b.id.into());
        if self.hp == 0 {
            if self.has_expanded_history_rules() {
                // A terminal snapshot must not retain an open Story scene.
                self.lore_current = None;
            }
            self.stage = Stage::Lost;
        } else if b.id == "fengchu" && index == 1
            && !self.lore_seen.iter().any(|seen| seen == "leiyang_review")
        {
            // Both records belong to chapter 57. Keep the player's second decision
            // explicit instead of spending a seventh act-two story map node.
            // Existing V2 saves that already saw Leiyang still exit normally.
            self.lore_current = Some("leiyang_review".into());
            self.stage = Stage::Story;
        } else if let Some(next) = continuation {
            // A fresh decision on the next archive is required. No reward or
            // flag for that next chapter is granted by this transition.
            self.lore_current = Some(next.into());
            self.stage = Stage::Story;
        } else {
            self.finish_scene();
        }
        Ok(result)
    }
    fn choose_story(&mut self, index: usize) -> Result<String, String> {
        if self.xiangfan_plan == Some(XiangfanPlan::Council) {
            let (plan, message) = match index {
                1 if self.gold >= 16 => {
                    self.gold -= 16;
                    (XiangfanPlan::FloodPending, "襄樊决堤：耗16金；下战及第四幕关底敌前锋损血虚弱，关底水运需支付至多10金。")
                }
                1 => return Err("襄樊决堤需要16金".into()),
                2 if self.hp > 6 => {
                    self.hp -= 6;
                    (XiangfanPlan::DikePending, "筑堰护民：耗6体力；下战及第四幕关底我军高护甲兼得反击。")
                }
                2 => return Err("筑堰护民至少需要剩余7体力".into()),
                3 => (XiangfanPlan::HoldPending, "按兵守渡：保留当前资源，但第四幕敌前锋护甲与武勇提升。"),
                _ => return Err("襄樊水防军议请选1、2或3".into()),
            };
            self.xiangfan_plan = Some(plan);
            self.finish_scene();
            return Ok(message.into());
        }
        if self.xiapi_plan == Some(XiapiPlan::Council) {
            let (plan, message) = match index {
                1 if self.gold >= 16 => {
                    self.gold -= 16;
                    (XiapiPlan::SplitPending, "下邳分兵突围：耗16金；下战先手破敌虚弱并得怒气，关底续压敌血。")
                }
                1 => return Err("分兵突围需要16金".into()),
                2 if self.hp > 6 => {
                    self.hp -= 6;
                    (XiapiPlan::DefensePending, "陷阵营死守：耗6体力；下战与关底开场各获高护甲与武勇加成。")
                }
                2 => return Err("陷阵营死守至少需要剩余7体力".into()),
                3 => (XiapiPlan::ChargePending, "赤兔孤骑冲阵：下战多抽1牌兼涨怒气，敌军开场增甲。"),
                _ => return Err("下邳军议请选1、2或3".into()),
            };
            self.xiapi_plan = Some(plan);
            self.finish_scene();
            return Ok(message.into());
        }
        if self.jieting_plan == Some(JietingPlan::Council) {
            let (plan, message) = match index {
                1 if self.gold >= 20 => {
                    self.gold -= 20;
                    (JietingPlan::WaterPending, "街亭守水：耗20金布防；第四幕下战护甲+14、敌前锋虚弱；回合末有掩护并成功守住水源时可抢修至多2点；第五幕首战护甲+8。")
                }
                1 => return Err("街亭守水需要20金".into()),
                2 if self.hp > 8 => {
                    self.hp -= 8;
                    (JietingPlan::HillPending, "街亭据山：耗8体力；第四幕下战护甲+20、敌前锋武勇+1，水源战开场失去4点水源；第五幕首战负担12金断水债务。")
                }
                2 => return Err("街亭据山至少需要剩余9体力".into()),
                3 => (JietingPlan::RetreatPending, "街亭撤退：第四幕下战我军护甲+6、敌前锋护甲+8；下一场水源战预留2点掩护，防御牌有效掩护可抢救2点水源；第五幕首战恢复至多8体力。"),
                _ => return Err("街亭军议请选1、2或3".into()),
            };
            self.jieting_plan = Some(plan);
            self.finish_scene();
            return Ok(message.into());
        }
        if self.chibi_plan == Some(ChibiPlan::Council) {
            let (plan, message) = match index {
                1 if self.gold >= 20 => {
                    self.gold -= 20;
                    (ChibiPlan::FirePending, "赤壁借东风：投入20金；第三幕下次战斗火攻破阵，己军也需扑火；第四幕尚有12金后勤债务。")
                }
                1 => return Err("借东风火攻需要20金".into()),
                2 if self.hp > 8 => {
                    self.hp -= 8;
                    (ChibiPlan::FleetPending, "赤壁水军稳守：耗8体力布阵；第三幕下次战斗获护甲、敌前锋虚弱；第四幕仍有留存舰队。")
                }
                2 => return Err("稳守水军至少需要剩余9体力".into()),
                3 => (ChibiPlan::DeclinePending, "赤壁不介入：保留军资；第三幕下次战斗敌前锋获盾，第四幕首战敌前锋武勇增加。"),
                _ => return Err("赤壁军议请选1、2或3".into()),
            };
            self.chibi_plan = Some(plan);
            self.finish_scene();
            return Ok(message.into());
        }
        if self.wuchao_plan == Some(WuchaoPlan::Council) {
            let (plan, message) = match index {
                1 if self.gold >= 20 => {
                    self.gold -= 20;
                    (WuchaoPlan::RaidPending, "乌巢夜袭：已投入20金，第三幕首战将先破敌阵；己军亦将暴露易伤1。")
                }
                1 => return Err("夜袭乌巢需要20金".into()),
                2 if self.hp > 8 => {
                    self.hp -= 8;
                    (WuchaoPlan::FortifyPending, "乌巢守粮：已耗8体力，第三幕首战将获得12护甲。")
                }
                2 => return Err("守粮至少需要剩余9体力".into()),
                3 => (WuchaoPlan::DeclinePending, "放弃乌巢军议：保留眼前军资，但第三幕首战敌前锋将增加12护甲。"),
                _ => return Err("乌巢军议请选1、2或3".into()),
            };
            self.wuchao_plan = Some(plan);
            self.finish_scene();
            return Ok(message.into());
        }
        if index == 5 && self.story_fifth_option().is_some() {
            if self.can_open_chibi_council() {
                self.chibi_plan = Some(ChibiPlan::Council);
                return Ok("赤壁水陆军议开启：请独立选择1借东风、2稳守水军或3不介入。".into());
            }
            self.jieting_plan = Some(JietingPlan::Council);
            return Ok("街亭军议开启：请独立选择1守水、2据山或3撤退。".into());
        }
        if index == 4 {
            // Keep action dispatch in the same priority order as
            // story_fourth_option() and lore_hint().
            if self.optional_responsibility_successor().is_some() {
                return self.choose_lore(index);
            }
            if self.can_open_wuchao_council() {
                self.wuchao_plan = Some(WuchaoPlan::Council);
                return Ok("乌巢战术军议开启：请独立选择1夜袭、2固守或3不介入。".into());
            }
            if self.can_open_yizhou_archive() {
                self.lore_current = Some("yizhou_map_audit".into());
                return Ok("转查第060回西川图责任案卷；请独立选择1、2或3。".into());
            }
            if self.can_open_chibi_council() {
                self.chibi_plan = Some(ChibiPlan::Council);
                return Ok("赤壁水陆军议开启：请独立选择1借东风、2稳守水军或3不介入。".into());
            }
            if self.can_open_jieting_council() {
                self.jieting_plan = Some(JietingPlan::Council);
                return Ok("街亭军议开启：请独立选择1守水、2据山或3撤退。".into());
            }
            if self.can_open_xiapi_council() {
                self.xiapi_plan = Some(XiapiPlan::Council);
                return Ok("下邳破围军议开启：请独立选择1分兵、2陷阵死守或3赤兔冲阵。".into());
            }
            if self.can_open_xiangfan_council() {
                self.xiangfan_plan = Some(XiangfanPlan::Council);
                return Ok("襄樊水防军议开启：请独立选择1决堤、2筑堰或3按兵。".into());
            }
            return Err("当前没有可选的历史军议或责任案卷".into());
        }
        if self.lore_current.is_some() { return self.choose_lore(index); }
        if !(1..=3).contains(&index) { return Err("奇遇请选 choose 1、2 或 3".into()); }
        let event = self.event_id;
        let cost = match (event,index) {
            (0,1) => 15, (2,1) => 25, (3,1) => 30,
            (4,1) => 40, (8,1) => 20, (9,1) => 40, _ => 0,
        };
        if self.gold < cost { return Err(format!("需要{cost}金")); }
        let new_rules = self.has_expanded_history_rules();
        if new_rules && index == 1 && matches!(event, 0 | 2 | 8)
            && self.hp == self.max_hp
        {
            return Err("体力已满，购粮不会产生恢复；请选择其他奇遇结果".into());
        }
        // Paid medicine must never silently turn into a net gold loss when
        // the three potion slots are full. Free medicine may still convert
        // into its advertised fallback reward.
        if event == 3 && index == 1 && self.potions >= 3 {
            return Err("药剂已满（3瓶），请先使用药剂或选择其他奇遇".into());
        }
        let gold_before = self.gold;
        let treasure_owned = self.relics.iter().any(|r| r == "聚宝");
        self.gold -= cost;
        let msg = match (event,index) {
            (0,1) | (2,1) | (8,1) => {
                self.hp = (self.hp + 18).min(self.max_hp); "购得粮草，回复18体力。"
            }
            (0,2) => {
                self.deck.push(Card::new("huogong")); self.deck.push(Card::new("cursed"));
                "获得火攻古卷，但沾染军心涣散。"
            }
            (0,3) => {
                self.hp = (self.hp - 8).max(0);
                if new_rules && self.hp == 0 {
                    "劫军资耗尽体力，未能取得金币。"
                } else {
                    self.gold += 65;
                    "损失8体力，获得65金。"
                }
            }
            (1,1) | (5,1) | (11,1) => {
                self.hp = (self.hp - if event == 1 { 6 } else { 10 }).max(0);
                if new_rules && self.hp == 0 {
                    // Death is resolved before acquisition; Thick Armor may
                    // not resurrect a hero whose sacrifice was lethal.
                    "献祭耗尽体力，未能获得遗物，征途结束。"
                } else {
                    self.grant_relic(); "献祭体力，获得遗物。"
                }
            }
            (1,2) | (6,1) | (10,1) | (11,3) => {
                self.hp = (self.hp + 15).min(self.max_hp); "恢复15体力。"
            }
            (2,2) | (8,2) => {
                self.hp = (self.hp - 7).max(0);
                if new_rules && self.hp == 0 {
                    "交易耗尽体力，未能取得金币。"
                } else {
                    self.gold += 40;
                    "失去7体力，得到40金。"
                }
            }
            (4,2) | (7,2) => {
                self.deck.push(Card::new("quest_tulu"));
                if event == 7 { self.deck.push(Card::new("cursed")); }
                "得军情图录：再经历3次奇遇后蜕变为决断之牌。"
            }
            (2,3) | (10,3) => {
                let pool = hero_pool(self.hero);
                let picked = pool[self.random(pool.len())];
                self.deck.push(Card::new(picked));
                if event == 7 { self.deck.push(Card::new("cursed")); }
                "获得一张武将专属牌。"
            }
            (3,1) | (8,3) => {
                if self.potions < 3 { self.potion_bag.push("healing".into()); self.potions += 1; }
                else { self.gold += 15; }
                "获得药剂，满栏则转换为15金。"
            }
            (3,2) | (6,3) | (11,2) => {
                self.gold += if event == 11 {45} else {30}; "获得金币。"
            }
            (3,3) | (9,2) => {
                let picked = NEUTRAL_POOL[self.random(NEUTRAL_POOL.len())];
                self.deck.push(Card::new(picked));
                "获得一张中立牌。"
            }
            (4,1) | (7,1) | (9,1) => {
                if let Some(card) = self.deck.iter_mut().find(|c|
                    Self::upgrade_eligible(c, new_rules)) {
                    card.upgraded = true; "获得一次卡牌升级。"
                } else { self.gold += cost; "没有可升级卡牌，退回所付费用。" }
            }
            (5,2) => { self.gold += 60; self.deck.push(Card::new("cursed")); "拾得60金，但附上诅咒。" }
            (6,2) => {
                self.hp = (self.hp - 8).max(0);
                if new_rules && self.hp == 0 {
                    "守寨操练耗尽体力，未能增长体力上限。"
                } else {
                    self.max_hp += 4;
                    "最大体力加4，失去8体力。"
                }
            }
            (10,2) => { self.max_hp += 3; self.hp += 3; "最大体力增加3。" }
            _ => "避开纷争，继续行军。",
        };
        let treasure_triggered = if new_rules {
            treasure_owned && self.hp > 0 && self.gold > gold_before
        } else {
            self.relics.iter().any(|r| r == "聚宝") && msg.contains("金")
        };
        if treasure_triggered { self.gold += 10; }
        if self.hp == 0 { self.stage = Stage::Lost; } else { self.finish_scene(); }
        if new_rules && treasure_triggered {
            Ok(format!("{msg} 聚宝额外获得10金。"))
        } else { Ok(msg.into()) }
    }
    fn use_potion(&mut self, slot: usize, target: usize) -> Result<String, String> {
        if self.stage != Stage::Combat { return Err("只能战斗时使用药剂".into()); }
        let idx = slot.checked_sub(1).ok_or("药剂编号从1开始")?;
        let id = self.potion_bag.get(idx).ok_or("无效药剂编号")?.clone();
        if self.has_expanded_history_rules() && id == "blood" && self.hp <= 4 {
            return Err("血战酒需要支付4点体力并存活，当前体力不足".into());
        }
        let foe_index = if matches!(id.as_str(), "fire" | "poison") {
            Some(self.target_index(target)?)
        } else { None };
        self.potion_bag.remove(idx);
        self.potions = self.potion_bag.len() as u8;
        // All potions enter the same ordered combat journal as cards and powers.
        // Targeted potions were validated before consuming the inventory slot.
        let event_target = foe_index.map(|index| format!("foe:{index}"))
            .or_else(|| (id == "weak").then(|| "all_foes".to_owned()));
        self.combat_event(EventKind::PotionUsed, &id, 1, event_target);
        let label = items::potion_name(&id).to_string();
        match id.as_str() {
            "healing" => self.hp = (self.hp + 16).min(self.max_hp),
            "fire" => self.damage_enemy_fixed(foe_index.expect("target"), 22, "fire"),
            "shield" => self.battle.as_mut().expect("battle").block += 20,
            "energy" => self.battle.as_mut().expect("battle").energy += 2,
            "poison" => self.apply_foe_status(foe_index.expect("target"), "poison", 12),
            "strength" => self.battle.as_mut().expect("battle").strength += 3,
            "insight" => self.draw_cards(3),
            "weak" => {
                // Use the saturating status pipeline for every living foe.
                // This also records one StatusApplied event per affected target.
                let count = self.battle.as_ref().expect("battle").foes.len();
                for index in 0..count {
                    self.apply_foe_status(index, "weak", 3);
                }
            },
            "cleanse" => {
                self.hp = (self.hp + 8).min(self.max_hp);
                let b = self.battle.as_mut().expect("battle");
                b.weak = 0; b.vulnerable = 0;
            }
            "blood" => {
                self.hp = (self.hp - 4).max(1);
                self.battle.as_mut().expect("battle").strength += 5;
            }
            _ => return Err("未知药剂".into()),
        }
        if self.relics.iter().any(|r| r == "青囊") {
            self.hp = (self.hp + 4).min(self.max_hp);
        }
        if self.defeated() { Ok(format!("{label}。{}", self.win_battle())) }
        else { Ok(format!("使用药剂：{label}。")) }
    }
    fn apply_unchecked(&mut self, action: Action) -> Result<Vec<String>, String> {
        let msg = match action {
            Action::Choose { index } => match self.stage {
                Stage::Map => self.choose_route(index)?,
                Stage::Reward => self.choose_reward(index)?,
                Stage::Camp => self.choose_camp(index)?,
                Stage::Market => self.choose_market(index)?,
                Stage::Story => self.choose_story(index)?,
                Stage::Ancient => self.choose_boon(index)?,
                _ => return Err("当前场景无法选择".into()),
            },
            Action::Play { index, target } => self.play(index, target, None)?,
            Action::PlaySelected { index, target, selection } =>
                self.play(index, target, Some(selection))?,
            Action::EndTurn => self.end_turn()?,
            Action::AssaultGate => self.assault_gate()?,
            Action::Upgrade { index } => self.upgrade_card(index)?,
            Action::Enchant { index, kind } => self.enchant_card(index, &kind)?,
            Action::Discard { index } => self.discard_card(index)?,
            Action::RegisterReaction { listener } => {
                if self.mode!=RunMode::Custom || self.stage!=Stage::Combat {
                    return Err("仅自由模式战斗可动态登记事件监听器".into());
                }
                self.battle.as_mut().expect("battle").reactions.install_custom(listener.clone())
                    .map_err(str::to_owned)?;
                format!("已登记动态监听器 {}（优先级 {}，剩余次数 {}）",
                    listener.id,listener.priority,listener.charges)
            },
            Action::UnregisterReaction { id } => {
                if self.mode!=RunMode::Custom || self.stage!=Stage::Combat {
                    return Err("仅自由模式战斗可注销事件监听器".into());
                }
                self.battle.as_mut().expect("battle").reactions.remove_custom(&id)
                    .map_err(str::to_owned)?;
                format!("已注销动态监听器 {id}")
            },
            Action::SetModifier { id, enabled } => {
                if self.mode != RunMode::Custom || self.floor != 0 || self.stage != Stage::Map {
                    return Err("挑战修饰符仅能在自由模式出征前调整".into());
                }
                let modifier = ChallengeModifier::parse(&id).ok_or("未知挑战修饰符")?;
                if enabled {
                    if !self.modifiers.contains(&modifier) {
                        self.modifiers.push(modifier);
                        self.modifiers.sort();
                    }
                } else {
                    self.modifiers.retain(|entry| *entry != modifier);
                }
                format!("挑战修饰符【{}】{}", modifier.name(), if enabled {"已启用"} else {"已停用"})
            },
            Action::SetDoctrine { id } => {
                if !matches!(self.stage,Stage::Map | Stage::Camp) {
                    return Err("仅可在地图或营寨调整战法流派".into());
                }
                self.doctrine = if id=="auto" {None} else {
                    let focus=archetypes::Doctrine::parse(&id)
                        .ok_or("未知战法代码；输入 doctrine 查看可选战法")?;
                    if focus.hero()!=self.hero {
                        return Err("此战法不属于当前武将".into());
                    }
                    Some(focus)
                };
                self.doctrine_status()
            },
            Action::SetExpandedVariants { act1, act2, act3, act4, act5 } => {
                if self.difficulty.is_none() || self.floor != 0 || self.stage != Stage::Map {
                    return Err("五幕变体只能在新制战役进入第一层前设置".into());
                }
                if [act1, act2, act3, act4, act5].iter().any(|n| *n > 1) {
                    return Err("每幕仅允许变体0或1".into());
                }
                self.variants = Some([act1, act2, 8 | act3 | (act4 << 1) | (act5 << 2)]);
                format!("五幕章节已选：{act1}/{act2}/{act3}/{act4}/{act5}")
            },
            Action::SetVariants { act1, act2, act3 } => {
                if self.floor != 0 || self.stage != Stage::Map {
                    return Err("只能在进入第一层前设置章节变体".into());
                }
                if [act1,act2,act3].iter().any(|n| *n > 1) {
                    return Err("每幕仅允许变体0或1".into());
                }
                self.variants = Some([act1,act2,act3]);
                format!("自定义章节已选：{act1}/{act2}/{act3}")
            },
            Action::Remove { index } => self.remove_card(index)?,
            Action::UsePotionAt { slot, target } => self.use_potion(slot, target)?,
            Action::UsePotion => self.use_potion(1, 1)?,
        };
        self.revision = self.revision.saturating_add(1);
        self.log.push(msg.clone());
        if self.log.len() > 12 { self.log.remove(0); }
        self.validate()?;
        Ok(vec![msg])
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn secondary_choices_share_resolver_order_and_never_mutate_snapshot() {
        let mut game = Game::new(Hero::ZhugeLiang, 983);
        game.apply(Action::Choose { index: 1 }).unwrap();
        {
            let battle = game.battle.as_mut().unwrap();
            battle.hand = vec![Card::new("xingpan_tutor")];
            battle.draw = vec![Card::new("defend"), Card::new("strike"), Card::new("qinglong")];
        }
        let before = game.to_json().unwrap();
        let candidates = game.secondary_choices(1).unwrap().unwrap();
        assert_eq!(candidates.iter().map(|(n, c)| (*n, c.id.as_str())).collect::<Vec<_>>(),
            vec![(1, "qinglong"), (2, "strike")]);
        assert_eq!(game.to_json().unwrap(), before);
        assert!(game.secondary_choices(0).is_err());
        assert!(game.secondary_choices(2).is_err());
        assert!(game.apply(Action::PlaySelected { index: 1, target: 1, selection: 3 }).is_err());
        assert_eq!(game.to_json().unwrap(), before);
        game.apply(Action::PlaySelected { index: 1, target: 1, selection: 2 }).unwrap();
        assert!(game.battle.as_ref().unwrap().hand.iter().any(|c| c.id == "strike"));

        let battle = game.battle.as_mut().unwrap();
        battle.hand = vec![Card::new("feiyu_copy")];
        battle.discard = vec![Card::new("strike"), Card::new("defend")];
        assert_eq!(game.secondary_choices(1).unwrap().unwrap().iter()
            .map(|(n, c)| (*n, c.id.as_str())).collect::<Vec<_>>(),
            vec![(1, "defend"), (2, "strike")]);
    }
    use super::*;
    #[test]
    fn invalid_economy_and_zero_max_hp_enemy_snapshots_are_rejected() {
        let mut game = Game::new(Hero::GuanYu, 96011);
        let intact = game.to_json().unwrap();
        game.gold = -1;
        assert!(Game::from_json(&game.to_json().unwrap()).unwrap_err().contains("存档属性无效"));
        assert_eq!(Game::from_json(&intact).unwrap().to_json().unwrap(), intact);
        game.gold = 90;
        game.apply(Action::Choose { index: 1 }).unwrap();
        let battle_intact = game.to_json().unwrap();
        game.battle.as_mut().unwrap().foes[0].max_hp = 0;
        assert!(Game::from_json(&game.to_json().unwrap()).unwrap_err().contains("无效战斗数据"));
        assert_eq!(Game::from_json(&battle_intact).unwrap().to_json().unwrap(), battle_intact);
    }
    #[test]
    fn market_card_purchase_adds_exactly_one_permanent_card_and_is_atomic() {
        let mut g = Game::new(Hero::GuanYu, 93401);
        g.stage = Stage::Market;
        g.last_node = Some(Node::Market);
        g.market = vec![Card::new("huogong")];
        g.gold = 90;
        let deck_before = g.deck.len();
        let revision = g.revision;
        let untouched = g.to_json().unwrap();
        assert!(g.apply(Action::Choose { index: 2 }).is_err());
        assert_eq!(g.to_json().unwrap(), untouched,
            "buying an unavailable market slot must not spend gold or RNG");
        let messages = g.apply(Action::Choose { index: 1 }).unwrap();
        assert!(messages[0].contains("已加入永久牌组"));
        assert_eq!(g.gold, 45);
        assert_eq!(g.deck.len(), deck_before + 1);
        assert_eq!(g.deck.iter().filter(|c| c.id == "huogong").count(), 1);
        assert!(g.market.is_empty());
        assert_eq!(g.revision, revision + 1);
        let snapshot = g.to_json().unwrap();
        let restored = Game::from_json(&snapshot).unwrap();
        assert_eq!(restored.to_json().unwrap(), snapshot);
        assert_eq!(restored.deck.last().unwrap().id, "huogong");
        assert!(g.apply(Action::Choose { index: 1 }).is_err());
        assert_eq!(g.to_json().unwrap(), snapshot,
            "sold-out stock cannot be charged a second time");
        g.apply(Action::Choose { index: 0 }).unwrap();
        assert_eq!(g.stage, Stage::Map);
        assert_eq!(g.deck.iter().filter(|c| c.id == "huogong").count(), 1);
    }
    #[test]
    fn market_card_purchase_rejects_insufficient_funds_without_state_drift() {
        let mut g = Game::new(Hero::ZhugeLiang, 93402);
        g.stage = Stage::Market;
        g.market = vec![Card::new("huogong")];
        g.gold = 44;
        let snapshot = g.to_json().unwrap();
        assert!(g.apply(Action::Choose { index: 1 }).is_err());
        assert_eq!(g.to_json().unwrap(), snapshot);
    }
    #[test]
    fn capped_power_and_debuff_events_report_effective_changes_only() {
        let mut g = Game::new(Hero::ZhugeLiang, 93409);
        g.apply(Action::Choose { index: 1 }).unwrap();
        g.gain_power(PowerId::WisdomOnDraw, 97);
        g.gain_power(PowerId::WisdomOnDraw, 10);
        g.gain_power(PowerId::WisdomOnDraw, 3);
        assert_eq!(g.power_stacks(PowerId::WisdomOnDraw), 99);
        let gained: Vec<_> = g.battle.as_ref().unwrap().events.iter()
            .filter(|e| e.kind == EventKind::PowerGained)
            .map(|e| e.amount).collect();
        assert_eq!(gained, vec![97, 2], "capped powers cannot emit fictitious extra stacks");

        let b = g.battle.as_mut().unwrap();
        b.weak = 254;
        b.vulnerable = 255;
        let before = b.event_seq;
        g.apply_hero_status("weak", 3);
        g.apply_hero_status("vulnerable", 3);
        let b = g.battle.as_ref().unwrap();
        assert_eq!((b.weak, b.vulnerable), (255, 255));
        let status: Vec<_> = b.events.iter().filter(|e|
            e.seq > before && e.kind == EventKind::StatusApplied).collect();
        assert_eq!(status.len(), 1);
        assert_eq!((status[0].source.as_str(), status[0].amount),
            ("weak", 1));
        let snapshot = g.to_json().unwrap();
        assert_eq!(Game::from_json(&snapshot).unwrap().to_json().unwrap(), snapshot);
    }

    #[test]
    fn fire_potion_is_flat_blockable_damage_with_attributed_events() {
        let mut g = Game::new(Hero::GuanYu, 93410);
        g.apply(Action::Choose { index: 1 }).unwrap();
        {
            let b = g.battle.as_mut().unwrap();
            b.foes[0].max_hp = 250;
            b.foes[0].hp = 250;
            b.foes[0].block = 5;
            b.foes[0].vulnerable = 2;
            b.weak = 3;
            b.strength = 18;
            b.momentum = 30;
        }
        g.potion_bag = vec!["fire".into()];
        g.potions = 1;
        let initial_seq = g.battle.as_ref().unwrap().event_seq;
        g.apply(Action::UsePotionAt { slot: 1, target: 1 }).unwrap();
        let b = g.battle.as_ref().unwrap();
        assert_eq!(b.foes[0].hp, 233, "fire should deal 22 minus 5 armor, without attack modifiers");
        assert_eq!(b.foes[0].block, 0);
        let events: Vec<_> = b.events.iter().filter(|e| e.seq > initial_seq).collect();
        assert_eq!(events[0].kind, EventKind::PotionUsed);
        assert_eq!(events[0].source, "fire");
        assert_eq!(events[1].kind, EventKind::DamageDealt);
        assert_eq!(events[1].source, "fire");
        assert_eq!(events[1].amount, 17);
        let snapshot = g.to_json().unwrap();
        assert_eq!(Game::from_json(&snapshot).unwrap().to_json().unwrap(), snapshot);
        assert!(g.apply(Action::UsePotionAt { slot: 1, target: 1 }).is_err());
        assert_eq!(g.to_json().unwrap(), snapshot, "invalid second use must be atomic");
    }

    #[test]
    fn discard_power_and_feishi_do_not_inherit_card_attack_multipliers() {
        let mut g = Game::new(Hero::SunShangxiang, 93411);
        g.apply(Action::Choose { index: 1 }).unwrap();
        g.gain_power(PowerId::ArrowsOnDiscard, 1);
        {
            let b = g.battle.as_mut().unwrap();
            b.foes[0].max_hp = 250;
            b.foes[0].hp = 250;
            b.foes[0].block = 2;
            b.foes[0].vulnerable = 3;
            b.weak = 2;
            b.strength = 20;
            b.discard_tokens = 2;
            b.hand = vec![Card::new("defend"), Card::new("feishi")];
        }
        g.apply(Action::Discard { index: 1 }).unwrap();
        assert_eq!(g.battle.as_ref().unwrap().foes[0].hp, 248,
            "power deals 4 flat damage minus 2 armor");
        g.apply(Action::Discard { index: 1 }).unwrap();
        let b = g.battle.as_ref().unwrap();
        assert_eq!(b.foes[0].hp, 237, "second power 4 + feishi 7, neither scaled");
        let damage_events: Vec<_> = b.events.iter().filter(|e|
            e.kind == EventKind::DamageDealt && matches!(e.source.as_str(),
                "arrows_on_discard" | "feishi")).collect();
        assert_eq!(damage_events.iter().map(|e| (e.source.as_str(), e.amount)).collect::<Vec<_>>(),
            vec![("arrows_on_discard", 2), ("arrows_on_discard", 4), ("feishi", 7)]);
        let saved = g.to_json().unwrap();
        assert_eq!(Game::from_json(&saved).unwrap().to_json().unwrap(), saved);
    }

    #[test]
    fn fixed_damage_kill_emits_one_attributed_death_and_triggers_victory_drum() {
        let mut g = Game::new(Hero::GuanYu, 93412);
        g.apply(Action::Choose { index: 1 }).unwrap();
        g.gain_power(PowerId::VictoryDrum, 2);
        {
            let b = g.battle.as_mut().unwrap();
            b.foes[0].hp = 8;
            b.foes[0].block = 0;
            b.energy = 0;
        }
        let seq = g.battle.as_ref().unwrap().event_seq;
        g.damage_enemy_fixed(0, 22, "fire");
        let b = g.battle.as_ref().unwrap();
        assert_eq!(b.foes[0].hp, 0);
        assert_eq!(b.energy, 2);
        let events: Vec<_> = b.events.iter().filter(|e| e.seq > seq).collect();
        assert_eq!(events.iter().map(|e| e.kind).collect::<Vec<_>>(),
            vec![EventKind::DamageDealt, EventKind::FoeDefeated, EventKind::PowerTriggered]);
        assert_eq!(events[0].source, "fire");
        assert_eq!(events[1].source, "fire");
        assert_eq!(events[2].source, "victory_drum");
    }

    #[test]
    fn piercing_card_ignores_armor_without_scaling_and_keeps_its_source() {
        let mut game = Game::new(Hero::GuanYu, 97501);
        game.apply(Action::Choose { index: 1 }).unwrap();
        {
            let battle = game.battle.as_mut().unwrap();
            battle.foes[0].hp = 25;
            battle.foes[0].block = 90;
            battle.foes[0].vulnerable = 3;
            battle.strength = 50;
            battle.weak = 2;
            battle.hand = vec![Card::new("jianshu")];
        }
        let cursor = game.battle.as_ref().unwrap().event_seq;
        game.apply(Action::Play { index: 1, target: 1 }).unwrap();
        let battle = game.battle.as_ref().unwrap();
        assert_eq!(battle.foes[0].hp, 18);
        assert_eq!(battle.foes[0].block, 90);
        let hits: Vec<_> = battle.events.iter().filter(|e|
            e.seq > cursor && e.kind == EventKind::DamageDealt).collect();
        assert_eq!(hits.len(), 1);
        assert_eq!((hits[0].source.as_str(), hits[0].amount), ("pierce", 7));
        let saved = game.to_json().unwrap();
        assert_eq!(Game::from_json(&saved).unwrap().to_json().unwrap(), saved);
    }

    #[test]
    fn troop_damage_routes_through_settlement_and_counts_only_health_loss() {
        let mut game = Game::new(Hero::CaoCao, 97502);
        game.apply(Action::Choose { index: 1 }).unwrap();
        game.gain_power(PowerId::VictoryDrum, 2);
        {
            let battle = game.battle.as_mut().unwrap();
            battle.foes[0].hp = 7;
            battle.foes[0].block = 4;
            battle.troops_hp = 20;
            battle.troops_attack = 15;
            battle.energy = 0;
        }
        let cursor = game.battle.as_ref().unwrap().event_seq;
        game.troop_attack();
        let battle = game.battle.as_ref().unwrap();
        assert_eq!(battle.foes[0].hp, 0);
        assert_eq!(battle.foes[0].block, 0);
        assert_eq!(game.telemetry.totals.troop_damage, 7);
        assert_eq!(battle.energy, 2);
        let events: Vec<_> = battle.events.iter().filter(|e| e.seq > cursor).collect();
        assert_eq!(events.iter().map(|e| e.kind).collect::<Vec<_>>(),
            vec![EventKind::DamageDealt, EventKind::FoeDefeated, EventKind::PowerTriggered]);
        assert_eq!(events[0].source, "troops");
        assert_eq!(events[0].amount, 7);
        let cursor_after_kill = battle.event_seq;
        game.deal_enemy_damage(0, 15, "troops");
        assert_eq!(game.telemetry.totals.troop_damage, 7, "no second hit on a corpse");
        assert_eq!(game.battle.as_ref().unwrap().event_seq, cursor_after_kill);
    }

    #[test]
    fn thorn_retaliation_observes_hit_before_unblockable_death() {
        let mut game = Game::new(Hero::GuanYu, 97503);
        game.apply(Action::Choose { index: 1 }).unwrap();
        game.gain_power(PowerId::VictoryDrum, 1);
        {
            let battle = game.battle.as_mut().unwrap();
            battle.foes[0].hp = 4;
            battle.foes[0].block = 50;
            battle.thorns = 6;
            battle.block = 0;
            battle.energy = 0;
        }
        let cursor = game.battle.as_ref().unwrap().event_seq;
        game.enemy_attack(0, 2);
        let battle = game.battle.as_ref().unwrap();
        assert_eq!(battle.foes[0].hp, 0);
        assert_eq!(battle.foes[0].block, 50);
        assert_eq!(battle.energy, 1);
        let events: Vec<_> = battle.events.iter().filter(|e| e.seq > cursor).collect();
        assert_eq!(events.iter().map(|e| e.kind).collect::<Vec<_>>(),
            vec![EventKind::DamageReceived, EventKind::DamageDealt,
                 EventKind::FoeDefeated, EventKind::PowerTriggered]);
        assert_eq!(events[1].source, "thorns");
        assert_eq!(events[1].amount, 4);
        let cursor_after_kill = events.last().unwrap().seq;
        game.deal_enemy_damage_unblockable(0, 6, "thorns");
        assert_eq!(game.battle.as_ref().unwrap().event_seq, cursor_after_kill);
    }

    #[test]
    fn poison_tick_bypasses_armor_and_reports_exact_damage() {
        let mut game = Game::new(Hero::GuanYu, 97504);
        game.apply(Action::Choose { index: 1 }).unwrap();
        {
            let battle = game.battle.as_mut().unwrap();
            battle.foes[0].hp = 20;
            battle.foes[0].block = 10;
            battle.foes[0].poison = 3;
            battle.troops_hp = 0;
            battle.troops_attack = 0;
        }
        let cursor = game.battle.as_ref().unwrap().event_seq;
        game.end_turn().unwrap();
        let battle = game.battle.as_ref().unwrap();
        assert_eq!(battle.foes[0].hp, 17);
        let poison_events: Vec<_> = battle.events.iter().filter(|e|
            e.seq > cursor && e.source == "poison" && e.kind == EventKind::DamageDealt).collect();
        assert_eq!(poison_events.len(), 1);
        assert_eq!(poison_events[0].amount, 3);
        assert_eq!(battle.foes[0].poison, 2);
    }

    #[test]
    fn thorn_kill_interrupts_thunder_follow_up_and_preserves_event_order() {
        let mut g = Game::new(Hero::GuanYu, 93201);
        g.apply(Action::Choose { index: 1 }).unwrap();
        {
            let b = g.battle.as_mut().unwrap();
            b.foes[0].hp = 1;
            b.foes[0].block = 0;
            b.foes[0].phase = 1;
            b.thorns = 5;
            b.block = 0;
        }
        let before = g.battle.as_ref().unwrap().event_seq;
        let message = g.boss_signature(0, BossMove::Thunder(8));
        let b = g.battle.as_ref().unwrap();
        assert_eq!(b.foes[0].hp, 0);
        assert_eq!(b.weak, 0, "a defeated caster cannot apply delayed weakness");
        assert!(message.contains("虚弱效果中断"));
        let events = b.events.iter().filter(|event| event.seq > before).collect::<Vec<_>>();
        assert_eq!(events.iter().map(|event| event.kind).collect::<Vec<_>>(),
            vec![EventKind::EnemyTechnique, EventKind::DamageReceived,
                EventKind::DamageDealt, EventKind::FoeDefeated]);
        assert_eq!(events.last().unwrap().source, "thorns");
        let snapshot = g.to_json().unwrap();
        assert_eq!(Game::from_json(&snapshot).unwrap().to_json().unwrap(), snapshot);
    }
    #[test]
    fn thorn_kill_interrupts_tyrant_levy_before_gold_is_taken() {
        let mut g = Game::new(Hero::GuanYu, 93202);
        g.apply(Action::Choose { index: 1 }).unwrap();
        {
            let b = g.battle.as_mut().unwrap();
            b.foes[0].hp = 1;
            b.foes[0].block = 0;
            b.foes[0].phase = 1;
            b.thorns = 5;
        }
        let gold = g.gold;
        let result = g.boss_signature(0, BossMove::TyrantLevy(8));
        assert_eq!(g.gold, gold);
        assert_eq!(g.battle.as_ref().unwrap().foes[0].hp, 0);
        assert!(result.contains("掠夺中断"));
        assert_eq!(g.battle.as_ref().unwrap().events.iter()
            .filter(|event| event.kind == EventKind::FoeDefeated && event.source == "thorns")
            .count(), 1);
    }
    #[test]
    fn mutual_lethal_attack_and_thorns_is_still_a_player_loss() {
        let mut g = Game::new(Hero::GuanYu, 93203);
        g.apply(Action::Choose { index: 1 }).unwrap();
        g.hp = 1;
        {
            let b = g.battle.as_mut().unwrap();
            b.foes[0].hp = 1;
            b.foes[0].block = 0;
            b.foes[0].phase = 1;
            b.foes[0].intent = Intent::Attack(40);
            b.thorns = 5;
            b.block = 0;
            b.troops_hp = 0;
        }
        g.apply(Action::EndTurn).unwrap();
        assert_eq!(g.hp, 0);
        assert_eq!(g.stage, Stage::Lost, "simultaneous lethal damage cannot grant victory");
    }
    #[test]
    fn last_foe_thorns_counterattack_wins_in_enemy_turn_without_phantom_round() {
        let mut g = Game::new(Hero::GuanYu, 93231);
        g.apply(Action::Choose { index: 1 }).unwrap();
        {
            let b = g.battle.as_mut().unwrap();
            b.foes[0].hp = 1;
            b.foes[0].block = 0;
            b.foes[0].intent = Intent::Attack(0);
            b.thorns = 5;
            b.block = 0;
            b.troops_hp = 0;
        }
        let result = g.apply(Action::EndTurn).unwrap().join("");
        assert!(result.contains("反击清场"), "the CLI/TUI should explain the win: {result}");
        assert_eq!(g.stage, Stage::Reward);
        assert!(g.battle.is_none());
        assert_eq!(g.telemetry.totals.battles_won, 1);
        assert_eq!(g.telemetry.totals.battles_lost, 0);
        assert_eq!(g.telemetry.totals.turns_completed, 0,
            "the reward should not be preceded by a phantom new turn");
        assert_eq!(g.telemetry.recent_turns.last().unwrap().turn, 1);
        assert!(!g.telemetry.recent_turns.last().unwrap().completed);
        let json = g.to_json().unwrap();
        assert_eq!(Game::from_json(&json).unwrap().to_json().unwrap(), json);
    }

    #[test]
    fn last_foe_thorns_kill_precedes_lethal_turn_44_supply_attrition() {
        let mut g = Game::new(Hero::GuanYu, 93232);
        g.apply(Action::Choose { index: 1 }).unwrap();
        g.hp = 1;
        {
            let b = g.battle.as_mut().unwrap();
            b.turn = 44; // Would lose 2 health to supply attrition without early settlement.
            b.foes[0].hp = 1;
            b.foes[0].block = 0;
            b.foes[0].intent = Intent::Attack(0);
            b.thorns = 5;
            b.block = 0;
            b.troops_hp = 0;
        }
        let result = g.apply(Action::EndTurn).unwrap().join("");
        assert!(result.contains("反击清场"));
        assert_eq!(g.stage, Stage::Reward);
        assert_eq!(g.hp, 1, "supply exhaustion must not run after the last foe dies");
        assert_eq!(g.telemetry.totals.battles_won, 1);
        assert_eq!(g.telemetry.totals.battles_lost, 0);
        assert_eq!(g.telemetry.recent_turns.last().unwrap().turn, 44);
        assert!(!g.telemetry.recent_turns.last().unwrap().completed);
        assert_eq!(g.revision, 2);
    }

    #[test]
    fn lethal_hero_damage_still_precedes_last_foe_thorns_victory_on_turn_44() {
        let mut g = Game::new(Hero::GuanYu, 93233);
        g.apply(Action::Choose { index: 1 }).unwrap();
        g.hp = 1;
        {
            let b = g.battle.as_mut().unwrap();
            b.turn = 44;
            b.foes[0].hp = 1;
            b.foes[0].block = 0;
            b.foes[0].intent = Intent::Attack(10);
            b.thorns = 5;
            b.block = 0;
            b.troops_hp = 0;
        }
        g.apply(Action::EndTurn).unwrap();
        assert_eq!(g.hp, 0);
        assert_eq!(g.stage, Stage::Lost);
        assert_eq!(g.telemetry.totals.battles_won, 0);
        assert_eq!(g.telemetry.totals.battles_lost, 1);
    }

    #[test]
    fn poison_potion_uses_status_pipeline_and_triggers_power_once() {
        let mut game = Game::new(Hero::ZhugeLiang, 8181);
        game.apply(Action::Choose { index: 1 }).unwrap();
        game.gain_power(PowerId::ToxicReversal, 2);
        game.potion_bag = vec!["poison".into()];
        game.potions = 1;
        let previous_seq = game.battle.as_ref().unwrap().event_seq;
        game.apply(Action::UsePotionAt { slot: 1, target: 1 }).unwrap();
        let battle = game.battle.as_ref().unwrap();
        assert_eq!(battle.foes[0].poison, 14);
        let emitted = battle.events.iter().filter(|event| event.seq > previous_seq)
            .collect::<Vec<_>>();
        assert_eq!(emitted.iter().map(|event| event.kind).collect::<Vec<_>>(),
            vec![EventKind::PotionUsed, EventKind::StatusApplied,
                EventKind::PowerTriggered, EventKind::StatusApplied]);
        assert_eq!(emitted[0].source, "poison");
        assert_eq!(emitted[0].target.as_deref(), Some("foe:0"));
        assert_eq!(emitted[1].amount, 12);
        assert_eq!(emitted[2].amount, 2);
        assert_eq!(emitted[3].source, "poison:toxic_reversal");
        assert_eq!(emitted[3].amount, 2);
        assert_eq!(emitted[3].target.as_deref(), Some("foe:0"));
        assert_eq!(game.potions, 0);
        let snapshot = game.to_json().unwrap();
        assert_eq!(Game::from_json(&snapshot).unwrap().to_json().unwrap(), snapshot);
    }
    #[test]
    fn weak_potion_saturates_and_records_only_living_targets() {
        let mut game = Game::new(Hero::GuanYu, 8182);
        game.apply(Action::Choose { index: 1 }).unwrap();
        let battle = game.battle.as_mut().unwrap();
        let foe = battle.foes[0].clone();
        battle.foes = vec![foe.clone(), foe.clone(), foe];
        battle.foes[0].weak = 254;
        battle.foes[2].hp = 0;
        game.potion_bag = vec!["weak".into()];
        game.potions = 1;
        let previous_seq = game.battle.as_ref().unwrap().event_seq;
        game.apply(Action::UsePotionAt { slot: 1, target: 999 }).unwrap();
        let battle = game.battle.as_ref().unwrap();
        assert_eq!(battle.foes[0].weak, 255);
        assert_eq!(battle.foes[1].weak, 3);
        assert_eq!(battle.foes[2].weak, 0);
        let emitted = battle.events.iter().filter(|event| event.seq > previous_seq)
            .collect::<Vec<_>>();
        assert_eq!(emitted.len(), 3);
        assert_eq!(emitted[0].kind, EventKind::PotionUsed);
        assert_eq!(emitted[0].target.as_deref(), Some("all_foes"));
        assert_eq!(emitted[1].kind, EventKind::StatusApplied);
        assert_eq!(emitted[1].amount, 1);
        assert_eq!(emitted[2].kind, EventKind::StatusApplied);
        assert_eq!(emitted[2].amount, 3);
    }
    #[test]
    fn invalid_targeted_potion_is_atomic_including_journal_and_inventory() {
        let mut game = Game::new(Hero::GuanYu, 8183);
        game.apply(Action::Choose { index: 1 }).unwrap();
        game.potion_bag = vec!["poison".into()];
        game.potions = 1;
        let before = game.to_json().unwrap();
        assert!(game.apply(Action::UsePotionAt { slot: 1, target: 999 }).is_err());
        assert_eq!(game.to_json().unwrap(), before);
    }
    #[test]
    fn snapshot_survives_mid_combat() {
        let mut game = Game::new(Hero::GuanYu, 2026);
        game.apply(Action::Choose { index: 1 }).unwrap();
        assert_eq!(game.stage, Stage::Combat);
        let snapshot = game.to_json().unwrap();
        let mut restored = Game::from_json(&snapshot).unwrap();
        assert_eq!(restored.rng_state, game.rng_state);
        assert_eq!(restored.battle.as_ref().unwrap().hand.len(), game.battle.as_ref().unwrap().hand.len());
        assert_eq!(restored.to_json().unwrap(), snapshot);
        game.apply(Action::EndTurn).unwrap();
        restored.apply(Action::EndTurn).unwrap();
        assert_eq!(game.to_json().unwrap(), restored.to_json().unwrap());
    }
    #[test]
    fn invalid_actions_do_not_spend_energy_or_advance_revision() {
        let mut game = Game::new(Hero::LuBu, 8);
        game.apply(Action::Choose { index: 1 }).unwrap();
        let previous = game.to_json().unwrap();
        assert!(game.apply(Action::Play { index: 999, target: 1 }).is_err());
        assert_eq!(previous, game.to_json().unwrap());
    }
    #[test]
    fn map_has_three_boss_floors() {
        let mut game = Game::new(Hero::CaoCao, 7);
        for floor in 1..=MAX_FLOOR {
            game.floor = floor - 1;
            game.refresh_route();
            assert_eq!(game.route.iter().all(|node| *node == Node::Boss),
                floor.is_multiple_of(7));
        }
    }
    #[test]
    fn corrupt_snapshot_rejected() {
        let game = Game::new(Hero::ZhugeLiang, 2);
        let json = game.to_json().unwrap().replace("\"version\": 2", "\"version\": 99");
        assert!(Game::from_json(&json).is_err());
    }

    #[test]
    fn every_original_card_is_playable_and_serializable() {
        let classes = [Hero::GuanYu, Hero::ZhugeLiang, Hero::SunShangxiang, Hero::CaoCao, Hero::LuBu];
        let mut all = vec!["strike", "defend"];
        all.extend(REWARD_POOL.iter().copied());
        all.extend(NEUTRAL_POOL.iter().copied());
        for hero in classes { all.extend(hero_pool(hero).iter().copied()); }
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len() + 3, content::card_count());
        for id in all {
            let mut g = Game::new(Hero::GuanYu, 42);
            g.apply(Action::Choose { index: 1 }).unwrap();
            let b = g.battle.as_mut().unwrap();
            b.energy = 99;
            b.hand = vec![Card::new(id)];
            for foe in &mut b.foes { foe.max_hp = 10000; foe.hp = 10000; }
            assert!(g.apply(Action::Play { index: 1, target: 1 }).is_ok(), "unplayable card {id}");
            let json = g.to_json().unwrap();
            assert!(Game::from_json(&json).is_ok(), "invalid snapshot after {id}");
        }
    }
    #[test]
    fn each_hero_passive_has_a_distinct_mechanical_effect() {
        let entries = [
            (Hero::GuanYu, "strike"), (Hero::ZhugeLiang, "defend"),
            (Hero::SunShangxiang, "strike"), (Hero::CaoCao, "defend"),
            (Hero::LuBu, "xuezhai"),
        ];
        for (hero, card) in entries {
            let mut g = Game::new(hero, 321);
            g.apply(Action::Choose { index: 1 }).unwrap();
            let b = g.battle.as_mut().unwrap();
            b.energy = 99;
            b.hand = vec![Card::new(card)];
            g.apply(Action::Play { index: 1, target: 1 }).unwrap();
            let b = g.battle.as_ref().unwrap();
            assert!(match hero {
                Hero::GuanYu => b.momentum > 0,
                Hero::ZhugeLiang => b.scheme > 0,
                Hero::SunShangxiang => b.combo > 0,
                Hero::CaoCao => b.command > 0,
                Hero::LuBu => b.fury > 0,
            });
        }
    }
    #[test]
    fn v1_saves_migrate_without_losing_battle_state() {
        let mut g = Game::new(Hero::SunShangxiang, 51);
        g.apply(Action::Choose { index: 1 }).unwrap();
        let mut raw: serde_json::Value = serde_json::from_str(&g.to_json().unwrap()).unwrap();
        raw["version"] = serde_json::json!(1);
        for field in ["ascension", "event_id", "potion_bag", "shop_relic", "relic_history", "victories"] {
            raw.as_object_mut().unwrap().remove(field);
        }
        for field in ["vulnerable", "momentum", "scheme", "combo", "command", "fury", "thorns", "played"] {
            raw["battle"].as_object_mut().unwrap().remove(field);
        }
        for enemy in raw["battle"]["foes"].as_array_mut().unwrap() {
            enemy.as_object_mut().unwrap().remove("weak");
        }
        let restored = Game::from_json(&serde_json::to_string(&raw).unwrap()).unwrap();
        assert_eq!(restored.version, SAVE_VERSION);
        assert_eq!(restored.battle.as_ref().unwrap().hand.len(), g.battle.as_ref().unwrap().hand.len());
        assert_eq!(restored.potion_bag, vec!["healing".to_string()]);
    }
    #[test]
    fn relics_are_unique_and_potions_are_consumed() {
        let mut g = Game::new(Hero::CaoCao, 771);
        for _ in 0..items::RELICS.len() { g.grant_relic(); }
        let unique: std::collections::HashSet<_> = g.relics.iter().collect();
        assert_eq!(unique.len(), g.relics.len());
        g.apply(Action::Choose { index: 1 }).unwrap();
        g.potion_bag = vec!["shield".into(), "poison".into()];
        g.potions = 2;
        g.apply(Action::UsePotionAt { slot: 1, target: 1 }).unwrap();
        assert!(g.battle.as_ref().unwrap().block >= 20);
        assert_eq!(g.potion_bag, vec!["poison".to_string()]);
        g.apply(Action::UsePotionAt { slot: 1, target: 1 }).unwrap();
        assert_eq!(g.potions, 0);
    }
    #[test]
    fn alternate_act_bosses_and_enemy_catalogue_are_valid() {
        for id in content::ENEMY_IDS {
            assert!(content::enemy_hp(id) > 0);
            assert_ne!(content::enemy_name(id), "无名敌军");
        }
        for seed in [2_u64, 3_u64] {
            let mut g = Game::new(Hero::GuanYu, seed);
            for floor in [7, 14, 21] {
                g.floor = floor;
                let foes = g.generate_foes(Node::Boss);
                assert_eq!(foes.len(), 1);
                assert!(foes[0].max_hp >= 75);
            }
        }
    }

    #[test]
    fn card_enchantments_reduce_energy_cost_and_survive_resume() {
        let mut g = Game::new(Hero::GuanYu, 33);
        g.stage = Stage::Camp;
        g.apply(Action::Enchant { index: 1, kind: "迅捷".into() }).unwrap();
        assert_eq!(g.gold, 55);
        assert_eq!(g.deck[0].enchantment.as_deref(), Some("迅捷"));
        let mut restored = Game::from_json(&g.to_json().unwrap()).unwrap();
        restored.apply(Action::Choose { index: 1 }).unwrap();
        let b = restored.battle.as_mut().unwrap();
        b.hand = vec![restored.deck[0].clone()];
        let prior_energy = b.energy;
        restored.apply(Action::Play { index: 1, target: 1 }).unwrap();
        assert_eq!(restored.battle.as_ref().unwrap().energy, prior_energy);
    }
    #[test]
    fn quest_transforms_after_three_story_nodes() {
        let mut g = Game::new(Hero::ZhugeLiang, 77);
        g.deck.push(Card::new("quest_tulu"));
        for progress in 1..=3 {
            g.route = vec![Node::Story];
            g.route_lanes = vec![0];
            g.apply(Action::Choose { index: 1 }).unwrap();
            if progress < 3 {
                assert_eq!(g.deck.last().unwrap().quest_progress, progress);
            }
            g.apply(Action::Choose { index: 3 }).unwrap();
            assert_ne!(g.stage, Stage::Combat);
        }
        assert_eq!(g.deck.last().unwrap().id, "quest_resolved");
    }

    #[test]
    fn cao_cao_troops_block_damage_and_attack() {
        let mut g = Game::new(Hero::CaoCao, 123);
        g.apply(Action::Choose { index: 1 }).unwrap();
        let b = g.battle.as_ref().unwrap();
        assert_eq!(b.troops_hp, 12);
        assert_eq!(b.troops_attack, 2);
        let enemy_hp = b.foes[0].hp;
        g.troop_attack();
        assert_eq!(g.battle.as_ref().unwrap().foes[0].hp, enemy_hp - 2);
        let hp_before = g.hp;
        let dmg = g.enemy_attack(0, 8);
        assert_eq!(dmg, 0);
        assert_eq!(g.hp, hp_before);
        assert!(g.battle.as_ref().unwrap().troops_hp < 12);
    }
    #[test]
    fn sun_shangxiang_discard_trigger_and_resume() {
        let mut g = Game::new(Hero::SunShangxiang, 888);
        g.apply(Action::Choose { index: 1 }).unwrap();
        let b = g.battle.as_mut().unwrap();
        b.discard_tokens = 1;
        b.hand = vec![Card::new("feishi")];
        let before = b.foes[0].hp;
        g.apply(Action::Discard { index: 1 }).unwrap();
        assert!(g.battle.as_ref().is_some_and(|b| b.foes[0].hp < before));
        assert!(Game::from_json(&g.to_json().unwrap()).is_ok());
    }

    #[test]
    fn rejected_actions_rollback_all_mutations_including_rng() {
        let mut g = Game::new(Hero::SunShangxiang, 15);
        g.stage = Stage::Market;
        g.market = g.pick_reward_cards();
        g.gold = 0;
        let before = g.to_json().unwrap();
        assert!(g.apply(Action::Choose { index: 4 }).is_err());
        assert_eq!(g.to_json().unwrap(), before);
        g.stage = Stage::Combat;
        g.start_battle(Node::Battle);
        g.potion_bag = vec!["unknown".into()];
        g.potions = 1;
        let before = g.to_json().unwrap();
        assert!(g.apply(Action::UsePotionAt { slot: 1, target: 1 }).is_err());
        assert_eq!(g.to_json().unwrap(), before);
    }

    #[test]
    fn expanded_variants_select_fourth_and_fifth_act_independently_and_resume() {
        let mut game = Game::new_with_campaign_difficulty(
            Hero::ZhugeLiang, 7, Difficulty::Warlords, "five-act-branches".into(),
        );
        game.apply(Action::SetExpandedVariants {
            act1: 0, act2: 0, act3: 1, act4: 0, act5: 1,
        }).unwrap();
        assert_eq!(game.act_variant(2), 1);
        assert_eq!(game.act_variant(3), 0);
        assert_eq!(game.act_variant(4), 1);
        let saved = game.to_json().unwrap();
        let restored = Game::from_json(&saved).unwrap();
        assert_eq!(restored.to_json().unwrap(), saved);
        assert_eq!(restored.act_variant(4), 1);
        assert!(game.apply(Action::SetExpandedVariants {
            act1: 0, act2: 0, act3: 0, act4: 0, act5: 2,
        }).is_err());
        assert_eq!(game.to_json().unwrap(), saved);
        let mut legacy = Game::new_with_campaign_difficulty(
            Hero::ZhugeLiang, 7, Difficulty::Warlords, "legacy-branches".into(),
        );
        legacy.apply(Action::SetVariants { act1: 0, act2: 0, act3: 1 }).unwrap();
        assert_eq!(legacy.act_variant(2), 1);
        assert_eq!(legacy.act_variant(3), 1);
        assert_eq!(legacy.act_variant(4), 1);
    }

    #[test]
    fn act_variants_select_distinct_bosses_and_save_across_resume() {
        let mut g = Game::new(Hero::GuanYu, 1);
        g.apply(Action::SetVariants { act1: 1, act2: 1, act3: 1 }).unwrap();
        for (floor,id) in [(7,"sunjian"),(14,"yuanshao"),(21,"zuoci")] {
            g.floor = floor;
            assert_eq!(g.generate_foes(Node::Boss)[0].id,id);
        }
        let before = g.to_json().unwrap();
        let loaded = Game::from_json(&before).unwrap();
        assert_eq!(loaded.to_json().unwrap(), before);
        g.floor = 1;
        assert!(g.apply(Action::SetVariants { act1:0,act2:0,act3:0 }).is_err());
    }

    #[test]
    fn six_bosses_transition_once_and_preserve_summons_in_snapshot() {
        for (id,ally) in [
            ("zhangjiao",true),("sunjian",false),("dongzhuo",false),
            ("yuanshao",true),("simayi",false),("zuoci",true),
        ] {
            let mut g = Game::new(Hero::GuanYu, 88);
            g.floor = 7;
            g.start_battle(Node::Boss);
            let b = g.battle.as_mut().unwrap();
            let hp = enemy_hp(id);
            b.foes[0] = Foe {
                id: id.into(), hp: hp/2, max_hp: hp, block: 0,
                strength: 0, poison: 0, vulnerable: 0, weak: 0,
                intent: Intent::Guard(0), phase: 0,
            };
            assert!(!g.boss_phase_transitions().is_empty());
            assert_eq!(g.battle.as_ref().unwrap().foes[0].phase,1);
            assert_eq!(g.battle.as_ref().unwrap().foes.len() > 1,ally);
            assert!(g.boss_phase_transitions().is_empty());
            let snapshot = g.to_json().unwrap();
            assert_eq!(Game::from_json(&snapshot).unwrap().to_json().unwrap(),snapshot);
        }
    }

    #[test]
    fn connected_map_lanes_reject_nonadjacent_moves_and_resume() {
        let mut g = Game::new(Hero::GuanYu,111);
        assert_eq!(g.route.len(),3);
        assert!(g.act_map.as_ref().is_some_and(|m| m.is_valid()));
        assert_eq!(g.route_lanes,vec![0,1,2]);
        let next = g.act_map.as_ref().unwrap().routes(1,Some(0));
        g.apply(Action::Choose { index: 1 }).unwrap();
        // New graph topology may have one or two explicit edges from lane zero.
        g.battle = None;
        g.finish_scene();
        assert_eq!(g.route_lanes,next.iter().map(|(lane,_)|*lane).collect::<Vec<_>>());
        assert_eq!(g.route,next.iter().map(|(_,node)|*node).collect::<Vec<_>>());
        let json = g.to_json().unwrap();
        assert_eq!(Game::from_json(&json).unwrap().to_json().unwrap(),json);
    }

    #[test]
    fn paid_story_medicine_rejects_full_inventory_without_charging() {
        let mut game = Game::new(Hero::GuanYu, 20261123);
        game.stage = Stage::Story;
        game.lore_current = None;
        game.event_id = 3;
        game.gold = 50;
        game.potion_bag = vec!["healing".into(), "shield".into(), "energy".into()];
        game.potions = 3;
        let before = game.to_json().unwrap();
        assert!(game.apply(Action::Choose { index: 1 }).is_err());
        assert_eq!(game.to_json().unwrap(), before);
        // The alternative free medicine event retains its documented
        // full-inventory conversion without charging the player.
        game.event_id = 8;
        let before_gold = game.gold;
        game.apply(Action::Choose { index: 3 }).unwrap();
        assert_eq!(game.gold, before_gold + 15);
        assert_eq!(game.potions, 3);
    }

    #[test]
    fn romance_choices_unlock_foreshadowed_future_payoffs() {
        let mut g = Game::new(Hero::GuanYu, 11);
        g.stage = Stage::Story;
        g.lore_current = Some("baima".into());
        g.apply(Action::Choose { index: 1 }).unwrap();
        assert!(g.lore_flags.contains(&"baima_debt".to_string()));
        assert!(g.active_bonds().iter().any(|bond| bond.companion == "曹操"));
        assert_eq!(lore::next_beat(g.hero,1,&g.lore_flags,&g.lore_seen).unwrap().id,"huarong");
        let snap = g.to_json().unwrap();
        let restored = Game::from_json(&snap).unwrap();
        assert_eq!(restored.to_json().unwrap(),snap);
        let mut other = Game::new(Hero::GuanYu,11);
        other.stage = Stage::Story;
        other.lore_current = Some("baima".into());
        other.apply(Action::Choose { index: 2 }).unwrap();
        assert!(lore::next_beat(other.hero,1,&other.lore_flags,&other.lore_seen).is_none());
        assert_eq!(other.active_bonds().len(),0);
    }
    #[test]
    fn lore_flag_applies_to_combat_before_first_turn() {
        let mut g = Game::new(Hero::GuanYu,12);
        g.lore_flags.push("taoyuan_oath".into());
        g.floor = 1;
        g.start_battle(Node::Battle);
        assert!(g.battle.as_ref().unwrap().block >= 10);
    }
    #[test]
    fn invalid_lore_data_and_choice_are_transactional() {
        let mut g = Game::new(Hero::ZhugeLiang,13);
        g.stage = Stage::Story;
        g.lore_current = Some("longzhong".into());
        let snapshot = g.to_json().unwrap();
        assert!(g.apply(Action::Choose { index: 99 }).is_err());
        assert_eq!(g.to_json().unwrap(), snapshot);
        g.lore_current = Some("forged_chapter".into());
        assert!(Game::from_json(&g.to_json().unwrap()).is_err());
    }

    #[test]
    fn hidden_ending_unlocked_once_when_baima_and_huarong_are_both_kept() {
        let mut game = Game::new(Hero::GuanYu,77);
        game.lore_flags.push("baima_debt".into());
        game.stage = Stage::Story;
        game.lore_current = Some("huarong".into());
        let log = game.apply(Action::Choose { index:1 }).unwrap();
        assert!(log[0].contains("隐藏结局【青龙旧债】"));
        assert_eq!(game.easter_unlocked,vec!["sword_debt".to_string()]);
        let result = game.to_json().unwrap();
        let mut resumed = Game::from_json(&result).unwrap();
        resumed.stage = Stage::Story;
        resumed.lore_current = Some("huarong".into());
        let before = resumed.gold;
        resumed.apply(Action::Choose { index:1 }).unwrap();
        assert_eq!(resumed.gold-before,16); // no duplicate hidden bonus
        assert_eq!(resumed.easter_unlocked.len(),1);
    }

    #[test]
    fn persistent_powers_stack_and_emit_ordered_events() {
        let mut g = Game::new(Hero::GuanYu, 701);
        g.apply(Action::Choose { index: 1 }).unwrap();
        let b = g.battle.as_mut().unwrap();
        b.energy = 20;
        b.hand = vec![Card::new("oath_guard"), Card::new("oath_guard"), Card::new("strike")];
        let base_guard = b.block;
        g.apply(Action::Play { index: 1, target: 1 }).unwrap();
        g.apply(Action::Play { index: 1, target: 1 }).unwrap();
        assert_eq!(g.battle.as_ref().unwrap().powers[0].stacks,2);
        g.apply(Action::Play { index: 1, target: 1 }).unwrap();
        let b = g.battle.as_ref().unwrap();
        assert_eq!(b.block,base_guard+6);
        let kinds = b.events.iter().map(|e|e.kind).collect::<Vec<_>>();
        assert!(kinds.contains(&EventKind::CardPlayed));
        assert!(kinds.contains(&EventKind::DamageDealt));
        assert!(kinds.contains(&EventKind::PowerTriggered));
        assert!(b.events.windows(2).all(|w|w[0].seq < w[1].seq));
        assert!(b.events.iter().any(|e|e.source=="oath_guard" && e.amount==6));
        let snap = g.to_json().unwrap();
        assert_eq!(Game::from_json(&snap).unwrap().to_json().unwrap(),snap);
    }
    #[test]
    fn advice_power_procs_only_once_each_turn() {
        let mut g = Game::new(Hero::ZhugeLiang, 702);
        g.apply(Action::Choose { index: 1 }).unwrap();
        let b = g.battle.as_mut().unwrap();
        b.energy = 20;
        b.hand = vec![Card::new("thought_spring"), Card::new("defend"), Card::new("defend")];
        g.apply(Action::Play { index: 1, target: 1 }).unwrap();
        let triggered = g.battle.as_ref().unwrap().events.iter()
            .filter(|e|e.source=="thought_spring" && e.kind==EventKind::PowerTriggered).count();
        assert_eq!(triggered,1);
        g.apply(Action::Play { index: 1, target: 1 }).unwrap();
        let triggered = g.battle.as_ref().unwrap().events.iter()
            .filter(|e|e.source=="thought_spring" && e.kind==EventKind::PowerTriggered).count();
        assert_eq!(triggered,1);
        assert!(g.battle.as_ref().unwrap().thought_used);
        // A replayed turn boundary must reset once-per-turn procs deterministically.
        g.battle.as_mut().unwrap().thought_used = false;
        assert!(!g.battle.as_ref().unwrap().thought_used);
    }
    #[test]
    fn archery_power_only_activates_on_manual_discard() {
        let mut g = Game::new(Hero::SunShangxiang, 703);
        g.apply(Action::Choose { index: 1 }).unwrap();
        let b = g.battle.as_mut().unwrap();
        b.energy = 20;
        b.hand = vec![Card::new("arrows_on_discard"), Card::new("defend")];
        b.discard_tokens = 1;
        g.apply(Action::Play { index: 1, target: 1 }).unwrap();
        let before = g.battle.as_ref().unwrap().foes[0].hp;
        g.apply(Action::Discard { index: 1 }).unwrap();
        let b = g.battle.as_ref().unwrap();
        assert_eq!(b.foes[0].hp,before-4);
        assert!(b.events.iter().any(|e|e.kind==EventKind::CardDiscarded));
        assert!(b.events.iter().any(|e|e.source=="arrows_on_discard"));
    }
    #[test]
    fn granary_only_resupplies_living_troops_and_courage_needs_actual_damage() {
        let mut g = Game::new(Hero::CaoCao, 704);
        g.apply(Action::Choose { index: 1 }).unwrap();
        g.gain_power(PowerId::GranarySupport,2);
        g.battle.as_mut().unwrap().troops_hp = 2;
        g.trigger_granary();
        assert_eq!(g.battle.as_ref().unwrap().troops_hp,10);
        g.battle.as_mut().unwrap().troops_hp=0;
        g.trigger_granary();
        assert_eq!(g.battle.as_ref().unwrap().troops_hp,0);
        let mut lu = Game::new(Hero::LuBu,705);
        lu.apply(Action::Choose { index: 1 }).unwrap();
        lu.gain_power(PowerId::BloodCourage,1);
        lu.battle.as_mut().unwrap().block=30;
        let baseline = lu.battle.as_ref().unwrap().fury;
        lu.enemy_attack(0,5);
        assert_eq!(lu.battle.as_ref().unwrap().fury,baseline);
        lu.battle.as_mut().unwrap().block=0;
        lu.enemy_attack(0,20);
        assert!(lu.battle.as_ref().unwrap().fury >= baseline+2);
    }
    #[test]
    fn bounded_event_journal_stays_valid_through_save_roundtrip() {
        let mut g = Game::new(Hero::GuanYu, 706);
        g.apply(Action::Choose { index: 1 }).unwrap();
        let initial_seq = g.battle.as_ref().unwrap().event_seq;
        for n in 0..135 {
            g.combat_event(EventKind::TurnStarted,"test",n,None);
        }
        let b = g.battle.as_ref().unwrap();
        assert_eq!(b.events.len(),MAX_RECENT_EVENTS);
        assert_eq!(b.event_seq,initial_seq+135);
        let snap = g.to_json().unwrap();
        assert_eq!(Game::from_json(&snap).unwrap().to_json().unwrap(),snap);
    }

    #[test]
    fn invalid_replayed_events_and_duplicate_power_ids_are_rejected() {
        let mut g = Game::new(Hero::ZhugeLiang, 707);
        g.apply(Action::Choose { index: 1 }).unwrap();
        g.gain_power(PowerId::ThoughtSpring, 1);
        let snap = g.to_json().unwrap();
        let restored = Game::from_json(&snap).unwrap();
        assert!(restored.battle.as_ref().unwrap().event_seq > 0);
        let b = g.battle.as_mut().unwrap();
        b.powers.push(b.powers[0].clone());
        assert!(Game::from_json(&g.to_json().unwrap()).is_err());
        let b = g.battle.as_mut().unwrap();
        b.powers.pop();
        b.events.push(b.events[0].clone());
        assert!(Game::from_json(&g.to_json().unwrap()).is_err());
    }

    #[test]
    fn retain_and_ethereal_cards_take_distinct_end_turn_paths() {
        let mut g = Game::new(Hero::GuanYu, 709);
        g.apply(Action::Choose { index: 1 }).unwrap();
        let b = g.battle.as_mut().unwrap();
        b.hand = vec![Card::new("hold_line"),Card::new("fleeting_blade"),Card::new("strike")];
        b.foes[0].intent = Intent::Guard(1);
        g.apply(Action::EndTurn).unwrap();
        let b = g.battle.as_ref().unwrap();
        assert!(b.hand.iter().any(|c|c.id=="hold_line"),"保留牌必须跨越回合边界");
        assert!(b.exhausted.iter().any(|c|c.id=="fleeting_blade"),"虚无牌回合末消耗");
        assert!(!b.discard.iter().any(|c|c.id=="fleeting_blade"));
        assert_eq!(b.events.iter().filter(|e|
            e.kind==EventKind::CardExhausted && e.source=="fleeting_blade").count(),1);
        let snap=g.to_json().unwrap();
        assert_eq!(Game::from_json(&snap).unwrap().to_json().unwrap(),snap);
    }
    #[test]
    fn wisdom_shields_exactly_one_per_draw_per_stack() {
        let mut g = Game::new(Hero::ZhugeLiang, 710);
        g.apply(Action::Choose { index: 1 }).unwrap();
        g.gain_power(PowerId::WisdomOnDraw,2);
        let b = g.battle.as_mut().unwrap();
        b.draw = vec![Card::new("defend"),Card::new("strike")];
        b.discard.clear();
        let before=b.block;
        g.draw_cards(2);
        let b=g.battle.as_ref().unwrap();
        assert_eq!(b.block,before+4);
        assert_eq!(b.events.iter().filter(|e|e.kind==EventKind::CardDrawn).count(),7);
        assert!(b.events.windows(2).all(|w|w[0].seq<w[1].seq));
        let snap=g.to_json().unwrap();
        assert_eq!(Game::from_json(&snap).unwrap().to_json().unwrap(),snap);
    }
    #[test]
    fn poison_reversal_stacks_without_recursive_status_dispatch() {
        let mut g=Game::new(Hero::ZhugeLiang,711);
        g.apply(Action::Choose {index:1}).unwrap();
        g.gain_power(PowerId::ToxicReversal,2);
        g.apply_foe_status(0,"poison",3);
        let b=g.battle.as_ref().unwrap();
        assert_eq!(b.foes[0].poison,5);
        let statuses=b.events.iter().filter(|e|e.kind==EventKind::StatusApplied
            && e.source=="poison").count();
        assert_eq!(statuses,1);
        assert_eq!(b.events.iter().filter(|e|e.kind==EventKind::PowerTriggered
            && e.source=="toxic_reversal").count(),1);
        assert_eq!(b.events.iter().filter(|e|e.kind==EventKind::StatusApplied
            && e.source=="poison:toxic_reversal" && e.amount==2
            && e.target.as_deref()==Some("foe:0")).count(),1);
        let poison_events: Vec<_> = b.events.iter()
            .filter(|e| e.kind == EventKind::StatusApplied && e.target.as_deref() == Some("foe:0"))
            .collect();
        assert_eq!(poison_events.iter().map(|e| e.amount).sum::<i32>(), 5);
        assert!(b.events.windows(2).all(|pair| pair[0].seq < pair[1].seq));
        let first= b.events.len();
        g.apply_foe_status(0,"weak",2);
        assert_eq!(g.battle.as_ref().unwrap().events.len(),first+1);
    }
    #[test]
    fn toxic_reversal_journal_reports_only_effective_poison_at_cap() {
        let mut g = Game::new(Hero::ZhugeLiang, 93420);
        g.apply(Action::Choose { index: 1 }).unwrap();
        g.gain_power(PowerId::ToxicReversal, 4);
        g.battle.as_mut().unwrap().foes[0].poison = 9994;
        let cursor = g.battle.as_ref().unwrap().event_seq;
        g.apply_foe_status(0, "poison", 1);
        let b = g.battle.as_ref().unwrap();
        assert_eq!(b.foes[0].poison, 9999);
        let events: Vec<_> = b.events.iter().filter(|e| e.seq > cursor).collect();
        assert_eq!(events.len(), 3);
        assert_eq!((events[0].kind, events[0].source.as_str(), events[0].amount),
            (EventKind::StatusApplied, "poison", 1));
        assert_eq!((events[1].kind, events[1].source.as_str(), events[1].amount),
            (EventKind::PowerTriggered, "toxic_reversal", 4));
        assert_eq!((events[2].kind, events[2].source.as_str(), events[2].amount),
            (EventKind::StatusApplied, "poison:toxic_reversal", 4));
        assert!(events.iter().all(|e| e.target.as_deref() == Some("foe:0")));
        let snap = g.to_json().unwrap();
        assert_eq!(Game::from_json(&snap).unwrap().to_json().unwrap(), snap);
        let before_seq = g.battle.as_ref().unwrap().event_seq;
        g.apply_foe_status(0, "poison", 10);
        assert_eq!(g.battle.as_ref().unwrap().event_seq, before_seq,
            "poison at cap must not emit fictitious bonus or recursively trigger");
    }
    #[test]
    fn defeat_drum_triggers_once_for_each_enemy_not_each_hit() {
        let mut g=Game::new(Hero::GuanYu,712);
        g.apply(Action::Choose {index:1}).unwrap();
        g.gain_power(PowerId::VictoryDrum,2);
        let b=g.battle.as_mut().unwrap();
        b.foes.push(b.foes[0].clone());
        b.foes[0].hp=1;
        b.foes[0].block=0;
        let energy=b.energy;
        g.damage_enemy(0,20);
        assert_eq!(g.battle.as_ref().unwrap().energy,energy+2);
        let events=g.battle.as_ref().unwrap().events.iter()
            .filter(|e|e.kind==EventKind::FoeDefeated).count();
        assert_eq!(events,1);
        g.damage_enemy(0,20);
        assert_eq!(g.battle.as_ref().unwrap().energy,energy+2);
        assert_eq!(g.battle.as_ref().unwrap().events.iter()
            .filter(|e|e.kind==EventKind::FoeDefeated).count(),1);
    }
    #[test]
    fn thorns_poison_and_direct_pierce_record_single_defeat_event() {
        let mut g=Game::new(Hero::GuanYu,713);
        g.apply(Action::Choose {index:1}).unwrap();
        let b=g.battle.as_mut().unwrap();
        b.foes.push(b.foes[0].clone());
        b.foes.push(b.foes[0].clone());
        b.foes[0].hp=2;
        b.foes[0].block=30;
        b.thorns=3;
        g.enemy_attack(0,5);
        assert_eq!(g.battle.as_ref().unwrap().foes[0].hp,0);
        assert_eq!(g.battle.as_ref().unwrap().events.iter().filter(|e|
            e.kind==EventKind::FoeDefeated && e.source=="thorns").count(),1);
        let b=g.battle.as_mut().unwrap();
        b.foes[1].hp=2;
        b.foes[1].block=30;
        g.apply_foe_status(1,"poison",3);
        let poison=g.battle.as_ref().unwrap().foes[1].poison;
        assert_eq!(poison,3);
        g.apply(Action::EndTurn).unwrap();
        assert!(g.battle.as_ref().unwrap().events.iter().any(|e|
            e.kind==EventKind::FoeDefeated && e.source=="poison"));
    }
    #[test]
    fn event_reactions_cannot_mutate_rejected_action_or_rng() {
        let mut g=Game::new(Hero::ZhugeLiang,714);
        g.apply(Action::Choose {index:1}).unwrap();
        g.gain_power(PowerId::WisdomOnDraw,1);
        let snap=g.to_json().unwrap();
        assert!(g.apply(Action::Play {index:999,target:1}).is_err());
        assert_eq!(g.to_json().unwrap(),snap);
    }
    #[test]
    fn x_cost_consumes_available_energy_and_scales_damage_and_guard() {
        let mut g=Game::new(Hero::GuanYu,901);
        g.apply(Action::Choose {index:1}).unwrap();
        {
            let b=g.battle.as_mut().unwrap();
            b.energy=3;
            b.foes[0].hp=500;
            b.foes[0].max_hp=500;
            b.hand=vec![Card::new("yidao_x")];
        }
        let hp=g.battle.as_ref().unwrap().foes[0].hp;
        g.apply(Action::Play {index:1,target:1}).unwrap();
        let b=g.battle.as_ref().unwrap();
        assert_eq!(b.energy,0);
        assert_eq!(hp-b.foes[0].hp,19); // 3*6 plus starting 1 Guan strength
        assert!(b.events.iter().any(|evt|evt.kind==EventKind::CardPlayed
            && evt.source=="yidao_x" && evt.amount==3));
        let before=b.foes[0].hp;
        let b=g.battle.as_mut().unwrap();
        b.hand=vec![Card::new("yidao_x")];
        g.apply(Action::Play {index:1,target:1}).unwrap();
        assert_eq!(g.battle.as_ref().unwrap().foes[0].hp,before); // zero-energy X
        let b=g.battle.as_mut().unwrap();
        b.energy=2;
        let mut card=Card::new("x_bulwark");
        card.upgraded=true;
        card.enchantment=Some("迅捷".into());
        b.hand=vec![card];
        let block=b.block;
        g.apply(Action::Play {index:1,target:1}).unwrap();
        let b=g.battle.as_ref().unwrap();
        assert_eq!(b.energy,0); // Swift does not discount X
        assert_eq!(b.block-block,14); // 2 * (5+2 upgrade)
    }

    #[test]
    fn tutor_accepts_explicit_top_first_choice_and_does_not_trigger_draw_power() {
        let mut g=Game::new(Hero::ZhugeLiang,902);
        g.apply(Action::Choose {index:1}).unwrap();
        g.gain_power(PowerId::WisdomOnDraw,1);
        {
            let b=g.battle.as_mut().unwrap();
            b.draw=vec![Card::new("defend"),Card::new("strike"),Card::new("qinglong")];
            b.hand=vec![Card::new("xingpan_tutor")];
            b.energy=3;
        }
        let prior=g.to_json().unwrap();
        assert!(g.apply(Action::PlaySelected {index:1,target:1,selection:99}).is_err());
        assert_eq!(g.to_json().unwrap(),prior);
        assert!(g.apply(Action::PlaySelected {index:1,target:1,selection:3}).is_err());
        assert_eq!(g.to_json().unwrap(),prior);
        let prior_draw=g.battle.as_ref().unwrap().events.iter()
            .filter(|e|e.kind==EventKind::CardDrawn).count();
        let before_guard=g.battle.as_ref().unwrap().block;
        g.apply(Action::PlaySelected {index:1,target:1,selection:2}).unwrap();
        let b=g.battle.as_ref().unwrap();
        assert!(b.hand.iter().any(|c|c.id=="strike"));
        assert_eq!(b.draw.len(),2);
        assert_eq!(b.block,before_guard); // Tutor is not a draw
        assert_eq!(b.events.iter().filter(|e|e.kind==EventKind::CardDrawn).count(),prior_draw);
        assert!(b.events.iter().any(|e|e.kind==EventKind::CardTutored && e.source=="strike"));
        let saved=g.to_json().unwrap();
        assert_eq!(Game::from_json(&saved).unwrap().to_json().unwrap(),saved);
    }

    #[test]
    fn copy_from_discard_produces_battle_only_card_and_exhausts_after_play() {
        let mut g=Game::new(Hero::SunShangxiang,903);
        g.apply(Action::Choose {index:1}).unwrap();
        {
            let b=g.battle.as_mut().unwrap();
            b.discard=vec![Card::new("strike"),Card::new("defend")];
            b.hand=vec![Card::new("feiyu_copy")];
            b.energy=5;
        }
        let deck_len=g.deck.len();
        g.apply(Action::PlaySelected {index:1,target:1,selection:2}).unwrap();
        let b=g.battle.as_ref().unwrap();
        assert_eq!(g.deck.len(),deck_len);
        assert!(b.hand.iter().any(|c|c.id=="strike" && c.temporary));
        assert!(b.events.iter().any(|e|e.kind==EventKind::CardCopied && e.source=="strike"));
        let snap=g.to_json().unwrap();
        let mut restored=Game::from_json(&snap).unwrap();
        assert_eq!(restored.to_json().unwrap(),snap);
        restored.apply(Action::Play {index:1,target:1}).unwrap();
        let b=restored.battle.as_ref().unwrap();
        assert!(b.exhausted.iter().any(|c|c.id=="strike" && c.temporary));
        assert!(!b.discard.iter().any(|c|c.id=="strike" && c.temporary));
    }

    #[test]
    fn generated_cards_respect_hand_cap_and_exhaust_on_discard_or_end_turn() {
        let mut g=Game::new(Hero::CaoCao,904);
        g.apply(Action::Choose {index:1}).unwrap();
        {
            let b=g.battle.as_mut().unwrap();
            b.hand=vec![Card::new("muji")];
            b.energy=5;
        }
        g.apply(Action::Play {index:1,target:1}).unwrap();
        assert_eq!(g.battle.as_ref().unwrap().hand.iter()
            .filter(|c|c.temporary && c.id=="defend").count(),2);
        let b=g.battle.as_mut().unwrap();
        b.discard_tokens=1;
        g.apply(Action::Discard {index:1}).unwrap();
        assert_eq!(g.battle.as_ref().unwrap().exhausted.iter()
            .filter(|c|c.temporary && c.id=="defend").count(),1);
        let b=g.battle.as_mut().unwrap();
        b.foes[0].intent=Intent::Guard(2);
        g.apply(Action::EndTurn).unwrap();
        assert!(g.battle.as_ref().unwrap().exhausted.iter()
            .filter(|c|c.temporary && c.id=="defend").count()>=2);
        let mut h=Game::new(Hero::CaoCao,905);
        h.apply(Action::Choose {index:1}).unwrap();
        let b=h.battle.as_mut().unwrap();
        b.hand=vec![Card::new("field_recruit")];
        b.draw.clear();
        b.discard.clear();
        b.energy=5;
        h.apply(Action::Play {index:1,target:1}).unwrap();
        assert!(h.battle.as_ref().unwrap().hand.iter().any(|c|c.temporary));
        let b=h.battle.as_mut().unwrap();
        b.hand.resize(10,Card::new("defend"));
        // A full hand discards generated effects without writing bogus audit events.
        b.hand[0]=Card::new("muji");
        let seen=b.events.iter().filter(|e|e.kind==EventKind::CardGenerated).count();
        h.apply(Action::Play {index:1,target:1}).unwrap();
        assert_eq!(h.battle.as_ref().unwrap().events.iter()
            .filter(|e|e.kind==EventKind::CardGenerated).count(),seen+1);
        assert_eq!(h.battle.as_ref().unwrap().hand.len(),10);
    }

    #[test]
    fn temporary_copy_of_retained_card_exhausts_instead_of_staying_forever() {
        let mut g=Game::new(Hero::SunShangxiang,906);
        g.apply(Action::Choose {index:1}).unwrap();
        let b=g.battle.as_mut().unwrap();
        b.hand=vec![Card::new("feiyu_copy")];
        b.discard=vec![Card::new("hold_line")];
        b.energy=4;
        b.foes[0].intent=Intent::Guard(2);
        g.apply(Action::Play {index:1,target:1}).unwrap();
        assert!(g.battle.as_ref().unwrap().hand.iter().any(|c|c.temporary && c.id=="hold_line"));
        g.apply(Action::EndTurn).unwrap();
        let b=g.battle.as_ref().unwrap();
        assert!(!b.hand.iter().any(|c|c.temporary && c.id=="hold_line"));
        assert!(b.exhausted.iter().any(|c|c.temporary && c.id=="hold_line"));
    }

    fn test_boss(id: &str) -> Game {
        let mut g = Game::new(Hero::GuanYu, 951);
        g.apply(Action::Choose { index: 1 }).unwrap();
        g.floor = match id {
            "zhangjiao" | "sunjian" => 7,
            "dongzhuo" | "yuanshao" => 14,
            _ => 21,
        };
        let b = g.battle.as_mut().unwrap();
        let hp = enemy_hp(id);
        let foe = &mut b.foes[0];
        foe.id = id.into();
        foe.hp = hp;
        foe.max_hp = hp;
        foe.block = 0;
        foe.weak = 0;
        foe.vulnerable = 0;
        foe.phase = 0;
        b.foes.truncate(1);
        b.block = 0;
        // This test deliberately replaces the current encounter with an act
        // boss on another floor; keep its seeded test archive coherent too.
        if let Some(events)=&mut g.event_history {
            for event in events { event.floor=g.floor; }
        }
        g.roll_intents();
        g
    }
    #[test]
    fn all_six_bosses_telegraph_unique_serializable_moves() {
        let bosses = ["zhangjiao","sunjian","dongzhuo","yuanshao","simayi","zuoci"];
        for id in bosses {
            let g = test_boss(id);
            let move_id = match &g.battle.as_ref().unwrap().foes[0].intent {
                Intent::Boss(move_id) => move_id,
                other => panic!("{id} must telegraph a unique BossMove, got {other:?}"),
            };
            assert!(matches!((id,move_id),
                ("zhangjiao",BossMove::Thunder(_))
                | ("sunjian",BossMove::TigerRush(_))
                | ("dongzhuo",BossMove::TyrantLevy(_))
                | ("yuanshao",BossMove::GrandAlliance(_))
                | ("simayi",BossMove::HiddenScheme(_))
                | ("zuoci",BossMove::Mirage(_))),"{id}");
            let saved = g.to_json().unwrap();
            let mut restored = Game::from_json(&saved).unwrap();
            assert_eq!(saved,restored.to_json().unwrap());
            let mut original = g;
            original.apply(Action::EndTurn).unwrap();
            restored.apply(Action::EndTurn).unwrap();
            assert_eq!(original.to_json().unwrap(),restored.to_json().unwrap(),
                "boss turn diverged after restoring {id}");
        }
    }
    #[test]
    fn zhangjiao_thunder_applies_weak_only_after_real_health_damage() {
        let mut g = test_boss("zhangjiao");
        g.battle.as_mut().unwrap().block=200;
        let hp = g.hp;
        g.apply(Action::EndTurn).unwrap();
        let b = g.battle.as_ref().unwrap();
        assert_eq!(g.hp,hp);
        assert_eq!(b.weak,0);
        let mut g=test_boss("zhangjiao");
        let hp=g.hp;
        g.apply(Action::EndTurn).unwrap();
        assert!(g.hp<hp);
        let b=g.battle.as_ref().unwrap();
        assert!(b.weak>0);
        assert!(b.events.iter().any(|e|e.kind==EventKind::StatusApplied
            && e.source=="weak" && e.target.as_deref()==Some("hero")));
    }
    #[test]
    fn sunjian_rush_hits_multiple_times_and_dongzhuo_levies_actual_gold() {
        let mut tiger=test_boss("sunjian");
        tiger.apply(Action::EndTurn).unwrap();
        assert!(tiger.battle.as_ref().unwrap().events.iter()
            .filter(|e|e.kind==EventKind::DamageReceived && e.source=="foe:0").count()>=2);
        let mut tyrant=test_boss("dongzhuo");
        tyrant.gold=7;
        tyrant.apply(Action::EndTurn).unwrap();
        assert_eq!(tyrant.gold,0);
        assert!(tyrant.battle.as_ref().unwrap().events.iter()
            .any(|e|e.kind==EventKind::EnemyTechnique && e.source=="dongzhuo"));
    }
    #[test]
    fn yuan_shao_alliance_grants_persistent_shield_to_living_allies() {
        let mut g=test_boss("yuanshao");
        let hp=enemy_hp("officer");
        g.battle.as_mut().unwrap().foes.push(Foe {
            id:"officer".into(), hp, max_hp:hp,block:0,strength:0,
            poison:0,vulnerable:0,weak:0,phase:0,intent:Intent::Attack(1),
        });
        g.apply(Action::EndTurn).unwrap();
        let b=g.battle.as_ref().unwrap();
        assert!(b.foes[0].block>=9 && b.foes[1].block>=9);
        assert!(b.events.iter().any(|e|e.kind==EventKind::EnemyTechnique && e.source=="yuanshao"));
        // Killing the ally must not prevent the boss from shielding itself.
        g.battle.as_mut().unwrap().foes[1].hp=0;
        g.battle.as_mut().unwrap().foes[0].intent=Intent::Boss(BossMove::GrandAlliance(4));
        g.apply(Action::EndTurn).unwrap();
        assert!(g.battle.as_ref().unwrap().foes[0].block>=4);
        assert_eq!(g.battle.as_ref().unwrap().foes[1].block,0);
    }
    #[test]
    fn simayi_scheme_is_applied_on_next_turn_and_card_pressure_retriggers() {
        let mut g=test_boss("simayi");
        g.apply(Action::EndTurn).unwrap();
        let b=g.battle.as_ref().unwrap();
        assert_eq!(b.energy,2);
        assert_eq!(b.next_turn_energy_penalty,0);
        assert!(b.draw.iter().chain(b.hand.iter()).chain(b.discard.iter())
            .any(|c|c.id=="cursed"));
        // Next turn: a high-card turn forces the schemer to telegraph sabotage
        // again rather than using random intents. Saved intent survives restore.
        let b=g.battle.as_mut().unwrap();
        b.last_turn_cards=4;
        g.roll_intents();
        assert!(matches!(g.battle.as_ref().unwrap().foes[0].intent,
            Intent::Boss(BossMove::HiddenScheme(_))));
        let json=g.to_json().unwrap();
        assert_eq!(Game::from_json(&json).unwrap().to_json().unwrap(),json);
    }
    #[test]
    fn zuoci_mirage_heals_without_exceeding_maximum() {
        let mut g=test_boss("zuoci");
        let b=g.battle.as_mut().unwrap();
        b.foes[0].hp-=8;
        let original=b.foes[0].hp;
        g.apply(Action::EndTurn).unwrap();
        let b=g.battle.as_ref().unwrap();
        assert!(b.foes[0].hp>original);
        assert_eq!(b.foes[0].hp,b.foes[0].max_hp);
        assert!(b.foes[0].block>0);
    }
    #[test]
    fn officers_coordinate_only_with_living_partners() {
        let mut g=Game::new(Hero::GuanYu, 952);
        g.apply(Action::Choose {index:1}).unwrap();
        let b=g.battle.as_mut().unwrap();
        let hp=enemy_hp("officer");
        b.foes = vec![
            Foe {id:"officer".into(),hp,max_hp:hp,block:0,strength:0,poison:0,
                vulnerable:0,weak:0,intent:Intent::Attack(1),phase:0},
            Foe {id:"bandit".into(),hp:32,max_hp:32,block:0,strength:0,poison:0,
                vulnerable:0,weak:0,intent:Intent::Attack(1),phase:0}
        ];
        b.turn=2;
        g.roll_intents();
        assert!(matches!(g.battle.as_ref().unwrap().foes[0].intent,Intent::Assist(4)));
        g.apply(Action::EndTurn).unwrap();
        let b=g.battle.as_ref().unwrap();
        assert!(b.foes[1].block>=4);
        assert!(b.events.iter().any(|e|e.source=="officer" && e.kind==EventKind::EnemyTechnique));
    }
    #[test]
    fn half_health_boss_transitions_only_once_and_retains_fresh_phase_armor() {
        let mut g=test_boss("sunjian");
        let b=g.battle.as_mut().unwrap();
        b.foes[0].hp=b.foes[0].max_hp/2;
        g.apply(Action::EndTurn).unwrap();
        let b=g.battle.as_ref().unwrap();
        assert_eq!(b.foes[0].phase,1);
        assert!(b.foes[0].strength>=4);
        assert!(b.foes[0].block>=8);
        let strength=b.foes[0].strength;
        g.apply(Action::EndTurn).unwrap();
        assert_eq!(g.battle.as_ref().unwrap().foes[0].strength,strength);
    }
    #[test]
    fn old_v2_snapshots_default_new_enemy_ai_fields_and_reject_invalid_penalties() {
        let g=test_boss("simayi");
        let raw=g.to_json().unwrap();
        let mut old:serde_json::Value=serde_json::from_str(&raw).unwrap();
        let battle=old.get_mut("battle").and_then(serde_json::Value::as_object_mut).unwrap();
        battle.remove("played_this_turn");
        battle.remove("last_turn_cards");
        battle.remove("next_turn_energy_penalty");
        let migrated=Game::from_json(&old.to_string()).unwrap();
        let b=migrated.battle.as_ref().unwrap();
        assert_eq!(b.played_this_turn,0);
        assert_eq!(b.last_turn_cards,0);
        assert_eq!(b.next_turn_energy_penalty,0);
        assert!(matches!(b.foes[0].intent,Intent::Boss(BossMove::HiddenScheme(_))));
        let mut invalid=migrated;
        invalid.battle.as_mut().unwrap().next_turn_energy_penalty=3;
        assert!(Game::from_json(&invalid.to_json().unwrap()).is_err());
    }
    #[test]
    fn playing_four_cards_only_counts_current_turn_and_is_reset_after_turn_end() {
        let mut g=test_boss("simayi");
        g.battle.as_mut().unwrap().hand=vec![Card::new("guji");4];
        for _ in 0..4 {
            g.apply(Action::Play { index:1,target:1 }).unwrap();
        }
        assert_eq!(g.battle.as_ref().unwrap().played_this_turn,4);
        g.apply(Action::EndTurn).unwrap();
        let b=g.battle.as_ref().unwrap();
        assert_eq!(b.played_this_turn,0);
        assert_eq!(b.last_turn_cards,4);
        assert!(matches!(b.foes[0].intent,Intent::Boss(BossMove::HiddenScheme(_))));
        // The pressure is measured only over the preceding completed turn.
        g.apply(Action::EndTurn).unwrap();
        let b=g.battle.as_ref().unwrap();
        assert_eq!(b.played_this_turn,0);
        assert_eq!(b.last_turn_cards,0);
    }
    #[test]
    fn sun_three_attacks_give_guard_and_draw_once_with_rollback_safety() {
        let mut g=Game::new(Hero::SunShangxiang,7711);
        g.apply(Action::Choose{index:1}).unwrap();
        let b=g.battle.as_mut().unwrap();
        b.energy=10;
        b.hand=vec![Card::new("strike");3];
        b.foes[0].hp=500;
        b.foes[0].max_hp=500;
        let prior=b.block;
        for _ in 0..3 {
            g.apply(Action::Play{index:1,target:1}).unwrap();
        }
        let b=g.battle.as_ref().unwrap();
        assert_eq!(b.combo,3);
        assert_eq!(b.block,prior+3);
        assert_eq!(b.events.iter().filter(|e|e.kind==EventKind::PowerTriggered
            && e.source=="sun_combo_guard").count(),1);
        let json=g.to_json().unwrap();
        assert_eq!(Game::from_json(&json).unwrap().to_json().unwrap(),json);
        assert!(g.apply(Action::Play{index:999,target:1}).is_err());
        assert_eq!(g.to_json().unwrap(),json);
    }
    #[test]
    fn sun_manual_discard_grants_guard_only_after_valid_token_use() {
        let mut g=Game::new(Hero::SunShangxiang,7712);
        g.apply(Action::Choose{index:1}).unwrap();
        let b=g.battle.as_mut().unwrap();
        b.hand=vec![Card::new("strike")];
        let before=g.to_json().unwrap();
        assert!(g.apply(Action::Discard{index:1}).is_err());
        assert_eq!(g.to_json().unwrap(),before);
        g.battle.as_mut().unwrap().discard_tokens=1;
        let prior=g.battle.as_ref().unwrap().block;
        g.apply(Action::Discard{index:1}).unwrap();
        assert_eq!(g.battle.as_ref().unwrap().block,prior+2);
        assert!(g.battle.as_ref().unwrap().events.iter().any(|e|
            e.kind==EventKind::PowerTriggered && e.source=="sun_discard_guard"));
    }
    #[test]
    fn telemetry_counts_actual_troop_damage_after_armor_not_nominal_attack() {
        let mut g=Game::new(Hero::CaoCao,6001);
        g.apply(Action::Choose{index:1}).unwrap();
        let b=g.battle.as_mut().unwrap();
        b.foes[0].hp=7;
        b.foes[0].max_hp=7;
        b.foes[0].block=1;
        b.troops_attack=8;
        g.troop_attack();
        assert_eq!(g.telemetry.totals.troop_damage,7);
        assert_eq!(g.telemetry.totals.troop_attacks,1);
        assert_eq!(g.telemetry.current_turn.troop_damage,7);
        assert_eq!(g.battle.as_ref().unwrap().foes[0].hp,0);
        let saved=g.to_json().unwrap();
        assert_eq!(Game::from_json(&saved).unwrap().to_json().unwrap(),saved);
    }
    #[test]
    fn telemetry_tracks_troops_protection_after_guard_and_hero_health_damage() {
        let mut g=Game::new(Hero::CaoCao,6002);
        g.apply(Action::Choose{index:1}).unwrap();
        let b=g.battle.as_mut().unwrap();
        b.block=4;
        b.troops_hp=3;
        let hp=g.hp;
        assert_eq!(g.enemy_attack(0,11),4);
        assert_eq!(g.hp,hp-4);
        assert_eq!(g.telemetry.totals.troop_absorbed,3);
        assert_eq!(g.telemetry.totals.hero_hp_damage,4);
        assert_eq!(g.battle.as_ref().unwrap().troops_hp,0);
        assert_eq!(g.telemetry.totals.battles_started,1);
    }
    #[test]
    fn caocao_command_four_threshold_prevents_a_three_stack_free_refund() {
        let mut g=Game::new(Hero::CaoCao,6006);
        g.apply(Action::Choose{index:1}).unwrap();
        let b=g.battle.as_mut().unwrap();
        b.command=2;
        b.energy=3;
        b.hand=vec![Card::new("defend"),Card::new("defend")];
        g.apply(Action::Play{index:1,target:1}).unwrap();
        assert_eq!(g.battle.as_ref().unwrap().command,3);
        assert_eq!(g.telemetry.totals.command_energy,0);
        g.apply(Action::Play{index:1,target:1}).unwrap();
        assert_eq!(g.battle.as_ref().unwrap().command,0);
        assert_eq!(g.telemetry.totals.command_energy,1);
        assert_eq!(g.telemetry.totals.command_block,5);
    }
    #[test]
    fn telemetry_records_exact_command_energy_and_guard_from_one_proc() {
        let mut g=Game::new(Hero::CaoCao,6003);
        g.apply(Action::Choose{index:1}).unwrap();
        let b=g.battle.as_mut().unwrap();
        b.command=3;
        b.energy=2;
        b.hand=vec![Card::new("defend")];
        g.apply(Action::Play{index:1,target:1}).unwrap();
        let c=g.telemetry.totals;
        assert_eq!(c.command_procs,1);
        assert_eq!(c.command_energy,1);
        assert_eq!(c.command_block,5);
        assert_eq!(c.cards_played,1);
        assert_eq!(g.battle.as_ref().unwrap().command,0);
    }
    #[test]
    fn telemetry_retains_complete_turn_indices_and_separates_partial_win() {
        let mut g=Game::new(Hero::CaoCao,6004);
        g.apply(Action::Choose{index:1}).unwrap();
        let b=g.battle.as_mut().unwrap();
        b.foes[0].intent=Intent::Guard(1);
        g.apply(Action::EndTurn).unwrap();
        assert_eq!(g.telemetry.totals.turns_completed,1);
        assert_eq!(g.telemetry.recent_turns.len(),1);
        assert_eq!(g.telemetry.recent_turns[0].turn,1);
        assert_eq!(g.telemetry.recent_turns[0].floor,1);
        assert!(g.telemetry.recent_turns[0].completed);
        // Mid-player-turn win should not count as an additional finished turn.
        g.battle.as_mut().unwrap().foes[0].hp=1;
        g.battle.as_mut().unwrap().foes[0].block=0;
        g.battle.as_mut().unwrap().hand=vec![Card::new("strike")];
        g.apply(Action::Play{index:1,target:1}).unwrap();
        assert_eq!(g.telemetry.totals.turns_completed,1);
        assert_eq!(g.telemetry.totals.battles_won,1);
        assert_eq!(g.telemetry.recent_turns.len(),2);
        assert_eq!(g.telemetry.recent_turns[1].turn,2);
        assert!(!g.telemetry.recent_turns[1].completed);
    }
    #[test]
    fn telemetry_defaults_old_v2_saves_and_rejects_corrupted_trace_atomically() {
        let g=Game::new(Hero::SunShangxiang,6005);
        let mut old:serde_json::Value=serde_json::from_str(&g.to_json().unwrap()).unwrap();
        old.as_object_mut().unwrap().remove("telemetry");
        let migrated=Game::from_json(&old.to_string()).unwrap();
        assert_eq!(migrated.telemetry,CombatTelemetry::default());
        let mut bad=migrated.clone();
        bad.telemetry.recent_turns=vec![TurnTelemetry{
            floor:1,turn:1,completed:true,hero_hp_after:1,troop_hp_after:0,
            counters:CombatCounters::default(),
        };MAX_RECENT_TURN_METRICS+1];
        assert!(Game::from_json(&bad.to_json().unwrap()).is_err());
        assert_eq!(migrated.to_json().unwrap(),g.to_json().unwrap());
    }
    #[test]
    fn x_multiplier_relic_adds_virtual_energy_without_spending_it() {
        let mut g=Game::new(Hero::GuanYu,994321);
        g.relics.push("玄机炉".into());
        g.relic_history.push("玄机炉".into());
        g.apply(Action::Choose{index:1}).unwrap();
        let b=g.battle.as_mut().unwrap();
        b.energy=0;
        b.strength=0; // Remove Guan Yu's innate +1, isolate the relic coefficient.
        b.hand=vec![Card::new("yidao_x"),Card::new("x_bulwark")];
        b.foes[0].hp=100;
        b.foes[0].max_hp=100;
        b.foes[0].block=0;
        let hp=g.battle.as_ref().unwrap().foes[0].hp;
        let armor=g.battle.as_ref().unwrap().block;
        g.apply(Action::Play{index:1,target:1}).unwrap();
        assert_eq!(g.battle.as_ref().unwrap().foes[0].hp,hp-6);
        assert_eq!(g.battle.as_ref().unwrap().energy,0);
        g.apply(Action::Play{index:1,target:1}).unwrap();
        assert_eq!(g.battle.as_ref().unwrap().block,armor+5);
        assert_eq!(g.battle.as_ref().unwrap().energy,0);
        let s=g.to_json().unwrap();
        assert_eq!(Game::from_json(&s).unwrap().to_json().unwrap(),s);
    }
    #[test]
    fn full_action_replay_reconstructs_seeded_combat_route_and_saves() {
        let mut g=Game::new(Hero::SunShangxiang,99131);
        assert_eq!(g.verify_action_replay(),Ok(0));
        g.apply(Action::SetDoctrine{id:"sun_combo".into()}).unwrap();
        g.apply(Action::Choose{index:1}).unwrap();
        g.apply(Action::EndTurn).unwrap();
        let snapshot=g.to_json().unwrap();
        assert_eq!(Game::from_json(&snapshot).unwrap().verify_action_replay(),Ok(3));
        let before=g.to_json().unwrap();
        assert!(g.apply(Action::Play{index:9999,target:1}).is_err());
        assert_eq!(g.to_json().unwrap(),before);
        assert_eq!(g.verify_action_replay(),Ok(3));
    }
    #[test]
    fn old_v2_saves_without_action_history_are_compatible_but_not_verifiable() {
        let mut game=Game::new(Hero::GuanYu,99132);
        game.apply(Action::Choose{index:1}).unwrap();
        let mut value:serde_json::Value=serde_json::from_str(&game.to_json().unwrap()).unwrap();
        value.as_object_mut().unwrap().remove("action_history");
        let old=Game::from_json(&value.to_string()).unwrap();
        assert!(old.action_history.is_none());
        assert!(old.verify_action_replay().is_err());
        // The feature must not invalidate or rewrite the campaign's state.
        assert_eq!(old.floor,game.floor);
        assert_eq!(old.rng_state,game.rng_state);
        assert!(old.to_json().is_ok());
    }
    #[test]
    fn replay_verifier_rejects_mutated_snapshot_without_touching_it() {
        let mut g=Game::new(Hero::CaoCao,99133);
        g.apply(Action::Choose{index:1}).unwrap();
        g.gold+=1;
        let before=g.to_json().unwrap();
        assert!(g.verify_action_replay().is_err());
        assert_eq!(before,g.to_json().unwrap());
    }
    #[test]
    fn doctrine_is_user_controlled_transactional_and_save_portable() {
        use archetypes::Doctrine;
        let mut g=Game::new(Hero::SunShangxiang,8001);
        assert_eq!(g.effective_doctrine(),None);
        let saved=g.to_json().unwrap();
        assert!(!saved.contains(r#""doctrine""#));
        assert!(g.apply(Action::SetDoctrine{id:"cao_troops".into()}).is_err());
        assert!(g.apply(Action::SetDoctrine{id:"unknown".into()}).is_err());
        assert_eq!(g.to_json().unwrap(),saved);
        g.apply(Action::SetDoctrine{id:"sun_discard".into()}).unwrap();
        assert_eq!(g.effective_doctrine(),Some(Doctrine::SunDiscard));
        let snapshot=g.to_json().unwrap();
        assert_eq!(Game::from_json(&snapshot).unwrap().to_json().unwrap(),snapshot);
        g.apply(Action::Choose{index:1}).unwrap();
        assert!(g.apply(Action::SetDoctrine{id:"sun_combo".into()}).is_err());
        let combat=g.to_json().unwrap();
        assert_eq!(g.to_json().unwrap(),combat);
        // Reversion to automatic detection does not destroy the current deck.
        g.stage=Stage::Map;
        g.battle=None;
        g.apply(Action::SetDoctrine{id:"auto".into()}).unwrap();
        assert_eq!(g.doctrine,None);
    }
    #[test]
    fn doctrine_default_rng_and_reward_selection_match_original_without_focus() {
        let mut g=Game::new(Hero::SunShangxiang,8101);
        let mut reference=g.clone();
        let hero=hero_pool(reference.hero);
        let mut expected:Vec<Card>=Vec::new();
        while expected.len()<3 {
            let roll=reference.random(100);
            let id=if roll<62 {hero[reference.random(hero.len())]}
                else if roll<85 {NEUTRAL_POOL[reference.random(NEUTRAL_POOL.len())]}
                else {REWARD_POOL[reference.random(REWARD_POOL.len())]};
            if !expected.iter().any(|c|c.id==id) {expected.push(Card::new(id));}
        }
        let selected=g.pick_reward_cards();
        assert_eq!(selected.iter().map(|c|c.id.as_str()).collect::<Vec<_>>(),
            expected.iter().map(|c|c.id.as_str()).collect::<Vec<_>>());
        assert_eq!(g.rng_state,reference.rng_state);
    }
    #[test]
    fn doctrine_guidance_is_probabilistic_duplicate_free_and_no_starting_card_grant() {
        use archetypes::Doctrine;
        let mut g=Game::new(Hero::SunShangxiang,8102);
        let deck=g.deck.len();
        g.apply(Action::SetDoctrine{id:"sun_discard".into()}).unwrap();
        let mut compatible=0;
        let mut incompatible=0;
        for _ in 0..160 {
            let choices=g.pick_reward_cards();
            assert_eq!(choices.len(),3);
            assert!(choices.iter().enumerate().all(|(i,c)|
                choices.iter().skip(i+1).all(|other|c.id!=other.id)));
            if choices.iter().any(|card|Doctrine::SunDiscard.contains(&card.id)) {
                compatible+=1;
            } else {incompatible+=1;}
            assert_eq!(g.deck.len(),deck,"Reward offer must not grant cards");
        }
        assert!(compatible>70,"reward guidance should occur, observed {compatible}");
        assert!(incompatible>10,"reward guidance must not force every screen");
    }
    #[test]
    fn inferred_doctrine_requires_two_distinct_owned_synergies() {
        use archetypes::Doctrine;
        let mut g=Game::new(Hero::SunShangxiang,8103);
        g.deck.push(Card::new("huanshe"));
        assert_eq!(g.effective_doctrine(),None);
        g.deck.push(Card::new("huanshe"));
        assert_eq!(g.effective_doctrine(),None);
        g.deck.push(Card::new("feishi"));
        assert_eq!(g.effective_doctrine(),Some(Doctrine::SunDiscard));
        g.deck.push(Card::new("liandao"));
        g.deck.push(Card::new("gonglian"));
        assert_eq!(g.effective_doctrine(),None);
        g.apply(Action::SetDoctrine{id:"sun_combo".into()}).unwrap();
        assert_eq!(g.effective_doctrine(),Some(Doctrine::SunCombo));
    }
    #[test]
    fn lengthy_battles_trigger_rising_armor_piercing_supply_exhaustion() {
        let mut g=Game::new(Hero::ZhugeLiang,8201);
        g.apply(Action::Choose{index:1}).unwrap();
        let b=g.battle.as_mut().unwrap();
        b.turn=39;
        b.block=100;
        b.foes[0].intent=Intent::Guard(0);
        let hp=g.hp;
        g.apply(Action::EndTurn).unwrap();
        assert_eq!(g.hp,hp);
        let b=g.battle.as_mut().unwrap();
        b.turn=40;
        b.block=100;
        b.foes[0].intent=Intent::Guard(0);
        g.apply(Action::EndTurn).unwrap();
        assert_eq!(g.hp,hp-1);
        assert!(g.telemetry.recent_turns.iter().any(|t|t.turn==40&&t.completed));
        assert!(g.battle.as_ref().unwrap().events.iter().any(|event|
            event.kind==EventKind::DamageReceived
            && event.source=="supply_exhaustion" && event.amount==1));
        let s=g.to_json().unwrap();
        assert_eq!(Game::from_json(&s).unwrap().to_json().unwrap(),s);
        let b=g.battle.as_mut().unwrap();
        b.turn=48;
        b.block=100;
        b.foes[0].intent=Intent::Guard(0);
        g.apply(Action::EndTurn).unwrap();
        assert_eq!(g.hp,hp-4); // 1 on turn40 + 3 on turn48
    }
    #[test]
    fn attrition_can_end_an_unwinnable_battle_instead_of_softlocking() {
        let mut g=Game::new(Hero::ZhugeLiang,8202);
        g.apply(Action::Choose{index:1}).unwrap();
        g.hp=1;
        let b=g.battle.as_mut().unwrap();
        b.turn=40;
        b.block=99;
        b.foes[0].intent=Intent::Guard(0);
        g.apply(Action::EndTurn).unwrap();
        assert_eq!(g.stage,Stage::Lost);
        assert_eq!(g.hp,0);
        assert!(g.battle.is_none());
        assert_eq!(g.telemetry.totals.battles_lost,1);
        assert_eq!(g.telemetry.recent_turns.last().unwrap().turn,40);
    }
    #[test]
    fn doctrine_select_during_reward_cannot_reroll_existing_three_choices() {
        let mut g=Game::new(Hero::SunShangxiang,8104);
        g.apply(Action::Choose{index:1}).unwrap();
        g.battle.as_mut().unwrap().foes[0].hp=1;
        g.battle.as_mut().unwrap().foes[0].block=0;
        g.battle.as_mut().unwrap().hand=vec![Card::new("strike")];
        g.apply(Action::Play{index:1,target:1}).unwrap();
        assert_eq!(g.stage,Stage::Reward);
        let previous=g.to_json().unwrap();
        assert!(g.apply(Action::SetDoctrine{id:"sun_discard".into()}).is_err());
        assert_eq!(g.to_json().unwrap(),previous);
    }
    #[test]
    fn targeted_camp_upgrade_and_shop_removal_work() {
        let mut g = Game::new(Hero::ZhugeLiang, 8);
        g.stage = Stage::Camp;
        g.apply(Action::Upgrade { index: 10 }).unwrap();
        assert!(g.deck[9].upgraded);
        g.stage = Stage::Market;
        g.apply(Action::Remove { index: 1 }).unwrap();
        assert_eq!(g.deck.len(), 9);
        assert_eq!(g.gold, 15);
    }
}

#[cfg(test)]
mod elite_phase_regression_tests {
    use super::*;

    #[test]
    fn five_elite_phase_transitions_are_one_shot_and_serializable() {
        for id in ["elite", "war_elephant", "royal_guard", "tiger_general", "sacred_beast"] {
            let mut game = Game::new(Hero::GuanYu, 626);
            game.floor = 10;
            game.start_battle(Node::Elite);
            let battle = game.battle.as_mut().unwrap();
            battle.foes[0].id = id.into();
            battle.foes[0].max_hp = 40;
            battle.foes[0].hp = 18;
            battle.foes[0].phase = 0;
            let original_seq = battle.event_seq;
            let effects = game.boss_phase_transitions();
            assert_eq!(effects.len(), 1, "{id}");
            assert_eq!(game.battle.as_ref().unwrap().foes[0].phase, 1, "{id}");
            let b = game.battle.as_ref().unwrap();
            assert!(b.event_seq > original_seq, "{id}");
            assert!(b.events.iter().any(|e|e.kind == EventKind::EnemyTechnique
                && e.source == format!("{id}_phase_two")), "{id}");
            assert!(game.boss_phase_transitions().is_empty(), "{id} must not phase twice");
            let saved = game.to_json().unwrap();
            let loaded = Game::from_json(&saved).unwrap();
            assert_eq!(loaded.battle.unwrap().foes[0].phase, 1, "{id}");
        }
    }

    #[test]
    fn elite_special_intents_are_telegraphed_after_phase() {
        for (id, turn) in [
            ("tiger_general", 2_u32),
            ("war_elephant", 3),
            ("sacred_beast", 3),
            ("royal_guard", 2),
            ("elite", 3),
        ] {
            let mut game = Game::new(Hero::GuanYu, 888);
            game.floor = 10;
            game.start_battle(Node::Elite);
            let battle = game.battle.as_mut().unwrap();
            battle.foes[0].id = id.into();
            battle.foes[0].phase = 1;
            battle.turn = turn;
            if id == "royal_guard" {
                let hp = content::enemy_hp("officer");
                battle.foes.push(Foe {
                    id: "officer".into(), hp, max_hp: hp, block: 0, strength: 0,
                    poison: 0, vulnerable: 0, weak: 0,
                    intent: Intent::Attack(6), phase: 0,
                });
            }
            game.roll_intents();
            let intent = &game.battle.as_ref().unwrap().foes[0].intent;
            assert!(matches!((id, intent),
                ("tiger_general", Intent::MultiAttack(_, 3))
                | ("war_elephant", Intent::Guard(_))
                | ("sacred_beast", Intent::Hex(2, 1))
                | ("royal_guard", Intent::Assist(_))
                | ("elite", Intent::Rally(3))
            ), "expected phase-specific intent for {id}: {intent:?}");
        }
    }
}

#[cfg(test)]
mod summon_turn_order_p1_tests {
    use super::*;

    fn setup(id: &str, seed: u64) -> Game {
        let mut game = Game::new(Hero::GuanYu, seed);
        game.floor = 7;
        game.max_hp = 250;
        game.hp = 250;
        game.start_battle(Node::Boss);
        let boss = &mut game.battle.as_mut().unwrap().foes[0];
        boss.id = id.into();
        boss.hp = 29;
        boss.max_hp = 60;
        boss.phase = 0;
        boss.intent = Intent::Guard(5);
        game
    }

    fn foe(id: &str, intent: Intent) -> Foe {
        let hp = enemy_hp(id);
        Foe {
            id: id.into(), hp, max_hp: hp, block: 0, strength: 0,
            poison: 0, vulnerable: 0, weak: 0, intent, phase: 0,
        }
    }

    #[test]
    fn summoned_units_wait_one_turn_and_existing_units_still_act() {
        let mut game = setup("zhangjiao", 4141);
        game.battle.as_mut().unwrap().foes.push(foe("officer", Intent::Guard(5)));
        let message = game.end_turn().unwrap();
        assert!(message.contains("援军下回合开始行动"), "{message}");
        let battle = game.battle.as_ref().unwrap();
        assert_eq!(battle.foes.len(), 3);
        assert_eq!(battle.foes[1].block, 5);
        assert_eq!(battle.foes[2].block, 0);
        assert_eq!(battle.foes[2].id, "yellow_turban");
        assert!(battle.events.iter().any(|event|
            event.kind == EventKind::FoeSummoned && event.source == "yellow_turban"
                && event.target.as_deref() == Some("foe:2")));
        // Isolate the summon's action from its existing ally's shield effect.
        game.battle.as_mut().unwrap().foes[1].intent = Intent::Attack(0);
        game.battle.as_mut().unwrap().foes[2].intent = Intent::Guard(7);
        game.end_turn().unwrap();
        let battle = game.battle.as_ref().unwrap();
        assert_eq!(battle.foes.len(), 3);
        assert_eq!(battle.foes[2].block, 7);
        assert_eq!(battle.events.iter().filter(|event|event.kind == EventKind::FoeSummoned).count(), 1);
    }

    #[test]
    fn summon_cap_never_logs_a_phantom_reinforcement() {
        let mut game = setup("zhangjiao", 9144);
        for _ in 0..3 {
            game.battle.as_mut().unwrap().foes.push(foe("officer", Intent::Guard(2)));
        }
        let message = game.end_turn().unwrap();
        assert!(message.contains("无法增援"), "{message}");
        let battle = game.battle.as_ref().unwrap();
        assert_eq!(battle.foes.len(), 4);
        assert!(!battle.events.iter().any(|event|event.kind == EventKind::FoeSummoned));
    }

    #[test]
    fn summoning_bosses_share_order_and_save_contract() {
        for (boss, ally) in [
            ("zhangjiao", "yellow_turban"),
            ("yuanshao", "officer"),
            ("zuoci", "shaman"),
        ] {
            let mut game = setup(boss, 6183);
            game.end_turn().unwrap();
            let original = game.battle.as_ref().unwrap();
            assert_eq!(original.foes.len(), 2, "{boss}");
            assert_eq!(original.foes[1].id, ally, "{boss}");
            assert_eq!(original.foes[1].block, 0, "{boss}");
            let json = game.to_json().unwrap();
            let restored = Game::from_json(&json).unwrap();
            let loaded = restored.battle.unwrap();
            assert_eq!(loaded.foes[1].id, ally);
            assert_eq!(loaded.events, original.events);
            assert_eq!(loaded.event_seq, original.event_seq);
        }
    }
}

 
#[cfg(test)]
mod p1_event_cursor_tests {
    use super::*;

    fn overfill_journal() -> Game {
        let mut game = Game::new(Hero::GuanYu, 20261019);
        game.apply(Action::Choose { index: 1 }).unwrap();
        // Trigger the engine's real bounded append logic; not a synthetic Vec fixture.
        for count in 0..(MAX_RECENT_EVENTS + 23) {
            game.combat_event(EventKind::EnemyTechnique, "audit_probe", count as i32, None);
        }
        game
    }

    #[test]
    fn event_pages_are_ordered_report_eviction_and_resume_without_duplicates() {
        let game = overfill_journal();
        let battle = game.battle.as_ref().unwrap();
        assert_eq!(battle.events.len(), MAX_RECENT_EVENTS);
        let oldest = battle.events[0].seq;
        assert!(oldest > 1);
        let first = battle.events_after(0, 7);
        assert_eq!(first.oldest_available, oldest);
        assert_eq!(first.missed, oldest - 1);
        assert_eq!(first.entries.len(), 7);
        assert_eq!(first.entries[0].seq, oldest);
        assert_eq!(first.next_cursor, oldest + 6);
        assert!(first.has_more);
        let second = battle.events_after(first.next_cursor, 7);
        assert_eq!(second.missed, 0);
        assert_eq!(second.entries[0].seq, first.next_cursor + 1);
        assert!(first.entries.iter().all(|old|
            second.entries.iter().all(|new| old.seq != new.seq)));
        let end = battle.events_after(battle.event_seq, 7);
        assert!(end.entries.is_empty() && !end.has_more && !end.reset);
        assert_eq!(end.next_cursor, battle.event_seq);
        let reset = battle.events_after(u64::MAX, 7);
        assert!(reset.reset && reset.entries.is_empty());
        assert_eq!(reset.next_cursor, battle.event_seq);
    }

    #[test]
    fn bounded_cursor_survives_v2_save_and_rejects_corrupt_journal_order() {
        let game = overfill_journal();
        let snapshot = game.to_json().unwrap();
        let restored = Game::from_json(&snapshot).unwrap();
        let battle = restored.battle.as_ref().unwrap();
        let seq = battle.events[4].seq;
        let page = battle.events_after(seq, 4);
        assert_eq!(page.entries[0].seq, seq + 1);
        assert_eq!(page.missed, 0);
        assert!(!page.reset);
        assert_eq!(snapshot, restored.to_json().unwrap());

        let mut missing_middle = game.clone();
        missing_middle.battle.as_mut().unwrap().events[1].seq += 1;
        assert!(Game::from_json(&missing_middle.to_json().unwrap()).is_err());
        let mut mismatched_tail = game;
        mismatched_tail.battle.as_mut().unwrap().event_seq += 1;
        assert!(Game::from_json(&mismatched_tail.to_json().unwrap()).is_err());
    }


    #[test]
    fn counter_stack_resolves_before_status_and_survives_round_trip() {
        let mut g=Game::new(Hero::GuanYu, 40022);
        g.apply(Action::Choose{index:1}).unwrap();
        g.battle.as_mut().unwrap().hand.insert(0,Card::new("hold_line"));
        g.apply(Action::Play{index:1,target:1}).unwrap();
        assert_eq!(g.battle.as_ref().unwrap().reactions.listeners.len(),1);
        g.apply_hero_status("weak",2);
        assert_eq!(g.battle.as_ref().unwrap().weak,0);
        assert!(g.battle.as_ref().unwrap().events.iter()
            .any(|e|e.kind==EventKind::EventCountered));
        g.apply_hero_status("weak",2);
        assert_eq!(g.battle.as_ref().unwrap().weak,2);
        let snapshot=g.to_json().unwrap();
        assert_eq!(Game::from_json(&snapshot).unwrap().to_json().unwrap(),snapshot);
    }
    #[test]
    fn campaign_event_source_reconstructs_from_actions_and_rejects_gaps() {
        let mut g=Game::new(Hero::ZhugeLiang,40023);
        g.apply(Action::Choose{index:1}).unwrap();
        let source=g.reconstruct_event_history().unwrap();
        assert!(!source.is_empty());
        assert_eq!(source,g.event_history.clone().unwrap());
        let mut corrupt=g.clone();
        corrupt.event_history.as_mut().unwrap().get_mut(1).unwrap().event.seq+=2;
        assert!(Game::from_json(&corrupt.to_json().unwrap()).is_err());
        assert_eq!(g.reconstruct_event_history().unwrap(),source);
        g.event_history=None; // Legacy snapshots cannot claim a stored event archive.
        assert!(g.reconstruct_event_history().is_ok());
    }
    #[test]
    fn old_v2_empty_journal_stays_readable_without_claiming_full_audit() {
        let mut game = Game::new(Hero::GuanYu, 20261020);
        game.apply(Action::Choose { index: 1 }).unwrap();
        let battle = game.battle.as_mut().unwrap();
        battle.events.clear();
        let restored = Game::from_json(&game.to_json().unwrap()).unwrap();
        let page = restored.battle.as_ref().unwrap().events_after(0, 30);
        assert!(page.entries.is_empty());
        assert!(page.missed > 0);
        assert!(!page.reset);
    }
    #[test]
    fn all_enemy_ids_have_a_serializable_first_turn_for_all_five_classes() {
        let heroes=[Hero::GuanYu,Hero::ZhugeLiang,Hero::SunShangxiang,Hero::CaoCao,Hero::LuBu];
        let mut covered=0;
        for hero in heroes {
            for id in content::ENEMY_IDS {
                let mut g=Game::new(hero,951);
                g.apply(Action::Choose{index:1}).unwrap();
                let health=enemy_hp(id);
                {
                    let b=g.battle.as_mut().unwrap();
                    b.foes[0].id=(*id).into();
                    b.foes[0].hp=health;
                    b.foes[0].max_hp=health;
                    b.foes[0].block=0;
                    b.foes[0].phase=0;
                    b.foes.truncate(1);
                }
                g.roll_intents();
                g.apply(Action::EndTurn).unwrap_or_else(|err|
                    panic!("enemy {id} failed hero {}: {err}",hero.name()));
                let saved=g.to_json().unwrap();
                assert_eq!(Game::from_json(&saved).unwrap().to_json().unwrap(),saved,
                    "enemy {id} hero {}",hero.name());
                covered+=1;
            }
        }
        assert_eq!(covered,35*5);
    }

}

#[cfg(test)]
mod p1_registered_status_interceptors {
    use super::*;
    use event_stack::{Listener,Response};

    fn prepare() -> Game {
        let mut g=Game::new_with_mode(Hero::ZhugeLiang,925145,0,RunMode::Custom);
        g.apply(Action::Choose{index:1}).unwrap();
        g
    }
    #[test]
    fn custom_reaction_actions_are_atomic_serializable_and_replayable() {
        let mut g=prepare();
        let mut rule=Listener::once("outside:weak","weak",Response::Reduce(2));
        rule.charges=2;
        g.apply(Action::RegisterReaction{listener:rule.clone()}).unwrap();
        assert_eq!(g.verify_action_replay().unwrap(),2);
        let snapshot=g.to_json().unwrap();
        assert_eq!(Game::from_json(&snapshot).unwrap().to_json().unwrap(),snapshot);
        let mut illegal=rule.clone();
        illegal.effect=Response::Replace(-1);
        let before=g.to_json().unwrap();
        assert!(g.apply(Action::RegisterReaction{listener:illegal}).is_err());
        assert_eq!(g.to_json().unwrap(),before);
        let mut normal=Game::new(Hero::ZhugeLiang,123);
        normal.apply(Action::Choose{index:1}).unwrap();
        assert!(normal.apply(Action::RegisterReaction{listener:rule}).is_err());
    }

    #[test]
    fn multiple_hero_reactions_write_each_intermediate_change_before_status() {
        let mut g=prepare();
        let mut first=Listener::once("half","weak",Response::Reduce(2));
        first.priority=-5;
        let mut last=Listener::once("one","weak",Response::Replace(1));
        last.priority=8;
        g.apply(Action::RegisterReaction{listener:last}).unwrap();
        g.apply(Action::RegisterReaction{listener:first}).unwrap();
        let from=g.battle.as_ref().unwrap().event_seq;
        g.apply_hero_status("weak",5);
        let b=g.battle.as_ref().unwrap();
        assert_eq!(b.weak,1);
        let events=b.events.iter().filter(|e|e.seq>from).collect::<Vec<_>>();
        assert_eq!(events.iter().map(|e|e.kind).collect::<Vec<_>>(),
            vec![EventKind::EventReplaced,EventKind::EventReplaced,EventKind::StatusApplied]);
        assert_eq!(events.iter().map(|e|e.amount).collect::<Vec<_>>(),vec![2,2,1]);
        assert_eq!(events[0].source,"half");
        assert_eq!(events[1].source,"one");
    }

    #[test]
    fn foe_poison_is_intercepted_before_toxic_reversal_and_tracks_true_delta() {
        let mut g=prepare();
        g.gain_power(PowerId::ToxicReversal,1);
        let mut rule=Listener::once("enemy:poison","poison",Response::Reduce(3));
        rule.target=Some("foe:0".into());
        g.apply(Action::RegisterReaction{listener:rule}).unwrap();
        let original=g.battle.as_ref().unwrap().foes[0].poison;
        let from=g.battle.as_ref().unwrap().event_seq;
        g.apply_foe_status(0,"poison",5);
        let b=g.battle.as_ref().unwrap();
        assert_eq!(b.foes[0].poison,original+3);
        let events=b.events.iter().filter(|e|e.seq>from).collect::<Vec<_>>();
        assert_eq!(events.iter().map(|e|e.kind).collect::<Vec<_>>(),
            vec![EventKind::EventReplaced,EventKind::StatusApplied,
                 EventKind::PowerTriggered,EventKind::StatusApplied]);
        assert_eq!(events.iter().map(|e|e.amount).collect::<Vec<_>>(),vec![3,2,1,1]);
        assert_eq!(events[3].source,"poison:toxic_reversal");
        assert!(g.battle.as_ref().unwrap().reactions.listeners.is_empty());
        let json=g.to_json().unwrap();
        assert_eq!(Game::from_json(&json).unwrap().to_json().unwrap(),json);
    }
}


#[cfg(test)]
mod p1_enemy_potion_matrix_regression {
    use super::*;

    const HEROES: [Hero; 5] = [
        Hero::GuanYu, Hero::ZhugeLiang, Hero::SunShangxiang, Hero::CaoCao, Hero::LuBu,
    ];
    const SECOND_PHASE: [&str; 15] = [
        "elite", "war_elephant", "royal_guard", "tiger_general", "sacred_beast",
        "zhangjiao", "sunjian", "dongzhuo", "yuanshao", "simayi", "zuoci", "luxun",
        "lumeng", "jiangwei", "dengai",
    ];

    fn versus(hero: Hero, foe_id: &str, ascension: u8, seed: u64) -> Game {
        let mut game=Game::new_with_ascension(hero,seed,ascension);
        game.apply(Action::Choose{index:1}).expect("enter the first battle");
        game.max_hp=5000;
        game.hp=5000;
        {
            let b=game.battle.as_mut().expect("battle after route");
            b.foes.truncate(1);
            let foe=&mut b.foes[0];
            foe.id=foe_id.to_owned();
            foe.hp=enemy_hp(foe_id);
            foe.max_hp=foe.hp;
            foe.block=0;
            foe.poison=0;
            foe.weak=0;
            foe.vulnerable=0;
            foe.phase=0;
        }
        game.roll_intents();
        game
    }

    #[test]
    fn every_enemy_and_boss_phase_resolves_three_real_turns_for_each_class_at_low_and_high_ascension() {
        assert_eq!(content::ENEMY_IDS.len(),35,"update matrix when enemy roster changes");
        let mut cases=0;
        let mut turns=0;
        for hero in HEROES {
            for foe in content::ENEMY_IDS {
                for ascension in [0_u8,10_u8] {
                    let phases:&[u8]=if SECOND_PHASE.contains(foe) {&[0,1]} else {&[0]};
                    for phase in phases {
                        let mut game=versus(hero,foe,ascension,970_000+cases as u64);
                        game.battle.as_mut().expect("combat").foes[0].phase=*phase;
                        game.roll_intents();
                        for index in 0..3 {
                            assert_eq!(game.stage,Stage::Combat,
                                "premature encounter exit: {} / {foe} / asc {ascension} / phase {phase} / turn {index}",hero.name());
                            let previous=game.battle.as_ref().expect("combat").event_seq;
                            game.apply(Action::EndTurn).unwrap_or_else(|err|panic!(
                                "{} / {foe} / asc {ascension} / phase {phase} / turn {index}: {err}",hero.name()));
                            let b=game.battle.as_ref().expect("combat must persist");
                            assert!(b.event_seq>previous, "missing turn events for {foe}");
                            assert!(b.events.windows(2).all(|pair|pair[0].seq+1==pair[1].seq),
                                "unordered event journal: {foe}");
                            assert!(b.foes.iter().all(|foe|foe.hp>=0 && foe.hp<=foe.max_hp),
                                "invalid foe state: {foe}");
                            let snapshot=game.to_json().unwrap();
                            let restored=Game::from_json(&snapshot).unwrap_or_else(|err|panic!(
                                "enemy {foe} / phase {phase} / turn {index} invalid save: {err}"));
                            assert_eq!(restored.to_json().unwrap(),snapshot);
                            turns+=1;
                        }
                        cases+=1;
                    }
                }
            }
        }
        assert_eq!(cases,500);
        assert_eq!(turns,1500);
    }

    #[test]
    fn all_ten_potions_resolve_at_each_enemy_for_every_hero_without_corrupting_saves() {
        assert_eq!(items::POTIONS.len(),10,"update the exhaustive potion roster");
        let mut cases=0;
        for hero in HEROES {
            for foe in content::ENEMY_IDS {
                for (potion,_) in items::POTIONS {
                    let mut game=versus(hero,foe,0,985_000+cases as u64);
                    game.potion_bag=vec![(*potion).into()];
                    game.potions=1;
                    let previous=game.battle.as_ref().expect("battle").event_seq;
                    let revision=game.revision;
                    game.apply(Action::UsePotionAt{slot:1,target:1}).unwrap_or_else(|err|panic!(
                        "{} against {foe} using {potion}: {err}",hero.name()));
                    assert_eq!(game.revision,revision+1);
                    assert!(game.potion_bag.is_empty() && game.potions==0,
                        "potion {potion} was not consumed for {foe}");
                    if let Some(b)=&game.battle {
                        assert!(b.event_seq>previous, "potion {potion} has no journal entry");
                        assert!(b.events.iter().any(|e|e.kind==EventKind::PotionUsed
                            && e.source==*potion), "missing potion provenance: {potion}");
                    }
                    let snapshot=game.to_json().unwrap();
                    assert_eq!(Game::from_json(&snapshot).unwrap().to_json().unwrap(),snapshot,
                        "potion {potion} against {foe} corrupts save");
                    cases+=1;
                }
            }
        }
        assert_eq!(cases,1750);
    }
}

#[cfg(test)]
mod reaction_damage_tests;

#[cfg(test)]
mod p1_incoming_damage_reaction_regression {
    use super::*;
    use crate::event_stack::{Listener, Response};

    fn incoming(id: &str, index: usize, effect: Response) -> Listener {
        Listener {
            id: id.into(),
            kind: EventKind::DamageReceived,
            source: format!("foe:{index}"),
            target: Some("hero".into()),
            priority: 0,
            charges: 1,
            effect,
        }
    }
    fn custom() -> Game {
        let mut g = Game::new_with_mode(Hero::CaoCao, 951, 0, RunMode::Custom);
        g.apply(Action::Choose { index: 1 }).unwrap();
        assert_eq!(g.stage, Stage::Combat);
        g
    }
    #[test]
    fn incoming_cancel_does_not_spend_armor_or_troops_or_reflect_thorns() {
        let mut g=custom();
        {
            let b=g.battle.as_mut().unwrap();
            b.block=10;
            b.troops_hp=8;
            b.thorns=4;
        }
        g.apply(Action::RegisterReaction { listener:
            incoming("parry",0,Response::Cancel) }).unwrap();
        let hp=g.hp;
        let foe_hp=g.battle.as_ref().unwrap().foes[0].hp;
        let start=g.battle.as_ref().unwrap().event_seq;
        assert_eq!(g.enemy_attack(0,25),0);
        let b=g.battle.as_ref().unwrap();
        assert_eq!(g.hp,hp);
        assert_eq!(b.block,10);
        assert_eq!(b.troops_hp,8);
        assert_eq!(b.foes[0].hp,foe_hp);
        assert!(b.reactions.listeners.is_empty());
        let events=b.events.iter().filter(|e|e.seq>start).collect::<Vec<_>>();
        assert_eq!(events.len(),1);
        assert_eq!(events[0].kind,EventKind::EventCountered);
        assert_eq!(events[0].source,"parry");

        // Expired listeners cannot cancel the next hit; original protection
        // and reflection semantics remain intact after the cancelled proposal.
        assert_eq!(g.enemy_attack(0,25),7);
        let b=g.battle.as_ref().unwrap();
        assert_eq!(g.hp,hp-7);
        assert_eq!(b.block,0);
        assert_eq!(b.troops_hp,0);
        assert_eq!(b.foes[0].hp,foe_hp-4);
    }

    #[test]
    fn ordered_incoming_replacements_precede_true_hp_damage() {
        let mut g=custom();
        {
            let b=g.battle.as_mut().unwrap();
            b.block=3;
            b.troops_hp=2;
            b.thorns=0;
        }
        let mut a=incoming("a",0,Response::Reduce(5));
        a.priority=-2;
        a.charges=2;
        g.apply(Action::RegisterReaction { listener:a }).unwrap();
        let mut z=incoming("z",0,Response::Replace(8));
        z.priority=2;
        g.apply(Action::RegisterReaction { listener:z }).unwrap();
        let hp=g.hp;
        let start=g.battle.as_ref().unwrap().event_seq;
        assert_eq!(g.enemy_attack(0,20),3);
        assert_eq!(g.hp,hp-3);
        let b=g.battle.as_ref().unwrap();
        assert_eq!(b.block,0);
        assert_eq!(b.troops_hp,0);
        let events=b.events.iter().filter(|e|e.seq>start).collect::<Vec<_>>();
        assert_eq!(events.iter().map(|e|e.kind).collect::<Vec<_>>(),
            vec![EventKind::EventReplaced,EventKind::EventReplaced,
                EventKind::DamageReceived]);
        assert_eq!(events.iter().map(|e|e.amount).collect::<Vec<_>>(),
            vec![5,7,3]);
        assert_eq!(b.reactions.listeners.len(),1);
        assert_eq!(b.reactions.listeners[0].charges,1);
        let saved=g.to_json().unwrap();
        assert_eq!(Game::from_json(&saved).unwrap().to_json().unwrap(),saved);
    }

    #[test]
    fn incoming_reactions_reject_arbitrary_sources_and_ranked_modes_atomically() {
        let mut g=custom();
        let valid=incoming("ward",3,Response::Cancel);
        let original=g.to_json().unwrap();
        for invalid in [
            Listener{source:"supply_exhaustion".into(),..valid.clone()},
            Listener{source:"foe:4".into(),..valid.clone()},
            Listener{target:Some("foe:0".into()),..valid.clone()},
        ] {
            assert!(g.apply(Action::RegisterReaction{listener:invalid}).is_err());
            assert_eq!(g.to_json().unwrap(),original);
        }
        g.apply(Action::RegisterReaction{listener:valid}).unwrap();
        let mut ranked=Game::new(Hero::CaoCao,951);
        ranked.apply(Action::Choose{index:1}).unwrap();
        let baseline=ranked.to_json().unwrap();
        assert!(ranked.apply(Action::RegisterReaction{
            listener:incoming("ward",0,Response::Cancel)}).is_err());
        assert_eq!(ranked.to_json().unwrap(),baseline);
    }

    #[test]
    fn custom_incoming_listener_survives_seed_action_and_event_rebuild() {
        // Find a seed with a first-foe Attack intent; no injected battle fields,
        // so this checks the actual deterministic action journal.
        let mut found=None;
        for seed in 1..=128 {
            let mut g=Game::new_with_mode(Hero::CaoCao,seed,0,RunMode::Custom);
            g.apply(Action::Choose{index:1}).unwrap();
            if matches!(g.battle.as_ref().unwrap().foes[0].intent,Intent::Attack(_)) {
                found=Some(g);
                break;
            }
        }
        let mut g=found.expect("at least one seed attacks on turn one");
        g.apply(Action::RegisterReaction{
            listener:incoming("seeded_parry",0,Response::Cancel),
        }).unwrap();
        g.apply(Action::EndTurn).unwrap();
        assert!(g.event_history.as_ref().unwrap().iter()
            .any(|e|e.event.kind==EventKind::EventCountered
                && e.event.source=="seeded_parry"));
        assert_eq!(g.reconstruct_event_history().unwrap(),
            g.event_history.clone().unwrap());
        let saved=g.to_json().unwrap();
        assert_eq!(Game::from_json(&saved).unwrap().to_json().unwrap(),saved);
    }
}

#[cfg(test)]
mod p1_saturated_status_listener_regression {
    use super::*;
    use crate::event_stack::{Listener, Response};

    #[test]
    fn one_shot_status_reactions_survive_saturated_hero_and_foe_targets() {
        for (source, target, ceiling) in [
            ("weak", "hero", 255i32),
            ("vulnerable", "hero", 255),
            ("weak", "foe:0", 255),
            ("vulnerable", "foe:0", 255),
            ("poison", "foe:0", 9999),
        ] {
            let mut g=Game::new_with_mode(Hero::ZhugeLiang, 9011, 0, RunMode::Custom);
            g.apply(Action::Choose {index:1}).unwrap();
            let mut listener=Listener::once("unspent", source, Response::Cancel);
            listener.target=Some(target.into());
            g.apply(Action::RegisterReaction {listener}).unwrap();
            {
                let b=g.battle.as_mut().unwrap();
                if target=="hero" {
                    if source=="weak" {b.weak=u8::MAX;} else {b.vulnerable=u8::MAX;}
                } else {
                    let foe=&mut b.foes[0];
                    match source {
                        "weak"=>foe.weak=u8::MAX,
                        "vulnerable"=>foe.vulnerable=u8::MAX,
                        _=>foe.poison=9999,
                    }
                }
            }
            let start_seq=g.battle.as_ref().unwrap().event_seq;
            if target=="hero" {
                g.apply_hero_status(source,5);
            } else {
                g.apply_foe_status(0,source,5);
            }
            let b=g.battle.as_ref().unwrap();
            assert_eq!(b.event_seq,start_seq,"phantom event at cap {source}/{target}");
            assert_eq!(b.reactions.listeners.len(),1,
                "saturated status consumed listener {source}/{target}");

            // Lower cap, retry; the *same* listener must now fire once.
            {
                let b=g.battle.as_mut().unwrap();
                if target=="hero" {
                    if source=="weak" {b.weak=254;} else {b.vulnerable=254;}
                } else {
                    let foe=&mut b.foes[0];
                    match source {
                        "weak"=>foe.weak=254,
                        "vulnerable"=>foe.vulnerable=254,
                        _=>foe.poison=9998,
                    }
                }
            }
            if target=="hero" {g.apply_hero_status(source,5);}
            else {g.apply_foe_status(0,source,5);}
            let b=g.battle.as_ref().unwrap();
            assert_eq!(b.event_seq,start_seq+1,"missing counter {source}/{target}");
            assert_eq!(b.events.last().unwrap().kind,EventKind::EventCountered);
            assert!(b.reactions.listeners.is_empty());
            assert_eq!(if target=="hero" {
                if source=="weak" {i32::from(b.weak)} else {i32::from(b.vulnerable)}
            } else {
                match source {
                    "weak"=>i32::from(b.foes[0].weak),
                    "vulnerable"=>i32::from(b.foes[0].vulnerable),
                    _=>b.foes[0].poison,
                }
            },ceiling-1);
            let raw=g.to_json().unwrap();
            assert_eq!(Game::from_json(&raw).unwrap().to_json().unwrap(),raw);
        }
    }
}

#[cfg(test)]
mod dynamic_power_gain_reactions {
    use super::*;
    use event_stack::{Listener,Response};

    fn custom() -> Game {
        let mut game=Game::new_with_mode(Hero::ZhugeLiang,925145,0,RunMode::Custom);
        game.apply(Action::Choose{index:1}).unwrap();
        assert_eq!(game.stage,Stage::Combat);
        game
    }
    fn power_listener(id:&str,source:&str,effect:Response,priority:i16,charges:u8)->Listener {
        Listener {
            id:id.into(),kind:EventKind::PowerGained,source:source.into(),
            target:Some("hero".into()),priority,charges,effect,
        }
    }
    #[test]
    fn power_delta_is_ordered_and_persisted_before_settlement() {
        let mut game=custom();
        game.apply(Action::RegisterReaction {
            listener:power_listener("last","oath_guard",Response::Replace(1),5,1)
        }).unwrap();
        game.apply(Action::RegisterReaction {
            listener:power_listener("first","oath_guard",Response::Reduce(2),-5,2)
        }).unwrap();
        assert_eq!(game.verify_action_replay().unwrap(),3);
        let seq=game.battle.as_ref().unwrap().event_seq;
        game.gain_power(PowerId::OathGuard,6);
        assert_eq!(game.power_stacks(PowerId::OathGuard),1);
        let b=game.battle.as_ref().unwrap();
        let audit=b.events.iter().filter(|e|e.seq>seq).collect::<Vec<_>>();
        assert_eq!(audit.iter().map(|e|e.kind).collect::<Vec<_>>(),
            vec![EventKind::EventReplaced,EventKind::EventReplaced,EventKind::PowerGained]);
        assert_eq!(audit.iter().map(|e|e.amount).collect::<Vec<_>>(),vec![2,3,1]);
        assert_eq!(audit[0].source,"first");
        assert_eq!(audit[1].source,"last");
        assert_eq!(b.reactions.listeners.len(),1);
        assert_eq!(b.reactions.listeners[0].charges,1);
        game.gain_power(PowerId::OathGuard,3);
        assert_eq!(game.power_stacks(PowerId::OathGuard),2);
        assert!(game.battle.as_ref().unwrap().reactions.is_empty());
        let raw=game.to_json().unwrap();
        assert_eq!(Game::from_json(&raw).unwrap().to_json().unwrap(),raw);
    }
    #[test]
    fn cancelled_gain_and_full_stack_do_not_consume_unrelated_charges() {
        let mut game=custom();
        game.apply(Action::RegisterReaction {
            listener:power_listener("stop","victory_drum",Response::Cancel,0,2)
        }).unwrap();
        let seq=game.battle.as_ref().unwrap().event_seq;
        game.gain_power(PowerId::VictoryDrum,5);
        assert_eq!(game.power_stacks(PowerId::VictoryDrum),0);
        let after=&game.battle.as_ref().unwrap().events;
        let audit=after.iter().filter(|e|e.seq>seq).collect::<Vec<_>>();
        assert_eq!(audit.len(),1);
        assert_eq!(audit[0].kind,EventKind::EventCountered);
        assert_eq!(audit[0].source,"stop");
        assert_eq!(game.battle.as_ref().unwrap().reactions.listeners[0].charges,1);
        // Fill a different power to the cap, then register an on-gain watcher.
        game.gain_power(PowerId::OathGuard,99);
        game.apply(Action::RegisterReaction {
            listener:power_listener("cap","oath_guard",Response::Cancel,0,1)
        }).unwrap();
        let before=game.battle.as_ref().unwrap().event_seq;
        game.gain_power(PowerId::OathGuard,5);
        assert_eq!(game.battle.as_ref().unwrap().event_seq,before);
        assert_eq!(game.battle.as_ref().unwrap().reactions.listeners
            .iter().find(|r|r.id=="cap").unwrap().charges,1);
    }
    #[test]
    fn unknown_or_mistargeted_power_proposals_are_atomic_rejections() {
        let mut game=custom();
        for invalid in [
            power_listener("bad","unknown",Response::Cancel,0,1),
            Listener {target:Some("foe:0".into()),
                ..power_listener("bad","oath_guard",Response::Cancel,0,1)},
        ] {
            let saved=game.to_json().unwrap();
            assert!(game.apply(Action::RegisterReaction{listener:invalid}).is_err());
            assert_eq!(game.to_json().unwrap(),saved);
        }
        let mut standard=Game::new(Hero::ZhugeLiang,925145);
        standard.apply(Action::Choose{index:1}).unwrap();
        assert!(standard.apply(Action::RegisterReaction {
            listener:power_listener("ranked","oath_guard",Response::Reduce(1),0,1)
        }).is_err());
    }
}

#[cfg(test)]
mod nested_toxic_reversal_interception {
    use super::*;
    use event_stack::{Listener, Response};

    fn prepared() -> Game {
        let mut game = Game::new_with_mode(Hero::ZhugeLiang, 925145, 0, RunMode::Custom);
        game.apply(Action::Choose { index: 1 }).unwrap();
        game.gain_power(PowerId::ToxicReversal, 4);
        game
    }

    fn bonus_rule(id: &str, effect: Response, priority: i16, charges: u8) -> Listener {
        Listener {
            id: id.into(),
            kind: EventKind::StatusApplied,
            source: "poison:toxic_reversal".into(),
            target: Some("foe:0".into()),
            priority,
            charges,
            effect,
        }
    }

    #[test]
    fn nested_bonus_runs_ordered_replacements_once_without_poison_recursion() {
        let mut game = prepared();
        game.apply(Action::RegisterReaction {
            listener: bonus_rule("late", Response::Replace(1), 5, 1),
        }).unwrap();
        game.apply(Action::RegisterReaction {
            listener: bonus_rule("early", Response::Reduce(1), -5, 1),
        }).unwrap();
        let start = game.battle.as_ref().unwrap().event_seq;
        game.apply_foe_status(0, "poison", 5);
        let battle = game.battle.as_ref().unwrap();
        assert_eq!(battle.foes[0].poison, 6);
        assert!(battle.reactions.is_empty());
        let events = battle.events.iter().filter(|e| e.seq > start).collect::<Vec<_>>();
        assert_eq!(events.iter().map(|e| e.kind).collect::<Vec<_>>(), vec![
            EventKind::StatusApplied, EventKind::EventReplaced,
            EventKind::EventReplaced, EventKind::PowerTriggered,
            EventKind::StatusApplied,
        ]);
        assert_eq!(events.iter().map(|e| e.amount).collect::<Vec<_>>(),
            vec![5, 1, 2, 1, 1]);
        assert_eq!(events[0].source, "poison");
        assert_eq!(events[1].source, "early");
        assert_eq!(events[2].source, "late");
        assert_eq!(events[4].source, "poison:toxic_reversal");
        let json = game.to_json().unwrap();
        assert_eq!(Game::from_json(&json).unwrap().to_json().unwrap(), json);
    }

    #[test]
    fn countered_base_never_dispatches_nested_bonus_or_consumes_nested_rule() {
        let mut game = prepared();
        let mut base = Listener::once("base_stop", "poison", Response::Cancel);
        base.target = Some("foe:0".into());
        game.apply(Action::RegisterReaction { listener: base }).unwrap();
        game.apply(Action::RegisterReaction {
            listener: bonus_rule("bonus_stop", Response::Cancel, 0, 1),
        }).unwrap();
        let start = game.battle.as_ref().unwrap().event_seq;
        game.apply_foe_status(0, "poison", 5);
        let battle = game.battle.as_ref().unwrap();
        assert_eq!(battle.foes[0].poison, 0);
        let events = battle.events.iter().filter(|e| e.seq > start).collect::<Vec<_>>();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].kind, EventKind::EventCountered);
        assert_eq!(events[0].source, "base_stop");
        assert_eq!(battle.reactions.listeners.len(), 1);
        assert_eq!(battle.reactions.listeners[0].id, "bonus_stop");
    }

    #[test]
    fn saturated_bonus_does_not_consume_one_shot_and_later_counters() {
        let mut game = prepared();
        game.apply(Action::RegisterReaction {
            listener: bonus_rule("bonus_stop", Response::Cancel, 0, 1),
        }).unwrap();
        game.battle.as_mut().unwrap().foes[0].poison = 9998;
        let start = game.battle.as_ref().unwrap().event_seq;
        game.apply_foe_status(0, "poison", 1);
        let battle = game.battle.as_ref().unwrap();
        assert_eq!(battle.foes[0].poison, 9999);
        assert_eq!(battle.event_seq, start + 1);
        assert_eq!(battle.reactions.listeners[0].charges, 1);
        game.battle.as_mut().unwrap().foes[0].poison = 9997;
        let next = game.battle.as_ref().unwrap().event_seq;
        game.apply_foe_status(0, "poison", 1);
        let battle = game.battle.as_ref().unwrap();
        assert_eq!(battle.foes[0].poison, 9998);
        assert!(battle.reactions.is_empty());
        let events = battle.events.iter().filter(|e| e.seq > next).collect::<Vec<_>>();
        assert_eq!(events.iter().map(|e| e.kind).collect::<Vec<_>>(),
            vec![EventKind::StatusApplied, EventKind::EventCountered]);
        assert_eq!(events[1].source, "bonus_stop");
        assert_eq!(events[1].amount, 1);
    }
}

#[cfg(test)]
mod encounter_seal_regression {
    use super::*;
    use crate::event_stack::projection::project_sealed;

    #[test]
    fn real_battle_victory_emits_a_terminal_seal_before_battle_disappears() {
        let mut game = Game::new(Hero::GuanYu, 20261024);
        game.floor = 1;
        game.start_battle(Node::Battle);
        assert!(game.battle.is_some());
        let _ = game.win_battle();
        assert!(game.battle.is_none());
        let archive = game.event_history.as_deref().unwrap();
        let last = &archive.last().unwrap().event;
        assert_eq!(last.kind, EventKind::BattleEnded);
        assert_eq!((last.source.as_str(), last.amount, last.target.as_deref()),
            ("victory", 1, None));
        assert!(project_sealed(archive).unwrap().encounters[0].closed);
        let restored = Game::from_json(&game.to_json().unwrap()).unwrap();
        assert_eq!(restored.event_history, game.event_history);
    }
}


#[cfg(test)]
mod historical_entry_boundary_regression {
    use super::*;

    // Controlled checkpoint only: isolate encounter entry, not a natural 40-floor run.
    #[test]
    fn yinping_first_fifth_act_battle_honors_all_three_resolved_plans() {
        for (plan, settled, source) in [
            (JietingPlan::WaterResolved, JietingPlan::WaterSettled, "jieting_yinping_wells"),
            (JietingPlan::HillResolved, JietingPlan::HillSettled, "jieting_yinping_hills"),
            (JietingPlan::RetreatResolved, JietingPlan::RetreatSettled, "jieting_yinping_retreat"),
        ] {
            let mut game = Game::new_with_campaign_difficulty(
                Hero::ZhugeLiang, 7, Difficulty::Warlords, "yinping-entry-boundary".into(),
            );
            game.apply(Action::SetExpandedVariants {
                act1: 0, act2: 0, act3: 0, act4: 0, act5: 1,
            }).unwrap();
            game.floor = 39;
            game.jieting_plan = Some(plan);
            assert!(game.route_objective_hint(Node::Boss).is_some());
            game.floor = 40;
            let gold_before = game.gold;
            game.hp -= 10;
            let hp_before = game.hp;
            game.start_battle(Node::Boss);
            assert_eq!(game.jieting_plan, Some(settled));
            let battle = game.battle.as_ref().unwrap();
            assert_eq!(battle.foes[0].id, "dengai");
            assert_eq!(battle.events.iter().filter(|e| e.source == source).count(), 1);
            match plan {
                JietingPlan::WaterResolved => {
                    assert_eq!(battle.block, 22); // 4 starting banner + 8 settlement + 10 Yinping.
                    assert_eq!(battle.foes[0].weak, 2);
                    assert!(battle.events.iter().any(|e|
                        e.source == "jieting_late_water_settlement" && e.amount == 8));
                    assert!(!game.boss_signature(0, BossMove::YinpingFlank(0))
                        .contains("阴平偷渡被截击"));
                }
                JietingPlan::HillResolved => {
                    assert_eq!(battle.foes[0].strength, 2);
                    assert_eq!(battle.foes[0].block, 10);
                    assert_eq!(battle.strength, 1);
                    assert_eq!(game.gold, gold_before - 12);
                }
                JietingPlan::RetreatResolved => {
                    assert_eq!(battle.energy, 4);
                    assert_eq!(battle.foes[0].block, 6);
                    assert_eq!(game.hp, hp_before + 8);
                }
                _ => unreachable!(),
            }
        }
    }
}


#[cfg(test)]
mod alternate_historical_boss_regression {
    use super::*;

    // Controlled encounter checkpoint. Not evidence of natural campaign reachability.
    #[test]
    fn wuchao_choices_affect_dongzhuo_without_consuming_act_three_plan() {
        for plan in [WuchaoPlan::RaidPending, WuchaoPlan::FortifyPending, WuchaoPlan::DeclinePending] {
            let mut game = Game::new_with_campaign_difficulty(
                Hero::CaoCao, 7, Difficulty::Warlords, "wuchao-dongzhuo".into(),
            );
            game.apply(Action::SetExpandedVariants { act1: 0, act2: 0, act3: 0, act4: 0, act5: 0 }).unwrap();
            game.floor = 15;
            game.wuchao_plan = Some(plan);
            assert!(game.route_objective_hint(Node::Boss).is_some());
            game.floor = 16;
            game.start_battle(Node::Boss);
            assert_eq!(game.wuchao_plan, Some(plan));
            let b = game.battle.as_ref().unwrap();
            assert_eq!(b.foes[0].id, "dongzhuo");
            match plan {
                WuchaoPlan::RaidPending => {
                    assert_eq!(b.foes[0].max_hp - b.foes[0].hp, 8);
                    assert_eq!(b.foes[0].weak, 2);
                }
                WuchaoPlan::FortifyPending => {
                    assert_eq!(b.block, 14);
                    let before = game.gold;
                    let mut idle = game.clone();
                    idle.boss_signature(0, BossMove::TyrantLevy(1));
                    assert_eq!(idle.gold, before - 10);
                    game.battle.as_mut().unwrap().played_this_turn = 1;
                    game.boss_signature(0, BossMove::TyrantLevy(1));
                    assert_eq!(game.gold, before - 5);
                    assert!(game.battle.as_ref().unwrap().events.iter().any(|e|
                        e.source == "wuchao_tyrant_supply_saved" && e.amount == 5));
                    game.battle.as_mut().unwrap().block = 0;
                    game.boss_signature(0, BossMove::TyrantLevy(1));
                    assert_eq!(game.gold, before - 15);
                }
                WuchaoPlan::DeclinePending => {
                    assert_eq!(b.foes[0].strength, 2);
                    assert_eq!(b.foes[0].block, 8);
                }
                _ => unreachable!(),
            }
        }
    }

    #[test]
    fn chibi_fire_experience_requires_cards_and_armor_to_counter_luxun() {
        let mut game = Game::new_with_campaign_difficulty(
            Hero::ZhugeLiang, 7, Difficulty::Warlords, "chibi-luxun".into(),
        );
        game.apply(Action::SetExpandedVariants { act1: 0, act2: 0, act3: 0, act4: 0, act5: 0 }).unwrap();
        game.floor = 32;
        game.chibi_plan = Some(ChibiPlan::FireBattleResolved);
        game.start_battle(Node::Boss);
        assert_eq!(game.chibi_plan, Some(ChibiPlan::FireSettled));
        assert_eq!(game.battle.as_ref().unwrap().foes[0].id, "luxun");
        game.battle.as_mut().unwrap().block = 12;
        game.boss_signature(0, BossMove::FireCamp(2));
        assert_eq!(game.battle.as_ref().unwrap().wildfire, 2);
        game.battle.as_mut().unwrap().played_this_turn = 1;
        game.boss_signature(0, BossMove::FireCamp(2));
        assert_eq!(game.battle.as_ref().unwrap().wildfire, 3);
        assert!(game.battle.as_ref().unwrap().events.iter().any(|e|
            e.source == "chibi_luxun_firebreak" && e.amount == 1));
    }
}


#[cfg(test)]
mod historical_naval_and_lumeng_regression {
    use super::*;

    // Controlled entry checkpoints for individual tactical mechanics.
    #[test]
    fn wuchao_raid_reduces_live_vanguard_cargo_pressure_only_while_weak() {
        let mut game = Game::new_with_campaign_difficulty(
            Hero::CaoCao, 7, Difficulty::Warlords, "wuchao-naval-pressure".into(),
        );
        game.floor = 19;
        game.last_node = Some(Node::Battle);
        game.wuchao_plan = Some(WuchaoPlan::RaidResolved);
        game.start_battle(Node::Battle);
        assert_eq!(game.wuchao_naval_raid_reduction(game.battle.as_ref().unwrap()), 2);
        assert!(game.tactical_objective().unwrap().contains("夜袭牵制-2"));
        let mut turn = game.clone();
        let living = {
            let battle = turn.battle.as_mut().unwrap();
            battle.troops_hp = 0;
            battle.troops_attack = 0;
            for foe in &mut battle.foes {
                foe.intent = Intent::Guard(0);
            }
            battle.foes.len() as u8
        };
        let message = turn.end_turn().unwrap();
        assert!(message.contains("保住2点船体"), "{message}");
        assert_eq!(turn.battle.as_ref().unwrap().convoy_hp, Some(12 - (living * 4 - 2)));
        assert!(turn.event_history.as_ref().unwrap().iter().any(|e|
            e.event.source == "wuchao_naval_raid_countered" && e.event.amount == 2));
        game.battle.as_mut().unwrap().foes[0].weak = 0;
        assert_eq!(game.wuchao_naval_raid_reduction(game.battle.as_ref().unwrap()), 0);
        game.battle.as_mut().unwrap().foes[0].weak = 2;
        game.battle.as_mut().unwrap().foes[0].hp = 0;
        assert_eq!(game.wuchao_naval_raid_reduction(game.battle.as_ref().unwrap()), 0);
    }

    #[test]
    fn earlier_chibi_fire_choice_ignites_the_later_crossing_without_double_ignition() {
        for plan in [ChibiPlan::FirePending, ChibiPlan::FireBattleResolved] {
            let mut game = Game::new_with_campaign_difficulty(
                Hero::ZhugeLiang, 7, Difficulty::Warlords, "chibi-crossing-fire".into(),
            );
            game.floor = 18;
            game.chibi_plan = Some(plan);
            assert!(game.route_objective_hint(Node::Battle).unwrap().contains("火势"));
            game.floor = 19;
            game.last_node = Some(Node::Battle);
            game.start_battle(Node::Battle);
            let b = game.battle.as_ref().unwrap();
            assert_eq!(b.wildfire, 1);
            assert_eq!(b.convoy_hp, Some(10));
            assert_eq!(b.foes[0].poison, 3);
            assert_eq!(game.chibi_plan, Some(ChibiPlan::FireBattleResolved));
        }
    }

    #[test]
    fn chibi_fleet_counterattack_needs_committed_cards_not_just_opening_armor() {
        let mut game = Game::new_with_campaign_difficulty(
            Hero::SunShangxiang, 7, Difficulty::Warlords, "chibi-lumeng".into(),
        );
        game.apply(Action::SetExpandedVariants { act1: 0, act2: 0, act3: 0, act4: 1, act5: 0 }).unwrap();
        game.floor = 32;
        game.chibi_plan = Some(ChibiPlan::FleetBattleResolved);
        game.start_battle(Node::Boss);
        assert_eq!(game.chibi_plan, Some(ChibiPlan::FleetSettled));
        let hp = game.battle.as_ref().unwrap().foes[0].hp;
        assert_eq!(game.battle.as_ref().unwrap().foes[0].id, "lumeng");
        game.boss_signature(0, BossMove::WhiteClothes);
        assert_eq!(game.battle.as_ref().unwrap().foes[0].hp, hp);
        game.battle.as_mut().unwrap().played_this_turn = 1;
        game.boss_signature(0, BossMove::WhiteClothes);
        assert_eq!(game.battle.as_ref().unwrap().foes[0].hp, hp - 4);
        assert!(game.battle.as_ref().unwrap().events.iter().any(|e|
            e.source == "chibi_lumeng_counterattack" && e.amount == 4));
    }
}


#[cfg(test)]
mod additional_history_tactics_regression {
    use super::*;

    // Controlled encounter checkpoints. These validate the rules in isolation,
    // not natural discovery of the required literary flags.
    fn checkpoint(hero: Hero, floor: u8, node: Node, flag: &str, act4: u8) -> Game {
        let mut game = Game::new_with_campaign_difficulty(
            hero, 7, Difficulty::Warlords, "history-tactics-checkpoint".into(),
        );
        game.apply(Action::SetExpandedVariants {
            act1: 0, act2: 0, act3: 0, act4, act5: 0,
        }).unwrap();
        game.floor = floor;
        game.last_node = Some(node);
        game.lore_flags.push(flag.into());
        game.start_battle(node);
        game
    }

    #[test]
    fn empty_city_requires_controlled_card_count_and_armor() {
        let mut game = checkpoint(Hero::ZhugeLiang, 24, Node::Boss, "empty_city", 0);
        assert!(game.tactical_objective().unwrap().contains("空城旧策"));
        let b = game.battle.as_mut().unwrap();
        b.block = 10;
        b.played_this_turn = 2;
        game.boss_signature(0, BossMove::HiddenScheme(2));
        let b = game.battle.as_ref().unwrap();
        assert_eq!(b.next_turn_energy_penalty, 0);
        assert_eq!(b.foes[0].vulnerable, 2);
        assert!(!b.discard.iter().any(|c| c.id == "cursed"));
        game.battle.as_mut().unwrap().played_this_turn = 3;
        game.boss_signature(0, BossMove::HiddenScheme(2));
        let b = game.battle.as_ref().unwrap();
        assert_eq!(b.next_turn_energy_penalty, 2);
        assert!(b.discard.iter().any(|c| c.id == "cursed"));
    }

    #[test]
    fn jingzhou_vigilance_requires_actual_play_before_lumeng() {
        let mut game = checkpoint(Hero::GuanYu, 32, Node::Boss, "jingzhou_warning", 1);
        game.battle.as_mut().unwrap().block = 8;
        game.boss_signature(0, BossMove::WhiteClothes);
        assert_eq!(game.battle.as_ref().unwrap().foes[0].weak, 0);
        game.battle.as_mut().unwrap().played_this_turn = 1;
        game.boss_signature(0, BossMove::WhiteClothes);
        assert_eq!(game.battle.as_ref().unwrap().foes[0].weak, 2);
    }

    #[test]
    fn wuzhang_morale_heals_only_on_first_successful_signature() {
        let mut game = checkpoint(Hero::ZhugeLiang, 40, Node::Boss, "star_lantern", 0);
        game.hp -= 12;
        let before = game.hp;
        let b = game.battle.as_mut().unwrap();
        b.block = 8;
        b.played_this_turn = 2;
        game.boss_signature(0, BossMove::NorthernExpedition(0));
        assert_eq!(game.hp, before + 6);
        game.battle.as_mut().unwrap().turn = 2;
        game.boss_signature(0, BossMove::NorthernExpedition(0));
        assert_eq!(game.hp, before + 6);
    }

    #[test]
    fn fancheng_flood_has_real_counter_and_failure_cost() {
        let mut game = checkpoint(Hero::GuanYu, 27, Node::Battle, "fancheng_flood_record", 0);
        let b = game.battle.as_mut().unwrap();
        b.turn = 2;
        b.block = 8;
        for foe in &mut b.foes { foe.intent = Intent::Guard(0); }
        let hp = b.foes[0].hp;
        let mut exposed = game.clone();
        exposed.battle.as_mut().unwrap().block = 0;
        let hero_hp = exposed.hp;
        let message = game.end_turn().unwrap();
        assert!(message.contains("樊城水势反击"));
        assert_eq!(game.battle.as_ref().unwrap().foes[0].hp, hp - 6);
        let message = exposed.end_turn().unwrap();
        assert!(message.contains("樊城水势失守"));
        assert_eq!(exposed.hp, hero_hp - 3);
    }

    #[test]
    fn mist_arrows_requires_surviving_covered_naval_raid() {
        let mut game = checkpoint(Hero::ZhugeLiang, 19, Node::Battle, "mist_arrows", 0);
        let b = game.battle.as_mut().unwrap();
        b.turn = 2;
        b.played_this_turn = 1;
        b.convoy_cover = Some(8);
        for foe in &mut b.foes { foe.intent = Intent::Guard(0); }
        let hp = b.foes[0].hp;
        let mut without_play = game.clone();
        without_play.battle.as_mut().unwrap().played_this_turn = 0;
        game.end_turn().unwrap();
        assert_eq!(game.battle.as_ref().unwrap().foes[0].hp, hp - 4);
        without_play.end_turn().unwrap();
        assert_eq!(without_play.battle.as_ref().unwrap().foes[0].hp, hp);
    }
}


#[cfg(test)]
mod jieting_elite_objective_regression {
    use super::*;

    #[test]
    fn elite_entry_preserves_the_pending_water_objective_for_each_plan() {
        for (plan, hp, cover) in [
            (JietingPlan::WaterPending, 12, 4),
            (JietingPlan::HillPending, 8, 0),
            (JietingPlan::RetreatPending, 12, 2),
        ] {
            let mut game = Game::new_with_campaign_difficulty(
                Hero::ZhugeLiang, 7, Difficulty::Warlords, "elite-water".into(),
            );
            game.floor = 26;
            game.jieting_plan = Some(plan);
            assert!(game.route_objective_hint(Node::Elite).unwrap().contains("水源"));
            game.floor = 27;
            game.last_node = Some(Node::Elite);
            game.start_battle(Node::Elite);
            let b = game.battle.as_ref().unwrap();
            assert_eq!(b.convoy_hp, Some(hp));
            assert_eq!(b.convoy_cover, Some(cover));
            assert!(game.tactical_objective().unwrap().contains("街亭水源"));
        }
    }
}


#[cfg(test)]
mod expanded_active_rule_regression {
    use super::*;

    #[test]
    fn automatic_ambush_break_does_not_award_player_counter_bounty() {
        let mut game = Game::new_with_campaign_difficulty(
            Hero::CaoCao, 7, Difficulty::Warlords, "ambush-auto-break".into(),
        );
        game.floor = 3;
        game.last_node = Some(Node::Battle);
        game.start_battle(Node::Battle);
        game.battle.as_mut().unwrap().foes[0].block = 1;
        game.deal_enemy_damage(0, 1, "troops");
        assert_eq!(game.battle.as_ref().unwrap().foes[0].block, 0);
        assert!(!game.battle.as_ref().unwrap().ambush_armor_broken);
        assert!(!game.win_battle().contains("伏击反制成功"));
    }

    #[test]
    fn expanded_market_cannot_remove_last_playable_card_or_charge_for_failure() {
        let mut game = Game::new_with_campaign_difficulty(
            Hero::CaoCao, 7, Difficulty::Warlords, "market-last-playable".into(),
        );
        game.stage = Stage::Market;
        game.gold = 150;
        game.deck = vec![Card::new("strike"), Card::new("cursed")];
        let before = game.deck.clone();
        assert!(game.remove_card(1).is_err());
        assert_eq!(game.gold, 150);
        assert_eq!(game.deck, before);
        game.remove_card(2).unwrap();
        assert_eq!(game.gold, 75);
        assert_eq!(game.deck.len(), 1);
    }

    #[test]
    fn yinping_late_water_shield_remains_excluded_after_recent_ring_eviction() {
        let mut game = Game::new_with_campaign_difficulty(
            Hero::ZhugeLiang, 7, Difficulty::Warlords, "yinping-ring".into(),
        );
        game.apply(Action::SetExpandedVariants {
            act1: 0, act2: 0, act3: 0, act4: 0, act5: 1,
        }).unwrap();
        game.floor = 40;
        game.last_node = Some(Node::Boss);
        game.jieting_plan = Some(JietingPlan::WaterResolved);
        game.start_battle(Node::Boss);
        for _ in 0..(MAX_RECENT_EVENTS + 1) {
            game.combat_event(EventKind::PowerTriggered, "controlled_ring_probe", 1, None);
        }
        let battle = game.battle.as_ref().unwrap();
        assert!(!battle.events.iter().any(|e| e.source == "jieting_late_water_settlement"));
        assert!(game.event_history.as_ref().unwrap().iter().any(|record|
            record.event.source == "jieting_late_water_settlement"));
        let before = game.to_json().unwrap();
        let hint = game.tactical_objective().unwrap();
        assert!(hint.contains("护甲达28/30"), "{hint}");
        assert!(hint.contains("免费护甲排除18点"), "{hint}");
        assert_eq!(game.to_json().unwrap(), before);
        assert!(!game.boss_signature(0, BossMove::YinpingFlank(0)).contains("阴平偷渡被截击"));
    }
}


#[cfg(test)]
mod late_jieting_boss_water_regression {
    use super::*;

    #[test]
    fn pending_jieting_water_objective_survives_until_either_act_four_boss() {
        // Controlled checkpoint: prior council is staged.
        for variant in [0, 1] {
            for (plan, water, cover) in [
                (JietingPlan::WaterPending, 12, 4),
                (JietingPlan::HillPending, 8, 0),
                (JietingPlan::RetreatPending, 12, 2),
            ] {
                let mut game = Game::new_with_campaign_difficulty(
                    Hero::ZhugeLiang, 7, Difficulty::Warlords, "late-jieting-boss".into(),
                );
                game.apply(Action::SetExpandedVariants {
                    act1: 0, act2: 0, act3: 0, act4: variant, act5: 0,
                }).unwrap();
                game.floor = 31;
                game.jieting_plan = Some(plan);
                assert!(game.route_objective_hint(Node::Boss).unwrap().contains("水源"));
                game.floor = 32;
                game.last_node = Some(Node::Boss);
                game.start_battle(Node::Boss);
                let b = game.battle.as_ref().unwrap();
                assert_eq!(b.convoy_hp, Some(water));
                assert_eq!(b.convoy_cover, Some(cover));
                assert!(game.tactical_objective().unwrap().contains("街亭水源"));
            }
        }
    }
}


#[cfg(test)]
mod cargo_forecast_regression {
    use super::*;

    #[test]
    fn all_tiers_forecast_real_even_turn_naval_loss_without_mutating_state() {
        for (tier, expected) in [
            (Difficulty::Warlords, 4),
            (Difficulty::Conqueror, 6),
            (Difficulty::Destiny, 8),
        ] {
            let mut game = Game::new_with_campaign_difficulty(
                Hero::CaoCao, 7, tier, "cargo-projection".into(),
            );
            game.floor = 19;
            game.last_node = Some(Node::Battle);
            game.wuchao_plan = Some(WuchaoPlan::RaidResolved);
            game.start_battle(Node::Battle);
            let b = game.battle.as_mut().unwrap();
            b.foes.truncate(1);
            b.foes[0].intent = Intent::Guard(0);
            b.foes[0].weak = 2;
            b.troops_hp = 0;
            b.troops_attack = 0;
            b.turn = 2;
            let before_rng = game.rng_state;
            let before_rev = game.revision;
            assert_eq!(game.projected_cargo_loss(), Some(expected));
            assert_eq!(game.rng_state, before_rng);
            assert_eq!(game.revision, before_rev);
            game.end_turn().unwrap();
            assert_eq!(game.battle.as_ref().unwrap().convoy_hp, Some(12 - expected));
        }
    }
}


#[cfg(test)]
mod expanded_rules_revision_compatibility {
    use super::*;

    #[test]
    fn absent_revision_keeps_shipped_expanded_rules_and_exact_replay() {
        let mut old = Game::new_with_campaign_rules_revision(
            Hero::CaoCao, 7, Difficulty::Warlords, "old-expanded-rules".into(), 0,
        );
        old.apply(Action::Choose { index: 1 }).unwrap();
        let json = old.to_json().unwrap();
        assert!(!json.contains("expanded_rules_revision"));
        let restored = Game::from_json(&json).unwrap();
        assert!(!restored.has_expanded_history_rules());
        assert_eq!(restored.verify_action_replay().unwrap(), 1);
        assert!(restored.reconstruct_event_history().is_ok());
        assert_eq!(restored.to_json().unwrap(), json);
    }

    #[test]
    fn new_rules_epoch_is_saved_anchored_and_replayed() {
        let mut current = Game::new_with_campaign_difficulty(
            Hero::CaoCao, 7, Difficulty::Warlords, "new-expanded-rules".into(),
        );
        current.apply(Action::Choose { index: 1 }).unwrap();
        let json = current.to_json().unwrap();
        let restored = Game::from_json(&json).unwrap();
        assert!(restored.has_expanded_history_rules());
        assert!(restored.audit_campaign_authority().is_ok());
        assert_eq!(restored.verify_action_replay().unwrap(), 1);
        assert!(restored.reconstruct_event_history().is_ok());
        let mut unsupported: serde_json::Value = serde_json::from_str(&json).unwrap();
        unsupported["expanded_rules_revision"] = serde_json::json!(255);
        assert!(Game::from_json(&unsupported.to_string()).is_err());
    }

    #[test]
    fn baseline_and_current_rules_differ_only_at_intended_tactical_boundary() {
        let mut old = Game::new_with_campaign_rules_revision(
            Hero::CaoCao, 7, Difficulty::Warlords, "old-naval".into(), 0,
        );
        let mut current = Game::new_with_campaign_difficulty(
            Hero::CaoCao, 7, Difficulty::Warlords, "new-naval".into(),
        );
        // Controlled entry only: the natural council path has separate tests.
        for game in [&mut old, &mut current] {
            game.floor = 19;
            game.last_node = Some(Node::Battle);
            game.wuchao_plan = Some(WuchaoPlan::RaidResolved);
            game.start_battle(Node::Battle);
            let b = game.battle.as_mut().unwrap();
            b.foes.truncate(1);
            b.foes[0].intent = Intent::Guard(0);
            b.foes[0].weak = 2;
            b.troops_hp = 0;
            b.troops_attack = 0;
            b.turn = 1;
        }
        assert_eq!(old.projected_cargo_loss(), Some(4));
        assert_eq!(current.projected_cargo_loss(), Some(2));
        old.end_turn().unwrap();
        current.end_turn().unwrap();
        assert_eq!(old.battle.as_ref().unwrap().convoy_hp, Some(8));
        assert_eq!(current.battle.as_ref().unwrap().convoy_hp, Some(10));
    }
}


#[cfg(test)]
mod expanded_economy_boundary_regression {
    use super::*;

    // Controlled scene entry: exercise the production action seam without
    // claiming that the seeded campaign naturally reached this checkpoint.
    fn story(event: u8) -> Game {
        let mut g = Game::new_with_campaign_difficulty(
            Hero::CaoCao, 7, Difficulty::Warlords, "economy-boundary".into(),
        );
        g.stage = Stage::Story;
        g.floor = 2;
        g.event_id = event;
        g.lore_current = None;
        g
    }

    #[test]
    fn full_health_paid_rations_are_rejected_atomically() {
        for event in [0, 2, 8] {
            let mut g = story(event);
            let before = g.to_json().unwrap();
            assert!(g.apply(Action::Choose { index: 1 }).is_err());
            assert_eq!(g.to_json().unwrap(), before);
        }
        let mut g = story(0);
        g.hp -= 8;
        let before_gold = g.gold;
        g.apply(Action::Choose { index: 1 }).unwrap();
        assert_eq!(g.gold, before_gold - 15);
        assert_eq!(g.hp, g.max_hp);
    }

    #[test]
    fn lethal_relic_sacrifice_never_awards_thick_armor_or_consumes_loot_rng() {
        let mut g = story(1);
        g.hp = 6;
        // Only Thick Armor remains, so the old grant would revive the hero.
        g.relic_history.extend(items::RELICS.iter()
            .filter(|(id, _)| *id != "厚甲").map(|(id, _)| (*id).to_owned()));
        let relics = g.relics.clone();
        let rng = g.rng_state;
        let gold = g.gold;
        g.apply(Action::Choose { index: 1 }).unwrap();
        assert_eq!(g.stage, Stage::Lost);
        assert_eq!(g.hp, 0);
        assert_eq!(g.relics, relics);
        assert_eq!(g.gold, gold);
        assert_eq!(g.rng_state, rng);
    }

    #[test]
    fn treasure_requires_actual_surviving_positive_gold_change() {
        let mut refund = story(4);
        refund.relics.push("聚宝".into());
        for card in &mut refund.deck { card.upgraded = true; }
        let gold = refund.gold;
        refund.apply(Action::Choose { index: 1 }).unwrap();
        assert_eq!(refund.gold, gold);

        let mut gain = story(3);
        gain.relics.push("聚宝".into());
        let gold = gain.gold;
        gain.apply(Action::Choose { index: 2 }).unwrap();
        assert_eq!(gain.gold, gold + 40);
    }

    #[test]
    fn unfinished_quest_cannot_consume_camp_or_story_upgrade() {
        let mut g = story(4);
        g.deck = vec![Card::new("quest_tulu"), Card::new("strike")];
        let mut camp = g.clone();
        camp.stage = Stage::Camp;
        let before = camp.to_json().unwrap();
        assert!(camp.apply(Action::Upgrade { index: 1 }).is_err());
        assert_eq!(camp.to_json().unwrap(), before);
        camp.apply(Action::Choose { index: 2 }).unwrap();
        assert!(!camp.deck[0].upgraded);
        assert!(camp.deck[1].upgraded);
        g.apply(Action::Choose { index: 1 }).unwrap();
        assert!(!g.deck[0].upgraded);
        assert!(g.deck[1].upgraded);
    }

    #[test]
    fn fatal_literary_choice_commits_defeat_without_paying_loot() {
        let mut g = story(0);
        g.lore_current = Some("taoyuan".into());
        g.hp = 6;
        let gold = g.gold;
        g.apply(Action::Choose { index: 2 }).unwrap();
        assert_eq!(g.stage, Stage::Lost);
        assert_eq!(g.hp, 0);
        assert_eq!(g.gold, gold);
        assert!(g.lore_current.is_none());
        assert!(g.lore_seen.iter().any(|id| id == "taoyuan"));
        assert!(Game::from_json(&g.to_json().unwrap()).is_ok());
    }

    #[test]
    fn herb_garden_grants_at_most_two_bottles_instead_of_free_full_refill() {
        for (initial, expected) in [(0, 2), (1, 3), (2, 3), (3, 3)] {
            let mut g = story(0);
            g.stage = Stage::Ancient;
            g.boon_choices = vec!["herb_garden".into()];
            g.potion_bag = vec!["healing".into(); initial];
            g.potions = initial as u8;
            g.apply(Action::Choose { index: 1 }).unwrap();
            assert_eq!(g.potion_bag.len(), expected);
            assert_eq!(usize::from(g.potions), expected);
        }
    }
}


#[cfg(test)]
mod expanded_long_economy_regression {
    use super::*;
    use crate::archetypes::Doctrine;

    fn campaign(hero: Hero) -> Game {
        Game::new_with_campaign_difficulty(
            hero, 7, Difficulty::Warlords, "long-economy".into(),
        )
    }

    #[test]
    fn all_ten_explicit_doctrines_offer_a_missing_member_without_granting_cards() {
        for focus in Doctrine::ALL {
            let mut game = campaign(focus.hero());
            game.apply(Action::SetDoctrine { id: focus.id().into() }).unwrap();
            let owned = focus.members()[0];
            game.deck.push(Card::new(owned));
            let deck = game.deck.clone();
            let before = vec![Card::new(owned), Card::new("strike"), Card::new("defend")];
            let mut offers = before.clone();
            game.guide_expanded_rewards(&mut offers);
            assert_eq!(offers.len(), 3);
            assert_eq!(offers.iter().zip(&before).filter(|(a,b)| a.id != b.id).count(), 1);
            assert!(offers.iter().any(|card|
                focus.contains(&card.id) && !deck.iter().any(|d| d.id == card.id)));
            assert_eq!(game.deck, deck);
            // When a missing member is already offered, guidance must not
            // consume RNG or replace a second slot.
            let rng = game.rng_state;
            let guided = offers.clone();
            game.guide_expanded_rewards(&mut offers);
            assert_eq!(offers, guided);
            assert_eq!(game.rng_state, rng);
        }
    }

    #[test]
    fn five_act_passive_recovery_budget_saturates_without_changing_legacy_rules() {
        let mut game = campaign(Hero::GuanYu);
        game.relics.extend(["神医".into(), "百草".into()]);
        game.boons.push("renewal".into());
        for (floor, expected) in [(8,16),(16,14),(24,12),(32,10),(40,8)] {
            game.floor = floor;
            assert_eq!(game.victory_recovery_cap(), Some(expected));
            assert_eq!(game.passive_victory_recovery(), expected);
        }
        let mut old = Game::new_with_campaign_rules_revision(
            Hero::GuanYu, 7, Difficulty::Warlords, "baseline-economy".into(), 0,
        );
        old.relics = game.relics.clone();
        old.boons = game.boons.clone();
        old.floor = 40;
        assert_eq!(old.victory_recovery_cap(), None);
        assert_eq!(old.passive_victory_recovery(), 16);
        // Test actual victory settlement on a controlled encounter.
        game.floor = 35;
        game.last_node = Some(Node::Battle);
        game.start_battle(Node::Battle);
        game.hp = game.max_hp - 20;
        let hp = game.hp;
        game.win_battle();
        assert_eq!(game.hp, hp + 8);
    }

    #[test]
    fn saturated_boon_offers_exclude_unusable_upgrades_and_potion_refills() {
        let mut game = campaign(Hero::CaoCao);
        game.potion_bag = vec!["healing".into(); 3];
        game.potions = 3;
        for card in &mut game.deck { card.upgraded = true; }
        for _ in 0..12 {
            let offers = game.choose_boons();
            assert_eq!(offers.len(), 3);
            assert!(!offers.iter().any(|id| id == "arsenal" || id == "herb_garden"));
            assert_eq!(offers.iter().collect::<std::collections::HashSet<_>>().len(), 3);
        }
    }

    #[test]
    fn blood_costs_cannot_be_underpaid_by_a_low_hp_hero() {
        let mut game = campaign(Hero::LuBu);
        game.apply(Action::Choose { index: 1 }).unwrap();
        game.hp = 4;
        game.battle.as_mut().unwrap().hand = vec![Card::new("xuezhai")];
        game.potion_bag = vec!["blood".into()];
        game.potions = 1;
        let before = game.to_json().unwrap();
        assert!(game.apply(Action::Play { index: 1, target: 1 }).is_err());
        assert_eq!(game.to_json().unwrap(), before);
        assert!(game.apply(Action::UsePotionAt { slot: 1, target: 1 }).is_err());
        assert_eq!(game.to_json().unwrap(), before);
        game.hp = 5;
        game.apply(Action::UsePotionAt { slot: 1, target: 1 }).unwrap();
        assert_eq!(game.hp, 1);
        assert_eq!(game.potions, 0);
    }

    #[test]
    fn lethal_generic_trades_cannot_award_gold_or_maximum_hp() {
        for (event, index, hp) in [(0,3,8),(2,2,7),(8,2,7),(6,2,8)] {
            let mut game = campaign(Hero::CaoCao);
            game.floor = 2;
            game.stage = Stage::Story;
            game.lore_current = None;
            game.event_id = event;
            game.hp = hp;
            let before = (game.gold, game.max_hp);
            game.apply(Action::Choose { index }).unwrap();
            assert_eq!(game.stage, Stage::Lost);
            assert_eq!(game.hp, 0);
            assert_eq!((game.gold, game.max_hp), before);
        }
    }
}


#[cfg(test)]
mod expanded_phase_forecast_regression {
    use super::*;

    #[test]
    fn second_phase_forecast_is_read_only_and_matches_end_turn() {
        // Controlled entry boundary, not a natural full campaign claim.
        let mut game = Game::new_with_campaign_difficulty(
            Hero::GuanYu, 0, Difficulty::Warlords, "phase-preview".into(),
        );
        game.floor = 8;
        game.last_node = Some(Node::Boss);
        game.start_battle(Node::Boss);
        game.stage = Stage::Combat;
        {
            let b = game.battle.as_mut().unwrap();
            b.foes[0].hp = b.foes[0].max_hp / 2;
            b.foes[0].intent = Intent::Guard(4);
            b.foes[0].poison = 0;
            b.troops_hp = 0;
        }
        let raw = game.to_json().unwrap();
        let hint = game.phase_transition_hint(0).expect("impending phase");
        assert!(hint.contains("本回合结束") && hint.contains("援军"));
        assert_eq!(game.to_json().unwrap(), raw);
        assert!(game.phase_transition_hint(99).is_none());
        let mut restored = Game::from_json(&raw).unwrap();
        let left = game.apply(Action::EndTurn).unwrap();
        let right = restored.apply(Action::EndTurn).unwrap();
        assert_eq!(left, right);
        assert_eq!(game.to_json().unwrap(), restored.to_json().unwrap());
        assert_eq!(game.battle.as_ref().unwrap().foes[0].phase, 1);
        assert!(game.phase_transition_hint(0).is_none());
    }
}


#[cfg(test)]
mod expanded_boss_preview_boundaries {
    use super::*;

    #[test]
    fn fourth_act_forecast_only_offers_counter_available_against_selected_boss() {
        // Controlled entry fixture; no claim of a natural cross-act journey.
        for variant in [0, 1] {
            for plan in [ChibiPlan::FireSettled, ChibiPlan::FleetSettled] {
                let mut game = Game::new_with_campaign_difficulty(
                    Hero::SunShangxiang, 7, Difficulty::Warlords, "boss-preview".into(),
                );
                game.apply(Action::SetExpandedVariants {
                    act1: 0, act2: 0, act3: 0, act4: variant, act5: 0,
                }).unwrap();
                game.floor = 31;
                game.chibi_plan = Some(plan);
                let before = game.to_json().unwrap();
                let route = game.route_objective_hint(Node::Boss).unwrap();
                assert_eq!(game.to_json().unwrap(), before);
                assert_eq!(route.contains("少引燃1层"), variant == 0 && plan == ChibiPlan::FireSettled);
                assert_eq!(route.contains("额外反击4点"), variant == 1 && plan == ChibiPlan::FleetSettled);
                game.floor = 32;
                game.last_node = Some(Node::Boss);
                game.start_battle(Node::Boss);
                let before = game.to_json().unwrap();
                let combat = game.tactical_objective().unwrap();
                assert_eq!(game.to_json().unwrap(), before);
                assert_eq!(combat.contains("少引燃1层"), variant == 0 && plan == ChibiPlan::FireSettled);
                assert_eq!(combat.contains("额外反击4点"), variant == 1 && plan == ChibiPlan::FleetSettled);
            }
        }
    }

    #[test]
    fn final_boss_route_and_objective_are_available_without_jieting_for_other_heroes() {
        for variant in [0, 1] {
            let mut game = Game::new_with_campaign_difficulty(
                Hero::LuBu, 7, Difficulty::Warlords, "final-preview".into(),
            );
            game.apply(Action::SetExpandedVariants {
                act1: 0, act2: 0, act3: 0, act4: 0, act5: variant,
            }).unwrap();
            game.floor = 39;
            let raw = game.to_json().unwrap();
            let route = game.route_objective_hint(Node::Boss).unwrap();
            assert!(route.contains(if variant == 0 { "姜维" } else { "邓艾" }));
            assert_eq!(game.to_json().unwrap(), raw);
            game.floor = 40;
            game.last_node = Some(Node::Boss);
            game.start_battle(Node::Boss);
            let raw = game.to_json().unwrap();
            let objective = game.tactical_objective().unwrap();
            assert!(objective.contains(if variant == 0 { "护甲8/10" } else { "护甲达10/12" }));
            assert_eq!(game.to_json().unwrap(), raw);
        }
    }

    #[test]
    fn fourth_act_opener_previews_exact_lane_and_leaves_live_campaign_untouched() {
        for seed in [231648, 614077] {
            let mut game = Game::new_with_campaign_difficulty(
                Hero::GuanYu, seed, Difficulty::Warlords, "act4-preview".into(),
            );
            assert!(game.route_option_hint(1).unwrap().contains("突围"));
            game.floor = 24;
            game.refresh_route();
            let before = game.to_json().unwrap();
            assert!(game.route_option_hint(0).is_none());
            for (i, node) in game.route.iter().copied().enumerate() {
                let index = i + 1;
                let hint = game.route_option_hint(index).unwrap();
                assert_eq!(game.to_json().unwrap(), before);
                let mut entered = game.clone();
                entered.apply(Action::Choose { index }).unwrap();
                match node {
                    Node::Story => {
                        assert!(hint.contains("低体力时可选"), "{hint}");
                        assert_eq!(entered.stage, Stage::Story);
                    }
                    Node::Battle => {
                        assert!(hint.starts_with("先备防御与药剂：第四幕首战"), "{hint}");
                        let expected = entered.battle.as_ref().unwrap().foes.iter()
                            .map(|foe| format!("{}（{}）", enemy_name(&foe.id), foe.intent.label()))
                            .collect::<Vec<_>>().join("、");
                        assert!(hint.ends_with(&expected), "{hint}");
                        assert_eq!(entered.stage, Stage::Combat);
                    }
                    _ => panic!("unexpected fourth-act opener node: {node:?}"),
                }
            }
        }
    }

    #[test]
    fn route_objective_hint_preserves_combined_modifiers_without_early_hiding() {
        let mut f19 = Game::new_with_campaign_difficulty(
            Hero::ZhugeLiang, 7, Difficulty::Warlords, "f19-combined".into(),
        );
        f19.floor = 18;
        f19.lore_flags.push("mist_arrows".into());
        f19.chibi_plan = Some(ChibiPlan::FirePending);
        let hint19 = f19.route_objective_hint(Node::Battle).unwrap();
        assert!(hint19.contains("雾江借箭") && hint19.contains("赤壁火攻"), "{hint19}");

        let mut f32 = Game::new_with_campaign_difficulty(
            Hero::ZhugeLiang, 7, Difficulty::Warlords, "f32-combined".into(),
        );
        f32.apply(Action::SetExpandedVariants {
            act1: 0, act2: 0, act3: 0, act4: 0, act5: 0,
        }).unwrap();
        f32.floor = 31;
        f32.jieting_plan = Some(JietingPlan::WaterPending);
        f32.chibi_plan = Some(ChibiPlan::FireSettled);
        let hint32 = f32.route_objective_hint(Node::Boss).unwrap();
        assert!(hint32.contains("水源") && hint32.contains("少引燃1层"), "{hint32}");

        let mut f40_jw = Game::new_with_campaign_difficulty(
            Hero::ZhugeLiang, 7, Difficulty::Warlords, "f40-jw-combined".into(),
        );
        f40_jw.apply(Action::SetExpandedVariants {
            act1: 0, act2: 0, act3: 0, act4: 0, act5: 0,
        }).unwrap();
        f40_jw.floor = 39;
        f40_jw.jieting_plan = Some(JietingPlan::WaterSettled);
        f40_jw.lore_flags.push("star_lantern".into());
        let hint40_jw = f40_jw.route_objective_hint(Node::Boss).unwrap();
        assert!(hint40_jw.contains("街亭守水") && hint40_jw.contains("五丈原军心"), "{hint40_jw}");

        let mut f40_da = Game::new_with_campaign_difficulty(
            Hero::ZhugeLiang, 7, Difficulty::Warlords, "f40-da-combined".into(),
        );
        f40_da.apply(Action::SetExpandedVariants {
            act1: 0, act2: 0, act3: 0, act4: 0, act5: 1,
        }).unwrap();
        f40_da.floor = 39;
        f40_da.jieting_plan = Some(JietingPlan::WaterSettled);
        let hint40_da = f40_da.route_objective_hint(Node::Boss).unwrap();
        assert!(hint40_da.contains("3/4张") && hint40_da.contains("不计入10/12")
            && hint40_da.contains("夺回4点护甲"), "{hint40_da}");
    }

    #[test]
    fn epoch_zero_preserves_market_zuoci_act4_pools_and_councils() {
        let mut ep0_market = Game::new_with_campaign_rules_revision(
            Hero::CaoCao, 7, Difficulty::Warlords, "epoch0-mkt".into(), 0,
        );
        ep0_market.stage = Stage::Market;
        ep0_market.gold = 300;
        ep0_market.deck = vec![Card::new("defend"), Card::new("defend")];
        assert_eq!(ep0_market.market_upgrade_price(), None);
        assert_eq!(ep0_market.apply(Action::Choose { index: 7 }).unwrap_err(), "军市选项不存在");
        assert!(ep0_market.apply(Action::Choose { index: 6 }).unwrap_err().contains("无可快捷移除卡牌"));

        let mut epoch0 = Game::new_with_campaign_rules_revision(
            Hero::CaoCao, 7, Difficulty::Warlords, "epoch0-invariance".into(), 0,
        );
        epoch0.apply(Action::SetExpandedVariants {
            act1: 0, act2: 0, act3: 1, act4: 0, act5: 0,
        }).unwrap();
        epoch0.floor = 24;
        epoch0.last_node = Some(Node::Boss);
        epoch0.start_battle(Node::Boss);
        for _ in 0..8 {
            assert!(!matches!(
                epoch0.battle.as_ref().unwrap().foes[0].intent,
                Intent::Boss(BossMove::StarOmen(_))
            ));
            epoch0.hp = epoch0.max_hp;
            epoch0.apply(Action::EndTurn).unwrap();
        }

        let mut pools = [std::collections::BTreeSet::new(), std::collections::BTreeSet::new()];
        for variant in [0_u8, 1_u8] {
            for seed in 1..=12_u64 {
                let mut g = Game::new_with_campaign_rules_revision(
                    Hero::SunShangxiang, seed, Difficulty::Warlords, format!("ep0-pool-{variant}-{seed}"), 0,
                );
                g.apply(Action::SetExpandedVariants {
                    act1: 0, act2: 0, act3: 0, act4: variant, act5: 0,
                }).unwrap();
                g.floor = 26;
                g.last_node = Some(Node::Battle);
                g.start_battle(Node::Battle);
                for foe in &g.battle.unwrap().foes {
                    pools[usize::from(variant)].insert(foe.id.clone());
                }
            }
        }
        assert_eq!(pools[0], pools[1], "epoch 0 must keep identical Act-4 pools across variants");

        let mut ep0_lubu = Game::new_with_campaign_rules_revision(
            Hero::LuBu, 7, Difficulty::Warlords, "ep0-council".into(), 0,
        );
        ep0_lubu.floor = 18;
        ep0_lubu.stage = Stage::Story;
        ep0_lubu.lore_current = None;
        ep0_lubu.event_id = 0;
        assert_eq!(ep0_lubu.story_fourth_option(), None);
    }
}
