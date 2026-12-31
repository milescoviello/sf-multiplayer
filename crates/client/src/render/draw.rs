use std::ops::Range;

use super::Drawing;
use super::forward_shader_render_loop::RenderObjectData;
use super::pieces::Part;
use super::surfaces::Surface;
use super::uploads::Uploaded;

pub struct Draw {
    pub data: RenderObjectData,
    pub surface: Surface,
    pub image: wgpu::BindGroup,
    pub vertices: Uploaded,
    pub indices: Uploaded,
    pub part: Part,
    pub places: Uploaded,
    pub instances: Range<u32>,
}

impl Drawing<'_> {
    pub fn draw(&mut self, draw: &Draw) {
        let pass = &mut self.pass;
        pass.set_pipeline(self.surfaces.of(draw.surface));
        pass.set_bind_group(1, &draw.image, &[]);
        pass.set_vertex_buffer(0, draw.vertices.slice());
        pass.set_vertex_buffer(1, draw.places.slice());
        pass.set_index_buffer(draw.indices.slice(), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(draw.part.indices.clone(), draw.part.base_vertex, draw.instances.clone());
    }
}
