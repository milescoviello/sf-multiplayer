use crate::scene::{Component, Scene};

pub fn start(own: Component, is_play_testing: bool, scene: &mut impl Scene) {
    if !is_play_testing {
        scene.destroy_a_component(own);
    }
}
