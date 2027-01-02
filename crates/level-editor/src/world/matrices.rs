use sf_physics::math::{Quat, Transform, Vec3, vec3};

use super::sight::PixelRect;

/// Kept column by column, and every sum in the order of the engine: another one moves a place on the screen by some last
/// digits.
pub type Matrix = [f32; 16];

const AT_THIS_DEPTH: f32 = 0.95;
const NOT_AT_INFINITY: f32 = 1e-7;
const NOT_BESIDE: f32 = 1e-6;
const ROWS: usize = 4;
const COLUMNS: usize = 2 * ROWS;

type Row = [f32; COLUMNS];

fn multiplied(a: &Matrix, b: &Matrix) -> Matrix {
    std::array::from_fn(|cell| {
        let (row, column) = (cell % ROWS, cell / ROWS * ROWS);
        b[column + 1] * a[4 + row] + b[column] * a[row] + b[column + 2] * a[8 + row] + b[column + 3] * a[12 + row]
    })
}

fn without(row: &mut Row, times: f32, other: &Row, columns: std::ops::Range<usize>) {
    for column in columns {
        row[column] -= times * other[column];
    }
}

fn without_unless_zero(row: &mut Row, times: f32, other: &Row) {
    for column in ROWS..COLUMNS {
        if other[column] != 0.0 {
            row[column] -= other[column] * times;
        }
    }
}

fn largest_first(rows: &mut [Row; ROWS], column: usize) {
    for row in (column + 1..ROWS).rev() {
        if rows[row - 1][column].abs() < rows[row][column].abs() {
            rows.swap(row - 1, row);
        }
    }
}

/// `InvertMatrix4x4_Full` of the engine.
fn inverse(own: &Matrix) -> Matrix {
    let mut rows: [Row; ROWS] = std::array::from_fn(|row| {
        std::array::from_fn(|column| {
            if column < ROWS { own[column * ROWS + row] } else { f32::from(u8::from(column - ROWS == row)) }
        })
    });
    for column in 0..2 {
        largest_first(&mut rows, column);
        let first = rows[column];
        for row in &mut rows[column + 1..] {
            let times = row[column] / first[column];
            without(row, times, &first, column + 1..ROWS);
            without_unless_zero(row, times, &first);
        }
    }
    largest_first(&mut rows, 2);
    let [mut a, mut b, mut c, mut d] = rows;
    let times = d[2] / c[2];
    without(&mut d, times, &c, 3..COLUMNS);
    let parts = ROWS..COLUMNS;
    let share = 1.0 / d[3];
    d[parts.clone()].iter_mut().for_each(|part| *part *= share);
    let (share, times) = (1.0 / c[2], c[3]);
    without(&mut c, times, &d, parts.clone());
    c[parts.clone()].iter_mut().for_each(|part| *part *= share);
    for row in [&mut a, &mut b] {
        let times = row[3];
        without(row, times, &d, parts.clone());
        let times = row[2];
        without(row, times, &c, parts.clone());
    }
    let share = 1.0 / b[1];
    b[parts.clone()].iter_mut().for_each(|part| *part *= share);
    let (share, times) = (1.0 / a[0], a[1]);
    without(&mut a, times, &b, parts.clone());
    a[parts].iter_mut().for_each(|part| *part *= share);
    let rows = [a, b, c, d];
    std::array::from_fn(|cell| rows[cell % ROWS][ROWS + cell / ROWS])
}

fn camera_from_world(Transform { position, rotation: Quat { x, y, z, w } }: &Transform) -> Matrix {
    let turned = [
        [z * -2.0 * z + y * -2.0 * y + 1.0, z * -2.0 * w + x * 2.0 * y + 0.0, x * 2.0 * z + y * 2.0 * w + 0.0],
        [z * 2.0 * w + y * 2.0 * x + 0.0, z * -2.0 * z + x * -2.0 * x + 1.0, x * -2.0 * w + y * 2.0 * z + 0.0],
        [z * 2.0 * x + y * -2.0 * w + 0.0, z * 2.0 * y + x * 2.0 * w + 0.0, x * -2.0 * x + y * -2.0 * y + 1.0],
    ];
    let [right, up, forward] = turned;
    let moved = |row: usize| -position.z * forward[row] + -position.y * up[row] + -position.x * right[row];
    let own = [
        [right[0], right[1], right[2], 0.0],
        [up[0], up[1], up[2], 0.0],
        [forward[0], forward[1], forward[2], 0.0],
        [moved(0), moved(1), moved(2), 1.0],
    ];
    let looks_back = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
    multiplied(&looks_back, &std::array::from_fn(|cell| own[cell / ROWS][cell % ROWS]))
}

