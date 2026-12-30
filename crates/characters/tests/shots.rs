use std::sync::Arc;

use sf_characters::puppet::{GUN, ground, puppet};
use sf_characters::{Brawl, BulletState, BurstKind, Moment, Report, Shot};
use sf_maps::draw::{Flight, Gravity, ProjectileBounce};
use sf_maps::{Body, Faces, Impact, Makes, Node, Part, PhysicsSettings, Tree};
use sf_physics::math::{Vec3, vec3};
use sf_stage::Stage;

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
    let body = Body { file_order: 0, mass: 50.0, drag, angular_drag, gravity, kinematic, is_smoothed, constraints: 0 };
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
fn a_bullet_with_sparks_goes_in_the_frame_it_hits() {
    let wall = [([0.0, 0.0, 3.5], [1.0, 50.0, 1.0])];
    let mut sparkling = Range::new(|flight| flight.removes_particles = true, &wall);
    sparkling.brawl.fire(&mut sparkling.stage, 0, GUN, Vec3::ZERO, ALONG);
    sparkling.pass(3);
    assert!(sparkling.brawl.volleys.is_empty() && sparkling.brawl.bursts.len() == 1);
    assert_ne!(Range::new(|_| (), &wall).fire(Vec3::ZERO, 3).1, BulletState::Flies);
}

#[test]
fn a_shot_pushes_a_crate_only_where_its_shooter_plays() {
    let shot_by = |is_elsewhere: bool| {
        let mut range = Range::new(|_| (), &[]);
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
