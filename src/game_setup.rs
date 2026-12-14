//! Campaign creation and map regeneration, extracted from the large engine.
use crate::{Game, Card, Stage, RunMode, SAVE_VERSION, map, difficulty,
    resource_events, rng_events, combat_resource_events, foe_board_events,
    card_zone_events, combat_effect_events, battle_runtime_events, campaign_authority, telemetry_authority, CombatTelemetry};
use crate::content::Hero;

impl Game {
    pub fn new(hero: Hero, seed: u64) -> Self { Self::new_with_ascension(hero, seed, 0) }
    pub fn new_with_mode(hero: Hero, seed: u64, ascension: u8, mode: RunMode) -> Self {
        Self::new_with_identity(hero, seed, ascension, mode, String::new())
    }
    /// Starts an opt-in three-tier campaign without changing legacy ascension runs.
    pub fn new_with_campaign_difficulty(
        hero: Hero, seed: u64, difficulty: difficulty::Difficulty, run_id: String,
    ) -> Self {
        Self::new_with_campaign_rules_revision(hero, seed, difficulty, run_id, crate::EXPANDED_RULES_REVISION)
    }

    pub(crate) fn new_with_campaign_rules_revision(
        hero: Hero, seed: u64, difficulty: difficulty::Difficulty, run_id: String, revision: u8,
    ) -> Self {
        let mut game = Self::new_with_identity(hero, seed, 0, RunMode::Standard, run_id);
        game.difficulty = Some(difficulty);
        game.expanded_rules_revision = revision;
        game.act_map = None;
        game.map_lane = None;
        game.refresh_route();
        game.rng_history = Some(vec![rng_events::RngEvent::Started { state: game.rng_state }]);
        let initial = campaign_authority::CampaignState::current(&game);
        if let Some(history) = game.campaign_history.as_mut() {
            history[0] = campaign_authority::CampaignEvent::Started { state: initial };
        }
        game
    }
    pub fn new_with_identity(hero: Hero, seed: u64, ascension: u8, mode: RunMode, run_id: String) -> Self {
        let mut game = Self::new_with_ascension(hero,seed,ascension);
        game.mode = mode;
        game.run_id = run_id;
        // new_with_ascension initialized the Standard identity. Re-anchor
        // revision zero after choosing the actual mode and stable run ID.
        let initial = campaign_authority::CampaignState::current(&game);
        if let Some(history) = game.campaign_history.as_mut() {
            history[0] = campaign_authority::CampaignEvent::Started { state: initial };
        }
        game
    }
    pub fn new_with_ascension(hero: Hero, seed: u64, ascension: u8) -> Self {
        let mut deck = vec![];
        for _ in 0..5 { deck.push(Card::new("strike")); }
        for _ in 0..4 { deck.push(Card::new("defend")); }
        deck.push(Card::new(hero.signature()));
        let max_hp = hero.max_hp();
        let mut game = Self {
            version: SAVE_VERSION, revision: 0, seed, rng_state: seed.max(1),
            rng_trace: None, dispatch_parent: None, event_parent_trace: None, battle_trace: None,
            rng_history: Some(vec![]),
            hero, hp: max_hp, max_hp, gold: 90, floor: 0, stage: Stage::Map,
            last_node: None, route: vec![], deck: deck.clone(), relics: vec!["军旗".into()],
            potions: 1, battle: None, action_history: Some(vec![]), event_history: Some(vec![]),
            resource_history: Some(vec![resource_events::ResourceEvent::Started {
                state: resource_events::Resources { hp: max_hp, max_hp, gold: 90 },
            }]), battle_resource_history: Some(vec![combat_resource_events::BattleResourceEvent::Started]),
            foe_board_history: Some(vec![foe_board_events::FoeBoardEvent::Started]),
            card_zone_history: Some(vec![card_zone_events::CardZoneEvent::Started { deck }]),
            combat_effect_history: Some(vec![combat_effect_events::CombatEffectEvent::Started]),
            battle_runtime_history: Some(vec![battle_runtime_events::BattleRuntimeEvent::Started]),
            campaign_history: None,
            telemetry_history: Some(vec![telemetry_authority::TelemetryEvent::Started {
                state: CombatTelemetry::default(), archive_len: Some(0),
            }]),
            modifiers: vec![], doctrine: None, telemetry: CombatTelemetry::default(), rewards: vec![], market: vec![],
            log: vec![format!("{}率部出征，征途由此开始。", hero.name())],
            ascension: ascension.min(10), difficulty: None, expanded_rules_revision: 0, event_id: 0,
            potion_bag: vec!["healing".into()], shop_relic: None,
            relic_history: vec!["军旗".into()], victories: 0,
            boons: vec![], boon_choices: vec![], variants: None,
            mode: RunMode::Standard, run_id: String::new(), profile_start_receipt: false,
            act_map: None, map_lane: None, route_lanes: Vec::new(),
            lore_flags: vec![], lore_seen: vec![], lore_current: None,
            wuchao_plan: None, chibi_plan: None, jieting_plan: None,
            xiapi_plan: None, xiangfan_plan: None, market_upgraded: false,
            card_removals: 0, camp_drills: 0,
            easter_unlocked: Vec::new(),
        };
        game.refresh_route();
        // Map generation consumes RNG before revision zero is committed.
        game.rng_history = Some(vec![rng_events::RngEvent::Started {
            state: game.rng_state,
        }]);
        game.campaign_history = Some(vec![campaign_authority::CampaignEvent::Started {
            state: campaign_authority::CampaignState::current(&game),
        }]);
        game
    }
    pub(crate) fn refresh_route(&mut self) {
        let next = self.floor + 1;
        let rows = self.campaign_rows();
        let limit = self.campaign_max_floor();
        if next > limit {
            self.route.clear();
            self.route_lanes.clear();
            return;
        }
        let act = self.floor / rows;
        if self.act_map.as_ref().is_none_or(|map| map.act != act) {
            let generated = if self.difficulty.is_some() {
                map::ActMap::generate_expanded(|bound| self.random(bound), act)
            } else {
                map::ActMap::generate(|bound| self.random(bound), act)
            };
            self.act_map = Some(generated);
            self.map_lane = None;
        }
        let row = usize::from((next - 1) % rows);
        let choices = self.act_map.as_ref().expect("generated").routes(row,self.map_lane);
        self.route_lanes = choices.iter().map(|(lane,_)| *lane).collect();
        self.route = choices.iter().map(|(_,node)| *node).collect();
        // The water-defense encounter is a consequence of Zhuge Liang's
        // committed Jieting council, not a global map mutation affecting all
        // heroes and seeds. Preserve the seeded topology and terrain.
        if self.difficulty.is_some() && self.hero == Hero::ZhugeLiang
            && (26..=31).contains(&next) && matches!(self.jieting_plan,
                Some(crate::JietingPlan::WaterPending
                    | crate::JietingPlan::HillPending
                    | crate::JietingPlan::RetreatPending))
        {
            if !self.has_expanded_history_rules() {
                // Old expanded saves originally forced every reachable lane
                // to Battle. Keep that exact route for deterministic replay.
                self.route.fill(crate::Node::Battle);
            } else if !self.route.iter().any(|node|
                matches!(node, crate::Node::Battle | crate::Node::Elite))
                && let Some(first) = self.route.first_mut()
            {
                // Guarantee an immediate water-defense option without
                // deleting unrelated reachable camps, markets, or stories.
                // The player may choose another lane and defer the plan.
                *first = crate::Node::Battle;
            }
        }
    }
}


