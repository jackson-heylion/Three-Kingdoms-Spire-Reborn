#![recursion_limit = "256"]
//! Browser adapter. No browser imports or duplicate rules. Long IDs, seeds,
//! and saved bytes never transit a JS Number. Each WASM owns exactly one run.
mod view;
#[cfg(target_arch = "wasm32")]
mod wasm;
use game::{
    Action, Difficulty, Game, RunMode, Stage, challenges::ChallengeModifier, content::Hero,
    progression::Profile,
};
use serde::Deserialize;
use serde_json::{Value, json};
const HEROES: [Hero; 5] = [
    Hero::GuanYu,
    Hero::ZhugeLiang,
    Hero::SunShangxiang,
    Hero::CaoCao,
    Hero::LuBu,
];
const MAX_INPUT: usize = 64 * 1024 * 1024;
const MAX_TAIL: usize = 512;
#[derive(Default)]
pub struct Session {
    game: Option<Game>,
    profile: Profile,
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Catalog,
    Daily {
        date: String,
    },
    New {
        run_id: String,
        #[serde(default)]
        hero: String,
        #[serde(default)]
        seed: String,
        #[serde(default)]
        difficulty: Option<Difficulty>,
        #[serde(default)]
        mode: RunMode,
        #[serde(default)]
        ascension: u8,
        #[serde(default)]
        date: String,
    },
    Restore {
        snapshot: String,
        #[serde(default)]
        actions: Vec<Action>,
        #[serde(default)]
        chronicle: Option<String>,
        #[serde(default)]
        expected: Option<String>,
    },
    Act {
        revision: String,
        action: Action,
    },
    Preview {
        revision: String,
        action: Action,
    },
    Review {
        revision: String,
    },
    Verify,
    Export,
    Profile,
    Archive,
    View,
}
fn track(p: &mut Profile, g: &Game, loaded: bool) -> Result<(), String> {
    p.on_start_once(g)?;
    p.observe(g);
    if (!loaded || g.profile_start_receipt) && matches!(g.stage, Stage::Won | Stage::Lost) {
        let key = if g.run_id.is_empty() {
            format!(
                "legacy:{}:{}:{}:{}:{:?}",
                g.hero.name(),
                g.seed,
                g.floor,
                g.revision,
                g.stage
            )
        } else {
            g.run_id.clone()
        };
        p.record(g, key)?;
    }
    Ok(())
}
impl Session {
    pub fn request(&mut self, bytes: &[u8]) -> Result<Value, String> {
        if bytes.len() > MAX_INPUT {
            return Err("存档超过本机读取上限".into());
        }
        let req: Request =
            serde_json::from_slice(bytes).map_err(|e| format!("请求格式有误：{e}"))?;
        match req {
            Request::Catalog => return Ok(view::catalog()),
            Request::Daily { date } => {
                let (h, seed) = game::challenges::daily_challenge(&date).ok_or("无效日期")?;
                return Ok(json!({"hero":view::code(h),"seed":seed.to_string()}));
            }
            Request::New {
                run_id,
                hero,
                seed,
                difficulty,
                mode,
                ascension,
                date,
            } => {
                if run_id.is_empty()
                    || run_id.len() > 96
                    || !run_id
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || c == b'-')
                {
                    return Err("无效战役编号".into());
                }
                if self.profile.started_run_ids.contains(&run_id) {
                    return Err("战役编号重复，请重新出征".into());
                }
                let mut next = if mode == RunMode::Daily && difficulty.is_none() {
                    let (h, seed) = game::challenges::daily_challenge(&date)
                        .ok_or("日期格式应为 YYYY-MM-DD")?;
                    Game::new_with_identity(h, seed, 3, mode, run_id)
                } else {
                    let h = Hero::parse(&hero).ok_or("请选择武将")?;
                    let seed = seed
                        .parse::<u64>()
                        .map_err(|_| "种子应为 0 到 18446744073709551615 之间的整数")?;
                    if let Some(tier) = difficulty {
                        if mode != RunMode::Standard || ascension != 0 {
                            return Err("五幕战役不能混用旧制飞升或挑战模式".into());
                        }
                        Game::new_with_campaign_difficulty(h, seed, tier, run_id)
                    } else {
                        if ascension > 10
                            || (mode == RunMode::Standard
                                && ascension > self.profile.next_ascension(h))
                        {
                            return Err("这个飞升等级尚未解锁，可改选自由战役".into());
                        }
                        Game::new_with_identity(h, seed, ascension, mode, run_id)
                    }
                };
                next.profile_start_receipt = true;
                next.validate()?;
                track(&mut self.profile, &next, false)?;
                self.game = Some(next);
            }
            Request::Restore {
                snapshot,
                actions,
                chronicle,
                expected,
            } => {
                // Stage imports in isolation. A failed replay leaves the live game intact.
                if actions.len() > MAX_TAIL {
                    return Err("存档增量过长".into());
                }
                let mut next = Game::from_json(&snapshot)?;
                let mut p = match chronicle {
                    Some(raw) => Profile::from_json(&raw)?,
                    None => self.profile.clone(),
                };
                for a in actions {
                    next.apply(a)?;
                }
                if expected.is_some_and(|r| r != next.revision.to_string()) {
                    return Err("存档步数不符，请选择备份".into());
                }
                track(&mut p, &next, true)?;
                self.profile = p;
                self.game = Some(next);
            }
            Request::Act { revision, action } => {
                let g = self.game.as_mut().ok_or("尚未开局")?;
                if revision != g.revision.to_string() {
                    return Err("局面已经变化，请重新选择".into());
                }
                if let Action::SetModifier {
                    ref id,
                    enabled: true,
                } = action
                {
                    let rule = ChallengeModifier::parse(id).ok_or("未识别的挑战")?;
                    if !self.profile.can_use_modifier(rule) {
                        return Err("这一挑战尚未解锁".into());
                    }
                }
                let (messages, trace) = g.apply_with_battle_trace(action)?;
                track(&mut self.profile, g, false)?;
                let mut screen = self.screen(messages);
                if let Some(trace) = trace {
                    screen["combat"] = json!(trace);
                }
                return Ok(screen);
            }
            Request::Preview { revision, action } => {
                let g = self.active()?;
                if revision != g.revision.to_string() {
                    return Err("局面已经变化，请重新选择".into());
                }
                if !matches!(
                    action,
                    Action::Play { .. }
                        | Action::PlaySelected { .. }
                        | Action::UsePotionAt { .. }
                        | Action::EndTurn
                        | Action::AssaultGate
                        | Action::Discard { .. }
                ) {
                    return Err("该操作不可试算".into());
                }
                let mut after = g.clone();
                after.apply(action)?;
                return Ok(view::preview(g, &after));
            }
            Request::Review { revision } => {
                let step = revision.parse().map_err(|_| "请输入可回顾的步数")?;
                return Ok(view::game(&self.active()?.reconstruct_game_at(step)?));
            }
            Request::Verify => return Ok(json!({"steps":self.active()?.verify_action_replay()?})),
            Request::Export => return Ok(json!({"snapshot":self.active()?.to_json()?})),
            Request::Profile => return Ok(json!({"chronicle":self.profile.to_json()?})),
            Request::Archive => return Ok(view::archive(&self.profile, self.game.as_ref())),
            Request::View => {}
        }
        Ok(self.screen(Vec::new()))
    }
    fn active(&self) -> Result<&Game, String> {
        self.game.as_ref().ok_or_else(|| "尚未开局".into())
    }
    fn screen(&self, messages: Vec<String>) -> Value {
        json!({"game":self.game.as_ref().map(view::game),"chronicle":serde_json::to_string(&self.profile).expect("serializable profile"),
    "messages":messages.iter().map(|line|view::narrative(line)).collect::<Vec<_>>()})
    }
}
