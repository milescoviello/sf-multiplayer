use crate::constraint::{Motion, Mover};
use crate::joint::{Drive, Give};
use crate::math::{Mat33, Vec3};
use crate::sse;

#[derive(Clone, Copy, Debug)]
pub struct Row {
    linear: [Vec3; 2],
    turning: [Vec3; 2],
    error: f32,
    target_speed: f32,
    least: f32,
    most: f32,
    drive: Option<Drive>,
    is_inside_limit: bool,
}

#[derive(Clone, Copy, Debug)]
struct SolverRow {
    linear: [Vec3; 2],
    turning: [Vec3; 2],
    turns: [Vec3; 2],
    constant: f32,
    unbiased: f32,
    speed_scale: f32,
    impulse_scale: f32,
    least: f32,
    most: f32,
    impulse: f32,
}

#[derive(Clone, Debug)]
pub struct Rows {
    pub bodies: [Option<usize>; 2],
    inverse_masses: [f32; 2],
    solved: Vec<SolverRow>,
    is_batched: bool,
}

impl Row {
    pub fn turning(axis: Vec3, error: f32) -> Self {
        Self {
            linear: [Vec3::ZERO; 2],
            turning: [axis; 2],
            error,
            target_speed: 0.0,
            least: -f32::MAX,
            most: f32::MAX,
            drive: None,
            is_inside_limit: false,
        }
    }

    pub fn moving(axis: Vec3, arms: [Vec3; 2], error: f32) -> Self {
        Self { linear: [axis; 2], turning: arms.map(|arm| arm.cross(axis)), ..Self::turning(axis, error) }
    }

    #[must_use]
    pub fn limit(self, give: Give) -> Self {
        let Give { spring, damper } = give;
        let drive = give.is_soft().then_some(Drive { spring, damper, most_force: f32::MAX });
        Self { least: 0.0, is_inside_limit: self.error > 0.0, drive, ..self }
    }

    pub fn is_soft(&self) -> bool {
        self.drive.is_some()
    }

    #[must_use]
    pub fn driven(self, drive: Drive) -> Self {
        Self { drive: Some(drive), least: -drive.most_force, most: drive.most_force, ..self }
    }
}

struct Masses {
    inverse: [f32; 2],
    inertia: [Mat33; 2],
}

struct Eliminated {
    row: Row,
    linear: [Vec3; 2],
    turning: [Vec3; 2],
}

impl Masses {
    fn weighted(&self, row: &Row) -> ([Vec3; 2], [Vec3; 2]) {
        let linear = [row.linear[0] * self.inverse[0], row.linear[1] * self.inverse[1]];
        let turning = [sse::times(&self.inertia[0], row.turning[0]), sse::times(&self.inertia[1], row.turning[1])];
        (linear, turning)
    }
}

/// Independent rows can't undo each other's work, so a joint converges in one pass over them.
fn independent(rows: &mut [Row], equalities: usize, masses: &Masses) {
    let mut done: Vec<Eliminated> = Vec::with_capacity(rows.len());
    for (index, row) in rows.iter_mut().enumerate() {
        for before in &done {
            let moving = row.linear[1].multiply(before.linear[1]) + row.linear[0].multiply(before.linear[0]);
            let turning = row.turning[1].multiply(before.turning[1]) + row.turning[0].multiply(before.turning[0]);
            let share = sse::sum(moving + turning);
            for side in 0..2 {
                row.linear[side] -= before.row.linear[side] * share;
                row.turning[side] -= before.row.turning[side] * share;
            }
            row.error -= before.row.error * share;
            row.target_speed -= before.row.target_speed * share;
        }
        if index >= equalities {
            continue;
        }
        let (linear, turning) = masses.weighted(row);
        let moving = row.linear[0].multiply(linear[0]) + row.linear[1].multiply(linear[1]);
        let turned = row.turning[0].multiply(turning[0]) + row.turning[1].multiply(turning[1]);
        let size = sse::sum(moving + turned);
        let scale = if size > 0.0 { 1.0 / size } else { 0.0 };
        done.push(Eliminated {
            row: *row,
            linear: linear.map(|part| part * scale),
            turning: turning.map(|part| part * scale),
        });
    }
}

