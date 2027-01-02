use sf_characters::Input;
use sf_game::Game;

use crate::aim::{
    Aims, BULLET, TARGETS, a_punch_would_bounce_off, against_what_comes, aims, around_the_block, guard, thrown_at,
    turned,
};
use crate::instinct::Drive;
use crate::outcome::fighter_in;

pub const HEADS: [usize; 8] = [3, 3, 2, 2, 2, 2, TARGETS, OFFSETS_DEGREES.len()];
pub const LOGITS: usize = 14 + TARGETS + OFFSETS_DEGREES.len();
const OFFSETS_DEGREES: [f32; 17] =
    [0.0, 1.0, -1.0, 2.5, -2.5, 4.5, -4.5, 7.0, -7.0, 10.0, -10.0, 14.0, -14.0, 18.5, -18.5, 23.0, -23.0];
const STICK: [f32; 3] = [0.0, -1.0, 1.0];
const JUMP: usize = HEADS[0] + HEADS[1];
const PUNCH: usize = JUMP + HEADS[2];
const THROW: usize = PUNCH + HEADS[3];
const BLOCK: usize = THROW + HEADS[4];
const TARGET_OF_THE_AIM: usize = BLOCK + HEADS[5];

const ACROSS: [f32; 3] = [0.2, 0.4, 0.4];
const UP_AND_DOWN: [f32; 3] = [0.7, 0.15, 0.15];
const JUMPS: [f32; 2] = [0.88, 0.12];
const PUNCHES: [f32; 2] = [0.5, 0.5];
// A bot that throws in half of its first decisions loses every weapon at once and never learns to shoot.
const THROWS: [f32; 2] = [0.99, 0.01];
const BLOCKS: [f32; 2] = [0.95, 0.05];
const TARGET: [f32; TARGETS] = [0.7, 0.06, 0.08, 0.02, 0.02, 0.02, 0.02, 0.02, 0.02, 0.02, 0.02];
const OFFSET: [f32; OFFSETS_DEGREES.len()] =
    [0.2, 0.09, 0.09, 0.08, 0.08, 0.06, 0.06, 0.05, 0.05, 0.04, 0.04, 0.03, 0.03, 0.03, 0.03, 0.02, 0.02];
// Chosen anew in every decision, a direction changes 30 times a second: nobody gets anywhere, and no block meets a punch.
const STAYS: [f32; HEADS.len()] = [0.92, 0.85, 0.0, 0.5, 0.0, 0.85, 0.85, 0.5];

