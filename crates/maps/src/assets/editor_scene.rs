use std::collections::HashMap;

use super::{AssetFiles, AssetPart, Assets};
use crate::extract::EDITOR_SCENE;
use crate::extract::hierarchy::{Component, Hierarchy};
use crate::managed::{Settings, Value};
use crate::unity::{GameFiles, LocalPointer, Result, fail};

const SCRIPTS_WITH_SETTINGS: [&str; 15] = [
    "LevelCreator",
    "EditorLoadSaveUI",
    "DialougePanelUI",
    "MapSizeHandler",
    "InterfaceManager",
    "EditorWeaponUI",
    "PopulateToolButtons",
    "ThemeButtonsUI",
    "EditorToolsUI",
    "LevelEditorSoundHandler",
    "EnableObjectsOnAwake",
    "PlaytestingUI",
    "EditorSystemUI",
    "LevelButtonUI",
    "TMP_InputField",
];

const SWITCHES: [(&str, &str); 2] = [("Toggle", "m_IsOn"), ("AspectFix", "scale")];

#[derive(Clone, Debug, PartialEq)]
pub enum Setting {
    Nothing,
    Number(f32),
    Thing(usize),
    Asset(String),
    List(Vec<Setting>),
}

#[derive(Clone, Debug)]
pub struct EditorScene {
    pub assets: Assets,
    pub roots: Vec<usize>,
    settings: HashMap<(String, String), Setting>,
    switches: HashMap<(usize, &'static str), bool>,
}

impl EditorScene {
    pub(crate) fn read(files: &GameFiles, settings: &Settings) -> Result<(Self, AssetFiles)> {
        let scene = Hierarchy::scene(files, EDITOR_SCENE)?;
        let (assets, asset_files) = Assets::with_a_scene(files, settings, &scene, scene.clone())?;
        let shelf = &asset_files.hierarchy;
        let first = assets.cube + 1;
        let roots = (first..shelf.nodes.len()).filter(|node| shelf.nodes[*node].parent.is_none()).collect();
        let (mut found, mut switches) = (HashMap::new(), HashMap::new());
        for node in first..shelf.nodes.len() {
            for component in &shelf.nodes[node].components {
                if let Some((script, field)) = SWITCHES.iter().find(|own| component.script.as_deref() == Some(own.0)) {
                    switches.insert((node, *script), settings.read(files, &component.at)?.values.flag(field)?);
                }
                let name = component.script.as_deref().filter(|name| SCRIPTS_WITH_SETTINGS.contains(name));
                let Some(script) = name else { continue };
                for (field, value) in &settings.read(files, &component.at)?.values.fields {
                    let value = setting(files, shelf, (node, component), value)?;
                    found.entry((script.to_owned(), field.to_string())).or_insert(value);
                }
            }
        }
        Ok((Self { assets, roots, settings: found, switches }, asset_files))
    }

    pub fn setting(&self, script: &str, field: &str) -> Result<&Setting> {
        let found = self.settings.get(&(script.to_owned(), field.to_owned()));
        found.map_or_else(|| fail(format!("{script} of the level editor has no {field}")), Ok)
    }

    pub fn thing(&self, script: &str, field: &str) -> Result<usize> {
        match self.setting(script, field)? {
            Setting::Thing(thing) => Ok(*thing),
            other => fail(format!("{field} of {script} is {other:?}, not an object")),
        }
    }

    pub fn number(&self, script: &str, field: &str) -> Result<f32> {
        match self.setting(script, field)? {
            Setting::Number(number) => Ok(*number),
            other => fail(format!("{field} of {script} is {other:?}, not a number")),
        }
    }

    pub fn list(&self, script: &str, field: &str) -> Result<&[Setting]> {
        match self.setting(script, field)? {
            Setting::List(list) => Ok(list),
            other => fail(format!("{field} of {script} is {other:?}, not a list")),
        }
    }

    fn switch(&self, thing: usize, script: &'static str) -> Result<bool> {
        let found = self.switches.get(&(thing, script)).copied();
        found.map_or_else(|| fail(format!("{} has no {script}", self.assets.things[thing].name)), Ok)
    }

    pub fn is_on(&self, script: &str, toggle: &str) -> Result<bool> {
        self.switch(self.thing(script, toggle)?, "Toggle")
    }

    pub fn grows_with_the_map(&self, camera: usize) -> Result<bool> {
        self.switch(camera, "AspectFix")
    }

    pub fn owners_of(&self, script: &str) -> Vec<usize> {
        let has = |thing: &usize| {
            let parts = &self.assets.things[*thing].parts;
            parts.iter().any(|part| matches!(part, AssetPart::Script { name, .. } if &**name == script))
        };
        (self.assets.cube + 1..self.assets.things.len()).filter(has).collect()
    }

    pub fn owner_of(&self, script: &str) -> Result<usize> {
        let first = self.owners_of(script).first().copied();
        first.map_or_else(|| fail(format!("the level editor has no {script}")), Ok)
    }
}

fn setting(files: &GameFiles, shelf: &Hierarchy, from: (usize, &Component), value: &Value) -> Result<Setting> {
    Ok(match value {
        Value::Number(number) => Setting::Number(*number),
        Value::Integer(number) => Setting::Number(*number as f32),
        Value::Flag(flag) => Setting::Number(f32::from(*flag)),
        Value::Reference(target) => reference(files, shelf, from, *target)?,
        Value::List(all) => {
            Setting::List(all.iter().map(|value| setting(files, shelf, from, value)).collect::<Result<_>>()?)
        }
        _ => Setting::Nothing,
    })
}

fn reference(
    files: &GameFiles,
    shelf: &Hierarchy,
    (node, component): (usize, &Component),
    target: LocalPointer,
) -> Result<Setting> {
    if let Some(thing) = shelf.owner_beside(node, files, &component.at, target)? {
        return Ok(Setting::Thing(thing));
    }
    let Some(asset) = files.follow(&component.at, target)? else { return Ok(Setting::Nothing) };
    Ok(Setting::Asset(asset.read()?.string()?))
}
