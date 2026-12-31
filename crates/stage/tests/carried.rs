use sf_maps::{Body, Collider, Node, Part, PhysicsSettings, Shape, Surface, Tree};
use sf_physics::math::vec3;
use sf_stage::{Frame, Happening, Level, Luck, Stage};

fn thing(position: [f32; 3], rotation: [f32; 4]) -> (Stage, Level) {
    let shape = Shape::Box { center: [0.0; 3], size: [1.0; 3] };
    let (trigger, enabled, surface, hazard) = (false, true, Surface::default(), None);
    let (drag, angular_drag, gravity, kinematic, is_smoothed) = (0.0, 0.0, true, false, false);
    let parts = vec![
        Part::Collider(Collider { file_order: 0, shape, trigger, enabled, surface, hazard }),
        Part::Body(Body {
            file_order: 0,
            mass: 500.0,
            drag,
            angular_drag,
            gravity,
            kinematic,
            is_smoothed,
            collides_continuously: false,
            constraints: 0,
        }),
    ];
    let node = Node {
        name: "Crate".into(),
        parent: None,
        active: true,
        layer: 0,
        position,
        rotation,
        scale: [1.49; 3],
        parts,
        file_orders: vec![],
    };
    let mut stage = Stage::new(&PhysicsSettings::default());
    let level =
        Level::new(&mut stage, &Tree { name: "Crate".into(), nodes: vec![node] }, Luck::of(|_, [least, _]| least));
    (stage, level)
}

const RECORDED: [([u32; 7], [u32; 3]); 3] = [
    (
        [0x3b87_c40d, 0xc030_4a01, 0x4199_23d5, 0xb9ba_e818, 0x3a0e_c6d4, 0xba1a_5846, 0x3f7f_fffb],
        [0x3080_0000, 0, 0x3600_0000],
    ),
    ([0x3b16_3ec7, 0xc02f_8c36, 0x4198_ba3d, 0xbc2f_ee31, 0x3a04_0ca7, 0x3a6b_3c3d, 0x3f7f_fc30], [0, 0, 0x3600_0000]),
    (
        [0xbce1_b5d8, 0xc030_315a, 0x4196_39f2, 0xbaa0_05c2, 0xbb54_9312, 0xba27_484e, 0x3f7f_ff98],
        [0x3200_0000, 0, 0xb600_0000],
    ),
];

#[test]
fn a_thing_that_a_script_moves_gets_its_collider_where_the_engine_puts_it() {
    for (place, wanted) in RECORDED {
        let [x, y, z, qx, qy, qz, qw] = place.map(f32::from_bits);
        let (mut stage, mut level) = thing([x, y, z - 1.0], [qx, qy, qz, qw]);
        level.shift(&mut stage, 0, vec3(0.0, 0.0, 1.0));
        let collider = stage.scene.shapes.iter().find(|shape| shape.body.is_some()).expect("a collider");
        assert_eq!(collider.place.position.to_array().map(|part| (part + 0.0).to_bits()), wanted);
    }
}

#[test]
fn a_thing_that_leaves_with_the_screen_goes_after_three_seconds() {
    let (mut stage, mut level) = thing([0.0, -12.0, 0.0], [0.0, 0.0, 0.0, 1.0]);
    level.remove_off_screen();
    let mut frames = 0;
    while level.happened.is_empty() && frames < 300 {
        level.update(&mut stage, Frame::of(1.0 / 60.0));
        frames += 1;
    }
    assert!(matches!(level.happened[..], [Happening::Gone { node: 0 }]));
    assert!((180..=181).contains(&frames), "{frames}");
}
