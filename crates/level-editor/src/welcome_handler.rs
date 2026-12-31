use crate::level_creator::LevelCreator;
use crate::scene::{Scene, Thing};

const WELCOME_KEY: &str = "PlayedEditor";

pub fn awake(own: Thing, creator: &mut LevelCreator, scene: &mut impl Scene) {
    close(own, creator, scene);
}

pub fn close(own: Thing, creator: &mut LevelCreator, scene: &mut impl Scene) {
    creator.init();
    scene.set_active(own, false);
    scene.set_preference(WELCOME_KEY, 1);
}
