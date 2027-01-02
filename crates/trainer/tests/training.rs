use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use sf_characters::Input;
use sf_game::Device;
use sf_game::invented::files;
use sf_maps::{Body, Destructible, Part};
use sf_trainer::actions::{Choice, Trigger, Urge};
use sf_trainer::aim::{
    Aims, BULLET, NEAREST_ENEMY, STRAIGHT_DOWN, STRAIGHT_UP, TO_THE_LEFT, TO_THE_RIGHT, aims, guard, living_enemies,
};
use sf_trainer::arena::{Arena, no_aims};
use sf_trainer::bot::Bot;
use sf_trainer::compare::compare;
use sf_trainer::diary::{self, Diary, Fight};
use sf_trainer::eyes::Eyes;
use sf_trainer::foresight::Foresight;
use sf_trainer::head::Fighter;
use sf_trainer::instinct::{Drive, RIGHT};
use sf_trainer::outcome::fighter_in;
use sf_trainer::settings::{LeagueSettings, LearningSettings, MatchSettings, Settings};
use sf_trainer::sight::FEATURES;
use sf_trainer::starts::Starts;
use sf_trainer::training::Training;
use sf_trainer::view::{barrel_of_the_gun, hip, tip_of_the_gun};
use sf_trainer::weapons::{kicks, swings_carry};
use sf_world::GameFiles;

fn ways_in_a_second(devices: Option<[Device; 2]>, frames_a_second: f32) -> [f32; 2] {
    let starts = Starts::new(&Arc::new(files()), &[(2, 1)], 1, &mut fastrand::Rng::with_seed(3)).expect("starts");
    let mut game = starts.choose(2, &mut fastrand::Rng::with_seed(3)).expect("a fight");
    if let Some(devices) = devices {
        for (player, device) in game.controller_handler.players.iter_mut().zip(devices) {
            player.device = device;
        }
    }
    let before = [0, 1].map(|seat| hip(&game, seat).0);
    let mut arena = Arena::around(game, &Settings::default(), Eyes::default(), frames_a_second, 5);
    let runs = [Choice([1, 0, 0, 0, 0, 0, 0, 0]), Choice::default()];
    let decisions = frames_a_second.min(30.0) as usize;
    for _ in 0..decisions {
        arena.step(&runs, &no_aims(2));
    }
    [0, 1].map(|seat| (hip(&arena.game, seat).0 - before[seat]).magnitude())
}

#[test]
fn whoever_thinks_ahead_moves_its_own_fighter_whatever_it_holds_in_its_hands() {
    let usual = ways_in_a_second(None, 60.0);
    assert!(usual[0] > usual[1] + 2.0, "only the first one runs: {usual:?}");
    let as_in_the_window = [Device::Gamepad(usize::MAX - 1), Device::Keyboard];
    assert_eq!(ways_in_a_second(Some(as_in_the_window), 60.0).map(f32::to_bits), usual.map(f32::to_bits));
}

fn height_of_a_jump([punches, blocks]: [u8; 2], frames_a_second: f32) -> f32 {
    let starts = Starts::new(&Arc::new(files()), &[(2, 1)], 1, &mut fastrand::Rng::with_seed(3)).expect("starts");
    let game = starts.choose(2, &mut fastrand::Rng::with_seed(3)).expect("a fight");
    let mut arena = Arena::around(game, &Settings::default(), Eyes::default(), frames_a_second, 5);
    for _ in 0..30 {
        arena.step(&[Choice::default(); 2], &no_aims(2));
    }
    let (from, mut highest) = (hip(&arena.game, 0).0.y, 0.0_f32);
    for turn in 0..24 {
        let first = u8::from(turn == 0);
        let choices = [Choice([0, 0, first, punches, 0, blocks, STRAIGHT_UP as u8, 0]), Choice::default()];
        let sight = [0, 1].map(|seat| aims(&arena.game, seat));
        arena.step(&choices, &sight);
        highest = highest.max(hip(&arena.game, 0).0.y - from);
    }
    highest
}

#[test]
fn punches_upward_lift_a_jump_and_a_block_with_them_lifts_it_most_at_every_frame_rate() {
    for frames_a_second in [30.0, 60.0, 290.0] {
        let heights = [[0, 0], [1, 0], [1, 1]].map(|buttons| height_of_a_jump(buttons, frames_a_second));
        let [plain, lifted, highest] = heights;
        assert!(lifted > 1.3 * plain && highest > 1.02 * lifted, "{heights:?} at {frames_a_second}");
    }
}

#[test]
fn a_second_is_as_long_at_every_frame_rate() {
    let usual = ways_in_a_second(None, 60.0)[0];
    for frames_a_second in [20.0, 47.0, 97.0, 165.0, 240.0, 1000.0] {
        let way = ways_in_a_second(None, frames_a_second)[0];
        assert!((way - usual).abs() < 0.2 * usual, "{way} at {frames_a_second} and {usual} at 60");
    }
}

