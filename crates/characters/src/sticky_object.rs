use serde::{Deserialize, Serialize};
use sf_maps::{CallAction, Part};
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::script::turn_vector;
use sf_physics::unity::{Local, Object, between, stored_rotation};
use sf_physics::{BodyId, BodyReference, Push, Scene};
use sf_stage::{Level, Stage};

use crate::body_part::{BodyPart, Wound};
use crate::devices::{Birth, Source, instantiated_at, parts};
use crate::fighter::Brawl;
use crate::health_handler::DamageType;

const FORWARD: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };
const RIGHT: Vec3 = Vec3 { x: 1.0, y: 0.0, z: 0.0 };

#[derive(Clone, Copy, Debug)]
enum Holder {
    Nothing,
    Player(BodyReference),
    Map { rig: BodyReference, level: u64, node: usize },
    Thing(BodyReference),
}

#[derive(Clone, Copy, Debug)]
enum StickObject {
    There(Transform),
    SwitchedOff,
    Gone,
}

#[derive(Clone, Copy, Debug)]
struct Sticks {
    holder: Holder,
    within: Local,
}

#[derive(Clone, Copy, Debug)]
struct TargetHolder {
    rig: BodyReference,
    controller: usize,
}

#[derive(Clone, Copy, Debug, Default)]
struct AddForceToSticky {
    rig: Option<BodyReference>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct StickyObject {
    stick_object: Option<Sticks>,
    hit_r: Option<BodyReference>,
    target: Option<TargetHolder>,
    add_force: AddForceToSticky,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct SpawnStickyObject {
    pub(crate) sticky_object: usize,
}

impl SpawnStickyObject {
    pub(crate) fn hit(
        self,
        brawl: &mut Brawl,
        stage: &mut Stage,
        place: &Transform,
        (rig, controller): (Option<BodyId>, Option<usize>),
    ) {
        let sticky = StickyObject::stick(brawl, &stage.scene, &instantiated_at(*place), (rig, controller));
        let birth = Birth { awakes: None, sticky: Some(sticky) };
        brawl.make_from(stage, Source::Effect(self.sticky_object), (place.position, *place), None, birth);
    }
}

impl Holder {
    fn of(brawl: &Brawl, scene: &Scene, rig: BodyId) -> Self {
        let reference = scene.reference_to(rig);
        if brawl.owners.contains_key(&rig) {
            return Self::Player(reference);
        }
        let on_a_map = brawl.levels.iter().find_map(|(level, map)| Some((*level, map.node_of(rig)?)));
        on_a_map.map_or(Self::Thing(reference), |(level, node)| Self::Map { rig: reference, level, node })
    }

    fn rig(&self) -> Option<BodyReference> {
        match *self {
            Self::Nothing => None,
            Self::Player(rig) | Self::Map { rig, .. } | Self::Thing(rig) => Some(rig),
        }
    }

    fn object(&self, brawl: &Brawl, scene: &Scene) -> Option<Object> {
        self.rig().map_or_else(|| Some(Object::world()), |rig| brawl.object_of(scene, scene.referred(rig)?))
    }

    fn is_switched_off(&self, brawl: &Brawl) -> bool {
        match self {
            Self::Player(_) => true,
            Self::Map { level, node, .. } => brawl.levels.get(level).is_some_and(|map| !map.is_destroyed(*node)),
            Self::Nothing | Self::Thing(_) => false,
        }
    }
}

impl StickyObject {
    fn stick(
        brawl: &Brawl,
        scene: &Scene,
        place: &Transform,
        (hit_rig, controller): (Option<BodyId>, Option<usize>),
    ) -> Self {
        let holder = hit_rig.map_or(Holder::Nothing, |rig| Holder::of(brawl, scene, rig));
        let object = holder.object(brawl, scene).unwrap_or_else(Object::world);
        let hit_r = holder.rig();
        Self {
            stick_object: Some(Sticks { holder, within: object.local(place, vec3(1.0, 1.0, 1.0)) }),
            hit_r,
            target: hit_r.zip(controller).map(|(rig, controller)| TargetHolder { rig, controller }),
            add_force: AddForceToSticky::default(),
        }
    }

    fn stick_object(&self, brawl: &Brawl, scene: &Scene) -> StickObject {
        let Some(Sticks { holder, within }) = self.stick_object else { return StickObject::Gone };
        match holder.object(brawl, scene) {
            Some(object) => StickObject::There(object.place_of_a_child(within)),
            None if holder.is_switched_off(brawl) => StickObject::SwitchedOff,
            None => StickObject::Gone,
        }
    }

    fn update(&mut self, level: &mut Level, stage: &mut Stage, stick_object: StickObject, seconds: f32) {
        let settings = parts(&level.tree).find_map(|(_, part)| match part {
            Part::StickyObject { ignore_rotation, rotation_speed, offset } => {
                Some((*offset, (!ignore_rotation).then_some(*rotation_speed)))
            }
            _ => None,
        });
        let Some((offset, rotation_speed)) = settings else { return };
        match stick_object {
            StickObject::There(at) => {
                let mut root = level.place_of(0);
                root.position = at.position + RIGHT * offset;
                if let Some(rotation_speed) = rotation_speed {
                    let share = (seconds * rotation_speed).clamp(0.0, 1.0);
                    root.rotation = stored_rotation(between(root.rotation, at.rotation, share));
                }
                level.write(stage, 0, root);
            }
            StickObject::SwitchedOff => level.destroy(0),
            StickObject::Gone => self.stick_object = None,
        }
    }
}

impl AddForceToSticky {
    fn fixed_update(&mut self, scene: &mut Scene, sticky_hit_r: Option<BodyReference>, turn: Quat, force: f32) {
        let Some(rig) = self.rig.and_then(|rig| scene.referred(rig)) else {
            self.rig = sticky_hit_r;
            return;
        };
        scene.bodies[rig].shove(turn_vector(turn, FORWARD) * force, Push::Force);
    }
}

struct DamageEvent {
    damage: f32,
    inverse: bool,
}

impl DamageEvent {
    fn go(&self, brawl: &mut Brawl, stage: &mut Stage, th: &TargetHolder, own: &Transform) {
        let Some(part) = stage.scene.referred(th.rig).filter(|rig| brawl.body_part(*rig).is_some()) else { return };
        let forward = turn_vector(own.rotation, FORWARD);
        let direction = if self.inverse { -forward } else { forward };
        let wound = Wound { damage: self.damage, position: own.position, direction, damager: Some(th.controller) };
        BodyPart::take_damage_with_particle(brawl, stage, part, wound, DamageType::Other);
    }
}

struct ForceEvent {
    force: f32,
    torso_force: f32,
}

impl ForceEvent {
    fn go(&self, brawl: &mut Brawl, scene: &mut Scene, th: &TargetHolder, own: &Transform) {
        let Some(rig) = scene.referred(th.rig) else { return };
        let forward = turn_vector(own.rotation, FORWARD);
        scene.bodies[rig].shove(forward * self.force, Push::Impulse);
        if self.torso_force != 0.0 {
            let owner = brawl.body_part(rig).map(|(owner, _)| owner);
            if let Some(torso) = owner.and_then(|owner| brawl.torso_of(owner)) {
                scene.bodies[torso].shove(forward * self.torso_force, Push::Impulse);
            }
        }
    }
}

impl Brawl {
    pub(crate) fn update_the_sticky_object(&mut self, stage: &mut Stage, id: u64, seconds: f32) {
        let Some(sticky) = self.devices.get(&id).and_then(|device| device.sticky) else { return };
        let stick_object = sticky.stick_object(self, &stage.scene);
        if let Some(device) = self.devices.get_mut(&id)
            && let Some(sticky) = &mut device.sticky
        {
            sticky.update(&mut device.level, stage, stick_object, seconds);
        }
    }

    pub(crate) fn call_the_target(&mut self, stage: &mut Stage, (id, node): (u64, usize), action: CallAction) {
        let Some(device) = self.devices.get(&id) else { return };
        let Some(th) = device.sticky.as_ref().and_then(|sticky| sticky.target) else { return };
        let own = device.level.place_of(node);
        for part in device.level.tree.nodes[node].parts.clone() {
            match (action, part) {
                (CallAction::DamageEvent, Part::DamageEvent { damage, inverse }) => {
                    DamageEvent { damage, inverse }.go(self, stage, &th, &own);
                }
                (CallAction::ForceEvent, Part::ForceEvent { force, torso_force }) => {
                    ForceEvent { force, torso_force }.go(self, &mut stage.scene, &th, &own);
                }
                _ => {}
            }
        }
    }

    pub(crate) fn push_what_it_sticks_to(&mut self, stage: &mut Stage, id: u64) {
        let Some(device) = self.devices.get_mut(&id) else { return };
        let Some(sticky) = device.sticky.as_mut().filter(|sticky| sticky.stick_object.is_some()) else { return };
        let turn = device.level.place_of(0).rotation;
        for (_, part) in parts(&device.level.tree) {
            if let Part::AddForceToSticky { force } = part {
                sticky.add_force.fixed_update(&mut stage.scene, sticky.hit_r, turn, *force);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use sf_maps::{Body, Call, CallAction, Collider, Makes, Node, Part, PhysicsSettings, Shape, Surface, Tree};
    use sf_physics::math::{Quat, Transform, Vec3, vec3};
    use sf_stage::Stage;

    use super::SpawnStickyObject;
    use crate::puppet::{ground, puppet};
    use crate::{Brawl, Limb, MAP, Moment};

    const OFFSET: f32 = 1.0;

    fn alone(position: [f32; 3], parts: Vec<Part>) -> Tree {
        let (rotation, scale) = ([0.0, 0.0, 0.0, 1.0], [1.0; 3]);
        let name = || "Thing".into();
        let (parent, active, layer, file_orders) = (None, true, 0, vec![]);
        let node = Node { name: name(), parent, active, layer, position, rotation, scale, parts, file_orders };
        Tree { name: name(), nodes: vec![node] }
    }

    fn sword() -> Tree {
        let sticky = Part::StickyObject { ignore_rotation: true, rotation_speed: 25.0, offset: OFFSET };
        let hurts = [
            Part::DamageEvent { damage: 25.0, inverse: true },
            Part::ForceEvent { force: -1000.0, torso_force: -1000.0 },
        ];
        let calls = [CallAction::ForceEvent, CallAction::DamageEvent].map(|action| Call { node: 0, action }).into();
        let (seconds, disable_after) = (0.3, f32::MAX);
        let after = Part::TimeEvent { seconds, calls, repeat: false, disable_after, once: false, enabled: true };
        alone([0.0; 3], [sticky, after].into_iter().chain(hurts).collect())
    }

    fn hanging_crate() -> Tree {
        let (mass, drag, angular_drag, gravity, kinematic) = (20.0, 0.0, 0.0, false, true);
        let (file_order, is_smoothed, constraints) = (0, false, 0);
        let body = Body {
            file_order,
            mass,
            drag,
            angular_drag,
            gravity,
            kinematic,
            is_smoothed,
            collides_continuously: false,
            constraints,
        };
        let shape = Shape::Box { center: [0.0; 3], size: [1.0; 3] };
        let (trigger, enabled, surface, hazard) = (false, true, Surface::default(), None);
        let collider = Collider { file_order, shape, trigger, enabled, surface, hazard };
        alone([0.0, 8.0, 10.0], vec![Part::Body(body), Part::Collider(collider)])
    }

    struct Field {
        stage: Stage,
        brawl: Brawl,
    }

    impl Field {
        fn new() -> Self {
            let mut stage = Stage::new(&PhysicsSettings::default());
            stage.add(&ground([0.0, 0.0, 0.0], [10.0, 1.0, 60.0]), None);
            let mut brawl = Brawl::new(puppet().with_makes(Makes { effects: vec![sword()], ..Makes::default() }));
            for along in [0.0, 20.0] {
                brawl.join(&mut stage, vec3(0.0, 2.0, along));
            }
            let mut field = Self { stage, brawl };
            field.pass(60);
            field
        }

        fn pass(&mut self, frames: usize) {
            const MOMENT: Moment = Moment { seconds: 1.0 / 60.0, real_seconds: 1.0 / 60.0 };
            for _ in 0..frames {
                self.brawl.step(&mut self.stage);
                self.brawl.every_frame(&mut self.stage, MOMENT);
            }
        }

        fn stick(&mut self, rig: usize) {
            let place = Transform { position: self.stage.scene.bodies[rig].pose().position, rotation: Quat::IDENTITY };
            let sword = SpawnStickyObject { sticky_object: 0 };
            sword.hit(&mut self.brawl, &mut self.stage, &place, (Some(rig), Some(1)));
        }

        fn sword_at(&self) -> Option<Vec3> {
            self.brawl.devices.values().next().map(|device| device.root().position)
        }
    }

    #[test]
    fn a_sword_that_sticks_hurts_from_behind_after_its_time_for_who_shot_it() {
        let mut field = Field::new();
        let torso = field.brawl.fighters[0].bodies[Limb::Torso as usize];
        field.stick(torso);
        field.pass(10);
        let away = field.sword_at().expect("a sword") - field.stage.scene.bodies[torso].pose().position;
        assert!((away.x - OFFSET).abs() < 0.05 && away.y.abs() + away.z.abs() < 0.05, "{away:?}");
        assert!(field.brawl.fighters[0].health_handler.health > 99.0);
        let before = field.stage.scene.bodies[torso].velocity.z;
        field.pass(12);
        assert!(field.brawl.fighters[0].health_handler.health < 90.0);
        assert_eq!(field.brawl.fighters[0].controller.damager, Some(1));
        assert!(field.stage.scene.bodies[torso].velocity.z < before - 1.0);
    }

    #[test]
    fn a_sword_goes_with_a_player_who_is_switched_off_and_stays_where_a_crate_was() {
        let mut field = Field::new();
        let torso = field.brawl.fighters[0].bodies[Limb::Torso as usize];
        field.stick(torso);
        field.pass(1);
        field.brawl.leave(&mut field.stage, 0);
        field.pass(2);
        assert_eq!(field.sword_at(), None);

        field.brawl.load(&mut field.stage, &hanging_crate());
        let map = field.brawl.levels.get_mut(&MAP).expect("a map");
        let (rig, node) = map.bodies().next().map(|rig| (rig, map.node_of(rig).expect("a node"))).expect("a crate");
        field.stick(rig);
        field.pass(1);
        field.brawl.levels.get_mut(&MAP).expect("a map").destroy(node);
        field.pass(1);
        let there = field.sword_at();
        field.pass(5);
        assert!(there.is_some() && field.sword_at() == there, "{there:?} {:?}", field.sword_at());
    }
}
