use crate::manifold::Contact;
use crate::math::{Transform, Vec3, vec3};
use crate::sse;

const SAME_PLACE: f32 = 0.00001;

pub fn sphere_and_box(center: Vec3, radius: f32, place: &Transform, half: Vec3, reach: f32) -> Option<Contact> {
    let local = sse::rotate(place.rotation.conjugate(), center - place.position);
    let nearest = sse::max(sse::min(local, half), -half);
    let away = local - nearest;
    let squared = sse::dot(away, away);
    let widened = radius + reach;
    if widened * widened <= squared {
        return None;
    }
    if half.x >= local.x.abs() && half.y >= local.y.abs() && half.z >= local.z.abs() {
        return Some(from_inside(center, radius, place, half, nearest));
    }
    let inverse = 1.0 / squared.sqrt();
    let normal = sse::rotate(place.rotation, away * inverse);
    let separation = 1.0 / inverse - radius;
    Some(Contact { point: sse::point(place, nearest), normal, separation })
}

fn from_inside(center: Vec3, radius: f32, place: &Transform, half: Vec3, local: Vec3) -> Contact {
    let depth = half - local.map(f32::abs);
    let sign = |part: f32| if part < 0.0 { -1.0 } else { 1.0 };
    let (normal, distance) = if depth.x >= depth.z && depth.y >= depth.z {
        (vec3(0.0, 0.0, sign(local.z)), -depth.z)
    } else if depth.y >= depth.x && depth.z >= depth.x {
        (vec3(sign(local.x), 0.0, 0.0), -depth.x)
    } else {
        (vec3(0.0, sign(local.y), 0.0), -depth.y)
    };
    let normal = sse::rotate(place.rotation, normal);
    Contact { point: center - normal * distance, normal, separation: distance - radius }
}

pub fn two_spheres([a, b]: [Vec3; 2], [radius_a, radius_b]: [f32; 2], reach: f32) -> Option<Contact> {
    let away = a - b;
    let squared = sse::dot(away, away);
    let radii = radius_a + radius_b;
    let widened = radii + reach;
    if widened * widened <= squared {
        return None;
    }
    let distance = squared.sqrt();
    let normal = if SAME_PLACE >= distance { vec3(1.0, 0.0, 0.0) } else { away.map(|part| part / distance) };
    let reached = ((radius_a + distance) - radius_b) * 0.5;
    Some(Contact { point: a - normal * reached, normal, separation: distance - radii })
}
