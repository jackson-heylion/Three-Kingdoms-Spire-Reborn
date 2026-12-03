//! Optional full-keyboard terminal menu for macOS/Linux without platform crates.
//! Raw mode is scoped by RAII, and the existing plain line CLI remains supported.
use super::{App, Stage, Card, card_label, card_spec, hud, potion_name};
use three_kingdoms_spire_reborn::{Game, ChibiPlan, WuchaoPlan, JietingPlan, XiapiPlan, XiangfanPlan, Difficulty, challenges::ChallengeModifier, content::{Effect, Hero}};
use unicode_width::UnicodeWidthChar;
#[cfg(test)] use unicode_width::UnicodeWidthStr;
use std::{fs::File,io::{self, Read, Write, IsTerminal},process::{Command,Stdio}};

struct RawTerminal { original: String }
impl RawTerminal {
    fn stty(args:&[&str])->io::Result<std::process::Output> {
        let tty=File::open("/dev/tty")?;
        Command::new("stty").args(args).stdin(Stdio::from(tty)).output()
    }
    fn new()->io::Result<Self> {
        let initial=Self::stty(&["-g"])?;
        if !initial.status.success() {return Err(io::Error::other("stty -g failed"));}
        let old=String::from_utf8(initial.stdout)
            .map_err(|e|io::Error::other(e.to_string()))?.trim().to_owned();
        if old.is_empty() {return Err(io::Error::other("could not read terminal mode"));}
        let result=Self::stty(&["-icanon","-echo","min","1","time","0"])?;
        if !result.status.success() {return Err(io::Error::other("could not set raw terminal"));}
        Ok(Self{original:old})
    }
}
impl Drop for RawTerminal {
    fn drop(&mut self) {let _=Self::stty(&[self.original.as_str()]);}
}
fn campaign_hero_choices() -> Vec<(String, String)> {
    [
        ("关羽·青龙偃月", "guanyu"),
        ("诸葛亮·八卦谋略", "zhuge"),
        ("孙尚香·连弩追击", "sun"),
        ("曹操·亲兵统御", "cao"),
        ("吕布·无双战魂", "lubu"),
    ].into_iter().map(|(label, hero)|
        (label.to_owned(), format!("@campaign {hero}"))).collect()
}

fn campaign_tier_choices(hero: &str) -> Vec<(String, String)> {
    let mut options = Difficulty::ALL.into_iter().map(|tier|
        (format!("{} · {}", tier.name(), tier.rules_summary()),
            format!("campaign {hero} auto {}", tier.id())))
        .collect::<Vec<_>>();
    options.push(("返回选将（不修改存档）".into(), "@cancel".into()));
    options
}

fn live_target(game: Option<&three_kingdoms_spire_reborn::Game>, requested: usize) -> usize {
    let Some(battle) = game.and_then(|g| g.battle.as_ref()) else { return 1; };
    if requested.checked_sub(1).and_then(|i| battle.foes.get(i))
        .is_some_and(|foe| foe.hp > 0)
    { return requested; }
    battle.foes.iter().position(|foe| foe.hp > 0).map_or(1, |index| index + 1)
}

