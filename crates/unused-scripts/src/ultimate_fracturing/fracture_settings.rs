#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FractureSettings {
    pub generate_islands: bool,
    pub generate_chunk_connection_info: bool,
    pub chunk_island_connection_max_distance: f32,
    pub cap_precision_fix: f32,
    pub invert_cap_normals: bool,
    pub splits_world_space: bool,
    pub split_regularly: bool,
    pub split_probability: [f32; 3],
    pub split_size_variation: f32,
    pub split_variation: [f32; 3],
    pub split_mapping_tile: [f32; 2],
}

impl Default for FractureSettings {
    fn default() -> Self {
        Self {
            generate_islands: true,
            generate_chunk_connection_info: true,
            chunk_island_connection_max_distance: 0.02,
            cap_precision_fix: 0.0,
            invert_cap_normals: false,
            splits_world_space: true,
            split_regularly: false,
            split_probability: [0.3333; 3],
            split_size_variation: 0.0,
            split_variation: [0.6; 3],
            split_mapping_tile: [1.0; 2],
        }
    }
}
