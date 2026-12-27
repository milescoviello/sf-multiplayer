use glam::{Affine3A, Quat, Vec3};
use sf_maps::draw::Scene;
use sf_maps::{Hazard, Shape};
use sf_physics::Form;
use sf_physics::casts::{Hit, direction, ray, thick_ray};
use sf_physics::math::{self, Transform};
use sf_physics::unity::{Local, Object, Outline, form};

use crate::place::Placed;

const THICKNESS: f32 = 0.3;
const HALF_TURN: f32 = std::f32::consts::FRAC_PI_2;

enum Body {
    Plain { form: Form, place: Transform },
    Mesh(Vec<[Vec3; 3]>),
}

struct Solid {
    node: usize,
    layer: u8,
    hazard: Option<Hazard>,
    shape: Shape,
    body: Body,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Struck {
    pub node: usize,
    pub point: Vec3,
    pub normal: Vec3,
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

fn from_physics(v: math::Vec3) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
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

fn ray_triangle([a, b, c]: [Vec3; 3], from: Vec3, along: Vec3, reach: f32) -> Option<Hit> {
    let (ab, ac) = (b - a, c - a);
    let normal = ab.cross(ac);
    let toward = -along.dot(normal);
    let away = from - a;
    let distance = away.dot(normal) / toward;
    let turned = away.cross(along);
    let shares = [ac.dot(turned) / toward, -ab.dot(turned) / toward];
    let inside = toward.abs() > f32::EPSILON && shares[0] >= 0.0 && shares[1] >= 0.0 && shares[0] + shares[1] <= 1.0;
    let facing = if toward > 0.0 { normal } else { -normal };
    (inside && distance > 0.0 && distance <= reach).then(|| Hit {
        distance,
        point: to_physics(from + along * distance),
        normal: to_physics(facing.normalize_or(-along)),
    })
}

impl Walls {
    pub fn of(scene: &Scene, placed: &Placed) -> Self {
        let mut solids = Vec::new();
        for (node, data) in scene.nodes.iter().enumerate().filter(|(node, _)| placed.shown[*node]) {
            for collider in data.colliders.iter().filter(|collider| collider.enabled && !collider.trigger) {
                let body = body(&collider.shape, &placed.world[node]);
                let (layer, hazard) = (data.layer, collider.hazard);
                solids.push(Solid { node, layer, hazard, shape: collider.shape.clone(), body });
            }
        }
        Self { solids }
    }

    pub fn of_one(shape: Shape, world: &Affine3A) -> Self {
        Self { solids: vec![Solid { node: 0, layer: 0, hazard: None, body: body(&shape, world), shape }] }
    }

    pub fn blocks(&self) -> impl Iterator<Item = (usize, Block)> {
        self.solids.iter().enumerate().filter_map(|(index, solid)| match solid.body {
            Body::Plain { form, place } => {
                Some((index, Block { form, place, layer: solid.layer, hazard: solid.hazard }))
            }
            Body::Mesh(_) => None,
        })
    }

    pub fn follow(&mut self, world: &[Affine3A]) {
        for solid in &mut self.solids {
            solid.body = body(&solid.shape, &world[solid.node]);
        }
    }

    /// The game looks along a thin line first and only then with a 0.3 thick ball, so a bullet that grazes a ledge still
    /// goes where it was aimed.
    pub fn first_hit(&self, from: Vec3, to: Vec3, spares_layer: Option<u8>) -> Option<Struck> {
        let reach = from.distance(to);
        let along = direction(to_physics(to - from));
        let nearest = |cast: &dyn Fn(&Body) -> Option<Hit>| {
            let solids = self.solids.iter().filter(|solid| Some(solid.layer) != spares_layer);
            let hits = solids.filter_map(|solid| Some((solid.node, cast(&solid.body)?)));
            hits.min_by(|(_, one), (_, other)| one.distance.total_cmp(&other.distance))
        };
        let thin = nearest(&|body| match body {
            Body::Plain { form, place } => ray(form, place, to_physics(from), along, reach),
            Body::Mesh(triangles) => triangles
                .iter()
                .filter_map(|corners| ray_triangle(*corners, from, from_physics(along), reach))
                .min_by(|one, other| one.distance.total_cmp(&other.distance)),
        });
        let found = thin.or_else(|| {
            nearest(&|body| match body {
                Body::Plain { form, place } => thick_ray(form, place, to_physics(from), along, reach, THICKNESS),
                Body::Mesh(_) => None,
            })
        });
        found.map(|(node, hit)| Struck { node, point: from_physics(hit.point), normal: from_physics(hit.normal) })
    }
}

#[cfg(test)]
mod tests {
    use glam::{Affine3A, Quat, Vec3};
    use sf_maps::Shape;

    use super::{Solid, Struck, Walls, body};

    fn solid(node: usize, layer: u8, shape: Shape, world: Affine3A) -> Solid {
        Solid { node, layer, hazard: None, body: body(&shape, &world), shape }
    }

    fn cube() -> Shape {
        Shape::Box { center: [0.0; 3], size: [1.0; 3] }
    }

    #[test]
    fn the_nearest_wall_stops_a_bullet_unless_it_is_the_shooters_own() {
        let at = |z: f32| Affine3A::from_scale_rotation_translation(Vec3::splat(2.0), Quat::IDENTITY, Vec3::Z * z);
        let walls = Walls { solids: vec![solid(0, 0, cube(), at(9.0)), solid(1, 8, cube(), at(5.0))] };
        let (from, to) = (Vec3::ZERO, Vec3::Z * 20.0);
        assert_eq!(
            walls.first_hit(from, to, None),
            Some(Struck { node: 1, point: Vec3::Z * 4.0, normal: Vec3::NEG_Z })
        );
        assert_eq!(walls.first_hit(from, to, Some(8)).map(|struck| (struck.node, struck.point.z)), Some((0, 8.0)));
        assert_eq!(walls.first_hit(from, Vec3::Z * 3.0, None), None);
    }

    #[test]
    fn a_bullet_that_only_grazes_still_hits() {
        let walls = Walls { solids: vec![solid(0, 0, cube(), Affine3A::from_translation(Vec3::Z * 5.0))] };
        let (from, to) = (Vec3::Y * 0.7, Vec3::new(0.0, 0.7, 9.0));
        assert!(walls.first_hit(from, to, None).is_some_and(|struck| struck.normal.y > 0.5));
        assert_eq!(walls.first_hit(from + Vec3::Y * 0.2, to + Vec3::Y * 0.2, None), None);
    }

    #[test]
    fn a_mesh_is_hit_from_both_sides() {
        let corners = vec![[-1.0, -1.0, 0.0], [-1.0, 1.0, 0.0], [2.0, 0.0, 0.0]];
        let mesh = Shape::Mesh { vertices: corners, triangles: vec![[0, 1, 2]], convex: false };
        let walls = Walls { solids: vec![solid(3, 0, mesh, Affine3A::from_translation(Vec3::Z * 2.0))] };
        for side in [1.0, -1.0] {
            let struck = walls.first_hit(Vec3::Z * (2.0 - side), Vec3::Z * (2.0 + side), None).expect("a hit");
            assert_eq!((struck.node, struck.point, struck.normal), (3, Vec3::Z * 2.0, Vec3::NEG_Z * side));
        }
    }
}
