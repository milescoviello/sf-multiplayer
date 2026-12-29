use crate::constraint::Mover;
use crate::four::{AT_ONCE, Four, Four3, Four33, FourMotions};
use crate::joint::{Drive, Give};
use crate::math::Vec3;

#[derive(Clone, Copy, Debug)]
pub struct Row {
    linear: [Vec3; 2],
    turning: [Vec3; 2],
    error: f32,
    error_that_stays: f32,
    target_speed: f32,
    least: f32,
    most: f32,
    drive: Option<Drive>,
}

const NOTHING: Row = Row {
    linear: [Vec3::ZERO; 2],
    turning: [Vec3::ZERO; 2],
    error: 0.0,
    error_that_stays: 0.0,
    target_speed: 0.0,
    least: 0.0,
    most: 0.0,
    drive: None,
};

impl Row {
    pub fn turning(axis: Vec3, error: f32) -> Self {
        Self { turning: [axis; 2], error, least: -f32::MAX, most: f32::MAX, ..NOTHING }
    }

    pub fn moving(axis: Vec3, arms: [Vec3; 2], error: f32) -> Self {
        Self { linear: [axis; 2], turning: arms.map(|arm| arm.cross(axis)), ..Self::turning(axis, error) }
    }

    #[must_use]
    pub fn limit(self, give: Give) -> Self {
        let Give { spring, damper } = give;
        let drive = give.is_soft().then_some(Drive { spring, damper, most_force: f32::MAX });
        Self { least: 0.0, error_that_stays: if self.error > 0.0 { self.error } else { 0.0 }, drive, ..self }
    }

