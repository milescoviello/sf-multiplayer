use std::sync::Arc;

use sf_characters::puppet::{GUN, ground, puppet};
use sf_characters::{Brawl, Event, Limb, MAP, Moment, Source, Toss};
use sf_maps::draw::{Scene, Shot as Shown};
use sf_maps::{
    AcceptedCollisions, AnimationType, Body, Call, CallAction, CodeAnimation, Collider, Curve, DelayedSpawn, Drive,
    Explosion, Give, Joint, Key, Makes, Motion, Node, Part, PhysicsSettings, Shape, Snake, Spawn, SpawnObject, Surface,
    Tree,
};
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_stage::{Level, Luck, Side, Stage};

const MOMENT: Moment = Moment { seconds: 1.0 / 60.0, real_seconds: 1.0 / 60.0 };
const BLAST: Explosion = Explosion {
    radius: 3.0,
    force: 800.0,
    non_player_force: 300.0,
    non_player_velocity_change: 1.0,
    damage: 2.0,
    screen_shake_force: 0.0,
    fall: 0.0,
    auto: true,
    only_this_layer: -1,
    spam: false,
    remove_force: false,
    stop_after: 0.0,
};

fn node(parent: Option<u32>, at: [f32; 3], parts: Vec<Part>) -> Node {
    Node {
        name: "part".into(),
        parent,
        active: true,
        layer: 0,
        position: at,
        rotation: [0.0, 0.0, 0.0, 1.0],
        scale: [1.0; 3],
        parts,
        file_orders: vec![],
    }
}

fn tree(nodes: Vec<Node>) -> Tree {
    Tree { name: "device".into(), nodes }
}

fn ball(mass: f32) -> [Part; 2] {
    let shape = Shape::Sphere { center: [0.0; 3], radius: 0.2 };
    let surface = Surface::default();
    let body = Body {
        file_order: 0,
        mass,
        drag: 0.0,
        angular_drag: 0.05,
        gravity: true,
        kinematic: false,
        is_smoothed: false,
        collides_continuously: false,
        constraints: 2,
    };
    [
        Part::Body(body),
        Part::Collider(Collider { file_order: 0, shape, trigger: false, enabled: true, surface, hazard: None }),
    ]
}

struct Field {
    stage: Stage,
    brawl: Brawl,
}

impl Field {
    fn new(makes: Makes, players: &[f32]) -> Self {
        let mut stage = Stage::new(&PhysicsSettings::default());
        stage.add(&ground([0.0, 0.0, 0.0], [10.0, 1.0, 60.0]), None);
        let mut brawl = Brawl::new(puppet().with_makes(makes));
        for place in players {
            brawl.join(&mut stage, vec3(0.0, 2.0, *place));
        }
        let mut field = Self { stage, brawl };
        field.pass(60);
        field
    }

    fn pass(&mut self, steps: usize) {
        for _ in 0..steps {
            self.brawl.step(&mut self.stage);
            self.brawl.every_frame(&mut self.stage, MOMENT);
        }
    }

    fn make(&mut self, source: Source, at: Vec3, by: Option<usize>) -> u64 {
        let place = Transform { position: at, rotation: Quat::IDENTITY };
        self.brawl.make(&mut self.stage, source, place, by).expect("something to make")
    }

    fn torso(&self, player: usize) -> Vec3 {
        self.stage.scene.bodies[self.brawl.fighters[player].bodies[Limb::Torso as usize]].pose().position
    }

    fn is_unhurt(&self, player: usize) -> bool {
        self.health(player) > 99.9
    }

    fn health(&self, player: usize) -> f32 {
        self.brawl.fighters[player].health_handler.health
    }
}

fn blast() -> Tree {
    tree(vec![node(None, [0.0; 3], vec![Part::Explosion(BLAST), Part::RemoveAfter { seconds: 0.5 }])])
}

#[test]
fn only_what_has_a_fuse_tells_its_owner_to_the_explosion() {
    let two = vec![Part::Explosion(Explosion { damage: 0.0, ..BLAST }), Part::Explosion(BLAST)];
    let makes = Makes { effects: vec![blast(), tree(vec![node(None, [0.0; 3], two)])], ..Makes::default() };
    let owner_after = |effect: usize| {
        let mut field = Field::new(makes.clone(), &[0.0, 20.0]);
        let at = field.torso(0) + vec3(0.0, 0.0, 1.5);
        field.make(Source::Effect(effect), at, Some(1));
        assert!(!field.is_unhurt(0));
        field.brawl.fighters[0].controller.damager
    };
    assert_eq!([owner_after(0), owner_after(1)], [Some(1), None]);
}