#[test]
fn a_fight_written_down_is_read_as_it_was() {
    let folder = Folder::new("diary");
    let starts = Starts::new(&Arc::new(files()), &[(2, 1)], 1, &mut fastrand::Rng::with_seed(3)).expect("starts");
    let mut game = starts.choose(2, &mut fastrand::Rng::with_seed(3)).expect("a fight");
    let mut diary = Diary::of(1);
    game.controller_handler.players[1].input = Input { movement: [1.0, 0.0], block_held: true, ..Input::default() };
    let arena = Arena::around(game.clone(), &Settings::default(), Eyes::default(), 60.0, 5);
    for _ in 0..2 {
        diary.turn_the_page(&arena);
        diary.note_the_buttons(&game);
    }
    let path = folder.0.join("one.fight");
    let fight = Fight { generation: 7, thinks: true, has_the_bot_won: Some(false), scene: None, frames_a_second: 97.0 };
    diary.save(&path, fight.clone()).expect("saved");
    let (read, pages) = diary::read(&path).expect("read");
    let mut features = vec![0.0; FEATURES];
    arena.look(1, &mut features);
    assert_eq!((read, pages.len(), &pages[1].features), (fight, 2, &features));
    assert_eq!((pages[1].acts[0], &pages[1].acts[4..]), (1.0, &[0.0, 0.0, 0.0, 0.0, 1.0][..]));
}

fn a_fight_with_a_gun_in_the_hand_of(armed: usize, players: usize) -> Arena {
    a_fight_with_a_weapon_in_the_hand_of(armed, players, true)
}

fn a_fight_with_a_weapon_in_the_hand_of(armed: usize, players: usize, is_a_gun: bool) -> Arena {
    const AS_MANY_SWINGS_AS_A_SWORD: i64 = 25;
    let starts = Starts::new(&Arc::new(files()), &[(players, 1)], 1, &mut fastrand::Rng::with_seed(3)).expect("starts");
    let mut game = starts.choose(players, &mut fastrand::Rng::with_seed(3)).expect("a fight");
    let armory = Arc::make_mut(&mut game.brawl.anatomy.armory);
    let weapon = armory.iter().position(|own| own.settings.is_gun == is_a_gun).expect("a weapon");
    if !is_a_gun {
        armory[weapon].settings.start_bullets = AS_MANY_SWINGS_AS_A_SWORD;
    }
    let fighter = game.controller_handler.players[armed].fighter;
    game.hand_over(fighter, weapon);
    let mut arena = Arena::around(game, &Settings::default(), Eyes::default(), 60.0, 5);
    for _ in 0..20 {
        arena.step(&vec![Choice::default(); players], &no_aims(players));
    }
    arena
}

#[test]
fn bare_hands_are_a_guard_against_whoever_has_a_gun_also_when_another_is_closer() {
    const ME_FAR_FROM_BOTH: usize = 1;
    let mut targets = vec![];
    for armed in [0, 2] {
        let arena = a_fight_with_a_gun_in_the_hand_of(armed, 3);
        let mut enemies = living_enemies(&arena.game, ME_FAR_FROM_BOTH).into_iter();
        let target = enemies.position(|enemy| enemy == armed).map(|place| place as u8);
        let urge = arena.urge(ME_FAR_FROM_BOTH);
        assert_eq!(urge.guards_against, target, "player {armed} has the gun");
        let Choice(acts) = urge.within_the_rules(Choice([1, 0, 0, 1, 0, 0, 5, 0]));
        assert_eq!((acts[5], Some(acts[6])), (1, target), "no idea drops the guard");
        assert_eq!(arena.urge(armed).guards_against, None, "a hand with a gun cannot block");
        targets.extend(target);
    }
    targets.sort_unstable();
    assert_eq!(targets, [0, 1], "the nearest one and the other");
}

fn distance_after_a_second_of(drive: Drive) -> f32 {
    let starts = Starts::new(&Arc::new(files()), &[(2, 1)], 1, &mut fastrand::Rng::with_seed(3)).expect("starts");
    let game = starts.choose(2, &mut fastrand::Rng::with_seed(3)).expect("a fight");
    let mut arena = Arena::around(game, &Settings::default(), Eyes::default(), 60.0, 5);
    for _ in 0..30 {
        let choices = [arena.driven(drive, 0), Choice::default()];
        let sight = [0, 1].map(|seat| aims(&arena.game, seat));
        arena.step(&choices, &sight);
    }
    (hip(&arena.game, 0).0 - hip(&arena.game, 1).0).magnitude()
}

#[test]
fn a_fight_that_is_passed_through_goes_on_like_one_that_was_played() {
    let mut played = a_fight_with_a_gun_in_the_hand_of(0, 2);
    let mut passed = played.clone();
    let (choices, sight) = ([Choice([1, 0, 1, 0, 0, 0, 0, 0]), Choice([2, 0, 0, 1, 0, 0, 0, 0])], no_aims(2));
    played.step(&choices, &sight);
    assert!(passed.pass(&choices, &sight, passed.seconds_per_decision(), true));
    passed.note(&choices);
    for _ in 0..3 {
        played.step(&choices, &sight);
        passed.step(&choices, &sight);
        assert_eq!(played.frames, passed.frames, "the next decision is as long as every other");
        assert_eq!(hip(&played.game, 0), hip(&passed.game, 0));
    }
}

