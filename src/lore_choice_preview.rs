//! Read-only presentation of authored story choices. Keep the applied rewards
//! and opening bonuses tied to the same inputs as their previews.
use crate::{Game, Stage, card_spec, lore};

pub(super) const BARGAIN_HP: i32 = 6;

pub(super) fn bargain_gold(beat: &lore::Beat) -> i32 {
    30 + beat.reward_gold
}

pub(super) fn after_bargain_hp(hp: i32) -> i32 {
    (hp - BARGAIN_HP).max(0)
}

#[derive(Default)]
pub(super) struct OpeningBonus {
    pub block: i32,
    pub strength: i32,
    pub scheme: i32,
    pub energy: i32,
    pub combo: i32,
    pub thorns: i32,
    pub command: i32,
    pub fury: i32,
}

impl OpeningBonus {
    pub(super) fn for_flags(hero: crate::content::Hero, flags: &[String]) -> Self {
        use crate::content::Hero;
        let has = |flag: &str| i32::from(flags.iter().any(|known| known == flag));
        let mut bonus = Self::default();
        match hero {
            Hero::GuanYu => {
                bonus.block =
                    6 * has("taoyuan_oath") + 3 * has("wenjiu_oath") * has("jingzhou_warning");
                bonus.strength = has("huarong_mercy");
            }
            Hero::ZhugeLiang => {
                bonus.scheme = 2 * has("longzhong_plan");
                bonus.energy = has("star_lantern");
            }
            Hero::SunShangxiang => {
                bonus.combo = 2 * has("jiangdong_covenant");
                bonus.thorns = 3 * has("river_divide");
            }
            Hero::CaoCao => {
                bonus.block = 7 * has("guandu_grain");
                bonus.command = 2 * has("xu_capital") + has("guandu_grain") * has("sevenstar_vow");
            }
            Hero::LuBu => {
                bonus.fury = 3 * has("red_hare");
                bonus.strength = has("phoenix_pavilion");
            }
        }
        bonus
    }

    fn added_labels(&self, before: &Self) -> Vec<String> {
        [
            ("统御", self.command - before.command),
            ("护甲", self.block - before.block),
            ("武勇", self.strength - before.strength),
            ("谋略", self.scheme - before.scheme),
            ("军令", self.energy - before.energy),
            ("连段", self.combo - before.combo),
            ("反击", self.thorns - before.thorns),
            ("怒气", self.fury - before.fury),
        ]
        .into_iter()
        .filter(|(_, amount)| *amount > 0)
        .map(|(label, amount)| format!("开战{label}+{amount}"))
        .collect()
    }
}

