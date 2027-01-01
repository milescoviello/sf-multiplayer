use std::collections::{BTreeSet, HashMap};

use serde::{Deserialize, Serialize};

use crate::extract::hierarchy::Hierarchy;
use crate::model::{CallAction, NodeId, Part};
use crate::unity::{GameFiles, LocalPointer, Pointer, Reader, Result, fail};

pub(crate) const ANIMATOR: i32 = 95;
const GAME_OBJECT: i32 = 1;
const TRANSFORM: i32 = 4;
const MONO_BEHAVIOUR: i32 = 114;
const SPRITE_RENDERER: i32 = 212;
const FLOATS_OF_A_PLACE: usize = 10;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnimationEvent {
    pub time: f32,
    pub action: CallAction,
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
pub struct Switch {
    pub node: NodeId,
    pub is_on: Vec<Stretch>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpriteSwap {
    pub node: NodeId,
    pub sprite: Vec<Stretch>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub seconds: f32,
    pub tracks: Vec<Track>,
    pub switches: Vec<Switch>,
    pub swaps: Vec<SpriteSwap>,
    pub events: Vec<AnimationEvent>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Transition {
    pub to: usize,
    pub needs_flag: Option<bool>,
    pub exit_time: Option<f32>,
    pub seconds: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnimatorState {
    pub clip: Clip,
    pub transitions: Vec<Transition>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Animator {
    pub states: Vec<AnimatorState>,
    pub starts_in: usize,
    pub flag: bool,
}

impl Animator {
    pub fn nodes_mut(&mut self) -> impl Iterator<Item = &mut NodeId> {
        self.states.iter_mut().flat_map(|AnimatorState { clip: Clip { tracks, switches, swaps, .. }, .. }| {
            let tracks = tracks.iter_mut().map(|track| &mut track.node);
            let switches = switches.iter_mut().map(|switch| &mut switch.node);
            tracks.chain(switches).chain(swaps.iter_mut().map(|swap| &mut swap.node))
        })
    }

    pub fn moved_nodes(&self) -> BTreeSet<NodeId> {
        self.states.iter().flat_map(|state| &state.clip.tracks).map(|track| track.node).collect()
    }

    pub fn switched_nodes(&self) -> BTreeSet<NodeId> {
        self.states.iter().flat_map(|state| &state.clip.switches).map(|switch| switch.node).collect()
    }

    pub fn nodes_with_other_sprites(&self) -> BTreeSet<NodeId> {
        self.states.iter().flat_map(|state| &state.clip.swaps).map(|swap| swap.node).collect()
    }
}

#[derive(Debug)]
struct Binding {
    path: u32,
    attribute: u32,
    class: i32,
}

struct RawClip {
    seconds: f32,
    curves: Vec<Vec<Stretch>>,
    bindings: Vec<Binding>,
    sprites: Vec<Option<Pointer>>,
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

    fn switches(&self) -> bool {
        (self.class, self.attribute) == (GAME_OBJECT, crc32("m_IsActive"))
    }

    fn swaps_a_sprite(&self) -> bool {
        (self.class, self.attribute) == (SPRITE_RENDERER, 0)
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

struct RawTransition {
    own: Transition,
    asks_for: Option<u32>,
}

fn transition(data: &mut Reader) -> Result<RawTransition> {
    const IF: u32 = 1;
    const IF_NOT: u32 = 2;
    let conditions = data.list(|data| {
        let [mode, parameter] = [data.u32()?, data.u32()?];
        skip_words(data, 2)?;
        Ok((mode, parameter))
    })?;
    let (needs_flag, asks_for) = match conditions[..] {
        [] => (None, None),
        [(IF, parameter)] => (Some(true), Some(parameter)),
        [(IF_NOT, parameter)] => (Some(false), Some(parameter)),
        _ => return fail("an animator asks for more than one flag"),
    };
    let to = data.length()?;
    skip_words(data, 3)?;
    let [seconds, offset, exit_time] = data.floats()?;
    let [has_an_exit, is_in_seconds] = [data.flag()?, data.flag()?];
    data.align();
    let interruption = data.u32()?;
    skip_flags(data, 2)?;
    if offset != 0.0 || !is_in_seconds || interruption != 0 {
        return fail("an animator changes its state in an unknown way");
    }
    Ok(RawTransition {
        own: Transition { to, needs_flag, exit_time: has_an_exit.then_some(exit_time), seconds },
        asks_for,
    })
}

fn clip_of_a_blend_node(data: &mut Reader) -> Result<usize> {
    skip_words(data, 3)?;
    for words_each in [1, 1, 2, 1, 2, 1] {
        skip_list(data, words_each)?;
    }
    each(data, |data| skip_list(data, 1))?;
    skip_list(data, 1)?;
    skip_flags(data, 1)?;
    let clip = data.length()?;
    skip_words(data, 2)?;
    skip_flags(data, 1)?;
    Ok(clip)
}

struct RawState {
    clip: usize,
    transitions: Vec<RawTransition>,
}

fn state(data: &mut Reader) -> Result<RawState> {
    let transitions = data.list(transition)?;
    skip_list(data, 1)?;
    let clips = data.list(|data| data.list(clip_of_a_blend_node))?.concat();
    skip_words(data, 7)?;
    let [speed, offset] = data.floats()?;
    skip_flags(data, 4)?;
    match clips[..] {
        [clip] if speed.to_bits() == 1.0_f32.to_bits() && offset == 0.0 => Ok(RawState { clip, transitions }),
        _ => fail("a state of an animator does not just play one clip"),
    }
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
    states: Vec<RawState>,
    starts_in: usize,
    flag: bool,
    clips: Vec<LocalPointer>,
}

impl Controller {
    fn read(at: &Pointer) -> Result<Self> {
        let mut data = at.read()?;
        data.string()?;
        skip_words(&mut data, 1)?;
        each(&mut data, skip_layer)?;
        let mut machines = data.list(|data| {
            let states = data.list(state)?;
            let from_any_state = data.list(transition)?;
            each(data, skip_selector)?;
            let starts_in = data.length()?;
            skip_words(data, 1)?;
            if from_any_state.is_empty() { Ok((states, starts_in)) } else { fail("an animator leaves any state") }
        })?;
        let parameters = data.list(|data| {
            let parameter = data.u32()?;
            skip_words(data, 2)?;
            Ok(parameter)
        })?;
        for words_each in [3, 4, 3, 1, 1] {
            skip_list(&mut data, words_each)?;
        }
        let flags = data.list(Reader::u8)?;
        data.list(|data| data.u32().and_then(|_| data.string()))?;
        let clips = data.list(Reader::pointer)?;
        for words_each in [4, 1, 3] {
            skip_list(&mut data, words_each)?;
        }
        skip_flags(&mut data, 1)?;
        data.finish()?;
        let (Some((states, starts_in)), []) = (machines.pop(), &machines[..]) else {
            return fail("an animator has more than one layer");
        };
        let mut asked_for = states.iter().flat_map(|state| &state.transitions).filter_map(|to| to.asks_for);
        if parameters.len() != flags.len() || flags.len() > 1 || !asked_for.all(|flag| parameters.contains(&flag)) {
            return fail("an animator has more than one flag");
        }
        Ok(Self { states, starts_in, flag: flags.first().is_some_and(|flag| *flag != 0), clips })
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
    fn read(files: &GameFiles, at: &Pointer) -> Result<Self> {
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
        let sprites = data.list(Reader::pointer)?;
        let events = data.list(|data| {
            let (time, function) = (data.f32()?, data.string()?);
            data.string()?;
            data.pointer()?;
            skip_words(data, 3)?;
            match function.as_str() {
                "Shake" => Ok(AnimationEvent { time, action: CallAction::Shake { which: None } }),
                _ => fail(format!("an animation clip calls {function}")),
            }
        })?;
        data.finish()?;
        let sprites = sprites.into_iter().map(|sprite| files.follow(at, sprite)).collect::<Result<_>>()?;
        Ok(Self { seconds, curves, bindings, sprites, events })
    }

    fn on(&self, hierarchy: &Hierarchy, animator: usize, first_sprite: usize) -> Result<Clip> {
        const SECONDS_WITHOUT_KEYS: f32 = 1.0;
        let mut below = HashMap::from([(crc32(""), animator)]);
        list_below(hierarchy, animator, "", &mut below);
        let mut curves = self.curves.iter().cloned();
        let (mut tracks, mut switches, mut swaps) = (Vec::new(), Vec::new(), Vec::new());
        for binding in &self.bindings {
            let mut own: Vec<_> = curves.by_ref().take(binding.curves()).collect();
            let Some(node) = below.get(&binding.path).map(|node| *node as NodeId) else { continue };
            if binding.switches() {
                switches.extend(own.pop().map(|is_on| Switch { node, is_on }));
            } else if binding.swaps_a_sprite() {
                let mut sprite = own.pop().unwrap_or_default();
                for stretch in &mut sprite {
                    stretch.cubic[3] += first_sprite as f32;
                }
                swaps.push(SpriteSwap { node, sprite });
            } else if let (Some(moves), Ok(axes)) = (binding.moves(), own.try_into()) {
                tracks.push(Track { node, moves, axes });
            // The clocks of bombs fill up by clips, and the client draws them as boards that fill by themselves.
            } else if binding.class != MONO_BEHAVIOUR {
                return fail(format!("a clip moves {} of a component of class {}", binding.attribute, binding.class));
            }
        }
        let seconds = if self.seconds == 0.0 { SECONDS_WITHOUT_KEYS } else { self.seconds };
        Ok(Clip { seconds, tracks, switches, swaps, events: self.events.clone() })
    }
}

pub struct Read {
    pub parts: Vec<Part>,
    pub sprites: Vec<Option<Pointer>>,
}

pub fn animator(files: &GameFiles, hierarchy: &Hierarchy, at: &Pointer) -> Result<Read> {
    let mut data = at.read()?;
    let owner = hierarchy.owner(files, at, data.pointer()?)?;
    data.script_bool()?;
    data.pointer()?;
    let (mut parts, mut sprites) = (Vec::new(), Vec::new());
    let Some(controller) = files.follow(at, data.pointer()?)? else { return Ok(Read { parts, sprites }) };
    let Controller { states, starts_in, flag, clips } = Controller::read(&controller)?;
    let clips = clips.into_iter().filter_map(|clip| files.follow(&controller, clip).transpose());
    let clips = clips.map(|clip| RawClip::read(files, &clip?)).collect::<Result<Vec<_>>>()?;
    if let Some(owner) = owner {
        let state = |RawState { clip, transitions }: RawState| {
            let Some(clip) = clips.get(clip) else { return fail("a state of an animator has no clip") };
            let transitions = transitions.into_iter().map(|transition| transition.own).collect();
            let first_sprite = sprites.len();
            sprites.extend(clip.sprites.iter().cloned());
            Ok(AnimatorState { clip: clip.on(hierarchy, owner, first_sprite)?, transitions })
        };
        let states = states.into_iter().map(state).collect::<Result<_>>()?;
        parts.push(Part::Animator(Animator { states, starts_in, flag }));
    }
    Ok(Read { parts, sprites })
}

#[cfg(test)]
mod tests {
    use super::crc32;

    #[test]
    fn paths_have_the_usual_checksum() {
        assert_eq!([crc32(""), crc32("123456789")], [0, 0xCBF4_3926]);
    }
}
