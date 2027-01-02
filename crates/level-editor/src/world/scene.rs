use std::io;

use sf_maps::UnityRandom;
use sf_maps::assets::DEFAULT_MATERIAL;
use sf_physics::math::{Quat, Transform, Vec3};
use sf_physics::unity::{Local, stored_rotation};

use super::{ONE, Outside, Own, PartKind, Shape, World, special_behaviour};
use crate::editor_system_ui::BackToTheGame;
use crate::scene::{
    Bounds, BoxCollider, Component, ConfigurableJoint, Hit, Kind, Level, Marked, Picture, PropSpecialBehaviour, Ray,
    Scene, Thing,
};

impl PartKind {
    fn is(&self, kind: Kind) -> bool {
        match self {
            Self::Script(_) | Self::MapInfo(_) | Self::NetworkSyncableObject => kind == Kind::Script,
            Self::Collider { .. } => kind == Kind::Collider,
            Self::MeshRenderer(_) | Self::SpriteRenderer(_) | Self::ParticleSystemRenderer | Self::OtherRenderer => {
                kind == Kind::Renderer
            }
            Self::ConfigurableJoint(_) | Self::OtherJoint => kind == Kind::Joint,
            Self::ConstantForce => kind == Kind::ConstantForce,
            Self::Rigidbody => kind == Kind::Rigidbody,
            Self::Camera(_) => false,
        }
    }

    fn is_script(&self, name: &str) -> bool {
        matches!(self, Self::Script(own) if &**own == name)
    }
}

impl<O: Outside> World<O> {
    pub fn is_a_script_on(&self, thing: Thing, name: &str) -> bool {
        self.find_part(thing, |kind| kind.is_script(name)).is_some()
    }

    fn active_parts_below(&self, thing: Thing) -> impl Iterator<Item = (Component, &super::Part)> {
        self.active_things_below(thing).into_iter().flat_map(|below| self.parts_of(below).collect::<Vec<_>>())
    }
}

impl<O: Outside> Scene for World<O> {
    fn create(&mut self, name: &str) -> Thing {
        self.put(Own::new(name))
    }

    fn create_cube(&mut self) -> Thing {
        let mut twins = std::collections::HashMap::new();
        let made = self.twin(self.cube, None, &mut twins);
        let own = self.own_mut(made);
        "Cube".clone_into(&mut own.name);
        own.material = Some(DEFAULT_MATERIAL.into());
        own.local = Local { position: Vec3::ZERO, rotation: Quat::IDENTITY, scale: ONE };
        let boxes = BoxCollider { center: Vec3::ZERO, size: ONE };
        self.set_collider(made, Some(boxes));
        made
    }

    fn copy(&mut self, of: Thing) -> Thing {
        self.copy_with_its_place(of)
    }

    fn copy_at(&mut self, of: Thing, position: Vec3, rotation: Quat) -> Thing {
        let made = self.copy_with_its_place(of);
        let local = &mut self.own_mut(made).local;
        (local.position, local.rotation) = (position, stored_rotation(rotation));
        made
    }

    fn copy_under(&mut self, of: Thing, parent: Thing) -> Thing {
        let made = self.copy_with_its_place(of);
        self.hang(made, parent);
        made
    }

    fn copy_at_under(&mut self, of: Thing, position: Vec3, rotation: Quat, parent: Thing) -> Thing {
        let made = self.copy_under(of, parent);
        self.set_position(made, position);
        self.set_rotation(made, rotation);
        made
    }

    fn destroy(&mut self, thing: Thing) {
        self.doomed.push(thing);
    }

    fn exists(&self, thing: Thing) -> bool {
        !self.own(thing).is_gone
    }

    fn root(&self, thing: Thing) -> Thing {
        self.own(thing).above.map_or(thing, |above| self.root(above))
    }

    fn children(&self, thing: Thing) -> Vec<Thing> {
        self.own(thing).below.clone()
    }

    fn find_below(&self, thing: Thing, name: &str) -> Option<Thing> {
        self.own(thing).below.iter().copied().find(|below| self.own(*below).name == name)
    }

    fn name(&self, thing: Thing) -> String {
        self.own(thing).name.clone()
    }

