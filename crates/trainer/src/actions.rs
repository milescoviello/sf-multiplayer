use sf_characters::Input;

pub const HEADS: [usize; 7] = [3, 3, 2, 2, 2, 2, AIM_OFFSETS_DEGREES.len()];
pub const LOGITS: usize = 14 + AIM_OFFSETS_DEGREES.len();
const AIM_OFFSETS_DEGREES: [f32; 16] =
    [0.0, 3.0, -3.0, 7.0, -7.0, 14.0, -14.0, 25.0, -25.0, 45.0, -45.0, 90.0, -90.0, 135.0, -135.0, 180.0];
const STICK: [f32; 3] = [0.0, -1.0, 1.0];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Choice(pub [u8; HEADS.len()]);

impl Choice {
    pub fn input(self, toward_the_enemy: [f32; 2], is_first_frame: bool) -> Input {
        let [across, up, jumps, punches, throws, blocks, aim] = self.0.map(usize::from);
        Input {
            movement: [STICK[across], STICK[up]],
            aim: turned(toward_the_enemy, AIM_OFFSETS_DEGREES[aim]),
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

pub fn likeliest(logits: &[f32]) -> Choice {
    let mut choice = Choice::default();
    for (chosen, head) in choice.0.iter_mut().zip(heads(logits)) {
        let best = (0..head.len()).max_by(|one, other| head[*one].total_cmp(&head[*other]));
        *chosen = best.unwrap_or_default() as u8;
    }
    choice
}

#[cfg(test)]
mod tests {
    use super::{Choice, HEADS, LOGITS, draw, heads, likeliest};

    #[test]
    fn every_logit_belongs_to_one_head() {
        assert_eq!(HEADS.iter().sum::<usize>(), LOGITS);
        assert_eq!(heads(&[0.0; LOGITS]).map(<[f32]>::len).collect::<Vec<_>>(), HEADS);
    }

    #[test]
    fn choices_are_drawn_as_often_as_their_share_says() {
        let mut logits = [0.0; LOGITS];
        logits[1] = 2.0_f32.ln();
        let mut random = fastrand::Rng::with_seed(4);
        let mut counts = [0; 3];
        for _ in 0..20_000 {
            let (choice, log_share) = draw(&logits, &mut random);
            counts[usize::from(choice.0[0])] += 1;
            assert!(log_share < 0.0);
        }
        assert!((counts[1] - 10_000_i32).abs() < 300 && (counts[0] - 5_000_i32).abs() < 300, "{counts:?}");
        assert_eq!(likeliest(&logits).0[0], 1);
    }

    #[test]
    fn a_button_is_pressed_once_and_aim_turns_away_from_the_enemy() {
        let choice = Choice([2, 1, 1, 1, 1, 1, 11]);
        let (first, second) = (choice.input([1.0, 0.0], true), choice.input([1.0, 0.0], false));
        assert!(first.jump_pressed && first.punch_pressed && first.throw_pressed && first.block_held);
        assert!(!second.jump_pressed && !second.punch_pressed && second.punch_held && !second.throw_pressed);
        assert!((first.aim[0].abs() < 1e-6) && (first.aim[1] - 1.0).abs() < 1e-6, "{:?}", first.aim);
        assert_eq!(first.movement.map(f32::to_bits), [1.0_f32, -1.0].map(f32::to_bits));
    }
}
