use sf_physics::math::Vec3;
use sf_physics::unity::Object;
use sf_unused_scripts::ultimate_fracturing::chunks::breaking::{Other, OtherBody, OtherChunk};
use sf_unused_scripts::ultimate_fracturing::chunks::check_dynamic_collision::CheckDynamicCollision;
use sf_unused_scripts::ultimate_fracturing::chunks::chunk::{Collider, CollisionInfo, RayHit, Shape, chunk_raycast};
use sf_unused_scripts::ultimate_fracturing::chunks::explosion_source::ExplosionSource;
use sf_unused_scripts::ultimate_fracturing::chunks::fractured_object::{
    Blast, BlastWithin, FracturedObject, PrefabInfo,
};
use sf_unused_scripts::ultimate_fracturing::fracture_settings::FractureSettings;
use sf_unused_scripts::ultimate_fracturing::vertex_data::Mesh;

use super::{Around, broken, one_of, tell};
use crate::answers::{compare, yes};
use crate::bosses::{share, word, words};
use crate::dice::Dice;
use crate::fractures::split::grid;
use crate::fractures::{listed, spot};

fn seconds(dice: &mut Dice) -> f32 {
    dice.of(&[1.0 / 64.0, 0.25])
}

fn tell_the_defaults(around: &mut Around) {
    let mut own = FracturedObject::new("new".into(), Object::world());
    let FractureSettings { chunk_connection_min_area, chunk_connection_strength, .. } = own.settings;
    let settings = &own.settings;
    let flags = |all: &[bool]| all.iter().map(|on| yes(*on)).collect::<Vec<_>>().join(" ");
    let shares = |all: &[f32]| all.iter().map(|own| word(*own)).collect::<Vec<_>>().join(" ");
    let connects = flags(&[settings.generate_islands, settings.generate_chunk_connection_info, own.start_static]);
    let reach = settings.chunk_horizontal_radius_support_strength;
    let strength = shares(&[chunk_connection_min_area, chunk_connection_strength, reach]);
    let holds = yes(settings.support_chunks_are_indestructible);
    let (distance, mass) = (settings.chunk_island_connection_max_distance, settings.total_mass);
    let sizes = shares(&[distance, mass, settings.min_collider_volume_for_box, settings.cap_precision_fix]);
    let inverts = yes(settings.invert_cap_normals);
    around.say(format_args!("{connects} {strength} {holds} {sizes} {inverts} {}", settings.fracture_pattern as usize));
    let ways = [
        settings.voronoi_volume_optimization,
        settings.voronoi_proximity_optimization,
        settings.voronoi_multithreading,
    ];
    let counts = settings.voronoi_cells_count.map(|count| count.to_string()).join(" ");
    let variations = shares(&settings.voronoi_cells_size_variation);
    let splits = flags(&[settings.splits_world_space, settings.split_regularly]);
    around.say(format_args!("{} {counts} {variations} {} {splits}", flags(&ways), settings.generate_num_chunks));
    let [chances, variation] = [settings.split_probability, settings.split_variation].map(|all| shares(&all));
    let (size, tiles) = (word(settings.split_size_variation), shares(&settings.split_mapping_tile));
    around.say(format_args!("{chances} {size} {variation} {tiles}"));
    let colliders = flags(&[settings.always_compute_colliders, settings.integrate_with_concave_collider]);
    let hulls = [
        settings.concave_collider_algorithm as i32,
        settings.concave_collider_max_hulls,
        settings.concave_collider_max_hull_vertices,
        settings.concave_collider_legacy_steps,
    ];
    let hulls = hulls.map(|own| own.to_string()).join(" ");
    around.say(format_args!("{} {colliders} {hulls} {}", settings.random_seed, word(own.decompose_radius)));
    let events = &own.events;
    let detach = [events.detach_min_mass, events.detach_min_velocity, events.detach_exit_force];
    let detached = [events.detached_offscreen_life_time, events.detached_min_mass, events.detached_min_velocity];
    let (detach, upwards) = (shares(&detach), word(events.detach_upwards_modifier));
    let (life, detached) = (shares(&events.detached_life_time), shares(&detached));
    let (sounds, prefabs) = (events.detached_max_sounds, events.detached_max_prefabs);
    let explosion = events.explosion_prefabs_instance_count;
    around.say(format_args!("{detach} {upwards} {life} {detached} {sounds} {prefabs} {explosion}"));
    let hue = |color: [f32; 4]| color.map(word).join(",");
    let colors = [FracturedObject::GIZMO_COLOR_SUPPORT, FracturedObject::GIZMO_COLOR_NON_SUPPORT].map(hue);
    around.say(colors.join(" "));
    around.say(format_args!("finds {}", own.gizmos_material()));
    let [first, second] = [0; 2].map(|_| own.gizmos_material().to_owned());
    around.say(format_args!("{first} {second}"));
    own.set_gizmos_material(None);
    around.say(format_args!("finds {}", own.gizmos_material()));
    around.say("yes");
    let PrefabInfo { min_life_time, max_life_time, .. } = PrefabInfo::of(0);
    around.say(shares(&[min_life_time, max_life_time]));
}

