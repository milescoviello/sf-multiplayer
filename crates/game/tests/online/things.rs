use sf_characters::PushKind;
use sf_game::destructible_piece::send_destruct_message;
use sf_game::map_info_syncable_base;
use sf_game::network_syncable_object::{
    awake, clamp_degrees, force_added, init, late_update, listen_for_event_packages, listen_for_packages,
    new_snake_target, send_new_object_state_package, start, update, update_host, validate_package,
};
use sf_game::{NetworkSyncableObject, Shared, Things, syncable_object_manager};
use sf_maps::{Destructible, Part};
use sf_physics::math::{Quat, Vec3, vec3};
use sf_physics::script::turn_vector;

use crate::manager::{Match, thing, vector};
use crate::players::{bits, mode, share};
use crate::{bytes, number, yes};

#[derive(Clone, Debug)]
pub struct Piece {
    synced: NetworkSyncableObject,
    place: Vec3,
    rotation: Quat,
    bodies: usize,
    is_a_snake: bool,
    is_a_weapon: bool,
    path: Option<u8>,
    target: Option<usize>,
    is_held: bool,
    is_off: bool,
}

impl Default for Piece {
    fn default() -> Self {
        Self {
            synced: NetworkSyncableObject::default(),
            place: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            bodies: 0,
            is_a_snake: false,
            is_a_weapon: false,
            path: None,
            target: None,
            is_held: false,
            is_off: false,
        }
    }
}

fn number_in_words(own: f32) -> String {
    if own.is_infinite() { "Infinity".into() } else { share(own) }
}

impl Match {
    fn piece(&mut self, name: &str) -> &mut Piece {
        self.pieces.entry(thing(name)).or_default()
    }

    pub fn prepare_a_thing(&mut self, words: &[&str]) -> bool {
        match *words {
            ["thing", name, index, bodies, ref kinds @ ..] => {
                let own = self.piece(name);
                (own.synced.index, own.bodies) = (number(index), number(bodies));
                (own.is_a_snake, own.is_a_weapon) = (kinds.contains(&"snake"), kinds.contains(&"weapon"));
                own.path = kinds.contains(&"path").then_some(0);
                if kinds.contains(&"piece") {
                    let allow_force_from_client = true;
                    let piece =
                        Destructible { index: number(index), allow_force_from_client, ..Destructible::default() };
                    self.piece(name).synced =
                        NetworkSyncableObject::of(&Part::Destructible(piece)).expect("a destructible piece");
                }
                awake(self, thing(name));
            }
            ["wake-part", at, state] => {
                let Vec3 { y, z, .. } = vector(at);
                self.parts.push(format!("{y},{z}"));
                self.states.push(bytes(state));
                let platform = map_info_syncable_base::awake(self, self.parts.len() - 1, 5.0, [y, z]);
                self.platforms.push(platform);
            }
            ["look", what @ "part.m_CurrentSendTickCount"] => {
                let platform = self.platforms.last().expect("a platform");
                self.told.push(format!("{what} {}", number_in_words(platform.current_send_tick_count)));
            }
            ["at-thing", name, at] => self.piece(name).place = vector(at),
            ["turn-thing", name, turn] => {
                let turn: Vec<f32> = turn.split(',').map(number).collect();
                self.piece(name).rotation = Quat { x: turn[0], y: turn[1], z: turn[2], w: turn[3] };
            }
            ["body-of-thing", _, at, speed] => self.body_of_a_thing = [vector(at), vector(speed)],
            ["hold-thing", name] => self.piece(name).is_held = true,
            ["off-thing", name] => self.piece(name).is_off = true,
            ["match", time] => self.fight_seconds = number(time),
            ["things"] => {
                let all: Vec<Shared> = self.manager.spawned_syncable_objects.iter().map(|(_, own)| own).collect();
                let all = all.into_iter().map(|own| {
                    let name = self.called(own);
                    let synced = &self.pieces.entry(own).or_default().synced;
                    let (turns, listens) = (yes(synced.sync_rotation), yes(synced.is_listening));
                    format!("{name}:{}:{turns}:{}:{listens}", synced.index, synced.dont_sync_for_seconds)
                });
                let all = all.collect::<Vec<_>>().join(" ");
                self.told.push(format!("things {all}"));
            }
            ["look", what @ "NetworkSyncableObject.mHasControl"] => {
                self.told.push(format!("{what} {}", yes(self.manager.syncable_objects_have_control)));
            }
            ["set", what, value] => {
                let Some((name, field)) = what.strip_prefix("thing").and_then(|own| own.split_once('.')) else {
                    return false;
                };
                let is_on = value == "true";
                let own = self.piece(name);
                match field {
                    "m_HardSync" => own.synced.hard_sync = is_on,
                    "m_ShouldDisableAllRigidBodiesOnInit" => own.synced.should_disable_all_rigid_bodies_on_init = is_on,
                    "m_UsesMoveAlongPathUsingForce" => own.synced.uses_move_along_path_using_force = is_on,
                    "m_OnlyRecieveInitState" => own.synced.only_recieve_init_state = is_on,
                    "m_AllowForceFromClient" => own.synced.allow_force_from_client = is_on,
                    "mHasRecievedHelloPackage" => own.synced.has_recieved_hello_package = is_on,
                    "mStopWhenKinematic" => own.synced.stop_when_kinematic = is_on,
                    "mDontSyncPos" => own.synced.dont_sync_pos = is_on,
                    "mIsLerping" => own.synced.is_lerping = is_on,
                    "mIsSnake" => own.synced.is_snake = is_on,
                    "mIsListening" => own.synced.is_listening = is_on,
                    "m_DontSyncForSeconds" => own.synced.dont_sync_for_seconds = number(value),
                    "MoveAlongPathUsingForce.currentTargetId" => own.path = Some(number(value)),
                    _ => return false,
                }
            }
            _ => return false,
        }
        true
    }

