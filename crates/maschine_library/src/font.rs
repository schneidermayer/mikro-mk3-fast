use crate::screen::Screen;

// Digits 0–9, eight columns each.
const DIGITS: [&[u8; 80]; 8] = [
    b"   xxx       xx    xxxx   xxxxx  x     x xxxxxxx  xxxxx  xxxxxxx  xxxxx   xxxxx ",
    b"  x   x      xx  x     x x     x x     x x       x     x       x x     x x     x",
    b" x     x    x x  x     x      x  x     x x       x             x x     x x     x",
    b" x     x  xx  x       x    xxxx  x    xx xxxxxx  x xxx        x   xxxxx  x     x",
    b" x     x      x     x          x  xxxx x       x xx   xx     x   x     x  xxxxxx",
    b" x     x      x   x            x       x       x x     x    x    x     x       x",
    b"  x   x       x  x       x    x        x       x x     x   x     x     x x     x",
    b"   xxx    xxxxxx xxxxxxx  xxxx         x xxxxxx   xxxxx   x       xxxxx   xxxxx ",
];

pub struct Font;

impl Font {
    pub fn write_digit(screen: &mut Screen, y: usize, x: usize, digit: usize, scale: usize) {
        for dy in 0..8 * scale {
            let row = DIGITS[dy / scale];
            for dx in 0..8 * scale {
                screen.set(y + dy, x + dx, row[8 * digit + dx / scale] == b'x');
            }
        }
    }
}
