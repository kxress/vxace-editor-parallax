// A fog image from Graphics/Fogs, with one copy per map view zoom.

use std::sync::OnceLock;

/// Pixels as premultiplied BGRA, packed as 0xAARRGGBB to match a 32-bit DIB.
pub struct Pixels {
    pub width: usize,
    pub height: usize,
    pub data: Vec<u32>,
}

pub struct FogImage {
    /// Index 0 is the image at 1:1, then 1:2, 1:4 and 1:8.
    zooms: [OnceLock<Pixels>; 4],
}

impl FogImage {
    pub fn load(path: &std::path::Path) -> Result<FogImage, String> {
        let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
        let mut decoder = png::Decoder::new(std::io::BufReader::new(file));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
        let mut buf = vec![0; reader.output_buffer_size()];
        let frame = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
        let (width, height) = (frame.width as usize, frame.height as usize);
        let channels = frame.color_type.samples();
        let data = buf[..frame.buffer_size()]
            .chunks_exact(channels)
            .map(|p| {
                let (r, g, b, a) = match p.len() {
                    1 => (p[0], p[0], p[0], 255),
                    2 => (p[0], p[0], p[0], p[1]),
                    3 => (p[0], p[1], p[2], 255),
                    _ => (p[0], p[1], p[2], p[3]),
                };
                pack(mul(r, a), mul(g, a), mul(b, a), a)
            })
            .collect();
        let image = FogImage { zooms: Default::default() };
        let _ = image.zooms[0].set(Pixels { width, height, data });
        Ok(image)
    }

    /// The image scaled by 1 / 2^zoom, averaging each square of pixels.
    pub fn at_zoom(&self, zoom: usize) -> &Pixels {
        self.zooms[zoom].get_or_init(|| shrink(self.zooms[0].get().unwrap(), 1 << zoom))
    }
}

fn shrink(src: &Pixels, factor: usize) -> Pixels {
    let width = src.width.div_ceil(factor);
    let height = src.height.div_ceil(factor);
    let mut data = Vec::with_capacity(width * height);
    for y in 0..height {
        let rows = y * factor..((y + 1) * factor).min(src.height);
        for x in 0..width {
            let cols = x * factor..((x + 1) * factor).min(src.width);
            let mut sum = [0u32; 4];
            for sy in rows.clone() {
                for &p in &src.data[sy * src.width + cols.start..sy * src.width + cols.end] {
                    for (i, s) in sum.iter_mut().enumerate() {
                        *s += (p >> (8 * i)) & 0xff;
                    }
                }
            }
            let n = (rows.len() * cols.len()) as u32;
            let avg = |i: usize| ((sum[i] + n / 2) / n) as u8;
            data.push(pack(avg(2), avg(1), avg(0), avg(3)));
        }
    }
    Pixels { width, height, data }
}

pub fn pack(r: u8, g: u8, b: u8, a: u8) -> u32 {
    (a as u32) << 24 | (r as u32) << 16 | (g as u32) << 8 | b as u32
}

/// x * y / 255, rounded.
pub fn mul(x: u8, y: u8) -> u8 {
    let t = x as u32 * y as u32 + 128;
    ((t + (t >> 8)) >> 8) as u8
}
