//! Desktop sessions (VNC, RDP): screen updates out, keys, pointer and clipboard in, and
//! the framebuffer the window keeps, which updates are drawn into. Pixels are 4 bytes each, in
//! the order blue, green, red, unused, which is what GDK calls `B8g8r8x8`.

/// Bytes per pixel.
pub const BYTES_PER_PIXEL: usize = 4;

/// A rectangle of the remote screen, in pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
}

/// From the session to the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Update {
    /// The remote screen's size; the picture starts black.
    Size {
        width: u16,
        height: u16,
    },
    /// New pixels for a rectangle, row by row.
    Pixels {
        rect: Rect,
        data: Vec<u8>,
    },
    /// A JPEG picture for a rectangle (the Tight encoding), for the window to decode.
    Jpeg {
        rect: Rect,
        data: Vec<u8>,
    },
    /// Copy a rectangle of the screen to `to`'s position.
    Copy {
        to: Rect,
        from: Rect,
    },
    /// The remote pointer's image, with alpha, and its hot spot (`rect.x`, `rect.y`); an empty
    /// rectangle hides the pointer.
    Cursor {
        rect: Rect,
        data: Vec<u8>,
    },
    /// Show the local pointer's usual picture.
    DefaultCursor,
    Bell,
    /// The remote clipboard's text.
    Clipboard(String),
}

/// From the window to the session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input {
    /// A key: its hardware code as GDK gives it (an XKB key code, the Linux input code plus 8;
    /// RDP sends that) and its X keysym (which GDK key values are; VNC sends that).
    Key { code: u32, keysym: u32, down: bool },
    /// The pointer's position on the remote screen and the buttons held (bit 0 left, 1 middle,
    /// 2 right, 3 and 4 wheel up and down, 5 and 6 wheel left and right).
    Pointer { x: u16, y: u16, buttons: u8 },
    /// The local clipboard's text, for the remote one.
    Clipboard(String),
}

/// The remote screen as the window last saw it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Framebuffer {
    pub width: u16,
    pub height: u16,
    pub pixels: Vec<u8>,
}

impl Framebuffer {
    /// Applies a screen update; returns whether the picture changed. Rectangles reaching past
    /// the screen are clipped, and pixel data of the wrong length is ignored.
    pub fn apply(&mut self, update: &Update) -> bool {
        match update {
            Update::Size { width, height } => self.resize(*width, *height),
            Update::Pixels { rect, data } => self.paint(*rect, data),
            Update::Copy { to, from } => self.copy(*to, *from),
            _ => return false,
        }
        true
    }

    /// Bytes from one row to the next.
    pub fn stride(&self) -> usize {
        usize::from(self.width) * BYTES_PER_PIXEL
    }

    fn resize(&mut self, width: u16, height: u16) {
        *self = Framebuffer {
            width,
            height,
            pixels: vec![0; usize::from(width) * usize::from(height) * BYTES_PER_PIXEL],
        };
    }

    fn paint(&mut self, rect: Rect, data: &[u8]) {
        let row = usize::from(rect.width) * BYTES_PER_PIXEL;
        if data.len() != row * usize::from(rect.height) {
            return;
        }
        let rows = data.chunks_exact(row.max(1));
        for (y, source) in (usize::from(rect.y)..).zip(rows) {
            self.put_row((usize::from(rect.x), y), source);
        }
    }

    /// Writes one row of pixels at (`x`, `y`), clipped to the screen.
    fn put_row(&mut self, (x, y): (usize, usize), source: &[u8]) {
        let (width, height) = (usize::from(self.width), usize::from(self.height));
        if y >= height || x >= width {
            return;
        }
        let count = (source.len() / BYTES_PER_PIXEL).min(width - x) * BYTES_PER_PIXEL;
        let start = (y * width + x) * BYTES_PER_PIXEL;
        self.pixels[start..start + count].copy_from_slice(&source[..count]);
    }

    fn copy(&mut self, to: Rect, from: Rect) {
        let rows: Vec<Vec<u8>> = (0..from.height).map(|dy| self.row_of(from, dy)).collect();
        let target = Rect { width: from.width, height: from.height, ..to };
        for (dy, row) in rows.iter().enumerate() {
            self.put_row((usize::from(target.x), usize::from(target.y) + dy), row);
        }
    }

    /// Row `dy` of `rect`, clipped to the screen.
    fn row_of(&self, rect: Rect, dy: u16) -> Vec<u8> {
        let (width, y) = (usize::from(self.width), usize::from(rect.y) + usize::from(dy));
        let x = usize::from(rect.x).min(width);
        if y >= usize::from(self.height) {
            return Vec::new();
        }
        let count = usize::from(rect.width).min(width - x);
        let start = (y * width + x) * BYTES_PER_PIXEL;
        self.pixels[start..start + count * BYTES_PER_PIXEL].to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: u16, y: u16, width: u16, height: u16) -> Rect {
        Rect { x, y, width, height }
    }

    /// The first byte of the pixel at (`x`, `y`).
    fn blue_at(fb: &Framebuffer, x: usize, y: usize) -> u8 {
        fb.pixels[(y * usize::from(fb.width) + x) * BYTES_PER_PIXEL]
    }

    #[test]
    fn pixels_land_where_they_belong_and_are_clipped() {
        let mut fb = Framebuffer::default();
        assert!(fb.apply(&Update::Size { width: 4, height: 3 }));
        assert_eq!((fb.pixels.len(), fb.stride()), (48, 16));
        fb.apply(&Update::Pixels { rect: rect(1, 1, 2, 1), data: vec![7; 8] });
        assert_eq!((blue_at(&fb, 0, 1), blue_at(&fb, 1, 1), blue_at(&fb, 2, 1)), (0, 7, 7));
        fb.apply(&Update::Pixels { rect: rect(3, 2, 2, 2), data: vec![9; 16] });
        assert_eq!(blue_at(&fb, 3, 2), 9);
        fb.apply(&Update::Pixels { rect: rect(0, 0, 2, 2), data: vec![5; 3] });
        assert_eq!(blue_at(&fb, 0, 0), 0);
    }

    #[test]
    fn copies_read_before_they_write() {
        let mut fb = Framebuffer::default();
        fb.apply(&Update::Size { width: 3, height: 1 });
        let data = [1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0].to_vec();
        fb.apply(&Update::Pixels { rect: rect(0, 0, 3, 1), data });
        fb.apply(&Update::Copy { to: rect(1, 0, 2, 1), from: rect(0, 0, 2, 1) });
        assert_eq!((blue_at(&fb, 0, 0), blue_at(&fb, 1, 0), blue_at(&fb, 2, 0)), (1, 1, 2));
        assert!(!fb.apply(&Update::Bell));
    }
}
