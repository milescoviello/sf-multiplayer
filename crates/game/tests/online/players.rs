use sf_characters::{DamageType, EAchievement, PushKind};
use sf_game::network_player::listening::{
    listen_for_chat_messages, listen_for_dead_packages, listen_for_event_packages, listen_for_position_packages,
    sync_client_chat,
};
use sf_game::network_player::sending::{
    drop_weapon, fall_out, on_talked, send_added_force, send_added_force_and_play_block, send_added_lava_force,
    send_new_client_state_package, throw_weapon, unit_was_damaged, won_with_ricochet,
};
use sf_game::network_player::{
    fixed_update, flush_channels, lerp_local_dummy, set_active, start, take_local_control, update,
};
use sf_game::{Body, ByteVector2, NetworkPlayer, ProjectilePackageStruct, ShortVector2, ThrownByNetwork};
use sf_physics::math::Vec3;

use crate::manager::{Match, vector};
use crate::{bytes, number, yes};

const LIMBS: usize = 3;
const NO_FIGHT: u8 = 0;
const ATTACKING: u8 = 1;

#[derive(Clone, Debug)]
pub struct Figure {
    network: NetworkPlayer,
    is_dead: bool,
    has_control: bool,
    damager: Option<usize>,
    root: Vec3,
    limbs: [Vec3; LIMBS],
    speed: Vec3,
    look: [f32; 2],
    movement: u8,
    stick: f32,
    left_stick: f32,
    just_attacked: bool,
    weapon: u8,
    shots: Vec<ProjectilePackageStruct>,
}

impl Default for Figure {
    fn default() -> Self {
        Self {
            network: NetworkPlayer::default(),
            is_dead: false,
            has_control: false,
            damager: None,
            root: Vec3::ZERO,
            limbs: [Vec3::ZERO; LIMBS],
            speed: Vec3::ZERO,
            look: [0.0; 2],
            movement: 0,
            stick: 0.0,
            left_stick: 0.0,
            just_attacked: false,
            weapon: 0,
            shots: vec![],
        }
    }
}

pub fn bits<const N: usize>(own: [f32; N]) -> String {
    own.map(|part| format!("{:08x}", part.to_bits())).join(",")
}

pub fn share(own: f32) -> String {
    let tenths = f64::from(own) * 10.0;
    if (tenths - tenths.round()).abs() < f64::EPSILON { own.to_string() } else { bits([own]) }
}

pub fn mode(name: &str) -> PushKind {
    let all = [PushKind::Force, PushKind::Impulse, PushKind::VelocityChange, PushKind::Acceleration];
    all.into_iter().find(|own| format!("{own:?}") == name).expect("a way to push")
}

fn damage_type(name: &str) -> DamageType {
    let all = [DamageType::Punch, DamageType::LocalDamage, DamageType::Other];
    all.into_iter().find(|own| format!("{own:?}") == name).expect("a kind of damage")
}

fn shot(text: &str) -> ProjectilePackageStruct {
    let [place, toward, index] = text.split(':').collect::<Vec<_>>()[..] else { panic!("no shot {text}") };
    ProjectilePackageStruct {
        shoot_position: ShortVector2::of(vector(place)),
        shoot_vector: ByteVector2::of(vector(toward)),
        sync_index: number(index),
    }
}

fn rounded(numbers: &[&str], how: impl Fn(f32) -> String) -> String {
    let value = |bits: &&str| f32::from_bits(u32::from_str_radix(bits, 16).expect("the bits of a number"));
    numbers.iter().map(|bits| how(value(bits))).collect::<Vec<_>>().join(" ")
}

impl Match {
    fn body_in(&self, seat: &str) -> usize {
        let client = self.manager.connected_clients[number::<usize>(seat)].as_ref();
        client.and_then(|client| client.player_object).expect("a player")
    }

    fn figure_in(&mut self, seat: &str) -> &mut Figure {
        let player = self.body_in(seat);
        self.figures.entry(player).or_default()
    }

    fn figure(&self, player: usize) -> Figure {
        self.figures.get(&player).cloned().unwrap_or_default()
    }

