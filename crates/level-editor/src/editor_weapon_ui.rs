use crate::editor::{Done, Editor, Engine};
use crate::editor_ui_base::{EditorUIBase, WindowOpen};
use crate::error::EditorError;
use crate::input::Input;
use crate::level_creator::LevelCreator;
use crate::populate_tool_buttons::PopulateToolButtons;
use crate::publishing::Steam;
use crate::scene::{Scene, Thing};

#[derive(Clone, Debug)]
pub struct SelectableWeapon {
    pub index: i32,
    pub weapon_name: String,
}

#[derive(Clone, Debug)]
pub struct GunButtonUI {
    pub thing: Thing,
    pub text: String,
    weapon: SelectableWeapon,
}

#[derive(Clone, Debug)]
pub struct EditorWeaponUI {
    pub gun_buttons: Vec<GunButtonUI>,
    pub opens_with: Thing,
    gun_menu: Thing,
    base: EditorUIBase,
}

impl GunButtonUI {
    fn init(thing: Thing, weapon: SelectableWeapon) -> Self {
        Self { thing, text: weapon.weapon_name.to_uppercase(), weapon }
    }
}

impl EditorWeaponUI {
    pub fn start(
        gun_menu: Thing,
        cell: Thing,
        all_the_guns: Vec<SelectableWeapon>,
        tool_buttons: &PopulateToolButtons,
        scene: &mut impl Scene,
    ) -> Result<Self, EditorError> {
        let panel = scene.find_below(gun_menu, "Panel").ok_or(EditorError::Gone("panel of the guns"))?;
        let opens_with = tool_buttons.get_tool_button_from_name("weapon", scene);
        let opens_with = opens_with.ok_or(EditorError::Gone("gun button"))?;
        let gun_buttons = Self::populate(all_the_guns, cell, panel, scene);
        Ok(Self { gun_buttons, opens_with, gun_menu, base: EditorUIBase::default() })
    }

    fn populate(guns: Vec<SelectableWeapon>, cell: Thing, panel: Thing, scene: &mut impl Scene) -> Vec<GunButtonUI> {
        let make = |weapon| {
            let thing = scene.copy(cell);
            let button = GunButtonUI::init(thing, weapon);
            scene.set_parent_in_place(thing, panel);
            scene.set_active(thing, true);
            button
        };
        guns.into_iter().map(make).collect()
    }

    pub fn click_the_gun_button(
        editor: &mut Editor,
        engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>,
    ) -> Done {
        let can_use_mouse = editor.managers.inputs.can_use_mouse();
        if editor.weapon_ui.base.validate(WindowOpen::GunMenu, can_use_mouse) {
            return Self::open_gun_menu(editor, engine);
        }
        Ok(())
    }

    fn close_gun_menu(editor: &mut Editor, engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>) -> Done {
        engine.scene.set_active(editor.weapon_ui.gun_menu, false);
        let actions = editor.managers.inputs.set_new_mouse_input_state(true);
        editor.hear(actions, engine)
    }

    fn open_gun_menu(editor: &mut Editor, engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>) -> Done {
        if engine.scene.is_active_in_hierarchy(editor.weapon_ui.gun_menu) {
            return Self::close_gun_menu(editor, engine);
        }
        let actions = editor.managers.inputs.set_new_mouse_input_state(false);
        editor.hear(actions, engine)?;
        engine.scene.set_active(editor.weapon_ui.gun_menu, true);
        Ok(())
    }

    pub fn on_gun_selected(
        button: usize,
        editor: &mut Editor,
        engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>,
    ) -> Done {
        let SelectableWeapon { index, weapon_name } = editor.weapon_ui.gun_buttons[button].weapon.clone();
        engine.scene.info(format!("Gun Selected! {weapon_name} INdex: {index}"));
        editor.managers.current_selected_weapon = index;
        Self::close_gun_menu(editor, engine)?;
        editor.with_the_creator(engine, LevelCreator::on_weapon_brush_changed)
    }
}
