use std::sync::Arc;

use sf_characters::puppet::{GUN, ground, puppet};
use sf_characters::{Brawl, BulletState, BurstKind, Moment, News, Report, Shot, Source};
use sf_maps::draw::{Flight, Gravity, ProjectileBounce};
use sf_maps::{Body, Call, CallAction, Faces, Impact, Makes, Node, Part, PhysicsSettings, Tree};
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_stage::{Side, Stage};

const ALONG: Vec3 = vec3(0.0, 0.0, 1.0);
const PER_STEP: f32 = 0.0166 * 80.0;

struct Range {
    stage: Stage,
    brawl: Brawl,
}

impl Range {
    fn new(change: impl Fn(&mut Flight), walls: &[([f32; 3], [f32; 3])]) -> Self {
        let mut anatomy = puppet();
        let shot = Arc::make_mut(&mut anatomy.armory)[GUN].shot.as_mut();
        change(&mut shot.map(|Shot { flights, .. }| flights).expect("the gun shoots")[0].settings);
        let mut stage = Stage::new(&PhysicsSettings::default());
        for (at, size) in walls {
            stage.add(&ground(*at, *size), None);
        }
        let mut brawl = Brawl::new(anatomy);
        brawl.join(&mut stage, vec3(0.0, 40.0, -20.0));
        Self { stage, brawl }
    }

    fn fire(&mut self, from: Vec3, steps: usize) -> (Vec3, BulletState) {
        self.brawl.fire(&mut self.stage, 0, GUN, from, ALONG);
        self.pass(steps);
        let bullet = &self.brawl.volleys[0].bullets[0];
        (bullet.at, bullet.state)
    }

    fn pass(&mut self, steps: usize) {
        for _ in 0..steps {
            self.brawl.move_bodies(&mut self.stage);
            self.brawl.every_frame(&mut self.stage, Moment { seconds: 1.0 / 60.0, real_seconds: 1.0 / 60.0 });
        }
    }
}

fn loose_crate(at: Vec3) -> Tree {
    let mut tree = ground(at.to_array(), [1.0; 3]);
    let (drag, angular_drag, gravity, kinematic, is_smoothed) = (0.0, 0.05, false, false, false);
    let body = Body {
        file_order: 0,
        mass: 50.0,
        drag,
        angular_drag,
        gravity,
        kinematic,
        is_smoothed,
        collides_continuously: false,
        constraints: 0,
    };
    tree.nodes[0].parts.push(Part::Body(body));
    tree
}

fn is_near(at: Vec3, wanted: Vec3) -> bool {
    (at - wanted).magnitude() < 1e-3
}

#[test]
fn a_bullet_flies_as_fast_as_in_the_game_and_stays_at_the_nearest_wall() {
    let mut range = Range::new(|_| (), &[([0.0, 0.0, 30.0], [1.0, 50.0, 1.0]), ([0.0, 0.0, 10.5], [1.0, 50.0, 1.0])]);
    let (at, state) = range.fire(Vec3::ZERO, 3);
    assert!(is_near(at, ALONG * (3.0 * PER_STEP)) && state == BulletState::Flies, "{at:?}");
    for _ in 0..20 {
        range.brawl.move_bodies(&mut range.stage);
    }
    let bullet = range.brawl.volleys[0].bullets[0];
    assert!(is_near(bullet.at, ALONG * 10.0) && bullet.state != BulletState::Flies, "{bullet:?}");
    assert_eq!(range.brawl.bursts.len(), 1);
    let counts = range.brawl.fighters[0].stats;
    assert_eq!((counts.bullets_missed, counts.bullets_hit), (1, 0));
}

