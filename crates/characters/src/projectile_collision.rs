use sf_maps::{UnityRandom, draw};
use sf_physics::math::Vec3;
use sf_physics::script::direction;
use sf_physics::unity::look_along;
use sf_physics::{BodyId, Push, Scene};
use sf_stage::{Side, Stage};

use crate::anatomy::Limb;
use crate::block_handler::BlockHandler;
use crate::body_part::{BodyPart, Wound};
use crate::fighter::{Brawl, Event, Piece, PushKind};
use crate::health_handler::DamageType;
use crate::projectile_bounce::{EVERY_LAYER, turn_back};
use crate::ray_cast_forward::RaycastHit;
use crate::shots::{Bullet, BulletState, Burst, BurstKind, Flight, Volley};
use crate::steam_stats_and_achievements::{EAchievement, STAT_SNIPERKILLS_KEY};

const DOWN: Vec3 = Vec3 { x: 0.0, y: -1.0, z: 0.0 };

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProjectileCollision {
    pub(crate) own: draw::ProjectileCollision,
    done: bool,
    damage_scale: f32,
    life_counter: f32,
    heard: [Option<usize>; 2],
    ricochet_causer: Option<usize>,
}

impl ProjectileCollision {
    pub(crate) fn new(own: draw::ProjectileCollision) -> Self {
        Self { own, done: false, damage_scale: 1.0, life_counter: 0.0, heard: [None; 2], ricochet_causer: None }
    }

    #[cfg(test)]
    pub(crate) fn is_young(&self) -> bool {
        self.life_counter < 0.1
    }

    #[cfg(test)]
    pub(crate) fn is_done(&self) -> bool {
        self.done
    }

    pub(crate) fn update(&mut self, seconds: f32) {
        let full_after = self.own.seconds_to_reach_full_damage;
        if full_after != 0.0 {
            self.damage_scale = match self.own.hard_damage_scale {
                true if self.life_counter > full_after => 1.0,
                true => 0.1,
                false => (self.life_counter / full_after).clamp(0.0, 1.0),
            };
        }
        self.life_counter += seconds;
    }

    pub fn scale_of_its_look(&self) -> Option<f32> {
        const BEFORE_IT_COUNTS: f32 = 0.3;
        let is_scaled = self.own.seconds_to_reach_full_damage != 0.0 && self.own.hard_damage_scale;
        is_scaled.then_some(if self.damage_scale < 1.0 { BEFORE_IT_COUNTS } else { 1.0 })
    }

