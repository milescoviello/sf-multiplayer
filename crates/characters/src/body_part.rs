use serde::{Deserialize, Serialize};
use sf_maps::Result;
use sf_maps::managed::Record;
use sf_physics::math::Vec3;
use sf_physics::{BodyId, Scene};
use sf_stage::Stage;

use super::FromScript;
use super::anatomy::Limb;
use super::controller_achievements::Kill;
use super::fighter::{Brawl, Event, Piece};
use super::health_handler::{Damage, DamageType, HealthHandler};

const MOST_DAMAGE: f32 = 101.0;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct BodyPart {
    pub multiplier: f32,
    pub weakness: f32,
    pub is_gun: bool,
    pub gun_hp: f32,
    pub(crate) current_gun_hp: f32,
    pub(crate) max_hp: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Owner {
    Player(usize),
    Snake(u64),
}

pub(crate) struct Wound {
    pub damage: f32,
    pub position: Vec3,
    pub direction: Vec3,
    pub damager: Option<usize>,
}

impl BodyPart {
    pub(crate) fn of_flesh(multiplier: f32) -> Self {
        Self { multiplier, weakness: 1.0, is_gun: false, gun_hp: 1.0, current_gun_hp: 1.0, max_hp: None }
    }
}

impl FromScript for BodyPart {
    const SCRIPT: &'static str = "BodyPart";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self {
            weakness: values.number("weakness")?,
            is_gun: !values.flag("isNeverGun")?,
            gun_hp: values.number("gunHp")?,
            ..Self::of_flesh(values.number("multiplier")?)
        })
    }
}

impl BodyPart {
    pub(crate) fn on_enable(&mut self) {
        self.current_gun_hp = self.gun_hp;
    }

    pub(crate) fn start(&mut self, health: &HealthHandler) {
        self.max_hp.get_or_insert(health.health);
    }

    pub(crate) fn late_update(&mut self, health: &HealthHandler) {
        const WEAKNESS_OF_THE_DEAD: f32 = 0.5;
        if health.has_weakness {
            let lost = self.max_hp.unwrap_or(health.max_health) - health.health;
            self.weakness = if health.health > 0.0 { 1.0 + lost / 100.0 } else { WEAKNESS_OF_THE_DEAD };
        }
    }

    pub(crate) fn take_damage(brawl: &mut Brawl, stage: &mut Stage, body: BodyId, damage: f32, damager: Option<usize>) {
        let Some((owner, part)) = brawl.body_part(body) else { return };
        if part.is_gun {
            return Self::wear_the_gun(brawl, stage, body, damage, false);
        }
        let damage = Damage { damager, ..Damage::by_nobody(damage * part.multiplier) };
        brawl.take_damage(stage, owner, damage);
    }

    pub(crate) fn take_damage_with_particle(
        brawl: &mut Brawl,
        stage: &mut Stage,
        body: BodyId,
        Wound { damage, position, direction, damager }: Wound,
        dmg_type: DamageType,
    ) {
        let Some((owner, part)) = brawl.body_part(body) else { return };
        if part.is_gun {
            return Self::wear_the_gun(brawl, stage, body, damage, true);
        }
        let damage = damage.clamp(0.0, MOST_DAMAGE) * part.multiplier;
        if brawl.take_damage(stage, owner, Damage { damage, damager, dmg_type, particles_toward: None }) {
            brawl.bleed(owner, Event::Bled { at: position, toward: direction, damage });
        }
    }

    pub(crate) fn take_physical_damage_with_particle(
        brawl: &mut Brawl,
        stage: &mut Stage,
        body: BodyId,
        Wound { damage, position, direction, damager }: Wound,
    ) {
        let Some((owner, part)) = brawl.body_part(body) else { return };
        if part.is_gun {
            return Self::wear_the_gun(brawl, stage, body, damage, false);
        }
        let damage = damage.clamp(0.0, MOST_DAMAGE);
        let blow = Damage { damage, damager, dmg_type: DamageType::Punch, particles_toward: Some(direction) };
        let was_alive = brawl.is_alive(owner);
        let is_hurt = brawl.take_damage(stage, owner, blow);
        if let Some(damager) = damager.filter(|damager| brawl.fighters[*damager].controller.has_control) {
            brawl.note_the_blow(damager, was_alive && !brawl.is_alive(owner));
        }
        if is_hurt {
            brawl.bleed(owner, Event::Bled { at: position, toward: direction, damage });
        }
    }

    fn wear_the_gun(brawl: &mut Brawl, stage: &mut Stage, body: BodyId, damage: f32, needs_control: bool) {
        let Some((Owner::Player(index), part)) = brawl.body_part(body) else { return };
        part.current_gun_hp -= damage;
        if part.current_gun_hp < 0.0 && (!needs_control || brawl.fighters[index].controller.has_control) {
            brawl.drop_the_weapon_of(stage, index);
        }
    }

