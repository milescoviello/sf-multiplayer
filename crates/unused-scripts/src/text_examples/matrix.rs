use sf_physics::math::{Mat33, Quat, Vec3, vec3};
use sf_physics::unity::Object;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Matrix {
    columns: [[f32; 4]; 4],
}

impl Matrix {
    pub fn trs(position: Vec3, q: Quat, scale: Vec3) -> Self {
        let (x, y, z) = (q.x * 2.0, q.y * 2.0, q.z * 2.0);
        let (xx, yy, zz) = (q.x * x, q.y * y, q.z * z);
        let (xy, xz, yz) = (q.x * y, q.x * z, q.y * z);
        let (wx, wy, wz) = (q.w * x, q.w * y, q.w * z);
        let along = |[x, y, z]: [f32; 3], size: f32| [x * size, y * size, z * size, 0.0];
        Self {
            columns: [
                along([1.0 - (yy + zz), xy + wz, xz - wy], scale.x),
                along([xy - wz, 1.0 - (xx + zz), yz + wx], scale.y),
                along([xz + wy, yz - wx, 1.0 - (xx + yy)], scale.z),
                [position.x, position.y, position.z, 1.0],
            ],
        }
    }

    pub fn of(object: &Object) -> Self {
        let (Mat33 { columns: [x, y, z] }, position) = object.matrix_of_looks();
        let column = |side: Vec3, last: f32| [side.x, side.y, side.z, last];
        Self { columns: [column(x, 0.0), column(y, 0.0), column(z, 0.0), column(position, 1.0)] }
    }

    pub fn columns(&self) -> [[f32; 4]; 4] {
        self.columns
    }

    pub fn multiply_point_3x4(&self, point: Vec3) -> Vec3 {
        let [x, y, z] = point.to_array().map(f64::from);
        let row = |row: usize| {
            let [on_x, on_y, on_z, moved] = self.columns.map(|column| f64::from(column[row]));
            (on_x * x + on_y * y + on_z * z + moved) as f32
        };
        vec3(row(0), row(1), row(2))
    }

    pub fn multiply_point(&self, point: Vec3) -> Vec3 {
        let [x, y, z] = point.to_array().map(f64::from);
        let [on_x, on_y, on_z, moved] = self.columns.map(|column| f64::from(column[3]));
        let share = (1.0 / f64::from((on_x * x + on_y * y + on_z * z + moved) as f32)) as f32;
        self.multiply_point_3x4(point) * share
    }

    pub fn multiply_vector(&self, vector: Vec3) -> Vec3 {
        let [x, y, z] = vector.to_array().map(f64::from);
        let row = |row: usize| {
            let [on_x, on_y, on_z, _] = self.columns.map(|column| f64::from(column[row]));
            (on_x * x + on_y * y + on_z * z) as f32
        };
        vec3(row(0), row(1), row(2))
    }

    #[must_use]
    pub fn multiply(&self, other: &Self) -> Self {
        let part = |column: usize, row: usize| {
            let along = |place: usize| f64::from(self.columns[place][row]) * f64::from(other.columns[column][place]);
            (along(0) + along(1) + along(2) + along(3)) as f32
        };
        Self { columns: std::array::from_fn(|column| std::array::from_fn(|row| part(column, row))) }
    }

    #[must_use]
    pub fn inverse(&self) -> Self {
        let mut rows: [[f32; 8]; 4] = std::array::from_fn(|row| {
            std::array::from_fn(|column| match column {
                0..4 => self.columns[column][row],
                _ => f32::from(u8::from(column - 4 == row)),
            })
        });
        for step in 0..4 {
            for row in (step + 1..4).rev() {
                if rows[row][step].abs() > rows[row - 1][step].abs() {
                    rows.swap(row, row - 1);
                }
            }
            if rows[step][step] == 0.0 {
                return Self::default();
            }
            let pivot = rows[step];
            for own in &mut rows[step + 1..] {
                let share = own[step] / pivot[step];
                for (part, other) in own.iter_mut().zip(pivot).skip(step + 1) {
                    *part -= share * other;
                }
            }
        }
        for step in (0..4).rev() {
            let share = 1.0 / rows[step][step];
            rows[step][4..].iter_mut().for_each(|part| *part *= share);
            let pivot = rows[step];
            for own in &mut rows[..step] {
                let share = own[step];
                for (part, other) in own[4..].iter_mut().zip(&pivot[4..]) {
                    *part -= share * other;
                }
            }
        }
        Self { columns: std::array::from_fn(|column| std::array::from_fn(|row| rows[row][4 + column])) }
    }
}
