use std::sync::Arc;

use sf_characters::puppet::{GUN, SWORD, ground, puppet};
use sf_characters::saw::Saw;
use sf_characters::{Brawl, BurstKind, Limb, Moment};
use sf_maps::{Collider, Curve, Hazard, Node, Part, PhysicsSettings, Shape, Surface};
use sf_physics::math::vec3;
use sf_stage::Stage;

const FRAME: Moment = Moment { seconds: 1.0 / 60.0, real_seconds: 1.0 / 60.0 };

fn saw() -> Saw {
    let shell = Collider {
        file_order: 0,
        shape: Shape::Sphere { center: [0.0; 3], radius: 1.5 },
        trigger: false,
        enabled: true,
        surface: Surface::default(),
        hazard: Some(Hazard::Lava),
    };
    let mut around_the_boss = ground([0.0; 3], [1.0; 3]);
    let below_the_boss =
        Node { parent: Some(0), parts: vec![Part::Collider(shell)], ..around_the_boss.nodes[0].clone() };
    around_the_boss.nodes[0].parts = vec![];
    around_the_boss.nodes.push(below_the_boss);
    Saw {
        root: 0,
        spin: 0,
        particle: 0,
        sparks: None,
        shell: around_the_boss,
        shell_root: 1,
        follow: Limb::Torso as usize,
        follow_multiplier: 1.0,
        follow_cap: [0.0; 2],
        follow_cap_top: [0.0; 2],
        degrees_per_second: [0.0; 3],
        spin_when_shooting: false,
        ignore_character_stuff: true,
        spin_seconds_to_start: 0.0,
        spin_seconds_before_starting: 0.0,
        spin_start_curve: Curve { keys: vec![] },
        volume: 0.0,
        cutoff: 0.0,
        spikes: vec![],
    }
}

fn boss_with_a_saw(other_at: f32) -> (Stage, Brawl) {
    let mut anatomy = puppet();
    Arc::make_mut(&mut anatomy.armory)[SWORD].saw = Some(saw());
    let own_limbs_pass = |layer: u32| if (8..12).contains(&layer) { !(1 << layer) } else { u32::MAX };
    let mut stage = Stage::new(&PhysicsSettings {
        layer_masks: (0..32).map(own_limbs_pass).collect(),
        ..PhysicsSettings::default()
    });
    let mut brawl = Brawl::new(anatomy);
    for along in [0.0, other_at] {
        brawl.join(&mut stage, vec3(0.0, 0.0, along));
    }
    brawl.fighters.iter_mut().for_each(|own| own.health_handler.since_spawn = 1.0);
    brawl.fighters[0].take(SWORD);
    brawl.every_frame(&mut stage, FRAME);
    (stage, brawl)
}

#[test]
fn the_shell_of_the_saw_burns_who_touches_it_but_not_its_owner() {
    let health_beside = |other_at: f32| {
        let (mut stage, mut brawl) = boss_with_a_saw(other_at);
        for _ in 0..5 {
            brawl.step(&mut stage);
            brawl.every_frame(&mut stage, FRAME);
        }
        brawl.fighters.iter().map(|own| own.health_handler.health.round() as i32).collect::<Vec<_>>()
    };
    assert_eq!(health_beside(1.6), [100, 65]);
    assert_eq!(health_beside(6.0), [100, 100]);
}

#[test]
fn the_shell_of_the_saw_throws_bullets_back_until_the_saw_is_put_away() {
    for has_its_saw in [true, false] {
        let (mut stage, mut brawl) = boss_with_a_saw(20.0);
        if !has_its_saw {
            sf_characters::Fighting::dissarm(&mut brawl.fighters[0], &mut stage);
        }
        let torso = stage.scene.bodies[brawl.fighters[0].bodies[Limb::Torso as usize]].pose().position;
        let from = vec3(0.0, torso.y, -8.0);
        brawl.fire(&mut stage, 1, GUN, from, vec3(0.0, 0.0, 1.0));
        for _ in 0..6 {
            brawl.step(&mut stage);
        }
        let flies_back = brawl.volleys[0].bullets[0].toward().z < -0.9;
        let is_unhurt = brawl.fighters[0].health_handler.health > 99.0;
        assert_eq!([flies_back, is_unhurt], [has_its_saw; 2]);
        if has_its_saw {
            assert!(brawl.bursts.iter().any(|burst| burst.kind == BurstKind::Neither));
        }
    }
}