    pub(crate) fn on_collision_stay(brawl: &mut Brawl, stage: &mut Stage, body: BodyId, other: BodyId) {
        const HEAVY: f32 = 700.0;
        const LIES_WITHIN: f32 = 0.25;
        const DAMAGE_PER_SECOND: f32 = 25.0;
        let it = &stage.scene.bodies[other];
        if it.is_kinematic || it.told_mass() <= HEAVY {
            return;
        }
        let height = |scene: &Scene, body: BodyId| scene.place_of_the_object(body).position.y;
        let own = height(&stage.scene, body);
        let Some((middle, damager)) = brawl.what_crushes(other) else { return };
        let Some((Owner::Player(index), _)) = brawl.body_part(body) else { return };
        let away = |part: &BodyId| (own - height(&stage.scene, *part)).abs();
        if middle.y > own && brawl.fighters[index].bodies.iter().all(|part| away(part) < LIES_WITHIN) {
            let damage = stage.scene.settings.step_seconds * DAMAGE_PER_SECOND;
            Self::take_damage(brawl, stage, body, damage, damager);
        }
    }
}

impl Brawl {
    pub(crate) fn body_part(&mut self, body: BodyId) -> Option<(Owner, &mut BodyPart)> {
        if let Some((index, piece)) = self.owners.get(&body).copied() {
            let fighter = &mut self.fighters[index];
            let part = match piece {
                Piece::Limb(limb) => fighter.body_parts.get_mut(limb as usize),
                Piece::Weapon => {
                    fighter.held.as_mut().filter(|held| held.body() == body).and_then(|held| held.body_part.as_mut())
                }
            };
            return part.map(|part| (Owner::Player(index), part));
        }
        let device = *self.device_bodies.get(&body)?;
        let snake = self.devices.get_mut(&device)?.snake.as_mut()?;
        let (_, part) = snake.body_parts.iter_mut().find(|(own, _)| *own == body)?;
        Some((Owner::Snake(device), part))
    }

    pub(crate) fn torso_of(&self, owner: Owner) -> Option<BodyId> {
        match owner {
            Owner::Player(index) => self.fighters[index].bodies.get(Limb::Torso as usize).copied(),
            Owner::Snake(device) => self.devices.get(&device)?.snake.as_ref()?.torso,
        }
    }

    pub(crate) fn is_alive(&self, owner: Owner) -> bool {
        let health = match owner {
            Owner::Player(index) => self.fighters.get(index).map(|own| &own.health_handler),
            Owner::Snake(device) => {
                self.devices.get(&device).and_then(|device| device.snake.as_ref()).map(|own| &own.health_handler)
            }
        };
        health.is_some_and(|own| own.health > 0.0)
    }

    fn note_the_blow(&mut self, damager: usize, is_deadly: bool) {
        let fighter = &mut self.fighters[damager];
        let kill = is_deadly.then(|| if fighter.held.is_none() { Kill::WithBareHands } else { Kill::WithAWeapon });
        fighter.controller.remember_the_blow(damager, kill, self.time_since_level_load, &mut self.steam_stats);
    }

    fn take_damage(&mut self, stage: &mut Stage, owner: Owner, damage: Damage) -> bool {
        match owner {
            Owner::Player(index) => HealthHandler::take_damage(self, stage, index, damage),
            Owner::Snake(device) => self.hurt_the_snake(device, damage, stage.side),
        }
    }

    fn bleed(&mut self, owner: Owner, blood: Event) {
        if let Owner::Player(index) = owner {
            self.fighters[index].events.push(blood);
        }
    }

    pub(crate) fn drop_the_weapon_of(&mut self, stage: &mut Stage, index: usize) {
        super::Fighting::drop_weapon(&mut self.fighters[index], &self.anatomy, stage);
        self.lay_what_was_dropped_by(&stage.scene, index);
    }

