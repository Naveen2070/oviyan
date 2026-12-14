/// One display list and where it goes in the picture.
#[derive(Debug, Clone, Copy)]
pub struct Part<'a> {
    pub list: &'a [u8],
    pub x: f32,
    pub y: f32,
    /// Clip the part to this width and height, from its own origin.
    pub clip: Option<(f32, f32)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    /// The family the lists were measured with; the viewer's fonts decide the glyphs.
    pub font_family: String,
    /// Starts every clip id, so several SVGs inlined in one page do not collide.
    pub id_prefix: String,
    /// Picture size in logical pixels; by default the header size of the first part.
    pub size: Option<(f32, f32)>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            font_family: "sans-serif".into(),
            id_prefix: "oviyan".into(),
            size: None,
        }
    }
}
