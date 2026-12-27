use std::sync::Arc;

use sf_characters::puppet::{GUN, ground, puppet};
use sf_characters::{Brawl, BulletState, Facet, Moment, Shot};
use sf_maps::PhysicsSettings;
use sf_maps::draw::Flight;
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
        for _ in 0..steps {
            self.brawl.move_bodies(&mut self.stage);
            self.brawl.every_frame(&mut self.stage, Moment { seconds: 1.0 / 60.0, real_seconds: 1.0 / 60.0 });
        }
        let bullet = &self.brawl.volleys[0].bullets[0];
        (bullet.at, bullet.state)
    }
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
}

#[test]
fn a_bullet_that_only_grazes_still_hits() {
    let wall = [([0.0, 0.0, 5.0], [1.0, 1.0, 1.0])];
    assert_ne!(Range::new(|_| (), &wall).fire(vec3(0.0, 0.7, 0.0), 6).1, BulletState::Flies);
    assert_eq!(Range::new(|_| (), &wall).fire(vec3(0.0, 0.9, 0.0), 6).1, BulletState::Flies);
}

#[test]
fn a_mesh_stops_bullets_from_both_sides() {
    let corners = [vec3(-1.0, -1.0, 5.0), vec3(-1.0, 1.0, 5.0), vec3(2.0, 0.0, 5.0)];
    let [a, b, c] = corners;
    for corners in [[a, b, c], [a, c, b]] {
        let mut range = Range::new(|_| (), &[]);
        range.brawl.facets.push(Facet { layer: 0, corners });
        let (at, state) = range.fire(Vec3::ZERO, 6);
        assert!(is_near(at, ALONG * 5.0) && state != BulletState::Flies, "{at:?}");
        assert_eq!(range.brawl.volleys[0].bullets[0].burst_toward, Some(-ALONG));
    }
}

#[test]
fn a_bouncing_bullet_comes_back_and_a_heavy_one_falls_and_slows_down() {
    let mut bouncy = Range::new(|flight| flight.bounces = 1, &[([0.0, 0.0, 5.5], [1.0, 50.0, 1.0])]);
    assert!(bouncy.fire(Vec3::ZERO, 8).0.z < 0.0);
    let heavy = |flight: &mut Flight| (flight.fall_acceleration, flight.friction, flight.speed) = (25.0, 1.0, 45.0);
    let (at, _) = Range::new(heavy, &[]).fire(Vec3::ZERO, 60);
    assert!((at.y + 12.5).abs() < 0.3 && at.z < 25.0 && at.z > 5.0, "{at:?}");
}
