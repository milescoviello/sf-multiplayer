use sf_maps::draw::{ProjectileCollision, RayCastForward};
use sf_maps::{Body, Collider, Curve, Drive, Give, Joint, Key, Motion, Node, Part, Shape, Surface, Tree};
use sf_physics::math::{Quat, Vec3, vec3};
use sf_physics::unity::Local;
use sf_stage::Coroutines;

use crate::{
    Anatomy, Armament, Balance, BlockHandler, BodyPart, CharacterInformation, Fighting, Flight, GrabHandler,
    HealthHandler, Limb, Movement, OnHit, PunchForce, RigidbodyMovement, RigidbodySettings, Rotation,
    SetMovementAbility, Shot, Standing, StepController, Weapon, WeaponEvents,
};

const FROZEN_ACROSS: u8 = 2;

struct Piece {
    limb: Limb,
    on: Option<Limb>,
    at: [f32; 3],
    size: [f32; 3],
    mass: f32,
}

const fn piece(limb: Limb, on: Option<Limb>, at: [f32; 3], size: [f32; 3], mass: f32) -> Piece {
    Piece { limb, on, at, size, mass }
}

const PIECES: [Piece; 14] = [
    piece(Limb::Head, Some(Limb::Neck), [0.0, 1.8, 0.0], [0.3, 0.3, 0.3], 5.0),
    piece(Limb::Neck, Some(Limb::Torso), [0.0, 1.55, 0.0], [0.2, 0.2, 0.2], 5.0),
    piece(Limb::LeftArm, Some(Limb::Torso), [-0.3, 1.4, 0.0], [0.3, 0.2, 0.2], 5.0),
    piece(Limb::LeftElbow, Some(Limb::LeftArm), [-0.6, 1.4, 0.0], [0.3, 0.2, 0.2], 5.0),
    piece(Limb::LeftHand, Some(Limb::LeftElbow), [-0.85, 1.4, 0.0], [0.2, 0.2, 0.2], 5.0),
    piece(Limb::RightArm, Some(Limb::Torso), [0.3, 1.4, 0.0], [0.3, 0.2, 0.2], 5.0),
    piece(Limb::RightElbow, Some(Limb::RightArm), [0.6, 1.4, 0.0], [0.3, 0.2, 0.2], 5.0),
    piece(Limb::RightHand, Some(Limb::RightElbow), [0.85, 1.4, 0.0], [0.2, 0.2, 0.2], 5.0),
    piece(Limb::Torso, Some(Limb::Hip), [0.0, 1.3, 0.0], [0.3, 0.3, 0.3], 20.0),
    piece(Limb::Hip, None, [0.0, 1.0, 0.0], [0.3, 0.3, 0.3], 20.0),
    piece(Limb::LeftLeg, Some(Limb::Hip), [-0.1, 0.65, 0.0], [0.15, 0.4, 0.2], 10.0),
    piece(Limb::LeftKnee, Some(Limb::LeftLeg), [-0.1, 0.22, 0.0], [0.15, 0.4, 0.2], 5.0),
    piece(Limb::RightLeg, Some(Limb::Hip), [0.1, 0.65, 0.0], [0.15, 0.4, 0.2], 10.0),
    piece(Limb::RightKnee, Some(Limb::RightLeg), [0.1, 0.22, 0.0], [0.15, 0.4, 0.2], 5.0),
];

fn node(name: &str, parent: Option<u32>, position: [f32; 3], scale: [f32; 3], parts: Vec<Part>) -> Node {
    Node {
        name: name.into(),
        parent,
        active: true,
        layer: 0,
        position,
        rotation: [0.0, 0.0, 0.0, 1.0],
        scale,
        parts,
        file_orders: vec![],
    }
}

pub fn cube(file_order: i64) -> Part {
    let shape = Shape::Box { center: [0.0; 3], size: [1.0; 3] };
    Part::Collider(Collider {
        file_order,
        shape,
        trigger: false,
        enabled: true,
        surface: Surface::default(),
        hazard: None,
    })
}