pub(super) fn choices(app:&App,target:usize)->Vec<(String,String)> {
    let Some(game)=app.game.as_ref() else {
        return campaign_hero_choices();
    };
    match game.stage {
        Stage::Map=>{
            let mut options=game.route.iter().enumerate()
                .map(|(idx,node)|{
                    let label=format!("路线{} {}（道{}）",idx+1,node.name(),
                        game.route_lanes.get(idx).copied().unwrap_or(idx as u8)+1);
                    (label,format!("choose {}",idx+1))
                }).collect::<Vec<_>>();
            if game.difficulty.is_some() {
                options.push(("查看本幕完整地图".into(), "map".into()));
                options.push(("查看战史档案（动作重放核验）".into(), "history-audit".into()));
            }
            options
        },
        Stage::Combat=>{
            let mut options=game.battle.as_ref().map_or(vec![],|b|
                b.hand.iter().enumerate()
                    .map(|(index,card)| {
                        let mut label = combat_card_label(card,b.energy);
                        if card_spec(&card.id).is_some_and(|spec|
                            matches!(spec.effect, Effect::TutorAttack | Effect::CopyDiscard)) {
                            label.push_str(" ·回车选取副牌");
                        }
                        (label,format!("play {} {target}",index+1))
                    }).collect::<Vec<_>>());
            if let Some(battle) = game.battle.as_ref() {
                if let Some(siege) = battle.siege_status() {
                    let cost = siege.cost;
                    let option = if siege.can_assault {
                        (format!("攻城破门（{cost}军令）"), "assault".into())
                    } else {
                        (format!("× 攻城破门（需{cost}军令）"), "@siege-unavailable".into())
                    };
                    options.push(option);
                }
                if battle.discard_tokens > 0 {
                    options.extend(battle.hand.iter().enumerate().map(|(index, card)|
                        (format!("弃换【{}】（剩{}次）", card.name(), battle.discard_tokens),
                            format!("discard {}", index + 1))));
                }
            }
            options.push(("结束本回合".into(),"end".into()));
            for (index,potion) in game.potion_bag.iter().enumerate() {
                let scope = match potion.as_str() {
                    "fire" | "poison" => format!(" →目标{target}"),
                    "weak" => " →敌方全体".to_owned(),
                    _ => String::new(),
                };
                options.push((format!("药剂{}：{}{}",index+1,potion_name(potion),scope),
                    format!("use {} {target}",index+1)));
            }
            options.push(("查看战斗事件审计".into(),"events".into()));
            options
        }
        Stage::Reward=> {
            let mut options=game.rewards.iter().enumerate()
                .map(|(idx,card)|(format!("选择 {}",card_label(card)),format!("choose {}",idx+1)))
                .collect::<Vec<_>>();
            options.push(("放弃奖励".into(),"choose 0".into()));
            options
        }
        Stage::Camp=>{
            let mut options = Vec::new();
            if !game.modifiers.contains(&ChallengeModifier::NoRest) {
                options.push(("扎营休整".into(), "choose 1".into()));
            }
            options.push(("强化牌组首张可升级卡".into(), "choose 2".into()));
            let drill_label = match game.camp_drill_hp_gain() {
                0 => "操练体魄：已臻饱和（+0 生命上限）".into(),
                gain => format!("操练体魄：生命上限+{gain}"),
            };
            options.push((drill_label, "choose 3".into()));
            options
        },
        Stage::Market=> {
            let mut offers=game.market.iter().enumerate()
                .map(|(index,card)| {
                    let price = Game::market_card_price(index + 1).unwrap_or(0);
                    (format!("购入牌组 {} / {price} 金", card_label(card)),
                        format!("choose {}", index + 1))
                }).collect::<Vec<_>>();
            offers.extend([
                ("随机药剂 / 55 金".into(),"choose 4".into()),
                ("遗物 / 155 金".into(),"choose 5".into()),
                (if game.market_upgrade_price().is_some() {
                    format!("移除诅咒/突刺/防牌 / {} 金", game.card_removal_price())
                } else { "移除基础牌 / 75 金".into() }, "choose 6".into()),
            ]);
            if let Some(upgrade_cost) = game.market_upgrade_price().filter(|_| !game.market_upgraded) {
                offers.push((format!("整训升级首张可升级牌 / {upgrade_cost} 金"), "choose 7".into()));
            }
            offers.push(("离开军市".into(),"choose 0".into()));
            offers
        }
        Stage::Story=>{
            let mut options = if game.jieting_plan == Some(JietingPlan::Council) {
                vec![
                    ("扼守水源 · 耗20金 / 第四幕护甲+14、第五幕护甲+8".into(), "choose 1".into()),
                    ("上山据险 · 耗8体力 / 当前敌军武勇+1、第五幕损至多12金".into(), "choose 2".into()),
                    ("及时撤退 · 第四幕敌获盾、第五幕恢复至多8体力".into(), "choose 3".into()),
                ]
            } else if game.chibi_plan == Some(ChibiPlan::Council) {
                vec![
                    ("借东风火攻 · 耗20金 / 敌受创、我方须扑火；第四幕有后勤债务".into(), "choose 1".into()),
                    ("稳守水军 · 耗8体力 / 第三幕获盾、第四幕留存舰队".into(), "choose 2".into()),
                    ("不介入 · 第三幕敌获盾、第四幕敌增武勇".into(), "choose 3".into()),
                ]
            } else if game.wuchao_plan == Some(WuchaoPlan::Council) {
                vec![
                    ("夜袭乌巢 · 耗20金 / 破敌前锋但己方易伤1".into(), "choose 1".into()),
                    ("固守粮道 · 耗8体力 / 下幕首战护甲+12".into(), "choose 2".into()),
                    ("不介入 · 下幕首战敌前锋护甲+12".into(), "choose 3".into()),
                ]
            } else if game.xiapi_plan == Some(XiapiPlan::Council) {
                vec![
                    ("分兵夹击 · 耗16金 / 削弱敌锋损血并增怒，暴露易伤".into(), "choose 1".into()),
                    ("陷阵死守 · 耗6体力 / 下战与关底获护甲+武勇".into(), "choose 2".into()),
                    ("赤兔孤骑 · 增怒多抽1牌 / 敌军全军获护甲".into(), "choose 3".into()),
                ]
            } else if game.xiangfan_plan == Some(XiangfanPlan::Council) {
                vec![
                    ("乘汛决堤 · 耗16金 / 淹损敌前锋并虚弱，后继耗至多10金".into(), "choose 1".into()),
                    ("筑堰护民 · 耗6体力 / 下战与关底护甲+12/+14及反击".into(), "choose 2".into()),
                    ("按兵守渡 · 保留资源 / 下战与关底敌前锋获甲增攻".into(), "choose 3".into()),
                ]
            } else if let Some(beat) = game.lore_current.as_deref()
                .and_then(three_kingdoms_spire_reborn::lore::beat)
            {
                vec![
                    (format!("结缘：{}", beat.vow), "choose 1".into()),
                    (format!("取利：{}", beat.bargain), "choose 2".into()),
                    ("不介入（保留原状）".into(), "choose 3".into()),
                ]
            } else {
                game.story_choice_labels().into_iter().enumerate()
                    .map(|(i, label)| (label.to_owned(), format!("choose {}", i + 1)))
                    .collect()
            };
            if let Some(label) = game.story_fourth_option() {
                options.push((label.into(), "choose 4".into()));
            }
            if let Some(label) = game.story_fifth_option() {
                options.push((label.into(), "choose 5".into()));
            }
            options
        },
        Stage::Ancient=>game.boon_choices.iter().enumerate()
            .map(|(idx,id)|(format!("先贤赐福：{}",three_kingdoms_spire_reborn::items::boon_name(id)),
                format!("choose {}",idx+1))).collect(),
        Stage::Won|Stage::Lost=>{
            let mut options = campaign_hero_choices();
            options.push(("打开战功簿".into(), "chronicle".into()));
            if game.difficulty.is_some() {
                options.push(("查看战史档案（动作重放核验）".into(), "history-audit".into()));
            }
            options
        },
    }
}
/// Only keyboard menu selections open the picker. Explicit ':' commands keep their
/// original syntax and do not create hidden modal state.
fn selected_hand(app: &App, command: &str) -> Option<usize> {
    let mut args = command.split_whitespace();
    if args.next()? != "play" { return None; }
    let index = args.next()?.parse::<usize>().ok()?;
    app.game.as_ref()?.secondary_choices(index).ok()??;
    Some(index)
}

