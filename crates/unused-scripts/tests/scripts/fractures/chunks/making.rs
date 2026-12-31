use std::sync::Mutex;
use std::sync::atomic::Ordering;

use sf_physics::math::{Vec3, vec3};
use sf_physics::unity::{Local, Object, from_euler_degrees, stored_rotation};
use sf_unused_scripts::ultimate_fracturing::chunks::chunk::{FracturedChunk, Look, Renderer, Shape};
use sf_unused_scripts::ultimate_fracturing::chunks::concave_collider::{
    ConvexDecomposition, SConvexDecompositionHullInfo, SConvexDecompositionInfoInOut,
};
use sf_unused_scripts::ultimate_fracturing::chunks::create::Source;
use sf_unused_scripts::ultimate_fracturing::chunks::fractured_object::{EFracturePattern, FracturedObject};
use sf_unused_scripts::ultimate_fracturing::engine::Bounds;
use sf_unused_scripts::ultimate_fracturing::fracture_settings::FractureSettings;
use sf_unused_scripts::ultimate_fracturing::fracturer::{Fracturer, Progress};
use sf_unused_scripts::ultimate_fracturing::mesh_data::{MeshData, Place};
use sf_unused_scripts::ultimate_fracturing::split::SplitOptions;
use sf_unused_scripts::ultimate_fracturing::vertex_data::Mesh;
use sf_unused_scripts::ultimate_fracturing::voronoi::VoronoiCellKey;

use super::Around;
use crate::answers::{compare, yes};
use crate::bosses::{share, word, words};
use crate::dice::Dice;
use crate::fractures::mesh_data::{corner, in_words};
use crate::fractures::split::{grid, listener};
use crate::fractures::vertices::{mapping, maybe};
use crate::fractures::{listed, spot};

const ONE: Vec3 = vec3(1.0, 1.0, 1.0);
const INSIDE: usize = 2;

struct NoLibrary;

impl ConvexDecomposition for NoLibrary {
    fn init(&mut self, _: bool) {}

    fn do_convex_decomposition(
        &mut self,
        _: &SConvexDecompositionInfoInOut,
        _: &[Vec3],
        _: &[i32],
        _: &mut dyn FnMut(&str),
    ) -> Option<i32> {
        None
    }

    fn get_hull(&mut self, _: u32) -> SConvexDecompositionHullInfo {
        SConvexDecompositionHullInfo::default()
    }

    fn close(&mut self) {}
}

fn standing(position: Vec3, degrees: f32, scale: Vec3) -> Object {
    Object::world().holding(Local {
        position,
        rotation: stored_rotation(from_euler_degrees([degrees, 0.0, 0.0])),
        scale,
    })
}

fn solid_mesh(dice: &mut Dice, boxes: u32, sub_meshes: u32) -> Mesh {
    let mut vertices = vec![];
    let mut triangles = vec![vec![]; sub_meshes as usize];
    for _ in 0..boxes {
        let low = grid(dice, 5);
        let size = corner(dice) + ONE * 0.5;
        let place = Place { position: Vec3::ZERO, rotation: from_euler_degrees([0.0; 3]), scale: ONE };
        let made = MeshData::create_box_mesh_data(place, low, low + size);
        let first = vertices.len() as i32;
        triangles[dice.roll(sub_meshes) as usize].extend(made.indices[0].iter().map(|index| first + index));
        vertices.extend(made.vertex_data.iter().map(|own| own.vertex));
    }
    let normals = maybe(dice, vertices.len(), spot);
    let uv = maybe(dice, vertices.len(), mapping);
    Mesh { vertices, normals, uv, triangles, ..Mesh::default() }
}

fn solid(dice: &mut Dice, name: &str) -> Source {
    let layer = 1 + dice.roll(4) as i32;
    let position = grid(dice, 5);
    let degrees = dice.roll(8) as f32 * 45.0;
    let across = dice.of(&[1.0, 2.0]);
    let up = dice.of(&[1.0, 0.5]);
    let object = standing(position, degrees, vec3(across, up, dice.of(&[1.0, 4.0])));
    let boxes = 1 + dice.roll(2);
    let sub_meshes = 1 + dice.roll(2);
    let mesh = solid_mesh(dice, boxes, sub_meshes);
    let shadow_casting_mode = dice.of(&[1, 2]);
    let receive_shadows = dice.chance();
    let lightmap_index = dice.roll(3) as i32;
    let across = share(dice, 4.0);
    let lightmap_scale_offset = [across, share(dice, 3.0), 0.0, 1.0];
    let light_probe_usage = dice.of(&[0, 1]);
    let look = Look { shadow_casting_mode, receive_shadows, lightmap_index, lightmap_scale_offset, light_probe_usage };
    let materials = (0..sub_meshes as usize).map(Some).collect();
    Source {
        name: name.into(),
        object,
        layer,
        mesh: Some(mesh),
        renderer: Some(Renderer { is_enabled: true, is_visible: false, materials, look }),
        combined: None,
        split_sub_mesh_index: None,
        is_active: true,
    }
}

