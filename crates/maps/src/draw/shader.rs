use crate::unity::{Reader, Result};

const TARGETS: usize = 8;
const STAGES: usize = 5;

pub fn name(mut data: Reader) -> Result<String> {
    data.string()?;
    data.list(property)?;
    data.list(sub_shader)?;
    data.string()
}

fn property(data: &mut Reader) -> Result<()> {
    data.string()?;
    data.string()?;
    data.list(Reader::string)?;
    data.i32()?;
    data.u32()?;
    data.floats::<4>()?;
    data.string()?;
    data.i32()?;
    Ok(())
}

fn tags(data: &mut Reader) -> Result<()> {
    data.list(|data| Ok((data.string()?, data.string()?))).map(|_| ())
}

fn sub_shader(data: &mut Reader) -> Result<()> {
    data.list(pass)?;
    tags(data)?;
    data.i32().map(|_| ())
}

fn pass(data: &mut Reader) -> Result<()> {
    data.list(|data| Ok((data.string()?, data.i32()?)))?;
    data.i32()?;
    state(data)?;
    data.u32()?;
    for _ in 0..STAGES {
        data.list(program)?;
    }
    data.script_bool()?;
    for _ in 0..3 {
        data.string()?;
    }
    tags(data)
}

fn values(data: &mut Reader, count: usize) -> Result<()> {
    for _ in 0..count {
        data.f32()?;
        data.string()?;
    }
    Ok(())
}

fn state(data: &mut Reader) -> Result<()> {
    data.string()?;
    values(data, 7 * TARGETS)?;
    data.script_bool()?;
    let depth_and_culling = 3;
    let offset_and_coverage = 3;
    let stencil = 3 * 4 + 3;
    let fog = 3;
    values(data, depth_and_culling + offset_and_coverage + stencil + fog)?;
    values(data, 4)?;
    data.string()?;
    data.i32()?;
    data.i32()?;
    tags(data)?;
    data.i32()?;
    data.script_bool().map(|_| ())
}

fn numeric(data: &mut Reader) -> Result<()> {
    data.floats::<3>()?;
    data.u16()?;
    data.align();
    Ok(())
}

fn indexed(data: &mut Reader) -> Result<()> {
    data.floats::<2>().map(|_| ())
}

fn program(data: &mut Reader) -> Result<()> {
    data.u32()?;
    data.list(Reader::u16)?;
    data.u32()?;
    let keywords = data.length()?;
    data.bytes(2 * keywords)?;
    data.u16()?;
    data.align();
    data.list(numeric)?;
    data.list(numeric)?;
    data.list(|data| {
        data.floats::<3>()?;
        data.u8()?;
        data.align();
        Ok(())
    })?;
    data.list(indexed)?;
    data.list(|data| {
        data.i32()?;
        data.list(numeric)?;
        data.list(numeric)?;
        data.i32()
    })?;
    data.list(indexed)?;
    data.list(indexed).map(|_| ())
}