#[test]
fn an_object_breaks_into_its_chunks() {
    compare("FracturedObject", |dice, told| {
        let around = &mut Around::begin(dice, told);
        if around.dice.one_in(20) {
            tell_the_defaults(around);
        }
        let mut own = broken(around);
        own.start(around);
        tell(&own, around);
        for _ in 0..8 {
            let action = around.dice.roll(16);
            let position = grid(around.dice, 5);
            let force = share(around.dice, 3.0);
            let radius = share(around.dice, 4.0);
            let chunk = one_of(&own, around.dice);
            let first = around.dice.chance();
            let second = around.dice.chance();
            around.say(action);
            act(&mut own, action, (Blast { position, force }, radius, chunk, [first, second]), around);
            tell(&own, around);
        }
    });
}

type Drawn = (Blast, f32, Option<usize>, [bool; 2]);

fn act(own: &mut FracturedObject, action: u32, (blast, radius, chunk, [first, second]): Drawn, around: &mut Around) {
    let at = blast.position;
    match action {
        0 => own.explode(blast, around),
        1 => {
            let within = BlastWithin {
                blast,
                radius,
                plays_sound: first,
                instances_prefabs: second,
                also_explodes_free: around.dice.chance(),
                checks_structure_integrity_after: around.dice.chance(),
            };
            own.explode_within(within, around);
        }
        2 => own.collapse_chunks(around),
        3 => own.explode_chunks(blast, radius, around),
        4 => {
            let is_reset = own.reset_chunks(around);
            around.say(yes(is_reset));
        }
        5 => own.notify_detach_at(at, first, around),
        6 => {
            if let Some(chunk) = chunk {
                let info = CollisionInfo { chunk, collision_point: at, is_main: first, cancel_collision_event: false };
                own.notify_free_chunk_collision(info, around);
            }
        }
        7 => own.notify_impact(at, around),
        8 => own.mark_non_supported_chunks(),
        9 => own.check_detach_non_supported_chunks(first, around),
        10 => own.set_single_mesh_visibility(first),
        11 => {
            if own.chunks.iter().flatten().count() > 1 {
                own.chunks[chunk.expect("two are left")] = None;
            }
        }
        12 => {
            if first && second {
                own.delete_chunks();
            }
        }
        13 => own.on_create_fractured_object(around),
        14 => {
            let found = own.get_destructible_chunks_in_radius(at, radius, first);
            around.say(listed(found.iter().map(|chunk| format!("chunk{chunk}"))));
        }
        _ => {
            let seconds = seconds(around.dice);
            own.update(seconds, around);
        }
    }
}

fn other(dice: &mut Dice) -> Other {
    let position = grid(dice, 5);
    let body = (!dice.one_in(4)).then(|| {
        let is_kinematic = dice.one_in(3);
        let mass = share(dice, 8.0);
        OtherBody { is_kinematic, mass, velocity: spot(dice), position }
    });
    let chunk = dice.one_in(3).then(|| OtherChunk { is_detached: dice.chance(), is_of_the_same_object: dice.chance() });
    Other { position, chunk, body }
}

fn meeting(dice: &mut Dice) -> (Other, Option<Vec3>, Vec3) {
    let other = other(dice);
    let contact = grid(dice, 5);
    let contact = (!dice.one_in(6)).then_some(contact);
    (other, contact, spot(dice))
}

#[test]
fn a_chunk_is_hit_until_it_breaks_off() {
    compare("FracturedChunk", |dice, told| {
        let around = &mut Around::begin(dice, told);
        let mut own = broken(around);
        own.start(around);
        own.decompose_radius = 1.0 + share(around.dice, 4.0);
        for _ in 0..8 {
            let action = around.dice.roll(9);
            let Some(chunk) = one_of(&own, around.dice) else { break };
            let next = one_of(&own, around.dice).expect("one is left");
            around.say(format_args!("{action} chunk{chunk}"));
            hit(&mut own, action, chunk, next, around);
            let is_there = own.chunks[chunk].is_some();
            let is_connected = is_there && own.chunks[next].is_some() && own.is_connected_to(chunk, next);
            let is_destructible = is_there && own.is_destructible_chunk(chunk);
            around.say(format_args!("{} {}", yes(is_connected), yes(is_destructible)));
            tell(&own, around);
        }
    });
}