    fn set_name(&mut self, thing: Thing, name: &str) {
        name.clone_into(&mut self.own_mut(thing).name);
    }

    fn position(&self, thing: Thing) -> Vec3 {
        self.object(thing).place().position
    }

    fn set_position(&mut self, thing: Thing, position: Vec3) {
        self.own_mut(thing).local.position = self.object_above(thing).inverse_point(position);
    }

    fn set_local_position(&mut self, thing: Thing, position: Vec3) {
        self.own_mut(thing).local.position = position;
    }

    fn rotation(&self, thing: Thing) -> Quat {
        self.object(thing).place().rotation
    }

    fn set_rotation(&mut self, thing: Thing, rotation: Quat) {
        let Local { rotation, .. } =
            self.object_above(thing).local(&Transform { rotation, ..Transform::IDENTITY }, ONE);
        self.own_mut(thing).local.rotation = rotation;
    }

    fn local_rotation(&self, thing: Thing) -> Quat {
        self.own(thing).local.rotation
    }

    fn set_local_rotation(&mut self, thing: Thing, rotation: Quat) {
        self.own_mut(thing).local.rotation = stored_rotation(rotation);
    }

    fn local_scale(&self, thing: Thing) -> Vec3 {
        self.own(thing).local.scale
    }

    fn set_local_scale(&mut self, thing: Thing, scale: Vec3) {
        self.own_mut(thing).local.scale = scale;
    }

    fn lossy_scale(&self, thing: Thing) -> Vec3 {
        self.object(thing).scale()
    }

    fn transform_direction(&self, thing: Thing, direction: Vec3) -> Vec3 {
        self.object(thing).turned(direction)
    }

    fn set_parent(&mut self, thing: Thing, parent: Thing) {
        let local = self.object(parent).taking_in(&self.object(thing));
        self.hang(thing, parent);
        self.own_mut(thing).local = local;
    }

    fn set_parent_in_place(&mut self, thing: Thing, parent: Thing) {
        self.hang(thing, parent);
    }

    fn set_active(&mut self, thing: Thing, on: bool) {
        self.own_mut(thing).is_on = on;
        for below in self.all_below(thing) {
            if !self.is_active_in_hierarchy(below) {
                self.own_mut(below).animation.is_playing = false;
            }
        }
    }

    fn is_active_in_hierarchy(&self, thing: Thing) -> bool {
        let own = self.own(thing);
        own.is_on && own.above.is_none_or(|above| self.is_active_in_hierarchy(above))
    }

    fn has_a_renderer(&self, thing: Thing) -> bool {
        self.find_part(thing, |kind| matches!(kind, PartKind::MeshRenderer(_))).is_some()
    }

    fn set_material(&mut self, thing: Thing, material: Option<&str>) {
        self.own_mut(thing).material = material.map(str::to_owned);
    }

    fn collider(&self, thing: Thing) -> Option<BoxCollider> {
        self.box_of(thing).map(|(_, own)| own)
    }

    fn set_collider(&mut self, thing: Thing, collider: Option<BoxCollider>) {
        let Some((part, _)) = self.box_of(thing) else { return };
        match (collider, &mut self.parts[part.0 as usize].kind) {
            (Some(collider), PartKind::Collider { shape, .. }) => *shape = Shape::Box(collider),
            _ => self.destroy_a_component(part),
        }
    }

    fn bounds(&self, thing: Thing) -> Option<Bounds> {
        self.find_part(thing, |kind| matches!(kind, PartKind::Collider { .. })).map(|part| self.bounds_of(part))
    }

    /// A system of particles knows its bounds only after its first update, and the editor asks before that.
    fn bounds_of(&self, component: Component) -> Bounds {
        let part = self.part(component);
        match &part.kind {
            PartKind::Collider { .. } => self.bounds_of_a_collider(part),
            PartKind::MeshRenderer(own) | PartKind::SpriteRenderer(own) => self.bounds_in_the_world(part.of, *own),
            PartKind::ParticleSystemRenderer => Bounds::NOTHING,
            _ => Bounds { center: self.position(part.of), extents: Vec3::ZERO },
        }
    }

    fn add_a_box_collider(&mut self, thing: Thing) {
        let shape = Shape::Box(BoxCollider { center: Vec3::ZERO, size: ONE });
        self.add(thing, PartKind::Collider { shape, is_enabled: true });
    }

