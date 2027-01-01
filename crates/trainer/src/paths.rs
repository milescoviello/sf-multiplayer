use std::cell::RefCell;

use sf_physics::math::{Vec3, vec3};

use crate::view::Solid;

const CELL: f32 = 0.6;
const LOW: [f32; 2] = [-13.2, -21.0];
const UP: usize = 46;
const ALONG: usize = 70;
const WIDTH: usize = ALONG + 2;
const CELLS: usize = (UP + 2) * WIDTH;
const BODY: f32 = 0.45;
const CLOSE_TO_DANGER: f32 = 1.4;
const HIGHEST_JUMP: usize = 8;
const CLOSED: u8 = u8::MAX;
const OPEN: u8 = 2;
const BESIDE_A_WALL: u8 = 3;
const HIGH_IN_THE_AIR: u8 = 6;
const UP_WITHOUT_A_WALL: u8 = 20;
const OVER_NOTHING: u8 = 9;
const NEXT_TO_DANGER: u8 = 14;
const FAR: u16 = u16::MAX;
const STEPS_LOOKED_AHEAD: usize = 4;
const A_ROW_AND_A_CELL: usize = WIDTH + 1;
const STRAIGHT_ON: [usize; 4] = [2 * WIDTH + 1, 1, WIDTH + 2, WIDTH];
const ASLANT: [usize; 4] = [2 * WIDTH + 2, 2 * WIDTH, 2, 0];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Way {
    pub length: f32,
    pub toward: [f32; 2],
    pub is_there: bool,
}

#[derive(Clone, Debug)]
pub struct Ground {
    costs: Vec<u8>,
    is_out_of_reach_from_below: Vec<bool>,
    scale: f32,
}

#[derive(Clone, Debug)]
pub struct Field {
    lengths: Vec<u16>,
}

fn at(index: usize, scale: f32) -> Vec3 {
    let (up, along) = (index / WIDTH - 1, index % WIDTH - 1);
    vec3(0.0, (LOW[0] + (up as f32 + 0.5) * CELL) * scale, (LOW[1] + (along as f32 + 0.5) * CELL) * scale)
}

fn cell_of(place: Vec3, scale: f32) -> usize {
    let part =
        |value: f32, low: f32, count: usize| (((value / scale - low) / CELL).floor().max(0.0) as usize).min(count - 1);
    (part(place.y, LOW[0], UP) + 1) * WIDTH + part(place.z, LOW[1], ALONG) + 1
}

fn neighbors(cell: usize) -> impl Iterator<Item = usize> {
    STRAIGHT_ON.iter().chain(&ASLANT).map(move |by| cell + by - A_ROW_AND_A_CELL)
}

impl Ground {
    pub fn of(solids: &[Solid], dangers: &[Solid], scale: f32) -> Self {
        let mut own = Self { costs: vec![CLOSED; CELLS], is_out_of_reach_from_below: vec![], scale };
        for row in own.costs.as_chunks_mut::<WIDTH>().0.iter_mut().skip(1).take(UP) {
            row[1..=ALONG].fill(OPEN);
        }
        for solid in solids {
            own.mark(solid, BODY, |cost, _| *cost = CLOSED);
        }
        own.count_the_air();
        own.count_the_walls();
        let safe = own.costs.clone();
        for danger in dangers {
            own.mark(danger, CLOSE_TO_DANGER, |cost, away| {
                let is_closed = *cost == CLOSED || danger.is_on && away <= BODY;
                *cost = if is_closed { CLOSED } else { NEXT_TO_DANGER };
            });
        }
        own.is_out_of_reach_from_below = own
            .costs
            .iter()
            .zip(safe)
            .map(|(cost, safe)| safe == HIGH_IN_THE_AIR || safe == BESIDE_A_WALL && *cost == NEXT_TO_DANGER)
            .collect();
        own
    }

    fn mark(&mut self, solid: &Solid, widest: f32, change: impl Fn(&mut u8, f32)) {
        let (center, reach) = (solid.center(), solid.reach() + widest * self.scale);
        let low = cell_of(center - vec3(0.0, reach, reach), self.scale);
        let high = cell_of(center + vec3(0.0, reach, reach), self.scale);
        for up in low / WIDTH..=high / WIDTH {
            for along in low % WIDTH..=high % WIDTH {
                let index = up * WIDTH + along;
                let place = at(index, self.scale);
                let away = (solid.nearest_to(place) - place).magnitude() / self.scale;
                if away <= widest {
                    change(&mut self.costs[index], away);
                }
            }
        }
    }

