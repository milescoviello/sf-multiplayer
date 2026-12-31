use crate::action::Action;
use crate::dialouge_panel_ui::DialougePanelUI;
use crate::level_creator::LevelCreator;
use crate::scene::Scene;
use crate::theme_buttons_ui::ThemeButtonsUI;

pub type Clip = Option<String>;

#[derive(Clone, Debug, Default)]
pub struct LevelEditorSoundHandler {
    pub place_sounds: Vec<Clip>,
    pub drag_sounds: Vec<Clip>,
    pub change_theme_sound: Clip,
    pub change_toggle_sound: Clip,
    pub remove_sounds: Vec<Clip>,
    pub ok_sound: Clip,
    pub no_sound: Clip,
}

fn play_one_of(sounds: &[Clip], scene: &mut impl Scene) {
    let chosen = scene.random().range(0, sounds.len() as i32);
    if let Some(clip) = &sounds[chosen as usize] {
        scene.play_one_shot(Some(clip));
    }
}

impl LevelEditorSoundHandler {
    pub fn start(creator: &mut LevelCreator, dialouge: &mut DialougePanelUI, themes: &mut ThemeButtonsUI) {
        creator.add_on_place_action(Action::PlayPlaceSound);
        creator.add_on_drag_action(Action::PlayDragSound);
        creator.add_on_remove_action(Action::PlayRemoveSound);
        creator.add_on_toggle_changed_action(Action::PlayChangeToggleSound);
        dialouge.add_on_click_action(Action::PlayOkSound);
        dialouge.add_on_clicked_no_action(Action::PlayNoSound);
        themes.add_on_theme_changed_action(Action::PlayChangeThemeSound);
    }

    pub fn play_place_sound(&self, scene: &mut impl Scene) {
        play_one_of(&self.place_sounds, scene);
    }

    pub fn play_drag_sound(&self, scene: &mut impl Scene) {
        play_one_of(&self.drag_sounds, scene);
    }

    pub fn play_remove_sound(&self, scene: &mut impl Scene) {
        play_one_of(&self.remove_sounds, scene);
    }

    pub fn play_no_sound(&self, scene: &mut impl Scene) {
        scene.play_one_shot(self.no_sound.as_deref());
    }

    pub fn play_ok_sound(&self, scene: &mut impl Scene) {
        scene.play_one_shot(self.ok_sound.as_deref());
    }

    pub fn play_change_toggle_sound(&self, scene: &mut impl Scene) {
        scene.play_one_shot(self.change_toggle_sound.as_deref());
    }

    pub fn play_change_theme_sound(&self, scene: &mut impl Scene) {
        scene.play_one_shot(self.change_theme_sound.as_deref());
    }
}