#[test]
fn a_plan_leads_to_the_enemy_or_away_from_it() {
    let (near, far) =
        (distance_after_a_second_of(Drive::ToTheEnemy), distance_after_a_second_of(Drive::AwayFromTheEnemy));
    assert!(near + 3.0 < far, "{near} after going there, {far} after running away");
}

#[test]
fn a_gun_that_kicks_carries_its_owner_up_and_away_and_others_do_not() {
    let mut arena = a_fight_with_a_gun_in_the_hand_of(0, 2);
    let plans = [Drive::UpOnTheRecoil, Drive::AwayOnTheRecoil, Drive::ToTheEnemyOnTheRecoil];
    let aims_at = |arena: &Arena, plan: Drive| usize::from(arena.driven(plan, 0).0[6]);
    let usual = plans.map(|plan| aims_at(&arena, plan));
    let gun = fighter_in(&arena.game, 0).held.as_ref().expect("a gun").weapon;
    Arc::make_mut(&mut arena.game.brawl.anatomy.armory)[gun].settings.torso_recoil = 80.0;
    assert!(kicks(&arena.game, 0) && !kicks(&arena.game, 1));
    let is_on_the_left = hip(&arena.game, 1).0.z > hip(&arena.game, 0).0.z;
    let (at_it, away) = if is_on_the_left { (TO_THE_LEFT, TO_THE_RIGHT) } else { (TO_THE_RIGHT, TO_THE_LEFT) };
    assert_eq!(plans.map(|plan| aims_at(&arena, plan)), [STRAIGHT_DOWN, at_it, away]);
    assert_ne!(usual, [STRAIGHT_DOWN, at_it, away]);
    let urge = Urge { trigger: Trigger::Rests, ..Urge::default() };
    let shoots = Choice([0, 0, 0, 1, 0, 0, STRAIGHT_DOWN as u8, 0]);
    assert_eq!(urge.as_planned(Drive::UpOnTheRecoil, shoots).0[3], 1, "the shot is there to move");
    assert_eq!(urge.as_planned(Drive::ToTheEnemy, shoots).0[3], 0, "the shot would meet nobody");
}

#[test]
fn whoever_goes_up_punches_and_blocks_with_the_jump_and_swings_with_a_blade() {
    let [jumps, punches, blocks, aims_at] = [2, 3, 5, 6];
    let blade = a_fight_with_a_weapon_in_the_hand_of(0, 2, false);
    let [armed, bare] = [0, 1].map(|seat| blade.driven(Drive::Upward, seat).0);
    assert_eq!([bare[jumps], bare[punches], bare[blocks], bare[aims_at]], [1, 1, 1, STRAIGHT_UP as u8]);
    assert!(swings_carry(&blade.game, 0) && !swings_carry(&blade.game, 1));
    assert_eq!([armed[punches], armed[blocks], armed[aims_at]], [1, 0, STRAIGHT_UP as u8]);
    assert!(!swings_carry(&a_fight_with_a_gun_in_the_hand_of(0, 2).game, 0));
}

#[test]
fn a_punch_that_gets_ready_within_a_decision_does_not_wait_for_the_next() {
    let starts = Starts::new(&Arc::new(files()), &[(2, 1)], 1, &mut fastrand::Rng::with_seed(3)).expect("starts");
    let game = starts.choose(2, &mut fastrand::Rng::with_seed(3)).expect("a fight");
    let mut arena = Arena::around(game, &Settings::default(), Eyes::default(), 290.0, 5);
    arena.step(&[Choice::default(); 2], &no_aims(2));
    let fighter = arena.game.controller_handler.players[0].fighter;
    for (counter, punches) in [(0.25, 0), (0.28, 1)] {
        arena.game.brawl.fighters[fighter].fighting.counter = counter;
        let choice = arena.driven(Drive::AwayFromTheEnemy, 0);
        assert_eq!(choice.0[3], punches, "{counter} seconds after the last one");
        let sight = [0, 1].map(|seat| aims(&arena.game, seat));
        let mut after = arena.clone();
        after.step(&[choice, Choice::default()], &sight);
        let has_punched = fighter_in(&after.game, 0).fighting.counter < counter;
        assert_eq!(has_punched, punches == 1, "the button is still pressed when the punch is ready");
    }
}