fn joint(file_order: i64, own: &Piece) -> Option<Part> {
    let on = PIECES.iter().find(|other| Some(other.limb) == own.on)?;
    let toward = |from: &Piece, to: &Piece| [0, 1, 2].map(|axis| (to.at[axis] - from.at[axis]) * 0.5 / from.size[axis]);
    Some(Part::Joint(Joint {
        file_order,
        connected: Some(on.limb as u32 + 1),
        anchor: toward(own, on),
        connected_anchor: toward(on, own),
        finds_connected_anchor: false,
        axis: [1.0, 0.0, 0.0],
        secondary_axis: [0.0, 1.0, 0.0],
        linear: [Motion::Locked; 3],
        angular: [Motion::Limited; 3],
        linear_limit: 0.0,
        twist_limits: [-40.0, 40.0],
        swing_limits: [20.0, 20.0],
        linear_give: Give::default(),
        twist_give: Give::default(),
        swing_give: Give::default(),
        linear_drives: [Drive::default(); 3],
        twist_drive: Drive::default(),
        swing_drive: Drive::default(),
        target_position: [0.0; 3],
        collide_connected: false,
        projection_distance: Some(0.1),
        break_force: None,
    }))
}

fn tree() -> Tree {
    let mut nodes = vec![node("Puppet", None, [0.0; 3], [1.0; 3], vec![])];
    for (own, order) in PIECES.iter().zip(1..) {
        let body = Body {
            file_order: order,
            mass: own.mass,
            drag: 0.0,
            angular_drag: 0.05,
            gravity: true,
            kinematic: false,
            is_smoothed: false,
            collides_continuously: false,
            constraints: if own.limb == Limb::Hip { FROZEN_ACROSS } else { 0 },
        };
        let parts = [Part::Body(body), cube(order), Part::Flesh { softness: 1.0 }].into_iter().chain(joint(order, own));
        nodes.push(node("limb", Some(0), own.at, own.size, parts.collect()));
    }
    Tree { name: "Puppet".into(), nodes }
}

fn curve(points: &[(f32, f32)]) -> Curve {
    let slope = |index: usize| match (points.get(index), points.get(index + 1)) {
        (Some(from), Some(to)) => (to.1 - from.1) / (to.0 - from.0),
        _ => 0.0,
    };
    let key = |(index, (time, value)): (usize, &(f32, f32))| Key {
        time: *time,
        value: *value,
        slope_in: index.checked_sub(1).map_or(0.0, slope),
        slope_out: slope(index),
    };
    Curve { keys: points.iter().enumerate().map(key).collect() }
}

pub fn ground(position: [f32; 3], scale: [f32; 3]) -> Tree {
    Tree { name: "Ground".into(), nodes: vec![node("ground", None, position, scale, vec![cube(0)])] }
}

pub const GUN: usize = 0;
pub const SWORD: usize = 1;

fn weapon(is_gun: bool) -> Weapon {
    Weapon {
        is_gun,
        shoots_when_swung: false,
        charge: 1.0,
        is_energy_based: false,
        full_auto: is_gun,
        cooldown: if is_gun { 0.1 } else { 0.5 },
        spread: 0.0,
        recoil: 5.0,
        torso_recoil: 0.0,
        shots_before_reload: 0,
        reload_time: 0.0,
        shoots_all_bullets: false,
        start_bullets: 3,
        movement_multiplier: 1.0,
        position_force: 10_000.0,
        rotation_force: 10_000.0,
        swing_force_multiplier: 7.0,
        gradual_rotation_speed: 10_001.0,
        swing_time: 0.3,
        swing_torque: 0.0,
        inverse_direction_during_windup: false,
        curve: curve(&[(0.0, 0.0), (0.2, 1.0), (1.0, 0.0)]),
        seconds_of_use: 5.0,
        shoot_delay: 0.0,
        shoots_where_aimed: false,
        spins_when_thrown: true,
        is_boss_only: false,
        shake: 0.2,
        lasts_seconds: 0.0,
        is_lost_on_reload: false,
        turns_into: None,
        rests_seconds_once_lost: 0.0,
        phase_name: None,
        needed_objects: vec![],
        clips: 2,
        draw_sounds: 1,
        drop_sound: 0,
        can_no_change_pitch: false,
        pitch_fix: 1.0,
        volume_fix: 1.0,
    }
}

fn body(mass: f32, constraints: u8) -> Part {
    let gravity = constraints != 0;
    let (drag, angular_drag) = (3.0, 0.0);
    Part::Body(Body {
        file_order: 0,
        mass,
        drag,
        angular_drag,
        gravity,
        kinematic: false,
        is_smoothed: false,
        collides_continuously: false,
        constraints,
    })
}