#[test]
fn a_bullet_that_hits_someone_counts_for_the_shooter_and_a_bounce_does_not() {
    let mut range = Range::new(|_| (), &[]);
    range.brawl.join(&mut range.stage, vec3(0.0, -0.5, 5.0));
    range.fire(Vec3::ZERO, 10);
    let stats = range.brawl.fighters[0].stats;
    assert_eq!((stats.bullets_hit, stats.bullets_missed), (1, 0));
    let bounces = |flight: &mut Flight| {
        flight.bounce = Some(ProjectileBounce { bounces: 3, lose_team_on_bounce: false });
    };
    let mut bouncy = Range::new(bounces, &[([0.0, 0.0, 5.5], [1.0, 50.0, 1.0])]);
    bouncy.fire(Vec3::ZERO, 8);
    assert_eq!(bouncy.brawl.fighters[0].stats.bullets_missed, 0);
    assert!(bouncy.brawl.bursts.iter().any(|burst| burst.kind == BurstKind::Bounce));
}

#[test]
fn only_a_shot_that_keeps_its_own_mask_passes_what_the_mask_leaves_out() {
    const ALL_BUT_WALLS: u32 = !1;
    let wall = [([0.0, 0.0, 5.0], [1.0, 1.0, 1.0])];
    let state_after = |dont_change_mask: bool| {
        let change = |flight: &mut Flight| {
            (flight.forward.mask, flight.forward.dont_change_mask) = (ALL_BUT_WALLS, dont_change_mask);
        };
        Range::new(change, &wall).fire(Vec3::ZERO, 6).1
    };
    assert_eq!(state_after(true), BulletState::Flies);
    assert_ne!(state_after(false), BulletState::Flies);
}

#[test]
fn a_bullet_that_only_grazes_still_hits() {
    let wall = [([0.0, 0.0, 5.0], [1.0, 1.0, 1.0])];
    assert_ne!(Range::new(|_| (), &wall).fire(vec3(0.0, 0.7, 0.0), 6).1, BulletState::Flies);
    assert_eq!(Range::new(|_| (), &wall).fire(vec3(0.0, 0.9, 0.0), 6).1, BulletState::Flies);
}

#[test]
fn a_bouncing_bullet_comes_back_and_a_heavy_one_falls_and_slows_down() {
    let mut bouncy = Range::new(
        |flight| flight.bounce = Some(ProjectileBounce { bounces: 0, lose_team_on_bounce: true }),
        &[([0.0, 0.0, 5.5], [1.0, 50.0, 1.0])],
    );
    assert!(bouncy.fire(Vec3::ZERO, 8).0.z < 0.0);
    let heavy = |flight: &mut Flight| {
        flight.gravity = Some(Gravity { amount: 25.0, force: 0.0 });
        (flight.forward.friction, flight.forward.speed) = (1.0, 45.0);
    };
    let (at, _) = Range::new(heavy, &[]).fire(Vec3::ZERO, 60);
    assert!((at.y + 12.5).abs() < 0.3 && at.z < 25.0 && at.z > 5.0, "{at:?}");
}

fn node(parent: Option<u32>, parts: Vec<Part>) -> Node {
    let (position, rotation, scale) = ([0.0; 3], [0.0, 0.0, 0.0, 1.0], [1.0; 3]);
    Node { name: "part".into(), parent, active: true, layer: 0, position, rotation, scale, parts, file_orders: vec![] }
}

#[test]
fn every_pellet_goes_after_its_own_time() {
    let impact =
        Impact { never_stops: false, removed_after: None, makes: None, calls: vec![], faces: Faces::default() };
    let pellet = |seconds| node(Some(0), vec![Part::Impact(impact.clone()), Part::RemoveAfter { seconds }]);
    let nodes = vec![node(None, vec![]), pellet(0.05), node(Some(1), vec![]), pellet(0.1)];
    let mut anatomy = puppet();
    let shot = Arc::make_mut(&mut anatomy.armory)[GUN].shot.as_mut().expect("the gun shoots");
    shot.flights = [1, 9]
        .map(|node| {
            let mut flight = shot.flights[0].clone();
            flight.settings.node = node;
            flight
        })
        .into();
    let mut shots = vec![None; GUN];
    shots.push(Some(Tree { name: "shot".into(), nodes }));
    let mut brawl = Brawl::new(anatomy.with_makes(Makes { shots, ..Makes::default() }));
    let mut stage = Stage::new(&PhysicsSettings::default());
    brawl.join(&mut stage, vec3(0.0, 40.0, -20.0));
    let mut range = Range { stage, brawl };
    range.brawl.fire(&mut range.stage, 0, GUN, Vec3::ZERO, ALONG);
    let states = |range: &Range| {
        range.brawl.volleys.iter().flat_map(|volley| &volley.bullets).map(|bullet| bullet.state).collect::<Vec<_>>()
    };
    range.pass(4);
    assert_eq!(states(&range), [BulletState::Gone, BulletState::Flies]);
    range.pass(4);
    assert!(range.brawl.volleys.is_empty());
}

