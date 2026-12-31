use sf_physics::math::{Quat, Vec3, vec3};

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
}