#[cfg(test)]
mod jieting_route_diversity_regression {
    use super::*;
    use crate::{Difficulty, JietingPlan, Node};

    #[test]
    fn pending_water_plan_preserves_reachable_rest_and_elite_choices_in_new_rules() {
        // Controlled map overlay fixture: validates the route transformation,
        // not a claim of a seed-based natural campaign route.
        let mut old = Game::new_with_campaign_rules_revision(
            Hero::ZhugeLiang, 7, Difficulty::Warlords, "old-route".into(), 0,
        );
        let mut current = Game::new_with_campaign_difficulty(
            Hero::ZhugeLiang, 7, Difficulty::Warlords, "new-route".into(),
        );
        let mut layout = map::ActMap::generate_expanded(|_| 0, 3);
        layout.rows[1] = [Node::Battle, Node::Camp, Node::Elite];
        for game in [&mut old, &mut current] {
            game.floor = 25;
            game.stage = Stage::Map;
            game.act_map = Some(layout.clone());
            game.map_lane = None;
            game.jieting_plan = Some(JietingPlan::WaterPending);
            let rng = game.rng_state;
            game.refresh_route();
            assert_eq!(game.rng_state, rng);
            assert_eq!(game.route_lanes, vec![0, 1, 2]);
        }
        assert_eq!(old.route, vec![Node::Battle; 3]);
        assert_eq!(current.route, vec![Node::Battle, Node::Camp, Node::Elite]);
        assert!(current.route_objective_hint(Node::Camp).unwrap().contains("暂缓"));
        assert!(current.route_objective_hint(Node::Elite).unwrap().contains("水源"));

        // A noncombat choice does not consume the pending historical plan.
        current.apply(crate::Action::Choose { index: 2 }).unwrap();
        assert_eq!(current.stage, Stage::Camp);
        assert_eq!(current.jieting_plan, Some(JietingPlan::WaterPending));
        current.apply(crate::Action::Choose { index: 1 }).unwrap();
        assert_eq!(current.jieting_plan, Some(JietingPlan::WaterPending));
        assert!(current.route.iter().any(|node| matches!(node, Node::Battle | Node::Elite)));
    }
}
