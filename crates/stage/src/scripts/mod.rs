mod add_force;
mod add_force_over_time;
mod add_force_to_all_rigidbody_children;
mod add_shake;
mod animation_events;
mod animation_target;
mod animator;
mod any_input_event;
mod billboard;
mod blink_object;
mod code_animation;
mod code_state_animation;
mod collision_event;
mod coroutines;
mod count_down;
mod destructible_piece;
mod destruction_group;
mod disable_if_played;
mod enable_after_frame;
mod enable_object;
mod enable_objects_per_player;
mod falling_rock;
mod follow_transform;
mod ghost_gun;
mod ghost_platform;
mod help_up;
mod ice_destruction_audio;
mod ignore_player_when_off_screen;
mod lava_flow;
mod look_at_velocity;
mod move_along_path_using_force;
mod move_object;
mod object_spawner;
mod out_of_bounds_event;
mod particle_trigger;
mod physics_animation;
mod pillar_handler;
mod play_move_animations;
mod play_random_clip;
mod random_scale;
mod random_variation;
mod ray_cast;
mod remove_after_seconds;
mod remove_off_screen;
mod set_position_by_ray_cast;
mod set_scale_by_ray_cast;
mod shake_on_impact;
mod shrink_over_time;
mod snake_spawner;
mod spawn_object;
mod spawn_object_after_delay;
mod spawn_object_in_random_range;
mod spin;
mod time_event;
mod translate;
mod tread_mill;
mod weapon_pick_up;
mod wobble;
mod wobble_rotation;

use sf_maps::{CallAction, Part};
use sf_physics::math::{Vec3, vec3};
use sf_physics::{BodyId, Scene, ShapeId, Touched};

use add_force::AddForce;
use add_force_over_time::AddForceOverTime;
use add_force_to_all_rigidbody_children::AddForceToAllRigidbodyChildren;
use add_shake::AddShake;
use animation_events::AnimationEvents;
use animator::Animator;
pub use any_input_event::AnyInputEvent;
use billboard::Billboard;
use blink_object::BlinkObject;
use collision_event::CollisionEvent;
pub use count_down::CountDown;
use count_down::CountDownOfAMap;
use destructible_piece::DestructiblePiece;
use destruction_group::DestructionGroup;
use disable_if_played::DisableIfPlayed;
use enable_after_frame::EnableAfterFrame;
use enable_object::EnableObject;
use falling_rock::FallingRock;
use follow_transform::FollowTransform;
use ghost_gun::GhostGun;
use ghost_platform::GhostPlatform;
use help_up::HelpUp;
pub use ice_destruction_audio::IceDestructionAudio;
use ignore_player_when_off_screen::IgnorePlayerWhenOffScreen;
use lava_flow::LavaFlow;
pub use lava_flow::fade_the_sound_of_lava;
use look_at_velocity::LookAtVelocity;
use move_along_path_using_force::MoveAlongPathUsingForce;
use move_object::MoveObject;
use object_spawner::ObjectSpawner;
use out_of_bounds_event::OutOfBoundsEvent;
use particle_trigger::ParticleTrigger;
use pillar_handler::PillarHandler;
pub use play_random_clip::PlayRandomClip;
use random_scale::RandomScale;
use random_variation::RandomVariation;
use ray_cast::RayCast;
use set_position_by_ray_cast::SetPositionByRayCast;
use set_scale_by_ray_cast::SetScaleByRayCast;
use shake_on_impact::ShakeOnImpact;
pub use shrink_over_time::ShrinkOverTime;
use snake_spawner::SnakeSpawner;
use spawn_object::SpawnObject;
use spawn_object_after_delay::SpawnObjectAfterDelay;
use spawn_object_in_random_range::SpawnObjectInRandomRange;
pub use spin::{Hand, Spin};
use time_event::TimeEvent;
use translate::Translate;
use tread_mill::TreadMill;
pub use weapon_pick_up::WeaponPickUp;
use wobble::WobbleOfAMap;
pub use wobble::{RigidWobble, Wobble, WobbleTrigger};
pub use wobble_rotation::WobbleRotation;
use wobble_rotation::WobbleRotationOfAMap;

use crate::level::{Happening, State};
use crate::moment::Moment;

pub use animation_target::{AnimationTarget, Property};
pub use code_animation::CodeAnimation;
pub use code_state_animation::CodeStateAnimation;
pub use coroutines::{Coroutines, Yield};
pub(crate) use enable_objects_per_player::EnableObjectsPerPlayer;
pub use look_at_velocity::torque_into_the_velocity;
pub use physics_animation::{PhysicsAnimation, Surroundings};
pub use play_move_animations::{PlayMoveAnimations, Played};
pub(crate) use remove_after_seconds::RemoveAfterSeconds;
pub(crate) use remove_off_screen::RemoveOffScreen;