fn whole(dice: &mut Dice) -> FracturedObject {
    let position = grid(dice, 5);
    let mut own = FracturedObject::new("made".into(), standing(position, dice.roll(8) as f32 * 45.0, ONE));
    own.layer = 6;
    own.settings = FractureSettings {
        split_material: dice.of(&[None, Some(0), Some(INSIDE)]),
        generate_islands: dice.chance(),
        generate_chunk_connection_info: !dice.one_in(4),
        random_seed: dice.roll(1000) as i32,
        ..FractureSettings::default()
    };
    own.split_sub_mesh_index = dice.one_in(4).then(|| dice.roll(2) as i32 - 1);
    own
}

fn choose_the_cuts(settings: &mut FractureSettings, dice: &mut Dice) {
    settings.fracture_pattern = dice.of(&[EFracturePattern::Bsp, EFracturePattern::Voronoi]);
    settings.generate_num_chunks = 1 + dice.roll(6) as usize;
    settings.split_regularly = dice.chance();
    settings.splits_world_space = dice.chance();
    settings.split_size_variation = share(dice, 32.0);
    settings.voronoi_multithreading = false;
    settings.voronoi_volume_optimization = dice.one_in(4);
    settings.voronoi_proximity_optimization = dice.chance();
    settings.voronoi_cells_count[0] = dice.roll(3) as i32;
    settings.voronoi_cells_count[1] = 1 + dice.roll(2) as i32;
    settings.voronoi_cells_count[2] = 1 + dice.roll(2) as i32;
    settings.voronoi_cells_size_variation[1] = share(dice, 16.0);
    settings.always_compute_colliders = !dice.one_in(3);
    settings.min_collider_volume_for_box = dice.of(&[1e-5, 0.3]);
    settings.chunk_physic_material = dice.chance().then_some(0);
    settings.total_mass = share(dice, 4.0);
}

#[test]
fn a_mesh_becomes_an_object_of_chunks() {
    compare("UltimateFracturing.Fracturer.FractureToChunks", |dice, told| {
        let around = &mut Around::begin(dice, told);
        let fracturer = Fracturer::default();
        let mut source = solid(around.dice, "source");
        let mut own = whole(around.dice);
        choose_the_cuts(&mut own.settings, around.dice);
        own.start_static = !own.settings.always_compute_colliders || around.dice.chance();
        let center = grid(around.dice, 5);
        let drawn = Bounds { center, extents: corner(around.dice) * 2.0 * 0.5 };
        if around.dice.chance() {
            own.add_support_plane(Some(drawn));
        }
        let stands_on_source = around.dice.chance();
        let cancels = around.dice.one_in(6);
        let heard = Mutex::new(vec![]);
        let listener = listener(&heard, &fracturer, cancels);
        let progress: Option<Progress> =
            if own.settings.fracture_pattern == EFracturePattern::Bsp { Some(&listener) } else { None };
        let is_made =
            fracturer.fracture_to_chunks(&mut own, &mut source, stands_on_source, around, &mut NoLibrary, progress);
        for heard in std::mem::take(&mut *heard.lock().unwrap()) {
            around.say(heard);
        }
        let place = own.object.place();
        let flags = format!("{} {}", yes(is_made), yes(fracturer.is_fracturing_cancelled()));
        let count = own.chunks.len();
        let places = format!("{} {}", words(source.object.place().position), words(place.position));
        let radius = word(own.decompose_radius);
        let active = yes(source.is_active);
        around.say(format_args!("{flags} {count} {active} {radius} {places} {}", in_words(place.rotation)));
        tell_the_made(&own, around);
        if let Some(whole) = &own.single_mesh_object {
            let shown = yes(own.is_using_single_mesh_object_draw);
            around.say(format_args!("{} {} {shown}", whole.name, whole.mesh.vertices.len()));
        }
        Fracturer::delete_chunk_colliders(&mut own);
        let left = own.chunks.iter().flatten().filter(|own| own.collider.is_some() || own.rigidbody.is_some());
        around.say(left.count());
        fracturer.current_shared_face_hash.store(0, Ordering::Relaxed);
    });
}

fn tell_the_made(own: &FracturedObject, around: &mut Around) {
    for chunk in own.chunks.iter().flatten() {
        tell_the_chunk(chunk, around);
    }
}

