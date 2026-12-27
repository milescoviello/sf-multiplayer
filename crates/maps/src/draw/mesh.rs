use crate::unity::{Reader, Result, fail};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub color: [u8; 4],
    pub uv: [f32; 2],
}

pub struct Mesh {
    pub name: String,
    pub vertices: Vec<Vertex>,
    pub parts: Vec<Vec<[u32; 3]>>,
}

struct SubMesh {
    first_index: usize,
    index_count: usize,
    topology: u32,
}

pub fn mesh(mut data: Reader) -> Result<Mesh> {
    let name = data.string()?;
    let sub_meshes = data.list(sub_mesh)?;
    for _ in 0..4 {
        if data.length()? != 0 {
            return fail(format!("mesh {name} has blend shapes"));
        }
    }
    data.list(Reader::floats::<16>)?;
    data.list(Reader::u32)?;
    data.u32()?;
    if data.u8()? != 0 {
        return fail(format!("mesh {name} is compressed"));
    }
    data.bytes(3)?;
    let indices = indices(&mut data)?;
    data.list(Reader::floats::<8>)?;
    let vertices = vertices(&mut data)?;
    let parts = sub_meshes.iter().map(|part| triangles(&name, part, &indices)).collect::<Result<_>>()?;
    Ok(Mesh { name, vertices, parts })
}

pub fn sprite_mesh(data: &mut Reader) -> Result<Mesh> {
    let sub_meshes = data.list(sub_mesh)?;
    let indices = indices(data)?;
    let vertices = vertices(data)?;
    let parts = sub_meshes.iter().map(|part| triangles("sprite", part, &indices)).collect::<Result<_>>()?;
    Ok(Mesh { name: String::new(), vertices, parts })
}

fn sub_mesh(data: &mut Reader) -> Result<SubMesh> {
    let [first_byte, index_count, topology] = [data.u32()?, data.u32()?, data.u32()?];
    data.u32()?;
    data.u32()?;
    data.floats::<6>()?;
    Ok(SubMesh { first_index: first_byte as usize / 2, index_count: index_count as usize, topology })
}

fn indices(data: &mut Reader) -> Result<Vec<u32>> {
    let length = data.length()?;
    let bytes = data.bytes(length)?;
    data.align();
    Ok(bytes.as_chunks().0.iter().map(|pair| u32::from(u16::from_le_bytes(*pair))).collect())
}

fn triangles(name: &str, part: &SubMesh, indices: &[u32]) -> Result<Vec<[u32; 3]>> {
    if part.topology != 0 {
        return fail(format!("mesh {name} is not made of triangles"));
    }
    match indices.get(part.first_index..part.first_index + part.index_count) {
        Some(corners) => Ok(corners.as_chunks().0.to_vec()),
        None => fail(format!("mesh {name}: bad indices")),
    }
}

#[derive(Clone, Copy)]
struct Channel {
    stream: usize,
    offset: usize,
    format: u8,
    dimension: usize,
}

impl Channel {
    fn size(self) -> Result<usize> {
        match self.format {
            0 => Ok(4 * self.dimension),
            1 => Ok(2 * self.dimension),
            2 | 3 => Ok(self.dimension),
            other => fail(format!("vertex format {other}")),
        }
    }

    fn floats<const N: usize>(self, vertex: &[u8]) -> Result<[f32; N]> {
        if self.dimension < N {
            return fail(format!("a vertex channel of {} numbers instead of {N}", self.dimension));
        }
        match self.format {
            0 => Reader::new(&vertex[self.offset..]).floats(),
            other => fail(format!("vertex format {other} where floats are expected")),
        }
    }
}

const STREAMS: usize = 4;

fn vertices(data: &mut Reader) -> Result<Vec<Vertex>> {
    data.u32()?;
    let count = data.u32()? as usize;
    let channels = data.list(|data| {
        let [stream, offset, format, dimension] = [data.u8()?, data.u8()?, data.u8()?, data.u8()?];
        Ok(Channel { stream: stream as usize, offset: offset as usize, format, dimension: dimension as usize })
    })?;
    let length = data.length()?;
    let bytes = data.bytes(length)?;
    data.align();
    let mut strides = [0; STREAMS];
    for channel in channels.iter().filter(|channel| channel.dimension > 0) {
        let Some(stride) = strides.get_mut(channel.stream) else { return fail("too many vertex streams") };
        *stride = channel.offset.checked_add(channel.size()?).map_or(*stride, |end| end.max(*stride));
    }
    let mut starts = [0; STREAMS];
    for stream in 1..STREAMS {
        starts[stream] = (starts[stream - 1] + strides[stream - 1] * count).next_multiple_of(16);
    }
    let present = |index: usize| channels.get(index).copied().filter(|channel| channel.dimension > 0);
    let vertex_of = |channel: Channel, index: usize| {
        let stride = strides[channel.stream];
        let start = starts[channel.stream] + stride * index;
        bytes.get(start..start + stride).map_or_else(|| fail("vertex data is too short"), Ok)
    };
    (0..count)
        .map(|index| {
            let mut vertex = Vertex { color: [255; 4], ..Vertex::default() };
            if let Some(channel) = present(0) {
                vertex.position = channel.floats(vertex_of(channel, index)?)?;
            }
            if let Some(channel) = present(1) {
                vertex.normal = channel.floats(vertex_of(channel, index)?)?;
            }
            if let Some(channel) = present(2) {
                vertex.color = Reader::new(&vertex_of(channel, index)?[channel.offset..]).u32()?.to_le_bytes();
            }
            if let Some(channel) = present(3) {
                vertex.uv = channel.floats(vertex_of(channel, index)?)?;
            }
            Ok(vertex)
        })
        .collect()
}
