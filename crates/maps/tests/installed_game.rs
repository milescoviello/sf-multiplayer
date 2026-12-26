use sf_maps::Part;

#[test]
#[ignore = "needs an installed copy of the game: SF_GAME_DATA=.../StickFight_Data"]
fn every_map_script_is_read_to_its_last_byte() {
    let game = std::env::var("SF_GAME_DATA").expect("SF_GAME_DATA is set");
    let pack = sf_maps::extract(game.as_ref()).expect("the game's files are read").pack;
    assert_eq!((pack.maps.len(), pack.weapons.len(), pack.spawnables.len()), (120, 36, 18));
    assert!((pack.physics.gravity - -20.0).abs() < f32::EPSILON);
    assert!((pack.physics.step_seconds - 1.0 / 60.0).abs() < 1e-4);
    assert!(pack.maps.iter().all(|map| map.spawn_points.len() == 4));

    let desert8 = pack.maps.iter().find(|map| map.name == "Desert8").expect("Desert8 is in the rotation");
    let parts = desert8.tree.nodes.iter().flat_map(|node| &node.parts);
    assert_eq!(parts.filter(|part| matches!(part, Part::Synced(_))).count(), 162);

    let acts = |weapon: &sf_maps::Weapon| weapon.server_shot.is_some();
    let named: Vec<_> = pack.weapons.iter().filter(|weapon| acts(weapon)).map(|weapon| weapon.name.as_str()).collect();
    assert_eq!(
        named,
        [
            "GOD PISTOL",
            "GRENADE LAUNCHER",
            "THRUSTER",
            "RPG",
            "GUN",
            "SHOTGUN",
            "GRENADE",
            "LAUNCHER",
            "SNAKE MINIGUN",
            "FLYING SNAKE",
            "BEAM",
            "SPRAY",
            "TIME BUBBLE",
            "FLAME THROWER",
        ]
    );

    let path = std::env::temp_dir().join(format!("sf-maps-{}.json.gz", std::process::id()));
    sf_maps::save(&pack, &path).expect("the pack is written");
    let loaded = sf_maps::load(&path).expect("the pack is read back");
    std::fs::remove_file(&path).expect("the pack is removed");
    assert_eq!(serde_json::to_string(&loaded).unwrap(), serde_json::to_string(&pack).unwrap());
}
