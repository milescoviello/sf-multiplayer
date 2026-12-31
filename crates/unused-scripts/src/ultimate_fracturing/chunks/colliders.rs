use sf_physics::math::Vec3;

use super::chunk::{Collider, FracturedChunk, Rigidbody, Shape};
use super::concave_collider::{ConcaveColliderInterface, ConvexDecomposition};
use super::fractured_object::FracturedObject;
use crate::ultimate_fracturing::fracture_settings::FractureSettings;
use crate::ultimate_fracturing::fracturer::{Fracturer, Progress};

impl Rigidbody {
    pub(super) const STILL: Self = Self { is_kinematic: true, mass: 1.0, velocity: Vec3::ZERO };
}

impl FracturedChunk {
    fn delete_colliders(&mut self) {
        (self.collider, self.rigidbody) = (None, None);
        self.hulls.clear();
    }

    fn make_a_collider(
        &mut self,
        settings: &FractureSettings,
        hulls: &mut ConcaveColliderInterface<impl ConvexDecomposition>,
    ) {
        const CORNERS: usize = 3;
        self.delete_colliders();
        self.has_concave_collider = false;
        let mut materials = std::mem::take(&mut self.renderer.materials);
        self.mesh.remove_empty_submeshes(&mut materials, &mut self.split_sub_mesh_index);
        self.renderer.materials = materials;
        let is_big = self.volume > settings.min_collider_volume_for_box;
        if is_big && settings.integrate_with_concave_collider {
            self.has_concave_collider = hulls.compute_hull(self, settings) > 0;
        } else if is_big && self.mesh.vertices.len() >= CORNERS {
            self.collider = Some(Collider::trigger(Shape::ConvexMesh));
        }
        if !self.has_concave_collider {
            self.collider.get_or_insert(Collider::trigger(Shape::Box));
        }
        if let Some(collider) = &mut self.collider {
            collider.material = settings.chunk_physic_material;
        }
        self.rigidbody = Some(Rigidbody::STILL);
    }
}

impl Fracturer {
    pub fn compute_chunk_colliders(
        &self,
        object: &mut FracturedObject,
        hulls: &mut ConcaveColliderInterface<impl ConvexDecomposition>,
        progress: Option<Progress>,
    ) {
        self.begin();
        let count = object.chunks.len();
        let settings = object.settings;
        let mut done = 0;
        for chunk in &mut object.chunks {
            if self.is_fracturing_cancelled() {
                break;
            }
            if let Some(progress) = progress {
                let message = format!("Collider {}/{count}", done + 1);
                progress("Computing colliders", &message, done as f32 / count as f32);
            }
            if let Some(chunk) = chunk {
                chunk.make_a_collider(&settings, hulls);
                done += 1;
            }
        }
        if !self.is_fracturing_cancelled() {
            object.compute_chunks_mass(settings.total_mass);
        }
    }

    pub fn delete_chunk_colliders(object: &mut FracturedObject) {
        for chunk in object.chunks.iter_mut().flatten() {
            chunk.delete_colliders();
        }
    }
}