    fn is_a_network_object(&self, thing: Thing) -> bool {
        self.is_a_script_on(thing, "NetworkComponentTAG")
    }

    fn enabled_after_a_frame(&self, thing: Thing) -> Option<Thing> {
        self.own(thing).enables_after_a_frame
    }

    fn special_behaviour(&mut self, thing: Thing) -> Option<&mut PropSpecialBehaviour> {
        self.own_mut(thing).behaviour.as_mut()
    }

    fn destroy_the_special_behaviour(&mut self, thing: Thing) {
        let part =
            self.find_part(thing, |kind| matches!(kind, PartKind::Script(name) if special_behaviour(name).is_some()));
        if let Some(part) = part {
            self.destroy_a_component(part);
        }
    }

    fn active_things_below(&self, thing: Thing) -> Vec<Thing> {
        self.all_below(thing).into_iter().filter(|below| self.is_active_in_hierarchy(*below)).collect()
    }

    fn active_components_below(&self, thing: Thing, kind: Kind) -> Vec<Component> {
        self.active_parts_below(thing).filter(|(_, part)| part.kind.is(kind)).map(|(own, _)| own).collect()
    }

    fn is_a_special_behaviour(&self, component: Component) -> bool {
        matches!(&self.part(component).kind, PartKind::Script(name) if special_behaviour(name).is_some())
    }

    fn destroy_a_component(&mut self, component: Component) {
        self.doomed_parts.push(component);
    }

    fn all_marked(&self, mark: Marked) -> Vec<Thing> {
        let is_marked = |kind: &PartKind| match mark {
            Marked::WeaponPickUp => kind.is_script("WeaponPickUp"),
            Marked::RemoveOnLevelChange => kind.is_script("RemoveOnLevelChange"),
            Marked::MapInfo => matches!(kind, PartKind::MapInfo(_)),
        };
        let marked = self.parts.iter().rev().filter(|part| !part.is_gone && is_marked(&part.kind));
        marked.map(|part| part.of).filter(|thing| self.is_in_the_scene(*thing)).collect()
    }

    fn configurable_joints_below(&self, thing: Thing) -> Vec<ConfigurableJoint> {
        let joints = self.active_parts_below(thing).filter_map(|(component, part)| {
            let PartKind::ConfigurableJoint(joint) = &part.kind else { return None };
            let [anchor, axis] = [joint.anchor, joint.axis].map(Vec3::from_array);
            Some(ConfigurableJoint { component, thing: part.of, anchor, axis })
        });
        joints.collect()
    }

    fn set_configurable_joint(&mut self, joint: Component, connected_anchor: Vec3, axis: Vec3) {
        if let PartKind::ConfigurableJoint(own) = &mut self.parts[joint.0 as usize].kind {
            (own.connected_anchor, own.axis) = (connected_anchor.to_array(), axis.to_array());
        }
    }

    fn network_syncable_objects_below(&self, thing: Thing) -> Vec<Component> {
        let synced = self.active_parts_below(thing);
        synced.filter(|(_, part)| matches!(part.kind, PartKind::NetworkSyncableObject)).map(|(own, _)| own).collect()
    }

    fn fetch_network_syncable_object(&mut self, thing: Thing) -> Component {
        let is_it = |kind: &PartKind| matches!(kind, PartKind::NetworkSyncableObject);
        self.find_part(thing, is_it).unwrap_or_else(|| {
            self.add(thing, PartKind::NetworkSyncableObject);
            Component(self.parts.len() as u32 - 1)
        })
    }

    fn init_network_index(&mut self, component: Component, index: u16) {
        let thing = self.part(component).of;
        self.outside.init_network_index(thing, index);
        let name = self.own(thing).name.clone();
        self.info(format!("Inited A Runtime Spawned Syncableobject with index: {index} Name: {name}"));
    }

    fn init_ground_weapon_that_stays(&mut self, thing: Thing) {
        self.outside.init_ground_weapon_that_stays(thing);
    }

    fn add_map_info(&mut self, thing: Thing) {
        self.add(thing, PartKind::MapInfo(vec![]));
    }