fn secondary_menu(app: &App, hand_number: usize, target: usize) -> Vec<(String, String)> {
    let mut menu = Vec::new();
    if let Some(candidates) = app.game.as_ref()
        .and_then(|g| g.secondary_choices(hand_number).ok().flatten()) {
        for (number, card) in &candidates {
            menu.push((format!("牌堆第{number}张：{}", card_label(card)),
                format!("play {hand_number} {target} {number}")));
        }
        if !candidates.is_empty() {
            menu.push(("自动选取第一张合法牌".into(),
                format!("play {hand_number} {target}")));
        } else {
            menu.push(("牌堆里暂无符合条件的牌".into(), "@cancel".into()));
        }
    }
    menu.push(("取消选牌（不打出、不耗军令）".into(), "@cancel".into()));
    menu
}

fn combat_card_label(card:&Card,energy:i32)->String {
    let Some(spec)=card_spec(&card.id) else {return card_label(card)};
    let cost=if spec.cost==-1 {"X".to_string()}
        else if card.enchantment.as_deref()==Some("迅捷") {(spec.cost-1).max(0).to_string()}
        else {spec.cost.to_string()};
    let unavailable=cost.parse::<i32>().is_ok_and(|value|value>energy);
    format!("{}[{}] {}{} · {}",
        if unavailable {"× "} else {""},cost,card.name(),
        if card.upgraded {" ↑"} else {""},spec.description)
}
/// Legacy cell-width regression helper. Production clipping is now done by HUD.
#[cfg(test)]
fn fitting_label(label: &str, available: usize) -> String {
    if UnicodeWidthStr::width(label) <= available { return label.to_owned(); }
    let mut out = String::new();
    let mut width = 0;
    for ch in label.chars() {
        let cells = UnicodeWidthChar::width(ch).unwrap_or(0);
        if width + cells > available.saturating_sub(1) { break; }
        out.push(ch);
        width += cells;
    }
    out.push('…');
    out
}
fn terminal_size()->(usize,usize) {
    RawTerminal::stty(&["size"]).ok()
        .and_then(|out|String::from_utf8(out.stdout).ok())
        .and_then(|raw|{
            let mut cols=raw.split_whitespace();
            Some((cols.next()?.parse::<usize>().ok()?,cols.next()?.parse::<usize>().ok()?))
        }).map_or((24,80),|(rows,width)|(rows.max(16),width.max(28)))
}
enum EscapeKey {
    Bare,
    Up,
    Down,
    Other,
}

