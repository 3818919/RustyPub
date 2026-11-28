use image::{
    codecs::bmp::BmpDecoder, imageops, DynamicImage, ImageDecoder, ImageFormat, RgbaImage,
};
use pelite::{resources::Name, PeFile};
use std::{
    collections::{BTreeSet, HashMap},
    io::Cursor,
    path::Path,
    sync::Arc,
};

struct Sheet {
    bytes: Vec<u8>,
    ids: BTreeSet<u32>,
}

impl Sheet {
    fn load(path: &Path) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
        let pe = PeFile::from_bytes(&bytes).map_err(|error| error.to_string())?;
        let resources = pe.resources().map_err(|error| error.to_string())?;
        let root = resources.root().map_err(|error| error.to_string())?;
        let directory = root
            .get_dir(Name::Id(2))
            .map_err(|error| error.to_string())?;
        let ids = directory
            .id_entries()
            .filter_map(|entry| match entry.name() {
                Ok(Name::Id(id)) => Some(id),
                _ => None,
            })
            .collect();
        Ok(Self { bytes, ids })
    }

    fn bitmap(&self, file: u32, id: u32) -> Option<RgbaImage> {
        let pe = PeFile::from_bytes(&self.bytes).ok()?;
        let resources = pe.resources().ok()?;
        let dib = resources.find_resource(&[Name::Id(2), Name::Id(id)]).ok()?;
        decode_bitmap(file, dib)
    }
}

/**
 * Wraps an EGF bitmap in a BMP file header so the decoder reads pixel rows
 * after the masks and palette. Applies the game's transparency keys.
 */
fn decode_bitmap(file: u32, dib: &[u8]) -> Option<RgbaImage> {
    let read_u32 = |offset| {
        Some(u32::from_le_bytes(
            dib.get(offset..offset + 4)?.try_into().ok()?,
        ))
    };
    let header = read_u32(0)?;
    let (depth_offset, palette_entry) = if header == 12 { (10, 3) } else { (14, 4) };
    let depth = u16::from_le_bytes(dib.get(depth_offset..depth_offset + 2)?.try_into().ok()?);
    let compression = if header >= 20 { read_u32(16)? } else { 0 };
    let masks = match (header, compression) {
        (40, 3) => 12,
        (40, 6) => 16,
        _ => 0,
    };
    let colors_used = if header >= 36 { read_u32(32)? } else { 0 };
    let colors = if colors_used == 0 && depth <= 8 {
        1 << depth
    } else {
        colors_used
    };
    let pixel_offset = header
        .checked_add(masks)?
        .checked_add(colors.checked_mul(palette_entry)?)?;
    if pixel_offset as usize > dib.len() {
        return None;
    }

    let file_size = u32::try_from(dib.len()).ok()?.checked_add(14)?;
    let mut bmp = Vec::with_capacity(file_size as usize);
    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&file_size.to_le_bytes());
    bmp.extend_from_slice(&[0; 4]);
    bmp.extend_from_slice(&pixel_offset.checked_add(14)?.to_le_bytes());
    bmp.extend_from_slice(dib);
    let mut decoder = BmpDecoder::new(Cursor::new(bmp)).ok()?;
    decoder.set_limits(limits()).ok()?;
    let mut pixels = DynamicImage::from_decoder(decoder).ok()?.into_rgba8();
    let red_key = matches!(file, 15 | 16) && pixels.pixels().any(|pixel| pixel.0[..3] == [8, 0, 0]);
    let key = [if red_key { 8 } else { 0 }, 0, 0];
    for pixel in pixels.pixels_mut() {
        pixel.0[3] = if pixel.0[..3] == key { 0 } else { 255 };
    }
    Some(pixels)
}

fn limits() -> image::io::Limits {
    let mut limits = image::io::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(96 * 1024 * 1024);
    limits
}

#[derive(Default)]
pub struct Graphics {
    sheets: HashMap<u32, Sheet>,
    overrides: HashMap<(u32, u32), std::path::PathBuf>,
    thumbnails: HashMap<(u32, u32), Option<Arc<[u8]>>>,
    pub errors: Vec<String>,
    pub generation: u64,
}