    fn count_the_air(&mut self) {
        for along in 1..=ALONG {
            let mut above_ground = None;
            for up in 1..=UP {
                let cost = &mut self.costs[up * WIDTH + along];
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

    // Jumps off a wall carry a fighter up along it, as high as it goes. Nothing else gets higher than one jump.
    fn count_the_walls(&mut self) {
        for cell in WIDTH..CELLS - WIDTH {
            let is_inside = !matches!(cell % WIDTH, 0 | 1 | ALONG) && cell % WIDTH < ALONG;
            let is_beside = is_inside && (self.costs[cell - 1] == CLOSED || self.costs[cell + 1] == CLOSED);
            if is_beside && self.costs[cell] == HIGH_IN_THE_AIR {
                self.costs[cell] = BESIDE_A_WALL;
            }
        }
    }

    pub fn is_unsafe(&self, place: Vec3) -> bool {
        let cost = self.costs[cell_of(place, self.scale)];
        cost == NEXT_TO_DANGER || cost == OVER_NOTHING
    }

    fn fall_from(&self, place: Vec3) -> Option<Vec<usize>> {
        let start = cell_of(place, self.scale);
        let is_open = |cell: &usize| self.costs[*cell] != CLOSED;
        let fall: Vec<usize> = (0..=start / WIDTH).map(|rows| start - rows * WIDTH).take_while(is_open).collect();
        match fall.last() {
            None => Some(vec![start]),
            Some(last) => (last / WIDTH > 1).then_some(fall),
        }
    }

    pub fn field_to_high_places(&self, sky: f32, along: impl Iterator<Item = f32>) -> Option<Field> {
        const WORTH_THE_WAY_PER_CELL: usize = 6;
        let under_the_ceiling = |along: f32| {
            let start = cell_of(vec3(0.0, sky, along), self.scale);
            let open = (0..start / WIDTH).map(|rows| start - rows * WIDTH).find(|cell| self.costs[*cell] != CLOSED)?;
            self.fall_from(at(open, self.scale))?.last().copied()
        };
        let is_safe = |cell: &usize| !matches!(self.costs[*cell], NEXT_TO_DANGER | OVER_NOTHING);
        let places: Vec<usize> = along.filter_map(under_the_ceiling).filter(is_safe).collect();
        let highest = places.iter().map(|cell| cell / WIDTH).max()?;
        let less_high = |cell: usize| (highest - cell / WIDTH) * WORTH_THE_WAY_PER_CELL;
        Some(self.field_to_any(places.iter().map(|cell| (*cell, less_high(*cell))).collect()))
    }

    pub fn field_to_the_fall(&self, place: Vec3) -> Option<Field> {
        self.fall_from(place).map(|fall| self.field_to_any(fall.into_iter().map(|cell| (cell, 0)).collect()))
    }

    pub fn field_to(&self, place: Vec3) -> Field {
        self.field_to_any(vec![(cell_of(place, self.scale), 0)])
    }

    fn field_to_any(&self, mut goals: Vec<(usize, usize)>) -> Field {
        const DIAGONAL: usize = 3;
        const STRAIGHT: usize = 2;
        const QUEUES: usize = 64;
        const { assert!(UP_WITHOUT_A_WALL as usize * DIAGONAL < QUEUES) };
        thread_local! {
            static QUEUED: RefCell<[Vec<u16>; QUEUES]> = const { RefCell::new([const { Vec::new() }; QUEUES]) };
        }
        let mut lengths = vec![FAR; CELLS];
        goals.sort_by_key(|(_, begins_at)| std::cmp::Reverse(*begins_at));
        QUEUED.with_borrow_mut(|queues| {
            let (mut length, mut last) = (0, 0);
            while length <= last || !goals.is_empty() {
                while let Some((goal, _)) = goals.pop_if(|(_, begins_at)| *begins_at == length) {
                    if length < usize::from(lengths[goal]) {
                        lengths[goal] = length as u16;
                        queues[length % QUEUES].push(goal as u16);
                    }
                }
                while let Some(cell) = queues[length % QUEUES].pop() {
                    let cell = usize::from(cell);
                    if usize::from(lengths[cell]) != length {
                        continue;
                    }
                    let is_high = self.is_out_of_reach_from_below[cell];
                    for (offsets, factor) in [(STRAIGHT_ON, STRAIGHT), (ASLANT, DIAGONAL)] {
                        for by in offsets {
                            let next = cell + by - A_ROW_AND_A_CELL;
                            let cost = self.costs[next];
                            let rises = is_high && by < WIDTH && cost != CLOSED;
                            let cost = if rises { UP_WITHOUT_A_WALL.max(cost) } else { cost };
                            let longer = length + usize::from(cost) * factor;
                            if cost != CLOSED && longer < usize::from(lengths[next]) {
                                lengths[next] = longer as u16;
                                queues[longer % QUEUES].push(next as u16);
                                last = last.max(longer);
                            }
                        }
                    }
                }
                length += 1;
            }
        });
        Field { lengths }
    }

    pub fn way(&self, field: &Field, from: Vec3) -> Option<Way> {
        const OF_ONE_CELL: f32 = 4.0;
        let here = cell_of(from, self.scale);
        let length = |cell: usize| field.lengths[cell];
        let around = std::iter::once(here).chain(neighbors(here));
        let start = around.min_by_key(|cell| length(*cell)).filter(|cell| length(*cell) != FAR)?;
        let mut ahead = start;
        for _ in 0..STEPS_LOOKED_AHEAD {
            let next = neighbors(ahead).min_by_key(|cell| length(*cell));
            ahead = next.filter(|next| length(*next) < length(ahead)).unwrap_or(ahead);
        }
        let away = at(ahead, self.scale) - from;
        let distance = away.y.hypot(away.z).max(f32::MIN_POSITIVE);
        Some(Way {
            length: f32::from(length(start)) / OF_ONE_CELL * CELL * self.scale,
            toward: [away.y / distance, away.z / distance],
            is_there: ahead == start,
        })
    }
}

#[cfg(test)]
mod tests {
    use sf_physics::Form;
    use sf_physics::math::{Quat, Transform, Vec3, vec3};

    use super::{Ground, at};
    use crate::view::Solid;

    fn below(ground: &Ground, place: Vec3) -> Option<Vec3> {
        let landing = *ground.fall_from(place)?.last()?;
        Some(vec3(place.x, at(landing, ground.scale).y, place.z))
    }

    fn slab(y: f32, z: f32, half: [f32; 2]) -> Solid {
        let place = Transform { position: vec3(0.0, y, z), rotation: Quat::IDENTITY };
        Solid {
            form: Form::Box { half: vec3(1.0, half[0], half[1]) },
            place,
            velocity: Vec3::ZERO,
            is_on: true,
            was_at: None,
        }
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
    fn the_way_over_a_high_pillar_begins_at_a_wall_that_can_be_climbed() {
        let room = [slab(-7.0, 0.0, [0.5, 13.0]), slab(0.0, -13.0, [8.0, 0.5]), slab(0.0, 13.0, [8.0, 0.5])];
        let pillar = slab(-3.0, 0.0, [4.0, 0.3]);
        let ground = Ground::of(&[&room[..], std::slice::from_ref(&pillar)].concat(), &[pillar], 1.0);
        let field = ground.field_to(vec3(0.0, -6.0, 8.0));
        let from_the_floor = ground.way(&field, vec3(0.0, -6.0, -8.0)).expect("a way");
        assert!(from_the_floor.toward[1] < -0.3, "to the wall behind: {from_the_floor:?}");
        let on_the_wall = ground.way(&field, vec3(0.0, -2.0, -12.0)).expect("a way");
        assert!(on_the_wall.toward[0] > 0.7, "up along it: {on_the_wall:?}");
    }

    #[test]
    fn a_weapon_in_the_sky_lands_on_the_ground_below_it_or_nowhere() {
        let ground = Ground::of(&[slab(-5.0, -10.0, [0.5, 8.0])], &[], 1.0);
        let landing = below(&ground, vec3(0.0, 11.0, -4.0)).expect("ground");
        assert!((landing.y + 4.0).abs() < 1.0 && (landing.z + 4.0).abs() < 0.01, "{landing:?}");
        assert!(below(&ground, vec3(0.0, 11.0, 8.0)).is_none(), "a gap");
    }

    #[test]
    fn a_high_place_is_worth_a_way_but_not_a_long_one() {
        let floor = |along: f32| slab(-7.0, along, [0.5, 13.0]);
        let ceiling = slab(11.0, 0.0, [1.0, 13.0]);
        let step = slab(-5.5, 3.0, [1.5, 1.5]);
        let ground = Ground::of(&[floor(0.0), ceiling, step], &[], 1.0);
        let field = ground.field_to_high_places(11.0, (0..9).map(|along| along as f32)).expect("places");
        let beside = ground.way(&field, vec3(0.0, -6.0, 0.0)).expect("a way");
        assert!(beside.toward[1] > 0.3 && !beside.is_there, "onto the step: {beside:?}");
        assert!(ground.way(&field, vec3(0.0, -3.4, 3.0)).is_some_and(|way| way.is_there), "on the step");
    }

    #[test]
    fn a_falling_weapon_is_met_in_the_air_from_a_high_place() {
        let (floor, tower) = (slab(-7.0, 0.0, [0.5, 13.0]), slab(-3.5, 3.0, [3.0, 1.5]));
        let ground = Ground::of(&[floor, tower], &[], 1.0);
        let highest = vec3(0.0, 0.0, 3.0);
        let field = ground.field_to_the_fall(vec3(0.0, 9.0, 7.0)).expect("it lands");
        let way = ground.way(&field, highest).expect("a way");
        let landing = below(&ground, vec3(0.0, 9.0, 7.0)).expect("it lands");
        let way_to_the_floor = ground.way(&ground.field_to(landing), highest).expect("a way");
        assert!(way.toward[1] > 0.5 && way.length < 0.8 * way_to_the_floor.length, "{way:?}, not {way_to_the_floor:?}");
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
