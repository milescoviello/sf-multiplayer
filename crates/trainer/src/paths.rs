use sf_physics::math::{Vec3, vec3};

use crate::view::Solid;

const CELL: f32 = 0.6;
const LOW: [f32; 2] = [-13.2, -21.0];
const UP: usize = 46;
const ALONG: usize = 70;
const CELLS: usize = UP * ALONG;
const BODY: f32 = 0.45;
const CLOSE_TO_DANGER: f32 = 1.4;
const HIGHEST_JUMP: usize = 8;
const CLOSED: u8 = u8::MAX;
const OPEN: u8 = 2;
const HIGH_IN_THE_AIR: u8 = 6;
const OVER_NOTHING: u8 = 9;
const NEXT_TO_DANGER: u8 = 14;
const FAR: u16 = u16::MAX;
const STEPS_LOOKED_AHEAD: usize = 4;
const NEIGHBORS: [(isize, isize); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Way {
    pub length: f32,
    pub toward: [f32; 2],
}

#[derive(Clone, Debug)]
pub struct Ground {
    costs: Vec<u8>,
    scale: f32,
}

#[derive(Clone, Debug)]
pub struct Field {
    lengths: Vec<u16>,
}

fn at(index: usize, scale: f32) -> Vec3 {
    let (up, along) = (index / ALONG, index % ALONG);
    vec3(0.0, (LOW[0] + (up as f32 + 0.5) * CELL) * scale, (LOW[1] + (along as f32 + 0.5) * CELL) * scale)
}

fn cell_of(place: Vec3, scale: f32) -> usize {
    let part =
        |value: f32, low: f32, count: usize| (((value / scale - low) / CELL).floor().max(0.0) as usize).min(count - 1);
    part(place.y, LOW[0], UP) * ALONG + part(place.z, LOW[1], ALONG)
}

fn neighbors(cell: usize) -> impl Iterator<Item = (usize, bool)> {
    let (up, along) = ((cell / ALONG) as isize, (cell % ALONG) as isize);
    NEIGHBORS.iter().filter_map(move |(by_up, by_along)| {
        let (up, along) = (up + by_up, along + by_along);
        let is_inside = (0..UP as isize).contains(&up) && (0..ALONG as isize).contains(&along);
        is_inside.then(|| (up as usize * ALONG + along as usize, *by_up != 0 && *by_along != 0))
    })
}

impl Ground {
    pub fn of(solids: &[Solid], dangers: &[Solid], scale: f32) -> Self {
        let mut own = Self { costs: vec![OPEN; CELLS], scale };
        for solid in solids {
            own.mark(solid, BODY, |cost, _| *cost = CLOSED);
        }
        own.count_the_air();
        for danger in dangers {
            own.mark(danger, CLOSE_TO_DANGER, |cost, away| {
                let is_closed = *cost == CLOSED || danger.is_on && away <= BODY;
                *cost = if is_closed { CLOSED } else { NEXT_TO_DANGER };
            });
        }
        own
    }

    fn mark(&mut self, solid: &Solid, widest: f32, change: impl Fn(&mut u8, f32)) {
        let (center, reach) = (solid.center(), solid.reach() + widest * self.scale);
        let low = cell_of(center - vec3(0.0, reach, reach), self.scale);
        let high = cell_of(center + vec3(0.0, reach, reach), self.scale);
        for up in low / ALONG..=high / ALONG {
            for along in low % ALONG..=high % ALONG {
                let index = up * ALONG + along;
                let place = at(index, self.scale);
                let away = (solid.nearest_to(place) - place).magnitude() / self.scale;
                if away <= widest {
                    change(&mut self.costs[index], away);
                }
            }
        }
    }

    fn count_the_air(&mut self) {
        for along in 0..ALONG {
            let mut above_ground = None;
            for up in 0..UP {
                let cost = &mut self.costs[up * ALONG + along];
                if *cost == CLOSED {
                    above_ground = Some(0);
                    continue;
                }
                above_ground = above_ground.map(|cells| cells + 1);
                *cost = match above_ground {
                    None => OVER_NOTHING,
                    Some(cells) if cells > HIGHEST_JUMP => HIGH_IN_THE_AIR,
                    Some(_) => OPEN,
                };
            }
        }
    }

    pub fn is_unsafe(&self, place: Vec3) -> bool {
        let cost = self.costs[cell_of(place, self.scale)];
        cost == NEXT_TO_DANGER || cost == OVER_NOTHING
    }

    pub fn field_to(&self, place: Vec3) -> Field {
        const DIAGONAL: u16 = 3;
        const STRAIGHT: u16 = 2;
        const LARGEST_STEP: usize = NEXT_TO_DANGER as usize * DIAGONAL as usize + 1;
        let mut lengths = vec![FAR; CELLS];
        let mut waiting: Vec<Vec<usize>> = vec![vec![]; LARGEST_STEP];
        let start = cell_of(place, self.scale);
        lengths[start] = 0;
        waiting[0].push(start);
        let (mut length, mut left) = (0_usize, 1_usize);
        while left > 0 {
            while let Some(cell) = waiting[length % LARGEST_STEP].pop() {
                left -= 1;
                if usize::from(lengths[cell]) != length {
                    continue;
                }
                for (next, is_diagonal) in neighbors(cell) {
                    let cost = self.costs[next];
                    if cost == CLOSED {
                        continue;
                    }
                    let longer =
                        length + usize::from(cost) * usize::from(if is_diagonal { DIAGONAL } else { STRAIGHT });
                    if longer < usize::from(lengths[next]) {
                        lengths[next] = longer as u16;
                        waiting[longer % LARGEST_STEP].push(next);
                        left += 1;
                    }
                }
            }
            length += 1;
        }
        Field { lengths }
    }

    pub fn way(&self, field: &Field, from: Vec3) -> Option<Way> {
        const OF_ONE_CELL: f32 = 4.0;
        let here = cell_of(from, self.scale);
        let length = |cell: usize| field.lengths[cell];
        let around = std::iter::once(here).chain(neighbors(here).map(|(cell, _)| cell));
        let start = around.min_by_key(|cell| length(*cell)).filter(|cell| length(*cell) != FAR)?;
        let mut ahead = start;
        for _ in 0..STEPS_LOOKED_AHEAD {
            let next = neighbors(ahead).map(|(cell, _)| cell).min_by_key(|cell| length(*cell));
            ahead = next.filter(|next| length(*next) < length(ahead)).unwrap_or(ahead);
        }
        let away = at(ahead, self.scale) - from;
        let distance = away.y.hypot(away.z).max(f32::MIN_POSITIVE);
        Some(Way {
            length: f32::from(length(start)) / OF_ONE_CELL * CELL * self.scale,
            toward: [away.y / distance, away.z / distance],
        })
    }
}

#[cfg(test)]
mod tests {
    use sf_physics::Form;
    use sf_physics::math::{Quat, Transform, Vec3, vec3};

    use super::Ground;
    use crate::view::Solid;

    fn slab(y: f32, z: f32, half: [f32; 2]) -> Solid {
        let place = Transform { position: vec3(0.0, y, z), rotation: Quat::IDENTITY };
        Solid { form: Form::Box { half: vec3(1.0, half[0], half[1]) }, place, velocity: Vec3::ZERO, is_on: true }
    }

    #[test]
    fn the_way_leads_around_a_wall_and_not_through_it() {
        let ground = Ground::of(&[slab(-5.0, 0.0, [0.5, 18.0]), slab(-2.0, 0.0, [2.6, 0.5])], &[], 1.0);
        let field = ground.field_to(vec3(0.0, -3.5, 5.0));
        let way = ground.way(&field, vec3(0.0, -3.5, -2.0)).expect("a way");
        assert!(way.length > 9.0, "longer than the straight line: {way:?}");
        assert!(way.toward[0] > 0.3, "it goes up first: {way:?}");
    }

    #[test]
    fn the_way_keeps_away_from_a_danger_and_a_gap_is_unsafe() {
        let floor = [slab(-5.0, -10.0, [0.5, 8.0]), slab(-5.0, 10.0, [0.5, 8.0])];
        let lava = [slab(-3.5, 8.0, [0.4, 0.4])];
        let ground = Ground::of(&floor, &lava, 1.0);
        assert!(ground.is_unsafe(vec3(0.0, -3.0, 0.0)), "over the gap");
        assert!(ground.is_unsafe(vec3(0.0, -3.5, 7.0)), "beside the lava");
        assert!(!ground.is_unsafe(vec3(0.0, -3.5, -9.0)));
        let field = ground.field_to(vec3(0.0, -3.5, 14.0));
        let way = ground.way(&field, vec3(0.0, -3.5, 5.6)).expect("a way");
        assert!(way.toward[0] > 0.3, "over the lava: {way:?}");
    }
}
