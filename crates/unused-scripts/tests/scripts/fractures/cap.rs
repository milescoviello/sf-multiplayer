use std::sync::atomic::AtomicI32;

use sf_physics::math::{Quat, Vec3, vec3};
use sf_poly2tri::{P2T, Polygon, PolygonPoint, Triangulatable};
use sf_unused_scripts::text_examples::matrix::Matrix;
use sf_unused_scripts::ultimate_fracturing::cap::{Cap, CapLoop, Side, add_cap_edge, create_indexed_mesh, resolve_cap};
use sf_unused_scripts::ultimate_fracturing::dictionary::Dictionary;
use sf_unused_scripts::ultimate_fracturing::fracture_settings::FractureSettings;
use sf_unused_scripts::ultimate_fracturing::vertex_data::VertexData;

use super::connectivity::{tell_the_faces, tell_the_triangles};
use super::vertices::{place, some_mesh, tell_the_vertex};
use super::{listed, spot};
use crate::answers::{compare, yes};
use crate::bosses::{share, word, words};
use crate::dice::Dice;

const AROUND: [[i8; 2]; 8] = [[1, 0], [1, 1], [0, 1], [-1, 1], [-1, 0], [-1, -1], [0, -1], [1, -1]];

#[test]
fn edges_of_a_break_join_into_loops() {
    compare("UltimateFracturing.Fracturer.ResolveCap", |dice, told| {
        dice.roll(1_000_000);
        let spots: Vec<Vec3> = (0..9).map(|_| spot(dice)).collect();
        let count = dice.roll(12) as usize;
        let corners = dice.of(&[3, 4, 9]);
        let mut edges = Dictionary::default();
        for index in 0..count {
            let mut a = index % 9;
            let group = a / corners * corners;
            let b = if dice.one_in(6) { dice.roll(9) as usize } else { 8.min(group + (a - group + 1) % corners) };
            if dice.one_in(9) {
                a = dice.roll(9) as usize;
            }
            let end = if dice.one_in(9) { a } else { b };
            add_cap_edge(&mut edges, [a, b].map(|hash| hash as i32), [spots[a], spots[end]]);
            told.say("yes");
        }
        for (_, edge) in edges.iter() {
            told.say(format_args!("{} {} {}", edge.hash1, edge.hash2, word(edge.length)));
        }
        let loops = resolve_cap(&edges);
        told.say(yes(loops.is_some()));
        for CapLoop { vertices, hashes } in loops.iter().flatten() {
            told.say(format_args!("{} {}", listed(hashes), listed(vertices.iter().map(|one| words(*one)))));
        }
    });
}

fn around(dice: &mut Dice, plane: &Matrix, middle: Vec3, size: f32) -> Vec<Vec3> {
    let mut own = Vec::new();
    for [x, z] in AROUND {
        if own.len() > 2 && dice.one_in(4) {
            continue;
        }
        let reach = vec3(f32::from(x), 0.0, f32::from(z)) * size;
        own.push(plane.multiply_point_3x4(middle + reach * dice.of(&[1.0, 1.25, 0.7])));
    }
    if dice.chance() {
        own.reverse();
    }
    if dice.one_in(6) {
        own.push(own[dice.roll(own.len() as u32) as usize]);
    }
    own
}

fn some_loops(dice: &mut Dice, plane: &Matrix) -> Vec<CapLoop> {
    let mut all = vec![around(dice, plane, Vec3::ZERO, 4.0)];
    for _ in 0..dice.roll(4) {
        let mut part = || (dice.roll(9) as f32 - 4.0) * 0.75;
        let x = part();
        let middle = vec3(x, 0.0, part());
        let size = dice.of(&[0.5, 1.5]);
        all.push(around(dice, plane, middle, size));
    }
    let mut next = 0..;
    let numbered = |vertices: Vec<Vec3>| CapLoop { hashes: next.by_ref().take(vertices.len()).collect(), vertices };
    all.into_iter().map(numbered).collect()
}

fn known(dice: &mut Dice) -> Vec<VertexData> {
    let count = if dice.one_in(12) { 0 } else { 2 };
    VertexData::build_vertex_data_array(&some_mesh(dice, count), None)
}

#[test]
fn a_break_is_closed_on_both_sides() {
    compare("UltimateFracturing.Fracturer.TriangulateConstrainedDelaunay", |dice, told| {
        dice.roll(1_000_000);
        let next_hash = AtomicI32::new(dice.roll(5) as i32);
        let cap_precision_fix = dice.of(&[0.0, 0.9]);
        let (invert_cap_normals, generate_chunk_connection_info) = (dice.chance(), dice.chance());
        let across = share(dice, 3.0);
        let split_mapping_tile = [across, share(dice, 4.0)];
        let settings = FractureSettings {
            generate_chunk_connection_info,
            cap_precision_fix,
            invert_cap_normals,
            split_mapping_tile,
            ..FractureSettings::default()
        };
        let plane = place(dice);
        let to_local = [place(dice), place(dice)];
        let loops = some_loops(dice, &plane);
        let vertex_data = [known(dice), known(dice)];
        let mut sides = vertex_data.map(|vertex_data| Side { vertex_data, ..Side::default() });
        for side in &mut sides {
            side.indices = (0..2).map(|_| vec![0; dice.roll(2) as usize * 3]).collect();
        }
        let cap = Cap {
            settings: &settings,
            loops: &loops,
            is_vertex_soup: dice.one_in(4),
            connects_faces: dice.chance(),
            mesh_connectivity_hash: dice.of(&[None, Some(40)]),
            split_close_sub_mesh: dice.roll(2) as usize,
            plane,
            to_local,
        };
        cap.triangulate_constrained_delaunay(&mut sides, &next_hash).expect("a loop has three corners");
        for side in &sides {
            side.indices.iter().for_each(|all| told.say(format_args!("indices {}", listed(all))));
            for vertex in &side.vertex_data {
                tell_the_vertex(vertex, told);
            }
            tell_the_triangles(&side.faces, told);
            tell_the_faces(&side.connectivity, told);
        }
        told.say(next_hash.into_inner());
    });
}

#[test]
fn a_filled_loop_becomes_a_mesh() {
    compare("UltimateFracturing.Fracturer.CreateIndexedMesh", |dice, told| {
        dice.roll(1_000_000);
        let stays = Matrix::trs(Vec3::ZERO, Quat::IDENTITY, vec3(1.0, 1.0, 1.0));
        let around = around(dice, &stays, Vec3::ZERO, 2.0);
        let points: Vec<_> = around.iter().map(|one| PolygonPoint::at(f64::from(one.x), f64::from(one.z))).collect();
        let mut polygon = Polygon::new(&points).expect("a loop has three corners");
        P2T::triangulate(&mut polygon).expect("the loop is simple");
        let triangles = polygon.triangles().expect("the loop is filled").expect("the loop is filled");
        let to_world = place(dice);
        let (vertices, indices) =
            create_indexed_mesh(triangles, dice.chance().then_some(&to_world)).expect("a triangle knows its corners");
        told.say(format_args!("{} {}", listed(indices), listed(vertices.iter().map(|one| words(*one)))));
    });
}
