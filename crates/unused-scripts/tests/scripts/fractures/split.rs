use std::sync::Mutex;
use std::sync::atomic::Ordering;

use sf_maps::UnityRandom;
use sf_physics::math::{Quat, Vec3, vec3};
use sf_physics::script::turn_vector;
use sf_physics::unity::{from_euler_degrees, stored_rotation};
use sf_unused_scripts::ultimate_fracturing::fracture_settings::FractureSettings;
use sf_unused_scripts::ultimate_fracturing::fracturer::{Fracturer, Progress};
use sf_unused_scripts::ultimate_fracturing::mesh_data::{MeshData, Parts, Place};
use sf_unused_scripts::ultimate_fracturing::mesh_data_connectivity::Face;
use sf_unused_scripts::ultimate_fracturing::planes::get_random_plane_split_matrix;
use sf_unused_scripts::ultimate_fracturing::split::SplitOptions;
use sf_unused_scripts::ultimate_fracturing::vertex_data::VertexData;

use super::connectivity::tell_the_faces;
use super::mesh_data::{corner, flat, tell_the_mesh, triangles, turn};
use super::vertices::{mapping, some_mesh};
use super::{listed, spot};
use crate::answers::{Answers, compare, yes};
use crate::bosses::{share, word, words};
use crate::dice::Dice;

const ONE: Vec3 = vec3(1.0, 1.0, 1.0);

fn fracturer(dice: &mut Dice) -> Fracturer {
    let own = Fracturer::default();
    own.current_shared_face_hash.store(dice.roll(5) as i32, Ordering::Relaxed);
    own
}

#[test]
fn islands_that_touch_are_connected() {
    compare("UltimateFracturing.Fracturer.ComputeIslandsMeshDataConnectivity", |dice, told| {
        dice.roll(1_000_000);
        let fracturer = fracturer(dice);
        let chunk_island_connection_max_distance = dice.of(&[0.02, 0.3]);
        let settings = FractureSettings { chunk_island_connection_max_distance, ..FractureSettings::default() };
        let mut one = flat(dice, 0.5);
        let height = dice.of(&[0.5, 0.51, 0.75]);
        let mut other = flat(dice, height);
        one.place.scale = ONE + corner(dice);
        other.place.scale = one.place.scale;
        let is_connected =
            fracturer.compute_islands_mesh_data_connectivity(&settings, dice.chance(), [&mut one, &mut other]);
        told.say(yes(is_connected));
        tell_the_faces(&one.connectivity, told);
        tell_the_faces(&other.connectivity, told);
        told.say(fracturer.current_shared_face_hash.into_inner());
    });
}

pub fn grid(dice: &mut Dice, sides: u32) -> Vec3 {
    let mut part = || (dice.roll(sides) as f32 - 2.0) * 0.75;
    let (x, y) = (part(), part());
    vec3(x, y, part())
}

fn body(dice: &mut Dice, boxes: usize) -> MeshData {
    let mut vertex_data: Vec<VertexData> = vec![];
    let mut indices = vec![vec![], vec![]];
    for _ in 0..boxes {
        let low = grid(dice, 5);
        let size = corner(dice) + ONE * 0.5;
        let place = Place { position: Vec3::ZERO, rotation: Quat::IDENTITY, scale: ONE };
        let made = MeshData::create_box_mesh_data(place, low, low + size);
        let first = vertex_data.len() as i32;
        indices[dice.roll(2) as usize].extend(made.indices[0].iter().map(|index| first + index));
        vertex_data.extend(made.vertex_data);
    }
    if dice.one_in(3) {
        indices[0].extend(triangles(dice, 3, vertex_data.len() as u32));
    }
    let (has_normals, has_mapping) = (dice.chance(), dice.chance());
    for own in &mut vertex_data {
        let normal = spot(dice);
        own.normal = has_normals.then_some(normal);
        let mapping = mapping(dice);
        own.mapping1 = has_mapping.then_some(mapping);
    }
    let split_close_sub_mesh = dice.of(&[None, Some(0), Some(1)]);
    let position = spot(dice);
    let place = Place { position, rotation: turn(dice), scale: ONE + corner(dice) };
    MeshData::new(Parts { materials: None, indices, vertex_data, split_close_sub_mesh, place }, None, true)
}

fn cut(dice: &mut Dice) -> [Vec3; 3] {
    let is_free = dice.chance();
    let degrees = [0; 3].map(|_| if is_free { dice.roll(360) as f32 } else { dice.roll(8) as f32 * 45.0 });
    let turn = from_euler_degrees(degrees);
    [turn_vector(turn, vec3(0.0, 1.0, 0.0)), turn_vector(turn, vec3(1.0, 0.0, 0.0)), grid(dice, 6)]
}

fn options(dice: &mut Dice) -> SplitOptions {
    SplitOptions {
        force_no_progress_info: dice.one_in(4),
        force_no_island_generation: dice.one_in(4),
        force_no_chunk_connection_info: dice.one_in(4),
        force_no_island_connection_info: dice.one_in(4),
        force_no_cap: dice.one_in(4),
        force_cap_vertex_soup: dice.one_in(4),
        ignore_negative_side: dice.one_in(4),
        vertices_are_local: dice.chance(),
        mesh_connectivity_hash: dice.of(&[None, None, Some(40)]),
    }
}

pub fn listener(heard: &Mutex<Vec<String>>, fracturer: &Fracturer, cancels: bool) -> impl Fn(&str, &str, f32) + Sync {
    move |title, message, share| {
        heard.lock().unwrap().push(format!("{title} {message} {}", word(share)));
        if cancels {
            fracturer.cancel_fracturing();
        }
    }
}

