use sf_maps::draw::{Image, PixelFormat};

use super::{Gpu, view_of};

pub struct Images {
    pub layout: wgpu::BindGroupLayout,
    white: wgpu::BindGroup,
}

fn format_of(format: PixelFormat) -> (wgpu::TextureFormat, u32, u32) {
    match format {
        PixelFormat::Alpha8 | PixelFormat::Rgba8 => (wgpu::TextureFormat::Rgba8Unorm, 1, 4),
        PixelFormat::Bc1 => (wgpu::TextureFormat::Bc1RgbaUnorm, 4, 8),
        PixelFormat::Bc3 => (wgpu::TextureFormat::Bc3RgbaUnorm, 4, 16),
        PixelFormat::Bc7 => (wgpu::TextureFormat::Bc7RgbaUnorm, 4, 16),
    }
}

pub fn upload(gpu: &Gpu, image: &Image) -> wgpu::Texture {
    let (format, block, block_bytes) = format_of(image.format);
    let size = wgpu::Extent3d { width: image.width, height: image.height, depth_or_array_layers: 1 };
    let usable = |level: &usize| {
        let size = size.mip_level_size(*level as u32, wgpu::TextureDimension::D2);
        size.width >= block && size.height >= block
    };
    let levels = (0..image.levels.len()).take_while(usable).count().max(1);
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some(&image.name),
        size: size.physical_size(format),
        mip_level_count: levels as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    for (level, bytes) in image.levels[..levels].iter().enumerate() {
        let level_size =
            size.physical_size(format).mip_level_size(level as u32, wgpu::TextureDimension::D2).physical_size(format);
        let white_with_alpha: Vec<u8>;
        let bytes = if image.format == PixelFormat::Alpha8 {
            white_with_alpha = bytes.iter().flat_map(|alpha| [255, 255, 255, *alpha]).collect();
            &white_with_alpha
        } else {
            bytes
        };
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: level as u32,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(level_size.width / block * block_bytes),
                rows_per_image: None,
            },
            level_size,
        );
    }
    texture
}

impl Images {
    pub fn new(gpu: &Gpu) -> Self {
        let layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("image"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let white = Image {
            name: "white".to_owned(),
            width: 1,
            height: 1,
            format: PixelFormat::Rgba8,
            levels: vec![vec![255; 4]],
            smooth: false,
            repeats: true,
        };
        let white = bind(gpu, &layout, &white);
        Self { layout, white }
    }

    pub fn group(&self, gpu: &Gpu, image: Option<&Image>) -> wgpu::BindGroup {
        image.map_or_else(|| self.white.clone(), |image| bind(gpu, &self.layout, image))
    }
}

fn bind(gpu: &Gpu, layout: &wgpu::BindGroupLayout, image: &Image) -> wgpu::BindGroup {
    let filter = if image.smooth { wgpu::FilterMode::Linear } else { wgpu::FilterMode::Nearest };
    let wrap = if image.repeats { wgpu::AddressMode::Repeat } else { wgpu::AddressMode::ClampToEdge };
    let sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
        address_mode_u: wrap,
        address_mode_v: wrap,
        mag_filter: filter,
        min_filter: filter,
        mipmap_filter: if image.smooth { wgpu::MipmapFilterMode::Linear } else { wgpu::MipmapFilterMode::Nearest },
        anisotropy_clamp: if image.smooth { 16 } else { 1 },
        ..wgpu::SamplerDescriptor::default()
    });
    gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(&image.name),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view_of(&upload(gpu, image))),
            },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
        ],
    })
}