fn shot() -> Shot {
    let settings = sf_maps::draw::Flight {
        node: 0,
        starts_ahead: None,
        forward: RayCastForward {
            speed: 80.0,
            friction: 0.0,
            hard_friction: false,
            mask: u32::MAX,
            dont_change_mask: false,
            spread: 0.0,
            ignore_players: false,
            ignore_rotation: false,
            only_bosses: false,
        },
        collision: ProjectileCollision {
            force: 500.0,
            torso_force: 0.0,
            damage: 30.0,
            seconds_to_reach_full_damage: 0.0,
            hard_damage_scale: false,
            freezes: false,
            seconds_to_destroy_after_collision: 0.5,
            never_stop: false,
            stop_moving_when_hit_something: false,
            give_local_damage_only: false,
            clips: 3,
            clips2: 0,
        },
        bounce: None,
        gravity: None,
        removes_particles: false,
    };
    let flight = Flight {
        node: 0,
        own_and_parents: vec![Local { position: Vec3::ZERO, rotation: Quat::IDENTITY, scale: vec3(1.0, 1.0, 1.0) }],
        settings,
        on_hit: OnHit::default(),
        lasts_seconds: f32::MAX,
        is_a_snipers: false,
        spawns_after: None,
    };
    Shot {
        flights: vec![flight],
        seconds: 5.0,
        shakes_at_start: vec![],
        draws_when_awake: vec![],
        clips_at_the_start: 0,
        shells_fly_for: 0.0,
        solid: None,
        goes_with_the_level: false,
        flight_with_the_speaker: None,
    }
}

fn armament(number: usize, is_gun: bool) -> Armament {
    let whole = |holder, parts| node("Weapon", holder, [0.0; 3], [1.0; 3], parts);
    let bar = |weapon| node("bar", Some(weapon), [0.0, 0.0, 0.5], [0.1, 0.1, 1.2], vec![cube(1)]);
    let holder = node("Puppet", None, [0.0; 3], [1.0; 3], vec![]);
    let place = |z: f32| Local { position: vec3(0.0, 0.0, z), rotation: Quat::IDENTITY, scale: vec3(1.0, 1.0, 1.0) };
    let lies = vec![
        body(60.0, FROZEN_ACROSS),
        Part::WeaponPickup {
            id: number as i32,
            up_force: 0.0,
            fly_up_after: 7.0,
            cant_be_pickled_up_for: 1.0,
            unending: false,
            send_the_movement_ability: None,
        },
        Part::RemoveAfter { seconds: 60.0 },
    ];
    let blade = PunchForce { damage_multiplier: 3.0, unblockable: true, ..PunchForce::default() };
    Armament {
        leftover: None,
        name: "Weapon".into(),
        tree: Tree { name: "Weapon".into(), nodes: vec![holder, whole(Some(0), vec![body(5.0, 0)]), bar(1)] },
        node: 1,
        grip: place(0.0),
        grip_follows_the_aim: None,
        aimers: vec![],
        events: WeaponEvents::default(),
        muzzle: vec![place(1.2)],
        settings: weapon(is_gun),
        upright: None,
        punch_forces: if is_gun { vec![] } else { vec![(1, blade)] },
        body_part: Some(BodyPart { is_gun: true, ..BodyPart::of_flesh(0.5) }),
        blinks: false,
        zone: None,
        parts: vec![],
        spin: None,
        bow: None,
        shot: is_gun.then(shot),
        draws_when_a_shot_awakes: 0,
        drop: Some(Tree { name: "Weapon".into(), nodes: vec![whole(None, lies), bar(0)] }),
        saw: None,
        durations_of_what_it_needs: vec![],
        durations_of_its_parts: vec![],
    }
}

fn rig(limb: Limb, force_multiplier: f32) -> RigidbodyMovement {
    RigidbodyMovement { body: Some(limb as usize), force_multiplier, movement_curve: curve(&[]) }
}

