use sf_physics::math::{Vec3, vec3};
use sf_physics::unity::from_euler_degrees;
use sf_unused_scripts::text_examples::matrix::Matrix;
use sf_unused_scripts::ultimate_fracturing::engine::{Color32, Plane, Vec2, Vec4};
use sf_unused_scripts::ultimate_fracturing::vertex_data::{Mesh, VertexData};

use super::{listed, spot};
use crate::answers::{Answers, compare, yes};
use crate::bosses::{share, words};
use crate::dice::Dice;

pub fn mapping(dice: &mut Dice) -> Vec2 {
    let across = share(dice, 16.0);
    [across, share(dice, 7.0)]
}

fn hue(dice: &mut Dice) -> Color32 {
    std::array::from_fn(|_| dice.roll(256) as u8)
}

fn tangent(dice: &mut Dice) -> Vec4 {
    let Vec3 { x, y, z } = spot(dice);
    [x, y, z, dice.of(&[1.0, -1.0])]
}

pub fn maybe<T>(dice: &mut Dice, count: usize, make: impl Fn(&mut Dice) -> T) -> Vec<T> {
    let count = if dice.one_in(3) { 0 } else { count };
    (0..count).map(|_| make(dice)).collect()
}

pub fn some_mesh(dice: &mut Dice, count: usize) -> Mesh {
    Mesh {
        vertices: (0..count).map(|_| spot(dice)).collect(),
        normals: maybe(dice, count, spot),
        tangents: maybe(dice, count, tangent),
        colors32: maybe(dice, count, hue),
        uv: maybe(dice, count, mapping),
        uv2: maybe(dice, count, mapping),
        triangles: vec![],
    }
}

pub fn place(dice: &mut Dice) -> Matrix {
    let position = spot(dice);
    let degrees = [dice.roll(360) as f32, dice.roll(4) as f32 * 90.0, 0.0];
    let mut size = || 1.0 + share(dice, 8.0);
    let (x, y) = (size(), size());
    Matrix::trs(position, from_euler_degrees(degrees), vec3(x, y, size()))
}

pub fn tell_the_vertex(own: &VertexData, told: &mut Answers) {
    let flat = |[x, y]: Vec2| words(vec3(x, y, 0.0));
    let tangent = |[x, y, z, w]: Vec4| format!("{},{w}", words(vec3(x, y, z)));
    let or_none = |own: Option<String>| own.unwrap_or_else(|| "none".into());
    let carried = [
        own.normal.map(words),
        own.tangent.map(tangent),
        own.color32.map(listed),
        own.mapping1.map(flat),
        own.mapping2.map(flat),
    ];
    told.say(format_args!("{} {} {}", own.vertex_hash, words(own.vertex), carried.map(or_none).join(" ")));
}

#[test]
fn a_vertex_carries_what_its_mesh_has() {
    compare("UltimateFracturing.VertexData", |dice, told| {
        dice.roll(1_000_000);
        let mesh = some_mesh(dice, 4);
        let to_world = place(dice);
        let all = VertexData::build_vertex_data_array(&mesh, dice.chance().then_some(&to_world));
        for one in &all {
            tell_the_vertex(one, told);
        }
        let drawn = share(dice, 16.0);
        let between = VertexData::lerp(7, &all[0], &all[1], dice.of(&[0.0, 1.0, drawn]));
        tell_the_vertex(&between, told);
        tell_the_vertex(&all[2].clone(), told);
        let ends = [spot(dice), spot(dice)];
        let plane = Plane::at(spot(dice), spot(dice));
        let clipped = VertexData::clip_against_plane(9, [&all[2], &all[3]], ends, &plane);
        told.say(yes(clipped.is_some()));
        tell_the_vertex(&clipped.unwrap_or_else(|| VertexData::new(9)), told);
    });
}