    pub fn dress(&mut self, words: &[&str]) -> bool {
        match *words {
            ["at-limb", seat, limb, at] => self.figure_in(seat).limbs[number::<usize>(limb)] = vector(at),
            ["at-root", seat, at] => self.figure_in(seat).root = vector(at),
            ["speed", seat, speed] => self.figure_in(seat).speed = vector(speed),
            ["stick", seat, y] => self.figure_in(seat).stick = number(y),
            ["shots", seat, ref shots @ ..] => {
                self.figure_in(seat).shots = shots.iter().map(|text| shot(text)).collect();
            }
            ["damager", seat, by] => self.figure_in(seat).damager = Some(self.body_in(by)),
            ["indexes", _] => {
                let limbs: Vec<String> = (0..LIMBS).map(|limb| limb.to_string()).collect();
                self.told.push(format!("indexes {}", limbs.join(" ")));
            }
            ["manager.set_LastTimeStamp", time] => self.manager.last_time_stamp = number(time),
            ["set", "OptionsHolder.chat", choice] => self.options.chat = number(choice),
            ["make", "ShortVector2", x, y] => {
                let own = ShortVector2 { x: number(x), y: number(y) };
                self.it = (own.to_vector3(), own.to_string());
            }
            ["make", "ByteVector2", x, y] => {
                self.it = (ByteVector2 { x: number(x), y: number(y) }.to_vector3(), "False".into());
            }
            ["it.ToVector3"] => self.gives(bits(self.it.0.to_array())),
            ["it.ToString" | "it.get_UsingBigNumbers"] => self.gives(self.it.1.clone()),
            ["short", ref numbers @ ..] => {
                self.told.push(rounded(numbers, |own| {
                    let ShortVector2 { x, y } = ShortVector2::new([own, own]);
                    format!("{x}/{y}")
                }));
            }
            ["byte", ref numbers @ ..] => {
                self.told.push(rounded(numbers, |own| {
                    let (ByteVector2 { x, y }, big) =
                        (ByteVector2::new([own, own]), ByteVector2::with_big_numbers([own, own]));
                    format!("{x}/{y}/{}", big.y)
                }));
            }
            ["set", what, value] => {
                let Some((owner, field)) = what.split_once('.') else { return false };
                let Some(seat) = owner.strip_prefix("body").or_else(|| owner.strip_prefix("seat")) else {
                    return false;
                };
                let own = self.figure_in(seat);
                match field {
                    "mIsActive" => own.network.is_active = value == "true",
                    "mHasLocalControl" => own.network.has_local_control = value == "true",
                    "mIsLerping" => own.network.is_lerping = value == "true",
                    "mEndPos" => own.network.end_pos = vector(value),
                    "Controller.m_MovementState" => own.movement = number(value),
                    "Controller.mHasControl" => own.has_control = value == "true",
                    "Controller.mLookRotation" => {
                        let (x, y) = value.split_once(',').expect("two numbers");
                        own.look = [number(x), number(y)];
                    }
                    "Fighting.m_WeaponIndex" => own.weapon = number(value),
                    "Fighting.mJustAttacked" => own.just_attacked = value == "true",
                    "CharacterInformation.isDead" => own.is_dead = value == "true",
                    _ => return false,
                }
            }
            _ => return false,
        }
        true
    }

    pub fn look_at_a_player(&mut self, words: &[&str]) -> bool {
        let ["look", what] = *words else { return false };
        let Some((owner, field)) = what.split_once('.') else { return false };
        let Some(seat) = owner.strip_prefix("body").or_else(|| owner.strip_prefix("seat")) else { return false };
        let falls = self.stats.get(&self.body_in(seat)).copied().unwrap_or_default().falls;
        let own = self.figure_in(seat);
        let network = &own.network;
        let value = match field {
            "mUpdateChannel" => network.update_channel.to_string(),
            "mEventChannel" => network.event_channel.to_string(),
            "mIsActive" => yes(network.is_active).into(),
            "mIsLerping" => yes(network.is_lerping).into(),
            "mStartPos" => bits(network.start_pos.to_array()),
            "mEndPos" => bits(network.end_pos.to_array()),
            "lastPackagePosition" => bits(network.last_package_position.to_array()),
            "mCurrentSendTickCount" => share(network.current_send_tick_count),
            "Controller.m_MovementState" => match own.movement {
                0 => "None".into(),
                3 => "Left, Right".into(),
                state => panic!("no name for the movement {state}"),
            },
            "Controller.mLookRotation" => format!("{},{}", own.look[0], own.look[1]),
            "Standing.mLeftStickYValue" => share(own.left_stick),
            "CharacterStats.falls" => falls.to_string(),
            _ => return false,
        };
        self.told.push(format!("{what} {value}"));
        true
    }

