use std::ops::Range;

use bytemuck::Pod;

use super::{Gpu, Surfaces};

const CHUNK_BYTES: usize = 1 << 20;
const ALIGNMENT: usize = 16;

struct Chunk {
    buffer: wgpu::Buffer,
    size: usize,
    bytes: Vec<u8>,
}

#[derive(Default)]
pub struct Uploads {
    chunks: Vec<Chunk>,
    current: usize,
    changes: Vec<(wgpu::Buffer, Vec<u8>)>,
}

pub struct Recording {
    pub encoder: wgpu::CommandEncoder,
    pub uploads: Uploads,
}

#[derive(Clone)]
pub struct Uploaded {
    buffer: wgpu::Buffer,
    range: Range<u64>,
}

pub struct Drawing<'a> {
    pub gpu: &'a Gpu,
    pub surfaces: &'a Surfaces,
    pub uploads: &'a mut Uploads,
    pub pass: wgpu::RenderPass<'a>,
}

impl From<wgpu::Buffer> for Uploaded {
    fn from(buffer: wgpu::Buffer) -> Self {
        Self { range: 0..buffer.size(), buffer }
    }
}

impl Uploaded {
    pub fn slice(&self) -> wgpu::BufferSlice<'_> {
        self.buffer.slice(self.range.clone())
    }
}

impl Chunk {
    fn new(gpu: &Gpu, size: usize) -> Self {
        let usage = wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST;
        let look = wgpu::BufferDescriptor { label: None, size: size as u64, usage, mapped_at_creation: false };
        Self { buffer: gpu.device.create_buffer(&look), size, bytes: Vec::with_capacity(size) }
    }
}

impl Uploads {
    pub(super) fn put(&mut self, gpu: &Gpu, bytes: &[u8]) -> Uploaded {
        let needed = bytes.len().next_multiple_of(ALIGNMENT);
        while self.chunks.get(self.current).is_some_and(|chunk| chunk.bytes.len() + needed > chunk.size) {
            self.current += 1;
        }
        if self.current == self.chunks.len() {
            self.chunks.push(Chunk::new(gpu, needed.max(CHUNK_BYTES)));
        }
        let chunk = &mut self.chunks[self.current];
        let first = chunk.bytes.len();
        chunk.bytes.extend_from_slice(bytes);
        chunk.bytes.resize(first + needed, 0);
        Uploaded { buffer: chunk.buffer.clone(), range: first as u64..(first + bytes.len()) as u64 }
    }

    pub fn change(&mut self, buffer: &wgpu::Buffer, bytes: &[u8]) {
        self.changes.push((buffer.clone(), bytes.to_vec()));
    }

    fn send(&mut self, gpu: &Gpu) {
        for (buffer, bytes) in self.changes.drain(..) {
            gpu.queue.write_buffer(&buffer, 0, &bytes);
        }
        for chunk in self.chunks.iter_mut().filter(|chunk| !chunk.bytes.is_empty()) {
            gpu.queue.write_buffer(&chunk.buffer, 0, &chunk.bytes);
            chunk.bytes.clear();
        }
        self.current = 0;
    }
}

impl Recording {
    pub fn new(gpu: &Gpu, uploads: Uploads) -> Self {
        let encoder = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        Self { encoder, uploads }
    }

    pub fn submit(mut self, gpu: &Gpu) -> Uploads {
        self.uploads.send(gpu);
        gpu.queue.submit([self.encoder.finish()]);
        self.uploads
    }
}

impl Drawing<'_> {
    pub fn upload<T: Pod>(&mut self, parts: &[T]) -> Uploaded {
        self.uploads.put(self.gpu, bytemuck::cast_slice(parts))
    }
}