#[test]
fn a_grenade_blows_up_after_its_time_and_hurts_and_throws_only_who_is_near() {
    let fuse = DelayedSpawn { seconds: 0.5, removes_self: true, waits_for_start: false, turned: None, makes: Some(0) };
    let grenade = tree(vec![node(None, [0.0; 3], ball(300.0).into_iter().chain([Part::DelayedSpawn(fuse)]).collect())]);
    let makes = Makes { effects: vec![blast()], spawnables: vec![grenade], ..Makes::default() };
    let mut field = Field::new(makes, &[0.0, 20.0]);
    let grenade = field.make(Source::Spawned(0), vec3(0.0, 0.8, 1.5), None);
    field.pass(25);
    assert!(field.brawl.devices.contains_key(&grenade) && field.is_unhurt(0));
    let before = field.torso(0);
    field.pass(15);
    assert!(!field.brawl.devices.contains_key(&grenade));
    assert!(field.health(0) < 80.0 && field.is_unhurt(1), "{} {}", field.health(0), field.health(1));
    assert!(field.torso(0).z < before.z - 0.05, "{:?} from {before:?}", field.torso(0));
    assert_eq!(field.brawl.fighters[0].controller.damager, None);
    field.pass(40);
    assert!(field.brawl.devices.is_empty(), "the explosion goes as well");
}

#[test]
fn a_rocket_flies_ahead_and_blows_up_where_it_hits() {
    let blows_up =
        SpawnObject { obj: Some(0), can_only_be_called_once: false, identity_rotation: false, mirror_layers: false };
    let calls = [CallAction::SpawnObject, CallAction::Destroy].map(|action| Call { node: 0, action });
    let hits = Part::CollisionEvent { calls: calls.to_vec(), ignore_seconds: 0.0, accepts: AcceptedCollisions::Any };
    let launch = Part::LaunchForce { velocity: 15.0, whole_tree: false, own_forward: false };
    let parts = ball(200.0).into_iter().chain([launch, hits, Part::SpawnObject(blows_up)]).collect();
    let makes =
        Makes { effects: vec![blast()], spawnables: vec![tree(vec![node(None, [0.0; 3], parts)])], ..Makes::default() };
    let mut field = Field::new(makes, &[0.0]);
    let rocket = field.make(Source::Spawned(0), vec3(0.0, 1.5, -4.0), Some(0));
    field.pass(8);
    assert!(field.brawl.devices.contains_key(&rocket) && field.is_unhurt(0));
    let is_there_after_the_step_that_hurts = (0..12).find_map(|_| {
        field.brawl.step(&mut field.stage);
        let is_there = field.brawl.devices.contains_key(&rocket);
        let is_hurt = field.health(0) < 90.0;
        field.brawl.every_frame(&mut field.stage, MOMENT);
        is_hurt.then_some(is_there)
    });
    assert_eq!(is_there_after_the_step_that_hurts, Some(false));
    assert_eq!(field.brawl.fighters[0].controller.damager, None);
}

#[test]
fn a_beam_burns_what_is_on_its_way_from_both_sides_but_not_its_owner() {
    let beam = Part::Beam { seconds: 0.1, from: 0, to: 1, explosion: 0, damage: 10.0, shake: 0.0 };
    let makes = Makes {
        effects: vec![tree(vec![node(None, [0.0; 3], vec![beam]), node(Some(0), [0.0, 0.0, 30.0], vec![])])],
        ..Makes::default()
    };
    let mut field = Field::new(makes, &[0.0, 6.0]);
    field.make(Source::Effect(0), vec3(0.0, field.torso(1).y, -2.0), Some(0));
    field.pass(10);
    assert!(field.is_unhurt(0));
    assert!(field.health(1) <= 80.0, "{}", field.health(1));
    assert!(field.brawl.scorches.len() >= 2 && field.brawl.scorches.iter().any(|scorch| scorch.toward.z > 0.0));
}

