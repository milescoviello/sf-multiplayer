use crate::unity::{GameFiles, Pointer, Reader, Result, fail};

type Geometry = (Vec<[f32; 3]>, Vec<[u32; 3]>);

const POSITION_CHANNEL: usize = 0;
const FLOAT_FORMAT: u8 = 0;

struct Channel {
    offset: usize,
    format: u8,
}

/// Unity keeps the bounds of each part of a mesh, and the bounds of a renderer start from them.
pub fn bounds(mesh: &Pointer) -> Result<[[f32; 3]; 2]> {
    let mut data = mesh.read()?;
    data.string()?;
    let bounds = data.list(|data| {
        data.floats::<5>()?;
        data.floats::<6>()
    })?;
    if let [[x, y, z, half @ ..]] = bounds[..] {
        return Ok([[x, y, z], half]);
    }
    let ends = |axis: usize, sign: f32| bounds.iter().map(move |own| own[axis] + sign * own[axis + 3]);
    let sides = std::array::from_fn::<_, 3, _>(|axis| {
        (ends(axis, -1.0).fold(f32::MAX, f32::min), ends(axis, 1.0).fold(f32::MIN, f32::max))
    });
    Ok([sides.map(|(low, high)| f32::midpoint(low, high)), sides.map(|(low, high)| (high - low) * 0.5)])
}

pub fn bounds_of_the_filter(files: &GameFiles, filter: &Pointer) -> Result<[[f32; 3]; 2]> {
    let mut data = filter.read()?;
    data.pointer()?;
    files.follow(filter, data.pointer()?)?.map_or(Ok([[0.0; 3]; 2]), |mesh| bounds(&mesh))
}

pub fn geometry(mesh: &Pointer) -> Result<Geometry> {
    let mut data = mesh.read()?;
    let name = data.string()?;
    let sub_meshes = data.list(|data| {
        let [first_byte, index_count, topology] = [data.u32()?, data.u32()?, data.u32()?];
        data.u32()?;
        data.u32()?;
        data.floats::<6>()?;
        Ok((first_byte as usize / 2, index_count as usize, topology))
    })?;
    skip_shapes(&mut data)?;
    data.list(Reader::floats::<16>)?;
    data.list(Reader::u32)?;
    data.u32()?;
    let compression = data.u8()?;
    if compression != 0 {
        return fail(format!("mesh {name} is compressed"));
    }
    data.bytes(3)?;
    data.align();
    let indices: Vec<u32> = {
        let length = data.length()?;
        let bytes = data.bytes(length)?;
        data.align();
        bytes.as_chunks().0.iter().map(|pair| u32::from(u16::from_le_bytes(*pair))).collect()
    };
    data.list(Reader::floats::<8>)?;
    data.i32()?;
    let vertex_count = data.u32()? as usize;
    let channels = data.list(|data| {
        let _stream = data.u8()?;
        let (offset, format) = (data.u8()? as usize, data.u8()?);
        data.u8()?;
        Ok(Channel { offset, format })
    })?;
    let length = data.length()?;
    let vertex_bytes = data.bytes(length)?;
    let vertices = positions(vertex_bytes, vertex_count, &channels, &name)?;
    let mut triangles = Vec::new();
    for (first, count, topology) in sub_meshes {
        if topology != 0 {
            return fail(format!("mesh {name} is not made of triangles"));
        }
        let Some(corners) = indices.get(first..first + count) else { return fail(format!("mesh {name}: bad indices")) };
        triangles.extend_from_slice(corners.as_chunks().0);
    }
    Ok((vertices, triangles))
}

fn skip_shapes(data: &mut Reader) -> Result<()> {
    if data.length()? + data.length()? + data.length()? + data.length()? == 0 {
        Ok(())
    } else {
        fail("mesh with blend shapes")
    }
}

fn positions(bytes: &[u8], count: usize, channels: &[Channel], name: &str) -> Result<Vec<[f32; 3]>> {
    let position = &channels[POSITION_CHANNEL];
    if position.format != FLOAT_FORMAT || count == 0 || !bytes.len().is_multiple_of(count) {
        return fail(format!("mesh {name}: unknown vertex layout"));
    }
    bytes.chunks_exact(bytes.len() / count).map(|vertex| Reader::new(&vertex[position.offset..]).floats()).collect()
}
