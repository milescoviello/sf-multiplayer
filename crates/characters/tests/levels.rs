use sf_characters::puppet::puppet;
use sf_characters::{Brawl, MAP, Moment, News, Source, Thing};
use sf_maps::{Body, Collider, Destructible, Explosion, Makes, Node, Part, PhysicsSettings, Shape, Surface, Tree};
use sf_physics::Touched;
use sf_physics::math::{Quat, Transform, vec3};
use sf_stage::{Happening, Stage};

const MOMENT: Moment = Moment { seconds: 1.0 / 60.0, real_seconds: 1.0 / 60.0 };

fn node(parent: Option<u32>, [y, z]: [f32; 2], scale: [f32; 3], parts: Vec<Part>) -> Node {
    let (position, rotation) = ([0.0, y, z], [0.0, 0.0, 0.0, 1.0]);
    Node { name: "Thing".into(), parent, active: true, layer: 0, position, rotation, scale, parts, file_orders: vec![] }
}

fn solid() -> Part {
    let shape = Shape::Box { center: [0.0; 3], size: [1.0; 3] };
    let (trigger, enabled, surface, hazard) = (false, true, Surface::default(), None);
    Part::Collider(Collider { file_order: 0, shape, trigger, enabled, surface, hazard })
}

fn body(kinematic: bool) -> Part {
    let (drag, angular_drag, gravity, is_smoothed) = (0.0, 0.05, true, false);
    Part::Body(Body {
        file_order: 0,
        mass: 100.0,
        drag,
        angular_drag,
        gravity,
        kinematic,
        is_smoothed,
        collides_continuously: false,
        constraints: 0,
    })
}

fn ice() -> Part {
    let (index, threshold, middle) = (0, 8.0, [0.0; 3]);
    Part::Destructible(Destructible { index, threshold, middle, ..Destructible::default() })
}

fn field() -> (Stage, Brawl) {
    let nodes = vec![
        node(None, [0.0, -40.0], [1.0; 3], vec![]),
        node(Some(0), [0.0, 0.0], [10.0, 1.0, 60.0], vec![solid()]),
        node(Some(0), [2.0, 3.0], [1.0; 3], vec![solid(), body(false)]),
        node(Some(0), [6.0, -6.0], [1.0; 3], vec![solid(), body(true), ice()]),
    ];
    let physics = PhysicsSettings { layer_masks: vec![u32::MAX; 32], ..PhysicsSettings::default() };
    let mut stage = Stage::new(&physics);
    let mut brawl = Brawl::new(puppet());
    brawl.enter(&mut stage, &Tree { name: "Map".into(), nodes });
    brawl.bring_the_map_in(&mut stage);
    brawl.join(&mut stage, vec3(0.0, 2.0, 1.0));
    (stage, brawl)
}

fn pass(stage: &mut Stage, brawl: &mut Brawl, steps: usize) {
    for _ in 0..steps {
        brawl.step(stage);
        brawl.every_frame(stage, MOMENT);
    }
}

#[test]
fn a_copied_fight_goes_on_exactly_like_the_first() {
    let (mut stage, mut brawl) = field();
    pass(&mut stage, &mut brawl, 40);
    brawl.fighters[0].input.movement = [1.0, 0.0];
    let (mut other_stage, mut other_brawl) = (stage.clone(), brawl.clone());
    pass(&mut stage, &mut brawl, 120);
    pass(&mut other_stage, &mut other_brawl, 120);
    let poses = |stage: &Stage| stage.scene.bodies.iter().map(sf_physics::Body::pose).collect::<Vec<_>>();
    assert_eq!(poses(&stage), poses(&other_stage));
}

#[test]
fn an_explosion_breaks_the_ice_and_moves_it() {
    let (mut stage, mut brawl) = field();
    let explosion = Explosion {
        radius: 3.0,
        force: 800.0,
        non_player_force: 10_000.0,
        non_player_velocity_change: 1.0,
        damage: 50.0,
        screen_shake_force: 0.0,
        fall: 0.0,
        auto: true,
        only_this_layer: -1,
        spam: false,
        remove_force: false,
        stop_after: 0.0,
    };
    pass(&mut stage, &mut brawl, 30);
    let ice = |brawl: &Brawl| brawl.levels[&MAP].place_of(3).position;
    let before = ice(&brawl);
    assert_eq!(before.to_array(), [0.0, 6.0, -6.0], "held ice stays up");
    sf_characters::Explosion::new(&explosion, None).explode(&mut brawl, &mut stage, vec3(0.0, 6.0, -7.0));
    pass(&mut stage, &mut brawl, 60);
    assert!(ice(&brawl).y < 2.0, "{:?}", ice(&brawl));
}