#[test]
fn a_shot_is_made_at_the_muzzle_and_its_bullet_flies_in_the_plane_of_the_fight() {
    let mut range = Range::new(|_| (), &[]);
    let (at, _) = range.fire(vec3(0.5, 2.0, 0.0), 0);
    assert_eq!(at, vec3(0.0, 2.0, 0.0));
    let volley = &range.brawl.volleys[0];
    assert_eq!([volley.made_at, volley.root.position], [vec3(0.5, 2.0, 0.0), vec3(0.0, 2.0, 0.0)]);
}

const HEIGHTS_OF_THE_BLOCKS: [f32; 2] = [0.0, 3.0];

fn range_with_blocks(speed: f32, walls: &[([f32; 3], [f32; 3])]) -> Range {
    let bullet_with_a_block = |bullet: u32, height: f32| {
        let block = bullet + 1;
        let hides_it = Call { node: block, action: CallAction::SetActive { on: false } };
        let impact = Impact {
            never_stops: false,
            removed_after: None,
            makes: None,
            calls: vec![hides_it],
            faces: Faces::default(),
        };
        let mut nodes = [node(Some(0), vec![Part::Impact(impact)]), node(Some(bullet), vec![])];
        nodes[0].position = [0.0, height, 0.0];
        nodes[1].parts.clone_from(&ground([0.0; 3], [1.0; 3]).nodes[0].parts);
        nodes
    };
    let mut nodes = vec![node(None, vec![Part::RemovedOnLevelChange])];
    for (bullet, height) in [1, 3].into_iter().zip(HEIGHTS_OF_THE_BLOCKS) {
        nodes.extend(bullet_with_a_block(bullet, height));
    }
    let mut anatomy = puppet();
    let shot = Arc::make_mut(&mut anatomy.armory)[GUN].shot.as_mut().expect("the gun shoots");
    anatomy.bursts = Arc::new(vec![shot.clone()]);
    let still = shot.flights[0].own_and_parents[0];
    shot.flights = HEIGHTS_OF_THE_BLOCKS
        .map(|height| {
            let mut flight = shot.flights[0].clone();
            flight.settings.forward.speed = speed;
            let own = sf_physics::unity::Local { position: vec3(0.0, height, 0.0), ..still };
            flight.own_and_parents = vec![own, still];
            flight
        })
        .into();
    let mut shots = vec![None; GUN];
    shots.push(Some(Tree { name: "wall".into(), nodes }));
    let mut stage = Stage::new(&PhysicsSettings::default());
    for (at, size) in walls {
        stage.add(&ground(*at, *size), None);
    }
    let mut brawl = Brawl::new(anatomy.with_makes(Makes { shots, ..Makes::default() }));
    brawl.join(&mut stage, vec3(0.0, 40.0, -20.0));
    Range { stage, brawl }
}

fn first_met_along(range: &mut Range, height: f32) -> Option<f32> {
    let met = range.stage.scene.nearest_on_a_ray(vec3(0.0, height, 0.0), ALONG, 50.0, |_| true);
    met.map(|(_, hit)| hit.distance)
}

