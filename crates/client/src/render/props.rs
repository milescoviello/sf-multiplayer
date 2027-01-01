use std::collections::{BTreeSet, HashMap};

use glam::{Affine3A, Mat3A, Vec3, Vec4};
use sf_maps::draw::{Art, Scene};

use super::forward_shader_render_loop::{RenderObjectData, RuntimeNumbers};
use super::pieces::{Builder, ImageGroups, Part, rows, sort};
use super::surfaces::{Instance, Surface, Surfaces};
use super::uploads::Uploaded;
use super::{Draw, Drawing, Gpu};
use crate::place::Placed;
use crate::view::{EYE_AT_REST, distance_from_the_origin};
use crate::weapons::Model;

struct Piece {
    data: RenderObjectData,
    middle: Vec3,
    place: Affine3A,
    instance: Instance,
    surface: Surface,
    image: wgpu::BindGroup,
    part: Part,
}

pub struct Props {
    vertices: Uploaded,
    indices: Uploaded,
    by_model: HashMap<Model, Vec<Piece>>,
    pub not_drawn: BTreeSet<String>,
}

fn place_of(instance: &Instance) -> Affine3A {
    let [x, y, z] = instance.rows.map(Vec4::from);
    let matrix = Mat3A::from_cols(x.truncate().into(), y.truncate().into(), z.truncate().into()).transpose();
    Affine3A { matrix3: matrix, translation: glam::Vec3A::new(x.w, y.w, z.w) }
}

impl Props {
    pub fn new(gpu: &Gpu, surfaces: &mut Surfaces, art: &Art, models: &[(Model, Scene)]) -> Self {
        let numbers = RuntimeNumbers::in_our_order(art);
        let mut builder = Builder::new(art, &numbers);
        let mut by_model = HashMap::new();
        for (model, scene) in models {
            let placed = Placed::of(scene);
            for drawable in &scene.drawables {
                if drawable.enabled && placed.shown[drawable.node] {
                    builder.add(drawable, placed.world[drawable.node]);
                }
            }
            let mut items = std::mem::take(&mut builder.items);
            sort(&mut items, EYE_AT_REST.x);
            let images = ImageGroups::of(gpu, surfaces, art, &items);
            let pieces = items.into_iter().map(|item| {
                surfaces.prepare(gpu, item.surface);
                Piece {
                    data: item.data,
                    middle: item.middle,
                    place: place_of(&item.instance),
                    instance: item.instance,
                    surface: item.surface,
                    image: images.0[&item.image].clone(),
                    part: item.part,
                }
            });
            by_model.insert(*model, pieces.collect());
        }
        let Builder { shapes, not_drawn, .. } = builder;
        Self {
            vertices: gpu.buffer(wgpu::BufferUsages::VERTEX, bytemuck::cast_slice(&shapes.vertices)).into(),
            indices: gpu.buffer(wgpu::BufferUsages::INDEX, bytemuck::cast_slice(&shapes.indices)).into(),
            by_model,
            not_drawn,
        }
    }

    pub fn draws(&self, drawing: &mut Drawing<'_>, shown: &[(Model, Affine3A)]) -> Vec<Draw> {
        let shown =
            shown.iter().enumerate().filter_map(|(own, (model, at))| Some((own, self.by_model.get(model)?, at)));
        let shown: Vec<_> =
            shown.flat_map(|(own, pieces, at)| pieces.iter().map(move |piece| (own, piece, at))).collect();
        let instances =
            shown.iter().map(|(_, piece, at)| Instance { rows: rows(**at * piece.place), ..piece.instance });
        let places = drawing.upload(&instances.collect::<Vec<_>>());
        let draws = (0..).zip(shown).map(|(place, (own, piece, at))| Draw {
            data: RenderObjectData {
                node: usize::MAX - 1 - own * usize::from(u16::MAX) - piece.data.node,
                distance_from_the_origin: distance_from_the_origin(at.transform_point3(piece.middle)),
                ..piece.data
            },
            surface: piece.surface,
            image: piece.image.clone(),
            vertices: self.vertices.clone(),
            indices: self.indices.clone(),
            part: piece.part.clone(),
            places: places.clone(),
            instances: place..place + 1,
        });
        draws.collect()
    }
}