struct Work {
    fracturer: Fracturer,
    settings: FractureSettings,
    options: SplitOptions,
    cancels: bool,
}

impl Work {
    fn halves(&self, own: &MeshData, dice: &mut Dice, told: &mut Answers) -> [Vec<MeshData>; 2] {
        let heard = Mutex::new(vec![]);
        let listener = listener(&heard, &self.fracturer, self.cancels);
        let cut = cut(dice);
        let progress: Option<Progress> = if dice.one_in(3) { None } else { Some(&listener) };
        let halves = self.fracturer.split_mesh_using_plane(own, &self.settings, &self.options, cut, progress);
        heard.lock().unwrap().iter().for_each(|heard| told.say(heard));
        told.say(format_args!("{} {}", yes(halves.is_some()), yes(self.fracturer.is_fracturing_cancelled())));
        let halves = halves.unwrap_or_default();
        for half in &halves {
            told.say(half.len());
            for one in half {
                tell_the_mesh(one, told);
            }
        }
        halves
    }
}

#[test]
fn a_plane_cuts_a_mesh_in_two() {
    compare("UltimateFracturing.Fracturer.SplitMeshUsingPlane", |dice, told| {
        dice.roll(1_000_000);
        let fracturer = fracturer(dice);
        let generate_islands = !dice.one_in(4);
        let generate_chunk_connection_info = !dice.one_in(4);
        let settings =
            FractureSettings { generate_islands, generate_chunk_connection_info, ..FractureSettings::default() };
        let boxes = dice.of(&[1, 2, 3, 12]);
        let own = body(dice, boxes);
        let options = options(dice);
        let work = Work { fracturer, settings, options, cancels: dice.one_in(3) };
        for half in work.halves(&own, dice, told) {
            if !half.is_empty() {
                let next = dice.roll(half.len() as u32) as usize;
                work.halves(&half[next], dice, told);
            }
        }
        told.say(work.fracturer.current_shared_face_hash.into_inner());
    });
}

#[test]
fn a_mesh_is_parted_into_its_islands() {
    compare("UltimateFracturing.Fracturer.ComputeMeshDataIslands", |dice, told| {
        dice.roll(1_000_000);
        let fracturer = fracturer(dice);
        let generate_chunk_connection_info = !dice.one_in(4);
        let settings = FractureSettings { generate_chunk_connection_info, ..FractureSettings::default() };
        let boxes = dice.of(&[1, 2, 3, 5]);
        let mut own = body(dice, boxes);
        if dice.chance() {
            for face_index in 0..4 {
                own.connectivity.notify_new_cap_face(dice.roll(3) as i32, Face { sub_mesh: 0, face_index });
            }
        }
        let vertices_are_local = dice.chance();
        let is_silent = dice.one_in(3);
        let heard = Mutex::new(vec![]);
        let listener = listener(&heard, &fracturer, !is_silent && dice.one_in(3));
        let progress: Option<Progress> = if is_silent { None } else { Some(&listener) };
        let islands = fracturer.compute_mesh_data_islands(&mut own, vertices_are_local, &settings, progress);
        heard.lock().unwrap().iter().for_each(|heard| told.say(heard));
        told.say(islands.len());
        for one in &islands {
            tell_the_mesh(one, told);
        }
        tell_the_faces(&own.connectivity, told);
        told.say(fracturer.current_shared_face_hash.load(Ordering::Relaxed));
    });
}

#[test]
fn a_plane_is_drawn_through_a_mesh() {
    compare("UltimateFracturing.Fracturer.GetRandomPlaneSplitMatrix", |dice, told| {
        let mut random = UnityRandom::new(dice.roll(1_000_000) as i32);
        spot(dice);
        let source = stored_rotation(from_euler_degrees([dice.roll(8) as f32 * 45.0, 0.0, 0.0]));
        let (splits_world_space, split_regularly) = (dice.chance(), dice.one_in(3));
        let split_x = dice.of(&[0.0, 0.3333, 0.7]);
        let split_y = dice.of(&[0.0, 0.3333, 0.7]);
        let split_probability = [split_x, split_y, dice.of(&[0.0, 0.3333])];
        let split_size_variation = share(dice, 16.0);
        let split_variation = std::array::from_fn(|_| share(dice, 16.0));
        let settings = FractureSettings {
            splits_world_space,
            split_regularly,
            split_probability,
            split_size_variation,
            split_variation,
            ..FractureSettings::default()
        };
        let (place, axis) = get_random_plane_split_matrix(&body(dice, 1), &settings, source, &mut random);
        let middle = words(place.multiply_point_3x4(Vec3::ZERO));
        let [up, right] = [vec3(0.0, 1.0, 0.0), vec3(1.0, 0.0, 0.0)].map(|way| words(place.multiply_vector(way)));
        told.say(format_args!("{} {middle} {up} {right}", axis as usize));
    });
}

#[test]
fn a_chunk_drops_its_empty_parts() {
    compare("UltimateFracturing.Fracturer.RemoveEmptySubmeshes", |dice, told| {
        dice.roll(1_000_000);
        let mut split_sub_mesh_index = dice.roll(4) as i32 - 1;
        let mut mesh = some_mesh(dice, 4);
        mesh.triangles = dice.some(1, 4, |dice, _| {
            let count = dice.roll(3);
            triangles(dice, count, 4)
        });
        let mut materials = (0..mesh.triangles.len()).map(Some).collect();
        mesh.remove_empty_submeshes(&mut materials, &mut split_sub_mesh_index);
        let names = materials.iter().flatten().map(|own| format!("material{own}"));
        told.say(format_args!("{split_sub_mesh_index} {}", listed(names)));
        mesh.triangles.iter().for_each(|all| told.say(listed(all)));
    });
}
