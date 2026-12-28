use glam::{Affine3A, Quat, Vec3};
use sf_characters::Facet;
use sf_maps::draw::Scene;
use sf_maps::{Hazard, Shape};
use sf_physics::Form;
use sf_physics::math::{self, Transform};
use sf_physics::unity::{Local, Object, Outline, form};

use crate::place::Placed;

const HALF_TURN: f32 = std::f32::consts::FRAC_PI_2;

enum Body {
    Plain { form: Form, place: Transform },
    Mesh(Vec<[Vec3; 3]>),
}

struct Solid {
    node: usize,
    layer: u8,
    hazard: Option<Hazard>,
    thing: Option<Thing>,
    shape: Shape,
    body: Body,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thing {
    pub index: u16,
    pub mass: Option<f32>,
}

pub struct Block {
    pub form: Form,
    pub place: Transform,
    pub layer: u8,
    pub hazard: Option<Hazard>,
}

#[derive(Default)]
pub struct Walls {
    solids: Vec<Solid>,
}

fn to_physics(v: Vec3) -> math::Vec3 {
    math::vec3(v.x, v.y, v.z)
}

fn body(shape: &Shape, world: &Affine3A) -> Body {
    let (scale, turn, position) = world.to_scale_rotation_translation();
    let place = |center: &[f32; 3], turn: Quat| Transform {
        position: to_physics(world.transform_point3((*center).into())),
        rotation: math::Quat { x: turn.x, y: turn.y, z: turn.z, w: turn.w },
    };
    let rotation = place(&[0.0; 3], turn).rotation;
    let own = Local { position: to_physics(position), rotation, scale: to_physics(scale) };
    let plain = |outline: Outline, center: &[f32; 3], turn: Quat| Body::Plain {
        form: form(&Object::new(own, []), outline),
        place: place(center, turn),
    };
    match shape {
        Shape::Box { center, size } => plain(Outline::Box { size: to_physics((*size).into()) }, center, turn),
        Shape::Sphere { center, radius } => plain(Outline::Sphere { radius: *radius }, center, turn),
        Shape::Capsule { center, radius, height, axis } => {
            let direction = usize::from(*axis);
            let along = match direction {
                0 => turn,
                1 => turn * Quat::from_rotation_z(-HALF_TURN),
                _ => turn * Quat::from_rotation_y(HALF_TURN),
            };
            plain(Outline::Capsule { radius: *radius, height: *height, direction }, center, along)
        }
        Shape::Mesh { vertices, triangles, .. } => {
            let corner = |index: u32| world.transform_point3(vertices[index as usize].into());
            Body::Mesh(triangles.iter().map(|corners| corners.map(corner)).collect())
        }
    }
}

fn thing(scene: &Scene, node: usize) -> Option<Thing> {
    let mut above = std::iter::successors(Some(node), |node| scene.nodes[*node].parent);
    let index = above.find_map(|node| scene.nodes[node].network_index)?;
    let mut above = std::iter::successors(Some(node), |node| scene.nodes[*node].parent);
    Some(Thing { index, mass: above.find_map(|node| scene.nodes[node].mass) })
}

impl Walls {
    pub fn of(scene: &Scene, placed: &Placed) -> Self {
        let mut solids = Vec::new();
        for (node, data) in scene.nodes.iter().enumerate().filter(|(node, _)| placed.shown[*node]) {
            for collider in data.colliders.iter().filter(|collider| collider.enabled && !collider.trigger) {
                let body = body(&collider.shape, &placed.world[node]);
                let (layer, hazard) = (data.layer, collider.hazard);
                let thing = thing(scene, node);
                solids.push(Solid { node, layer, hazard, thing, shape: collider.shape.clone(), body });
            }
        }
        Self { solids }
    }

    pub fn of_one(shape: Shape, world: &Affine3A) -> Self {
        Self { solids: vec![Solid { node: 0, layer: 0, hazard: None, thing: None, body: body(&shape, world), shape }] }
    }

    pub fn blocks(&self) -> impl Iterator<Item = (usize, Block)> {
        self.solids.iter().enumerate().filter_map(|(index, solid)| match &solid.body {
            Body::Plain { form, place } => {
                Some((index, Block { form: form.clone(), place: *place, layer: solid.layer, hazard: solid.hazard }))
            }
            Body::Mesh(_) => None,
        })
    }

    pub fn facets(&self) -> Vec<Facet> {
        let meshes = self.solids.iter().filter_map(|solid| match &solid.body {
            Body::Mesh(triangles) => Some((solid.layer, triangles)),
            Body::Plain { .. } => None,
        });
        let facet = |layer: u8, corners: &[Vec3; 3]| Facet { layer, corners: corners.map(to_physics) };
        meshes.flat_map(|(layer, triangles)| triangles.iter().map(move |corners| facet(layer, corners))).collect()
    }

    pub fn thing(&self, solid: usize) -> Option<Thing> {
        self.solids[solid].thing
    }

    pub fn follow(&mut self, world: &[Affine3A]) {
        for solid in &mut self.solids {
            solid.body = body(&solid.shape, &world[solid.node]);
        }
    }
}
