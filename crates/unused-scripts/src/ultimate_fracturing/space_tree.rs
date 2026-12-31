use std::collections::VecDeque;

use sf_physics::math::{Vec3, vec3};

use super::fracture_settings::FractureSettings;
use super::fracturer::{Fracturer, Progress};
use super::mesh_data::{MeshData, SplitAxis};
use super::planes::longest_axis;
use super::split::SplitOptions;

const UP: Vec3 = vec3(0.0, 1.0, 0.0);
const RIGHT: Vec3 = vec3(1.0, 0.0, 0.0);
const FORWARD: Vec3 = vec3(0.0, 0.0, 1.0);

struct Node {
    halves: Option<[usize; 2]>,
    level: usize,
    splits: [usize; 3],
    min: Vec3,
    max: Vec3,
    meshes: Vec<MeshData>,
}

impl Node {
    fn contains_completely(&self, min: Vec3, max: Vec3) -> bool {
        let [low, high] = [self.min, self.max].map(Vec3::to_array);
        let (min, max) = (min.to_array(), max.to_array());
        (0..3).all(|axis| self.splits[axis] == 0 || (low[axis] <= min[axis] && high[axis] >= max[axis]))
    }

    fn split_in_the_middle(&self) -> ([Vec3; 3], [[Vec3; 2]; 2], usize) {
        let middle = (self.min + self.max) * 0.5;
        let (up, right, axis) = match longest_axis(self.max - self.min) {
            SplitAxis::X => (RIGHT, FORWARD, 0),
            SplitAxis::Y => (UP, RIGHT, 1),
            SplitAxis::Z | SplitAxis::Longest => (FORWARD, RIGHT, 2),
        };
        let with_middle = |corner: Vec3| {
            let mut corner = corner.to_array();
            corner[axis] = middle.to_array()[axis];
            Vec3::from_array(corner)
        };
        let bounds = [[self.min, with_middle(self.max)], [with_middle(self.min), self.max]];
        ([up, right, middle], bounds, axis)
    }
}

pub struct SpaceTree {
    nodes: Vec<Node>,
}

impl SpaceTree {
    pub fn get_smallest_possible_mesh_data(&self, min: Vec3, max: Vec3) -> &[MeshData] {
        let mut node = &self.nodes[0];
        if node.contains_completely(min, max) {
            while let Some(inside) = node
                .halves
                .and_then(|halves| halves.into_iter().find(|half| self.nodes[*half].contains_completely(min, max)))
            {
                node = &self.nodes[inside];
            }
        }
        &node.meshes
    }

    pub fn build_space_tree(
        fracturer: &Fracturer,
        mesh: &MeshData,
        subdivision_levels: usize,
        settings: &FractureSettings,
        progress: Option<Progress>,
    ) -> Option<Self> {
        if subdivision_levels < 1 {
            return None;
        }
        let options = SplitOptions {
            force_no_island_generation: true,
            force_no_chunk_connection_info: true,
            force_no_island_connection_info: true,
            vertices_are_local: true,
            ..SplitOptions::default()
        };
        let root =
            Node { halves: None, level: 0, splits: [0; 3], min: mesh.min, max: mesh.max, meshes: vec![mesh.clone()] };
        let mut nodes = vec![root];
        let mut open = VecDeque::from([0]);
        let count = (1_usize << subdivision_levels) - 1;
        let mut done = 0;
        let mut splits = [0; 3];
        while let Some(own) = open.pop_front() {
            let level = nodes[own].level;
            if level >= subdivision_levels {
                continue;
            }
            if let Some(progress) = progress {
                let message = format!("Pre computing space volume (split {}/{count}, Depth {})", done + 1, level + 1);
                progress("Fracturing", &message, (done as f32 / count as f32).clamp(0.0, 1.0));
            }
            if fracturer.is_fracturing_cancelled() {
                return None;
            }
            let (plane, bounds, axis) = nodes[own].split_in_the_middle();
            splits[axis] += 1;
            for place in 0..nodes[own].meshes.len() {
                let mesh = &nodes[own].meshes[place];
                let Some([positive, negative]) =
                    fracturer.split_mesh_using_plane(mesh, settings, &options, plane, progress)
                else {
                    continue;
                };
                let first = nodes.len();
                nodes[own].halves = Some([first, first + 1]);
                for (meshes, [min, max]) in [negative, positive].into_iter().zip(bounds) {
                    open.push_back(nodes.len());
                    nodes.push(Node { halves: None, level: level + 1, splits, min, max, meshes });
                }
            }
            done += 1;
        }
        Some(Self { nodes })
    }
}
