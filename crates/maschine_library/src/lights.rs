use crate::controls::Buttons;
use num_derive::FromPrimitive;

#[derive(FromPrimitive, Debug, Clone, Copy, PartialEq)]
pub enum Brightness {
    Off = 0x00,
    Dim = 0x7c,
    Normal = 0x7e,
    Bright = 0x7f,
}

#[derive(FromPrimitive, Debug, Clone, Copy, PartialEq)]
pub enum PadColors {
    Off = 0,
    Red = 1,
    Orange = 2,
    LightOrange = 3,
    WarmYellow = 4,
    Yellow = 5,
    Lime = 6,
    Green = 7,
    Mint = 8,
    Cyan = 9,
    Turquoise = 10,
    Blue = 11,
    Plum = 12,
    Violet = 13,
    Purple = 14,
    Magenta = 15,
    Fuchsia = 16,
    White = 17,
}

pub struct Lights {
    status: [u8; 80],
}

impl Default for Lights {
    fn default() -> Self {
        Self { status: [0; 80] }
    }
}

impl Lights {
    pub fn reset(&mut self) {
        self.status.fill(0);
    }

    pub fn get_button(&self, id: Buttons) -> Brightness {
        num_traits::FromPrimitive::from_u8(self.status[id as usize]).unwrap()
    }

    pub fn set_button(&mut self, id: Buttons, b: Brightness) {
        self.status[id as usize] = b as u8;
    }

    pub fn set_slider(&mut self, id: usize, b: Brightness) {
        self.status[55 + id] = b as u8;
    }

    pub fn set_pad(&mut self, id: usize, color: PadColors, brightness: Brightness) {
        self.status[39 + id] = match brightness {
            Brightness::Off => 0,
            _ => (color as u8) << 2 | (brightness as u8 & 3),
        };
    }

    pub fn get_pad(&self, id: usize) -> (PadColors, Brightness) {
        let value = self.status[39 + id];
        let color = num_traits::FromPrimitive::from_u8(value >> 2).unwrap();
        let brightness = match value & 3 {
            _ if color == PadColors::Off => Brightness::Off,
            2 => Brightness::Normal,
            3 => Brightness::Bright,
            _ => Brightness::Dim,
        };
        (color, brightness)
    }

    pub fn report(&self) -> [u8; 81] {
        let mut report = [0x80; 81];
        report[1..].copy_from_slice(&self.status);
        report
    }
}
