use sf_characters::puppet::{ground, puppet};
use sf_characters::{Brawl, Event, Limb, Moment, Source};
use sf_maps::{
    Accepts, Body, Call, CallAction, Collider, DelayedSpawn, Explosion, Makes, Node, Part, PhysicsSettings, Shape,
    Snake, Surface, Tree,
};
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_stage::Stage;

const MOMENT: Moment = Moment { seconds: 1.0 / 60.0, real_seconds: 1.0 / 60.0 };
const BLAST: Explosion = Explosion {
    radius: 3.0,
    force: 800.0,
    object_force: 300.0,
    object_velocity: 1.0,
    damage: 2.0,
    at_start: true,
    repeats_for: 0.0,
    stops_motion: false,
    knocks_down_for: 0.0,
    shake: 0.0,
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
    }
}

fn tree(nodes: Vec<Node>) -> Tree {
    Tree { name: "device".into(), nodes }
}

fn ball(mass: f32) -> [Part; 2] {
    let shape = Shape::Sphere { center: [0.0; 3], radius: 0.2 };
    let surface = Surface::default();
    let body =
        Body { file_order: 0, mass, drag: 0.0, angular_drag: 0.05, gravity: true, kinematic: false, constraints: 2 };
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
        self.brawl.fighters[player].health
    }
}

fn blast() -> Tree {
    tree(vec![node(None, [0.0; 3], vec![Part::Explosion(BLAST), Part::RemoveAfter { seconds: 0.5 }])])
}

#[test]
fn a_grenade_blows_up_after_its_time_and_hurts_and_throws_only_who_is_near() {
    let fuse = DelayedSpawn { seconds: 0.5, removes_self: true, waits_for_start: false, makes: Some(0) };
    let grenade = tree(vec![node(None, [0.0; 3], ball(300.0).into_iter().chain([Part::DelayedSpawn(fuse)]).collect())]);
    let makes = Makes { shots: vec![], effects: vec![blast()], spawnables: vec![grenade] };
    let mut field = Field::new(makes, &[0.0, 20.0]);
    let grenade = field.make(Source::Spawned(0), vec3(0.0, 0.8, 1.5), None);
    field.pass(25);
    assert!(field.brawl.devices.contains_key(&grenade) && field.is_unhurt(0));
    let before = field.torso(0);
    field.pass(15);
    assert!(!field.brawl.devices.contains_key(&grenade));
    assert!(field.health(0) < 80.0 && field.is_unhurt(1), "{} {}", field.health(0), field.health(1));
    assert!(field.torso(0).z < before.z - 0.05, "{:?} from {before:?}", field.torso(0));
    assert!(field.brawl.fighters[0].events.iter().any(|event| matches!(event, Event::Hurt { by: None, .. })));
    field.pass(40);
    assert!(field.brawl.devices.is_empty(), "the explosion goes as well");
}

#[test]
fn a_rocket_flies_ahead_and_blows_up_where_it_hits() {
    let fuse = DelayedSpawn { seconds: f32::MAX, removes_self: false, waits_for_start: true, makes: Some(0) };
    let calls = [CallAction::Spawn, CallAction::Destroy].map(|action| Call { node: 0, action });
    let hits = Part::CollisionEvent { calls: calls.to_vec(), ignore_seconds: 0.0, accepts: Accepts::Any };
    let launch = Part::LaunchForce { velocity: 15.0, whole_tree: false, own_forward: false };
    let parts = ball(200.0).into_iter().chain([launch, hits, Part::DelayedSpawn(fuse)]).collect();
    let makes =
        Makes { shots: vec![], effects: vec![blast()], spawnables: vec![tree(vec![node(None, [0.0; 3], parts)])] };
    let mut field = Field::new(makes, &[0.0]);
    let rocket = field.make(Source::Spawned(0), vec3(0.0, 1.5, -4.0), None);
    field.pass(8);
    assert!(field.brawl.devices.contains_key(&rocket) && field.is_unhurt(0));
    field.pass(12);
    assert!(!field.brawl.devices.contains_key(&rocket) && field.health(0) < 90.0, "{}", field.health(0));
}

#[test]
fn a_beam_burns_what_is_on_its_way_from_both_sides_but_not_its_owner() {
    let beam = Part::Beam { seconds: 0.1, from: 0, to: 1, explosion: 0, damage: 10.0 };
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
    let root = node(None, [0.0; 3], vec![Part::Snake(mind), Part::Lives { health: 30.0 }]);
    Makes { spawnables: vec![tree(vec![root, node(Some(0), [0.0; 3], head)])], ..Makes::default() }
}

#[test]
fn a_snake_chases_and_bites_the_nearest_and_dies_of_a_blast() {
    let mut field = Field::new(snake(), &[0.0, 25.0]);
    let id = field.make(Source::Spawned(0), vec3(0.0, 1.0, 4.0), None);
    field.pass(240);
    let head = field.brawl.devices[&id].bodies[1].expect("a head");
    let away = field.stage.scene.bodies[head].pose().position - field.torso(0);
    assert!(away.magnitude() < 4.0 && field.health(0) < 100.0, "{away:?} {}", field.health(0));
    let at = field.stage.scene.bodies[head].pose().position;
    field.brawl.blast(&mut field.stage.scene, at, &Explosion { damage: 40.0, ..BLAST }, None, None);
    assert!(field.brawl.devices[&id].snake.as_ref().is_some_and(|snake| snake.is_dead));
}

#[test]
fn online_a_snake_waits_to_be_told_whom_to_chase() {
    let mut field = Field::new(snake(), &[0.0]);
    field.brawl.hatches_snakes = false;
    let id = field.make(Source::Spawned(0), vec3(0.0, 1.0, 4.0), None);
    field.pass(60);
    let target = |field: &Field| field.brawl.devices[&id].snake.as_ref().and_then(|snake| snake.target);
    assert_eq!(target(&field), None);
    if let Some(snake) = field.brawl.devices.get_mut(&id).and_then(|device| device.snake.as_mut()) {
        snake.target = Some(0);
    }
    field.pass(30);
    assert_eq!(target(&field), Some(0));
    field.pass(60);
    assert_eq!(target(&field), None, "it gets bored after a second");
}
