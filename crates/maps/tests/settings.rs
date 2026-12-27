use std::path::PathBuf;

#[test]
#[ignore = "needs the game's files in SF_GAME_DATA"]
fn the_settings_of_every_script_in_the_game_can_be_read() {
    let data = PathBuf::from(std::env::var("SF_GAME_DATA").expect("SF_GAME_DATA"));
    let (read, errors) = sf_maps::managed::count_scripts_and_errors(&data).expect("the game's files");
    assert!(errors.is_empty(), "{errors:#?}");
    assert_eq!(read, 18_987);
}
