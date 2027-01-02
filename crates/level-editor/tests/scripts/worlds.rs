use sf_game::MapWrapper;
use sf_level_editor::custom_map::{CustomMap, OutsideOfAMatch};
use sf_level_editor::scene::{Scene, Thing};
use sf_level_editor::world::{Camera, World};
use sf_maps::assets::{Asset, AssetPart, AssetWeapon, Assets, Placed, Theme};
use sf_maps::editor::{CustomLevel, SaveableLevelObject, SaveableWeaponObject};
use sf_maps::{Collider, Shape, Surface};
use sf_physics::math::{Quat, vec3};
use sf_physics::unity::from_euler_degrees;

const BLOCK: usize = 0;
const PLANT: usize = 1;
const BACKGROUND: usize = 2;

fn asset(name: &str, scale: [f32; 3], parts: Vec<AssetPart>) -> Asset {
    let (position, rotation) = ([0.0; 3], [0.0, 0.0, 0.0, 1.0]);
    Asset { name: name.to_owned(), children: vec![], is_active: true, layer: 0, position, rotation, scale, parts }
}

fn a_block() -> Vec<AssetPart> {
    let collider = Collider {
        file_order: 0,
        shape: Shape::Box { center: [0.0; 3], size: [1.0; 3] },
        trigger: false,
        enabled: true,
        surface: Surface::default(),
        hazard: None,
    };
    vec![AssetPart::Collider(collider), AssetPart::MeshRenderer { middle: [0.0; 3], half: [0.5; 3] }]
}

fn assets() -> Assets {
    let theme = Theme {
        name: "Castle".to_owned(),
        shall_tile: false,
        background: BACKGROUND,
        ground_material: Some("red".to_owned()),
        theme_material: Some("dark".to_owned()),
        vegetation: vec![PLANT],
    };
    let things = vec![
        asset("GROUND", [1.0; 3], a_block()),
        asset("Tree", [0.5; 3], vec![]),
        asset("BG", [2.2; 3], vec![]),
        asset("GROUND", [1.0; 3], a_block()),
    ];
    Assets {
        things,
        character: BLOCK,
        placeable: vec![BLOCK],
        spawnable: vec![],
        themes: vec![theme],
        weapons: vec![AssetWeapon { index: 7, name: "Gun".to_owned(), thing: PLANT }],
        cube: 3,
    }
}

fn saved(position: [f32; 2], scale: [f32; 2], props_seed: i32) -> SaveableLevelObject {
    let rotation = [0.0; 2];
    let object_id = "GROUND".to_owned();
    SaveableLevelObject { position, rotation, scale, object_id, has_mirror_object: false, props_seed, network_id: -1 }
}

fn built(objects: Vec<SaveableLevelObject>) -> Vec<Placed> {
    let spawn_points = vec![[3.0, 4.0]; 4];
    let level = CustomLevel { spawn_points, objects, weapons: vec![], map_size: 10.0, theme: 0, version: None };
    let map = CustomMap::build(&assets(), level, MapWrapper::default(), false).expect("the map is built");
    assert_eq!(map.spawn_points, [[0.0, 4.0, 3.0]; 4]);
    map.things
}

#[test]
fn a_block_with_plants_gets_the_material_and_the_ground_of_its_theme() {
    let things = built(vec![saved([-9.224_063, 1.205_208_8], [9.270_838, 2.317_778], 77)]);
    let find = |name: &str| things.iter().find(|own| own.name == name).expect(name);
    let (block, ground) = (find("GROUND(Clone)"), find("Cube"));
    let near = |own: [f32; 3], game: [f32; 3]| own.iter().zip(game).all(|(own, game)| (own - game).abs() < 1e-3);
    assert!(near(block.position, [0.0, -9.399, 1.205]) && near(block.scale, [1.0, 1.968, 9.271]), "{block:?}");
    assert_eq!(block.material.as_deref(), Some("dark"));
    assert_eq!(ground.material.as_deref(), Some("red"));
    let top = block.position[1] + block.scale[1] * ground.position[1];
    assert!((top - -8.241).abs() < 1e-3, "the game put the ground at -8.241, here it is at {top}");
    assert!(near([block.scale[1] * ground.scale[1]; 3], [0.35; 3]), "{ground:?}");
    let plants: Vec<_> = things.iter().filter(|own| own.name == "Tree(Clone)").collect();
    assert!(!plants.is_empty() && plants.iter().all(|plant| !plant.is_active), "the game never shows its plants");
}

#[test]
fn what_is_built_knows_the_order_of_making_and_what_was_changed_since() {
    let things =
        built(vec![saved([0.0, 1.0], [9.0, 2.0], 77), saved([5.0, 1.0], [3.0, 2.0], SaveableLevelObject::NO_SEED)]);
    let blocks: Vec<&Placed> = things.iter().filter(|own| own.name == "GROUND(Clone)").collect();
    let find = |name: &str| things.iter().find(|own| own.name == name).expect(name);
    let (plant, strip) = (find("Tree(Clone)"), find("Cube"));
    let order = [blocks[0], plant, strip, blocks[1]].map(|own| own.made_as_number);
    assert!(order.is_sorted() && order[0] < order[3], "{order:?}");
    let [grown, plain] = [blocks[0], blocks[1]].map(|own| own.box_collider.expect("a block has a box"));
    assert!(
        (grown.size[1] - 2.0 / 1.65).abs() < 1e-5 && (grown.center[1] - 0.35 / 2.0 / 1.65).abs() < 1e-5,
        "{grown:?}"
    );
    assert_eq!((plain.center, plain.size), ([0.0; 3], [1.0; 3]));
    assert_eq!([blocks[0], strip].map(|own| own.has_lost_its_colliders), [false, true]);
}