#[test]
fn a_shot_that_hits_the_block_of_another_shot_takes_that_one_away() {
    let mut range = range_with_blocks(1.0, &[]);
    range.brawl.fire(&mut range.stage, 0, GUN, ALONG * 10.0, ALONG);
    range.pass(1);
    assert!(HEIGHTS_OF_THE_BLOCKS.iter().all(|height| first_met_along(&mut range, *height).is_some()));
    let root = Transform { position: Vec3::ZERO, rotation: Quat::IDENTITY };
    range.brawl.make(&mut range.stage, Source::Effect(0), root, None);
    range.pass(10);
    let states = |range: &Range, volley: usize| -> Vec<BulletState> {
        range.brawl.volleys[volley].bullets.iter().map(|bullet| bullet.state).collect()
    };
    assert_eq!(states(&range, 0), [BulletState::Gone, BulletState::Flies]);
    assert_ne!(states(&range, 1), [BulletState::Flies]);
    let met = HEIGHTS_OF_THE_BLOCKS.map(|height| first_met_along(&mut range, height).is_some());
    assert_eq!(met, [false, true]);
}

#[test]
fn a_block_flies_with_its_shot_and_is_gone_where_the_shot_hits() {
    let mut range = range_with_blocks(60.0, &[([0.0, 0.0, 20.0], [1.0, 50.0, 1.0])]);
    range.brawl.fire(&mut range.stage, 0, GUN, ALONG * 2.0, ALONG);
    let front = |range: &mut Range| first_met_along(range, HEIGHTS_OF_THE_BLOCKS[1]).expect("a block or the wall");
    range.pass(4);
    assert!((front(&mut range) - (2.0 + 4.0 * 0.0166 * 60.0 - 0.5)).abs() < 1e-3, "{}", front(&mut range));
    range.pass(16);
    assert!((front(&mut range) - 19.5).abs() < 1e-3, "{}", front(&mut range));
}

#[test]
fn a_shot_that_goes_with_the_level_shrinks_to_where_it_began_and_is_gone_after_a_second() {
    let mut range = range_with_blocks(0.0, &[]);
    range.brawl.fire(&mut range.stage, 0, GUN, ALONG * 10.0, ALONG);
    range.pass(1);
    range.brawl.shrink_what_goes_with_the_level(&mut range.stage);
    range.pass(30);
    let volley = &range.brawl.volleys[0];
    let heights: Vec<f32> = volley.bullets.iter().map(|bullet| bullet.at.y).collect();
    assert!((volley.size.x - 0.5).abs() < 1e-3 && (heights[1] - 1.5).abs() < 1e-3, "{:?} {heights:?}", volley.size);
    let front = first_met_along(&mut range, HEIGHTS_OF_THE_BLOCKS[1] / 2.0).expect("the smaller block");
    assert!((front - 9.75).abs() < 1e-3, "{front}");
    assert_eq!(first_met_along(&mut range, HEIGHTS_OF_THE_BLOCKS[1]), None);
    range.pass(31);
    assert!(range.brawl.volleys.is_empty());
    assert_eq!(first_met_along(&mut range, 0.0), None);
}

#[test]
fn a_bullet_with_sparks_goes_in_the_frame_it_hits() {
    let wall = [([0.0, 0.0, 3.5], [1.0, 50.0, 1.0])];
    let mut sparkling = Range::new(|flight| flight.removes_particles = true, &wall);
    sparkling.brawl.fire(&mut sparkling.stage, 0, GUN, Vec3::ZERO, ALONG);
    sparkling.pass(3);
    assert!(sparkling.brawl.volleys.is_empty() && sparkling.brawl.bursts.len() == 1);
    assert_ne!(Range::new(|_| (), &wall).fire(Vec3::ZERO, 3).1, BulletState::Flies);
}

#[test]
fn online_a_shot_pushes_a_crate_only_where_its_shooter_plays() {
    let shot_by = |is_elsewhere: bool| {
        let mut range = Range::new(|_| (), &[]);
        range.stage.side = Side::Guest;
        let crate_ = range.stage.add(&loose_crate(vec3(0.0, 0.0, 4.0)), None)[0].expect("a body");
        if is_elsewhere {
            range.brawl.fighters[0].hear(Report::default());
        }
        range.brawl.fire(&mut range.stage, 0, GUN, Vec3::ZERO, ALONG);
        range.pass(4);
        (range.stage.scene.bodies[crate_].velocity.z, range.brawl.bursts[0].force_added)
    };
    let (speed, told) = shot_by(false);
    assert!(speed > 0.0, "{speed}");
    assert_eq!(told, Some(ALONG * (500.0 * 0.5)));
    assert_eq!(shot_by(true), (0.0, None));
}