#[test]
fn who_can_punch_and_who_cannot_decides_between_a_block_an_attack_and_a_retreat() {
    let starts = Starts::new(&Arc::new(files()), &[(2, 1)], 1, &mut fastrand::Rng::with_seed(3)).expect("starts");
    let game = starts.choose(2, &mut fastrand::Rng::with_seed(3)).expect("a fight");
    let mut arena = Arena::around(game, &Settings::default(), Eyes::default(), 60.0, 5);
    for _ in 0..60 {
        arena.step(
            &[arena.driven(Drive::ToTheEnemy, 0), Choice::default()],
            &[0, 1].map(|seat| aims(&arena.game, seat)),
        );
        if (hip(&arena.game, 0).0 - hip(&arena.game, 1).0).magnitude() < 2.0 {
            break;
        }
    }
    let [me, other] = [0, 1].map(|seat| arena.game.controller_handler.players[seat].fighter);
    let fighters = &mut arena.game.brawl.fighters;
    (fighters[me].fighting.since_punch, fighters[other].fighting.since_punch) = (1.0, 0.05);
    let mut blocks_and_punches = |mine: f32, theirs: f32| {
        let fighters = &mut arena.game.brawl.fighters;
        (fighters[me].fighting.counter, fighters[other].fighting.counter) = (mine, theirs);
        let Choice(acts) = arena.driven(Drive::WhatHelpsMost, 0);
        let goes_away = (hip(&arena.game, 1).0.z > hip(&arena.game, 0).0.z) == (acts[0] == RIGHT);
        (acts[5], acts[3], goes_away && acts[0] != 0)
    };
    assert_eq!(
        blocks_and_punches(1.0, 0.05),
        (1, 1, false),
        "a block for the punch that comes, and one from behind it"
    );
    assert_eq!(blocks_and_punches(1.0, -1.0), (0, 1, false), "nothing comes from who was just turned back");
    let (_, punches, goes_away) = blocks_and_punches(-1.0, 1.0);
    assert!(punches == 0 && goes_away, "whoever was turned back gets out of reach");
}

#[test]
fn somebody_who_goes_on_runs_and_blocks_as_before_and_shoots_but_neither_jumps_nor_punches_again() {
    let mut arena = a_fight_with_a_gun_in_the_hand_of(1, 2);
    let acts = [Choice([1, 0, 1, 1, 0, 0, 5, 0]), Choice([2, 0, 1, 1, 0, 0, 0, 0])];
    arena.step(&acts, &[0, 1].map(|seat| aims(&arena.game, seat)));
    let seconds = arena.seconds_per_decision();
    let [bare, armed] = [0, 1].map(|seat| Choice::of_somebody_who_goes_on(&arena.game, seat, seconds).0);
    assert_eq!(Choice::seen(&arena.game, 0, seconds, true).0[2..4], [1, 1]);
    assert_eq!(bare[..4], [1, 0, 0, 0]);
    assert_eq!(armed[..4], [2, 0, 0, 1]);
}

fn throws_that_can_hurt(frames_a_second: f32, has_reflexes: bool) -> usize {
    let can_hurt = |decisions_before: &usize| {
        let game = a_fight_with_a_gun_in_the_hand_of(0, 2).game;
        let mut arena = Arena::around(game, &Settings::default(), Eyes::default(), frames_a_second, 5);
        for decision in 0..=*decisions_before {
            let throws = Choice([0, 0, 0, 0, u8::from(decision == *decisions_before), 0, 5, 0]);
            let sight = [0, 1].map(|seat| Aims { has_reflexes, ..aims(&arena.game, seat) });
            arena.step(&[throws, Choice::default()], &sight);
        }
        assert!(fighter_in(&arena.game, 0).held.is_none(), "every throw is over within a decision");
        arena.step(&[Choice::default(); 2], &no_aims(2));
        arena.game.brawl.loose.values().any(|weapon| weapon.pick_up.is_flying())
    };
    (0..12).filter(can_hurt).count()
}

#[test]
fn a_throw_can_hurt_at_every_frame_rate_when_it_waits_for_a_step_of_the_physics() {
    for frames_a_second in [60.0, 144.0, 290.0, 400.0] {
        let in_time = throws_that_can_hurt(frames_a_second, true);
        assert!(in_time >= 11, "{in_time} of 12 at {frames_a_second}, and an arm may be in the way of one");
    }
    let at_once = throws_that_can_hurt(337.0, false);
    assert!(at_once < 4, "{at_once} of 12 without waiting");
}

#[test]
fn a_weapon_is_thrown_also_at_whoever_stands_right_there() {
    for is_a_gun in [true, false] {
        let walks = usize::from(is_a_gun);
        let game = a_fight_with_a_weapon_in_the_hand_of(0, 2, is_a_gun).game;
        let mut arena = Arena::around(game, &Settings::default(), Eyes::default(), 60.0, 5);
        let away = |arena: &Arena| (hip(&arena.game, 0).0 - hip(&arena.game, 1).0).magnitude();
        for _ in 0..90 {
            if away(&arena) < 2.5 {
                break;
            }
            let Choice(acts) = arena.driven(Drive::ToTheEnemy, walks);
            let mut choices = [Choice::default(); 2];
            choices[walks] = Choice([acts[0], 0, acts[2], 0, 0, 0, 0, 0]);
            arena.step(&choices, &no_aims(2));
        }
        let Choice(acts) = arena.driven(Drive::WhatHelpsMost, 0);
        assert!(away(&arena) < 2.5 && acts[4] == 1 && acts[3] == 0, "{acts:?} from {}", away(&arena));
    }
}

