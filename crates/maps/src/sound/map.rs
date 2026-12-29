use crate::draw::AudioSource;
use crate::extract::MAIN_SCENE;
use crate::extract::hierarchy::Hierarchy;
use crate::managed::Value;
use crate::unity::{Result, fail};

use super::{SoundId, Sounds};

#[derive(Default)]
pub struct MapSounds {
    pub ghost_platform: Vec<SoundId>,
    pub ice_destruction: Vec<SoundId>,
}

impl Sounds {
    pub fn map_sounds(&self, level: u32) -> Result<MapSounds> {
        let mut found = MapSounds::default();
        let main = Hierarchy::scene(&self.files, MAIN_SCENE)?;
        self.read_sound_scripts(&main, true, level == 0, &mut found)?;
        self.files.close(MAIN_SCENE);
        if level != 0 {
            let name = format!("level{level}");
            let scene = Hierarchy::scene(&self.files, &name)?;
            self.read_sound_scripts(&scene, false, true, &mut found)?;
            self.files.close(&name);
        }
        Ok(found)
    }

    fn read_sound_scripts(&self, scene: &Hierarchy, ghost: bool, ice: bool, found: &mut MapSounds) -> Result<()> {
        for node in &scene.nodes {
            for component in &node.components {
                if ghost
                    && component.script.as_deref() == Some("GhostPlatformSound")
                    && let Some(source) = AudioSource::of(&self.files, node)?
                    && let Some(sound) = source.sound
                {
                    found.ghost_platform.push(SoundId::of(&sound));
                }
                if ice && component.script.as_deref() == Some("IceDestructionAudio") {
                    let settings = self.settings.read(&self.files, &component.at)?.values;
                    let Value::List(clips) = settings.get("clips")? else { return fail("ice audio without clips") };
                    for clip in clips {
                        let Value::Reference(_) = clip else { return fail("ice clip without a reference") };
                        if let Some(sound) = self.sound_of(&component.at, clip)? {
                            found.ice_destruction.push(sound);
                        }
                    }
                }
            }
        }
        Ok(())
    }
}
