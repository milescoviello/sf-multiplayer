use sf_game::{
    OBSERVATION_FLOATS, OBSERVATION_FLOATS_PER_PLAYER, OBSERVATION_GROUND_RAYS, OBSERVATION_LOOSE_WEAPONS,
    OBSERVATION_PLAYERS, OBSERVATION_PROJECTILES,
};

const LIMBS: usize = 14;
const WEAPONS: usize = 64;
const BULLETS_IT_SEES: usize = 10;
const LOOSE_WEAPONS_IT_SEES: usize = 4;
const HEADER: usize = 4;
const FLOATS_PER_PROJECTILE: usize = 8;
const FLOATS_PER_LOOSE_WEAPON: usize = 7;
pub(crate) const FLOATS_PER_RAY: usize = 6;
const FEATURES_OF_A_BODY: usize = 1 + 2 + 2 * LIMBS + 2 + 7 + 1 + WEAPONS + 1;
const FEATURES_OF_THE_GROUND: usize = 3 * OBSERVATION_GROUND_RAYS;
const FEATURES_OF_AN_ENEMY: usize = 3 + FEATURES_OF_A_BODY;
const FEATURES_OF_A_BULLET: usize = 6;
const FEATURES_OF_A_LOOSE_WEAPON: usize = 4 + WEAPONS;
pub const FEATURES: usize = FEATURES_OF_A_BODY
    + FEATURES_OF_THE_GROUND
    + (OBSERVATION_PLAYERS - 1) * FEATURES_OF_AN_ENEMY
    + BULLETS_IT_SEES * FEATURES_OF_A_BULLET
    + LOOSE_WEAPONS_IT_SEES * FEATURES_OF_A_LOOSE_WEAPON;

const HEALTH: f32 = 100.0;
const SPEED: f32 = 20.0;
const BULLET_SPEED: f32 = 100.0;
const REACH_OF_A_LIMB: f32 = 2.0;
const LENGTH_OF_A_MAP: f32 = 25.0;
const LONGEST_RAY: f32 = 50.0;
const LONGEST_COUNTER: f32 = 2.0;
const MAGAZINE: f32 = 30.0;

#[derive(Clone, Copy)]
pub(crate) struct Player<'a> {
    floats: &'a [f32],
}

impl<'a> Player<'a> {
    pub(crate) fn of(observation: &'a [f32], index: usize) -> Option<Self> {
        let floats = &observation[HEADER + index * OBSERVATION_FLOATS_PER_PLAYER..][..OBSERVATION_FLOATS_PER_PLAYER];
        (floats[0] >= 0.0).then_some(Self { floats })
    }

    pub(crate) fn away(self) -> [f32; 2] {
        [self.floats[3], self.floats[4]]
    }

    pub(crate) fn is_dead(self) -> bool {
        self.state()[0] > 0.0
    }

    fn state(self) -> &'a [f32] {
        &self.floats[8 + 3 * LIMBS + 3..][..8]
    }

    pub(crate) fn held(self) -> &'a [f32] {
        &self.floats[8 + 3 * LIMBS + 3 + 8..][..3]
    }

    pub(crate) fn rays(self) -> &'a [f32] {
        &self.floats[8 + 3 * LIMBS + 3 + 8 + 3..][..FLOATS_PER_RAY * OBSERVATION_GROUND_RAYS]
    }
}

struct Writer<'a> {
    out: &'a mut [f32],
    at: usize,
}

