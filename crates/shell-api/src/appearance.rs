use crate::canvas::hex;
use crate::ux::{self, Colour};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Fill,
    Border,
    Text,
    Line,
}

impl Group {
    pub fn key(self) -> &'static str {
        match self {
            Group::Fill => "fill",
            Group::Border => "border",
            Group::Text => "text",
            Group::Line => "line",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Picker {
    pub group: Group,
    pub hsv: [f32; 3],
    pub code: String,
}

impl Picker {
    pub fn new(group: Group, colour: Colour) -> Self {
        Picker { group, hsv: ux::to_hsv(colour), code: hex(colour) }
    }

    pub fn colour(&self) -> Colour {
        ux::from_hsv(self.hsv[0], self.hsv[1], self.hsv[2])
    }
}