#[test]
fn a_beam_comes_back_at_the_end_of_the_frame() {
    let beam = Part::Beam { seconds: 0.0, from: 0, to: 1, explosion: 0, damage: 10.0, shake: 0.0 };
    let makes = Makes {
        effects: vec![tree(vec![node(None, [0.0; 3], vec![beam]), node(Some(0), [0.0, 0.0, 30.0], vec![])])],
        ..Makes::default()
    };
    let mut field = Field::new(makes, &[0.0, 6.0]);
    field.make(Source::Effect(0), vec3(0.0, field.torso(1).y, -2.0), Some(0));
    let moment = Moment { seconds: 0.02, real_seconds: 0.02 };
    let mut health_after = |act: fn(&mut Field, Moment)| {
        act(&mut field, moment);
        field.health(1)
    };
    let lit = health_after(|field, moment| field.brawl.update(&mut field.stage, moment));
    let shown = health_after(|field, _| field.brawl.late_update(&mut field.stage));
    let over = health_after(|field, _| field.brawl.end_of_frame(&mut field.stage));
    assert!(lit < 100.0 && shown >= lit && over < lit, "{lit} {shown} {over}");
}

fn snake() -> Makes {
    let mind = Snake {
        head: Some(1),
        segments: vec![1],
        speed: 8000.0,
        gravity: 0.0,
        reach: 1.0,
        sight: 10.0,
        pull: 1.0,
        pull_down: 0.0,
        bite: 1.0,
    };
    let head = ball(100.0).into_iter().chain([Part::Flesh { softness: 1.0 }, Part::Torso]).collect();
    let root = node(
        None,
        [0.0; 3],
        vec![Part::Snake(mind), Part::Lives { health: 30.0, since_damage: 0.0, has_weakness: true }],
    );
    Makes { spawnables: vec![tree(vec![root, node(Some(0), [0.0; 3], head)])], ..Makes::default() }
}

#[test]
fn a_snake_chases_and_bites_the_nearest_and_dies_of_a_blast() {
    let mut field = Field::new(snake(), &[0.0, 25.0]);
    let id = field.make(Source::Spawned(0), vec3(0.0, 1.0, 4.0), None);
    let bitten = (0..900).any(|_| {
        field.pass(1);
        field.health(0) < 100.0
    });
    let head = field.brawl.devices[&id].bodies()[1].expect("a head");
    let away = field.stage.scene.bodies[head].pose().position - field.torso(0);
    assert!(bitten && away.magnitude() < 2.5, "{away:?} {}", field.health(0));
    let at = field.stage.scene.bodies[head].pose().position;
    sf_characters::Explosion::new(&Explosion { damage: 40.0, ..BLAST }, None).explode(
        &mut field.brawl,
        &mut field.stage,
        at,
    );
    assert!(field.brawl.devices[&id].snake.as_ref().is_some_and(|snake| snake.is_dead));
}

#[test]
fn a_host_calls_a_snake_off_after_a_second_before_it_names_the_next_player() {
    let mut field = Field::new(snake(), &[0.0]);
    field.stage.side = Side::Host;
    let id = field.make(Source::Spawned(0), vec3(0.0, 1.0, 4.0), None);
    field.pass(60);
    assert_eq!(field.brawl.new_snake_targets.first(), Some(&(id, Some(0))));
    field.brawl.new_snake_targets.clear();
    if let Some(snake) = field.brawl.devices.get_mut(&id).and_then(|device| device.snake.as_mut()) {
        snake.ai.target = Some(0);
    }
    field.pass(90);
    assert_eq!(field.brawl.new_snake_targets[..2], [(id, None), (id, Some(0))]);
}

#[test]
fn online_a_snake_waits_to_be_told_whom_to_chase() {
    let mut field = Field::new(snake(), &[0.0]);
    field.stage.side = Side::Guest;
    let id = field.make(Source::Spawned(0), vec3(0.0, 1.0, 4.0), None);
    field.pass(60);
    let target = |field: &Field| field.brawl.devices[&id].snake.as_ref().and_then(|snake| snake.ai.target);
    assert_eq!(target(&field), None);
    if let Some(snake) = field.brawl.devices.get_mut(&id).and_then(|device| device.snake.as_mut()) {
        snake.ai.target = Some(0);
    }
    field.pass(30);
    assert_eq!(target(&field), Some(0));
    field.pass(60);
    assert_eq!(target(&field), None, "it gets bored after a second");
}

