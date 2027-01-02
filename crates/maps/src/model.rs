use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::draw::ShakingCamera;
use crate::levels::Levels;
use crate::weapon_tiers::WeaponTiers;

pub type NodeId = u32;
pub type EffectId = u16;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct MapPack {
    pub physics: PhysicsSettings,
    pub maps: Vec<GameMap>,
    pub weapons: Vec<Weapon>,
    #[serde(default)]
    pub levels: Levels,
    #[serde(default)]
    pub map_categories: Vec<String>,
    #[serde(default)]
    pub weapon_tiers: WeaponTiers,
    #[serde(default)]
    pub start: Option<StartScene>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StartScene {
    pub tree: Tree,
    pub room: NodeId,
    pub places_in_the_room: Vec<Option<NodeId>>,
    pub door: NodeId,
    pub under_the_manager: Vec<NodeId>,
    pub enabled_on_start: Vec<NodeId>,
    pub disabled_on_start: Vec<NodeId>,
    #[serde(default)]
    pub enabled_when_online: Vec<NodeId>,
    #[serde(default)]
    pub disabled_when_online: Vec<NodeId>,
    pub online_boxes: Vec<BoxOfTheRoom>,
    pub travel: Travel,
    pub words_for_winners: Vec<String>,
    pub words_for_statistics: StatWords,
    pub sounds_for_winners: usize,
    pub statistics: GameMap,
    pub camera: Option<ShakingCamera>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct BoxOfTheRoom {
    pub node: NodeId,
    pub blockers: NodeId,
    pub particles_in_the_room: NodeId,
    pub hosts: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StatPiece {
    Text(String),
    Player,
    Number,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct StatWords {
    pub colors: Vec<String>,
    pub wordings: BTreeMap<String, Vec<Vec<StatPiece>>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Travel {
    pub map: StateAnimation,
    pub starts_at: [f32; 3],
    pub players: Curve,
    pub players_seconds: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PhysicsSettings {
    pub gravity: f32,
    pub step_seconds: f32,
    pub layer_masks: Vec<u32>,
}

impl Default for PhysicsSettings {
    fn default() -> Self {
        Self { gravity: -20.0, step_seconds: 1.0 / 60.0, layer_masks: vec![] }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct EffectNumbers(pub(crate) Vec<(String, i64, Option<EffectId>)>);

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Source {
    Folder(String),
    Workshop(u64),
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct GameMap {
    pub scene: u32,
    pub name: String,
    pub world: String,
    pub spawn_points: Vec<[f32; 3]>,
    pub no_weapon_drops: bool,
    #[serde(default)]
    pub dont_spawn_bots: bool,
    pub extra_weapon_delay: f32,
    #[serde(default)]
    pub map_size: Option<f32>,
    pub tree: Tree,
    #[serde(default)]
    pub places_in_file: Vec<NodeId>,
    #[serde(default)]
    pub meta_data: Vec<String>,
    #[serde(default)]
    pub source: Option<Source>,
    #[serde(default)]
    pub built_by_hand: Option<BuiltByHand>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct BuiltByHand {
    pub seeds_from_the_clock: bool,
    pub sizes_after_it_was_made: Vec<(NodeId, [f32; 3])>,
    pub goes_at_once: Vec<NodeId>,
    pub moves_to: [f32; 3],
}

impl GameMap {
    #[must_use]
    pub fn can_spawn_bots(&self) -> bool {
        !self.dont_spawn_bots
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Weapon {
    pub id: u8,
    pub name: String,
    pub category: String,
    pub rarity: u8,
    pub selected: bool,
    #[serde(default = "default_category_active")]
    pub category_active: bool,
}

fn default_category_active() -> bool {
    true
}

fn a_second() -> f32 {
    1.0
}

impl Default for Weapon {
    fn default() -> Self {
        Self { id: 0, name: String::new(), category: String::new(), rarity: 0, selected: false, category_active: true }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Makes {
    pub shots: Vec<Option<Tree>>,
    pub effects: Vec<Tree>,
    pub spawnables: Vec<Tree>,
    #[serde(default)]
    pub present: Option<Tree>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Tree {
    pub name: String,
    pub nodes: Vec<Node>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Node {
    pub name: String,
    pub parent: Option<NodeId>,
    pub active: bool,
    pub layer: u8,
    pub position: [f32; 3],
    pub rotation: [f32; 4],
    pub scale: [f32; 3],
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<Part>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub file_orders: Vec<i64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "part", rename_all = "snake_case")]
pub enum Part {
    Body(Body),
    Collider(Collider),
    Joint(Joint),
    ConstantForce(ConstantForce),
    Synced(Synced),
    Destructible(Destructible),
    StaysKinematic,
    Prop,
    MaxAngularVelocity {
        radians_per_second: f32,
    },
    HiddenBelowScreen,
    CollisionEvent {
        calls: Vec<Call>,
        ignore_seconds: f32,
        accepts: AcceptedCollisions,
    },
    FallingRock,
    GathersWhatIsBelow,
    TimeEvent {
        seconds: f32,
        calls: Vec<Call>,
        repeat: bool,
        disable_after: f32,
        once: bool,
        enabled: bool,
    },
    AnyInputEvent {
        calls: Vec<Call>,
    },
    DisableIfPlayed,
    CodeAnimation(CodeAnimation),
    Animator(crate::animation::Animator),
    CountsDown {
        shows: [NodeId; 4],
        seconds_each: f32,
    },
    FacesTheCamera,
    PlacedByTheCamera,
    BossTimer {
        weapon: Option<NodeId>,
        phase_ring: Option<NodeId>,
        text: Option<NodeId>,
        count: Option<NodeId>,
    },
    StateAnimation(StateAnimation),
    Spin {
        degrees_per_second: [f32; 3],
        start_seconds: f32,
        delay: f32,
        curve: Curve,
    },
    GhostPlatform {
        on_seconds: f32,
        off_seconds: f32,
        start_after: f32,
        start_on: bool,
        send_rate: f32,
    },
    PathMover(PathMover),
    Pillar {
        value: f32,
        value_cap: f32,
        is_stood_on: bool,
        multiplier: f32,
        send_rate: f32,
    },
    RandomPitch {
        min: f32,
        max: f32,
    },
    RandomValue {
        min: f32,
        max: f32,
    },
    ObjectSpawner {
        spawnable: u16,
        start_delay: f32,
        rate: f32,
        random: f32,
        limit: i32,
        sync_position: bool,
    },
    AreaSpawner(AreaSpawner),
    SnakeSpawner {
        spawns: Vec<Spawn>,
    },
    DelayedSpawn(DelayedSpawn),
    SpawnObject(SpawnObject),
    Explosion(Explosion),
    BlackHole,
    Snake(Snake),
    LaunchForce {
        velocity: f32,
        whole_tree: bool,
        own_forward: bool,
    },
    SteadyMove {
        speed: f32,
    },
    Wobble {
        friction: f32,
        movement_multiplier: f32,
        input_velocity: f32,
        lerp_back_speed: f32,
    },
    WobbleTrigger {
        multiplier: f32,
    },
    WobbleRotation {
        wobble: NodeId,
        rotation_amount: f32,
        save_start_value: bool,
        speed: f32,
    },
    Translate {
        move_vector: [f32; 3],
        start_curve: Curve,
        seconds_to_start: f32,
        seconds_before_starting: f32,
    },
    OutOfBoundsEvent {
        calls: Vec<Call>,
        min: [f32; 2],
        max: [f32; 2],
    },
    PlayRandomClip {
        clips: i32,
        enabled: bool,
    },
    IceDestructionAudio {
        clips: i32,
    },
    RandomMaterial {
        possible_materials: i32,
    },
    ParticleTrigger {
        particles: Option<NodeId>,
        multiplier: f32,
        cap: i32,
        clips: i32,
    },
    TriggerDamageOnce {
        damage: f32,
        force: f32,
        shake: f32,
    },
    RemovedOffScreen,
    RemovedOnLevelChange,
    GhostGun,
    BombSpawn,
    RandomObjects {
        nodes: Vec<NodeId>,
    },
    WeaponPickup {
        id: i32,
        up_force: f32,
        fly_up_after: f32,
        #[serde(default = "a_second")]
        cant_be_pickled_up_for: f32,
        unending: bool,
        send_the_movement_ability: Option<usize>,
    },
    InitWeaponPickUpOnAwake,
    RemoveAfter {
        seconds: f32,
    },
    RandomSize {
        between: [f32; 2],
        curve: Curve,
    },
    RandomVariation {
        scale: f32,
        position: f32,
        rotation: f32,
    },
    KillingFloor,
    Impact(Impact),
    ShakeOnImpact(ShakeOnImpact),
    SpawnStickyObject {
        sticky_object: EffectId,
    },
    DamageEvent {
        damage: f32,
        inverse: bool,
    },
    ForceEvent {
        force: f32,
        torso_force: f32,
    },
    AddForceToSticky {
        force: f32,
    },
    StickyObject {
        ignore_rotation: bool,
        rotation_speed: f32,
        offset: f32,
    },
    HurtsWhatItTouches {
        damage: f32,
        push: f32,
        recoil: f32,
    },
    SparesItsMaker,
    Lives {
        health: f32,
        since_damage: f32,
        has_weakness: bool,
    },
    Flesh {
        softness: f32,
    },
    Torso,
    Glue,
    BluntCollision {
        special_effect: String,
    },
    AttachObject {
        limit: f32,
        spring: f32,
    },
    ShakesTheCamera(Shake),
    Shrinks {
        seconds: f32,
    },
    EnablesAfterFrame {
        node: NodeId,
    },
    HostLever {
        lever: NodeId,
        is_on: bool,
    },
    Enables {
        node: NodeId,
        seconds: f32,
    },
    RayCast {
        mask: u32,
    },
    SetPositionByRayCast {
        target: NodeId,
    },
    SetScaleByRayCast,
    Blinks {
        node: NodeId,
        on_seconds: f32,
        off_seconds: f32,
    },
    Follows {
        node: NodeId,
        sets_local_place: bool,
        lowest: [f32; 2],
        highest: [f32; 2],
        multiplier: f32,
    },
    LavaFlow(LavaFlow),
    BurnsInside {
        damage_per_second: f32,
        push_per_second: f32,
    },
    Beam {
        seconds: f32,
        from: NodeId,
        to: NodeId,
        explosion: NodeId,
        #[serde(default)]
        damage: f32,
        #[serde(default)]
        shake: f32,
    },
    Treadmill,
    TurnsIntoItsMotion,
    LiftsMoreWhenRising,
    SteadyForce {
        direction: Direction,
        amount: f32,
    },
}

impl Part {
    pub fn is_ground_weapon(&self) -> bool {
        matches!(self, Self::WeaponPickup { fly_up_after, .. } if *fly_up_after >= f32::MAX)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Body {
    #[serde(default)]
    pub file_order: i64,
    pub mass: f32,
    pub drag: f32,
    pub angular_drag: f32,
    pub gravity: bool,
    pub kinematic: bool,
    #[serde(default)]
    pub is_smoothed: bool,
    #[serde(default)]
    pub collides_continuously: bool,
    pub constraints: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Collider {
    #[serde(default)]
    pub file_order: i64,
    pub shape: Shape,
    pub trigger: bool,
    pub enabled: bool,
    pub surface: Surface,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hazard: Option<Hazard>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Hazard {
    Lava,
    Kill,
    Edge,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Surface {
    pub dynamic_friction: f32,
    pub static_friction: f32,
    pub bounciness: f32,
    pub friction_combine: Combine,
    pub bounce_combine: Combine,
}

impl Default for Surface {
    fn default() -> Self {
        Self {
            dynamic_friction: 0.6,
            static_friction: 0.6,
            bounciness: 0.0,
            friction_combine: Combine::Average,
            bounce_combine: Combine::Average,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Combine {
    Average,
    Multiply,
    Minimum,
    Maximum,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "shape", rename_all = "snake_case")]
pub enum Shape {
    Box { center: [f32; 3], size: [f32; 3] },
    Sphere { center: [f32; 3], radius: f32 },
    Capsule { center: [f32; 3], radius: f32, height: f32, axis: u8 },
    Mesh { vertices: Vec<[f32; 3]>, triangles: Vec<[u32; 3]>, convex: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Motion {
    Locked,
    Limited,
    Free,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Drive {
    pub spring: f32,
    pub damper: f32,
    pub max_force: f32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct ConstantForce {
    pub force: [f32; 3],
    pub relative_force: [f32; 3],
    #[serde(default)]
    pub torque: [f32; 3],
    #[serde(default)]
    pub relative_torque: [f32; 3],
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Give {
    pub spring: f32,
    pub damper: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Joint {
    #[serde(default)]
    pub file_order: i64,
    pub connected: Option<NodeId>,
    pub anchor: [f32; 3],
    pub connected_anchor: [f32; 3],
    #[serde(default)]
    pub finds_connected_anchor: bool,
    pub axis: [f32; 3],
    pub secondary_axis: [f32; 3],
    pub linear: [Motion; 3],
    pub angular: [Motion; 3],
    pub linear_limit: f32,
    pub twist_limits: [f32; 2],
    pub swing_limits: [f32; 2],
    #[serde(default)]
    pub linear_give: Give,
    #[serde(default)]
    pub twist_give: Give,
    #[serde(default)]
    pub swing_give: Give,
    pub linear_drives: [Drive; 3],
    pub twist_drive: Drive,
    pub swing_drive: Drive,
    pub target_position: [f32; 3],
    pub collide_connected: bool,
    #[serde(default)]
    pub projection_distance: Option<f32>,
    pub break_force: Option<f32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Synced {
    pub index: u16,
    pub send_rate: f32,
    pub allow_force_from_client: bool,
    pub hard_sync: bool,
    pub sync_rotation: bool,
    pub only_initial_state: bool,
    pub uses_move_along_path: bool,
    pub disables_bodies_on_init: bool,
    pub stops_when_kinematic: bool,
}

impl Default for Synced {
    fn default() -> Self {
        Self {
            index: 0,
            send_rate: 5.0,
            allow_force_from_client: true,
            hard_sync: false,
            sync_rotation: true,
            only_initial_state: false,
            uses_move_along_path: true,
            disables_bodies_on_init: true,
            stops_when_kinematic: false,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Destructible {
    pub index: u16,
    pub allow_force_from_client: bool,
    pub threshold: f32,
    pub simple: bool,
    pub event: bool,
    pub middle: [f32; 3],
    pub calls: Vec<Call>,
    pub ice_destruction_audio: Option<NodeId>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Call {
    pub node: NodeId,
    #[serde(flatten)]
    pub action: CallAction,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum CallAction {
    SetActive { on: bool },
    PlayAnimation,
    RockGo,
    RockFall,
    SwitchState,
    SetKinematic { on: bool },
    StartCounting,
    CountDown,
    Spawn,
    SpawnObject,
    Explode { which: Option<usize> },
    Destroy,
    PlayMoves,
    FireTimeEvent,
    StopTimeEvent,
    StopAndHideTimeEvent,
    EnableCollider { on: bool },
    DamageEvent,
    ForceEvent,
    Shake { which: Option<usize> },
    KillAllOutOfRange,
    PlayDestruction,
    PlayParticles,
    StopParticles,
    PlayOneShot { clip: i64 },
    StartMusic,
    PlaySound,
    EnableRandomClip,
    EnableTranslate { on: bool },
    GoOutOfBounds,
    StopAnimations,
    FreeParticles,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shake {
    pub in_the_world: [f32; 3],
    pub in_itself: [f32; 3],
    pub toward_the_camera: f32,
    pub strength: f32,
    pub at_start: bool,
    pub after_seconds: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AcceptedCollisions {
    Any,
    Player,
    NonPlayer,
}

/// `CodeAnimation` and `CodeStateAnimation` each have one of their own in the game, with the two in the other order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnimationType {
    Scale,
    Position,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Curve {
    pub keys: Vec<Key>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Key {
    pub time: f32,
    pub value: f32,
    #[serde(with = "slope")]
    pub slope_in: f32,
    #[serde(with = "slope")]
    pub slope_out: f32,
}

mod slope {

    use serde::{Deserialize, Deserializer, Serializer};

    #[allow(clippy::trivially_copy_pass_by_ref)]
    pub fn serialize<S>(value: &f32, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        if value.is_finite() { serializer.serialize_f32(*value) } else { serializer.serialize_none() }
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<f32, D::Error>
    where
        D: Deserializer<'de>,
    {
        Ok(Option::<f32>::deserialize(deserializer)?.unwrap_or(f32::INFINITY))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CodeAnimation {
    pub animates: AnimationType,
    pub looping: bool,
    pub play_on_awake: bool,
    pub disables_object: bool,
    pub in_real_time: bool,
    pub axes: [bool; 3],
    pub curve: Curve,
    pub duration: f32,
    pub random_duration: f32,
    pub multiplier: f32,
    pub first_delay: f32,
    pub loops: i32,
    pub on_end: Vec<Call>,
    pub synced: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StateAnimation {
    pub animates: AnimationType,
    pub starts_in_first: bool,
    pub rect_scale: bool,
    pub scale_with_time_scale: bool,
    pub dont_play_for: f32,
    pub axes: [bool; 3],
    pub first: StateCurve,
    pub second: StateCurve,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StateCurve {
    pub curve: Curve,
    pub duration: f32,
    pub multiplier: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PathMover {
    pub can_play: bool,
    pub auto: bool,
    pub force: f32,
    pub change_delay: f32,
    pub speed_up_seconds: f32,
    pub targets: Vec<NodeId>,
    pub positions: Vec<[f32; 3]>,
    pub force_multipliers: Vec<f32>,
    pub start_delay: f32,
    pub send_rate: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LavaFlow {
    pub target: f32,
    pub always_on: bool,
    pub burning: NodeId,
    pub start: NodeId,
    pub end: NodeId,
    pub source: NodeId,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DelayedSpawn {
    pub seconds: f32,
    pub removes_self: bool,
    pub waits_for_start: bool,
    pub turned: Option<[f32; 3]>,
    pub makes: Option<EffectId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpawnObject {
    pub obj: Option<EffectId>,
    pub can_only_be_called_once: bool,
    pub identity_rotation: bool,
    pub mirror_layers: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShakeOnImpact {
    pub ignore_rigidbodies: bool,
    pub amount: f32,
    pub threshold: f32,
    pub scale_with_impact: bool,
    pub impact_clips: i32,
}

impl Default for ShakeOnImpact {
    fn default() -> Self {
        Self { ignore_rigidbodies: true, amount: 0.0, threshold: 0.0, scale_with_impact: false, impact_clips: 0 }
    }
}

impl ShakeOnImpact {
    pub fn start<Speaker>(linked: Option<Speaker>, on_its_own_object: Option<Speaker>) -> Option<Speaker> {
        linked.or(on_its_own_object)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Impact {
    pub never_stops: bool,
    pub removed_after: Option<f32>,
    pub makes: Option<EffectId>,
    pub calls: Vec<Call>,
    #[serde(default)]
    pub faces: Faces,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Faces {
    #[default]
    AsItFlew,
    AwayFromTheWall,
    Nowhere,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Explosion {
    pub radius: f32,
    pub force: f32,
    pub non_player_force: f32,
    pub non_player_velocity_change: f32,
    pub damage: f32,
    pub screen_shake_force: f32,
    pub fall: f32,
    pub auto: bool,
    pub only_this_layer: i32,
    pub spam: bool,
    pub remove_force: bool,
    pub stop_after: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Snake {
    pub head: Option<NodeId>,
    pub segments: Vec<NodeId>,
    pub speed: f32,
    pub gravity: f32,
    pub reach: f32,
    pub sight: f32,
    #[serde(default)]
    pub pull: f32,
    #[serde(default)]
    pub pull_down: f32,
    #[serde(default)]
    pub bite: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AreaSpawner {
    pub spawnable: u16,
    pub center: [f32; 3],
    pub spread: [f32; 3],
    pub cooldown: f32,
    pub random_cooldown: f32,
    pub at_node: bool,
    pub turns: bool,
    pub removed_off_screen: bool,
    pub always: bool,
    pub sync_position: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Spawn {
    pub spawnable: u16,
    pub rotation: [f32; 3],
    pub position: [f32; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Right,
    Up,
    Forward,
}
