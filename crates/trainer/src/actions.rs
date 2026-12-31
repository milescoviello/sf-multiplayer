use sf_characters::Input;

use crate::aim::{Aims, TARGETS};

pub const HEADS: [usize; 8] = [3, 3, 2, 2, 2, 2, TARGETS, OFFSETS_DEGREES.len()];
pub const LOGITS: usize = 14 + TARGETS + OFFSETS_DEGREES.len();
const OFFSETS_DEGREES: [f32; 17] =
    [0.0, 1.0, -1.0, 2.5, -2.5, 4.5, -4.5, 7.0, -7.0, 10.0, -10.0, 14.0, -14.0, 18.5, -18.5, 23.0, -23.0];
const STICK: [f32; 3] = [0.0, -1.0, 1.0];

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
}

pub fn usual_shares(Urge { before, instinct }: Urge) -> [f32; LOGITS] {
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
    shares
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Choice(pub [u8; HEADS.len()]);

impl Choice {
    pub fn input(self, aims: &Aims, is_first_frame: bool) -> Input {
        let [across, up, jumps, punches, throws, blocks, target, offset] = self.0.map(usize::from);
        Input {
            movement: [STICK[across], STICK[up]],
            aim: turned(aims[target], OFFSETS_DEGREES[offset]),
            jump_pressed: jumps == 1 && is_first_frame,
            punch_pressed: punches == 1 && is_first_frame,
            punch_held: punches == 1,
            throw_pressed: throws == 1 && is_first_frame,
            block_held: blocks == 1,
            ..Input::default()
        }
    }
}

fn turned([across, up]: [f32; 2], degrees: f32) -> [f32; 2] {
    let (sine, cosine) = degrees.to_radians().sin_cos();
    [across * cosine - up * sine, across * sine + up * cosine]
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
    use super::{Choice, HEADS, LOGITS, Urge, draw, heads, usual_shares};
    use crate::aim::TARGETS;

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
        let logits = usual_shares(Urge { before: runs, instinct: runs }).map(f32::ln);
        let drawn: Vec<Choice> = (0..20_000).map(|_| draw(&logits, &mut random).0).collect();
        let throws = drawn.iter().filter(|choice| choice.0[4] == 1).count();
        let runs_on = drawn.iter().filter(|choice| choice.0[0] == 1).count();
        assert!((5..45).contains(&throws), "{throws}");
        assert!((19_400..19_750).contains(&runs_on), "{runs_on}");
    }

    #[test]
    fn a_button_is_pressed_once_and_the_aim_is_the_target_and_its_offset() {
        let mut aims = [[1.0, 0.0]; TARGETS];
        aims[2] = [0.0, 1.0];
        let choice = Choice([2, 1, 1, 1, 1, 1, 2, 0]);
        let (first, second) = (choice.input(&aims, true), choice.input(&aims, false));
        assert!(first.jump_pressed && first.punch_pressed && first.throw_pressed && first.block_held);
        assert!(!second.jump_pressed && !second.punch_pressed && second.punch_held && !second.throw_pressed);
        assert!(first.aim[0].abs() < 1e-6 && (first.aim[1] - 1.0).abs() < 1e-6, "{:?}", first.aim);
        let turned = Choice([0, 0, 0, 0, 0, 0, 2, 11]).input(&aims, true).aim;
        assert!((turned[0] + 14.0_f32.to_radians().sin()).abs() < 1e-6, "{turned:?}");
    }
}