const LONGEST_FRAME: f32 = 0.02;
const RIGHT: Vec3 = vec3(1.0, 0.0, 0.0);
const UP: Vec3 = vec3(0.0, 1.0, 0.0);
const FORWARD: Vec3 = vec3(0.0, 0.0, 1.0);

pub struct Touch {
    pub by: Option<BodyId>,
    pub at: Vec3,
    pub rush: Vec3,
    pub is_new: bool,
}

impl Touch {
    pub fn both_sides(touched: &Touched, scene: &Scene, velocities_before: &[Vec3]) -> [(ShapeId, Self); 2] {
        let (first, second) = touched.shapes;
        let speed = |body: Option<BodyId>| body.map_or(Vec3::ZERO, |body| velocities_before[body]);
        [(first, second), (second, first)].map(|(own, other)| {
            let [own_body, by] = [own, other].map(|shape| scene.shapes[shape].body);
            let (at, rush) = (touched.contacts[0].point, speed(by) - speed(own_body));
            (own, Self { by, at, rush, is_new: touched.is_new })
        })
    }

    fn by_a_person(&self, moment: &Moment) -> Option<usize> {
        moment.people.owner_of(self.by?)
    }
}

pub trait Copied {
    fn copy(&self) -> Box<dyn Script>;
}

impl<S: Script + Clone + 'static> Copied for S {
    fn copy(&self) -> Box<dyn Script> {
        Box::new(self.clone())
    }
}

impl Clone for Box<dyn Script> {
    fn clone(&self) -> Self {
        (**self).copy()
    }
}

pub trait Script: Copied + Send {
    fn begin_a_frame(&mut self, _: f32) {}
    fn fixed_update(&mut self, _: &mut Moment) {}
    fn on_collision_enter(&mut self, _: &mut Moment, _: &Touch) {}
    fn on_collision_stay(&mut self, _: &mut Moment, _: &Touch) {}
    fn on_trigger_stay(&mut self, _: &mut Moment, _: BodyId) {}
    fn update(&mut self, _: &mut Moment) {}
    fn after_the_updates(&mut self, _: &mut Moment) {}
    fn play_clips(&mut self, _: &mut Moment) {}
    fn late_update(&mut self, _: &mut Moment) {}
    fn end_of_frame(&mut self, _: &mut Moment) {}
    fn waits_for_the_end_of_the_frame(&self) -> bool {
        false
    }
    fn on_enable(&mut self, _: &mut Moment) {}
    fn on_disable(&mut self, _: &mut Moment) {}
    fn called(&mut self, _: CallAction, _: &mut Moment) {}
    fn collide(&mut self, _: &mut Moment, _: Vec3, _: f32) {}
    fn network_force_destruction(&mut self, _: &mut Moment, _: Vec3, _: f32) {}
    fn set_state1(&mut self, _: bool) {}
    fn set_flag(&mut self, _: bool) {}
    fn set_new_position_index(&mut self, _: usize) {}
    fn set_counter(&mut self, _: f32) {}
    fn weapon_pick_up(&mut self) -> Option<&mut WeaponPickUp> {
        None
    }

    fn seconds_before_spawn(&self) -> Option<f32> {
        None
    }

    fn get_data(&self) -> Option<State> {
        None
    }

    fn set_data(&mut self, _: State, _: &mut Moment) {}
}

pub fn execution_order(part: &Part) -> i32 {
    match part {
        Part::RandomValue { .. } => -300,
        Part::RayCast { .. } => 100,
        Part::SetPositionByRayCast { .. } => 200,
        Part::SetScaleByRayCast => 300,
        _ => 0,
    }
}

pub fn script_of(part: &Part, moment: &mut Moment) -> Option<Box<dyn Script>> {
    moving(part, moment).or_else(|| switching(part, moment)).or_else(|| making(part, moment))
}