    pub fn play_a_player(&mut self, words: &[&str]) -> bool {
        let Some((method, with)) = words.split_first() else { return false };
        let Some((seat, method)) = method.strip_prefix("seat").and_then(|own| own.split_once('.')) else {
            return false;
        };
        let player = self.body_in(seat);
        let result = match (method, with) {
            ("Update", []) => update(self, player, self.seconds),
            ("ListenForPositionPackages", [channel]) => listen_for_position_packages(self, player, number(channel)),
            ("ListenForEventPackages", [channel]) => listen_for_event_packages(self, player, number(channel)),
            ("ListenForDeadPackages", [channel]) => listen_for_dead_packages(self, player, number(channel)),
            ("ListenForChatMessages", [channel]) => listen_for_chat_messages(self, player, number(channel)),
            ("FallOut", [turn, place]) => {
                let turn: Vec<f32> = turn.split(',').map(number).collect();
                fall_out(self, player, turn.try_into().expect("a turn"), vector(place))
            }
            ("SendNewClientStatePackage", []) => send_new_client_state_package(self, player),
            ("UnitWasDamaged", [damage, kills, how @ ..]) => {
                let kind = how.first().map_or(DamageType::Other, |kind| damage_type(kind));
                let toward = (how.get(1) == Some(&"true")).then(|| vector(how[3]));
                unit_was_damaged(self, player, number(damage), *kills == "true", kind, toward)
            }
            _ => return self.play_the_rest(player, method, with),
        };
        self.throws(result);
        true
    }

    fn play_the_rest(&mut self, player: usize, method: &str, with: &[&str]) -> bool {
        match (method, with) {
            ("InitNetworkSpawnID", [id]) => self.network_player(player).init_network_spawn_id(number(id)),
            ("get_NetworkSpawnID", []) => match self.network_player(player).network_spawn_id() {
                Some(id) => self.gives(id),
                None => self.told.push("throws Exception".into()),
            },
            ("get_HasLocalControl", []) => {
                let own = yes(self.network_player(player).has_local_control);
                self.gives(own);
            }
            ("Start", []) => start(self, player),
            ("FixedUpdate", []) => fixed_update(self, player, self.now, self.seconds),
            ("LerpLocalDummy", []) => lerp_local_dummy(self, player, self.now, self.seconds),
            ("TakeLocalControl", []) => take_local_control(self, player),
            ("SetActive", [active]) => set_active(self, player, *active == "true"),
            ("DelaySyncingBy", [frames]) => self.network_player(player).delay_syncing_by(number(frames)),
            ("FlushChannels", []) => flush_channels(self, player),
            ("SyncClientChat", [data]) => sync_client_chat(self, player, &bytes(data)),
            ("ThrowWeapon", [drops, index, at, turn, aim]) => {
                throw_weapon(self, player, (*drops == "true", number(index)), [at, turn, aim].map(|own| vector(own)));
            }
            ("DropWeapon", [index, at, turn]) => drop_weapon(self, number(index), vector(at), vector(turn)),
            ("WonWithRicochet", []) => won_with_ricochet(self, player),
            ("SendAddedForceAndPlayBlock", [limb, force, how, by]) => {
                send_added_force_and_play_block(self, player, (number(limb), number(by)), vector(force), mode(how));
            }
            ("SendAddedLavaForce", [limb, force, how]) => {
                send_added_lava_force(self, player, number(limb), vector(force), mode(how));
            }
            ("SendAddedForce", [limb, force, how]) => {
                send_added_force(self, player, number(limb), vector(force), mode(how));
            }
            ("OnTalked", [text]) => {
                let told = on_talked(self, player, text);
                self.throws(told);
            }
            _ => return false,
        }
        true
    }

    fn tells_of(&mut self, player: usize, what: &str, rest: impl std::fmt::Display) {
        self.tell(format!("{what} {}{rest}", self.name_of(player)));
    }
}

impl Body for Match {
    fn network_player(&mut self, player: usize) -> &mut NetworkPlayer {
        &mut self.figures.entry(player).or_default().network
    }

    fn destroy_network_player(&mut self, player: usize) {
        self.tells_of(player, "destroys", ".NetworkPlayer");
    }

    fn is_dead(&self, player: usize) -> bool {
        self.figure(player).is_dead
    }

    fn has_control(&self, player: usize) -> bool {
        self.figure(player).has_control
    }

    fn damager_of(&self, player: usize) -> Option<usize> {
        self.figure(player).damager
    }

    fn place_of(&self, player: usize) -> Vec3 {
        self.figure(player).root
    }

    fn move_to(&mut self, player: usize, place: Vec3) {
        self.figures.entry(player).or_default().root = place;
        self.tells_of(player, "moves", format!(" to {}", bits(place.to_array())));
    }

    fn places_of_the_limbs(&self, player: usize) -> Vec<Vec3> {
        self.figure(player).limbs.to_vec()
    }

    fn place_of_the_hip(&self, player: usize) -> Vec3 {
        self.figure(player).limbs[0]
    }

    fn velocity_of_the_hip(&self, player: usize) -> Vec3 {
        self.figure(player).speed
    }

    fn hold_the_limbs(&mut self, player: usize, are_held: bool) {
        for limb in 0..self.places_of_the_limbs(player).len() {
            self.tells_of(player, "holds", format!("{limb} {}", yes(are_held)));
        }
    }

    fn add_force(&mut self, player: usize, limb: usize, force: Vec3, mode: PushKind) {
        self.tells_of(player, "pushes", format!("{limb} {} {mode:?}", bits(force.to_array())));
    }

