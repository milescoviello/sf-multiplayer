mod chart;
mod treemap;

use std::error::Error;
use std::path::{Path, PathBuf};

use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Progress {
    section: Vec<Section>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Section {
    title: String,
    group: Vec<Group>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Group {
    name: String,
    #[serde(default)]
    exact: Vec<String>,
    #[serde(default)]
    runs: Vec<String>,
    #[serde(default)]
    open: Vec<String>,
}

#[derive(Clone, Copy, Default)]
struct Count {
    exact: usize,
    runs: usize,
    all: usize,
}

impl Count {
    fn of<'a>(groups: impl IntoIterator<Item = &'a Group>) -> Self {
        groups.into_iter().fold(Self::default(), |sum, group| Self {
            exact: sum.exact + group.exact.len(),
            runs: sum.runs + group.runs.len(),
            all: sum.all + group.size(),
        })
    }
}

impl Group {
    fn size(&self) -> usize {
        self.exact.len() + self.runs.len() + self.open.len()
    }
}

fn docs() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs")
}

fn drawn() -> Result<String, Box<dyn Error>> {
    let progress: Progress = toml::from_str(&std::fs::read_to_string(docs().join("progress.toml"))?)?;
    Ok(chart::draw(&progress.section))
}

fn main() -> Result<(), Box<dyn Error>> {
    std::fs::write(docs().join("progress.svg"), drawn()?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{Progress, docs, drawn};

    fn progress() -> Progress {
        toml::from_str(&std::fs::read_to_string(docs().join("progress.toml")).expect("the data")).expect("valid data")
    }

    #[test]
    fn every_part_is_in_the_picture() {
        let picture = drawn().expect("a picture");
        let parts: usize = progress().section.iter().flat_map(|section| &section.group).map(super::Group::size).sum();
        assert_eq!(picture.matches("<title>").count(), parts);
    }

    #[test]
    fn every_exact_physics_scene_has_its_recording() {
        let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("../physics/tests");
        let progress = progress();
        let physics = progress.section.iter().find(|section| section.title == "Physics").expect("the physics section");
        for scene in physics.group.iter().flat_map(|group| &group.exact) {
            let recorded =
                ["recordings", "casts"].map(|folder| tests.join(folder).join(format!("{scene}.steps")).exists());
            assert!(recorded.contains(&true), "{scene} has no recording");
        }
    }

    #[test]
    fn nothing_is_listed_twice_in_a_group() {
        for group in progress().section.iter().flat_map(|section| &section.group) {
            let mut names: Vec<&String> = group.exact.iter().chain(&group.runs).chain(&group.open).collect();
            names.sort();
            assert!(names.windows(2).all(|pair| pair[0] != pair[1]), "{} lists something twice", group.name);
        }
    }
}
