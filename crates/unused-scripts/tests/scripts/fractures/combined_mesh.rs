use sf_physics::math::{Vec3, vec3};
use sf_physics::unity::{Local, Object, from_euler_degrees, stored_rotation};
use sf_unused_scripts::combined_mesh::{CombinedMesh, EPivotMode, MeshFilter};
use sf_unused_scripts::text_examples::matrix::Matrix;
use sf_unused_scripts::ultimate_fracturing::engine::{Vec2, Vec4};
use sf_unused_scripts::ultimate_fracturing::vertex_data::Mesh;

use super::listed;
use super::mesh_data::{in_words, triangles};
use super::split::grid;
use super::vertices::some_mesh;
use crate::answers::{Answers, compare, yes};
use crate::bosses::words;
use crate::dice::Dice;

const INKS: [&str; 3] = ["ink0", "ink1", "ink2"];
const PIVOTS: [EPivotMode; 6] = [
    EPivotMode::Keep,
    EPivotMode::Center,
    EPivotMode::BottomCenter,
    EPivotMode::TopCenter,
    EPivotMode::Min,
    EPivotMode::Max,
];

fn standing(position: Vec3, degrees: f32, scale: Vec3) -> Object {
    let rotation = stored_rotation(from_euler_degrees([degrees, 0.0, 0.0]));
    Object::world().holding(Local { position, rotation, scale })
}

fn piece(dice: &mut Dice, name: String) -> MeshFilter {
    let (position, degrees) = (grid(dice, 5), dice.roll(8) as f32 * 45.0);
    let (x, y) = (dice.of(&[1.0, 2.0]), dice.of(&[1.0, 0.5]));
    let object = standing(position, degrees, vec3(x, y, dice.of(&[1.0, 4.0])));
    let corners = 3 + dice.roll(3);
    let mut mesh = some_mesh(dice, corners as usize);
    mesh.triangles = dice.some(1, 3, |dice, _| {
        let count = 1 + dice.roll(2);
        triangles(dice, count, corners)
    });
    let is_drawn = !dice.one_in(8);
    let materials = is_drawn.then(|| mesh.triangles.iter().map(|_| dice.of(&INKS).to_owned()).collect());
    MeshFilter { name, object, materials, mesh }
}

fn four([x, y, z, w]: Vec4) -> String {
    format!("{},{:08x}", words(vec3(x, y, z)), w.to_bits())
}

fn beside_each_other(all: impl IntoIterator<Item = String>) -> String {
    all.into_iter().collect::<Vec<_>>().join(" ")
}

fn matrix(own: &Matrix) -> String {
    listed(own.columns().map(four))
}

fn tell(own: &Mesh, told: &mut Answers) {
    let [vertices, normals] =
        [&own.vertices, &own.normals].map(|all| beside_each_other(all.iter().copied().map(words)));
    let tangents = beside_each_other(own.tangents.iter().copied().map(four));
    told.say(format_args!("{vertices} normals {normals} tangents {tangents}"));
    let colors = listed(own.colors32.iter().map(|color| color.map(|part| part.to_string()).join(":")));
    let flat = |[x, y]: &Vec2| words(vec3(*x, *y, 0.0));
    told.say(format_args!("colors {colors} uv {}", beside_each_other(own.uv.iter().chain(&own.uv2).map(flat))));
    for triangles in &own.triangles {
        told.say(format_args!("corners {}", listed(triangles)));
    }
}

#[test]
fn meshes_become_one_with_a_part_for_each_material() {
    compare("CombinedMesh", |dice, told| {
        dice.roll(1_000_000);
        let (position, degrees) = (grid(dice, 5), dice.roll(8) as f32 * 45.0);
        let x = dice.of(&[1.0, 2.0]);
        let object = standing(position, degrees, vec3(x, 1.0, dice.of(&[1.0, 0.5])));
        let (keep_position, pivot_mode) = (dice.chance(), dice.of(&PIVOTS));
        let pieces = dice.some(0, 4, |dice, index| {
            let is_missing = dice.one_in(10);
            (!is_missing).then(|| piece(dice, format!("piece{index}")))
        });
        let mut own = CombinedMesh::new(object, pieces);
        (own.keep_position, own.pivot_mode) = (keep_position, pivot_mode);
        let (is_heard, is_cancelled) = (dice.chance(), dice.one_in(4));
        let told = std::cell::RefCell::new(told);
        let mut progress = |own: &mut CombinedMesh, message: &str, share: f32| {
            told.borrow_mut().say(format_args!("{message} {:08x}", share.to_bits()));
            if is_cancelled && dice.one_in(3) {
                own.cancel_combining();
            }
        };
        let mut warn = |message: &str| told.borrow_mut().say(format_args!("warns {message}"));
        if own.combine(is_heard.then_some(&mut progress as _), &mut warn).is_err() {
            told.borrow_mut().say("nothing to name");
        }
        let told = told.into_inner();
        let place = own.object.place();
        let (cancelled, scale) = (yes(own.combining_cancelled()), words(own.object.own().scale));
        let count = own.object_count();
        told.say(format_args!("{cancelled} {count} {} {} {scale}", words(place.position), in_words(place.rotation)));
        if let Some(combined) = &own.combined {
            told.say(listed(&combined.materials));
            tell(&combined.mesh, told);
        }
        own.transform_obj_info_mesh_vectors_to_local(&standing(Vec3::ZERO, dice.roll(360) as f32, vec3(1.0, 1.0, 1.0)));
        for info in (0..count).map(|index| own.object_info(index)) {
            let Local { position, rotation, scale } = info.local;
            let place = format!("{} {} {}", words(position), in_words(rotation), words(scale));
            told.say(format_args!("{} {place}", listed(&info.materials)));
            told.say(format_args!("{} {}", matrix(&info.mtx_local), matrix(&info.mtx_world)));
            let normals = beside_each_other(info.normals_world.iter().copied().map(words));
            let tangents = beside_each_other(info.tangents_world.iter().copied().map(four));
            told.say(format_args!("world {normals} {tangents}"));
            tell(&info.mesh, told);
        }
    });
}
