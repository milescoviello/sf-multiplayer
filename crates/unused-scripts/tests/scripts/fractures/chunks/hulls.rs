use sf_physics::math::{Quat, Vec3, vec3};
use sf_physics::unity::{Local, Object};
use sf_unused_scripts::ultimate_fracturing::chunks::chunk::{FracturedChunk, Shape};
use sf_unused_scripts::ultimate_fracturing::chunks::concave_collider::{
    ConcaveColliderInterface, ConvexDecomposition, SConvexDecompositionHullInfo, SConvexDecompositionInfoInOut,
};
use sf_unused_scripts::ultimate_fracturing::chunks::fractured_object::{ECCAlgorithm, FracturedObject};
use sf_unused_scripts::ultimate_fracturing::fracturer::Fracturer;

use super::renderer;
use crate::answers::{compare, yes};
use crate::bosses::{word, words};
use crate::dice::Dice;
use crate::fractures::mesh_data::triangles;
use crate::fractures::vertices::some_mesh;
use crate::fractures::{listed, spot};

const PLACE: Local = Local { position: Vec3::ZERO, rotation: Quat::IDENTITY, scale: vec3(1.0, 1.0, 1.0) };

struct ThrowsDice<'a> {
    dice: &'a mut Dice,
    said: Vec<String>,
}

impl ConvexDecomposition for ThrowsDice<'_> {
    fn init(&mut self, use_multithreading: bool) {
        self.said.push(format!("begins {}", yes(use_multithreading)));
    }

    fn do_convex_decomposition(
        &mut self,
        info: &SConvexDecompositionInfoInOut,
        vertices: &[Vec3],
        triangles: &[i32],
        log: &mut dyn FnMut(&str),
    ) -> Option<i32> {
        let limits = format!("{} {}", info.max_hull_vertices, info.max_hulls);
        let shares = format!("{} {}", word(info.precision), word(info.back_face_distance_factor));
        let ways = [info.normalize_input_mesh, info.use_fast_version].map(|on| u8::from(on).to_string()).join(" ");
        let counts = format!("{} {} {} {}", info.triangle_count, info.vertex_count, vertices.len(), triangles.len());
        self.said.push(format!("{limits} {shares} {} {ways} {counts}", info.legacy_depth));
        if self.dice.chance() {
            log("thinks");
            self.said.push("log thinks".into());
        }
        let hulls = self.dice.roll(5) as i32 - 1;
        (!self.dice.one_in(3)).then_some(hulls)
    }

    fn get_hull(&mut self, _: u32) -> SConvexDecompositionHullInfo {
        let count = 3 + self.dice.roll(2);
        let triangles = self.dice.roll(3);
        if triangles == 0 {
            return SConvexDecompositionHullInfo::default();
        }
        let vertices = (0..count).map(|_| spot(self.dice)).collect();
        let triangles = (0..triangles * 3).map(|_| self.dice.roll(count) as i32).collect();
        SConvexDecompositionHullInfo { vertices, triangles }
    }

    fn close(&mut self) {
        self.said.push("ends".into());
    }
}

fn a_chunk(dice: &mut Dice, number: u32) -> FracturedChunk {
    let count = 4 + dice.roll(3) as usize;
    let mut mesh = some_mesh(dice, count);
    mesh.triangles = dice.some(1, 2, |dice, _| {
        let count = 1 + dice.roll(3);
        triangles(dice, count, 4)
    });
    let mut looks = renderer();
    looks.materials = vec![Some(0); mesh.triangles.len()];
    let mut chunk = FracturedChunk::new(format!("chunk{number}"), mesh, PLACE, looks);
    chunk.volume = dice.of(&[0.0, 1.0]);
    chunk
}

#[test]
fn a_chunk_gets_the_hulls_of_a_library() {
    compare("UltimateFracturing.ConcaveColliderInterface", |dice, told| {
        dice.roll(1_000_000);
        let mut own = FracturedObject::new("made".into(), Object::world().holding(PLACE));
        let settings = &mut own.settings;
        settings.concave_collider_algorithm =
            dice.of(&[ECCAlgorithm::Fast, ECCAlgorithm::Normal, ECCAlgorithm::Legacy]);
        settings.concave_collider_max_hulls = 1 + dice.roll(4) as i32;
        settings.concave_collider_max_hull_vertices = dice.roll(8) as i32;
        settings.concave_collider_legacy_steps = dice.roll(4) as i32;
        settings.integrate_with_concave_collider = true;
        own.chunks = (0..=dice.roll(2)).map(|number| Some(a_chunk(dice, number))).collect();
        let mut library = ThrowsDice { dice, said: vec![] };
        let mut heard = 0;
        let mut hulls = ConcaveColliderInterface { library: &mut library, log: &mut |_| heard += 1 };
        Fracturer::default().compute_chunk_colliders(&mut own, &mut hulls, None);
        let logged = library.said.iter().filter(|said| said.starts_with("log")).count();
        assert_eq!(heard, logged, "what the library logs is heard");
        library.said.iter().for_each(|said| told.say(said));
        for chunk in own.chunks.iter().flatten() {
            let collider = match chunk.collider.map(|collider| collider.shape) {
                None => "none",
                Some(Shape::Box) => "BoxCollider",
                Some(Shape::ConvexMesh | Shape::Hull) => "MeshCollider",
            };
            let mass = word(chunk.rigidbody.expect("every chunk has a body").mass);
            told.say(format_args!("{} {collider} {mass} {}", yes(chunk.has_concave_collider), chunk.hulls.len()));
            for (mesh, collider) in &chunk.hulls {
                let vertices = listed(mesh.vertices.iter().map(|vertex| words(*vertex)));
                let triangles = listed(&mesh.triangles[0]);
                let is_convex = yes(collider.shape == Shape::Hull);
                let is_trigger = yes(collider.is_trigger);
                told.say(format_args!("{vertices} {triangles} {} {is_trigger} {is_convex}", mesh.uv.len()));
            }
        }
    });
}
