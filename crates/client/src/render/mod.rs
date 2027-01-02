mod draw;
mod figures;
mod finisher;
mod forward_shader_render_loop;
mod ghosts;
mod images;
mod light;
mod list_of_renderers;
mod overlay;
mod pieces;
mod props;
mod ribbons;
mod sheets;
mod sparks;
mod stage;
mod surfaces;
mod uploads;

use std::error::Error;

pub use draw::Draw;
pub use figures::{Figures, Player};
pub use finisher::Finisher;
pub use forward_shader_render_loop::{PictureOfAMap, RenderObjectData, RuntimeNumbers, sprite_properties_hash};
pub use images::upload;
pub use light::SeenInTheLight;
pub use overlay::Overlay;
pub use props::Props;
pub use ribbons::Ribbons;
pub use sheets::Sheets;
pub use sparks::Sparks;
pub use stage::{Camera, DrawnSoFar, Frame, Stage};
pub use surfaces::Surfaces;
pub use uploads::{Drawing, Recording, Uploads};

pub const SCENE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Target {
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
}

impl Target {
    pub fn new(gpu: &Gpu, size: [u32; 2], format: wgpu::TextureFormat) -> Self {
        gpu.target(size, format).into()
    }

    pub fn size(&self) -> [u32; 2] {
        [self.texture.width(), self.texture.height()]
    }
}

impl From<wgpu::Texture> for Target {
    fn from(texture: wgpu::Texture) -> Self {
        Self { view: view_of(&texture), texture }
    }
}

#[derive(Clone)]
pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

impl Gpu {
    pub fn open(
        instance: &wgpu::Instance,
        surface: Option<&wgpu::Surface<'_>>,
    ) -> Result<(Self, wgpu::Adapter), Box<dyn Error>> {
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: surface,
            ..wgpu::RequestAdapterOptions::default()
        }))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_features: wgpu::Features::TEXTURE_COMPRESSION_BC,
            ..wgpu::DeviceDescriptor::default()
        }))?;
        Ok((Self { device, queue }, adapter))
    }

    pub fn target(&self, [width, height]: [u32; 2], format: wgpu::TextureFormat) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }

    pub fn texture(&self, [width, height]: [u32; 2], format: wgpu::TextureFormat, bytes: &[u8]) -> wgpu::Texture {
        let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let bytes_per_row = Some(bytes.len() as u32 / height);
        let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row, rows_per_image: None };
        self.queue.write_texture(texture.as_image_copy(), bytes, layout, size);
        texture
    }

    pub fn buffer(&self, usage: wgpu::BufferUsages, bytes: &[u8]) -> wgpu::Buffer {
        let size = (bytes.len() as u64).next_multiple_of(wgpu::COPY_BUFFER_ALIGNMENT).max(wgpu::COPY_BUFFER_ALIGNMENT);
        let usage = usage | wgpu::BufferUsages::COPY_DST;
        let buffer =
            self.device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage, mapped_at_creation: false });
        let padded = [bytes, &vec![0; size as usize - bytes.len()]].concat();
        self.queue.write_buffer(&buffer, 0, &padded);
        buffer
    }
}

pub fn view_of(texture: &wgpu::Texture) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}