    pub fn look_at_a_thing(&mut self, words: &[&str]) -> bool {
        let ["look", what] = *words else { return false };
        let Some((name, field)) = what.strip_prefix("thing").and_then(|own| own.split_once('.')) else { return false };
        let own = self.piece(name).clone();
        let synced = &own.synced;
        let value = match field {
            "mObjectToSync" => if synced.is_snake || synced.update_index < 0 { "null" } else { name }.into(),
            "mIsSnake" => yes(synced.is_snake).into(),
            "mIsLerping" => yes(synced.is_lerping).into(),
            "mHasRecievedHelloPackage" => yes(synced.has_recieved_hello_package).into(),
            "m_OnlyRecieveInitState" => yes(synced.only_recieve_init_state).into(),
            "m_SyncRotation" => yes(synced.sync_rotation).into(),
            "mUpdateIndex" => synced.update_index.max(0).to_string(),
            "m_EndPos" => bits(synced.end_pos.to_array()),
            "m_DistanceToTravel" => bits(synced.distance_to_travel.to_array()),
            "m_TargetAngle" => bits(synced.target_angle.to_array()),
            "m_TimeBetweenPackages" => number_in_words(synced.time_between_packages),
            "m_PositionSpeed" => number_in_words(synced.position_speed),
            "m_AngleToTravel" => number_in_words(synced.angle_to_travel),
            "m_RotationSpeed" => number_in_words(synced.rotation_speed),
            "mCurrentSendTickCount" => number_in_words(synced.current_send_tick_count),
            "m_DontSyncForSeconds" => number_in_words(synced.dont_sync_for_seconds),
            "MoveAlongPathUsingForce.currentTargetId" => own.path.expect("a path").to_string(),
            "SnakeAI.target" => own.target.map_or("null".into(), |player| format!("{}0", self.name_of(player))),
            _ => return false,
        };
        self.told.push(format!("{what} {value}"));
        true
    }

    pub fn play_a_thing(&mut self, words: &[&str]) -> bool {
        let Some((method, with)) = words.split_first() else { return false };
        if let Some(method) = method.strip_prefix("indexes.").or_else(|| method.strip_prefix("UpdateIndexHandler.")) {
            return self.count_the_indexes(method);
        }
        if *method == "synced.LateUpdate" {
            let result = syncable_object_manager::late_update(self, self.now);
            self.throws(result);
            return true;
        }
        if *method == "part.Update" {
            let mut platform = self.platforms.pop().expect("a platform");
            map_info_syncable_base::update(self, &mut platform, self.seconds);
            self.platforms.push(platform);
            return true;
        }
        if *method == "part.GetStartPos" {
            let [y, z] = self.platforms.last().expect("a platform").start_pos;
            self.gives(format!("{y},{z}"));
            return true;
        }
        let Some((name, method)) = method.strip_prefix("thing").and_then(|own| own.split_once('.')) else {
            return false;
        };
        let object = thing(name);
        match (method, with) {
            ("Init", []) => init(self, object),
            ("InitNetworkIndex", [index, turns, waits @ ..]) => {
                let waits = waits.first().map_or(0.0, |seconds| number(seconds));
                self.syncable(object).init_network_index(number(index), *turns == "true", waits);
            }
            ("Start", []) => start(self, object),
            ("UpdateHost", []) => update_host(self),
            ("Update", []) => update(self, object, self.seconds),
            ("LateUpdate", []) => late_update(self, object, self.seconds),
            ("OnDestroy", []) => self.syncable(object).on_destroy(),
            ("SendNewObjectStatePackage", []) => send_new_object_state_package(self, object),
            ("ForceAdded", [body, force, how]) => {
                force_added(self, object, number(body), vector(force), mode(how));
            }
            ("SendDestructMessage", [force, multiplier]) => {
                send_destruct_message(self, object, vector(force), number(multiplier));
            }
            ("NewSnakeTarget", [player]) => new_snake_target(self, object, number(player), self.now),
            ("get_Index", []) => {
                let own = self.syncable(object).index;
                self.gives(own);
            }
            ("get_ListeningForPackages", []) => {
                let own = yes(self.syncable(object).is_listening);
                self.gives(own);
            }
            ("get_DontSyncForSeconds", []) => {
                let own = self.syncable(object).dont_sync_for_seconds;
                self.gives(own);
            }
            ("ListenForPackages", [channel]) => {
                let heard = listen_for_packages(self, object, number(channel), self.now);
                self.throws(heard);
            }
            ("ListenForEventPackages", [channel]) => {
                let heard = listen_for_event_packages(self, object, number(channel), self.now);
                self.throws(heard);
            }
            ("ClampDegrees", [degrees]) => self.gives(clamp_degrees(number(degrees)) + 0.0),
            ("ValidatePackage", [position]) => {
                let [body_position, velocity] = self.body_of_a_thing;
                let is_valid = yes(validate_package(vector(position), body_position, velocity));
                self.gives(is_valid);
            }
            _ => return false,
        }
        true
    }