#[test]
fn a_snake_sent_after_someone_bites_whom_it_saw_nearest_last() {
    let mut field = Field::new(snake(), &[0.0, 8.0]);
    field.stage.side = Side::Guest;
    let id = field.make(Source::Spawned(0), vec3(0.0, 1.0, 2.0), None);
    field.pass(40);
    let head = field.brawl.devices[&id].bodies()[1].expect("a head");
    let beside_the_other = Transform { position: field.torso(1), rotation: Quat::IDENTITY };
    field.stage.scene.place(head, &beside_the_other);
    if let Some(snake) = field.brawl.devices.get_mut(&id).and_then(|device| device.snake.as_mut()) {
        snake.ai.target = Some(1);
    }
    field.pass(50);
    assert!(field.health(0) < 100.0 && field.health(1) >= 100.0, "{} {}", field.health(0), field.health(1));
}

#[test]
fn a_snake_first_lives_in_the_frame_after_the_one_that_made_it() {
    let frame = Moment { seconds: 0.25, real_seconds: 0.25 };
    let spawner =
        Part::ObjectSpawner { spawnable: 0, start_delay: 0.0, rate: 0.3, random: 0.0, limit: 1, sync_position: false };
    let mut field = Field::new(snake(), &[]);
    field.brawl.is_fight_on = true;
    let map =
        Level::new(&mut field.stage, &tree(vec![node(None, [0.0; 3], vec![spawner])]), Luck::of(|_, [low, _]| low));
    field.brawl.levels.insert(MAP, map);
    let pushed_in = (1..9).find(|_| {
        field.brawl.every_frame(&mut field.stage, frame);
        let snakes = field.brawl.devices.values();
        snakes.filter_map(|device| device.bodies()[1]).any(|head| field.stage.scene.bodies[head].push != Vec3::ZERO)
    });
    assert_eq!(pushed_in, Some(4), "made in the second frame, and half a second old two frames later");
}

#[test]
fn a_picture_in_a_thrown_in_thing_follows_its_body() {
    let follows =
        Part::Follows { node: 1, sets_local_place: false, lowest: [0.0; 2], highest: [0.0; 2], multiplier: 1.0 };
    let nodes = vec![
        node(None, [0.0; 3], vec![]),
        node(Some(0), [0.0, 3.0, 0.0], ball(1.0).into()),
        node(Some(0), [0.0; 3], vec![follows]),
    ];
    let mut field = Field::new(Makes { spawnables: vec![tree(nodes)], ..Makes::default() }, &[]);
    let id = field.make(Source::Spawned(0), Vec3::ZERO, None);
    let place = |field: &Field, node| field.brawl.devices[&id].level.place_of(node).position;
    field.pass(1);
    assert_eq!(place(&field, 2), place(&field, 1));
    field.pass(9);
    assert_eq!(place(&field, 2), place(&field, 1));
    assert!(place(&field, 2).y < 3.0);
}

#[test]
fn glue_holds_what_touches_it_until_it_is_pulled_too_hard() {
    let still = Drive { spring: 0.0, damper: 0.0, max_force: f32::MAX };
    let string = Joint {
        file_order: 0,
        connected: None,
        anchor: [0.0; 3],
        connected_anchor: [9.0; 3],
        finds_connected_anchor: true,
        axis: [1.0, 0.0, 0.0],
        secondary_axis: [0.0, 1.0, 0.0],
        linear: [Motion::Locked; 3],
        angular: [Motion::Free; 3],
        linear_limit: 0.0,
        twist_limits: [0.0; 2],
        swing_limits: [0.0; 2],
        linear_give: Give::default(),
        twist_give: Give::default(),
        swing_give: Give::default(),
        linear_drives: [still; 3],
        twist_drive: still,
        swing_drive: still,
        target_position: [0.0; 3],
        collide_connected: false,
        projection_distance: None,
        break_force: None,
    };
    let blob = ball(25.0).into_iter().chain([Part::Glue, Part::Joint(string)]).collect();
    let blob = Node { active: false, ..node(Some(0), [0.0; 3], blob) };
    let glue = tree(vec![node(None, [0.0; 3], vec![Part::EnablesAfterFrame { node: 1 }]), blob]);
    let mut field = Field::new(Makes { effects: vec![glue], ..Makes::default() }, &[0.0]);
    let at = field.torso(0);
    field.make(Source::Effect(0), at + vec3(0.0, 0.3, 0.1), None);
    field.pass(5);
    let torso = field.brawl.fighters[0].bodies[Limb::Torso as usize];
    let throw = |field: &mut Field, speed: f32| {
        let before = field.torso(0);
        field.stage.scene.bodies[torso].kick = vec3(0.0, speed, 0.0);
        field.pass(12);
        field.torso(0).y - before.y
    };
    let held = throw(&mut field, 1.0);
    assert!(held.abs() < 0.1, "{held}");
    let torn = throw(&mut field, 60.0);
    assert!(torn > 0.3, "{torn}");
}

