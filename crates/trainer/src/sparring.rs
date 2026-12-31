use sf_game::OBSERVATION_GROUND_RAYS;

use crate::actions::Choice;
use crate::features::{FLOATS_PER_RAY, Player, bullets, length, living_enemies, loose_weapons, toward};

const PUNCH_REACH: f32 = 2.5;
const SHOOTING_RANGE: f32 = 25.0;
const NEAR_A_BULLET: f32 = 4.0;
const WEAPON_WORTH_THE_WAY: f32 = 10.0;
const WALL_IS_NEAR: f32 = 1.5;
const DEEPEST_STEP: f32 = 8.0;
const LEFT: u8 = 1;
const RIGHT: u8 = 2;

#[derive(Clone, Copy, Debug, Default)]
pub struct Sparring {
    decisions: u64,
}

impl Sparring {
    pub fn choose(&mut self, observation: &[f32], own: usize) -> (Choice, [f32; 2]) {
        self.decisions += 1;
        let is_a_new_press = self.decisions.is_multiple_of(2);
        let me = Player::of(observation, own).expect("whoever looks plays");
        let Some(enemy) = living_enemies(observation, own).into_iter().next() else {
            return (Choice::default(), [1.0, 0.0]);
        };
        let holds = me.held()[0] > 0.0;
        let away = enemy.away();
        let weapon = loose_weapons(observation).first().map(|weapon| [weapon[1], weapon[2]]);
        let goal = weapon.filter(|weapon| !holds && length(*weapon) < WEAPON_WORTH_THE_WAY.min(length(away)));
        let [up, leftwards] = goal.unwrap_or(away);
        let across = if leftwards > 0.0 { LEFT } else { RIGHT };
        let is_close = length(away) < PUNCH_REACH;
        let attacks = if holds { length(away) < SHOOTING_RANGE } else { is_close };
        let is_shot_at = bullets(observation)
            .first()
            .is_some_and(|bullet| bullet[7] as usize != own && length([bullet[1], bullet[2]]) < NEAR_A_BULLET);
        let (is_gap, is_wall) = ahead(me, across);
        let stays = holds && is_close || is_gap && up > -1.0 && goal.is_none() && holds;
        let jumps = is_a_new_press && (is_wall || is_gap || up > 1.5);
        let choice = Choice([
            if stays { 0 } else { across },
            0,
            u8::from(jumps),
            u8::from(attacks && (holds || is_a_new_press)),
            0,
            u8::from(!holds && is_shot_at),
            0,
        ]);
        (choice, toward(away))
    }
}

fn ahead(me: Player, across: u8) -> (bool, bool) {
    let rays = me.rays();
    let ray = |index: usize| &rays[index * FLOATS_PER_RAY..][..FLOATS_PER_RAY];
    let quarter = OBSERVATION_GROUND_RAYS / 4;
    let (level, down) = if across == LEFT { (quarter, 2 * quarter - 1) } else { (3 * quarter, 2 * quarter + 1) };
    let is_deadly = |ray: &[f32]| ray[1] > 0.0 || ray[2] > 0.0;
    (ray(down)[0] > DEEPEST_STEP || is_deadly(ray(down)), ray(level)[0] < WALL_IS_NEAR)
}