fn read_escape_key() -> io::Result<EscapeKey> {
    let _ = RawTerminal::stty(&["-icanon", "-echo", "min", "0", "time", "1"]);
    let mut second = [0_u8; 1];
    let n2 = io::stdin().read(&mut second)?;
    let key = if n2 == 0 {
        EscapeKey::Bare
    } else if second[0] == b'[' {
        let mut third = [0_u8; 1];
        let n3 = io::stdin().read(&mut third)?;
        if n3 == 0 {
            EscapeKey::Other
        } else {
            match third[0] {
                b'A' => EscapeKey::Up,
                b'B' => EscapeKey::Down,
                _ => EscapeKey::Other,
            }
        }
    } else {
        EscapeKey::Other
    };
    let _ = RawTerminal::stty(&["-icanon", "-echo", "min", "1", "time", "0"]);
    Ok(key)
}

fn read_byte()->io::Result<u8> {
    let mut byte=[0_u8;1];
    io::stdin().read_exact(&mut byte)?;
    Ok(byte[0])
}
fn typed_command()->io::Result<String> {
    print!("\r\n: ");
    io::stdout().flush()?;
    let mut value=String::new();
    let mut pending_utf8=Vec::new();
    loop {
        match read_byte()? {
            b'\r'|b'\n'=>{println!();return Ok(value);}
            27=>{println!();return Ok(String::new());}
            8|127=>{
                if !pending_utf8.is_empty() { pending_utf8.clear(); }
                else if let Some(ch)=value.pop() {
                    for _ in 0..UnicodeWidthChar::width(ch).unwrap_or(1).max(1) {
                        print!("\x08 \x08");
                    }
                }
            }
            byte if (byte.is_ascii_graphic()||byte==b' ') && value.len()<300 =>{
                pending_utf8.clear();
                value.push(char::from(byte));
                print!("{}",char::from(byte));
            }
            byte if byte >= 0x80 && value.len()<300 => {
                pending_utf8.push(byte);
                match std::str::from_utf8(&pending_utf8) {
                    Ok(utf8) => {
                        let complete=utf8.to_owned();
                        pending_utf8.clear();
                        value.push_str(&complete);
                        print!("{complete}");
                    }
                    Err(err) if err.error_len().is_some() || pending_utf8.len()>=4 => pending_utf8.clear(),
                    Err(_) => {}
                }
            }
            _=>{}
        }
        io::stdout().flush()?;
    }
}
pub(super) fn run(app:&mut App)->Result<(),String> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err("交互式TUI需要真实终端；管道脚本请使用 --plain".into());
    }
    let _raw=RawTerminal::new().map_err(|e|format!("无法启用键盘操作: {e}"))?;
    let mut cursor=0usize;
    let mut target=1usize;
    let mut selecting_card: Option<usize> = None;
    let mut selecting_campaign: Option<String> = None;
    let mut report: Option<String> = None;
    let mut report_offset = 0usize;
    let mut details = false;
    loop {
        if let Some(content) = report.as_deref() {
            let (rows, columns) = terminal_size();
            let lines = hud::report_lines(content, columns);
            let page = hud::report_page_size(rows);
            let last = lines.len().saturating_sub(page);
            report_offset = report_offset.min(last);
            print!("\x1b[2J\x1b[H{}{}\x1b[0m", app.theme.style(),
                hud::render_report(app, columns, rows, &lines, report_offset));
            io::stdout().flush().map_err(|e| e.to_string())?;
            match read_byte().map_err(|e| e.to_string())? {
                b'q' | b'\r' | b'\n' => { report = None; report_offset = 0; }
                b'j' => report_offset = report_offset.saturating_add(1).min(last),
                b'k' => report_offset = report_offset.saturating_sub(1),
                b'f' | b' ' => report_offset = report_offset.saturating_add(page).min(last),
                b'b' => report_offset = report_offset.saturating_sub(page),
                27 => match read_escape_key().map_err(|e| e.to_string())? {
                    EscapeKey::Bare => { report = None; report_offset = 0; }
                    EscapeKey::Up => report_offset = report_offset.saturating_sub(1),
                    EscapeKey::Down => report_offset = report_offset.saturating_add(1).min(last),
                    EscapeKey::Other => {}
                },
                _ => {}
            }
            continue;
        }
        target = live_target(app.game.as_ref(), target);
        let options = if let Some(hero) = selecting_campaign.as_deref() {
            campaign_tier_choices(hero)
        } else if let Some(index) = selecting_card {
            secondary_menu(app,index,target)
        } else {
            choices(app,target)
        };
        if options.is_empty() {cursor=0;}
        else {cursor=cursor.min(options.len()-1);}
        let (rows,columns)=terminal_size();
        print!("\x1b[2J\x1b[H{}{}\x1b[0m",app.theme.style(),
            hud::render_mode(app,columns,rows,target,&options,cursor,details));
        io::stdout().flush().map_err(|e|e.to_string())?;
        let key=read_byte().map_err(|e|e.to_string())?;
        let decision=match key {
            b'j'=>{cursor=cursor.saturating_add(1).min(options.len().saturating_sub(1));None}
            b'k'=>{cursor=cursor.saturating_sub(1);None}
            b'v'=>{details=!details;None}
            b'\r'|b'\n'=>options.get(cursor).map(|(_,cmd)|cmd.clone()),
            b'1'..=b'9'=>options.get(usize::from(key-b'1')).map(|(_,cmd)|cmd.clone()),
            b't'=>{
                if let Some(battle)=app.game.as_ref().and_then(|g|g.battle.as_ref()) {
                    let living=battle.foes.iter().enumerate().filter(|(_,f)|f.hp>0)
                        .map(|(i,_)|i+1).collect::<Vec<_>>();
                    let position=living.iter().position(|id|*id==target).unwrap_or(0);
                    target=living.get((position+1)%living.len().max(1)).copied().unwrap_or(1);
                }
                None
            }
            b'?'=>Some("help".into()),
            b':' => {
                let command=typed_command().map_err(|e|e.to_string())?;
                if command.is_empty(){None}else{Some(command)}
            }
            27=>{
                match read_escape_key().map_err(|e| e.to_string())? {
                    EscapeKey::Up => cursor = cursor.saturating_sub(1),
                    EscapeKey::Down => cursor = cursor.saturating_add(1).min(options.len().saturating_sub(1)),
                    EscapeKey::Bare => {
                        selecting_card = None;
                        selecting_campaign = None;
                    }
                    EscapeKey::Other => {}
                }
                None
            }
            // Route the shortcut through the same checked save as :quit.
            // On I/O failure, keep the TUI open with a visible error.
            b'q'=>{if !app.command("quit") {return Ok(());} None}
            _=>None,
        };
        if let Some(command)=decision {
            if command == "@siege-unavailable" {
                if let Some(siege) = app.game.as_ref().and_then(|game| game.battle.as_ref())
                    .and_then(|battle| battle.siege_status())
                {
                    app.message = format!("军令不足：破门需{}点军令。", siege.cost);
                }
                continue;
            }
            if command == "@cancel" {
                selecting_card = None;
                selecting_campaign = None;
                cursor = 0;
                continue;
            }
            if let Some(hero) = command.strip_prefix("@campaign ")
                && Hero::parse(hero).is_some()
            {
                selecting_campaign = Some(hero.to_owned());
                selecting_card = None;
                cursor = 0;
                continue;
            }
            if selecting_campaign.is_none() && selecting_card.is_none()
                && let Some(index) = selected_hand(app,&command) {
                selecting_card = Some(index);
                cursor = 0;
                continue;
            }
            if !app.command(&command) {return Ok(());}
            // A verified archive or full map can span many screens. Keep its
            // already-computed output, rather than replaying on each scroll.
            if matches!(command.as_str(), "history-audit" | "map")
                && !app.message.starts_with("错误：")
            {
                report = Some(std::mem::take(&mut app.message));
                report_offset = 0;
            }
            selecting_card = None;
            selecting_campaign = None;
            // Menu choices depend on the committed stage; avoid retaining stale selection.
            cursor=0;
            if !matches!(app.game.as_ref().map(|g|g.stage),Some(Stage::Combat)) {target=1;}
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Profile,Theme};
    use three_kingdoms_spire_reborn::{Game,content::Hero};
    fn app(game:Option<Game>)->App {
        App{game,profile:Profile::new(),theme:Theme::Dark,
            dir:std::path::PathBuf::new(),use_ansi:false,message:String::new()}
    }
    #[test]
    fn market_keyboard_menu_identifies_permanent_card_acquisition() {
        let mut game = Game::new(Hero::GuanYu, 93403);
        game.stage = Stage::Market;
        game.market = vec![Card::new("huogong")];
        let choices = choices(&app(Some(game)), 1);
        assert!(choices.iter().any(|(label, command)|
            label.contains("购入牌组") && label.contains("火攻")
                && command == "choose 1"));
    }
    #[test]
    fn secondary_keyboard_menu_uses_top_first_numbers_and_can_cancel_without_mutation() {
        let mut game = Game::new(Hero::ZhugeLiang, 983);
        game.apply(three_kingdoms_spire_reborn::Action::Choose { index: 1 }).unwrap();
        {
            let battle = game.battle.as_mut().unwrap();
            battle.hand = vec![Card::new("xingpan_tutor")];
            battle.draw = vec![Card::new("defend"), Card::new("strike"), Card::new("qinglong")];
        }
        let before = game.to_json().unwrap();
        let app = app(Some(game));
        let command = "play 1 2";
        assert_eq!(selected_hand(&app,command), Some(1));
        let menu = secondary_menu(&app,1,2);
        assert_eq!(menu[0].1, "play 1 2 1");
        assert_eq!(menu[1].1, "play 1 2 2");
        assert!(menu.iter().all(|(_,command)|command != "play 1 2 3"));
        assert!(menu.iter().any(|(_,command)|command == "@cancel"));
        assert!(menu.iter().any(|(_,command)|command == "play 1 2"));
        assert_eq!(app.game.as_ref().unwrap().to_json().unwrap(),before);
    }

    #[test]
    fn keyboard_menu_is_stage_aware_and_targeted() {
        let no_game=app(None);
        assert_eq!(choices(&no_game,1).len(),5);
        let mut game=Game::new(Hero::SunShangxiang,814);
        let menu=choices(&app(Some(game.clone())),1);
        assert_eq!(menu.len(),game.route.len());
        assert!(menu[0].1.starts_with("choose "));
        game.apply(three_kingdoms_spire_reborn::Action::Choose{index:1}).unwrap();
        let battle=choices(&app(Some(game)),2);
        assert!(battle.iter().any(|(_,cmd)|cmd=="end"));
        assert!(battle.iter().any(|(_,cmd)|cmd=="events"));
        assert!(battle.iter().any(|(_,cmd)|cmd=="play 1 2"));
    }
}

