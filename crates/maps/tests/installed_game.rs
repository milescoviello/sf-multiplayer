use sf_maps::Part;

#[test]
#[ignore = "needs an installed copy of the game: SF_GAME_DATA=.../StickFight_Data"]
fn every_map_script_is_read_to_its_last_byte() {
    let game = std::env::var("SF_GAME_DATA").expect("SF_GAME_DATA is set");
    let sf_maps::Extracted { pack, makes, .. } = sf_maps::extract(game.as_ref()).expect("the game's files are read");
    assert_eq!((pack.maps.len(), pack.weapons.len(), makes.spawnables.len()), (120, 36, 18));
    let tiers = &pack.weapon_tiers;
    let lists = [&tiers.weapons, &tiers.weapons_t2, &tiers.weapons_t3, &tiers.special_tier];
    assert_eq!(lists.map(Vec::len), [13, 12, 10, 4]);
    assert!((pack.physics.gravity - -20.0).abs() < f32::EPSILON);
    assert!((pack.physics.step_seconds - 1.0 / 60.0).abs() < 1e-4);
    assert!(pack.maps.iter().all(|map| map.spawn_points.len() == 4));

    let desert8 = pack.maps.iter().find(|map| map.name == "Desert8").expect("Desert8 is in the rotation");
    let parts = desert8.tree.nodes.iter().flat_map(|node| &node.parts);
    assert_eq!(parts.filter(|part| matches!(part, Part::Synced(_))).count(), 162);

    let path = std::env::temp_dir().join(format!("sf-maps-{}.json.gz", std::process::id()));
    sf_maps::save(&pack, &path).expect("the pack is written");
    let loaded: sf_maps::MapPack = sf_maps::load(&path).expect("the pack is read back");
    std::fs::remove_file(&path).expect("the pack is removed");
    assert_eq!(serde_json::to_string(&loaded).unwrap(), serde_json::to_string(&pack).unwrap());
}

#[test]
#[ignore = "needs an installed copy of the game: SF_GAME_DATA=.../StickFight_Data"]
fn the_lists_of_the_start_scene_name_what_the_game_switches() {
    let game = std::env::var("SF_GAME_DATA").expect("SF_GAME_DATA is set");
    let sf_maps::Extracted { pack, .. } = sf_maps::extract(game.as_ref()).expect("the game's files are read");
    let start = pack.start.expect("a start scene");
    let names = |nodes: &[sf_maps::NodeId]| -> Vec<String> {
        nodes.iter().map(|node| start.tree.nodes[*node as usize].name.clone()).collect()
    };
    assert_eq!(
        names(&start.under_the_manager),
        ["Intro", "LocalCanvas", "OnlineCanvas", "ServerCanvas", "blocks", "Map"]
    );
    assert_eq!(
        (names(&start.enabled_on_start), names(&[start.room, start.door])),
        (vec!["Death".into()], vec!["Map".into(), "Door".into()])
    );
    assert_eq!(names(&start.disabled_on_start), ["Right", "OnlineCanvas", "HostMatchLever"]);
    assert_eq!(names(&start.enabled_when_online), ["ServerCanvas", "BigDoor"]);
    assert_eq!(names(&start.disabled_when_online), ["LocalCanvas"]);
    let levers = start.tree.nodes.iter().flat_map(|node| &node.parts).filter_map(|part| match part {
        Part::HostLever { lever, is_on: false } => Some(*lever),
        _ => None,
    });
    assert_eq!(names(&levers.collect::<Vec<_>>()), ["Forward"]);
}
