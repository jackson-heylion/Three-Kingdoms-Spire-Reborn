//! Optional, one-action presentation data. This never enters a save or any
//! authority journal. Only the successfully committed draft reaches the caller.
//! Event offsets are local to this trace, not cursors into the 80-event ring.
use crate::{Action, CombatEvent, Game, Intent};
use serde::Serialize;

#[derive(Clone, Debug, Default, Serialize)]
pub struct BattleTrace {
    pub events: Vec<CombatEvent>,
    pub impacts: Vec<Impact>,
    pub moves: Vec<EnemyMove>,
    pub cancelled: Vec<usize>,
}

/// What actually absorbed a hit, before turn cleanup or victory removes it.
#[derive(Clone, Debug, Serialize)]
pub struct Impact {
    pub at: usize,
    pub blocked: i32,
    pub protected: i32,
    pub hp: i32,
    pub block: i32,
}

/// Intent execution is distinct from forecasts. A guard or rally may emit
/// *zero* journal entries. The range [start, end) contains its nested effects.
#[derive(Clone, Debug, Serialize)]
pub struct EnemyMove {
    pub index: usize,
    pub start: usize,
    pub end: usize,
    pub title: String,
    pub before: Formation,
    pub after: Formation,
}

#[derive(Clone, Debug, Serialize)]
pub struct Formation {
    pub hp: i32,
    pub gold: i32,
    pub wildfire: u8,
    pub penalty: u8,
    pub foes: Vec<FoeVitals>,
}

#[derive(Clone, Debug, Serialize)]
pub struct FoeVitals {
    pub hp: i32,
    pub block: i32,
    pub strength: i32,
    pub phase: u8,
}

impl BattleTrace {
    pub(crate) fn impact(&mut self, blocked: i32, protected: i32, hp: i32, block: i32) {
        self.impacts.push(Impact {
            at: self.events.len(),
            blocked,
            protected,
            hp,
            block,
        });
    }
}

impl Game {
    /// Observe exactly one normal application, never a simulated second turn.
    /// Restore, preview and replay continue calling the uninstrumented apply.
    pub fn apply_with_battle_trace(
        &mut self,
        action: Action,
    ) -> Result<(Vec<String>, Option<Box<BattleTrace>>), String> {
        self.battle_trace = self.battle.is_some().then(Box::default);
        let result = self.apply(action);
        let trace = self.battle_trace.take();
        result.map(|lines| (lines, trace))
    }

    fn formation(&self) -> Formation {
        let b = self.battle.as_ref().expect("enemy acts in a battle");
        Formation {
            hp: self.hp,
            gold: self.gold,
            wildfire: b.wildfire,
            penalty: b.next_turn_energy_penalty,
            foes: b
                .foes
                .iter()
                .map(|f| FoeVitals {
                    hp: f.hp,
                    block: f.block,
                    strength: f.strength,
                    phase: f.phase,
                })
                .collect(),
        }
    }

    pub(crate) fn observe_intent(&self, intent: &Intent) -> Option<(usize, String, Formation)> {
        self.battle_trace
            .as_ref()
            .map(|t| (t.events.len(), intent.label(), self.formation()))
    }

    pub(crate) fn observe_result(
        &mut self,
        index: usize,
        observation: Option<(usize, String, Formation)>,
    ) {
        if let Some((start, title, before)) = observation {
            let after = self.formation();
            if let Some(t) = self.battle_trace.as_mut() {
                t.moves.push(EnemyMove {
                    index,
                    start,
                    end: t.events.len(),
                    title,
                    before,
                    after,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        EventKind, RunMode, Stage,
        content::Hero,
        event_stack::{Listener, Response},
    };

    fn duel() -> Game {
        let mut game = Game::new_with_mode(Hero::GuanYu, 1, 0, RunMode::Custom);
        game.apply(Action::Choose { index: 1 }).unwrap();
        assert_eq!(game.stage, Stage::Combat);
        game
    }

    #[test]
    fn observing_does_not_change_any_saved_byte_or_survive_a_rejection() {
        let mut game = duel();
        let mut control = game.clone();
        assert!(
            game.apply_with_battle_trace(Action::Play {
                index: 99,
                target: 1
            })
            .is_err()
        );
        assert!(game.battle_trace.is_none());
        assert_eq!(game.to_json().unwrap(), control.to_json().unwrap());
        for _ in 0..40 {
            let expected = control.apply(Action::EndTurn).unwrap();
            let (messages, trace) = game.apply_with_battle_trace(Action::EndTurn).unwrap();
            assert_eq!(expected, messages);
            assert!(game.battle_trace.is_none());
            assert_eq!(game.to_json().unwrap(), control.to_json().unwrap());
            if game.stage == Stage::Lost {
                let trace = trace.unwrap();
                assert_eq!(trace.events.last().unwrap().kind, EventKind::BattleEnded);
                assert!(trace.impacts.iter().any(|hit| hit.hp == 0));
                assert!(game.battle.is_none());
                return;
            }
        }
        panic!("expected defeat");
    }

    #[test]
    fn cancelled_swings_do_not_absorb_armor_or_count_as_hits() {
        let mut game = duel();
        let listener = Listener {
            id: "stop".into(),
            source: "foe:0".into(),
            target: Some("hero".into()),
            kind: EventKind::DamageReceived,
            priority: 0,
            charges: 1,
            effect: Response::Cancel,
        };
        game.apply(Action::RegisterReaction { listener }).unwrap();
        let (_, trace) = game.apply_with_battle_trace(Action::EndTurn).unwrap();
        let trace = trace.unwrap();
        assert_eq!(trace.cancelled.len(), 1);
        assert_eq!(
            trace.events[trace.cancelled[0]].kind,
            EventKind::EventCountered
        );
        assert_eq!(trace.impacts.len(), 1);
        let hit = &trace.impacts[0];
        assert_eq!(
            (hit.blocked, hit.protected, hit.hp, hit.block),
            (3, 0, 80, 1)
        );
    }

    #[test]
    fn armor_troops_and_reflected_hits_are_recorded_separately_before_cleanup() {
        let mut game = duel();
        let b = game.battle.as_mut().unwrap();
        b.block = 1;
        b.troops_hp = 3;
        b.thorns = 4;
        let (_, trace) = game.apply_with_battle_trace(Action::EndTurn).unwrap();
        let trace = trace.unwrap();
        let mut hits = Vec::new();
        for hit in &trace.impacts {
            let e = &trace.events[hit.at];
            hits.push((e.source.as_str(), hit.blocked, hit.protected, e.amount));
        }
        assert_eq!(
            hits,
            vec![
                ("foe:0", 1, 2, 0),
                ("thorns", 0, 0, 4),
                ("foe:0", 0, 1, 2),
                ("thorns", 0, 0, 4),
            ]
        );
    }
}
