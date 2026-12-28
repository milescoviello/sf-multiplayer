use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::extract::hierarchy::Hierarchy;
use crate::model::{NodeId, Part};
use crate::unity::{GameFiles, LocalPointer, Pointer, Reader, Result, fail};

const TRANSFORM: i32 = 4;
const FLOATS_OF_A_PLACE: usize = 10;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnimationEvent {
    pub time: f32,
    pub function: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Moves {
    Position,
    Degrees,
    Scale,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stretch {
    pub from: f32,
    pub cubic: [f32; 4],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub node: NodeId,
    pub moves: Moves,
    pub axes: [Vec<Stretch>; 3],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub seconds: f32,
    pub tracks: Vec<Track>,
}

#[derive(Debug)]
struct Binding {
    path: u32,
    attribute: u32,
    class: i32,
}

#[derive(Debug)]
struct RawClip {
    seconds: f32,
    curves: Vec<Vec<Stretch>>,
    bindings: Vec<Binding>,
    events: Vec<AnimationEvent>,
}

impl Binding {
    fn moves(&self) -> Option<Moves> {
        match (self.class, self.attribute) {
            (TRANSFORM, 1) => Some(Moves::Position),
            (TRANSFORM, 3) => Some(Moves::Scale),
            (TRANSFORM, 4) => Some(Moves::Degrees),
            _ => None,
        }
    }

    fn curves(&self) -> usize {
        const ROTATION: u32 = 2;
        match (self.class, self.attribute) {
            (TRANSFORM, ROTATION) => 4,
            (TRANSFORM, _) => 3,
            _ => 1,
        }
    }
}

fn crc32(path: &str) -> u32 {
    !path.bytes().fold(u32::MAX, |sum, byte| {
        (0..8).fold(sum ^ u32::from(byte), |sum, _| if sum & 1 == 1 { sum >> 1 ^ 0xEDB8_8320 } else { sum >> 1 })
    })
}

fn skip_words(data: &mut Reader, count: usize) -> Result<()> {
    data.bytes(count * size_of::<u32>()).map(drop)
}

fn skip_list(data: &mut Reader, words_each: usize) -> Result<()> {
    let count = data.length()?;
    skip_words(data, count * words_each)
}

fn skip_flags(data: &mut Reader, count: usize) -> Result<()> {
    data.bytes(count)?;
    data.align();
    Ok(())
}

fn each(data: &mut Reader, skip: fn(&mut Reader) -> Result<()>) -> Result<usize> {
    let count = data.length()?;
    (0..count).try_for_each(|_| skip(data))?;
    Ok(count)
}

fn skip_layer(data: &mut Reader) -> Result<()> {
    skip_words(data, 5)?;
    skip_list(data, 2)?;
    skip_words(data, 3)?;
    skip_flags(data, 2)
}

fn skip_transition(data: &mut Reader) -> Result<()> {
    skip_list(data, 4)?;
    skip_words(data, 7)?;
    skip_flags(data, 2)?;
    skip_words(data, 1)?;
    skip_flags(data, 2)
}

fn skip_blend_node(data: &mut Reader) -> Result<()> {
    skip_words(data, 3)?;
    for words_each in [1, 1, 2, 1, 2, 1] {
        skip_list(data, words_each)?;
    }
    each(data, |data| skip_list(data, 1))?;
    skip_list(data, 1)?;
    skip_flags(data, 1)?;
    skip_words(data, 3)?;
    skip_flags(data, 1)
}

fn skip_state(data: &mut Reader) -> Result<()> {
    each(data, skip_transition)?;
    skip_list(data, 1)?;
    each(data, |data| each(data, skip_blend_node).map(drop))?;
    skip_words(data, 9)?;
    skip_flags(data, 4)
}

fn skip_selector(data: &mut Reader) -> Result<()> {
    each(data, |data| {
        skip_words(data, 1)?;
        skip_list(data, 4)
    })?;
    skip_words(data, 1)?;
    skip_flags(data, 1)
}

struct Controller {
    states: usize,
    clips: Vec<LocalPointer>,
}

impl Controller {
    fn read(at: &Pointer) -> Result<Self> {
        let mut data = at.read()?;
        data.string()?;
        skip_words(&mut data, 1)?;
        each(&mut data, skip_layer)?;
        let mut states = 0;
        for _machine in 0..data.length()? {
            states += each(&mut data, skip_state)?;
            each(&mut data, skip_transition)?;
            each(&mut data, skip_selector)?;
            skip_words(&mut data, 2)?;
        }
        for words_each in [3, 3, 4, 3, 1, 1] {
            skip_list(&mut data, words_each)?;
        }
        data.list(Reader::u8)?;
        data.list(|data| data.u32().and_then(|_| data.string()))?;
        let clips = data.list(Reader::pointer)?;
        for words_each in [4, 1, 3] {
            skip_list(&mut data, words_each)?;
        }
        skip_flags(&mut data, 1)?;
        data.finish()?;
        Ok(Self { states, clips })
    }
}

fn skip_pose(data: &mut Reader) -> Result<()> {
    const FLOATS_OF_THE_LOOK: usize = 7;
    const FLOATS_OF_A_GOAL: usize = FLOATS_OF_A_PLACE + 6;
    skip_words(data, FLOATS_OF_A_PLACE + FLOATS_OF_THE_LOOK)?;
    skip_list(data, FLOATS_OF_A_GOAL)?;
    for _hand in 0..2 {
        skip_words(data, FLOATS_OF_A_PLACE)?;
        skip_list(data, 1)?;
        skip_words(data, 4)?;
    }
    skip_list(data, 1)?;
    skip_list(data, 3)
}

fn streamed(data: &mut Reader) -> Result<Vec<Vec<Stretch>>> {
    let words = data.length()?;
    let mut keys = Reader::new(data.bytes(words * size_of::<u32>())?);
    let mut curves = vec![vec![]; data.length()?];
    while keys.remaining() > 0 {
        let from = keys.f32()?;
        for _ in 0..keys.length()? {
            let curve = keys.length()?;
            let cubic = keys.floats()?;
            let Some(curve) = curves.get_mut(curve) else { return fail("a clip has a key of no curve") };
            curve.push(Stretch { from, cubic });
        }
    }
    Ok(curves)
}

fn list_below(hierarchy: &Hierarchy, node: usize, path: &str, found: &mut HashMap<u32, usize>) {
    for child in &hierarchy.nodes[node].children {
        let name = &hierarchy.nodes[*child].object.name;
        let path = if path.is_empty() { name.clone() } else { format!("{path}/{name}") };
        found.insert(crc32(&path), *child);
        list_below(hierarchy, *child, &path, found);
    }
}

impl RawClip {
    fn read(at: &Pointer) -> Result<Self> {
        const LISTS_OF_OLD_CURVES: usize = 7;
        let mut data = at.read()?;
        data.string()?;
        skip_flags(&mut data, 3)?;
        for _ in 0..LISTS_OF_OLD_CURVES {
            if data.length()? > 0 {
                return fail("the clip keeps its curves the old way");
            }
        }
        skip_words(&mut data, 9)?;
        skip_pose(&mut data)?;
        skip_words(&mut data, 4 * FLOATS_OF_A_PLACE + 3)?;
        let mut curves = streamed(&mut data)?;
        let [_frames, sampled] = [data.i32()?, data.i32()?];
        skip_words(&mut data, 2)?;
        skip_list(&mut data, 1)?;
        if sampled != 0 {
            return fail("the clip has sampled curves");
        }
        curves.extend(
            data.list(Reader::f32)?
                .into_iter()
                .map(|value| vec![Stretch { from: f32::MIN, cubic: [0.0, 0.0, 0.0, value] }]),
        );
        skip_list(&mut data, 3)?;
        let [start, seconds] = data.floats()?;
        if start != 0.0 {
            return fail("the clip does not start at its beginning");
        }
        skip_words(&mut data, 4)?;
        skip_list(&mut data, 1)?;
        skip_list(&mut data, 2)?;
        skip_list(&mut data, 1)?;
        let [_mirror, loops] = [data.flag()?, data.flag()?];
        skip_flags(&mut data, 9)?;
        if !loops {
            return fail("the clip plays only once");
        }
        let bindings = data.list(|data| {
            let [path, attribute] = [data.u32()?, data.u32()?];
            data.pointer()?;
            let class = data.i32()?;
            skip_flags(data, 2)?;
            Ok(Binding { path, attribute, class })
        })?;
        data.list(Reader::pointer)?;
        let events = data.list(|data| {
            let (time, function) = (data.f32()?, data.string()?);
            data.string()?;
            data.pointer()?;
            skip_words(data, 3)?;
            Ok(AnimationEvent { time, function })
        })?;
        data.finish()?;
        Ok(Self { seconds, curves, bindings, events })
    }

    fn on(self, hierarchy: &Hierarchy, animator: usize) -> Clip {
        let mut below = HashMap::from([(crc32(""), animator)]);
        list_below(hierarchy, animator, "", &mut below);
        let mut curves = self.curves.into_iter();
        let mut tracks = Vec::new();
        for binding in &self.bindings {
            let own: Vec<_> = curves.by_ref().take(binding.curves()).collect();
            if let (Some(moves), Some(node), Ok(axes)) = (binding.moves(), below.get(&binding.path), own.try_into()) {
                tracks.push(Track { node: *node as NodeId, moves, axes });
            }
        }
        Clip { seconds: self.seconds, tracks }
    }
}

/// Only an animator with a single state plays its clip from the start and for ever. The others wait for what scripts ask.
pub fn animator(files: &GameFiles, hierarchy: &Hierarchy, at: &Pointer) -> Result<Vec<Part>> {
    let mut data = at.read()?;
    let owner = hierarchy.owner(files, at, data.pointer()?)?;
    data.script_bool()?;
    data.pointer()?;
    let Some(controller) = files.follow(at, data.pointer()?)? else { return Ok(vec![]) };
    let Controller { states, clips } = Controller::read(&controller)?;
    let clips = clips.into_iter().filter_map(|clip| files.follow(&controller, clip).transpose());
    let mut clips = clips.map(|clip| RawClip::read(&clip?)).collect::<Result<Vec<_>>>()?;
    let mut parts = Vec::new();
    let events: Vec<AnimationEvent> = clips.iter_mut().flat_map(|clip| std::mem::take(&mut clip.events)).collect();
    if !events.is_empty() {
        parts.push(Part::AnimationEvents { events });
    }
    if let (1, Some(clip), Some(owner)) = (states, clips.pop(), owner) {
        parts.push(Part::Clip(clip.on(hierarchy, owner)));
    }
    Ok(parts)
}

#[cfg(test)]
mod tests {
    use super::crc32;

    #[test]
    fn paths_have_the_usual_checksum() {
        assert_eq!([crc32(""), crc32("123456789")], [0, 0xCBF4_3926]);
    }
}