fn clip_from_camera(half_height: f32, aspect: f32, [near, far]: [f32; 2]) -> Matrix {
    let half_width = half_height * aspect;
    let [(left, right), (bottom, top)] = [(-half_width, half_width), (-half_height, half_height)];
    let mut own = [0.0; 16];
    own[0] = 2.0 / (right - left);
    own[5] = 2.0 / (top - bottom);
    own[10] = -2.0 / (far - near);
    own[12] = -((left + right) / (right - left));
    own[13] = -((bottom + top) / (top - bottom));
    own[14] = -((near + far) / (far - near));
    own[15] = 1.0;
    own
}

pub struct Sight {
    pub camera_from_world: Matrix,
    world_from_camera: Matrix,
    clip_from_world: Matrix,
    world_from_clip: Matrix,
    from: [i32; 2],
    size: [i32; 2],
}

fn whole(part: f32) -> i32 {
    let up = part + 0.5;
    (if up < 0.0 { up - 0.999_999_94 } else { up }) as i32
}

impl Sight {
    pub fn of(place: &Transform, half_height: f32, depths: [f32; 2], rect: PixelRect) -> Self {
        let PixelRect { from, size: [width, height] } = rect;
        let camera_from_world = camera_from_world(place);
        let clip_from_world = multiplied(&clip_from_camera(half_height, width / height, depths), &camera_from_world);
        let first = from.map(whole);
        let last = [width + from[0], height + from[1]].map(|end| (end + 0.5) as i32);
        Self {
            camera_from_world,
            world_from_camera: inverse(&camera_from_world),
            world_from_clip: inverse(&clip_from_world),
            clip_from_world,
            from: first,
            size: [last[0] - first[0], last[1] - first[1]],
        }
    }

    fn ahead(&self) -> Vec3 {
        vec3(-self.world_from_camera[8], -self.world_from_camera[9], -self.world_from_camera[10])
    }

    fn eye(&self) -> Vec3 {
        vec3(self.world_from_camera[12], self.world_from_camera[13], self.world_from_camera[14])
    }

    fn depth_of(&self, away: Vec3) -> f32 {
        let ahead = self.ahead();
        ahead.y * away.y + ahead.x * away.x + ahead.z * away.z
    }

    /// The engine finds the place at a fixed depth first and moves it from there to the one that was asked for.
    pub fn behind_the_screen(&self, at: Vec3) -> Vec3 {
        let side = |at: f32, axis: usize| ((at - self.from[axis] as f32) * 2.0) / self.size[axis] as f32 - 1.0;
        let (x, y) = (side(at.x, 0), side(at.y, 1));
        let m = &self.world_from_clip;
        let share = m[3] * x + m[7] * y + m[11] * AT_THIS_DEPTH + m[15];
        if share.abs() <= NOT_AT_INFINITY {
            return Vec3::ZERO;
        }
        let share = 1.0 / share;
        let part = |row: usize| share * (y * m[4 + row] + x * m[row] + m[8 + row] * AT_THIS_DEPTH + m[12 + row]);
        let found = vec3(part(0), part(1), part(2));
        let depth = self.depth_of(found - self.eye());
        if depth.abs() < NOT_BESIDE {
            return Vec3::ZERO;
        }
        found - self.ahead() * (depth - at.z)
    }

    pub fn onto_the_screen(&self, at: Vec3) -> Vec3 {
        let m = &self.clip_from_world;
        let share = at.x * m[3] + at.y * m[7] + at.z * m[11] + m[15];
        if share.abs() <= NOT_AT_INFINITY {
            return Vec3::ZERO;
        }
        let share = 1.0 / share;
        let x = share * (at.y * m[4] + at.x * m[0] + at.z * m[8] + m[12]);
        let y = share * (at.x * m[1] + at.y * m[5] + at.z * m[9] + m[13]);
        let side = |part: f32, axis: usize| (part + 1.0) * self.size[axis] as f32 * 0.5 + self.from[axis] as f32;
        vec3(side(x, 0), side(y, 1), self.depth_of(at - self.eye()))
    }

    pub fn direction(&self) -> Vec3 {
        let ahead = self.ahead();
        let length = (ahead.y * ahead.y + ahead.x * ahead.x + ahead.z * ahead.z).sqrt();
        ahead.map(|part| part / length)
    }
}
