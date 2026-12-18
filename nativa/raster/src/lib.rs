//! DirectWrite masks for the local system fonts loaded by Notas.
use std::{cell::RefCell, collections::HashMap, mem::ManuallyDrop, path::PathBuf};
use windows::{Win32::Graphics::DirectWrite::*, core::HSTRING};
pub struct Mask {
    pub x: i32,
    pub y: i32,
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}
struct Raster {
    factory: IDWriteFactory2,
    faces: HashMap<&'static str, IDWriteFontFace>,
}
thread_local! {
    static RASTER:RefCell<Option<Raster>>=RefCell::new(unsafe{DWriteCreateFactory::<IDWriteFactory2>(DWRITE_FACTORY_TYPE_SHARED)}.ok().map(|factory|Raster{factory,faces:HashMap::new()}));
}
pub fn file(name: &str) -> Option<&'static str> {
    Some(match name {
        "ui" => "segoeui",
        "bold" => "segoeuib",
        "semi" => "seguisb",
        "i" => "segoeuii",
        "bi" => "segoeuiz",
        "mono" => "consola",
        "serif" => "georgia",
        "serif_b" => "georgiab",
        "serif_i" => "georgiai",
        "serif_bi" => "georgiaz",
        "sans" => "arial",
        "sans_b" => "arialbd",
        "sans_i" => "ariali",
        "sans_bi" => "arialbi",
        _ => return None,
    })
}
pub fn mask(name: &str, glyph: u16, em: f32, phase: f32) -> Option<Mask> {
    let file = file(name)?;
    if !(4.0..=192.0).contains(&em) {
        return None;
    }
    RASTER.with(|state| {
        let mut state = state.borrow_mut();
        let Raster { factory, faces } = state.as_mut()?;
        // The path comes from a fixed family map. All COM references and buffers
        // remain live through the synchronous analysis call.
        unsafe {
            if !faces.contains_key(file) {
                let path =
                    PathBuf::from(std::env::var_os("WINDIR")?).join(format!("Fonts/{file}.ttf"));
                let source = factory
                    .CreateFontFileReference(&HSTRING::from(path.as_os_str()), None)
                    .ok()?;
                let face = factory
                    .CreateFontFace(
                        DWRITE_FONT_FACE_TYPE_TRUETYPE,
                        &[Some(source)],
                        0,
                        DWRITE_FONT_SIMULATIONS_NONE,
                    )
                    .ok()?;
                faces.insert(file, face);
            }
            let mut run = DWRITE_GLYPH_RUN {
                fontFace: ManuallyDrop::new(Some(faces.get(file)?.clone())),
                fontEmSize: em,
                glyphCount: 1,
                glyphIndices: &glyph,
                ..Default::default()
            };
            let result = factory.CreateGlyphRunAnalysis(
                &run,
                None,
                DWRITE_RENDERING_MODE_NATURAL,
                DWRITE_MEASURING_MODE_NATURAL,
                DWRITE_GRID_FIT_MODE_ENABLED,
                DWRITE_TEXT_ANTIALIAS_MODE_GRAYSCALE,
                phase,
                0.,
            );
            ManuallyDrop::drop(&mut run.fontFace);
            let result = result.ok()?;
            let texture = DWRITE_TEXTURE_ALIASED_1x1;
            let bounds = result.GetAlphaTextureBounds(texture).ok()?;
            let width = (bounds.right - bounds.left) as usize;
            let height = (bounds.bottom - bounds.top) as usize;
            if width == 0 || height == 0 || width > 384 || height > 384 {
                return None;
            }
            let mut pixels = vec![0; width * height];
            result
                .CreateAlphaTexture(texture, &bounds, &mut pixels)
                .ok()?;
            Some(Mask {
                x: bounds.left,
                y: bounds.top,
                width,
                height,
                pixels,
            })
        }
    })
}
#[test]
fn segoe_mask() {
    let m = mask("ui", 36, 15., 0.).expect("DirectWrite Segoe UI");
    assert!(m.pixels.iter().any(|&v| v > 160));
    assert!(m.pixels.iter().any(|&v| v > 0 && v < 160));
}
