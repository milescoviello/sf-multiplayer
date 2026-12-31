use sf_physics::math::{Vec3, vec3};
use sf_physics::unity::{Local, Object, from_euler_degrees, stored_rotation};
use sf_unused_scripts::text_examples::matrix::Matrix;
use sf_unused_scripts::ultimate_fracturing::engine::Bounds;
use sf_unused_scripts::ultimate_fracturing::support_plane::SupportPlane;

use super::mesh_data::{corner, in_words};
use super::{listed, spot};
use crate::answers::{compare, yes};
use crate::bosses::{share, words};
use crate::dice::Dice;

const ONE: Vec3 = vec3(1.0, 1.0, 1.0);

fn stand(dice: &mut Dice, position: Vec3) -> Object {
    let rotation = stored_rotation(from_euler_degrees([dice.roll(8) as f32 * 45.0, 0.0, 0.0]));
    Object::world().holding(Local { position, rotation, scale: ONE })
}

#[test]
fn a_plane_carries_the_chunks_it_meets() {
    compare("UltimateFracturing.SupportPlane", |dice, told| {
        dice.roll(1_000_000);
        let position = spot(dice);
        let fractured = stand(dice, position);
        let center = spot(dice);
        let drawn = Bounds { center, extents: corner(dice) * 2.0 * 0.5 };
        let is_drawn = dice.chance() && dice.chance();
        let own = SupportPlane::new(&fractured, is_drawn.then_some(drawn));
        let flags = [own.gui_expanded, own.gui_show_in_scene].map(yes);
        let place = format!("{} {}", words(own.plane_position), in_words(own.plane_rotation));
        told.say(format_args!("{} {} {} {place} {}", flags[0], own.gui_name, flags[1], words(own.plane_scale)));
        let mesh = &own.plane_mesh;
        let (vertices, normals) = (mesh.vertices.iter().copied().map(words), mesh.normals.iter().copied().map(words));
        let (vertices, normals) = (listed(vertices), listed(normals));
        told.say(format_args!("{vertices} {normals} {} {}", mesh.uv.len(), listed(&mesh.triangles[0])));
        told.say(words(own.get_local_matrix().multiply_point_3x4(ONE)));
        let center = spot(dice);
        let bounds = Bounds { center, extents: (corner(dice) + ONE) * 0.5 };
        let place = fractured.place();
        let to_world = Matrix::trs(place.position, place.rotation, ONE);
        for _ in 0..4 {
            let [x, y, z] = std::array::from_fn(|_| share(dice, 8.0) - 1.0);
            let chunk = stand(dice, position + vec3(x, y, z));
            told.say(yes(own.intersects_with(&to_world, &chunk, &bounds, dice.chance())));
        }
        let ends = SupportPlane::get_bounding_box_segments(&bounds);
        told.say(listed(ends.as_flattened().iter().copied().map(words)));
    });
}