pub fn puppet() -> Anatomy {
    let stand_force_curve = curve(&[(1.0, 1.0), (1.7, 0.4), (2.0, 0.0)]);
    Anatomy {
        tree: tree(),
        nodes: (1..=PIECES.len()).collect(),
        hip_scale: vec3(0.3, 0.3, 0.3),
        information: CharacterInformation {
            since_wall: 1.0,
            since_fallen: 2.0,
            since_thrown: 1.0,
            ..CharacterInformation::default()
        },
        standing: Standing {
            rigs_to_lift: [Limb::Head, Limb::Torso, Limb::Hip].map(|limb| rig(limb, 1.0)).into(),
            stand_force_curve,
            get_up_curve: curve(&[(0.0, 0.0), (1.0, 1.0)]),
            stand_force_multiplier: 6000.0,
            gravity_force_multiplier: 3000.0,
            gravity: 0.0,
            duck_rig: Some(Limb::Torso as usize),
            are_knee_forces_enabled: true,
            left_stick_y_value: 0.0,
            use_gravity: true,
        },
        movement: Movement {
            rigs_to_move: vec![rig(Limb::Torso, 700.0)],
            force_multiplier: 3000.0,
            jump_force_multiplier: 20.0,
            jump_time: 0.0,
            fly_velocity: Vec3::ZERO,
            jump_clips: 3,
        },
        rotation: Rotation { looking_right: true, rotation_force: 5000.0 },
        rigidbody_settings: RigidbodySettings {
            drag: 5.0,
            max_angular_velocity: 1000.0,
            weight_multiplier: 1.0,
            drag_handlers: vec![],
            fallen: false,
        },
        grab_handler: GrabHandler::default(),
        block_handler: BlockHandler { clips: 1, block_connect_clips: 1, ..BlockHandler::default() },
        step_controller: StepController {
            leg_angle: 40.0,
            switch_time: 0.2,
            steps: 4,
            counter: 0.0,
            coroutines: Coroutines::default(),
        },
        balance: Balance { balance_force: 1.0 },
        fighting: Fighting {
            punch_force: 100_000.0,
            punch_curve: curve(&[(0.0, 0.0), (0.2, 1.0), (1.0, 0.0)]),
            punch_time: 0.15,
            swings: 3,
            throws: 2,
            movement_multiplier: 1.0,
            ..Fighting::default()
        },
        punch_forces: Limb::ALL
            .map(|limb| {
                (!matches!(limb, Limb::Head | Limb::Neck | Limb::Torso | Limb::Hip)).then(|| PunchForce {
                    clips: 5,
                    clips_block: 1,
                    ..PunchForce::default()
                })
            })
            .into(),
        health_handler: HealthHandler::start(100.0, 5.0, true),
        movement_ability: SetMovementAbility::default(),
        makes: std::sync::Arc::default(),
        bursts: std::sync::Arc::default(),
        armory: [armament(GUN, true), armament(SWORD, false)].into(),
        hand_scale: vec3(0.2, 0.2, 0.2),
        body_parts: vec![BodyPart::of_flesh(1.0); PIECES.len()],
        aim_distance: 0.7,
        aim_starts_at: Quat::IDENTITY,
        joint_animations: vec![],
        knee_forces: vec![
            (Limb::LeftKnee as usize, vec3(0.0, -600.0, 0.0)),
            (Limb::RightKnee as usize, vec3(0.0, -600.0, 0.0)),
        ],
        random_durations: vec![0.0; 3],
        parry_particles: 2,
    }
}

#[cfg(test)]
pub(crate) fn heavy_piece(middle: [f32; 3]) -> Tree {
    let destructible = sf_maps::Destructible { threshold: 1.0, middle, ..Default::default() };
    let body = Body {
        file_order: 0,
        mass: 800.0,
        drag: 0.0,
        angular_drag: 0.0,
        gravity: true,
        kinematic: false,
        is_smoothed: false,
        collides_continuously: false,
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

#[cfg(test)]
pub(crate) fn two_players(is_network_match: bool) -> (sf_stage::Stage, crate::Brawl) {
    let mut stage = sf_stage::Stage::new(&sf_maps::PhysicsSettings::default());
    let mut brawl = crate::Brawl::new(puppet());
    stage.side = if is_network_match { sf_stage::Side::Guest } else { sf_stage::Side::Alone };
    brawl.clock = 1.0;
    for along in [5.0, -5.0] {
        brawl.join(&mut stage, vec3(0.0, 0.0, along));
    }
    for own in &mut brawl.fighters {
        own.health_handler.since_spawn = 1.0;
        own.controller.take_local_control();
    }
    (stage, brawl)
}
