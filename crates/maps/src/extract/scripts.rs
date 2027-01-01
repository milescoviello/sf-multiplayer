use crate::model::{AcceptedCollisions, AnimationType, Curve, Direction, Key, StateCurve};
use crate::unity::{LocalPointer, Reader, Result, fail};

pub struct EventCall {
    pub target: LocalPointer,
    pub method: String,
    pub object: LocalPointer,
    pub flag: bool,
}

pub fn open(mut data: Reader<'_>) -> Result<(bool, Reader<'_>)> {
    data.pointer()?;
    let enabled = data.script_bool()?;
    data.pointer()?;
    data.string()?;
    Ok((enabled, data))
}

pub fn curve(data: &mut Reader) -> Result<Curve> {
    let keys = data.list(|data| {
        let [time, value, slope_in, slope_out] = data.floats()?;
        Ok(Key { time, value, slope_in, slope_out })
    })?;
    for _ in 0..3 {
        data.i32()?;
    }
    Ok(Curve { keys })
}

pub fn event(data: &mut Reader) -> Result<Vec<EventCall>> {
    const CALL_OFF: i32 = 0;
    let calls = data.list(|data| {
        let target = data.pointer()?;
        let method = data.string()?;
        data.i32()?;
        let object = data.pointer()?;
        data.string()?;
        data.i32()?;
        data.f32()?;
        data.string()?;
        let flag = data.script_bool()?;
        Ok((data.i32()?, EventCall { target, method, object, flag }))
    })?;
    data.string()?;
    Ok(calls.into_iter().filter(|(state, _)| *state != CALL_OFF).map(|(_, call)| call).collect())
}

pub fn axes(data: &mut Reader) -> Result<[bool; 3]> {
    Ok([data.script_bool()?, data.script_bool()?, data.script_bool()?])
}

pub fn accepts(value: i32) -> Result<AcceptedCollisions> {
    Ok(match value {
        0 => AcceptedCollisions::Any,
        1 => AcceptedCollisions::Player,
        2 => AcceptedCollisions::NonPlayer,
        other => return fail(format!("collision filter {other}")),
    })
}

pub fn direction(value: i32) -> Result<Direction> {
    Ok(match value {
        0 => Direction::Right,
        1 => Direction::Up,
        2 => Direction::Forward,
        other => return fail(format!("direction {other}")),
    })
}

pub fn animated(value: i32, first: AnimationType, second: AnimationType) -> Result<AnimationType> {
    match value {
        0 => Ok(first),
        1 => Ok(second),
        other => fail(format!("animation type {other}")),
    }
}

pub fn state_curve(data: &mut Reader) -> Result<StateCurve> {
    let curve = curve(data)?;
    let [duration, multiplier] = data.floats()?;
    Ok(StateCurve { curve, duration, multiplier })
}