#[cfg(test)]
mod p1_accessibility_tests {
    use super::*;
    use crate::{Profile, Theme};
    use three_kingdoms_spire_reborn::{Action, Game, RunMode, content::Hero};

    #[test]
    fn potion_menu_exposes_single_target_and_all_foe_scope() {
        let mut game = Game::new(Hero::GuanYu, 8184);
        game.apply(Action::Choose { index: 1 }).unwrap();
        game.potion_bag = vec!["poison".into(), "weak".into()];
        game.potions = 2;
        let menu = choices(&App { game: Some(game), profile: Profile::new(),
            theme: Theme::Dark, dir: std::path::PathBuf::new(),
            use_ansi: false, message: String::new() }, 2);
        assert!(menu.iter().any(|(label, command)|
            label.contains("→目标2") && command == "use 1 2"));
        assert!(menu.iter().any(|(label, command)|
            label.contains("→敌方全体") && command == "use 2 2"));
    }
    #[test]
    fn narrow_tty_clips_cjk_without_splitting_codepoints() {
        let label = "大战·孙尚香出征";
        let short = fitting_label(label, 8);
        assert!(UnicodeWidthStr::width(short.as_str()) <= 8);
        assert!(short.ends_with('…'));
        assert_eq!(fitting_label(label, 80), label);
    }