    pub(crate) fn hit_object(
        brawl: &mut Brawl,
        stage: &mut Stage,
        volley: &Volley,
        bullet: &mut Bullet,
        flight: &Flight,
        hit: &RaycastHit,
    ) -> bool {
        let own = bullet.collision.own;
        if bullet.collision.done && !own.never_stop {
            return false;
        }
        let holder = volley.holder(flight);
        if own.stop_moving_when_hit_something {
            bullet.state = BulletState::Sits { seconds_left: f32::MAX, has_just_hit: true };
            bullet.stand_at(hit.at.point, &holder);
            return false;
        }
        let rigidbody = hit.shape.and_then(|shape| stage.scene.shapes[shape].body);
        if rigidbody.is_some_and(|rigidbody| brawl.is_glue(rigidbody)) {
            bullet.remove_particles(flight);
            return false;
        }
        if hit.shape.is_some_and(|shape| brawl.wearer_of(shape).is_some()) {
            turn_back(bullet, &hit.at, &holder);
            bullet.forward.mask = EVERY_LAYER;
            bullet.play_particles(volley, &mut stage.random, hit.at.normal);
            bullet.remove_particles(flight);
            brawl.note_the_burst(volley, bullet, hit, None, BurstKind::Neither);
            return false;
        }
        let damager_has_control = volley.shooter.is_some_and(|damager| !brawl.fighters[damager].is_moved_elsewhere());
        let mut force_added = None;
        if let Some(rigidbody) = rigidbody {
            if volley.shooter.is_some() {
                brawl.note_who_struck(rigidbody, volley.shooter);
            }
            if damager_has_control {
                let twice_when_weak = if own.damage < 15.0 { 2.0 } else { 1.0 };
                brawl.dent(stage, rigidbody, bullet.toward() * own.damage * twice_when_weak);
            }
            if stage.scene.bodies[rigidbody].is_kinematic {
                if let Some(bounce) = bullet.bounce {
                    return Self::bounces(brawl, stage, (volley, flight), bullet, (bounce, hit));
                }
                let tells = damager_has_control && stage.side != Side::Host;
                force_added = tells.then(|| bullet.toward() * own.force);
            } else {
                let has_body_part = brawl.body_part(rigidbody).is_some();
                let normalized = bullet.travels();
                if has_body_part
                    && let Some((target, _)) = brawl.owners.get(&rigidbody).copied()
                    && brawl.blocks(target, normalized)
                {
                    let blocker = &mut brawl.fighters[target];
                    bullet.turn_to(look_along(blocker.block_handler.block_angle), &holder);
                    bullet.forward.mask = !(1 << (blocker.layer % 32));
                    let noted_by = volley.shooter.unwrap_or(target);
                    brawl.fighters[noted_by].events.push(Event::Deflected { target });
                    BlockHandler::do_block(brawl, &mut stage.random, target);
                    bullet.collision.ricochet_causer = Some(target);
                    bullet.remove_particles(flight);
                    return true;
                }
                if has_body_part {
                    brawl.damage_a_body_part(stage, (volley, flight), bullet, rigidbody, hit);
                    brawl.note_a_win_with_a_ricochet(bullet.collision.ricochet_causer);
                } else if let Some(bounce) = bullet.bounce {
                    return Self::bounces(brawl, stage, (volley, flight), bullet, (bounce, hit));
                } else if let Some(damager) = volley.shooter {
                    brawl.fighters[damager].stats.bullets_missed += 1;
                }
                force_added = Self::add_force(brawl, stage, volley, bullet, rigidbody);
            }
        } else {
            brawl.shots_hit.extend(hit.shape);
            if let Some(bounce) = bullet.bounce {
                return Self::bounces(brawl, stage, (volley, flight), bullet, (bounce, hit));
            }
            if let Some(damager) = volley.shooter {
                brawl.fighters[damager].stats.bullets_missed += 1;
            }
        }
        if !own.never_stop {
            bullet.state =
                BulletState::Sits { seconds_left: own.seconds_to_destroy_after_collision, has_just_hit: true };
            bullet.stand_at(hit.at.point, &holder);
        }
        bullet.collision.done = true;
        bullet.play_particles(volley, &mut stage.random, hit.at.normal);
        bullet.remove_particles(flight);
        brawl.invoke_the_hit_event(stage, volley, bullet, &flight.on_hit);
        brawl.leave_what_a_hit_makes(stage, rigidbody, (volley.shooter, bullet), &flight.on_hit);
        brawl.note_the_burst(volley, bullet, hit, force_added, BurstKind::Hit);
        false
    }

    fn bounces(
        brawl: &mut Brawl,
        stage: &mut Stage,
        (volley, flight): (&Volley, &Flight),
        bullet: &mut Bullet,
        (bounce, hit): (crate::projectile_bounce::ProjectileBounce, &RaycastHit),
    ) -> bool {
        bounce.bounce((bullet, flight), volley, &mut stage.random, &hit.at);
        bullet.remove_particles(flight);
        brawl.note_the_burst(volley, bullet, hit, None, BurstKind::Bounce);
        false
    }

    fn add_force(brawl: &mut Brawl, stage: &mut Stage, volley: &Volley, bullet: &Bullet, rig: BodyId) -> Option<Vec3> {
        let (own, damage_scale) = (bullet.collision.own, bullet.collision.damage_scale);
        let mut vector = bullet.travels() * own.force;
        let share = (stage.scene.bodies[rig].told_mass() / 100.0).clamp(0.01, 1.0);
        let body_part = brawl.owners.get(&rig).copied();
        if body_part.is_none() && brawl.snake_with(rig).is_none() {
            vector *= share;
        }
        let damager = volley.shooter;
        let is_by_another = damager.is_some_and(|damager| brawl.fighters[damager].is_moved_elsewhere());
        if stage.side.is_online() && is_by_another {
            return None;
        }
        push(&mut stage.scene, rig, vector * share * damage_scale);
        let Some((target, piece)) = body_part else { return Some(vector) };
        if own.torso_force != 0.0 {
            let torso = brawl.fighters[target].bodies[Limb::Torso as usize];
            push(&mut stage.scene, torso, bullet.toward() * own.torso_force * damage_scale);
        }
        let told = match piece {
            Piece::Limb(limb) => Some(limb),
            Piece::Weapon => None,
        };
        for limb in told.into_iter().chain((own.torso_force != 0.0).then_some(Limb::Torso)) {
            let kind = PushKind::Impulse;
            let told = Event::Pushed { fighter: target, limb, force: vector, kind, delays_syncing: false };
            brawl.fighters[damager.unwrap_or(target)].events.push(told);
        }
        None
    }
}

impl Brawl {
    fn blocks(&self, target: usize, normalized: Vec3) -> bool {
        const FRESH: f32 = 0.3;
        let block = &self.fighters[target].block_handler;
        block.guards_against(normalized) && block.is_blocking && block.since_block_start < FRESH
    }