fn range_with_a_shot_of(nodes: Vec<Node>) -> Range {
    let mut shots = vec![None; GUN];
    shots.push(Some(Tree { name: "pumpkin".into(), nodes }));
    let mut stage = Stage::new(&PhysicsSettings::default());
    stage.add(&ground([0.0, 0.0, 3.0], [1.0, 50.0, 1.0]), None);
    let mut brawl = Brawl::new(puppet().with_makes(Makes { shots, ..Makes::default() }));
    brawl.join(&mut stage, vec3(0.0, 40.0, -20.0));
    Range { stage, brawl }
}

#[test]
fn a_shot_with_a_random_clip_draws_it_as_it_is_fired() {
    let impact =
        Impact { never_stops: false, removed_after: None, makes: None, calls: vec![], faces: Faces::default() };
    let nodes_with = |clip: Option<Part>| {
        vec![node(None, clip.into_iter().collect()), node(Some(0), vec![Part::Impact(impact.clone())])]
    };
    let [(none, mut dice), (clip, after_it)] =
        [None, Some(Part::PlayRandomClip { clips: 1000, enabled: true })].map(|clip| {
            let mut range = range_with_a_shot_of(nodes_with(clip));
            range.brawl.fire(&mut range.stage, 0, GUN, Vec3::ZERO, ALONG);
            (range.brawl.volleys[0].clip_at_the_start, range.stage.random)
        });
    assert!(none.is_none() && clip.is_some_and(|clip| clip < 1000), "{none:?} {clip:?}");
    dice.next_state();
    assert_eq!(after_it.state(), dice.state());
}

#[test]
fn a_shot_from_an_update_starts_only_after_everybody_has_updated() {
    let mut range = range_with_a_shot_of(vec![node(None, vec![Part::PlayRandomClip { clips: 9, enabled: true }])]);
    range.brawl.volleys.clear();
    let moment = Moment { seconds: 0.02, real_seconds: 0.02 };
    let underway = range.brawl.start_the_update(&mut range.stage, moment);
    range.brawl.fire(&mut range.stage, 0, GUN, Vec3::ZERO, ALONG);
    let clip = |range: &Range| range.brawl.volleys.iter().map(|volley| volley.clip_at_the_start).collect::<Vec<_>>();
    let before = clip(&range);
    range.brawl.finish_the_update(&mut range.stage, underway);
    assert!(before == [None] && clip(&range)[0].is_some(), "{before:?} {:?}", clip(&range));
}

#[test]
fn a_clip_that_a_hit_in_a_step_switches_on_is_drawn_once_in_the_frame_of_the_step() {
    let hit = Impact {
        never_stops: false,
        removed_after: None,
        makes: None,
        calls: vec![Call { node: 1, action: CallAction::EnableRandomClip }],
        faces: Faces::default(),
    };
    let clip = Part::PlayRandomClip { clips: 3, enabled: false };
    let nodes = vec![node(None, vec![]), node(Some(0), vec![Part::Impact(hit), clip])];
    let mut range = range_with_a_shot_of(nodes);
    range.brawl.fire(&mut range.stage, 0, GUN, Vec3::ZERO, ALONG);
    for _ in 0..30 {
        let mut dice = range.stage.random.clone();
        range.pass(1);
        if range.brawl.bursts.is_empty() {
            continue;
        }
        let clips_of_the_hit = range.brawl.bursts[0].heard.into_iter().flatten().count();
        for _ in 0..clips_of_the_hit {
            dice.next_state();
        }
        let drawn = News::OfAShot { volley: range.brawl.volleys[0].id, clip: dice.range(0, 3) as usize };
        assert_eq!(format!("{:?}", range.brawl.news), format!("{:?}", [drawn]));
        assert_eq!(range.stage.random.state(), dice.state());
        range.pass(1);
        assert_eq!(range.brawl.news.len(), 1, "it starts only once");
        return;
    }
    panic!("the shot hits nothing");
}
