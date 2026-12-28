use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::curve::evaluate;
use crate::model::{Curve, Key};
use crate::unity::{GameFiles, LocalPointer, Pointer, Result, fail};

const MAX_EVENTS: i32 = 64;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnimationEvent {
    pub time: f32,
    pub function: String,
}

fn i32_at(bytes: &[u8], at: usize) -> Option<i32> {
    let raw: [u8; 4] = bytes.get(at..at + 4)?.try_into().ok()?;
    Some(i32::from_le_bytes(raw))
}

fn f32_at(bytes: &[u8], at: usize) -> Option<f32> {
    let raw: [u8; 4] = bytes.get(at..at + 4)?.try_into().ok()?;
    Some(f32::from_le_bytes(raw))
}

fn i64_at(bytes: &[u8], at: usize) -> Option<i64> {
    let raw: [u8; 8] = bytes.get(at..at + 8)?.try_into().ok()?;
    Some(i64::from_le_bytes(raw))
}

fn string_at(bytes: &[u8], at: usize) -> Option<(String, usize)> {
    let length = i32_at(bytes, at)?;
    if length < 0 {
        return None;
    }
    let start = at + 4;
    let end = start.checked_add(length as usize)?;
    let text = std::str::from_utf8(bytes.get(start..end)?).ok()?.to_owned();
    Some((text, (end + 3) & !3))
}

fn event_at(bytes: &[u8], at: usize) -> Option<(AnimationEvent, usize)> {
    let time = f32_at(bytes, at)?;
    if !time.is_finite() || time < 0.0 {
        return None;
    }
    let (function, mut pos) = string_at(bytes, at + 4)?;
    if function.is_empty() || !function.bytes().all(|byte| byte.is_ascii_graphic() || byte == b' ') {
        return None;
    }
    let (_, after_data) = string_at(bytes, pos)?;
    pos = after_data.checked_add(12 + 4 + 4 + 4)?;
    if pos > bytes.len() {
        return None;
    }
    Some((AnimationEvent { time, function }, pos))
}

fn events_at(bytes: &[u8], at: usize) -> Option<Vec<AnimationEvent>> {
    let count = i32_at(bytes, at)?;
    if !(1..=MAX_EVENTS).contains(&count) {
        return None;
    }
    let mut pos = at + 4;
    let mut events = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let (event, next) = event_at(bytes, pos)?;
        events.push(event);
        pos = next;
    }
    if pos <= bytes.len() && bytes[pos..].iter().all(|byte| *byte == 0) { Some(events) } else { None }
}

