use sf_physics::math::{Vec3, vec3};

use super::engine::Plane;
use super::fracture_settings::FractureSettings;
use super::fracturer::{FlatTriangle, Fracturer, Progress};
use super::mesh_data::{MeshData, Sources};
use super::mesh_data_connectivity::{Face, MeshDataConnectivity};
use super::mesh_face_connectivity::MeshFaceConnectivity;

impl Fracturer {
    pub fn compute_mesh_data_islands(
        &self,
        mesh: &mut MeshData,
        vertices_are_local: bool,
        settings: &FractureSettings,
        progress: Option<Progress>,
    ) -> Vec<MeshData> {
        let (mut faces, mut connectivity) = (MeshFaceConnectivity::default(), MeshDataConnectivity::default());
        for face in mesh.faces() {
            if settings.generate_chunk_connection_info {
                connectivity.notify_new_clipped_face(&mesh.connectivity, face, face);
            }
            let corners = mesh.indices_of(face);
            for (from, to) in [(0, 1), (1, 2), (2, 0)] {
                let ends = [corners[from], corners[to]];
                let vertices = ends.map(|end| &mesh.vertex_data[end]);
                let hashes = vertices.map(|own| own.vertex_hash);
                faces.add_edge(face.sub_mesh, vertices.map(|own| own.vertex), hashes, ends);
            }
        }
        mesh.connectivity = connectivity;
        let mut sources = Sources {
            faces: &mut faces,
            mesh: &mesh.connectivity,
            indices: &mesh.indices,
            vertex_data: &mesh.vertex_data,
        };
        let mut islands =
            mesh.post_process_connectivity(&mut sources, mesh.split_close_sub_mesh, mesh.current_vertex_hash, false);
        let tells = progress.map(|progress| {
            move |share: f32| progress("Fracturing", "Processing initial island connectivity...", share)
        });
        let tells = tells.as_ref().map(|tells| tells as &dyn Fn(f32));
        let is_done = !settings.generate_chunk_connection_info
            || self.connect_all(&mut islands, vertices_are_local, settings, tells).is_some();
        if is_done { islands } else { vec![] }
    }

    pub(super) fn connect_all(
        &self,
        islands: &mut [MeshData],
        vertices_are_local: bool,
        settings: &FractureSettings,
        progress: Option<&dyn Fn(f32)>,
    ) -> Option<()> {
        let count = islands.len();
        for one in 0..count {
            if let Some(progress) = progress {
                progress(one as f32 / count as f32);
                if self.is_fracturing_cancelled() {
                    return None;
                }
            }
            for other in (0..count).filter(|other| *other != one) {
                let pair = islands.get_disjoint_mut([one, other]).expect("two different islands");
                self.compute_islands_mesh_data_connectivity(settings, vertices_are_local, pair);
            }
        }
        Some(())
    }

    pub fn compute_islands_mesh_data_connectivity(
        &self,
        settings: &FractureSettings,
        vertices_are_local: bool,
        [one, other]: [&mut MeshData; 2],
    ) -> bool {
        let reach = settings.chunk_island_connection_max_distance;
        let scaled = |own: &MeshData, point: Vec3| {
            let Vec3 { x, y, z } = own.place.scale;
            if vertices_are_local { vec3(point.x * x, point.y * y, point.z * z) } else { point }
        };
        let is_beyond = |low: Vec3, high: Vec3| {
            let is_past = |low: f32, high: f32| f64::from(low) > f64::from(high) + f64::from(reach);
            is_past(low.x, high.x) || is_past(low.y, high.y) || is_past(low.z, high.z)
        };
        if is_beyond(scaled(one, one.min), scaled(other, other.max))
            || is_beyond(scaled(other, other.min), scaled(one, one.max))
        {
            return false;
        }
        let corners_of = |own: &MeshData, face: Face| own.corners_of(face).map(|corner| scaled(own, corner));
        let others: Vec<_> = other.faces().map(|face| (face, corners_of(other, face))).collect();
        let mut is_connected = false;
        for face in one.faces().collect::<Vec<_>>() {
            let [a, b, c] = corners_of(one, face);
            let Some(flat) = FlatTriangle::new([a, b, c]) else { continue };
            let plane = Plane::through(a, b, c);
            let is_near = |corner: &Vec3| plane.get_distance_to_point(*corner).abs() <= reach;
            for (other_face, corners) in &others {
                if corners.iter().all(is_near) && flat.is_touched_by(*corners) {
                    let hash = MeshDataConnectivity::get_new_hash(&self.current_shared_face_hash);
                    one.connectivity.notify_new_cap_face(hash, face);
                    other.connectivity.notify_new_cap_face(hash, *other_face);
                    is_connected = true;
                }
            }
        }
        is_connected
    }
}
