#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TextInfoDebugTool {
    pub show_characters: bool,
    pub show_words: bool,
    pub show_links: bool,
    pub show_lines: bool,
    pub show_mesh_bounds: bool,
    pub show_text_bounds: bool,
    pub object_stats: String,
}
