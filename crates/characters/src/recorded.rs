use crate::fighter::Fighter;

pub const STATES: [&str; 21] = [
    "isGrounded",
    "leftSideForward",
    "paceState",
    "sinceGrounded",
    "sinceFallen",
    "sinceJumped",
    "shortestDistanceFromHeadToGround",
    "gravity",
    "health",
    "isBlocking",
    "sinceBlockStart",
    "blockForce",
    "weapon",
    "counter",
    "sincePunch",
    "aim x",
    "aim y",
    "aim z",
    "forward x",
    "forward y",
    "forward z",
];

fn bits(word: &str) -> f32 {
    u32::from_str_radix(word, 16).map_or(f32::NAN, f32::from_bits)
}

fn number(word: &str) -> f32 {
    word.parse().unwrap_or(f32::NAN)
}

pub fn read_info(words: &[&str]) -> Vec<f32> {
    const WHOLE_NUMBERS: usize = 3;
    let read = |(place, word): (usize, &&str)| if place < WHOLE_NUMBERS { number(word) } else { bits(word) };
    words.iter().enumerate().map(read).collect()
}

pub fn read_fight(words: &[&str]) -> Vec<f32> {
    const IS_BLOCKING: usize = 1;
    const WEAPON: usize = 4;
    let read = |(place, word): (usize, &&str)| match place {
        IS_BLOCKING | WEAPON => number(word),
        _ => bits(word),
    };
    words.iter().enumerate().map(read).collect()
}

pub fn state_of(fighter: &Fighter) -> [f32; STATES.len()] {
    let Fighter { info, health_handler, block_handler, fighting, aim, .. } = fighter;
    let whole = |is: bool| f32::from(u8::from(is));
    let (at, forward) = (aim.at(), aim.forward);
    [
        whole(info.is_grounded),
        whole(info.left_side_forward),
        info.pace_state as f32,
        info.since_grounded,
        info.since_fallen,
        info.since_jumped,
        info.shortest_distance_from_head_to_ground,
        fighter.standing.gravity,
        health_handler.health,
        whole(block_handler.is_blocking),
        block_handler.since_block_start,
        block_handler.block_force,
        fighter.held.as_ref().map_or(0.0, |held| held.weapon as f32 + 1.0),
        fighting.counter,
        fighting.since_punch,
        at.x,
        at.y,
        at.z,
        forward.x,
        forward.y,
        forward.z,
    ]
}