#[test]
fn a_bullet_begins_where_the_tip_of_the_gun_was() {
    let mut arena = a_fight_with_a_gun_in_the_hand_of(0, 2);
    let tip = tip_of_the_gun(&arena.game, 0).expect("a gun");
    let sight = [0, 1].map(|seat| aims(&arena.game, seat));
    arena.step(&[Choice([0, 0, 0, 1, 0, 0, 0, 0]), Choice::default()], &sight);
    let bullet = arena.game.brawl.volleys.first().expect("a shot");
    let began = bullet.root.position;
    assert!((began - tip).magnitude() < 0.4, "{began:?}, not {tip:?}");
}

#[test]
fn rivals_hurt_whoever_they_meet_also_those_who_react_late() {
    let files = Arc::new(files());
    for rival in [Fighter::Rivals, Fighter::Gunner] {
        let score = compare(&files, [&rival, &Fighter::Sparring], 24, Some(97.0)).expect("a score");
        assert_eq!(score.wins.iter().sum::<usize>() + score.undecided, 24);
        assert!(score.habits[0].damage_per_fight() > 5.0, "{}", score.habits[0]);
    }
}

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("sf-train-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&path).expect("a folder");
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).expect("the folder goes");
    }
}

fn settings() -> Settings {
    Settings {
        threads: 2,
        matches_per_thread: 2,
        decisions_per_round_of_learning: 40,
        longest_fight_seconds: 1.0,
        hidden: [16, 16],
        hidden_of_the_judge: [16, 16],
        matches: MatchSettings { starts: 4, new_starts_per_round: 1, ..MatchSettings::default() },
        learning: LearningSettings { batch: 64, ..LearningSettings::default() },
        league: LeagueSettings {
            share_against_older_bots: 0.4,
            share_against_the_fixed_opponent: 0.2,
            share_against_rivals: 0.2,
            share_of_rivals_with_a_gun: 1.0,
            keep_a_bot_every: 2,
            most_bots: 2,
        },
        ..Settings::default()
    }
}

#[test]
fn bots_learn_by_fighting_each_other_and_the_same_seed_makes_the_same_bot() {
    let (one, other) = (Folder::new("one"), Folder::new("other"));
    let files = Arc::new(files());
    let mut trainings =
        [&one, &other].map(|folder| Training::start(&files, &folder.0, Some(settings())).expect("a training"));
    let first = trainings[0].learner.brain.clone();
    for _ in 0..3 {
        let [tally, _] = trainings.each_mut().map(|training| training.round().expect("a round").0);
        assert!(tally.fights > 0);
    }
    let [one, other] = &trainings;
    assert_ne!(first.mover, one.learner.brain.mover, "it learned something");
    assert_ne!(first.judge, one.learner.brain.judge, "it learned what a position is worth");
    assert!(one.learner.brain.weights().into_iter().flatten().all(|weight| weight.is_finite()));
    assert_eq!(one.learner, other.learner);
    assert_eq!((one.totals.rounds, one.totals), (3, other.totals));
    assert_eq!(one.league.bots.iter().map(|bot| bot.name).collect::<Vec<_>>(), [0, 2]);
}

#[test]
fn a_training_goes_on_where_it_was_stopped() {
    let folder = Folder::new("stopped");
    let files = Arc::new(files());
    let mut before = Training::start(&files, &folder.0, Some(settings())).expect("a training");
    before.round().expect("a round");
    before.run(&AtomicBool::new(true)).expect("it stops at once and saves");
    assert_eq!(Bot::load(&folder.0.join("newest.bot")).expect("a bot").brain, before.learner.steady);
    let mut after = Training::start(&files, &folder.0, None).expect("the same training");
    assert_eq!((after.settings, after.totals), (settings(), before.totals));
    assert_eq!(after.learner, before.learner);
    after.round().expect("another round");
    assert_eq!(after.totals.rounds, 2);
    let larger = Settings { hidden: [17, 16], ..settings() };
    assert!(Training::start(&files, &folder.0, Some(larger)).is_err(), "a network of another size");
}

#[test]
fn two_bots_are_compared_over_as_many_fights_as_asked() {
    let folder = Folder::new("compared");
    let files = Arc::new(files());
    let training = Training::start(&files, &folder.0, Some(settings())).expect("a training");
    training.save().expect("saved");
    let [newest, first] =
        ["newest.bot", "bots/0000000.bot"].map(|name| Bot::load(&folder.0.join(name)).expect("a bot"));
    let [newest, first] = [newest, first].map(|bot| Fighter::Bot(Arc::new(bot)));
    let score = compare(&files, [&newest, &first], 7, None).expect("a score");
    assert_eq!(score.wins.iter().sum::<usize>() + score.undecided, 7);
    assert_eq!(score.maps.values().map(|map| map.fights).sum::<usize>(), 7);
    assert_eq!(score.maps.values().map(|map| map.won).sum::<usize>(), score.wins[0]);
    assert!(score.worst_maps(3).is_empty(), "seven fights say nothing about a map");
    assert_eq!(compare(&files, [&newest, &first], 7, None), Ok(score), "the same fights again");
}