impl Writer<'_> {
    fn put(&mut self, value: f32) {
        self.out[self.at] = value.clamp(-5.0, 5.0);
        self.at += 1;
    }

    fn put_all<const N: usize>(&mut self, values: [f32; N], scale: f32) {
        for value in values {
            self.put(value / scale);
        }
    }

    fn put_weapon(&mut self, weapon: f32) {
        if weapon >= 0.0 && (weapon as usize) < WEAPONS {
            self.out[self.at + weapon as usize] = 1.0;
        }
        self.at += WEAPONS;
    }

    fn put_body(&mut self, player: Player) {
        let floats = player.floats;
        self.put(floats[1] / HEALTH);
        self.put_all([floats[6], floats[7]], SPEED);
        for limb in floats[8..].as_chunks::<3>().0.iter().take(LIMBS) {
            self.put_all([limb[1], limb[2]], REACH_OF_A_LIMB);
        }
        let aim = &floats[8 + 3 * LIMBS..];
        self.put_all([aim[1], aim[2]], 1.0);
        let [_, is_grounded, since_grounded, since_fallen, since_wall, is_blocking, block_force, counter] =
            player.state().try_into().expect("eight floats");
        self.put(is_grounded);
        for seconds in [since_grounded, since_fallen, since_wall, counter] {
            self.put(seconds.clamp(-LONGEST_COUNTER, LONGEST_COUNTER) / LONGEST_COUNTER);
        }
        self.put_all([is_blocking, block_force], 1.0);
        let [holds, weapon, bullets] = player.held().try_into().expect("three floats");
        self.put(holds);
        self.put_weapon(weapon);
        self.put(bullets / MAGAZINE);
    }

    fn put_ground(&mut self, player: Player) {
        for ray in player.rays().as_chunks::<FLOATS_PER_RAY>().0 {
            self.put(1.0 - ray[0] / LONGEST_RAY);
            self.put_all([ray[1], ray[2]], 1.0);
        }
    }
}

pub(crate) fn length([one, other]: [f32; 2]) -> f32 {
    one.hypot(other)
}

pub(crate) fn nearest<'a>(things: &'a [f32], floats: usize, count: usize) -> Vec<&'a [f32]> {
    let mut found: Vec<&'a [f32]> = things.chunks_exact(floats).take(count).collect();
    found.sort_by(|one, other| length([one[1], one[2]]).total_cmp(&length([other[1], other[2]])));
    found
}

pub(crate) fn living_enemies(observation: &[f32], own: usize) -> Vec<Player<'_>> {
    let mut enemies = enemies(observation, own);
    enemies.retain(|enemy| !enemy.is_dead());
    enemies
}

fn enemies(observation: &[f32], own: usize) -> Vec<Player<'_>> {
    let others = (0..OBSERVATION_PLAYERS).filter(|index| *index != own);
    let mut enemies: Vec<Player> = others.filter_map(|index| Player::of(observation, index)).collect();
    enemies.sort_by(|one, other| {
        (one.is_dead(), length(one.away())).partial_cmp(&(other.is_dead(), length(other.away()))).expect("numbers")
    });
    enemies
}

pub(crate) fn loose_weapons(observation: &[f32]) -> Vec<&[f32]> {
    let lying = (observation[3] as usize).min(OBSERVATION_LOOSE_WEAPONS);
    nearest(
        &observation[OBSERVATION_FLOATS - OBSERVATION_LOOSE_WEAPONS * FLOATS_PER_LOOSE_WEAPON..],
        FLOATS_PER_LOOSE_WEAPON,
        lying,
    )
}

pub(crate) fn bullets(observation: &[f32]) -> Vec<&[f32]> {
    let there = (observation[2] as usize).min(OBSERVATION_PROJECTILES);
    nearest(&observation[HEADER + OBSERVATION_PLAYERS * OBSERVATION_FLOATS_PER_PLAYER..], FLOATS_PER_PROJECTILE, there)
}

