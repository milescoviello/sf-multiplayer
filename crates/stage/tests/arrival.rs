use sf_maps::{Body, Collider, ConstantForce, Destructible, Node, Part, PhysicsSettings, Shape, Surface, Tree};
use sf_stage::{Level, Luck, Stage};

const FALLS_WHILE_LOADING: f32 = 0.03;

fn node(name: &str, parent: Option<u32>, position: [f32; 3], parts: Vec<Part>) -> Node {
    let (rotation, scale) = ([0.0, 0.0, 0.0, 1.0], [1.0; 3]);
    Node { name: name.into(), parent, active: true, layer: 0, position, rotation, scale, parts, file_orders: vec![] }
}

fn body(is_smoothed: bool) -> [Part; 2] {
    let (drag, angular_drag, gravity, kinematic) = (0.0, 0.0, true, false);
    let own = Body { file_order: 0, mass: 10.0, drag, angular_drag, gravity, kinematic, is_smoothed, constraints: 0 };
    let shape = Shape::Box { center: [0.0; 3], size: [1.0; 3] };
    let (trigger, enabled, surface, hazard) = (false, true, Surface::default(), None);
    [Part::Body(own), Part::Collider(Collider { file_order: 0, shape, trigger, enabled, surface, hazard })]
}

fn arrived(nodes: Vec<Node>) -> (Stage, Level) {
    let physics = PhysicsSettings { layer_masks: vec![u32::MAX; 32], ..PhysicsSettings::default() };
    let mut stage = Stage::new(&physics);
    let tree = Tree { name: "Map".into(), nodes };
    let mut level = Level::new(&mut stage, &tree, Luck::of(|_, [least, _]| least));
    level.arrive(&mut stage);
    (stage, level)
}

fn beside_the_screen(things: impl IntoIterator<Item = Node>) -> Vec<Node> {
    std::iter::once(node("Map", None, [0.0, 0.0, -40.0], vec![])).chain(things).collect()
}

#[test]
fn a_map_slides_in_and_lets_go_of_all_but_its_pieces() {
    let (index, threshold, middle) = (0, 8.0, [0.0; 3]);
    let piece =
        |simple| Part::Destructible(Destructible { index, threshold, simple, event: false, middle, calls: vec![] });
    let with = |name, z, part| node(name, Some(0), [0.0, 5.0, z], body(false).into_iter().chain([part]).collect());
    let none = [0.0; 3];
    let pushed = ConstantForce { force: [0.0, 500.0, 0.0], relative_force: none, torque: none, relative_torque: none };
    let things = [
        with("Pushed", 0.0, Part::ConstantForce(pushed)),
        with("Ice", 3.0, piece(false)),
        with("Chain", 6.0, piece(true)),
        with("Rock", 9.0, Part::StaysKinematic),
        node("Link", Some(0), [0.0, 5.0, 12.0], body(false).into_iter().chain([true, false].map(piece)).collect()),
    ];
    let (stage, level) = arrived(beside_the_screen(things));
    let is_held = |node: usize| stage.scene.bodies[level.added.bodies[node].expect("a body")].is_kinematic;
    assert_eq!([1, 2, 3, 4, 5].map(is_held), [false, true, false, true, false]);
    let places = [1, 2, 3, 4].map(|node| level.place_of(node).position);
    assert_eq!(places.map(|place| place.z), [0.0, 3.0, 6.0, 9.0]);
    let moved = places.map(|place| (place.y - 5.0).abs());
    assert!(moved.iter().all(|moved| *moved < 2.0 * FALLS_WHILE_LOADING), "a push saved up while held: {moved:?}");
}

#[test]
fn a_smoothed_body_goes_away_between_its_last_two_places() {
    let two = [(false, 0.0), (true, 5.0)];
    let two = two.map(|(is_smoothed, z)| node("Crate", Some(0), [0.0, 5.0, z], body(is_smoothed).into()));
    let (_, level) = arrived(beside_the_screen(two));
    let [plain, smoothed] = [1, 2].map(|node| level.place_of(node).position.y);
    assert!(plain < smoothed && smoothed < 5.0, "{plain} {smoothed}");
}