#[test]
fn only_weapons_with_a_number_stay_on_the_ground_of_a_network_match() {
    let gun = |network_id| SaveableWeaponObject {
        position: [1.0, 2.0],
        weapon_index: 7,
        has_mirror_object: false,
        network_id,
    };
    let level = CustomLevel {
        spawn_points: vec![[3.0, 4.0]; 4],
        objects: vec![],
        weapons: vec![gun(5), gun(-1)],
        map_size: 10.0,
        theme: 0,
        version: None,
    };
    for (is_network_match, numbers) in [(true, [(Some(5), true), (None, false)]), (false, [(None, false); 2])] {
        let map = CustomMap::build(&assets(), level.clone(), MapWrapper::of_workshop_item(42), is_network_match);
        let things = map.expect("the map is built").things;
        assert_eq!(things[0].name, "Map_Custom 42");
        let guns = things.iter().filter(|own| own.name == "Tree(Clone)");
        assert_eq!(guns.map(|own| (own.network_index, own.is_ground_weapon)).collect::<Vec<_>>(), numbers);
    }
}

#[test]
fn a_block_without_plants_stays_as_it_was_saved() {
    let things = built(vec![saved([2.0, 1.0], [3.0, 2.0], SaveableLevelObject::NO_SEED)]);
    let names: Vec<_> = things.iter().map(|own| own.name.as_str()).collect();
    let points = ["SpawnPoint0", "SpawnPoint1", "SpawnPoint2", "SpawnPoint3"];
    assert_eq!(names, [&["Map_Custom Hej", "BG(Clone)", "GROUND(Clone)"][..], &points].concat());
    let block = &things[2];
    assert_eq!((block.position, block.scale, &block.material), ([0.0, 2.0, 1.0], [1.0, 2.0, 3.0], &None));
}

#[test]
fn a_place_on_the_screen_is_where_the_game_drags_to() {
    let mut world = World::new(&assets(), OutsideOfAMatch::default());
    world.screen = [1920, 1080];
    let camera = world.create("Main Camera");
    world.set_position(camera, vec3(-10.0, 0.0, 0.0));
    world.set_rotation(camera, from_euler_degrees([0.0, 90.0, 0.0]));
    world.hang_a_camera(
        camera,
        Camera { half_height: 10.0125, view: [0.2, 0.2, 1.0, 1.0], near: 0.3, far: 1000.0 },
        true,
    );
    let ray = world.screen_point_to_ray(vec3(1300.0, 400.0, 0.0));
    let text = format!("({:.1}, {:.1})", ray.origin.y, ray.origin.z);
    assert_eq!(text, "(-5.7, -3.4)", "the log of the game says so");
    let back = world.world_to_screen_point(ray.origin);
    assert!((back.x - 1300.0).abs() < 0.01 && (back.y - 400.0).abs() < 0.01, "{back:?}");
}

#[test]
fn rays_and_boxes_meet_what_is_in_their_way() {
    let mut world = World::new(&assets(), OutsideOfAMatch::default());
    let put = |world: &mut World<_>, y: f32, turned: Quat| {
        let block = world.copy_at(Thing(BLOCK as u32), vec3(0.0, y, 0.0), turned);
        world.set_local_scale(block, vec3(1.0, 2.0, 2.0));
        block
    };
    let straight = put(&mut world, 0.0, Quat::IDENTITY);
    let turned = put(&mut world, 5.0, from_euler_degrees([45.0, 0.0, 0.0]));
    let ahead = vec3(1.0, 0.0, 0.0);
    let boxed = |world: &World<_>, y: f32, z: f32| world.box_cast_all(vec3(-9.0, y, z), vec3(0.5, 0.5, 0.5), ahead);
    let looked = |world: &World<_>, y: f32| {
        world.raycast_all(sf_level_editor::scene::Ray { origin: vec3(-9.0, y, 0.0), direction: ahead })
    };
    assert_eq!((looked(&world, 0.9), looked(&world, 1.1)), (vec![straight], vec![]));
    assert_eq!((looked(&world, 3.7), looked(&world, 3.5)), (vec![turned], vec![]));
    assert_eq!((boxed(&world, 1.4, 0.0), boxed(&world, 1.6, 0.0)), (vec![straight], vec![]));
    assert_eq!(boxed(&world, 5.0, 1.8), [turned]);
    assert_eq!(boxed(&world, 6.3, 1.3), [], "the corners of the two bounds meet, the boxes do not");
    world.set_active(straight, false);
    world.destroy(turned);
    world.end_the_frame();
    assert_eq!((looked(&world, 0.0), looked(&world, 5.0)), (vec![], vec![]));
}