    fn add_spawn_point_to_the_map_info(&mut self, thing: Thing, point: Thing) {
        let Some(info) = self.find_part(thing, |kind| matches!(kind, PartKind::MapInfo(_))) else { return };
        if let PartKind::MapInfo(points) = &mut self.parts[info.0 as usize].kind {
            points.push(point);
        }
    }

    fn take_local_control(&mut self, thing: Thing) {
        self.outside.take_local_control(thing);
    }

    fn weapon(&self, index: i32) -> Option<Thing> {
        self.weapons.get(&index).copied()
    }

    fn is_animation_playing(&self, thing: Thing) -> bool {
        self.own(thing).animation.is_playing
    }

    fn play_the_animation(&mut self, thing: Thing) {
        self.own_mut(thing).animation.is_playing = true;
    }

    fn set_looping(&mut self, thing: Thing, on: bool) {
        self.own_mut(thing).animation.is_looping = on;
    }

    fn raycast(&self, Ray { origin, direction }: Ray) -> Option<Hit> {
        let met = self.met_by_a_ray(origin, direction).into_iter();
        let (thing, hit) = met.min_by(|(_, one), (_, other)| one.distance.total_cmp(&other.distance))?;
        Some(Hit { thing, point: hit.point, distance: hit.distance })
    }

    fn raycast_all(&self, Ray { origin, direction }: Ray) -> Vec<Thing> {
        self.met_by_a_ray(origin, direction).into_iter().map(|(thing, _)| thing).collect()
    }

    fn box_cast_all(&self, center: Vec3, half: Vec3, direction: Vec3) -> Vec<Thing> {
        self.met_by_a_box(center, half, direction)
    }

    fn screen_to_viewport_point(&self, at: Vec3) -> Vec3 {
        self.seen_at(at)
    }

    fn screen_point_to_ray(&self, at: Vec3) -> Ray {
        self.ray_through_the_screen(at)
    }

    fn world_to_screen_point(&self, at: Vec3) -> Vec3 {
        self.drawn_at(at)
    }

    fn screen_size(&self) -> [i32; 2] {
        self.screen
    }

    fn aspect_of(&self, camera: Thing) -> f32 {
        self.camera(camera).aspect(self.screen)
    }

    fn set_orthographic_size(&mut self, camera: Thing, size: f32) {
        self.camera_mut(camera).half_height = size;
    }

    fn view_of(&self, camera: Thing) -> [f32; 4] {
        self.camera(camera).view
    }

    fn set_view_of(&mut self, camera: Thing, view: [f32; 4]) {
        self.camera_mut(camera).view = view;
    }

    fn photograph(&mut self, camera: Thing) -> Picture {
        let photograph = self.seen_by(camera);
        self.outside.photograph(photograph)
    }

    fn write_scaled(&mut self, path: &str, picture: Picture, size: [i32; 2]) -> io::Result<()> {
        self.outside.write_scaled(path, picture, size)
    }

    fn viewport_to_world_point(&self, at: Vec3) -> Vec3 {
        self.shown_at(at)
    }

    fn backgrounds(&self) -> Vec<(Thing, Vec3)> {
        let all = (0..self.things.len() as u32).map(Thing).filter(|thing| self.is_in_the_scene(*thing));
        all.filter_map(|thing| Some((thing, self.own(thing).start_scale?))).collect()
    }

    fn play_one_shot(&mut self, clip: Option<&str>) {
        self.outside.play_one_shot(clip);
    }

    fn set_preference(&mut self, key: &str, value: i32) {
        self.outside.set_preference(key, value);
    }

    fn unscaled_time(&self) -> f32 {
        self.outside.unscaled_time()
    }

    fn pause_sounds(&mut self, paused: bool) {
        self.outside.pause_sounds(paused);
    }

    fn go_back_to_the_game(&mut self, state: BackToTheGame) {
        self.outside.go_back_to_the_game(state);
    }

    fn set_time_scale(&mut self, scale: f32) {
        self.outside.set_time_scale(scale);
    }

    fn random(&mut self) -> &mut UnityRandom {
        &mut self.random
    }

    fn ticks_now(&self) -> i64 {
        self.outside.ticks_now()
    }

    fn log(&mut self, level: Level, text: String) {
        self.outside.log(level, text);
    }
}