pub fn events(bytes: &[u8]) -> Vec<AnimationEvent> {
    for at in (0..bytes.len()).step_by(4).rev() {
        if let Some(events) = events_at(bytes, at) {
            return events;
        }
    }
    Vec::new()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WrapMode {
    Once,
    Loop,
    PingPong,
    Clamp,
    ClampForever,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AnimationCurveData {
    pub curve: Curve,
    pub pre_wrap: WrapMode,
    pub post_wrap: WrapMode,
}

pub fn evaluate_curve(curve: &Curve, time: f32, pre: WrapMode, post: WrapMode) -> f32 {
    let (Some(first), Some(last)) = (curve.keys.first(), curve.keys.last()) else { return 0.0 };
    let (start, end) = (first.time, last.time);
    let length = end - start;
    if time < start {
        return match pre {
            WrapMode::Loop => evaluate_curve(curve, wrap_loop(time, start, length), pre, post),
            WrapMode::PingPong => evaluate_curve(curve, wrap_ping_pong(time, start, length), pre, post),
            _ => evaluate(curve, start),
        };
    }
    if time > end {
        return match post {
            WrapMode::Loop => evaluate_curve(curve, wrap_loop(time, start, length), pre, post),
            WrapMode::PingPong => evaluate_curve(curve, wrap_ping_pong(time, start, length), pre, post),
            _ => evaluate(curve, end),
        };
    }
    evaluate(curve, time)
}

fn wrap_loop(time: f32, start: f32, length: f32) -> f32 {
    if length <= 0.0 {
        return start;
    }
    let wrapped = start + (time - start).rem_euclid(length);
    if wrapped >= start + length { start } else { wrapped }
}

fn wrap_ping_pong(time: f32, start: f32, length: f32) -> f32 {
    if length <= 0.0 {
        return start;
    }
    let period = 2.0 * length;
    let mut time = (time - start).rem_euclid(period);
    if time > length {
        time = period - time;
    }
    start + time
}

#[derive(Clone, Debug)]
struct StreamedKey {
    index: i32,
    coeff: [f32; 4],
    value: f32,
    out_slope: f32,
    in_slope: f32,
}

#[derive(Clone, Debug)]
struct StreamedFrame {
    time: f32,
    keys: Vec<StreamedKey>,
}

fn parse_frames(bytes: &[u8]) -> Option<Vec<StreamedFrame>> {
    let mut frames = Vec::new();
    let mut pos = 0;
    while pos < bytes.len() {
        let time = f32_at(bytes, pos)?;
        let count = i32_at(bytes, pos + 4)?;
        if !(0..=64).contains(&count) {
            return None;
        }
        pos += 8;
        let mut keys = Vec::with_capacity(count as usize);
        for _ in 0..count {
            let index = i32_at(bytes, pos)?;
            let mut coeff = [0.0; 4];
            for part in &mut coeff {
                *part = f32_at(bytes, pos + 4)?;
                pos += 4;
            }
            pos += 4;
            keys.push(StreamedKey { index, coeff, value: coeff[3], out_slope: coeff[2], in_slope: 0.0 });
        }
        frames.push(StreamedFrame { time, keys });
    }
    if pos == bytes.len() && !frames.is_empty() { Some(frames) } else { None }
}

fn next_in_slope(previous: &StreamedKey, current: &StreamedKey, dx: f32) -> f32 {
    if previous.coeff[0] == 0.0 && previous.coeff[1] == 0.0 && previous.coeff[2] == 0.0 {
        return f32::INFINITY;
    }
    let dx = dx.max(0.0001);
    let dy = current.value - previous.value;
    let length = 1.0 / (dx * dx);
    let d1 = previous.out_slope * dx;
    let d2 = dy + dy + dy - d1 - d1 - previous.coeff[1] / length;
    d2 / dx
}

fn frames_to_curves(frames: &mut [StreamedFrame]) -> Vec<Curve> {
    for frame_index in 2..frames.len().saturating_sub(1) {
        let (previous, current) = frames.split_at_mut(frame_index);
        let time = current[0].time;
        for key in &mut current[0].keys {
            let mut found = None;
            for previous_frame in previous.iter().rev() {
                if let Some(previous_key) = previous_frame.keys.iter().find(|candidate| candidate.index == key.index) {
                    found = Some((previous_frame.time, previous_key));
                    break;
                }
            }
            if let Some((previous_time, previous_key)) = found {
                let slope = next_in_slope(previous_key, key, time - previous_time);
                key.in_slope = slope;
            }
        }
    }
    let mut curves: HashMap<i32, Vec<Key>> = HashMap::new();
    for frame in frames.iter() {
        for key in &frame.keys {
            curves.entry(key.index).or_default().push(Key {
                time: frame.time,
                value: key.value,
                slope_in: key.in_slope,
                slope_out: key.out_slope,
            });
        }
    }
    curves.into_values().map(|keys| Curve { keys }).collect()
}

pub fn streamed_curves(bytes: &[u8]) -> Result<Vec<Curve>> {
    for at in (0..bytes.len()).step_by(4) {
        let Some(length) = i32_at(bytes, at) else { continue };
        if length <= 0 || length > 4096 {
            continue;
        }
        let start = at + 4;
        let Some(end) = start.checked_add(length as usize * 4) else { continue };
        if end > bytes.len() {
            continue;
        }
        let Some(mut frames) = parse_frames(&bytes[start..end]) else { continue };
        let indices: std::collections::HashSet<i32> =
            frames.iter().flat_map(|frame| &frame.keys).map(|key| key.index).collect();
        if indices.is_empty() || i32_at(bytes, end) != Some(indices.len() as i32) {
            continue;
        }
        return Ok(frames_to_curves(&mut frames));
    }
    Ok(Vec::new())
}

pub fn clip_events(files: &GameFiles, name: &str) -> Result<Vec<AnimationEvent>> {
    let file = files.file("sharedassets0.assets")?;
    for path in &file.order {
        if file.class(*path) != Some(74) {
            continue;
        }
        let Ok(mut reader) = file.object(*path) else { continue };
        let Ok(clip) = reader.string() else { continue };
        if clip == name {
            let bytes = reader.bytes(reader.remaining())?;
            return Ok(events(bytes));
        }
    }
    fail(format!("no animation clip named {name}"))
}

pub fn animator_events(files: &GameFiles, animator: &Pointer) -> Result<Vec<AnimationEvent>> {
    let mut reader = animator.read()?;
    let bytes = reader.bytes(reader.remaining())?;
    if bytes.len() < 40 {
        return fail("animator component is too short");
    }
    let controller_file = i32::from_le_bytes(bytes[28..32].try_into().expect("file"));
    let controller_path = i64::from_le_bytes(bytes[32..40].try_into().expect("path"));
    let Some(controller) = files.follow(animator, LocalPointer { file: controller_file, path: controller_path })?
    else {
        return Ok(Vec::new());
    };
    let mut reader = controller.read()?;
    let controller_bytes = reader.bytes(reader.remaining())?;
    let mut found = Vec::new();
    for at in (0..controller_bytes.len()).step_by(4) {
        let (Some(file), Some(path)) = (i32_at(controller_bytes, at), i64_at(controller_bytes, at + 4)) else {
            continue;
        };
        let Ok(Some(target)) = files.follow(&controller, LocalPointer { file, path }) else { continue };
        if target.class() != Some(74) {
            continue;
        }
        let Ok(mut clip) = target.read() else { continue };
        let Ok(_name) = clip.string() else { continue };
        let clip_bytes = clip.bytes(clip.remaining())?;
        for event in events(clip_bytes) {
            if !found.contains(&event) {
                found.push(event);
            }
        }
    }
    Ok(found)
}

pub fn animator_curves(files: &GameFiles, animator: &Pointer) -> Result<Vec<AnimationCurveData>> {
    let mut reader = animator.read()?;
    let bytes = reader.bytes(reader.remaining())?;
    if bytes.len() < 40 {
        return fail("animator component is too short");
    }
    let controller_file = i32::from_le_bytes(bytes[28..32].try_into().expect("file"));
    let controller_path = i64::from_le_bytes(bytes[32..40].try_into().expect("path"));
    let Some(controller) = files.follow(animator, LocalPointer { file: controller_file, path: controller_path })?
    else {
        return Ok(Vec::new());
    };
    let mut reader = controller.read()?;
    let controller_bytes = reader.bytes(reader.remaining())?;
    let mut found = Vec::new();
    for at in (0..controller_bytes.len()).step_by(4) {
        let (Some(file), Some(path)) = (i32_at(controller_bytes, at), i64_at(controller_bytes, at + 4)) else {
            continue;
        };
        let Ok(Some(target)) = files.follow(&controller, LocalPointer { file, path }) else { continue };
        if target.class() != Some(74) {
            continue;
        }
        let Ok(mut clip) = target.read() else { continue };
        let Ok(_name) = clip.string() else { continue };
        let clip_bytes = clip.bytes(clip.remaining())?;
        for curve in streamed_curves(clip_bytes)? {
            found.push(AnimationCurveData { curve, pre_wrap: WrapMode::Loop, post_wrap: WrapMode::Loop });
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{WrapMode, clip_events, evaluate_curve, events, streamed_curves};
    use crate::model::{Curve, Key};
    use crate::unity::GameFiles;

    const SWORD: &[u8] = include_bytes!("../tests/fixtures/sword-clip.bin");

    #[test]
    fn the_sword_event_reads_back() {
        assert_eq!(events(SWORD), vec![super::AnimationEvent { time: 0.4, function: "Shake".into() }]);
    }

    #[test]
    fn no_events_means_no_events() {
        assert_eq!(events(&[0; 64]), Vec::new());
    }

    #[test]
    fn the_clip_is_found_in_the_installed_game() {
        let Ok(data) = std::env::var("SF_GAME_DATA") else { return };
        let files = GameFiles::open(Path::new(&data)).expect("game files");
        let found = clip_events(&files, "SwordStrike").expect("the clip is there");
        assert_eq!(found, vec![super::AnimationEvent { time: 0.4, function: "Shake".into() }]);
    }

    #[test]
    fn sticky_sword_events_are_extracted() {
        let Ok(data) = std::env::var("SF_GAME_DATA") else { return };
        let files = GameFiles::open(Path::new(&data)).expect("game files");
        let file = files.file("sharedassets0.assets").expect("shared assets");
        let mut found = false;
        for path in &file.order {
            if file.class(*path) != Some(1) {
                continue;
            }
            let Ok(mut reader) = file.object(*path) else { continue };
            let bytes = reader.bytes(reader.remaining()).expect("bytes");
            if !bytes.windows(b"StickySword".len()).any(|window| window == b"StickySword") {
                continue;
            }
            let pointer =
                crate::unity::Pointer { file: file.clone(), file_name: "sharedassets0.assets".into(), path: *path };
            let hierarchy = crate::extract::hierarchy::Hierarchy::prefab(&files, &pointer).expect("prefab");
            for node in &hierarchy.nodes {
                for component in &node.components {
                    if component.class == 95 {
                        let events = super::animator_events(&files, &component.at).expect("animator events");
                        assert_eq!(events, vec![super::AnimationEvent { time: 0.4, function: "Shake".into() }]);
                        found = true;
                    }
                }
            }
        }
        assert!(found, "no sticky sword animator found");
    }

    #[test]
    fn sword_events_are_in_the_tree() {
        let Ok(data) = std::env::var("SF_GAME_DATA") else { return };
        let files = GameFiles::open(Path::new(&data)).expect("game files");
        let file = files.file("sharedassets0.assets").expect("shared assets");
        let mut found = false;
        for path in &file.order {
            if file.class(*path) != Some(1) {
                continue;
            }
            let Ok(mut reader) = file.object(*path) else { continue };
            let bytes = reader.bytes(reader.remaining()).expect("bytes");
            if !bytes.windows(b"StickySword".len()).any(|window| window == b"StickySword") {
                continue;
            }
            let pointer =
                crate::unity::Pointer { file: file.clone(), file_name: "sharedassets0.assets".into(), path: *path };
            let hierarchy = crate::extract::hierarchy::Hierarchy::prefab(&files, &pointer).expect("prefab");
            let spawnables = std::collections::HashMap::new();
            let mut reader = crate::extract::TreeReader::new(&files, &spawnables);
            reader.keep_all = true;
            let tree = reader.tree("sword", &hierarchy).expect("tree");
            let expected = super::AnimationEvent { time: 0.4, function: "Shake".into() };
            assert!(tree.nodes.iter().flat_map(|node| &node.parts).any(|part| {
                matches!(part, crate::model::Part::AnimationEvents { events } if events == &vec![expected.clone()])
            }));
            found = true;
        }
        assert!(found, "no sticky sword prefab found");
    }

    #[test]
    fn curve_evaluation_matches_unity_wrap_modes() {
        let curve = Curve {
            keys: vec![
                Key { time: 0.0, value: 0.0, slope_in: 0.0, slope_out: 1.0 },
                Key { time: 1.0, value: 1.0, slope_in: 1.0, slope_out: 1.0 },
                Key { time: 2.0, value: 0.0, slope_in: 0.0, slope_out: 0.0 },
            ],
        };
        let cases = [
            (WrapMode::Once, -1.0, 0.0),
            (WrapMode::Once, 0.25, 0.25),
            (WrapMode::Once, 1.5, 0.625),
            (WrapMode::Once, 2.5, 0.0),
            (WrapMode::Once, 4.0, 0.0),
            (WrapMode::Loop, -1.0, 1.0),
            (WrapMode::Loop, 2.5, 0.5),
            (WrapMode::Loop, 3.0, 1.0),
            (WrapMode::Loop, 4.0, 0.0),
            (WrapMode::PingPong, -1.0, 1.0),
            (WrapMode::PingPong, 2.5, 0.625),
            (WrapMode::PingPong, 3.0, 1.0),
            (WrapMode::PingPong, 4.0, 0.0),
            (WrapMode::Clamp, -1.0, 0.0),
            (WrapMode::Clamp, 2.5, 0.0),
            (WrapMode::ClampForever, 4.0, 0.0),
        ];
        for (wrap, time, expected) in cases {
            let actual = evaluate_curve(&curve, time, wrap, wrap);
            assert!((actual - expected).abs() < 1e-5, "{wrap:?} at {time}: {actual} != {expected}");
        }
    }

    #[test]
    fn streamed_curves_match_sampled_transforms() {
        let curves = streamed_curves(SWORD).expect("streamed curves");
        let position = curves
            .iter()
            .find(|curve| curve.keys.first().is_some_and(|key| (key.value + 24.8254).abs() < 0.001))
            .expect("position curve");
        assert!((crate::curve::evaluate(position, 0.4) - 1.4051).abs() < 0.01);
        assert!((crate::curve::evaluate(position, 0.5) + 0.206_919).abs() < 0.01);
        let scale = curves
            .iter()
            .find(|curve| curve.keys.iter().any(|key| (key.value - 6.49).abs() < 0.01))
            .expect("scale curve");
        assert!((crate::curve::evaluate(scale, 0.4) - 10.1819).abs() < 0.05);
    }

    #[test]
    fn sword_curves_are_in_the_tree() {
        let Ok(data) = std::env::var("SF_GAME_DATA") else { return };
        let files = GameFiles::open(Path::new(&data)).expect("game files");
        let file = files.file("sharedassets0.assets").expect("shared assets");
        let mut found = false;
        for path in &file.order {
            if file.class(*path) != Some(1) {
                continue;
            }
            let Ok(mut reader) = file.object(*path) else { continue };
            let bytes = reader.bytes(reader.remaining()).expect("bytes");
            if !bytes.windows(b"StickySword".len()).any(|window| window == b"StickySword") {
                continue;
            }
            let pointer =
                crate::unity::Pointer { file: file.clone(), file_name: "sharedassets0.assets".into(), path: *path };
            let hierarchy = crate::extract::hierarchy::Hierarchy::prefab(&files, &pointer).expect("prefab");
            let spawnables = std::collections::HashMap::new();
            let mut reader = crate::extract::TreeReader::new(&files, &spawnables);
            reader.keep_all = true;
            let tree = reader.tree("sword", &hierarchy).expect("tree");
            for part in tree.nodes.iter().flat_map(|node| &node.parts) {
                if let crate::model::Part::AnimationCurves { curves } = part {
                    for data in curves {
                        let value = evaluate_curve(&data.curve, 0.4, data.pre_wrap, data.post_wrap);
                        if (value - 1.4051).abs() < 0.01 {
                            found = true;
                        }
                    }
                }
            }
        }
        assert!(found, "no sword curve found in the tree");
    }

    #[test]
    fn boss_timer_is_in_the_tree() {
        let Ok(data) = std::env::var("SF_GAME_DATA") else { return };
        let files = GameFiles::open(Path::new(&data)).expect("game files");
        let file = files.file("sharedassets0.assets").expect("shared assets");
        let mut found = false;
        for path in &file.order {
            if file.class(*path) != Some(114) {
                continue;
            }
            let pointer =
                crate::unity::Pointer { file: file.clone(), file_name: "sharedassets0.assets".into(), path: *path };
            if files.script_name(&pointer).as_deref() != Some("BossTimer") {
                continue;
            }
            let mut reader = pointer.read().expect("boss timer");
            let object = reader.pointer().expect("game object");
            let Some(object) = files.follow(&pointer, object).expect("follow game object") else { continue };
            let hierarchy = crate::extract::hierarchy::Hierarchy::prefab(&files, &object).expect("prefab");
            let spawnables = std::collections::HashMap::new();
            let mut reader = crate::extract::TreeReader::new(&files, &spawnables);
            reader.keep_all = true;
            let tree = reader.tree("boss", &hierarchy).expect("tree");
            assert!(tree.nodes.iter().flat_map(|node| &node.parts).any(|part| {
                matches!(part, crate::model::Part::BossTimer { phase_ring: Some(_), text: Some(_), count: Some(_), .. })
            }));
            found = true;
        }
        assert!(found, "no boss timer prefab found");
    }

    #[test]
    fn an_unknown_clip_fails_clearly() {
        let Ok(data) = std::env::var("SF_GAME_DATA") else { return };
        let files = GameFiles::open(Path::new(&data)).expect("game files");
        let error = clip_events(&files, "NoSuchClip").expect_err("unknown clip fails");
        assert!(error.to_string().contains("NoSuchClip"), "{error}");
    }
}