    #[test]
    fn disabled_camp_rest_is_not_selectable_by_keyboard() {
        let mut game = Game::new_with_mode(Hero::GuanYu, 77, 0, RunMode::Custom);
        game.apply(Action::SetModifier { id: "no_rest".into(), enabled: true }).unwrap();
        game.stage = Stage::Camp;
        let app = App {
            game: Some(game),
            profile: crate::Profile::new(),
            theme: crate::Theme::Dark,
            dir: std::path::PathBuf::new(),
            use_ansi: false,
            message: String::new(),
        };
        let options = choices(&app, 1);
        assert!(!options.iter().any(|(_, action)|action == "choose 1"));
        assert!(options.iter().any(|(_, action)|action == "choose 2"));
    }
}


#[cfg(test)]
mod expanded_keyboard_regressions {
    use super::*;
    use crate::{Profile, Theme};
    use three_kingdoms_spire_reborn::{Action, Game, Node, map};

    fn app(game: Option<Game>) -> App {
        App { game, profile: Profile::new(), theme: Theme::Dark,
            dir: std::path::PathBuf::new(), use_ansi: false, message: String::new() }
    }

    #[test]
    fn all_five_new_run_choices_open_exactly_three_new_difficulties() {
        let heroes = choices(&app(None), 1);
        assert_eq!(heroes.len(), 5);
        for (_, command) in heroes {
            let hero = command.strip_prefix("@campaign ").unwrap();
            let tiers = campaign_tier_choices(hero);
            assert_eq!(tiers.len(), 4);
            for (index, difficulty) in Difficulty::ALL.into_iter().enumerate() {
                assert_eq!(tiers[index].1, format!("campaign {hero} auto {}", difficulty.id()));
                assert!(tiers[index].0.contains(difficulty.name()));
            }
            assert_eq!(tiers[3].1, "@cancel");
        }
    }