    fn damage_a_body_part(
        &mut self,
        stage: &mut Stage,
        (volley, flight): (&Volley, &Flight),
        bullet: &Bullet,
        rigidbody: BodyId,
        hit: &RaycastHit,
    ) {
        if let Some(damager) = volley.shooter {
            self.fighters[damager].stats.bullets_hit += 1;
        }
        let own = bullet.collision.own;
        let has_control = |fighter: usize| self.fighters[fighter].controller.has_control;
        let owner = self.owners.get(&rigidbody).copied();
        let by_the_damager = volley.shooter.is_some_and(has_control) && !own.give_local_damage_only;
        let to_those_here = own.give_local_damage_only && owner.is_some_and(|(target, _)| has_control(target));
        let types = [
            by_the_damager.then_some(DamageType::Other),
            (!by_the_damager && to_those_here).then_some(DamageType::LocalDamage),
            volley.shooter.is_none().then_some(DamageType::Other),
        ];
        let damage = own.damage * bullet.collision.damage_scale;
        for dmg_type in types.into_iter().flatten() {
            let wound = Wound { damage, position: hit.at.point, direction: bullet.toward(), damager: volley.shooter };
            let struck = self.body_part(rigidbody).map(|(owner, _)| owner);
            let was_alive = struck.is_some_and(|struck| self.is_alive(struck));
            BodyPart::take_damage_with_particle(self, stage, rigidbody, wound, dmg_type);
            if by_the_damager && was_alive && !struck.is_some_and(|struck| self.is_alive(struck)) {
                self.note_a_deadly_shot(owner.map(|(_, piece)| piece), flight, bullet);
            }
            if let Some((target, Piece::Limb(limb))) = owner.filter(|_| own.freezes) {
                self.fighters[target].freeze(limb);
            }
        }
    }

    fn note_a_deadly_shot(&mut self, struck: Option<Piece>, flight: &Flight, bullet: &Bullet) {
        if struck == Some(Piece::Limb(Limb::Head)) {
            self.steam_stats.unlock_achievement(EAchievement::Headshot);
        }
        if flight.is_a_snipers {
            self.steam_stats.put_stat(STAT_SNIPERKILLS_KEY, self.steam_stats.stat(STAT_SNIPERKILLS_KEY) + 1);
        }
        if bullet.bounce.is_some_and(|bounce| bounce.bounces <= 0) {
            self.steam_stats.unlock_achievement(EAchievement::Bounce);
        }
    }

    fn note_a_win_with_a_ricochet(&mut self, causer: Option<usize>) {
        let is_dead = |player: &&usize| self.fighters[**player].health_handler.health <= 0.0;
        let dead = self.connected_players.iter().flatten().filter(is_dead);
        let Some(causer) = causer.filter(|_| dead.count() + 1 >= self.connected_players.len()) else { return };
        if self.fighters[causer].controller.has_control {
            self.steam_stats.unlock_achievement(EAchievement::Ricochet);
        } else {
            self.fighters[causer].events.push(Event::WonWithRicochet);
        }
    }

    fn note_the_burst(
        &mut self,
        volley: &Volley,
        bullet: &Bullet,
        hit: &RaycastHit,
        force_added: Option<Vec3>,
        kind: BurstKind,
    ) {
        self.bursts.push(Burst {
            volley: volley.id,
            source: volley.source,
            bullet: bullet.index,
            at: bullet.at,
            after_seconds: volley.age,
            heard: bullet.collision.heard,
            struck: hit.shape,
            force_added,
            kind,
        });
    }
}

fn push(scene: &mut Scene, body: BodyId, impulse: Vec3) {
    scene.bodies[body].shove(impulse, Push::Impulse);
}

impl Bullet {
    pub(crate) fn travels(&self) -> Vec3 {
        match self.gravity {
            Some(gravity) => direction(self.toward() * self.forward.speed + DOWN * gravity.force),
            None => self.toward(),
        }
    }

    pub(crate) fn play_particles(&mut self, volley: &Volley, random: &mut UnityRandom, toward: Vec3) {
        self.burst_toward = Some(toward);
        let own = self.collision.own;
        let has_a_speaker = volley.has_a_speaker();
        self.collision.heard =
            [own.clips, own.clips2].map(|clips| (has_a_speaker && clips > 0).then(|| random.range(0, clips) as usize));
    }

    fn remove_particles(&mut self, flight: &Flight) {
        if flight.settings.removes_particles {
            self.state = BulletState::Sits { seconds_left: 0.0, has_just_hit: false };
        }
    }
}