fn moving(part: &Part, moment: &mut Moment) -> Option<Box<dyn Script>> {
    Some(match part {
        Part::CodeAnimation(own) => {
            let drawn = [moment.random_value().unwrap_or(1.0), moment.drawn_when_awake()];
            Box::new(CodeAnimation::awake(own, drawn, moment))
        }
        Part::StateAnimation(own) => Box::new(CodeStateAnimation::start(own, moment)),
        Part::Animator(own) => Box::new(Animator::new(own, moment)),
        Part::AnimationEvents { events } => Box::new(AnimationEvents::of(events)),
        Part::FacesTheCamera => Box::new(Billboard),
        Part::Spin { degrees_per_second, start_seconds, delay, curve } => {
            Box::new(Spin::start(*degrees_per_second, [*start_seconds, *delay], curve))
        }
        Part::WeaponPickup { up_force, cant_be_pickled_up_for, unending, send_the_movement_ability, .. } => {
            let returns_to = unending.then_some(moment.own().position);
            let is_haunted = moment.own().parts.iter().any(|part| matches!(part, Part::GhostGun));
            let pick_up = WeaponPickUp::new(*up_force, *cant_be_pickled_up_for, returns_to, *send_the_movement_ability);
            Box::new(pick_up.haunted_by(is_haunted.then(GhostGun::default)))
        }
        Part::PathMover(own) => Box::new(MoveAlongPathUsingForce::start(own, moment)),
        Part::SteadyForce { direction, amount } => {
            Box::new(AddForceOverTime { direction: *direction, amount: *amount })
        }
        Part::TurnsIntoItsMotion => Box::new(LookAtVelocity),
        Part::LiftsMoreWhenRising => Box::new(HelpUp::start(moment)),
        Part::Follows { node, sets_local_place, lowest, highest, multiplier } => Box::new(FollowTransform {
            target: *node as usize,
            local: *sets_local_place,
            cap: *lowest,
            cap_top: *highest,
            multiplier: *multiplier,
        }),
        Part::Pillar { value, value_cap, is_stood_on, multiplier, .. } => {
            Box::new(PillarHandler::start(*value, *value_cap, *is_stood_on, *multiplier, moment))
        }
        Part::Translate { move_vector, start_curve, seconds_to_start, seconds_before_starting } => {
            Box::new(Translate::start(*move_vector, start_curve, [*seconds_to_start, *seconds_before_starting]))
        }
        Part::SteadyMove { speed } => Box::new(MoveObject { speed: *speed }),
        Part::ShakesTheCamera(_) => Box::new(AddShake { place: moment.place }),
        Part::Wobble { friction, movement_multiplier, input_velocity, lerp_back_speed } => {
            let wobble = Wobble {
                friction: *friction,
                movement_multiplier: *movement_multiplier,
                input_velocity: *input_velocity,
                lerp_back_speed: *lerp_back_speed,
                ..Wobble::default()
            };
            let trigger = moment.own().parts.iter().find_map(|part| match part {
                Part::WobbleTrigger { multiplier } => Some(WobbleTrigger { multiplier: *multiplier }),
                _ => None,
            });
            Box::new(WobbleOfAMap { wobble, trigger })
        }
        Part::WobbleRotation { wobble, rotation_amount, save_start_value, speed } => {
            let (rotation_amount, save_start_value, speed) = (*rotation_amount, *save_start_value, *speed);
            let rotation = WobbleRotation { rotation_amount, save_start_value, speed, ..WobbleRotation::default() };
            let rotation = rotation.starting_from(moment.local().rotation);
            Box::new(WobbleRotationOfAMap { rotation, wobble: *wobble as usize })
        }
        Part::Treadmill => Box::new(TreadMill::default()),
        Part::LaunchForce { velocity, whole_tree, own_forward } => {
            if *whole_tree {
                AddForceToAllRigidbodyChildren::start(*velocity, *own_forward, moment);
            } else {
                AddForce::start(*velocity, moment);
            }
            return None;
        }
        _ => return None,
    })
}

