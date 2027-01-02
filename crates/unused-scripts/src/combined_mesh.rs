use std::collections::HashMap;

use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::unity::{Local, Object};

use crate::text_examples::matrix::Matrix;
use crate::ultimate_fracturing::engine::{Color32, Vec4};
use crate::ultimate_fracturing::vertex_data::Mesh;

const ONE: Vec3 = vec3(1.0, 1.0, 1.0);
const MOST_VERTICES: usize = 65_000;

#[derive(Clone, Debug)]
pub struct MeshFilter {
    pub name: String,
    pub object: Object,
    pub materials: Option<Vec<String>>,
    pub mesh: Mesh,
}

#[derive(Clone, Debug)]
pub struct ObjectInfo {
    pub materials: Vec<String>,
    pub mesh: Mesh,
    pub local: Local,
    pub mtx_local: Matrix,
    pub mtx_world: Matrix,
    pub normals_world: Vec<Vec3>,
    pub tangents_world: Vec<Vec4>,
}

impl ObjectInfo {
    fn new(materials: &[String], mesh: &Mesh, object: &Object) -> Self {
        let mtx_world = Matrix::of(object);
        let turned = |own: &Vec3| mtx_world.multiply_vector(*own);
        Self {
            materials: materials.to_vec(),
            mesh: mesh.clone(),
            local: object.own(),
            mtx_local: mtx_world,
            mtx_world,
            normals_world: mesh.normals.iter().map(turned).collect(),
            tangents_world: mesh.tangents.iter().map(|own| with_its_side(*own, |way| turned(&way))).collect(),
        }
    }
}