#[test]
fn an_effect_outlives_its_map_unless_it_goes_with_it() {
    let (mut stage, mut brawl) = field();
    let effect = |parts| Tree { name: "effect".into(), nodes: vec![node(None, [0.0; 2], [1.0; 3], parts)] };
    let effects = vec![effect(vec![]), effect(vec![Part::RemovedOnLevelChange])];
    brawl.anatomy = brawl.anatomy.clone().with_makes(Makes { effects, ..Makes::default() });
    let root = Transform { position: vec3(0.0, 1.0, 10.0), rotation: Quat::IDENTITY };
    let [stays, goes] = [0, 1].map(|effect| brawl.make(&mut stage, Source::Effect(effect), root, None).expect("made"));
    brawl.shrink_what_goes_with_the_level(&mut stage);
    pass(&mut stage, &mut brawl, 30);
    assert_eq!([stays, goes].map(|id| brawl.devices[&id].size() < 0.6), [false, true]);
    pass(&mut stage, &mut brawl, 40);
    assert_eq!([stays, goes].map(|id| brawl.devices.contains_key(&id)), [true, false]);
}

#[test]
fn what_goes_with_the_map_wakes_and_shrinks_from_the_newest_on() {
    let (mut stage, mut brawl) = field();
    let parts = vec![solid(), body(false), Part::RemovedOnLevelChange];
    let own = Tree { name: "Crate".into(), nodes: vec![node(None, [0.0; 2], [1.0; 3], parts)] };
    brawl.anatomy = brawl.anatomy.clone().with_makes(Makes { spawnables: vec![own], ..Makes::default() });
    let [older, newer] = [10.0, 14.0].map(|z| {
        let place = Transform { position: vec3(0.0, 1.0, z), rotation: Quat::IDENTITY };
        let Some(Thing::Level(level)) = brawl.spawn(&mut stage, 0, place) else { panic!("a crate") };
        brawl.levels[&level].bodies().next().expect("a body")
    });
    while [older, newer].iter().any(|body| !stage.scene.bodies[*body].sleep.asleep) {
        pass(&mut stage, &mut brawl, 1);
    }
    stage.scene.shapes.iter_mut().for_each(|shape| shape.hears_lasting_touches = true);
    brawl.shrink_what_goes_with_the_level(&mut stage);
    brawl.every_frame(&mut stage, Moment { seconds: 1e-4, real_seconds: 1e-4 });
    brawl.step(&mut stage);
    let touch = |touch: &Touched| [touch.shapes.0, touch.shapes.1].map(|shape| stage.scene.shapes[shape].body);
    let told = stage.scene.touches().iter().flat_map(touch).flatten();
    let told: Vec<_> = told.filter(|body| [older, newer].contains(body)).collect();
    assert_eq!(told, [older, newer], "who wakes first takes the number that was given back last");
}

#[test]
fn a_spawner_and_what_it_makes_draw_before_the_next_spawner_and_what_starts_draws_last() {
    let (mut stage, mut brawl) = (Stage::new(&PhysicsSettings::default()), Brawl::new(puppet()));
    let parts = vec![Part::PlayRandomClip { clips: 1000, enabled: true }, Part::RandomValue { min: 0.0, max: 1.0 }];
    let thing = Tree { name: "Thing".into(), nodes: vec![node(None, [0.0; 2], [1.0; 3], parts)] };
    brawl.anatomy = brawl.anatomy.clone().with_makes(Makes { spawnables: vec![thing], ..Makes::default() });
    let (spawnable, start_delay, rate, random, limit, sync_position) = (0, 0.0, 0.0, 0.0, 1, false);
    let spawner = || vec![Part::ObjectSpawner { spawnable, start_delay, rate, random, limit, sync_position }];
    let nodes = vec![
        node(None, [0.0; 2], [1.0; 3], vec![]),
        node(Some(0), [5.0, 0.0], [1.0; 3], spawner()),
        node(Some(0), [9.0, 0.0], [1.0; 3], spawner()),
    ];
    brawl.enter(&mut stage, &Tree { name: "Map".into(), nodes });
    let mut random = stage.random.clone();
    brawl.every_frame(&mut stage, MOMENT);

    let values = [(); 2].map(|()| [random.between(0.0, 0.0), random.between(0.0, 1.0)][1]);
    let clips = [(); 2].map(|()| random.range(0, 1000) as usize);
    let made = brawl.levels.iter().filter(|(id, _)| **id != MAP);
    let drawn: Vec<f32> = made.flat_map(|(_, level)| level.drawn_when_awake.values().copied()).collect();
    let played = brawl.news.iter().filter_map(|news| match news {
        News::Happened { what: Happening::PlayedOneShot { clip, .. }, .. } => Some(*clip),
        _ => None,
    });
    assert_eq!((drawn, played.collect::<Vec<_>>()), (values.to_vec(), clips.to_vec()));
}