    fn count_the_indexes(&mut self, method: &str) -> bool {
        let own = &mut self.manager.update_index_handler;
        match method {
            "Awake" => own.awake(),
            "Update" => own.update(),
            "FixedUpdate" => own.fixed_update(),
            "get_UPDATE_INDEX" => {
                let index = own.next_update_index();
                self.gives(index);
            }
            "get_FRAME_UPDATE_INDEX" => self.gives(self.manager.update_index_handler.frame_update_index),
            "get_FRAME_UPDATE_INDEX_FIXED" => self.gives(self.manager.update_index_handler.frame_update_index_fixed),
            _ => return false,
        }
        true
    }

    fn tells_of_a_thing(&mut self, object: Shared, what: &str, rest: impl std::fmt::Display) {
        self.tell(format!("{what} {}{rest}", self.called(object)));
    }
}

impl Things for Match {
    fn syncable(&mut self, object: Shared) -> &mut NetworkSyncableObject {
        &mut self.pieces.entry(object).or_default().synced
    }

    fn synced_objects_without_weapons(&self) -> Vec<Shared> {
        self.pieces.iter().filter(|(_, own)| !own.is_a_weapon).map(|(object, _)| *object).collect()
    }

    fn is_active_and_enabled(&self, object: Shared) -> bool {
        self.pieces.get(&object).is_none_or(|own| !own.is_off)
    }

    fn match_time(&self) -> f32 {
        self.fight_seconds
    }

    fn has_a_snake(&self, object: Shared) -> bool {
        self.pieces.get(&object).is_some_and(|own| own.is_a_snake)
    }

    fn network_force_new_target(&mut self, object: Shared, player: Option<usize>) {
        self.pieces.entry(object).or_default().target = player;
    }

    fn current_position_index(&self, object: Shared) -> Option<u8> {
        self.pieces.get(&object).and_then(|own| own.path)
    }

    fn set_new_position_index(&mut self, object: Shared, index: u8) {
        self.pieces.entry(object).or_default().path = Some(index);
    }

    fn place_and_up_of(&self, object: Shared) -> [Vec3; 2] {
        let own = self.pieces.get(&object).cloned().unwrap_or_default();
        [own.place, turn_vector(own.rotation, vec3(0.0, 1.0, 0.0))]
    }

    fn move_object(&mut self, object: Shared, place: Vec3) {
        self.pieces.entry(object).or_default().place = place;
        self.tells_of_a_thing(object, "moves", format!(" to {}", bits(place.to_array())));
    }

    fn turn_object(&mut self, object: Shared, from: Vec3, toward: Vec3, radians: f32) {
        const FACING: f32 = 2.0;
        let [from, to] = [from, toward].map(|own| bits(own.to_array()));
        self.tell(format!("turns from {from} toward {to} by {}", bits([radians])));
        self.tells_of_a_thing(object, "turns", format!(" {}", bits([0.0, -toward.z, toward.y, FACING])));
    }

    fn init_rigid_bodies(&mut self, _: Shared) {}

    fn count_of_bodies(&self, object: Shared) -> usize {
        self.pieces.get(&object).map_or(0, |own| own.bodies)
    }

    fn is_kinematic(&self, object: Shared) -> bool {
        self.pieces.get(&object).is_some_and(|own| own.is_held)
    }

    fn set_body_kinematic(&mut self, object: Shared, body: usize, is_kinematic: bool) {
        self.tells_of_a_thing(object, "holds", format!("{body} {}", yes(is_kinematic)));
    }

    fn add_force_to_body(&mut self, object: Shared, body: usize, force: Vec3, mode: PushKind) {
        self.tells_of_a_thing(object, "pushes", format!("{body} {} {mode:?}", bits(force.to_array())));
    }

    fn network_force_destruction(&mut self, object: Shared, force: Vec3, multiplier: f32) {
        self.tells_of_a_thing(object, "breaks", format!("{} {}", bits(force.to_array()), bits([multiplier])));
    }
}