fn tell_the_chunk(chunk: &FracturedChunk, around: &mut Around) {
    const MATERIALS: [&str; 3] = ["outside0", "outside1", "inside"];
    let Local { position, rotation, scale } = chunk.local;
    let size = if chunk.is_in_the_object { words(scale) } else { "free".into() };
    let place = format!("{} {} {size}", words(position), in_words(rotation));
    let flags = [chunk.is_support_chunk, chunk.is_detached_chunk].map(yes).join(" ");
    let sizes = [chunk.volume, chunk.relative_volume].map(word).join(" ");
    let inside = yes(chunk.is_in_the_object);
    let index = chunk.split_sub_mesh_index;
    around.say(format_args!("{} {} {inside} {place} {index} {flags} {sizes}", chunk.name, chunk.layer));
    let mesh = &chunk.mesh;
    let [vertices, normals] = [&mesh.vertices, &mesh.normals].map(|all| listed(all.iter().map(|one| words(*one))));
    let joined = |all: &Vec<i32>| all.iter().map(ToString::to_string).collect::<Vec<_>>().join("-");
    let triangles = listed(mesh.triangles.iter().map(joined));
    around.say(format_args!("{vertices} {normals} {} {triangles}", mesh.uv.len()));
    let look = chunk.renderer.look;
    let materials = listed(chunk.renderer.materials.iter().map(|own| own.map_or("none", |own| MATERIALS[own])));
    let offset = format!("{} {}", word(look.lightmap_scale_offset[0]), word(look.lightmap_scale_offset[1]));
    let shadows = format!("{} {}", look.shadow_casting_mode, yes(look.receive_shadows));
    let (map, probes) = (look.lightmap_index, look.light_probe_usage);
    around.say(format_args!("{} {materials} {shadows} {map} {offset} {probes}", yes(chunk.renderer.is_enabled)));
    let body = chunk.rigidbody.map(|own| format!("{} {}", yes(own.is_kinematic), word(own.mass)));
    let collider = chunk.collider.map(|own| {
        let shape = if own.shape == Shape::Box { "BoxCollider" } else { "MeshCollider" };
        format!("{shape} {}", yes(own.is_trigger))
    });
    let body = body.unwrap_or_else(|| "no body".into());
    let material = chunk.collider.and_then(|own| own.material).map_or("none", |_| "rubber");
    around.say(format_args!("{body} {} {material}", collider.unwrap_or_else(|| "no collider".into())));
    let beside = chunk.adjacent_chunks.iter().map(|other| format!("{}:{}", other.chunk, word(other.area)));
    let [red, green, blue, _] = chunk.random_material_color.map(word);
    around.say(format_args!("{} {red} {green} {blue}", listed(beside)));
}

#[test]
fn a_plane_makes_chunks_of_an_object() {
    compare("UltimateFracturing.Fracturer.SplitMeshUsingPlane.OfAnObject", |dice, told| {
        let around = &mut Around::begin(dice, told);
        let fracturer = Fracturer::default();
        let mut solid = solid(around.dice, "solid");
        let mut own = whole(around.dice);
        own.source_layer = (!around.dice.chance()).then_some(solid.layer);
        solid.split_sub_mesh_index = around.dice.chance().then(|| around.dice.roll(2) as i32 - 1);
        own.renderer = around.dice.chance().then(|| Renderer {
            is_enabled: true,
            is_visible: false,
            materials: vec![Some(0)],
            look: Look::default(),
        });
        let position = solid.object.place().position + corner(around.dice);
        let plane = standing(position, around.dice.roll(360) as f32, ONE);
        let options = SplitOptions { vertices_are_local: around.dice.chance(), ..SplitOptions::default() };
        let halves = fracturer.split_game_object_using_plane(&solid, &mut own, &options, &plane, around, None);
        let is_split = yes(halves.is_some());
        let [positive, negative] = halves.unwrap_or_default().map(|half| half.len());
        around.say(format_args!("{is_split} {positive} {negative} {}", word(own.decompose_radius)));
        tell_the_made(&own, around);
    });
}

#[test]
fn a_cell_is_known_by_its_place() {
    compare("UltimateFracturing.Fracturer.VoronoiCellKey", |dice, told| {
        let mut key = || {
            let x = dice.roll(2) as i32 - 1;
            let y = dice.roll(2) as i32;
            VoronoiCellKey { x, y, z: dice.roll(2) as i32 }
        };
        let (one, other) = (key(), key());
        told.say(format_args!("{} {} {}", yes(one == other), one.get_hash_code(), other.get_hash_code()));
    });
}