fn hit(own: &mut FracturedObject, action: u32, chunk: usize, next: usize, around: &mut Around) {
    match action {
        0 => {
            let other = other(around.dice);
            own.on_trigger_enter(chunk, &other, around);
        }
        1 => {
            let position = grid(around.dice, 5);
            let blast = Blast { position, force: share(around.dice, 3.0) };
            let radius = share(around.dice, 4.0);
            let also_free = around.dice.chance();
            own.impact(chunk, blast, radius, also_free, around);
        }
        2 => {
            if next != chunk {
                own.connect_to(chunk, next, share(around.dice, 16.0));
            }
        }
        3 => own.disconnect_from(chunk, next),
        4 => {
            let radius = own.decompose_radius;
            let chunk = own.chunk_mut(chunk);
            chunk.preview_decomposition_value = share(around.dice, 16.0);
            chunk.update_preview_decomposition_position(Some(radius));
        }
        5 => own.chunk_mut(chunk).reset_chunk(),
        6 => {
            let is_visible = around.dice.one_in(4);
            let seconds = seconds(around.dice);
            let most = own.events.detached_offscreen_life_time;
            own.chunk_mut(chunk).renderer.is_visible = is_visible;
            if own.chunk_mut(chunk).update(seconds, Some(most)) {
                own.chunks[chunk] = None;
            }
        }
        7 => {
            let is_met = around.dice.chance();
            let is_itself = around.dice.chance();
            let mut hit = RayHit { chunk: is_itself.then_some(chunk), chunk_above: Some(chunk) };
            if around.dice.one_in(3) {
                const ANOTHER: usize = usize::MAX;
                hit = RayHit { chunk: other(around.dice).chunk.map(|_| ANOTHER), chunk_above: None };
            }
            let found = chunk_raycast(is_met.then_some(hit));
            around.say(match found {
                None => "nothing".to_owned(),
                Some(usize::MAX) => "other".to_owned(),
                Some(chunk) => format!("chunk{chunk}"),
            });
        }
        _ => {
            let (other, contact, velocity) = meeting(around.dice);
            own.on_collision_enter(chunk, &other, contact, velocity, around);
        }
    }
}

fn tell_the_colliders(own: &mut FracturedObject, around: &mut Around) {
    let is_enabled = own.collider.is_some_and(|collider| collider.is_enabled);
    around.say(format_args!("{} {}", yes(is_enabled), yes(own.is_kinematic == Some(true))));
    for chunk in own.chunks.iter_mut().flatten() {
        let colliders = chunk.colliders_mut().map(|own| [own.is_enabled, own.is_trigger].map(yes).join(":"));
        around.say(listed(colliders));
    }
}

#[test]
fn a_falling_object_breaks_where_it_lands() {
    compare("CheckDynamicCollision", |dice, told| {
        let around = &mut Around::begin(dice, told);
        let mut own = broken(around);
        if around.dice.chance() {
            let collider = Collider { is_trigger: false, ..Collider::trigger(Shape::Box) };
            own.collider = Some(Collider { is_enabled: around.dice.chance(), ..collider });
        }
        if !around.dice.one_in(3) {
            own.is_kinematic = Some(around.dice.one_in(3));
        }
        for chunk in own.chunks.iter_mut().flatten() {
            if around.dice.one_in(3) {
                chunk.hulls.push((Mesh::default(), Collider::trigger(Shape::Hull)));
            }
        }
        let check = own.start(around);
        around.say(yes(check.is_some()));
        CheckDynamicCollision::start(&mut own);
        tell_the_colliders(&mut own, around);
        let meetings = if own.collider.is_some() { 3 } else { 0 };
        for _ in 0..meetings {
            let (other, contact, velocity) = meeting(around.dice);
            let mass = other.body.map(|body| body.mass);
            CheckDynamicCollision::on_collision_enter(&mut own, contact, velocity, mass, around);
            tell(&own, around);
            tell_the_colliders(&mut own, around);
        }
    });
}

#[test]
fn an_explosion_moves_through_an_object() {
    compare("ExplosionSource", |dice, told| {
        let around = &mut Around::begin(dice, told);
        let mut own = broken(around);
        let plain = ExplosionSource::default();
        let sizes = format!("{} {}", word(plain.influence_radius), word(plain.force));
        let flags = [plain.check_structure_integrity, plain.move_manually].map(yes).join(" ");
        around.say(format_args!("{sizes} {flags} {}", word(plain.move_duration)));
        let mut position = grid(around.dice, 5);
        let mut source = ExplosionSource {
            influence_radius: share(around.dice, 4.0),
            force: share(around.dice, 3.0),
            check_structure_integrity: around.dice.chance(),
            move_manually: around.dice.one_in(3),
            path: [grid(around.dice, 5), grid(around.dice, 5)],
            move_duration: 0.5 + share(around.dice, 16.0),
            ..ExplosionSource::default()
        };
        let mut time = seconds(around.dice);
        source.start(time);
        for _ in 0..4 {
            time += seconds(around.dice);
            source.update(&mut position, time, [&mut own], around);
            around.say(words(position));
            tell(&own, around);
        }
    });
}
