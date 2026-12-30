#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MapWrapper {
    pub map_type: u8,
    pub map_data: Vec<u8>,
}