#[test]
fn a_ball_chains_the_first_it_hits_but_never_who_shot_it() {
    let chain =
        [Part::BluntCollision { special_effect: "Attach".into() }, Part::AttachObject { limit: 0.3, spring: 0.0 }];
    let ball = tree(vec![node(None, [0.0; 3], ball(1500.0).into_iter().chain(chain).collect())]);
    let makes = Makes { effects: vec![ball], ..Makes::default() };
    let rises_after_a_hit_by = |shooter: usize| {
        let mut field = Field::new(makes.clone(), &[0.0, 20.0]);
        let at = field.torso(0);
        field.make(Source::Effect(0), at + vec3(0.0, 0.0, 0.4), Some(shooter));
        field.pass(5);
        let torso = field.brawl.fighters[0].bodies[Limb::Torso as usize];
        field.stage.scene.bodies[torso].kick = vec3(0.0, 40.0, 0.0);
        field.pass(12);
        field.torso(0).y - at.y
    };
    let [free, chained] = [0, 1].map(rises_after_a_hit_by);
    assert!(free > chained * 3.0, "{free} {chained}");
}

#[test]
fn what_shrinks_in_slow_motion_goes_on_from_where_it_was_shown() {
    let parts = ball(5.0).into_iter().chain([Part::RemovedOnLevelChange]).collect();
    let makes = Makes { effects: vec![tree(vec![node(None, [0.0; 3], parts)])], ..Makes::default() };
    let mut field = Field::new(makes, &[0.0]);
    let id = field.make(Source::Effect(0), vec3(0.0, 9.0, 5.0), None);
    field.stage.scene.smooth_every_object();
    let body = field.brawl.devices[&id].level.bodies().next().expect("a ball");
    let height = |field: &Field| field.stage.scene.bodies[body].pose().position.y;
    field.brawl.step(&mut field.stage);
    let before = height(&field);
    field.brawl.step(&mut field.stage);
    let after = height(&field);
    field.brawl.show_objects_between_steps(&mut field.stage, 0.25);
    field.brawl.shrink_what_goes_with_the_level(&mut field.stage);
    field.brawl.every_frame(&mut field.stage, MOMENT);
    let shown = before * 0.75 + after * 0.25;
    assert!((height(&field) - shown).abs() < 1e-5, "{before} {after} {}", height(&field));
}

fn hole() -> Makes {
    let key = |time: f32, value: f32| Key { time, value, slope_in: 0.0, slope_out: 0.0 };
    let grows = CodeAnimation {
        animates: AnimationType::Scale,
        looping: false,
        play_on_awake: true,
        disables_object: false,
        in_real_time: false,
        axes: [true; 3],
        curve: Curve { keys: vec![key(0.0, 0.0), key(1.0, 1.0)] },
        duration: 4.0,
        random_duration: 0.0,
        multiplier: 4.0,
        first_delay: 0.0,
        loops: 0,
        on_end: vec![],
        synced: false,
    };
    let hole = tree(vec![node(None, [0.0; 3], vec![Part::BlackHole, Part::CodeAnimation(grows)])]);
    Makes { effects: vec![hole.clone()], spawnables: vec![hole], ..Makes::default() }
}

#[test]
fn a_black_hole_counts_the_step_it_is_born_in() {
    let mut field = Field::new(hole(), &[0.0]);
    let id = field.make(Source::Effect(0), vec3(0.0, 3.0, 4.0), None);
    let share = PhysicsSettings::default().step_seconds / 4.0;
    let size = field.brawl.devices[&id].size_of_the_hole().expect("a hole");
    assert!((size / (3.0 * share * share * 4.0) - 1.0).abs() < 0.01, "{size}");
}

