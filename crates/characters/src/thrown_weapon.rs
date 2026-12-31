use sf_physics::math::{Transform, Vec3, vec3};
use sf_physics::script::{direction, turn_vector};
use sf_physics::unity::{Local, Object, look_along, stored_rotation};
use sf_physics::{BodyId, Push};
use sf_stage::Stage;

use crate::body_part::{BodyPart, Owner, Wound};
use crate::fighter::{Brawl, Event};
use crate::fighting::Fighting;
use crate::health_handler::DamageType;
use crate::{Limb, inside_unit_sphere};

const FORWARD: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };
const RIGHT: Vec3 = Vec3 { x: 1.0, y: 0.0, z: 0.0 };
const UP: Vec3 = Vec3 { x: 0.0, y: 1.0, z: 0.0 };
const UNIT: Vec3 = Vec3 { x: 1.0, y: 1.0, z: 1.0 };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Struck {
    Body(BodyId),
    Part { level: u64, node: usize },
}

impl Struck {
    fn object(self, brawl: &Brawl, stage: &Stage) -> Option<Object> {
        match self {
            Self::Body(body) => Some(Object::alone(&stage.scene.place_of_the_object(body))),
            Self::Part { level, node } => brawl.levels.get(&level).map(|level| level.object_of(node)),
        }
    }