    pub(crate) fn lay_what_was_dropped_by(&mut self, scene: &Scene, index: usize) {
        if let Some(loose) = self.fighters[index].tossed.take() {
            self.insert_into_black_hole(scene, loose.body);
            self.loose.insert(loose.body, loose);
        }
        self.note_the_weapons();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use sf_maps::{Body, Destructible, Node, Part, Tree};
    use sf_physics::math::{Quat, Transform, vec3};
    use sf_stage::{Level, Luck, Stage};

    use super::{BodyPart, Wound};
    use crate::puppet::{SWORD, two_players};
    use crate::{Brawl, DamageType, Event, Fighting, MAP, Piece};

    fn with_a_sword(body_part: BodyPart) -> (Stage, Brawl) {
        let (mut stage, mut brawl) = two_players(false);
        Arc::make_mut(&mut brawl.anatomy.armory)[SWORD].body_part = Some(body_part);
        Fighting::pick_up_weapon(&mut brawl.fighters[0], &brawl.anatomy, &mut stage, SWORD, 0.02);
        brawl.note_the_weapons();
        (stage, brawl)
    }

    fn sword(brawl: &Brawl) -> usize {
        brawl.fighters[0].held.as_ref().expect("a sword").body()
    }

    #[test]
    fn a_weapon_wears_out_and_spares_its_owner() {
        let (mut stage, mut brawl) = with_a_sword(BodyPart { is_gun: true, ..BodyPart::of_flesh(0.5) });
        let body = sword(&brawl);
        BodyPart::take_damage(&mut brawl, &mut stage, body, 1.0, None);
        assert!(brawl.fighters[0].held.is_some());
        BodyPart::take_damage(&mut brawl, &mut stage, body, 0.5, None);
        assert!(brawl.fighters[0].held.is_none() && brawl.loose.len() == 1);
        assert_eq!(brawl.fighters[0].health_handler.health, 100.0);
    }

    #[test]
    fn a_weapon_that_is_never_a_gun_lets_half_a_blow_through() {
        let (mut stage, mut brawl) = with_a_sword(BodyPart::of_flesh(0.5));
        let body = sword(&brawl);
        BodyPart::take_damage(&mut brawl, &mut stage, body, 20.0, None);
        assert!(brawl.fighters[0].held.is_some());
        assert_eq!(brawl.fighters[0].health_handler.health, 90.0);
    }

    #[test]
    fn the_inner_bodies_of_a_weapon_take_no_damage() {
        let (mut stage, mut brawl) = with_a_sword(BodyPart { is_gun: true, ..BodyPart::of_flesh(0.5) });
        let inner = stage.scene.bodies.len();
        brawl.owners.insert(inner, (0, Piece::Weapon));
        BodyPart::take_damage(&mut brawl, &mut stage, inner, 500.0, None);
        assert!(brawl.fighters[0].held.is_some());
        assert_eq!(brawl.fighters[0].health_handler.health, 100.0);
    }

    #[test]
    fn only_a_hit_with_a_place_draws_blood() {
        let (mut stage, mut brawl) = two_players(false);
        let body = brawl.fighters[1].bodies[0];
        let bleeds =
            |brawl: &mut Brawl| brawl.fighters[1].events.drain(..).any(|own| matches!(own, Event::Bled { .. }));
        BodyPart::take_damage(&mut brawl, &mut stage, body, 5.0, Some(0));
        assert!(!bleeds(&mut brawl));
        let up = vec3(0.0, 1.0, 0.0);
        let wound = Wound { damage: 5.0, position: up, direction: up, damager: Some(0) };
        BodyPart::take_damage_with_particle(&mut brawl, &mut stage, body, wound, DamageType::Other);
        assert!(bleeds(&mut brawl));
        assert_eq!(brawl.fighters[1].controller.damager, Some(0));
    }

    #[test]
    fn a_hit_makes_weaker_before_the_next_step() {
        let (mut stage, mut brawl) = two_players(false);
        let body = brawl.fighters[1].bodies[0];
        brawl.late_update(&mut stage);
        BodyPart::take_damage(&mut brawl, &mut stage, body, 20.0, None);
        brawl.late_update(&mut stage);
        assert_eq!(brawl.fighters[1].body_parts[0].weakness, 1.2);
    }

    fn heavy_piece() -> Tree {
        let destructible = Destructible { threshold: 1.0, middle: [0.0, 1.0, 0.0], ..Destructible::default() };
        let body = Body {
            file_order: 0,
            mass: 800.0,
            drag: 0.0,
            angular_drag: 0.0,
            gravity: true,
            kinematic: false,
            is_smoothed: false,
            constraints: 0,
        };
        let piece = Node {
            name: "piece".into(),
            parent: None,
            active: true,
            layer: 0,
            position: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            parts: vec![Part::Body(body), Part::Destructible(destructible)],
            file_orders: vec![],
        };
        Tree { name: "map".into(), nodes: vec![piece] }
    }

    #[test]
    fn a_heavy_piece_crushes_someone_who_lies_flat() {
        let (mut stage, mut brawl) = two_players(false);
        let level = Level::new(&mut stage, &heavy_piece(), Luck::of(|_, [least, _]| least));
        let piece = level.bodies().next().expect("a piece");
        brawl.levels.insert(MAP, level);
        brawl.note_who_struck(piece, Some(1));
        let bodies = brawl.fighters[0].bodies.clone();
        BodyPart::on_collision_stay(&mut brawl, &mut stage, bodies[0], piece);
        assert_eq!(brawl.fighters[0].health_handler.health, 100.0, "someone who stands");
        for (along, body) in bodies.iter().enumerate() {
            let place = Transform { position: vec3(0.0, 0.0, along as f32 * 0.3), rotation: Quat::IDENTITY };
            stage.scene.place(*body, &place);
        }
        BodyPart::on_collision_stay(&mut brawl, &mut stage, bodies[8], piece);
        let lost = stage.scene.settings.step_seconds * 25.0;
        assert_eq!(brawl.fighters[0].health_handler.health, 100.0 - lost);
        assert_eq!(brawl.fighters[0].controller.damager, Some(1));
    }
}
