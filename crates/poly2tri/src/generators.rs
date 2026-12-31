use std::f64::consts::PI;

use sf_runtime::{Random, math};

use super::exception::Result;
use super::{PointRef, Polygon, PolygonPoint, TriangulationPoint};

pub struct PointGenerator;

impl PointGenerator {
    pub fn uniform_distribution(rng: &mut Random, n: usize, scale: f64) -> Vec<PointRef> {
        let mut place = || scale * (0.5 - rng.next_double());
        (0..n)
            .map(|_| {
                let x = place();
                TriangulationPoint::at(x, place())
            })
            .collect()
    }

    pub fn uniform_grid(n: usize, scale: f64) -> Vec<PointRef> {
        let (size, half) = (scale / n as f64, 0.5 * scale);
        let place = |index: usize| half - index as f64 * size;
        (0..=n).flat_map(|column| (0..=n).map(move |row| TriangulationPoint::at(place(column), place(row)))).collect()
    }
}

pub struct PolygonGenerator;

impl PolygonGenerator {
    pub fn random_circle_sweep(rng: &mut Random, scale: f64, vertex_count: usize) -> Result<Polygon> {
        Self::circle(scale, vertex_count, |index| {
            let size = match index {
                _ if index % 250 == 0 => scale / 2.0,
                _ if index % 50 == 0 => scale / 5.0,
                _ => 25.0 * scale / vertex_count as f64,
            };
            size * (0.5 - rng.next_double())
        })
    }

    pub fn random_circle_sweep2(rng: &mut Random, scale: f64, vertex_count: usize) -> Result<Polygon> {
        Self::circle(scale, vertex_count, |_| scale / 5.0 * (0.5 - rng.next_double()))
    }

    fn circle(scale: f64, vertex_count: usize, mut step: impl FnMut(usize) -> f64) -> Result<Polygon> {
        let (smallest, largest) = (scale / 10.0, scale / 2.0);
        let mut radius = scale / 4.0;
        let mut points = Vec::with_capacity(vertex_count);
        for index in 0..vertex_count {
            loop {
                radius += step(index);
                radius = if radius > largest { largest } else { radius };
                radius = if radius < smallest { smallest } else { radius };
                if !(radius < smallest || radius > largest) {
                    break;
                }
            }
            let angle = PI * 2.0 * index as f64 / vertex_count as f64;
            points.push(PolygonPoint::at(radius * math::cos(angle), radius * math::sin(angle)));
        }
        Polygon::new(&points)
    }
}