    fn is_active(self, brawl: &Brawl, stage: &Stage) -> bool {
        match self {
            Self::Body(body) => stage.scene.is_here(body),
            Self::Part { level, node } => brawl.levels.get(&level).is_some_and(|level| level.is_active(node)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub point: Vec3,
    pub on: Struck,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Outcome {
    pub is_destroyed: bool,
    pub leaves_a_gun_part_at: Option<Vec3>,
}

const DESTROYED: Outcome = Outcome { is_destroyed: true, leaves_a_gun_part_at: None };

#[derive(Clone, Debug)]
pub struct ThrownWeapon {
    pub pierce: bool,
    pub blinks: bool,
    pub damager: Option<usize>,
    pub weapon_id: usize,
    pub is_removed_on_level_change: bool,
    body: BodyId,
    last_pos: Vec3,
    done: bool,
    has_collision: bool,
    stick_object: Option<(Struck, Local)>,
}

impl ThrownWeapon {
    pub fn start(body: BodyId, weapon_id: usize, damager: Option<usize>, stage: &Stage) -> Self {
        Self {
            pierce: false,
            blinks: false,
            damager,
            weapon_id,
            is_removed_on_level_change: false,
            body,
            last_pos: stage.scene.place_of_the_object(body).position,
            done: false,
            has_collision: false,
            stick_object: None,
        }
    }

    pub fn late_update(
        &mut self,
        brawl: &mut Brawl,
        stage: &mut Stage,
        raycast: impl FnOnce(Vec3, Vec3) -> Option<Hit>,
    ) -> Outcome {
        let there = stage.scene.place_of_the_object(self.body);
        let place = Transform { position: vec3(0.0, there.position.y, there.position.z), ..there };
        self.stand_at(stage, &place);
        if self.done {
            return self.follow(brawl, stage);
        }
        let hit = raycast(place.position, place.position - self.last_pos);
        self.last_pos = place.position;
        hit.map_or_else(Outcome::default, |hit| self.stick(brawl, stage, &place, &hit))
    }

    fn stand_at(&self, stage: &mut Stage, place: &Transform) {
        let own = Object::alone(place);
        stage.scene.place(self.body, &own.pose());
        stage.scene.stored_places.insert(self.body, own.own());
    }

    fn follow(&self, brawl: &Brawl, stage: &mut Stage) -> Outcome {
        let Some((on, own)) = self.stick_object else { return Outcome::default() };
        let Some(holder) = on.object(brawl, stage) else { return Outcome::default() };
        let Transform { position, rotation } = holder.place_of_a_child(own);
        let position = if self.has_collision { position } else { position + RIGHT };
        self.stand_at(stage, &Transform { position, rotation });
        Outcome { is_destroyed: !on.is_active(brawl, stage), ..Outcome::default() }
    }

    fn stick(&mut self, brawl: &mut Brawl, stage: &mut Stage, place: &Transform, hit: &Hit) -> Outcome {
        const SHAKE: f32 = 0.3;
        let velocity = stage.scene.bodies[self.body].velocity;
        if let Some(damager) = self.damager.filter(|_| self.blinks) {
            go(brawl, stage, place.position, damager);
        }
        if self.pierce {
            self.stick_object = pierced(brawl, stage, velocity, hit);
        }
        match hit.on {
            Struck::Body(body) => {
                if self.strike(brawl, stage, (body, velocity), place, hit.point) {
                    return DESTROYED;
                }
            }
            Struck::Part { .. } => self.lie(brawl, stage),
        }
        brawl.shakes.push(direction(velocity) * SHAKE);
        stage.scene.bodies[self.body].is_kinematic = true;
        self.done = true;
        Outcome { is_destroyed: self.blinks || !self.pierce, leaves_a_gun_part_at: (!self.pierce).then_some(hit.point) }
    }

    fn strike(
        &mut self,
        brawl: &mut Brawl,
        stage: &mut Stage,
        (struck, velocity): (BodyId, Vec3),
        place: &Transform,
        point: Vec3,
    ) -> bool {
        const DENTS: f32 = 55.0;
        const DAMAGE: f32 = 55.0;
        const PUSHES: f32 = 100.0;
        brawl.note_who_struck(struck, self.damager);
        brawl.dent(stage, struck, turn_vector(place.rotation, FORWARD) * DENTS);
        if let Some((Owner::Player(owner), _)) = brawl.body_part(struck) {
            let own = &mut brawl.fighters[owner];
            if own.block_handler.guards_against(velocity) && own.block_handler.is_blocking {
                Fighting::pick_up_weapon(own, &brawl.anatomy, stage, self.weapon_id, brawl.delta_time);
                return true;
            }
            self.is_removed_on_level_change = true;
            let wound = Wound { damage: DAMAGE, position: point, direction: velocity, damager: self.damager };
            BodyPart::take_damage_with_particle(brawl, stage, struck, wound, DamageType::Other);
            if let Some(damager) = self.damager {
                brawl.fighters[damager].stats.weapons_thrown += 1;
            }
        }
        stage.scene.bodies[struck].shove(velocity * PUSHES, Push::Impulse);
        false
    }

    fn lie(&mut self, brawl: &mut Brawl, stage: &mut Stage) {
        const LAYER: u8 = 22;
        if let Some(loose) = brawl.loose.get_mut(&self.body) {
            loose.set_layer(stage, LAYER);
            loose.enable_the_colliders(stage);
        }
        self.has_collision = true;
    }
}

fn pierced(brawl: &Brawl, stage: &mut Stage, velocity: Vec3, hit: &Hit) -> Option<(Struck, Local)> {
    const SPREAD: f32 = 0.3;
    const SITS_BEFORE_IT: f32 = 0.2;
    let toward = direction(velocity) + inside_unit_sphere(&mut stage.random) * SPREAD;
    let rotation = stored_rotation(look_along(toward));
    let position = hit.point - turn_vector(rotation, FORWARD) * SITS_BEFORE_IT;
    let holder = hit.on.object(brawl, stage)?;
    Some((hit.on, holder.local(&Transform { position, rotation }, UNIT)))
}

fn go(brawl: &mut Brawl, stage: &mut Stage, at: Vec3, controller: usize) {
    const FARTHEST: f32 = 18.0;
    const HIGHEST: f32 = 10.0;
    if at.z.abs() > FARTHEST || at.y.abs() > HIGHEST {
        return;
    }
    let own = &mut brawl.fighters[controller];
    let torso = stage.scene.place_of_the_object(own.body(Limb::Torso)).position;
    own.blink(&mut stage.scene, at - torso + UP);
    own.events.push(Event::LeftATrail);
}