    fn look_rotation(&self, player: usize) -> [f32; 2] {
        self.figure(player).look
    }

    fn take_movement_state(&mut self, player: usize) -> u8 {
        std::mem::take(&mut self.figures.entry(player).or_default().movement)
    }

    fn stick_y(&self, player: usize) -> f32 {
        self.figure(player).stick
    }

    fn set_new_look_rotation(&mut self, player: usize, [x, y]: [f32; 2]) {
        const FACING: f32 = 2.0;
        self.tells_of(player, "turns", format!("-aim {}", bits([0.0, x, y, FACING])));
    }

    fn set_new_movement_type(&mut self, player: usize, movement_type: u8) {
        self.figures.entry(player).or_default().movement = movement_type;
    }

    fn set_new_left_stick_y_value(&mut self, player: usize, y_value: f32) {
        self.figures.entry(player).or_default().left_stick = y_value;
    }

    fn take_fight_state(&mut self, player: usize) -> u8 {
        let attacks = std::mem::take(&mut self.figures.entry(player).or_default().just_attacked);
        if attacks { ATTACKING } else { NO_FIGHT }
    }

    fn current_weapon_index(&self, player: usize) -> u8 {
        self.figure(player).weapon
    }

    fn get_projectile_packages(&mut self, player: usize) -> Vec<ProjectilePackageStruct> {
        std::mem::take(&mut self.figures.entry(player).or_default().shots)
    }

    fn set_fight_state(&mut self, player: usize, state: u8) {
        self.tells_of(player, "SetFightState", format!(" {state}"));
    }

    fn fire_packages(&mut self, player: usize, packages: &[ProjectilePackageStruct], weapon_type: u8) {
        let shot = |own: &ProjectilePackageStruct| {
            let ProjectilePackageStruct { shoot_position: at, shoot_vector: toward, sync_index } = own;
            format!("{},{}:{},{}:{sync_index}", at.x, at.y, toward.x, toward.y)
        };
        let shots = packages.iter().map(shot).collect::<Vec<_>>().join(" ");
        self.tells_of(player, "FirePackages", format!(" [{shots}] {weapon_type}"));
    }

    fn network_pick_up_weapon(&mut self, player: usize, index: u8) {
        self.tells_of(player, "NetworkPickUpWeapon", format!(" {index}"));
    }

    fn network_throw_weapon(&mut self, player: usize, thrown: ThrownByNetwork) {
        let ThrownByNetwork { just_drop, weapon_index, spawn_index, sync_index, .. } = thrown;
        let [at, turn, aim] = [thrown.position, thrown.rotation, thrown.aim_vector].map(|own| bits(own.to_array()));
        let what = format!(" {} {weapon_index} {at} {turn} {aim} {spawn_index} {sync_index}", yes(just_drop));
        self.tells_of(player, "NetworkThrowWeapon", what);
    }

    fn take_damage(&mut self, player: usize, damage: f32, attacker: u8, has_control: bool) {
        self.tells_of(player, "TakeDamage", format!(" {} by {attacker} {}", bits([damage]), yes(has_control)));
    }

    fn on_fall_out(&mut self, player: usize) {
        self.tells_of(player, "OnFallOut", "");
    }

    fn bleed(&mut self, player: usize, place: Vec3, toward: Vec3) {
        const FACING: f32 = 2.0;
        self.tells_of(player, "moves", format!("-blood to {}", bits(place.to_array())));
        self.tells_of(player, "turns", format!("-blood {}", bits([toward.x, toward.y, toward.z, FACING])));
        self.tells_of(player, "lets", "-blood fly at 61");
        self.tells_of(player, "emits", "-blood 20");
    }

    fn play_the_fall(&mut self, player: usize, rotation: [f32; 4], place: Vec3) {
        self.tells_of(player, "turns", format!("-fall {}", bits(rotation)));
        self.tells_of(player, "moves", format!("-fall to {}", bits(place.to_array())));
        self.tells_of(player, "plays", "-fall");
    }

    fn play_punch_sound(&mut self, player: usize) {
        self.tells_of(player, "PlayPunchSound", "-fist");
    }

    fn shows_chat(&self) -> bool {
        const OFF: i32 = 1;
        self.options.chat != OFF
    }

    fn enable_chat(&mut self, player: usize, is_enabled: bool) {
        self.tells_of(player, "switches", if is_enabled { "-chat on" } else { "-chat off" });
    }

    fn talk(&mut self, player: usize, text: &str) {
        self.tells_of(player, "Talk", format!("-chat {text}"));
    }

    fn unlock_achievement(&mut self, achievement: EAchievement) {
        self.tell(format!("unlocks {achievement:?}"));
    }
}