#[test]
fn a_black_hole_grows_pulls_and_kills_whom_it_reaches() {
    let mut field = Field::new(hole(), &[0.0, 28.0]);
    field.make(Source::Effect(0), vec3(0.0, 3.0, 4.0), None);
    let before = field.torso(0);
    field.pass(120);
    assert!(field.torso(0).z > before.z + 0.2, "{:?} from {before:?}", field.torso(0));
    field.pass(60);
    assert!(field.brawl.fighters[0].info.is_dead && field.is_unhurt(1));
}

#[test]
fn a_black_hole_pulls_the_spawned_weapons_once_more_and_nothing_after_the_match() {
    let mut field = Field::new(hole(), &[]);
    let [spawned, other] = [-4.0, 4.0].map(|along| {
        let body = field.brawl.lay(&mut field.stage, GUN, vec3(0.0, 9.0, along), Quat::IDENTITY, Toss::Falls);
        body.expect("a gun that falls")
    });
    field.brawl.spawned_weapons.push(field.stage.scene.reference_to(spawned));
    field.make(Source::Effect(0), vec3(0.0, 9.0, 0.0), None);
    let kept = |field: &Field, body: usize| field.stage.scene.bodies[body].velocity.y;
    field.pass(20);
    let share = kept(&field, spawned) / kept(&field, other);
    assert!((0.4..0.7).contains(&share), "{share}");

    field.brawl.on_match_ended(&[]);
    let before = [spawned, other].map(|body| kept(&field, body));
    field.pass(1);
    let [spawned, other] = [spawned, other].map(|body| kept(&field, body));
    assert!(spawned < before[0] - 0.2 && other < before[1] - 0.2, "{spawned} {other} from {before:?}");
}

#[test]
fn a_gun_dropped_beside_an_open_black_hole_joins_the_spawned_ones() {
    let mut field = Field::new(hole(), &[]);
    let lay = |field: &mut Field| {
        field.brawl.lay(&mut field.stage, GUN, vec3(0.0, 9.0, 4.0), Quat::IDENTITY, Toss::Falls).expect("a gun")
    };
    lay(&mut field);
    field.make(Source::Effect(0), vec3(0.0, 9.0, 0.0), None);
    assert_eq!(field.brawl.spawned_weapons, []);
    let dropped = lay(&mut field);
    assert_eq!(field.brawl.spawned_weapons, [field.stage.scene.reference_to(dropped)]);
}

#[test]
fn online_the_shooter_asks_the_server_for_a_black_hole() {
    let mut field = Field::new(hole(), &[0.0]);
    let shot = &mut Arc::make_mut(&mut field.brawl.anatomy.armory)[GUN].shot;
    shot.iter_mut().flat_map(|shot| &mut shot.flights).for_each(|flight| flight.on_hit.makes = Some(0));
    field.stage.side = Side::Guest;
    field.stage.add(&ground([0.0, 3.0, 8.0], [10.0, 6.0, 1.0]), None);
    field.brawl.fire(&mut field.stage, 0, GUN, vec3(0.0, 3.0, 2.0), vec3(0.0, 0.0, 1.0));
    field.pass(20);
    assert!(field.brawl.devices.is_empty());
    let asked = |event: &Event| matches!(event, Event::Opened { spawnable: 0, at, .. } if (at.z - 7.5).abs() < 0.01);
    assert!(field.brawl.fighters[0].events.iter().any(asked));
}

#[test]
fn needles_fly_out_of_the_place_a_shot_hit_and_belong_to_nobody() {
    let mut field = Field::new(Makes::default(), &[0.0]);
    let needles = field.brawl.anatomy.armory[GUN].shot.clone().expect("the gun shoots");
    field.brawl.anatomy.bursts = Arc::new(vec![needles]);
    let place = Transform { position: field.torso(0) + vec3(0.0, 0.0, -5.0), rotation: Quat::IDENTITY };
    assert_eq!(field.brawl.make(&mut field.stage, Source::Effect(0), place, None), None);
    field.pass(10);
    assert!(field.health(0) < 99.0, "{}", field.health(0));
    assert_eq!(field.brawl.fighters[0].controller.damager, None);
}