#[test]
fn the_fighter_written_by_hand_fights_a_bot_and_its_habits_are_counted() {
    let folder = Folder::new("sparring");
    let files = Arc::new(files());
    Training::start(&files, &folder.0, Some(settings())).expect("a training");
    let bot = Fighter::Bot(Arc::new(Bot::load(&folder.0.join("bots/0000000.bot")).expect("a bot")));
    let score = compare(&files, [&Fighter::Sparring, &bot], 6, None).expect("a score");
    assert_eq!(score.wins.iter().sum::<usize>() + score.undecided, 6);
    assert_eq!(score.habits.map(|habits| habits.fights), [6, 6]);
    assert!(score.habits[0].to_string().contains("damage per fight"));
}

#[test]
fn a_bot_that_thinks_ahead_plays_the_same_fight_again_with_one_thread_or_two() {
    let folder = Folder::new("foresight");
    let files = Arc::new(files());
    Training::start(&files, &folder.0, Some(settings())).expect("a training");
    let bot = Arc::new(Bot::load(&folder.0.join("bots/0000000.bot")).expect("a bot"));
    let fight = |threads: usize| {
        let foresight = Foresight {
            ideas: 3,
            forced_ideas: 1,
            plans: 3,
            tries_of_each: 1,
            decisions_ahead: 2,
            threads,
            ..Foresight::default()
        };
        let fighters = [Fighter::ThinkingAhead(Arc::clone(&bot), foresight), Fighter::Bot(Arc::clone(&bot))];
        compare(&files, [&fighters[0], &fighters[1]], 2, None).expect("a score")
    };
    assert_eq!(fight(1), fight(2));
}

fn two_with_bare_hands_side_by_side() -> Arena {
    let starts = Starts::new(&Arc::new(files()), &[(2, 1)], 1, &mut fastrand::Rng::with_seed(3)).expect("starts");
    let game = starts.choose(2, &mut fastrand::Rng::with_seed(3)).expect("a fight");
    let mut arena = Arena::around(game, &Settings::default(), Eyes::default(), 240.0, 5);
    for _ in 0..90 {
        if (hip(&arena.game, 0).0 - hip(&arena.game, 1).0).magnitude() < 1.2 {
            break;
        }
        let sight = [0, 1].map(|seat| aims(&arena.game, seat));
        arena.step(&[arena.driven(Drive::ToTheEnemy, 0), Choice::default()], &sight);
    }
    arena
}

fn degrees_from_the_guard(arena: &Arena, blocks: usize, attacks: usize) -> f32 {
    let [block, aim] = [blocks, attacks].map(|seat| fighter_in(&arena.game, seat).aim.forward);
    (-(block.y * aim.y + block.z * aim.z)).clamp(-1.0, 1.0).acos().to_degrees()
}

#[test]
fn a_block_follows_the_aim_of_a_punch_wherever_it_points_and_a_person_keeps_theirs() {
    let together = two_with_bare_hands_side_by_side();
    let worst = |has_reflexes: bool| {
        let mut arena = together.clone();
        let mut worst = 0.0_f32;
        for target in [STRAIGHT_UP, TO_THE_LEFT, TO_THE_RIGHT] {
            let sight = [0, 1].map(|seat| Aims { has_reflexes: has_reflexes && seat == 1, ..aims(&arena.game, seat) });
            let punches = Choice([0, 0, 0, 1, 0, 0, target as u8, 0]);
            arena.step(&[punches, Choice([0, 0, 0, 0, 0, 1, 0, 11])], &sight);
            worst = worst.max(degrees_from_the_guard(&arena, 1, 0));
        }
        worst
    };
    assert!(worst(true) < 10.0, "{} degrees beside", worst(true));
    assert!(worst(false) > 60.0, "{} degrees beside", worst(false));
}