    #[test]
    fn keyboard_siege_assault_is_a_real_legal_player_action() {
        // Deliberate fourth-floor checkpoint; not a natural-route claim.
        let mut game = Game::new_with_campaign_difficulty(
            Hero::GuanYu, 7, Difficulty::Warlords, "keyboard-siege".into(),
        );
        game.floor = 3;
        game.act_map = Some(map::ActMap::generate_expanded(|_| 0, 0));
        game.route = vec![Node::Battle];
        game.route_lanes = vec![0];
        game.apply(Action::Choose { index: 1 }).unwrap();
        let menu = choices(&app(Some(game.clone())), 1);
        assert!(menu.iter().any(|(_, command)| command == "assault"));
        let before = game.battle.as_ref().unwrap().siege_gate_hp.unwrap();
        let mut restored = Game::from_json(&game.to_json().unwrap()).unwrap();
        game.apply(Action::AssaultGate).unwrap();
        restored.apply(Action::AssaultGate).unwrap();
        assert!(game.battle.as_ref().unwrap().siege_gate_hp.unwrap() < before);
        assert_eq!(game.to_json().unwrap(), restored.to_json().unwrap());
        let menu_after = choices(&app(Some(game.clone())), 1);
        assert!(!menu_after.iter().any(|(_, command)| command == "assault"));
        let breached_menu_index = menu.iter().position(|(_, command)| command == "assault");
        let disabled = menu_after.iter().position(|(label, command)|
            label.starts_with("× 攻城破门") && command == "@siege-unavailable");
        assert_eq!(disabled, breached_menu_index);
        let before_disabled = game.to_json().unwrap();
        assert!(game.apply(Action::AssaultGate).is_err());
        assert_eq!(game.to_json().unwrap(), before_disabled);
        game.apply(Action::EndTurn).unwrap();
        assert!(choices(&app(Some(game)), 1).iter().any(|(_, command)| command == "assault"));
    }