impl Graphics {
    pub fn empty(generation: u64) -> Self {
        Self {
            generation,
            ..Self::default()
        }
    }
    pub fn load(folder: &Path, generation: u64) -> Self {
        let mut graphics = Self {
            generation,
            ..Self::default()
        };
        for file in 8..=25 {
            if file == 22 {
                continue;
            }
            let path = folder.join(format!("gfx{file:03}.egf"));
            match Sheet::load(&path) {
                Ok(sheet) => {
                    graphics.sheets.insert(file, sheet);
                }
                Err(error) => graphics.errors.push(format!("gfx{file:03}.egf · {error}")),
            }
            if let Ok(entries) = std::fs::read_dir(folder.join(format!("gfx{file:03}"))) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path
                        .extension()
                        .is_some_and(|extension| extension.eq_ignore_ascii_case("png"))
                    {
                        if let Some(id) = path
                            .file_stem()
                            .and_then(|stem| stem.to_str()?.parse().ok())
                        {
                            graphics.overrides.insert((file, id), path);
                        }
                    }
                }
            }
        }
        graphics
    }

    pub fn files(&self) -> usize {
        self.sheets.len()
            + self
                .overrides
                .keys()
                .map(|(file, _)| *file)
                .filter(|file| !self.sheets.contains_key(file))
                .collect::<BTreeSet<_>>()
                .len()
    }

    pub fn index(&self) -> HashMap<u32, Vec<u32>> {
        let mut all: HashMap<_, _> = self
            .sheets
            .iter()
            .map(|(&file, sheet)| (file, sheet.ids.clone()))
            .collect();
        for &(file, id) in self.overrides.keys() {
            all.entry(file).or_default().insert(id);
        }
        all.into_iter()
            .map(|(file, ids)| (file, ids.into_iter().collect()))
            .collect()
    }

    fn bitmap(&self, file: u32, id: u32) -> Option<RgbaImage> {
        if let Some(path) = self.overrides.get(&(file, id)) {
            if let Ok(mut reader) = image::io::Reader::open(path) {
                reader.limits(limits());
                if let Ok(image) = reader.decode() {
                    return Some(image.into_rgba8());
                }
            }
        }
        self.sheets.get(&file)?.bitmap(file, id)
    }

    pub fn png(&mut self, file: u32, id: u32) -> Option<Arc<[u8]>> {
        if let Some(cached) = self.thumbnails.get(&(file, id)) {
            return cached.clone();
        }
        let png = self.bitmap(file, id).and_then(encode_png);
        if self.thumbnails.len() >= 1024 {
            self.thumbnails.clear();
        }
        self.thumbnails.insert((file, id), png.clone());
        png
    }

    pub fn walking(
        &self,
        item_type: u32,
        gender: u32,
        id: u32,
        offhand: u32,
        frame: u32,
    ) -> Option<Arc<[u8]>> {
        let equipment = match item_type {
            10 => Equipment {
                weapon: id,
                shield: offhand,
                ..Equipment::default()
            },
            11 => Equipment {
                shield: id,
                ..Equipment::default()
            },
            12 => Equipment {
                armor: id,
                ..Equipment::default()
            },
            13 => Equipment {
                hat: id,
                ..Equipment::default()
            },
            14 => Equipment {
                boots: id,
                ..Equipment::default()
            },
            _ => return None,
        };
        self.walking_frame(equipment, gender, frame)
            .and_then(encode_png)
    }

    fn equipment_frame(
        &self,
        file: u32,
        id: u32,
        stride: u32,
        step: u32,
        gender: u32,
    ) -> Option<RgbaImage> {
        let resource = id
            .checked_sub(1)?
            .checked_mul(stride)?
            .checked_add(100 + step)?;
        self.bitmap(file + 1 - gender, resource)
    }

    /**
     * Composes a down-right walking frame using the client renderer's offsets
     * and layer order. Face masks and black-pixel cleanup apply
     * to the foreground before it is drawn over the rear equipment layers.
     */
    fn walking_frame(&self, equipment: Equipment, gender: u32, frame: u32) -> Option<RgbaImage> {
        if frame > 3 || gender > 1 {
            return None;
        }
        let skin = self.bitmap(8, 102)?;
        let (width, height) = (26, 61);
        let start_x = (gender * 8 + frame) * width;
        if start_x + width > skin.width() || height > skin.height() {
            return None;
        }

        let mut behind = RgbaImage::new(100, 100);
        let mut foreground = RgbaImage::new(100, 100);
        let male = i64::from(gender);
        let walk_step = frame + 3;
        let hat_mode = HatMode::for_graphic(equipment.hat);
        let back = matches!(equipment.shield, 10 | 11 | 14..=16 | 18 | 19 | 27..=31);
        let draw_equipment = |canvas: &mut RgbaImage, file, id, stride, step, x, y| {
            if let Some(layer) = self.equipment_frame(file, id, stride, step, gender) {
                centered(canvas, &layer, x, y);
            }
        };

        if back {
            draw_equipment(&mut behind, 19, equipment.shield, 50, 1, male, 33 - male);
        }
        draw_equipment(
            &mut behind,
            17,
            equipment.weapon,
            100,
            walk_step,
            -9 + male,
            43 - male,
        );

        let draw_hair = |canvas: &mut RgbaImage, resource| {
            if let Some(layer) = self.bitmap(10 - gender, resource) {
                centered(canvas, &layer, -1 + male, 36 - male);
            }
        };
        if hat_mode != HatMode::HideHair {
            draw_hair(&mut behind, 101);
        }

        let skin_frame = imageops::crop_imm(&skin, start_x, 0, width, height).to_image();
        centered(&mut foreground, &skin_frame, 0, 50);
        draw_equipment(
            &mut foreground,
            11,
            equipment.boots,
            40,
            walk_step,
            male,
            71 - male * 2,
        );
        draw_equipment(
            &mut foreground,
            13,
            equipment.armor,
            50,
            walk_step,
            male,
            46 - male,
        );

        let draw_hat = |canvas: &mut RgbaImage| {
            draw_equipment(canvas, 15, equipment.hat, 10, 1, male, 23 - male);
        };
        if hat_mode == HatMode::FaceMask {
            if let Some(mask) = self.equipment_frame(15, equipment.hat, 10, 2, gender) {
                erase_mask(&mut foreground, &mask, male, 23 - male);
            }
            draw_hat(&mut foreground);
        }
        if hat_mode != HatMode::HideHair {
            draw_hair(&mut foreground, 102);
        }
        if hat_mode != HatMode::FaceMask {
            draw_hat(&mut foreground);
        }
        if !back {
            let pet_offset = if matches!(equipment.shield, 26 | 99..=104) {
                6
            } else {
                0
            };
            draw_equipment(
                &mut foreground,
                19,
                equipment.shield,
                50,
                walk_step,
                -5 + male,
                54 - male + pet_offset,
            );
        }

        for pixel in foreground.pixels_mut() {
            if pixel.0[..3] == [0, 0, 0] {
                pixel.0[3] = 0;
            }
        }
        imageops::overlay(&mut behind, &foreground, 0, 0);
        Some(behind)
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Equipment {
    weapon: u32,
    shield: u32,
    armor: u32,
    hat: u32,
    boots: u32,
}

#[derive(PartialEq)]
enum HatMode {
    Standard,
    FaceMask,
    HideHair,
}

impl HatMode {
    /**
     * Uses the client renderer's headgear classifications.
     * Face masks erase selected pixels. Hair-hiding hats suppress both hair layers.
     */
    fn for_graphic(id: u32) -> Self {
        match id {
            7..=15 | 32 | 33 | 48 | 50 => Self::FaceMask,
            16..=21
            | 25
            | 26
            | 28
            | 30
            | 31
            | 34..=38
            | 40
            | 41
            | 44
            | 46
            | 47
            | 55
            | 67
            | 70
            | 71
            | 80
            | 83
            | 87..=90
            | 92
            | 95
            | 101
            | 103
            | 108
            | 111
            | 112
            | 114..=116
            | 208..=210 => Self::HideHair,
            _ => Self::Standard,
        }
    }
}

fn erase_mask(canvas: &mut RgbaImage, mask: &RgbaImage, x: i64, y: i64) {
    let left = 50 + x - i64::from(mask.width() / 2);
    let top = y - i64::from(mask.height() / 2);
    for (x, y, pixel) in mask.enumerate_pixels() {
        let x = left + i64::from(x);
        let y = top + i64::from(y);
        if pixel[3] != 0 && (0..100).contains(&x) && (0..100).contains(&y) {
            let target = canvas.get_pixel_mut(x as u32, y as u32);
            target[3] = ((u16::from(target[3]) * u16::from(255 - pixel[3]) + 127) / 255) as u8;
        }
    }
}

fn centered(canvas: &mut RgbaImage, layer: &RgbaImage, x: i64, y: i64) {
    imageops::overlay(
        canvas,
        layer,
        50 + x - i64::from(layer.width() / 2),
        y - i64::from(layer.height() / 2),
    );
}

fn encode_png(pixels: RgbaImage) -> Option<Arc<[u8]>> {
    let mut output = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(pixels)
        .write_to(&mut output, ImageFormat::Png)
        .ok()?;
    Some(output.into_inner().into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgb565_rows_start_after_the_color_masks() {
        let mut dib = vec![0; 40];
        for (offset, value) in [
            (0, 40_u32),
            (4, 2),
            (8, 2),
            (12, 0x0010_0001),
            (16, 3),
            (20, 8),
        ] {
            dib[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        for mask in [0xf800_u32, 0x07e0, 0x001f] {
            dib.extend_from_slice(&mask.to_le_bytes());
        }
        dib.extend_from_slice(&[0xe0, 0x07, 0x1f, 0, 0, 0, 0, 0xf8]);
        let image = decode_bitmap(21, &dib).unwrap();
        assert_eq!(
            image.as_raw(),
            &[0, 0, 0, 0, 255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255,]
        );
    }

    #[test]
    fn external_gfx_decodes_previews() {
        let Some(directory) = std::env::var_os("RUSTYPUB_TEST_GFX_DIR") else {
            return;
        };
        let mut gfx = Graphics::load(Path::new(&directory), 1);
        let decoded = gfx
            .index()
            .into_iter()
            .any(|(file, ids)| ids.into_iter().any(|id| gfx.png(file, id).is_some()));
        assert!(
            decoded,
            "No graphics decoded from {directory:?}. {:?}",
            gfx.errors
        );
    }

    /**
     * Compares previews from the reference graphics directory with RGBA
     * checksums recorded from the client bitmap and walking-frame renderers.
     */
    #[test]
    fn reference_previews_match_client() {
        let Some(directory) = std::env::var_os("RUSTYPUB_REFERENCE_GFX_DIR") else {
            return;
        };
        let mut gfx = Graphics::load(Path::new(&directory), 1);
        assert_eq!(gfx.files(), 17, "{:?}", gfx.errors);
        let index = gfx.index();
        for (file, id, checksum) in [
            (21, 101, 0xd1c808b3),
            (21, 141, 0xd315425b),
            (21, 181, 0xcbbd3a43),
            (21, 461, 0x69584902),
            (13, 703, 0x590fd178),
            (13, 704, 0x74fac685),
        ] {
            let pixels = gfx.bitmap(file, id).unwrap();
            assert_eq!(
                crc32fast::hash(pixels.as_raw()),
                checksum,
                "bitmap {file}/{id}"
            );
        }
        for (gender, equipment, checksums) in [
            (
                1,
                Equipment {
                    armor: 13,
                    ..Equipment::default()
                },
                [0xb7d36ff5, 0x549c100f, 0x4421a3b9, 0xb5030bad],
            ),
            (
                0,
                Equipment {
                    armor: 13,
                    ..Equipment::default()
                },
                [0xb9d020c9, 0x479fae1b, 0x11ca98da, 0xfa892a08],
            ),
            (
                1,
                Equipment {
                    hat: 7,
                    ..Equipment::default()
                },
                [0xf0ff053a, 0xecf03e1a, 0xea0cdce5, 0xac12eae9],
            ),
            (
                1,
                Equipment {
                    hat: 16,
                    ..Equipment::default()
                },
                [0xbea17f7f, 0xa2ae445f, 0xbf4cb433, 0xe24c90ac],
            ),
            (
                0,
                Equipment {
                    weapon: 1,
                    shield: 10,
                    ..Equipment::default()
                },
                [0xa39caa3a, 0xff7088dc, 0x189ba909, 0x02c29176],
            ),
            (
                1,
                Equipment {
                    boots: 1,
                    ..Equipment::default()
                },
                [0x3b15f191, 0x697d87fe, 0xac538684, 0x26725965],
            ),
            (
                1,
                Equipment {
                    shield: 26,
                    ..Equipment::default()
                },
                [0x51e0d6cc, 0x8d292436, 0xd76cbad5, 0x3f5c3825],
            ),
        ] {
            for (frame, checksum) in checksums.into_iter().enumerate() {
                let pixels = gfx.walking_frame(equipment, gender, frame as u32).unwrap();
                assert_eq!(
                    crc32fast::hash(pixels.as_raw()),
                    checksum,
                    "gender {gender}, {equipment:?}, frame {frame}"
                );
            }
        }
        for id in [102, 369] {
            assert!(gfx.png(23, id).is_some(), "item {id}");
        }
        for (file, id) in [(21, 101), (21, 105), (25, 101), (8, 102)] {
            assert!(index[&file].contains(&id));
            assert!(gfx.png(file, id).is_some(), "resource {file}/{id}");
        }
        for (item_type, file) in [(10, 17), (11, 19), (12, 13), (13, 15), (14, 11)] {
            let resource = if item_type == 13 { 101 } else { 103 };
            assert!(
                gfx.png(file, resource).is_some(),
                "equipment {file}/{resource}"
            );
            for gender in 0..=1 {
                for frame in 0..=3 {
                    assert!(gfx.walking(item_type, gender, 1, 0, frame).is_some());
                }
            }
            assert_ne!(
                gfx.walking(item_type, 1, 0, 0, 0),
                gfx.walking(item_type, 1, 1, 0, 0)
            );
        }
    }
}