#[test]
fn a_punch_waits_until_that_of_the_enemy_no_longer_turns_it_back() {
    let mut arena = two_with_bare_hands_side_by_side();
    let away = |arena: &Arena| (hip(&arena.game, 0).0 - hip(&arena.game, 1).0).magnitude();
    (0..10).for_each(|_| drop(arena.step(&[Choice::default(); 2], &no_aims(2))));
    for _ in 0..30 {
        if away(&arena) < 1.5 {
            break;
        }
        let Choice(acts) = arena.driven(Drive::ToTheEnemy, 0);
        arena.step(&[Choice([acts[0], 0, 0, 0, 0, 0, 0, 0]), Choice::default()], &no_aims(2));
    }
    let fighters = [0, 1].map(|seat| arena.game.controller_handler.players[seat].fighter);
    for (fighter, since_punch) in fighters.into_iter().zip([1.0, 0.1]) {
        let fighting = &mut arena.game.brawl.fighters[fighter].fighting;
        (fighting.counter, fighting.since_punch) = (since_punch, since_punch);
    }
    let sight = [0, 1].map(|seat| aims(&arena.game, seat));
    let since = |arena: &Arena| [0, 1].map(|seat| fighter_in(&arena.game, seat).fighting.since_punch);
    let punches = [Choice([0, 0, 0, 1, 0, 0, 0, 0]), Choice::default()];
    while since(&arena)[1] < 0.24 {
        arena.pass(&punches, &sight, 1.0 / 240.0, false);
        assert!(since(&arena)[0] > 1.0, "{:?}, {} away", since(&arena), away(&arena));
    }
    arena.pass(&punches, &sight, 0.1, false);
    assert!(since(&arena)[0] < 0.1, "{:?}", since(&arena));
}

#[test]
fn a_block_waits_rested_for_the_shot_and_turns_it_back() {
    let mut arena = a_fight_with_a_gun_in_the_hand_of(0, 2);
    let guards = Choice([0, 0, 0, 0, 0, 1, NEAREST_ENEMY as u8, 0]);
    let health = |arena: &Arena| fighter_in(&arena.game, 1).health_handler.health;
    let pass = |arena: &mut Arena, shoots: u8, frames: usize| {
        let mut blocked = vec![];
        for _ in 0..frames {
            let sight = [0, 1].map(|seat| aims(&arena.game, seat));
            arena.pass(&[Choice([0, 0, 0, shoots, 0, 0, 0, 0]), guards], &sight, 1.0 / 240.0, false);
            blocked.push(fighter_in(&arena.game, 1).block_handler.is_blocking);
        }
        blocked
    };
    let before = health(&arena);
    assert!(!pass(&mut arena, 0, 60).contains(&true), "nothing is on its way");
    let force = fighter_in(&arena.game, 1).block_handler.block_force;
    assert!(force > 0.99, "a block that waits is a whole one: {force}");
    assert!(pass(&mut arena, 1, 120).contains(&true), "a shot comes");
    assert_eq!(health(&arena).to_bits(), before.to_bits());
}

#[test]
fn the_barrel_reaches_as_far_as_a_shot_would_fly_although_the_line_to_the_enemy_is_free() {
    const FLOOR: f32 = 3.0;
    let where_it_ends = |target: usize| {
        let mut arena = a_fight_with_a_gun_in_the_hand_of(0, 2);
        for _ in 0..20 {
            let sight = [0, 1].map(|seat| aims(&arena.game, seat));
            arena.step(&[Choice([0, 0, 0, 0, 0, 0, target as u8, 0]), Choice::default()], &sight);
        }
        let view = arena.eyes.view().expect("open eyes");
        assert!(view.has_a_line_of_fire[0][1], "nothing stands between the two");
        let [tip, barrel] =
            [tip_of_the_gun(&arena.game, 0), barrel_of_the_gun(&arena.game, 0)].map(|own| own.expect("a gun"));
        tip.y + view.barrel_reaches[0] * barrel.y
    };
    let hangs_down = where_it_ends(NEAREST_ENEMY);
    assert!((hangs_down - FLOOR).abs() < 0.05, "{hangs_down}");
    let with_its_tip_in_the_floor = where_it_ends(STRAIGHT_DOWN);
    assert!(with_its_tip_in_the_floor < FLOOR - 30.0, "{with_its_tip_in_the_floor}");
}

fn files_with_a_crate_between_the_two() -> GameFiles {
    let mut files = files();
    for map in files.pack.maps.iter_mut().filter(|map| map.tree.nodes.len() > 1) {
        let mut crate_that_breaks = map.tree.nodes[1].clone();
        (crate_that_breaks.position, crate_that_breaks.scale) = ([0.0, 3.0, 0.0], [4.0, 6.0, 1.0]);
        crate_that_breaks.parts.extend([
            Part::Body(Body {
                file_order: 0,
                mass: 20.0,
                drag: 0.0,
                angular_drag: 0.0,
                gravity: false,
                kinematic: true,
                is_smoothed: false,
                collides_continuously: false,
                constraints: 0,
            }),
            Part::Destructible(Destructible { threshold: 1e6, ..Destructible::default() }),
        ]);
        map.places_in_file.push(map.places_in_file.len() as u32);
        map.tree.nodes.push(crate_that_breaks);
    }
    files
}