fn with_its_side([x, y, z, w]: Vec4, turn: impl Fn(Vec3) -> Vec3) -> Vec4 {
    let Vec3 { x, y, z } = turn(vec3(x, y, z));
    [x, y, z, w]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EPivotMode {
    Keep,
    Center,
    BottomCenter,
    TopCenter,
    Min,
    Max,
}

impl EPivotMode {
    fn of(self, own: Vec3, [low, high]: [Vec3; 2]) -> Vec3 {
        let middle = (high + low) * 0.5;
        match self {
            Self::Keep => own,
            Self::Center => middle,
            Self::BottomCenter => Vec3 { y: low.y, ..middle },
            Self::TopCenter => Vec3 { y: high.y, ..middle },
            Self::Min => low,
            Self::Max => high,
        }
    }
}

#[derive(Clone, Debug)]
struct MaterialMeshInfo {
    filter: usize,
    sub_mesh: usize,
}

#[derive(Clone, Debug)]
pub struct Combined {
    pub materials: Vec<String>,
    pub mesh: Mesh,
}

#[derive(Debug)]
pub struct CombinedMesh {
    pub object: Object,
    pub keep_position: bool,
    pub pivot_mode: EPivotMode,
    pub mesh_objects: Vec<Option<MeshFilter>>,
    pub combined: Option<Combined>,
    is_cancelled: bool,
    object_info: Vec<ObjectInfo>,
    mesh_entries: Vec<(String, Vec<MaterialMeshInfo>)>,
}

pub type CombineProgress<'a> = &'a mut dyn FnMut(&mut CombinedMesh, &str, f32);

#[derive(Debug, PartialEq, Eq)]
pub struct NoObjectToName;

#[derive(Clone, Copy, Debug, Default)]
struct Carried {
    normals: bool,
    tangents: bool,
    colors: bool,
    uv: bool,
    uv2: bool,
}

struct Found {
    bounds: [Vec3; 2],
    carried: Carried,
}

/// The game cuts where the engine would round, so a color can lose a step on the way.
fn through_floats(color: Color32) -> Color32 {
    color.map(|part| (f64::from((f32::from(part) / 255.0).clamp(0.0, 1.0)) * 255.0) as u8)
}

fn or_dummies<T: Clone + Default>(own: &[T], count: usize, warn: impl FnOnce()) -> Vec<T> {
    if !own.is_empty() {
        return own.to_vec();
    }
    warn();
    vec![T::default(); count]
}

impl CombinedMesh {
    pub fn new(object: Object, mesh_objects: Vec<Option<MeshFilter>>) -> Self {
        Self {
            object,
            keep_position: true,
            pivot_mode: EPivotMode::Center,
            mesh_objects,
            combined: None,
            is_cancelled: false,
            object_info: vec![],
            mesh_entries: vec![],
        }
    }

    pub fn cancel_combining(&mut self) {
        self.is_cancelled = true;
    }

    pub fn combining_cancelled(&self) -> bool {
        self.is_cancelled
    }

    pub fn transform_obj_info_mesh_vectors_to_local(&mut self, new_transform: &Object) {
        let turned = |own: Vec3| new_transform.turned_back(own);
        for own in &mut self.object_info {
            own.mesh.normals = own.normals_world.iter().map(|normal| turned(*normal)).collect();
            own.mesh.tangents = own.tangents_world.iter().map(|tangent| with_its_side(*tangent, turned)).collect();
        }
    }

    pub fn object_count(&self) -> usize {
        self.object_info.len()
    }

    pub fn object_info(&self, index: usize) -> &ObjectInfo {
        &self.object_info[index]
    }

    pub fn combine(
        &mut self,
        mut progress: Option<CombineProgress>,
        warn: &mut dyn FnMut(&str),
    ) -> Result<(), NoObjectToName> {
        self.object_info.clear();
        self.mesh_entries.clear();
        self.is_cancelled = false;
        let filters = self.mesh_objects.clone();
        let Some(found) = self.look_at_the_objects(&filters, progress.as_mut(), warn)? else { return Ok(()) };
        if self.mesh_entries.is_empty() {
            warn("No meshes were combined because none were found.");
            return Ok(());
        }
        let to_local = self.take_the_pivot(found.bounds);
        for own in &mut self.object_info {
            own.mtx_local = to_local.multiply(&own.mtx_local);
        }
        let filters: Vec<&MeshFilter> = filters.iter().flatten().collect();
        let Some(mesh) = self.join(&filters, &to_local, found.carried, progress.as_mut(), warn) else { return Ok(()) };
        if let Some(progress) = &mut progress {
            progress(self, "Building mesh...", 1.0);
        }
        if mesh.vertices.len() > MOST_VERTICES {
            warn(&format!(
                "Warning! vertex count = {}. You may be hitting Unity's vertex count limit ({MOST_VERTICES}). \
                 Please try combining less objects.",
                mesh.vertices.len()
            ));
        }
        let materials = self.mesh_entries.iter().map(|(material, _)| material.clone()).collect();
        self.combined = Some(Combined { materials, mesh });
        Ok(())
    }

    fn look_at_the_objects(
        &mut self,
        filters: &[Option<MeshFilter>],
        mut progress: Option<&mut CombineProgress>,
        warn: &mut dyn FnMut(&str),
    ) -> Result<Option<Found>, NoObjectToName> {
        const NEVER_COUNTED_UP: f32 = 0.0;
        let [mut low, mut high] = [f32::MAX, f32::MIN].map(|part| vec3(part, part, part));
        let mut carried = Carried::default();
        let mut place = 0;
        for filter in filters {
            if let Some(progress) = &mut progress {
                let name = &filter.as_ref().ok_or(NoObjectToName)?.name;
                progress(self, &format!("Preprocessing object {name}..."), NEVER_COUNTED_UP / filters.len() as f32);
            }
            if self.is_cancelled {
                return Ok(None);
            }
            let Some(MeshFilter { name, object, materials, mesh }) = filter else { continue };
            let own = place;
            place += 1;
            let Some(materials) = materials else {
                warn(&format!("{name} has no mesh renderer available"));
                continue;
            };
            for vertex in mesh.vertices.iter().map(|vertex| object.point(*vertex)) {
                low = vec3(low.x.min(vertex.x), low.y.min(vertex.y), low.z.min(vertex.z));
                high = vec3(high.x.max(vertex.x), high.y.max(vertex.y), high.z.max(vertex.z));
            }
            carried.normals |= !mesh.normals.is_empty();
            carried.tangents |= !mesh.tangents.is_empty();
            carried.colors |= !mesh.colors32.is_empty();
            carried.uv |= !mesh.uv.is_empty();
            carried.uv2 |= !mesh.uv2.is_empty();
            for (sub_mesh, material) in materials.iter().enumerate().take(mesh.triangles.len()) {
                let entry = MaterialMeshInfo { filter: own, sub_mesh };
                match self.mesh_entries.iter_mut().find(|(known, _)| known == material) {
                    Some((_, entries)) => entries.push(entry),
                    None => self.mesh_entries.push((material.clone(), vec![entry])),
                }
            }
            self.object_info.push(ObjectInfo::new(materials, mesh, object));
        }
        Ok(Some(Found { bounds: [low, high], carried }))
    }

    fn take_the_pivot(&mut self, bounds: [Vec3; 2]) -> Matrix {
        let (before, scale) = (self.object.place(), self.object.own().scale);
        let position = self.pivot_mode.of(before.position, bounds);
        self.object = self.object.moved_to(&Transform { position, rotation: Quat::IDENTITY }).with_scale(ONE);
        let to_local = Matrix::of(&self.object).inverse();
        if self.keep_position {
            self.object = self.object.moved_to(&before).with_scale(scale);
        }
        to_local
    }

    fn join(
        &mut self,
        filters: &[&MeshFilter],
        to_local: &Matrix,
        carried: Carried,
        mut progress: Option<&mut CombineProgress>,
        warn: &mut dyn FnMut(&str),
    ) -> Option<Mesh> {
        let mut mesh = Mesh::default();
        let mut begins_at: HashMap<usize, i32> = HashMap::new();
        for (material, entries) in self.mesh_entries.clone() {
            let mut triangles = vec![];
            for (place, MaterialMeshInfo { filter, sub_mesh }) in entries.iter().enumerate() {
                if let Some(progress) = &mut progress {
                    let share = place as f32 / entries.len() as f32;
                    progress(self, &format!("Combining submesh for material {material}..."), share);
                }
                if self.is_cancelled {
                    return None;
                }
                let first = mesh.vertices.len() as i32;
                let first = *begins_at.entry(*filter).or_insert_with(|| {
                    self.take_in(&mut mesh, filters[*filter], to_local, carried, warn);
                    first
                });
                triangles.extend(filters[*filter].mesh.triangles[*sub_mesh].iter().map(|corner| corner + first));
            }
            mesh.triangles.push(triangles);
        }
        Some(mesh)
    }

    fn take_in(
        &self,
        mesh: &mut Mesh,
        filter: &MeshFilter,
        to_local: &Matrix,
        carried: Carried,
        warn: &mut dyn FnMut(&str),
    ) {
        let MeshFilter { name, object, mesh: own, .. } = filter;
        let count = own.vertices.len();
        let mut missing = |what: &str, dummies: &str| {
            warn(&format!(
                "Object {name} has mesh with no vertex {what}, and some other objects have them. \
                 Dummy {dummies} been added"
            ));
        };
        let turned = |way: Vec3| self.object.turned_back(object.turned(way));
        let place = to_local.multiply(&Matrix::of(object));
        mesh.vertices.extend(own.vertices.iter().map(|vertex| place.multiply_point_3x4(*vertex)));
        if carried.normals {
            let normals = or_dummies(&own.normals, count, || missing("normals", "normals have"));
            mesh.normals.extend(normals.into_iter().map(turned));
        }
        if carried.tangents {
            const DUMMY: Vec4 = [0.0, 0.0, 0.0, 1.0];
            let is_missing = own.tangents.is_empty();
            let tangents = or_dummies(&own.tangents, count, || missing("tangents", "tangents have"));
            let tangents = tangents.into_iter().map(|own| if is_missing { DUMMY } else { own });
            mesh.tangents.extend(tangents.map(|own| with_its_side(own, turned)));
        }
        if carried.colors {
            let colors = or_dummies(&own.colors32, count, || missing("colors", "colors have"));
            mesh.colors32.extend(colors.into_iter().map(through_floats));
        }
        if carried.uv {
            mesh.uv.extend(or_dummies(&own.uv, count, || missing("mapping (uv)", "mapping has")));
        }
        if carried.uv2 {
            mesh.uv2.extend(or_dummies(&own.uv2, count, || missing("mapping (uv2)", "mapping has")));
        }
    }
}