    #[test]
    fn keyboard_discard_consumes_a_real_token_and_hides_exhausted_action() {
        let mut game = Game::new_with_campaign_difficulty(
            Hero::SunShangxiang, 814, Difficulty::Warlords, "keyboard-discard".into(),
        );
        game.apply(Action::Choose { index: 1 }).unwrap();
        // Controlled token boundary: the action itself is authoritative.
        let b = game.battle.as_mut().unwrap();
        b.discard_tokens = 1;
        assert!(!b.hand.is_empty());
        assert!(choices(&app(Some(game.clone())), 1).iter()
            .any(|(_, command)| command == "discard 1"));
        let mut restored = Game::from_json(&game.to_json().unwrap()).unwrap();
        game.apply(Action::Discard { index: 1 }).unwrap();
        restored.apply(Action::Discard { index: 1 }).unwrap();
        assert_eq!(game.to_json().unwrap(), restored.to_json().unwrap());
        assert_eq!(game.battle.as_ref().unwrap().discard_tokens, 0);
        assert!(!choices(&app(Some(game)), 1).iter()
            .any(|(_, command)| command.starts_with("discard ")));
    }

    #[test]
    fn dead_target_is_automatically_replaced_without_mutating_game() {
        let mut game = Game::new(Hero::GuanYu, 7);
        game.apply(Action::Choose { index: 1 }).unwrap();
        let battle = game.battle.as_mut().unwrap();
        if battle.foes.len() == 1 { battle.foes.push(battle.foes[0].clone()); }
        battle.foes[0].hp = 0;
        let before = game.to_json().unwrap();
        assert_eq!(live_target(Some(&game), 1), 2);
        assert_eq!(live_target(Some(&game), 2), 2);
        assert_eq!(game.to_json().unwrap(), before);
    }

    #[test]
    fn story_keyboard_menu_uses_real_literary_and_generic_event_choices() {
        let mut literary = Game::new_with_campaign_difficulty(
            Hero::GuanYu, 7, Difficulty::Warlords, "tui-literary".into(),
        );
        literary.stage = Stage::Story;
        literary.lore_current = Some("taoyuan".into());
        let menu = choices(&app(Some(literary)), 1);
        assert!(menu.iter().any(|(label, cmd)| cmd == "choose 1" && label.starts_with("结缘：")), "{menu:?}");
        assert!(menu.iter().any(|(label, cmd)| cmd == "choose 2" && label.starts_with("取利：")), "{menu:?}");
        assert!(menu.iter().any(|(label, cmd)| cmd == "choose 3" && label.contains("不介入")), "{menu:?}");
        assert!(!menu.iter().any(|(label, _)| label.contains("选择奇遇结果")));

        let mut generic = Game::new_with_campaign_difficulty(
            Hero::CaoCao, 7, Difficulty::Warlords, "tui-generic-story".into(),
        );
        generic.stage = Stage::Story;
        generic.lore_current = None;
        generic.event_id = 0;
        let menu = choices(&app(Some(generic)), 1);
        assert!(menu.iter().any(|(label, cmd)| cmd == "choose 1" && label.contains("购粮")), "{menu:?}");
        assert!(!menu.iter().any(|(label, _)| label.contains("选择奇遇结果")));
    }
}