#[test]
fn a_piece_that_breaks_is_shot_at_only_when_nothing_has_happened_for_a_while() {
    for (files, fires_at_once) in [(files(), true), (files_with_a_crate_between_the_two(), false)] {
        let random = &mut fastrand::Rng::with_seed(3);
        let starts = Starts::new(&Arc::new(files), &[(2, 1)], 1, random).expect("starts");
        let mut game = starts.choose(2, random).expect("a fight");
        let gun = game.brawl.anatomy.armory.iter().position(|own| own.settings.is_gun).expect("a gun");
        game.hand_over(game.controller_handler.players[0].fighter, gun);
        let mut arena = Arena::around(game, &Settings::default(), Eyes::default(), 60.0, 5);
        let mut fires_within = |seconds: usize| {
            let mut has_fired = false;
            for _ in 0..30 * seconds {
                has_fired |= arena.urge(0).trigger == Trigger::IsPulled;
                arena.step(&[Choice::default(); 2], &[0, 1].map(|seat| aims(&arena.game, seat)));
            }
            has_fired
        };
        assert_eq!(fires_within(5), fires_at_once);
        assert!(fires_at_once || fires_within(4));
    }
}

fn wound(arena: &mut Arena, seat: usize, by: usize) {
    let [own, by] = [seat, by].map(|seat| arena.game.controller_handler.players[seat].fighter);
    let fighter = &mut arena.game.brawl.fighters[own];
    fighter.health_handler.health -= 5.0;
    fighter.controller.damager = Some(by);
}

#[test]
fn whoever_was_hurt_by_more_own_shots_than_hit_waits_until_the_enemy_cannot_block() {
    let mut arena = a_fight_with_a_gun_in_the_hand_of(0, 2);
    let fires = |arena: &mut Arena| {
        (0..60).any(|_| {
            arena.step(&[Choice::default(); 2], &[0, 1].map(|seat| aims(&arena.game, seat)));
            arena.urge(0).trigger == Trigger::IsPulled
        })
    };
    assert!(fires(&mut arena));
    wound(&mut arena, 0, 0);
    assert!(!fires(&mut arena), "one shot came back and none has hit");
    wound(&mut arena, 1, 0);
    assert!(fires(&mut arena), "one came back and one has hit");
}

#[test]
fn a_gun_keeps_its_aim_when_the_button_for_a_block_is_held_as_well() {
    let mut arena = a_fight_with_a_gun_in_the_hand_of(0, 2);
    let sight = [0, 1].map(|seat| aims(&arena.game, seat));
    let blocks_with_a_gun = [Choice([0, 0, 0, 0, 0, 1, STRAIGHT_UP as u8, 0]), Choice::default()];
    arena.step(&blocks_with_a_gun, &sight);
    let aim = fighter_in(&arena.game, 0).aim.forward;
    assert!(aim.y > 0.99, "{aim:?}");
}

#[test]
fn the_aim_of_a_punch_goes_around_a_block_from_one_frame_to_the_next() {
    let mut arena = two_with_bare_hands_side_by_side();
    let blocks = Choice([0, 0, 0, 0, 0, 1, 0, 0]);
    (0..10).for_each(|_| drop(arena.step(&[Choice::default(); 2], &no_aims(2))));
    let sight = [aims(&arena.game, 0), aims(&arena.game, 1).like_a_person()];
    arena.step(&[Choice::default(), blocks], &sight);
    let covered = |arena: &Arena| 40.0 * fighter_in(&arena.game, 1).block_handler.block_force;
    let beside = degrees_from_the_guard(&arena, 1, 0);
    assert!(beside < covered(&arena), "{beside} degrees beside, right before the block");
    let mut sides = vec![];
    for _ in 0..6 {
        arena.pass(&[Choice([0, 0, 0, 1, 0, 0, 0, 0]), blocks], &sight, 1.0 / 240.0, false);
        assert!(degrees_from_the_guard(&arena, 1, 0) > covered(&arena), "a fist that arrives now is not met");
        sides.push(fighter_in(&arena.game, 0).aim.forward.y > 0.0);
    }
    assert!(sides.windows(2).all(|two| two[0] != two[1]), "both sides in turn: {sides:?}");
}

#[test]
fn a_block_faces_the_aim_of_the_enemy_and_the_flight_of_a_bullet() {
    let mut arena = a_fight_with_a_gun_in_the_hand_of(0, 2);
    let guard_of = |arena: &Arena, target: usize| guard(&arena.game, 1, target).expect("an enemy");
    let sight = [0, 1].map(|seat| aims(&arena.game, seat));
    arena.step(&[Choice([0, 0, 0, 1, 0, 0, 0, 0]), Choice::default()], &sight);
    let aim = arena.game.brawl.fighters[arena.game.controller_handler.players[0].fighter].aim.forward;
    let [across, up] = guard_of(&arena, NEAREST_ENEMY);
    assert!((across - aim.z).hypot(up + aim.y) < 1e-3, "{across} {up} against {aim:?}");
    let bullet = arena.game.brawl.volleys.first().and_then(|volley| volley.bullets.first()).expect("a shot");
    let (velocity, [across, up]) = (bullet.velocity(), guard_of(&arena, BULLET));
    let along = (velocity.z * across - velocity.y * up) / velocity.magnitude();
    assert!(along > 0.999, "{across} {up} against {velocity:?}");
}
