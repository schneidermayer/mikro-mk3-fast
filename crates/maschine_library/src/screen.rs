const HEADER_HI: [u8; 9] = [0xe0, 0x00, 0x00, 0x00, 0x00, 0x80, 0x00, 0x02, 0x00];
const HEADER_LO: [u8; 9] = [0xe0, 0x00, 0x00, 0x02, 0x00, 0x80, 0x00, 0x02, 0x00];

pub struct Screen {
    buffer: [u8; 512],
}

impl Default for Screen {
    fn default() -> Self {
        Self {
            buffer: [0xff; 512],
        }
    }
}

impl Screen {
    pub fn reset(&mut self) {
        self.buffer.fill(0xff);
    }

    pub fn set(&mut self, row: usize, column: usize, lit: bool) {
        let byte = &mut self.buffer[row / 8 * 128 + column];
        let mask = 1 << (row % 8);
        if lit {
            *byte &= !mask;
        } else {
            *byte |= mask;
        }
    }

    pub fn reports(&self) -> [[u8; 265]; 2] {
        let mut reports = [[0; 265]; 2];
        reports[0][..9].copy_from_slice(&HEADER_HI);
        reports[0][9..].copy_from_slice(&self.buffer[..256]);
        reports[1][..9].copy_from_slice(&HEADER_LO);
        reports[1][9..].copy_from_slice(&self.buffer[256..]);
        reports
    }
}