pub fn write(observation: &[f32], own: usize, out: &mut [f32]) -> [f32; 2] {
    assert_eq!((observation.len(), out.len()), (OBSERVATION_FLOATS, FEATURES));
    out.fill(0.0);
    let mut writer = Writer { out, at: 0 };
    let me = Player::of(observation, own).expect("whoever looks plays");
    writer.put_body(me);
    writer.put_ground(me);
    let enemies = enemies(observation, own);
    let mut after = writer.at;
    for enemy in &enemies {
        writer.at = after;
        writer.put(f32::from(u8::from(!enemy.is_dead())));
        writer.put_all(enemy.away(), LENGTH_OF_A_MAP);
        writer.put_body(*enemy);
        after += FEATURES_OF_AN_ENEMY;
    }
    writer.at = FEATURES_OF_A_BODY + FEATURES_OF_THE_GROUND + (OBSERVATION_PLAYERS - 1) * FEATURES_OF_AN_ENEMY;
    let mut after = writer.at;
    for bullet in bullets(observation).into_iter().take(BULLETS_IT_SEES) {
        writer.at = after;
        writer.put(1.0);
        writer.put_all([bullet[1], bullet[2]], LENGTH_OF_A_MAP);
        writer.put_all([bullet[4], bullet[5]], BULLET_SPEED);
        writer.put(f32::from(u8::from(bullet[6] > 0.0 && bullet[7] as usize == own)));
        after += FEATURES_OF_A_BULLET;
    }
    let mut after = FEATURES - LOOSE_WEAPONS_IT_SEES * FEATURES_OF_A_LOOSE_WEAPON;
    for weapon in loose_weapons(observation).into_iter().take(LOOSE_WEAPONS_IT_SEES) {
        writer.at = after;
        writer.put_all([weapon[1], weapon[2]], LENGTH_OF_A_MAP);
        writer.put_all([weapon[4], weapon[5]], SPEED);
        writer.put_weapon(weapon[6]);
        after += FEATURES_OF_A_LOOSE_WEAPON;
    }
    enemies.first().map_or([1.0, 0.0], |enemy| toward(enemy.away()))
}

pub(crate) fn toward([up, leftwards]: [f32; 2]) -> [f32; 2] {
    let away = length([up, leftwards]);
    if away > 0.0 { [-leftwards / away, up / away] } else { [1.0, 0.0] }
}

#[cfg(test)]
mod tests {
    use sf_game::{OBSERVATION_FLOATS, OBSERVATION_FLOATS_PER_PLAYER, OBSERVATION_PLAYERS};

    use super::{FEATURES, FEATURES_OF_A_BODY, FEATURES_OF_AN_ENEMY, FEATURES_OF_THE_GROUND, HEADER, write};

    fn observation(enemies: &[(usize, [f32; 2], bool)]) -> Vec<f32> {
        let mut floats = vec![0.0; OBSERVATION_FLOATS];
        for index in 0..OBSERVATION_PLAYERS {
            floats[HEADER + index * OBSERVATION_FLOATS_PER_PLAYER] = -1.0;
        }
        floats[HEADER] = 0.0;
        floats[HEADER + 1] = 50.0;
        for (index, [up, along], is_dead) in enemies {
            let own = &mut floats[HEADER + index * OBSERVATION_FLOATS_PER_PLAYER..];
            (own[0], own[1], own[3], own[4]) = (*index as f32, 100.0, *up, *along);
            own[8 + 42 + 3] = f32::from(u8::from(*is_dead));
        }
        floats
    }

    #[test]
    fn the_nearest_living_enemy_comes_first_and_is_aimed_at() {
        let floats = observation(&[(1, [0.0, 1.0], true), (2, [0.0, -5.0], false), (3, [9.0, 0.0], false)]);
        let mut features = vec![9.0; FEATURES];
        let toward = write(&floats, 0, &mut features);
        assert_eq!(toward.map(f32::to_bits), [1.0_f32, 0.0].map(f32::to_bits));
        assert!((features[0] - 0.5).abs() < 1e-6);
        let enemies = &features[FEATURES_OF_A_BODY + FEATURES_OF_THE_GROUND..];
        assert!((enemies[2] + 5.0 / 25.0).abs() < 1e-6 && (enemies[0] - 1.0).abs() < 1e-6);
        assert!((enemies[FEATURES_OF_AN_ENEMY + 1] - 9.0 / 25.0).abs() < 1e-6);
        assert!(enemies[2 * FEATURES_OF_AN_ENEMY].abs() < 1e-6, "the dead one is last");
        assert!(features.iter().all(|value| value.abs() <= 5.0));
    }
}