impl Rows {
    pub fn new(
        bodies: [Option<usize>; 2],
        [a, b]: [&Mover; 2],
        drives: &[Row],
        mut firm: Vec<Row>,
        limits: Vec<Row>,
        seconds: f32,
    ) -> Self {
        let masses =
            Masses { inverse: [a.inverse_mass, b.inverse_mass], inertia: [a.inverse_inertia, b.inverse_inertia] };
        let equalities = firm.len();
        firm.extend(limits);
        let bias_left: Vec<f32> =
            drives.iter().chain(&firm).map(|row| if row.is_inside_limit { row.error } else { 0.0 }).collect();
        independent(&mut firm, equalities, &masses);
        let rows = drives.iter().chain(&firm).zip(bias_left);
        let solved = rows.map(|(row, bias)| solver_row(row, bias, &masses, seconds)).collect();
        Self { bodies, inverse_masses: masses.inverse, solved, is_batched: false }
    }

    pub fn are_none(&self) -> bool {
        self.solved.is_empty()
    }

    #[must_use]
    pub fn batched(self, is_batched: bool) -> Self {
        Self { is_batched, ..self }
    }

    pub fn drop_bias(&mut self) {
        for row in &mut self.solved {
            row.constant = row.unbiased;
        }
    }

    pub fn pull(&self) -> Vec3 {
        self.solved.iter().fold(Vec3::ZERO, |sum, row| sum + row.linear[0] * row.impulse)
    }

    pub fn solve(&mut self, a: &mut Motion, b: &mut Motion) {
        let [mass_a, mass_b] = self.inverse_masses;
        let is_batched = self.is_batched;
        let weighed = |axis: Vec3, mass: f32, change: f32| {
            if is_batched { axis * (change * mass) } else { (axis * mass) * change }
        };
        for row in &mut self.solved {
            let speed = (sse::dot(a.velocity, row.linear[0]) + sse::dot(a.spin, row.turning[0]))
                - (sse::dot(b.velocity, row.linear[1]) + sse::dot(b.spin, row.turning[1]));
            let wanted = row.impulse_scale * row.impulse + (row.speed_scale * speed + row.constant);
            let impulse = row.most.min(row.least.max(wanted));
            let change = impulse - row.impulse;
            row.impulse = impulse;
            a.velocity = weighed(row.linear[0], mass_a, change) + a.velocity;
            b.velocity -= weighed(row.linear[1], mass_b, change);
            a.spin = row.turns[0] * change + a.spin;
            b.spin -= row.turns[1] * change;
        }
    }
}

fn solver_row(row: &Row, bias_left: f32, masses: &Masses, seconds: f32) -> SolverRow {
    let turns = [sse::times(&masses.inertia[0], row.turning[0]), sse::times(&masses.inertia[1], row.turning[1])];
    let response =
        |side: usize| row.linear[side].magnitude_squared() * masses.inverse[side] + row.turning[side].dot(turns[side]);
    let response = response(0) + response(1);
    let scale = if response <= 0.0 { 0.0 } else { 1.0 / response };
    let per_second = 1.0 / seconds;
    let mut made = SolverRow {
        linear: row.linear,
        turning: row.turning,
        turns,
        constant: scale * (row.target_speed - row.error * per_second),
        unbiased: scale * (row.target_speed - bias_left * per_second),
        speed_scale: -scale,
        impulse_scale: 1.0,
        least: row.least,
        most: row.most,
        impulse: 0.0,
    };
    if let Some(drive) = row.drive {
        let stiffness = seconds * seconds * drive.spring + seconds * drive.damper;
        let push = seconds * (drive.damper * row.target_speed - drive.spring * row.error);
        let share = 1.0 / (1.0 + stiffness * response);
        (made.constant, made.unbiased) = (share * push, share * push);
        made.speed_scale = -share * stiffness;
        made.impulse_scale = 1.0 - share;
    }
    made
}