#[test]
fn a_wave_runs_ahead_hurts_everyone_once_and_ends_at_the_side_of_the_map() {
    let shape = Shape::Box { center: [0.0; 3], size: [2.0, 8.0, 1.0] };
    let surface = Surface::default();
    let collider = Collider { file_order: 0, shape, trigger: true, enabled: true, surface, hazard: None };
    let calls = vec![Call { node: 1, action: CallAction::EnableCollider { on: false } }];
    let (seconds_to_start, seconds_before_starting, start_curve) = (0.0, 0.0, Curve { keys: vec![] });
    let runs =
        Part::Translate { move_vector: [0.0, 0.0, 15.0], start_curve, seconds_to_start, seconds_before_starting };
    let wave = tree(vec![
        node(None, [0.0; 3], vec![runs, Part::OutOfBoundsEvent { calls, min: [-9.0; 2], max: [9.0; 2] }]),
        node(
            Some(0),
            [0.0; 3],
            vec![Part::Collider(collider), Part::TriggerDamageOnce { damage: 35.0, force: 5.0, shake: 1.0 }],
        ),
    ]);
    let mut field = Field::new(Makes { effects: vec![wave], ..Makes::default() }, &[0.0, 5.0, 12.0]);
    let id = field.make(Source::Effect(0), vec3(0.0, 1.0, -3.0), None);
    field.pass(75);
    let ran_to = field.brawl.devices[&id].root().position.z;
    assert!((ran_to - 15.75).abs() < 0.01, "{ran_to}");
    assert_eq!([0, 1, 2].map(|player| field.health(player)), [65.0, 65.0, 100.0]);
}

#[test]
fn a_ring_kills_everyone_who_is_not_in_it_and_cannot_fly() {
    let kills = vec![Call { node: 0, action: CallAction::KillAllOutOfRange }];
    let (seconds, disable_after, repeat, once, enabled) = (0.1, 9.0, false, false, true);
    let ring = tree(vec![node(
        None,
        [0.0; 3],
        vec![Part::TimeEvent { seconds, calls: kills, repeat, disable_after, once, enabled }],
    )]);
    let mut field = Field::new(Makes { effects: vec![ring], ..Makes::default() }, &[0.0, 5.0, 12.0]);
    field.brawl.fighters[2].controller.can_fly = true;
    let at = field.torso(0);
    field.make(Source::Effect(0), at, None);
    field.pass(20);
    assert_eq!([0, 1, 2].map(|player| field.brawl.fighters[player].info.is_dead), [false, true, false]);
}

#[test]
fn an_effect_without_bullets_draws_the_numbers_of_its_animations_once() {
    let mut field = Field::new(hole(), &[0.0]);
    let shown = Shown {
        scene: Scene::default(),
        flights: vec![],
        events: vec![],
        animations: vec![],
        spins: vec![],
        seconds: 1.0,
        flight_with_the_speaker: None,
    };
    field.brawl.anatomy = field.brawl.anatomy.clone().with_bursts(&[shown]);
    let mut before = field.stage.random.clone();
    field.make(Source::Effect(0), vec3(0.0, 9.0, 0.0), None);
    before.next_state();
    assert_eq!(field.stage.random.state(), before.state());
}

#[test]
fn everything_that_one_script_makes_awakes_before_the_first_of_it_starts() {
    let spawn = Spawn { spawnable: 0, rotation: [0.0; 3], position: [0.0; 3] };
    let maker = tree(vec![node(None, [0.0; 3], vec![Part::SnakeSpawner { spawns: vec![spawn; 2] }])]);
    let heard = vec![Part::RandomPitch { min: 0.0, max: 1.0 }, Part::PlayRandomClip { clips: 5, enabled: true }];
    let made = tree(vec![node(None, [0.0; 3], heard)]);
    let mut field = Field::new(Makes { effects: vec![maker], spawnables: vec![made], ..Makes::default() }, &[0.0]);
    let mut before = field.stage.random.clone();
    field.make(Source::Effect(0), vec3(0.0, 9.0, 0.0), None);
    let pitches: Vec<f32> =
        field.brawl.devices.values().filter_map(|made| made.level.drawn_when_awake.get(&(0, 0)).copied()).collect();
    assert_eq!(pitches, [before.between(0.0, 1.0), before.between(0.0, 1.0)]);
}
