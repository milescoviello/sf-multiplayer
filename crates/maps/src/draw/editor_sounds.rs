use std::collections::HashMap;

use super::Art;
use super::voice::AudioSource;
use crate::extract::EDITOR_SCENE;
use crate::extract::hierarchy::{Component, Hierarchy};
use crate::managed::Value;
use crate::sound::{Bus, SoundId};
use crate::unity::{Result, fail};

const SOUNDS: &str = "LevelEditorSoundHandler";
const MUSIC: &str = "Music";

#[derive(Clone, Debug)]
pub struct EditorSounds {
    pub clips: HashMap<String, SoundId>,
    pub volume: f32,
    pub bus: Bus,
    pub song: SoundId,
    pub song_bus: Bus,
    pub volume_of_the_song: f32,
}

impl Art {
    pub fn sounds_of_the_editor(&self) -> Result<EditorSounds> {
        let scene = Hierarchy::scene(&self.files, EDITOR_SCENE)?;
        let (node, script) = scene.find_script(SOUNDS)?;
        let source = |node: usize| {
            let found = AudioSource::of(&self.files, &scene.nodes[node])?;
            found.map_or_else(|| fail("the level editor has no source for its sounds"), Ok)
        };
        let own = source(node)?;
        let Some(music) = scene.child(node, MUSIC) else {
            return fail("the level editor has no music");
        };
        let music = source(music)?;
        let Some(song) = &music.sound else { return fail("the level editor has no song") };
        Ok(EditorSounds {
            clips: self.clips_of(script)?,
            volume: own.volume,
            bus: own.bus,
            song: SoundId::of(song),
            song_bus: music.bus,
            volume_of_the_song: music.volume,
        })
    }

    fn clips_of(&self, script: &Component) -> Result<HashMap<String, SoundId>> {
        let settings = self.settings.read(&self.files, &script.at)?.values;
        let mut found = HashMap::new();
        for (_, value) in &settings.fields {
            let all = match value {
                Value::List(all) => &all[..],
                one => std::slice::from_ref(one),
            };
            for value in all {
                let Value::Reference(clip) = value else { continue };
                if let Some(clip) = self.files.follow(&script.at, *clip)? {
                    found.insert(clip.read()?.string()?, SoundId::of(&clip));
                }
            }
        }
        Ok(found)
    }
}
