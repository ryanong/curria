//! The set panel's measurements.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Measures {
    pub padding: f32,
    pub text: f32,
    pub name: f32,
    pub section_name: f32,
    pub section_gap: f32,
    pub picture_height: f32,
    pub tag_line: f32,
    pub row_height: f32,
    pub shape_height: f32,
    pub gap: f32,
    pub tag: f32,
    pub tag_text: f32,
    pub shape: f32,
    pub key: f32,
    pub time: f32,
    pub cross: f32,
}

pub const SET: Measures = Measures {
    padding: 16.0,
    text: 13.0,
    name: 20.0,
    section_name: 14.0,
    section_gap: 8.0,
    picture_height: 44.0,
    tag_line: 3.0,
    row_height: 30.0,
    shape_height: 17.0,
    gap: 6.0,
    tag: 56.0,
    tag_text: 11.0,
    shape: 46.0,
    key: 30.0,
    time: 34.0,
    cross: 24.0,
};