// How much of the first choices follows the instinct. A bot without one started a block every four seconds, met nothing
// with it and forgot it again: 0.0025 blocks a fight after 2.4 million decisions.
const FOLLOWS_THE_INSTINCT: [f32; HEADS.len()] = [0.6, 0.0, 0.6, 0.6, 0.9, 0.75, 0.6, 0.4];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Urge {
    pub before: Choice,
    pub instinct: Choice,
    pub may_throw: bool,
    pub trigger: Trigger,
    pub guards_against: Option<u8>,
    pub hurts_across: [bool; HEADS[0]],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Trigger {
    #[default]
    Free,
    Rests,
    IsPulled,
}

impl Urge {
    // A shot that only moves its owner points at nobody.
    pub fn as_planned(&self, drive: Drive, choice: Choice) -> Choice {
        let trigger = if drive.rides_the_recoil() { Trigger::Free } else { self.trigger };
        Self { trigger, ..*self }.within_the_rules(choice)
    }

    pub fn within_the_rules(&self, Choice(mut acts): Choice) -> Choice {
        let [across, punches, throws, blocks, aims_at] = [0, 3, 4, 5, 6];
        let hurts = |way: &u8| self.hurts_across[usize::from(*way)];
        if hurts(&acts[across]) {
            let ways = [self.instinct.0[across], 0, 1, 2];
            acts[across] = ways.into_iter().find(|way| !hurts(way)).unwrap_or(acts[across]);
        }
        acts[throws] = acts[throws].min(u8::from(self.may_throw));
        match self.trigger {
            Trigger::Free => {}
            Trigger::Rests => acts[punches] = 0,
            Trigger::IsPulled => acts[punches] = 1,
        }
        if let Some(target) = self.guards_against {
            (acts[blocks], acts[aims_at]) = (1, target);
        }
        Choice(acts)
    }
}

pub fn usual_shares(urge: Urge) -> [f32; LOGITS] {
    let Urge { before, instinct, may_throw, trigger, guards_against, hurts_across } = urge;
    let heads: [&[f32]; HEADS.len()] = [&ACROSS, &UP_AND_DOWN, &JUMPS, &PUNCHES, &THROWS, &BLOCKS, &TARGET, &OFFSET];
    let mut shares = [0.0; LOGITS];
    let mut at = 0;
    let urges = before.0.into_iter().zip(instinct.0);
    for (((head, stays), follows), (before, instinct)) in
        heads.into_iter().zip(STAYS).zip(FOLLOWS_THE_INSTINCT).zip(urges)
    {
        for (place, share) in head.iter().enumerate() {
            let is = |choice: u8| f32::from(u8::from(place == usize::from(choice)));
            shares[at] = follows * is(instinct) + (1.0 - follows) * (share * (1.0 - stays) + stays * is(before));
            at += 1;
        }
    }
    let ways = &mut shares[..HEADS[0]];
    ways.iter_mut().zip(hurts_across).filter(|(_, hurts)| *hurts).for_each(|(share, _)| *share = 0.0);
    let left: f32 = ways.iter().sum();
    for share in ways {
        *share /= left;
    }
    if !may_throw {
        shares[THROW..THROW + 2].copy_from_slice(&[1.0, 0.0]);
    }
    if let Some(target) = guards_against {
        shares[BLOCK..BLOCK + 2].copy_from_slice(&[0.0, 1.0]);
        shares[TARGET_OF_THE_AIM..TARGET_OF_THE_AIM + TARGETS].fill(0.0);
        shares[TARGET_OF_THE_AIM + usize::from(target)] = 1.0;
    }
    match trigger {
        Trigger::Free => {}
        Trigger::Rests => shares[PUNCH..PUNCH + 2].copy_from_slice(&[1.0, 0.0]),
        Trigger::IsPulled => shares[PUNCH..PUNCH + 2].copy_from_slice(&[0.0, 1.0]),
    }
    shares
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hands {
    pub are_full: bool,
    pub are_blocking: bool,
    pub block_is_spent: bool,
    pub are_ready: bool,
    pub a_throw_would_hurt: bool,
    pub aim_by_reflex: Option<[f32; 2]>,
    pub have_nothing_to_block: bool,
    pub would_bounce_off: bool,
}

impl Hands {
    pub fn of(game: &Game, seat: usize, seconds_of_a_frame: f32, (choice, aims): (&Choice, &Aims)) -> Self {
        const TURNS_BACK_FOR: f32 = 0.3;
        const BETWEEN_PUNCHES: f32 = 0.3;
        let fighter = fighter_in(game, seat);
        let guards = aims.has_reflexes && fighter.held.is_none() && choice.guards();
        let what_comes = if guards { against_what_comes(game, seat) } else { None };
        Self {
            are_full: fighter.held.is_some(),
            have_nothing_to_block: guards && what_comes.is_none(),
            would_bounce_off: aims.has_reflexes
                && fighter.held.is_none()
                && a_punch_would_bounce_off(game, seat, usize::from(choice.0[6])),
            are_blocking: fighter.block_handler.is_blocking,
            block_is_spent: fighter.block_handler.since_block_start >= TURNS_BACK_FOR,
            a_throw_would_hurt: a_step_comes_after_the_next_frame(game, seconds_of_a_frame),
            aim_by_reflex: what_comes.or_else(|| choice.aim_by_reflex(game, seat, aims)),
            are_ready: fighter.held.is_some() || fighter.fighting.counter > BETWEEN_PUNCHES,
        }
    }

    // A frame handles the punch before the block, so one that begins both strikes from behind a fresh guard. A block that is
    // let go for a single frame can begin again at once.
    fn hold_the_block(self, punches: bool) -> bool {
        if self.are_blocking {
            !self.block_is_spent
        } else {
            !self.have_nothing_to_block && (self.are_ready || !punches)
        }
    }
}

// What is thrown gets its speed in the next step of the physics, and loses its damage in the first frame that finds it slower than
// 10. At 360 frames a second and 50 steps six throws of seven are harmless, unless the step comes right after the throw.
fn a_step_comes_after_the_next_frame(game: &Game, seconds_of_a_frame: f32) -> bool {
    const SHORTER_FRAMES_COME: f32 = 0.9;
    const ROUNDED_BY: f32 = 1e-3;
    let share = seconds_of_a_frame / game.stage.scene.settings.step_seconds;
    (game.clock.share_of_a_step() + share + ROUNDED_BY).fract() + SHORTER_FRAMES_COME * share >= 1.0
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Choice(pub [u8; HEADS.len()]);

pub fn nearest_offset(degrees: f32) -> usize {
    let away = |offset: &usize| (OFFSETS_DEGREES[*offset] - degrees).abs();
    (0..OFFSETS_DEGREES.len()).min_by(|one, other| away(one).total_cmp(&away(other))).unwrap_or_default()
}

impl Choice {
    pub fn seen(game: &Game, seat: usize, seconds_per_decision: f32, has_reflexes: bool) -> Self {
        let fighter = fighter_in(game, seat);
        let across = match (fighter.info.pace_state, fighter.rotation.looking_right) {
            (0, _) => 0,
            (_, false) => 1,
            (_, true) => 2,
        };
        let is_new = |seconds: f32| u8::from((0.0..=seconds_per_decision).contains(&seconds));
        let (forward, aims) = (fighter.aim.forward, aims(game, seat));
        let is_blocking = fighter.block_handler.is_blocking;
        let away = |target: usize, offset: usize| {
            let by_reflex = if is_blocking && has_reflexes { guard(game, seat, target) } else { None };
            let aim = by_reflex.unwrap_or(aims.toward[target]);
            let [aim_across, aim_up] = turned(aim, OFFSETS_DEGREES[offset]);
            (aim_across + forward.z).hypot(aim_up - forward.y)
        };
        let nearest = |of: &dyn Fn(usize) -> f32, count: usize| {
            (0..count).min_by(|one, other| of(*one).total_cmp(&of(*other))).unwrap_or_default()
        };
        let target = nearest(&|target| away(target, 0), TARGETS);
        let offset = nearest(&|offset| away(target, offset), OFFSETS_DEGREES.len());
        Self([
            across,
            0,
            is_new(fighter.info.since_jumped),
            is_new(fighter.fighting.counter),
            0,
            u8::from(is_blocking),
            target as u8,
            offset as u8,
        ])
    }

    // In 22,705 moments of 76 recorded fights a person was 0.9 away after a quarter of a second from where they would have gone on
    // to, and 2.3 from where the instinct would have gone: they went its way in 31 % of them, and stood in 43.
    pub fn of_somebody_who_goes_on(game: &Game, seat: usize, seconds_per_decision: f32) -> Self {
        let Self(mut acts) = Self::seen(game, seat, seconds_per_decision, false);
        let [jumps, punches] = [2, 3];
        acts[jumps] = 0;
        acts[punches] = if fighter_in(game, seat).held.is_some() { acts[punches] } else { 0 };
        Self(acts)
    }

    // A block straight up or down is no guard: with a jump or a punch it carries the body there.
    fn guards(self) -> bool {
        let [.., blocks, target, _] = self.0.map(usize::from);
        blocks == 1 && target <= BULLET
    }

    fn aim_by_reflex(self, game: &Game, seat: usize, aims: &Aims) -> Option<[f32; 2]> {
        let [_, _, _, punches, _, blocks, target, offset] = self.0.map(usize::from);
        if !aims.has_reflexes || fighter_in(game, seat).held.is_some() {
            return None;
        }
        if blocks == 1 {
            return guard(game, seat, target);
        }
        around_the_block(game, seat, turned(aims.toward[target], OFFSETS_DEGREES[offset]), punches == 1)
    }

    pub fn input(self, aims: &Aims, is_first_frame: bool, hands: Hands) -> Input {
        let [across, up, jumps, punches, throws, blocks, target, offset] = self.0.map(usize::from);
        let blocks = blocks == 1 && !hands.are_full;
        let punches = punches == 1 && !hands.would_bounce_off;
        let throws = throws == 1 && hands.are_full;
        let (target, offset) = match thrown_at(target) {
            exact if throws && aims.has_reflexes && exact != target => (exact, 0),
            _ => (target, offset),
        };
        Input {
            movement: [STICK[across], STICK[up]],
            aim: hands.aim_by_reflex.unwrap_or_else(|| turned(aims.toward[target], OFFSETS_DEGREES[offset])),
            jump_pressed: jumps == 1 && is_first_frame,
            punch_pressed: punches,
            punch_held: punches,
            throw_pressed: throws && if aims.has_reflexes { hands.a_throw_would_hurt } else { is_first_frame },
            block_held: blocks && hands.hold_the_block(punches),
            ..Input::default()
        }
    }
}

pub fn heads(logits: &[f32]) -> impl Iterator<Item = &[f32]> {
    HEADS.iter().scan(0, |start, size| {
        let head = &logits[*start..*start + size];
        *start += size;
        Some(head)
    })
}

pub fn write_the_shares(logits: &[f32], shares: &mut [f32]) {
    let most = logits.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let mut sum = 0.0;
    for (share, logit) in shares.iter_mut().zip(logits) {
        *share = (logit - most).exp();
        sum += *share;
    }
    for share in shares {
        *share /= sum;
    }
}

pub fn draw_decisively(logits: &[f32], decisiveness: f32, random: &mut fastrand::Rng) -> Choice {
    let sharper: Vec<f32> = logits.iter().map(|logit| logit * decisiveness).collect();
    draw(&sharper, random).0
}

pub fn draw(logits: &[f32], random: &mut fastrand::Rng) -> (Choice, f32) {
    let (mut choice, mut log_share) = (Choice::default(), 0.0);
    let mut shares = [0.0; LOGITS];
    for (chosen, head) in choice.0.iter_mut().zip(heads(logits)) {
        let shares = &mut shares[..head.len()];
        write_the_shares(head, shares);
        let mut left = random.f32();
        let place = shares.iter().position(|share| {
            left -= share;
            left < 0.0
        });
        let place = place.unwrap_or(shares.len() - 1);
        *chosen = place as u8;
        log_share += shares[place].max(f32::MIN_POSITIVE).ln();
    }
    (choice, log_share)
}

#[cfg(test)]
mod tests {
    use super::{Choice, HEADS, Hands, LOGITS, PUNCH, THROW, Trigger, Urge, draw, heads, usual_shares};
    use crate::aim::Aims;
    use crate::arena::no_aims;

    #[test]
    fn every_logit_belongs_to_one_head_and_the_usual_shares_of_a_head_make_one() {
        assert_eq!(HEADS.iter().sum::<usize>(), LOGITS);
        for (head, size) in heads(&usual_shares(Urge::default())).zip(HEADS) {
            assert_eq!(head.len(), size);
            assert!((head.iter().sum::<f32>() - 1.0).abs() < 1e-5, "{head:?}");
        }
    }

    #[test]
    fn choices_are_drawn_as_often_as_their_share_says() {
        let mut random = fastrand::Rng::with_seed(4);
        let runs = Choice([1, 0, 0, 0, 0, 0, 0, 0]);
        let logits =
            usual_shares(Urge { before: runs, instinct: runs, may_throw: true, ..Urge::default() }).map(f32::ln);
        let drawn: Vec<Choice> = (0..20_000).map(|_| draw(&logits, &mut random).0).collect();
        let throws = drawn.iter().filter(|choice| choice.0[4] == 1).count();
        let runs_on = drawn.iter().filter(|choice| choice.0[0] == 1).count();
        assert!((5..45).contains(&throws), "{throws}");
        assert!((19_400..19_750).contains(&runs_on), "{runs_on}");
    }

    #[test]
    fn a_weapon_that_may_not_be_thrown_is_kept_whatever_the_network_wants() {
        let mut random = fastrand::Rng::with_seed(4);
        let mut logits = usual_shares(Urge::default()).map(|share| share.max(f32::MIN_POSITIVE).ln());
        logits[THROW + 1] += 40.0;
        assert!((0..1000).all(|_| draw(&logits, &mut random).0.0[4] == 0));
    }

    #[test]
    fn nobody_runs_where_it_hurts_whatever_the_network_wants() {
        let mut random = fastrand::Rng::with_seed(4);
        let runs = |across: u8| Choice([across, 0, 0, 0, 0, 0, 0, 0]);
        let urge = Urge { instinct: runs(1), hurts_across: [false, false, true], ..Urge::default() };
        let mut logits = usual_shares(urge).map(|share| share.max(f32::MIN_POSITIVE).ln());
        logits[2] += 40.0;
        assert!((0..1000).all(|_| draw(&logits, &mut random).0.0[0] != 2));
        assert_eq!([0, 1, 2].map(|way| urge.within_the_rules(runs(way)).0[0]), [0, 1, 1]);
        let all_but_standing = Urge { hurts_across: [false, true, true], ..urge };
        assert_eq!(all_but_standing.within_the_rules(runs(2)), runs(0));
    }

    #[test]
    fn a_gun_is_fired_when_it_points_at_someone_and_only_then_whatever_the_network_wants() {
        let mut random = fastrand::Rng::with_seed(4);
        for (trigger, wanted, pressed) in [(Trigger::Rests, PUNCH + 1, 0), (Trigger::IsPulled, PUNCH, 1)] {
            let urge = Urge { trigger, ..Urge::default() };
            let mut logits = usual_shares(urge).map(|share| share.max(f32::MIN_POSITIVE).ln());
            logits[wanted] += 40.0;
            assert!((0..1000).all(|_| draw(&logits, &mut random).0.0[3] == pressed));
        }
    }

    #[test]
    fn a_jump_is_pressed_once_a_punch_all_along_and_the_aim_is_the_target_and_its_offset() {
        let mut aims = no_aims(1)[0];
        aims.toward[2] = [0.0, 1.0];
        let ready = Hands { are_ready: true, ..Hands::default() };
        let choice = Choice([2, 1, 1, 1, 1, 0, 2, 0]);
        let (first, second) = (choice.input(&aims, true, ready), choice.input(&aims, false, ready));
        assert!(first.jump_pressed && first.punch_pressed && !first.throw_pressed && !first.block_held);
        assert!(!second.jump_pressed && second.punch_pressed && second.punch_held && !second.throw_pressed);
        assert!(first.aim[0].abs() < 1e-6 && (first.aim[1] - 1.0).abs() < 1e-6, "{:?}", first.aim);
        let turned = Choice([0, 0, 0, 0, 0, 0, 2, 11]).input(&aims, true, ready).aim;
        assert!((turned[0] + 14.0_f32.to_radians().sin()).abs() < 1e-6, "{turned:?}");
    }

    #[test]
    fn a_throw_waits_for_the_moment_and_a_beginner_throws_at_once() {
        let armed = |a_throw_would_hurt: bool| Hands { are_full: true, a_throw_would_hurt, ..Hands::default() };
        let (bot, beginner) = (no_aims(1)[0], no_aims(1)[0].like_a_person());
        let throws = |aims: &Aims, is_first_frame: bool, hands: Hands| {
            Choice([0, 0, 0, 0, 1, 0, 0, 0]).input(aims, is_first_frame, hands).throw_pressed
        };
        assert!(!throws(&bot, true, armed(false)) && throws(&bot, false, armed(true)));
        assert!(!throws(&bot, true, Hands::default()), "an empty hand");
        assert!(throws(&beginner, true, armed(false)) && !throws(&beginner, false, armed(true)));
    }

    #[test]
    fn a_punch_begins_together_with_a_block_and_a_spent_block_is_let_go_for_one_frame() {
        let both = Choice([0, 0, 0, 1, 0, 1, 0, 0]);
        let buttons = |are_blocking: bool, block_is_spent: bool, are_ready: bool| {
            let hands = Hands { are_blocking, block_is_spent, are_ready, ..Hands::default() };
            let input = both.input(&no_aims(1)[0], false, hands);
            (input.punch_pressed, input.block_held)
        };
        assert_eq!(buttons(false, true, true), (true, true), "both begin in one frame");
        assert_eq!(buttons(true, false, false), (true, true), "a fresh block stays");
        assert_eq!(buttons(true, true, true), (true, false), "a spent one is let go");
        assert!(!buttons(false, true, false).1, "a block that begins now would hold the next punch back");
    }
}