    #[must_use]
    pub fn driven(self, drive: Drive) -> Self {
        Self { drive: Some(drive), least: -drive.most_force, most: drive.most_force, ..self }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Drawn {
    drives: Vec<Row>,
    locks: Vec<Row>,
    limits: Vec<Row>,
}

impl Drawn {
    pub fn clear(&mut self) {
        for rows in [&mut self.drives, &mut self.locks, &mut self.limits] {
            rows.clear();
        }
    }

    pub fn is_empty(&self) -> bool {
        self.drives.is_empty() && self.locks.is_empty() && self.limits.is_empty()
    }

    pub fn drive(&mut self, row: Row) {
        self.drives.push(row);
    }

    pub fn lock(&mut self, row: Row) {
        self.locks.push(row);
    }

    pub fn limit(&mut self, row: Row) {
        let rows = if row.drive.is_some() { &mut self.drives } else { &mut self.limits };
        rows.push(row);
    }

    fn firm(&self, index: usize) -> Option<&Row> {
        self.locks.get(index).or_else(|| self.limits.get(index - self.locks.len()))
    }

    fn firm_count(&self) -> usize {
        self.locks.len() + self.limits.len()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct FourRows {
    linear: [Four3; 2],
    turning: [Four3; 2],
    turns: [Four3; 2],
    error: Four,
    target_speed: Four,
    constant: Four,
    unbiased: Four,
    speed_scale: Four,
    impulse_scale: Four,
    least: Four,
    most: Four,
    impulse: Four,
}

#[derive(Clone, Copy, Debug)]
pub struct Masses {
    inverse: [Four; 2],
    inertia: [Four33; 2],
}

fn both(of: impl Fn(usize) -> Four3) -> [Four3; 2] {
    [of(0), of(1)]
}

impl Masses {
    pub fn of(four: [&[&Mover; 2]; AT_ONCE]) -> Self {
        Self {
            inverse: [0, 1].map(|side| Four::of(four, |movers| movers[side].inverse_mass)),
            inertia: [0, 1].map(|side| Four33::of(four, |movers| &movers[side].inverse_inertia)),
        }
    }

    fn turns(&self, turning: &[Four3; 2]) -> [Four3; 2] {
        both(|side| self.inertia[side].transform(turning[side]))
    }
}

/// Independent rows can't undo each other's work, so a joint converges in one pass over them.
fn independent(rows: &mut [FourRows], equalities: [usize; AT_ONCE], masses: &Masses) {
    const MOST_EQUALITIES: usize = 6;
    let mut eliminated = [[Four3::default(); 4]; MOST_EQUALITIES];
    for index in 0..rows.len() {
        let (done, rest) = rows.split_at_mut(index);
        let row = &mut rest[0];
        for (before, [linear_a, linear_b, turning_a, turning_b]) in done.iter().zip(&eliminated) {
            let moving = row.linear[1].multiply(*linear_b) + row.linear[0].multiply(*linear_a);
            let turning = row.turning[1].multiply(*turning_b) + row.turning[0].multiply(*turning_a);
            let share = (moving + turning).sum();
            row.linear = both(|side| row.linear[side] - before.linear[side] * share);
            row.turning = both(|side| row.turning[side] - before.turning[side] * share);
            row.error = row.error - before.error * share;
            row.target_speed = row.target_speed - before.target_speed * share;
        }
        let is_one = equalities.map(|count| if index < count { 1.0 } else { 0.0 });
        let Some(own) = eliminated.get_mut(index).filter(|_| is_one.contains(&1.0)) else { continue };
        let linear = both(|side| row.linear[side] * masses.inverse[side]);
        let turning = masses.turns(&row.turning);
        let moving = row.linear[0].multiply(linear[0]) + row.linear[1].multiply(linear[1]);
        let turned = row.turning[0].multiply(turning[0]) + row.turning[1].multiply(turning[1]);
        let scale = (moving + turned).sum().one_over_or_nothing() * Four(is_one);
        *own = [linear[0] * scale, linear[1] * scale, turning[0] * scale, turning[1] * scale];
    }
}

pub fn prepare<'a>(drawn: &'a [Drawn; AT_ONCE], masses: &Masses, seconds: f32, found: &mut Vec<FourRows>) {
    let [a, b, c, d] = drawn;
    let most = |count: fn(&Drawn) -> usize| count(a).max(count(b)).max(count(c)).max(count(d));
    for index in 0..most(|drawn| drawn.drives.len()) {
        let own = |drawn: &'a Drawn| drawn.drives.get(index).unwrap_or(&NOTHING);
        found.push(FourRows::of([own(a), own(b), own(c), own(d)]));
        if let Some(row) = found.last_mut() {
            row.drive([own(a), own(b), own(c), own(d)], masses, seconds);
        }
    }
    let start = found.len();
    for index in 0..most(Drawn::firm_count) {
        let own = |drawn: &'a Drawn| drawn.firm(index).unwrap_or(&NOTHING);
        found.push(FourRows::of([own(a), own(b), own(c), own(d)]));
    }
    let firm = &mut found[start..];
    independent(firm, [a.locks.len(), b.locks.len(), c.locks.len(), d.locks.len()], masses);
    for row in firm {
        row.hold(masses, seconds);
    }
}

impl FourRows {
    fn of(own: [&Row; AT_ONCE]) -> Self {
        let nothing = Four::default();
        Self {
            linear: both(|side| Four3::of(own, |row| row.linear[side])),
            turning: both(|side| Four3::of(own, |row| row.turning[side])),
            turns: [Four3::default(); 2],
            error: Four::of(own, |row| row.error),
            target_speed: Four::of(own, |row| row.target_speed),
            constant: nothing,
            unbiased: Four::of(own, |row| row.error_that_stays),
            speed_scale: nothing,
            impulse_scale: Four::all(1.0),
            least: Four::of(own, |row| row.least),
            most: Four::of(own, |row| row.most),
            impulse: nothing,
        }
    }

    fn response(&self, masses: &Masses) -> Four {
        let of = |side: usize| {
            self.linear[side].dot(self.linear[side]) * masses.inverse[side] + self.turning[side].dot(self.turns[side])
        };
        of(0) + of(1)
    }

    fn drive(&mut self, own: [&Row; AT_ONCE], masses: &Masses, seconds: f32) {
        let part = |part: fn(&Drive) -> f32| Four::of(own, |row| row.drive.as_ref().map_or(0.0, part));
        let (spring, damper) = (part(|drive| drive.spring), part(|drive| drive.damper));
        self.turns = masses.turns(&self.turning);
        let (one, seconds) = (Four::all(1.0), Four::all(seconds));
        let stiffness = seconds * seconds * spring + seconds * damper;
        let push = seconds * (damper * self.target_speed - spring * self.error);
        let share = (one + stiffness * self.response(masses)).with(one, |value, one| one / value);
        self.constant = share * push;
        self.unbiased = self.constant;
        self.speed_scale = Four::all(-1.0) * share * stiffness;
        self.impulse_scale = one - share;
    }

    fn hold(&mut self, masses: &Masses, seconds: f32) {
        self.turns = masses.turns(&self.turning);
        let scale = self.response(masses).one_over_or_nothing();
        let per_second = Four::all(1.0 / seconds);
        self.constant = scale * (self.target_speed - self.error * per_second);
        self.unbiased = scale * (self.target_speed - self.unbiased * per_second);
        self.speed_scale = Four::all(-1.0) * scale;
    }

    pub fn drop_bias(&mut self) {
        self.constant = self.unbiased;
    }

    pub fn pull(&self, place: usize) -> Vec3 {
        self.linear[0].at(place) * self.impulse.0[place]
    }

    fn solve(&mut self, a: &mut FourMotions, b: &mut FourMotions, weighed: impl Fn(Four3, Four, usize) -> Four3) {
        let speed = a.speed_along(self.linear[0], self.turning[0]) - b.speed_along(self.linear[1], self.turning[1]);
        let wanted = self.impulse_scale * self.impulse + (self.speed_scale * speed + self.constant);
        let impulse = wanted.at_least(self.least).at_most(self.most);
        let change = impulse - self.impulse;
        self.impulse = impulse;
        a.push(weighed(self.linear[0], change, 0));
        b.push_back(weighed(self.linear[1], change, 1));
        a.turn(self.turns[0] * change);
        b.turn_back(self.turns[1] * change);
    }
}

/// The engine rounds differently when it solves four joints at once.
pub fn solve(rows: &mut [FourRows], masses: &Masses, a: &mut FourMotions, b: &mut FourMotions, is_batch: bool) {
    let inverse = masses.inverse;
    for row in rows {
        if is_batch {
            row.solve(a, b, |axis, change, side| axis * (change * inverse[side]));
        } else {
            row.solve(a, b, |axis, change, side| (axis * inverse[side]) * change);
        }
    }
}