fn switching(part: &Part, moment: &mut Moment) -> Option<Box<dyn Script>> {
    Some(match part {
        Part::CollisionEvent { calls, ignore_seconds, accepts } => Box::new(CollisionEvent {
            event: calls.clone(),
            must_life_for_seconds_before_collision: *ignore_seconds,
            accepted_collisions: *accepts,
            done: false,
        }),
        Part::GhostPlatform { on_seconds, off_seconds, start_after, start_on, .. } => {
            Box::new(GhostPlatform::start([*on_seconds, *off_seconds, *start_after], *start_on, moment))
        }
        Part::RayCast { mask } => Box::new(RayCast { mask: *mask }),
        Part::SetPositionByRayCast { target } => Box::new(SetPositionByRayCast { target: *target as usize }),
        Part::SetScaleByRayCast => Box::new(SetScaleByRayCast),
        Part::CountsDown { shows, seconds_each } => {
            Box::new(CountDownOfAMap::new(shows.map(|node| node as usize), *seconds_each))
        }
        Part::Blinks { node, on_seconds, off_seconds } => {
            Box::new(BlinkObject::new(*node as usize, *on_seconds, *off_seconds))
        }
        Part::EnablesAfterFrame { node } => Box::new(EnableAfterFrame::start(*node as usize)),
        Part::Enables { node, seconds } => {
            Box::new(EnableObject { delay: *seconds, go: *node as usize, is_destroyed: false })
        }
        Part::LavaFlow(own) => Box::new(LavaFlow::start(own)),
        Part::HiddenBelowScreen => Box::new(IgnorePlayerWhenOffScreen::start(moment)),
        Part::TimeEvent { seconds, calls, repeat, disable_after, once, enabled } => Box::new(TimeEvent {
            time: *seconds,
            event: calls.clone(),
            repeat: *repeat,
            counter: 0.0,
            disable_after: *disable_after,
            can_only_be_called_once: *once,
            called: false,
            enabled: *enabled,
        }),
        Part::AnyInputEvent { calls } => {
            Box::new(AnyInputEvent { any_input_event: calls.clone(), frames: 0, enabled: true })
        }
        Part::DisableIfPlayed => {
            DisableIfPlayed::start(moment);
            return None;
        }
        Part::OutOfBoundsEvent { calls, min, max } => {
            Box::new(OutOfBoundsEvent { event: calls.clone(), min: *min, max: *max, has_called_event: false })
        }
        Part::RemoveAfter { seconds } => Box::new(RemoveAfterSeconds { time: *seconds }),
        Part::ShakeOnImpact(own) => Box::new(ShakeOnImpact::new(*own)),
        Part::IceDestructionAudio { clips } => Box::new(IceDestructionAudio::awake(*clips)),
        Part::ParticleTrigger { particles, multiplier, cap, clips } => {
            Box::new(ParticleTrigger::start(*particles, *multiplier, *cap, *clips))
        }
        Part::Shrinks { seconds } => Box::new(ShrinkOverTime::new(*seconds)),
        Part::RemovedOffScreen => Box::new(RemoveOffScreen::default()),
        Part::GathersWhatIsBelow => {
            DestructionGroup::awake(moment);
            return None;
        }
        _ => return None,
    })
}

fn making(part: &Part, moment: &mut Moment) -> Option<Box<dyn Script>> {
    Some(match part {
        Part::ObjectSpawner { spawnable, start_delay, rate, random, limit, sync_position, .. } => {
            Box::new(ObjectSpawner {
                object_to_spawn: *spawnable,
                start_delay: *start_delay,
                rate: *rate,
                added_random: *random,
                counter: -moment.draw([0.0, *random]),
                allowed_spawns: *limit,
                sync_position: *sync_position,
            })
        }
        Part::AreaSpawner(own) => Box::new(SpawnObjectInRandomRange::new(own)),
        Part::DelayedSpawn(own) => Box::new(SpawnObjectAfterDelay::start(own, moment)),
        Part::SpawnObject(own) => Box::new(SpawnObject::new(*own)),
        Part::Destructible(own) => Box::new(DestructiblePiece::awake(own)),
        Part::SnakeSpawner { spawns } => {
            SnakeSpawner::start(spawns, moment);
            return None;
        }
        Part::RandomSize { curve, .. } => {
            RandomScale::awake(curve, moment);
            return None;
        }
        Part::RandomVariation { scale, position, rotation } => {
            RandomVariation::start([*scale, *position, *rotation], moment);
            return None;
        }
        Part::PlayRandomClip { clips, enabled } => {
            if *enabled {
                PlayRandomClip::start(*clips, moment);
                return None;
            }
            Box::new(PlayRandomClip::switched_off(*clips))
        }
        Part::RandomMaterial { possible_materials } => {
            moment.look().material = Some(moment.draw_whole([0, *possible_materials]) as usize);
            return None;
        }
        Part::RandomObjects { nodes } => {
            EnableObjectsPerPlayer::start(nodes, moment);
            return None;
        }
        _ => return None,
    })
}

pub fn act_on_an_object(action: CallAction, moment: &mut Moment) {
    match action {
        CallAction::RockFall => FallingRock::fall(moment),
        CallAction::SetKinematic { on } => moment.set_kinematic(moment.node, on),
        CallAction::EnableCollider { on } => moment.switch_colliders(on),
        CallAction::PlayParticles => moment.play_particles(moment.node),
        CallAction::StopParticles => moment.happened.push(Happening::StoppedParticles { node: moment.node }),
        CallAction::PlaySound | CallAction::PlayOneShot { .. } if !moment.is_active() => {}
        CallAction::PlaySound
        | CallAction::PlayOneShot { .. }
        | CallAction::FreeParticles
        | CallAction::StartMusic
        | CallAction::Explode { .. }
        | CallAction::Shake { .. }
        | CallAction::DamageEvent
        | CallAction::ForceEvent
        | CallAction::KillAllOutOfRange => {
            moment.happened.push(Happening::Called { node: moment.node, action });
        }
        _ => {}
    }
}
