use crate::editor::{Done, Editor, Engine};
use crate::input::Input;
use crate::publishing::Steam;
use crate::resources_manager::ResourcesManager;
use crate::scene::{Level, Scene, Thing};

#[derive(Clone, Debug)]
pub struct ToolButtonUI {
    pub thing: Thing,
    pub text: String,
    name: String,
}

#[derive(Clone, Debug, Default)]
pub struct PopulateToolButtons {
    pub tool_buttons: Vec<ToolButtonUI>,
}

impl ToolButtonUI {
    pub fn init(thing: Thing, object_name: &str, scene: &mut impl Scene) -> Self {
        scene.set_name(thing, &format!("{object_name}ToolButton"));
        Self { thing, text: object_name.to_uppercase(), name: object_name.to_owned() }
    }

    pub fn on_button_was_clicked(
        &self,
        editor: &mut Editor,
        engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>,
    ) -> Done {
        if !editor.managers.inputs.can_use_mouse() {
            return Ok(());
        }
        if self.name.is_empty() {
            engine.scene.log(Level::Error, "Name is Empty!".into());
        }
        editor.with_the_creator(engine, |creator, frame| creator.set_selected_game_object_from_ui(&self.name, frame))
    }
}

impl PopulateToolButtons {
    pub fn start(prefab: Thing, own: Thing, resources: &ResourcesManager, scene: &mut impl Scene) -> Self {
        let mut tool_buttons = vec![];
        for placeable in &resources.placeable_objects {
            let name = scene.name(*placeable);
            let thing = scene.copy_under(prefab, own);
            tool_buttons.push(ToolButtonUI::init(thing, &name, scene));
            scene.set_active(thing, true);
        }
        Self { tool_buttons }
    }

    pub fn get_tool_button_from_name(&self, button_name: &str, scene: &mut impl Scene) -> Option<Thing> {
        for button in &self.tool_buttons {
            let name = scene.name(button.thing);
            scene.info(format!("Seraching: {name}"));
            if name.to_lowercase().contains(&button_name.to_lowercase()) {
                return Some(button.thing);
            }
        }
        None
    }
}