impl Game {
    /// Shared by the plain command view and the keyboard menu; does not apply a choice.
    pub fn lore_choice_labels(&self) -> Option<[String; 3]> {
        if self.stage != Stage::Story || self.in_council() {
            return None;
        }
        let beat = lore::beat(self.lore_current.as_deref()?)?;
        let already_known = self.lore_flags.iter().any(|flag| flag == beat.flag);
        let mut with_vow = self.lore_flags.clone();
        if !already_known {
            with_vow.push(beat.flag.into());
        }

        let heal = |amount: i32| amount.min((self.max_hp - self.hp).max(0));
        let card = card_spec(beat.reward_card).map_or("未知", |spec| spec.name);
        let mut vow = vec![format!(
            "+{}金/+{}体力/{}",
            beat.reward_gold,
            heal(beat.reward_heal),
            card
        )];
        vow.extend(
            OpeningBonus::for_flags(self.hero, &with_vow)
                .added_labels(&OpeningBonus::for_flags(self.hero, &self.lore_flags)),
        );

        let is_unseen = |id: &str| !self.lore_seen.iter().any(|seen| seen == id);
        if beat.id == "fengchu" && is_unseen("leiyang_review") {
            if let Some(next) = lore::beat("leiyang_review") {
                vow.push(format!("马上继续《{}》", next.title));
            }
        } else if !already_known {
            let act = (self.floor.saturating_sub(1) / self.campaign_rows()).min(2);
            // Name one direct prerequisite payoff. It becomes eligible, not
            // guaranteed: the actual encounter still depends on route and priority.
            if let Some(next) = lore::BEATS
                .iter()
                .filter(|next| {
                    next.prerequisite == Some(beat.flag)
                        && next.id != beat.id
                        && next.hero.is_none_or(|hero| hero == self.hero)
                        && is_unseen(next.id)
                        && (self.has_expanded_history_rules() || next.act >= act)
                })
                .min_by_key(|next| (next.act <= beat.act, next.chapter))
            {
                vow.push(format!("后续可遇《{}》", next.title));
            }
        }

        let eggs = lore::newly_completed_eggs(self.hero, &with_vow, &self.easter_unlocked);
        if !eggs.is_empty() {
            let bonus_gold: i32 = eggs.iter().map(|egg| egg.reward_gold).sum();
            let total_heal =
                heal(beat.reward_heal + eggs.iter().map(|egg| egg.reward_heal).sum::<i32>());
            vow.push(format!(
                "达成隐藏因果：另+{bonus_gold}金/+{}体力",
                total_heal - heal(beat.reward_heal)
            ));
        } else if !already_known
            && lore::EASTER_EGGS.iter().any(|egg| {
                egg.flags.contains(&beat.flag)
                    && egg.hero.is_none_or(|hero| hero == self.hero)
                    && !self.easter_unlocked.iter().any(|id| id == egg.id)
            })
        {
            vow.push("推进隐藏因果".into());
        }

        let hp_after = after_bargain_hp(self.hp);
        let hp_cost = self.hp - hp_after;
        let loot = bargain_gold(beat);
        let bargain = match (hp_after == 0, self.has_expanded_history_rules()) {
            (true, true) => format!("−{hp_cost}体力；征途结束，拿不到金"),
            (true, false) => "体力不足，无法取利".into(),
            (false, _) => format!("+{loot}金/−{hp_cost}体力；不新增因果"),
        };
        Some([
            format!("结缘：{} · {}", vow.join("；"), beat.vow),
            format!("取利：{bargain} · {}", beat.bargain),
            "不介入：无资源变化；不新增因果，跳过本卷".into(),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Action, Difficulty, Node, content::Hero};

    fn story(hero: Hero, id: &str) -> Game {
        let mut game = Game::new_with_campaign_difficulty(
            hero,
            425360,
            Difficulty::Warlords,
            "lore-preview".into(),
        );
        game.stage = Stage::Story;
        game.lore_current = Some(id.into());
        game
    }

    #[test]
    fn xudu_preview_matches_rewards_flag_and_later_opening() {
        let mut game = story(Hero::CaoCao, "xudu");
        game.hp -= 2;
        let snapshot = game.to_json().unwrap();
        let [vow, bargain, pass] = game.lore_choice_labels().unwrap();
        assert!(vow.contains("+15金/+2体力/屯田补给"), "{vow}");
        assert!(
            vow.contains("开战统御+2") && vow.contains("后续可遇《乌巢粮火》"),
            "{vow}"
        );
        assert!(
            bargain.contains("+45金/−6体力") && bargain.contains("不新增因果"),
            "{bargain}"
        );
        assert!(pass.contains("无资源变化"), "{pass}");
        assert!(game.lore_hint().contains(&vow));
        assert_eq!(game.to_json().unwrap(), snapshot);

        let mut bought = game.clone();
        bought.apply(Action::Choose { index: 2 }).unwrap();
        assert_eq!((bought.gold - game.gold, bought.hp - game.hp), (45, -6));
        assert!(!bought.lore_flags.iter().any(|flag| flag == "xu_capital"));

        let mut passed = game.clone();
        passed.apply(Action::Choose { index: 3 }).unwrap();
        assert_eq!(
            (passed.gold, passed.hp, passed.deck.len()),
            (game.gold, game.hp, game.deck.len())
        );
        assert!(!passed.lore_flags.iter().any(|flag| flag == "xu_capital"));

        let mut kept = game.clone();
        kept.apply(Action::Choose { index: 1 }).unwrap();
        assert_eq!((kept.gold - game.gold, kept.hp - game.hp), (15, 2));
        assert_eq!(kept.deck.last().unwrap().id, "granary_support");
        assert!(kept.lore_flags.iter().any(|flag| flag == "xu_capital"));
        assert!(
            lore::next_expanded_beat(kept.hero, 1, &kept.lore_flags, &kept.lore_seen)
                .is_some_and(|beat| beat.id == "guandu")
        );
        kept.start_battle(Node::Battle);
        bought.start_battle(Node::Battle);
        assert_eq!(
            kept.battle.unwrap().command - bought.battle.unwrap().command,
            2
        );
    }

    #[test]
    fn bargaining_previews_lethal_and_legacy_settlement() {
        for hp in [5, 6, 7] {
            let mut game = story(Hero::CaoCao, "guandu");
            game.lore_flags.push("xu_capital".into());
            game.hp = hp;
            let gold = game.gold;
            let [_, bargain, _] = game.lore_choice_labels().unwrap();
            let survives = hp > 6;
            assert_eq!(bargain.contains("+85金"), survives, "{bargain}");
            assert_eq!(
                bargain.contains("征途结束，拿不到金"),
                !survives,
                "{bargain}"
            );
            game.apply(Action::Choose { index: 2 }).unwrap();
            assert_eq!(game.gold - gold, if survives { 85 } else { 0 });
            assert_eq!(game.stage == Stage::Lost, !survives);
            assert_eq!(game.hp, (hp - 6).max(0));
        }
        let mut legacy = Game::new(Hero::CaoCao, 7);
        legacy.stage = Stage::Story;
        legacy.lore_current = Some("guandu".into());
        legacy.hp = 5;
        assert!(legacy.lore_choice_labels().unwrap()[1].contains("体力不足，无法取利"));
        let before = legacy.to_json().unwrap();
        assert!(legacy.apply(Action::Choose { index: 2 }).is_err());
        assert_eq!(legacy.to_json().unwrap(), before);
    }

    #[test]
    fn previews_only_new_opening_bonus_and_does_not_spoil_hidden_ending() {
        let mut game = story(Hero::GuanYu, "huarong");
        game.lore_flags.push("baima_debt".into());
        game.hp -= 20;
        let before = game.clone();
        let [vow, _, _] = game.lore_choice_labels().unwrap();
        assert!(
            vow.contains("开战武勇+1") && vow.contains("另+35金/+8体力"),
            "{vow}"
        );
        assert!(!vow.contains("青龙旧债"), "{vow}");
        game.apply(Action::Choose { index: 1 }).unwrap();
        let beat = lore::beat("huarong").unwrap();
        assert_eq!(game.gold - before.gold, beat.reward_gold + 35);
        assert_eq!(game.hp - before.hp, beat.reward_heal + 8);
        game.stage = Stage::Story;
        game.lore_current = Some("huarong".into());
        let [vow, _, _] = game.lore_choice_labels().unwrap();
        assert!(
            !vow.contains("开战武勇+1") && !vow.contains("另+35金"),
            "{vow}"
        );
    }
}
