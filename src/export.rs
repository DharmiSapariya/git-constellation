//! PNG and SVG export, and the `render` command's engine.
pub(crate) mod gif_loop;
use crate::anim::Timeline;

use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::{Arc, OnceLock};

use crate::art::{ArtOptions, compose, labels::drawn_labels};
use crate::model::Activity;
use crate::theme::Theme;
use crate::{Options, SkyError, plan_sky};

/// No output side may be larger than this many pixels.
pub const MAX_SIDE: u32 = 8000;

/// Why an image could not be made.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ExportError {
    #[error("the SVG could not be read: {0}")]
    Parse(String),
    #[error(
        "the image would be {width} x {height} pixels; each side must be between 1 and {MAX_SIDE}"
    )]
    BadSize { width: u64, height: u64 },
    #[error("the scale must be a positive number, not {0}")]
    BadScale(String),
    #[error(
        "GIF at {width} x {height} with {frames} frames exceeds 60 million pixel-frames; lower --scale"
    )]
    GifBudget {
        width: u32,
        height: u32,
        frames: usize,
    },
    #[error("the GIF could not be written: {0}")]
    Gif(String),
    #[error("the PNG could not be written: {0}")]
    Encode(String),
}

impl From<ExportError> for SkyError {
    fn from(error: ExportError) -> Self {
        SkyError::Export(error.to_string())
    }
}

/// The system fonts, loaded once (loading them is slow). Without them text would not be drawn.
static FONTS: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();

fn font_database() -> Arc<usvg::fontdb::Database> {
    FONTS
        .get_or_init(|| {
            let mut database = usvg::fontdb::Database::new();
            database.load_system_fonts();
            for data in [
                include_bytes!("../assets/fonts/Spectral-MediumItalic.ttf").as_slice(),
                include_bytes!("../assets/fonts/Inter-500.ttf").as_slice(),
                include_bytes!("../assets/fonts/Inter-600.ttf").as_slice(),
            ] {
                database.load_font_data(data.to_vec());
            }
            Arc::new(database)
        })
        .clone()
}

fn svg_options() -> usvg::Options<'static> {
    usvg::Options {
        fontdb: font_database(),
        ..usvg::Options::default()
    }
}

/// Draw `region` (`x, y, width, height` of the SVG's own coordinates; `None` for all of it)
/// at `scale` into a premultiplied RGBA pixmap.
fn pixmap(
    svg: &str,
    region: Option<(f64, f64, f64, f64)>,
    scale: f32,
) -> Result<tiny_skia::Pixmap, ExportError> {
    if !scale.is_finite() || scale <= 0.0 {
        return Err(ExportError::BadScale(scale.to_string()));
    }
    let tree = usvg::Tree::from_str(svg, &svg_options())
        .map_err(|error| ExportError::Parse(error.to_string()))?;
    let size = tree.size();
    let (x, y, width, height) =
        region.unwrap_or((0.0, 0.0, f64::from(size.width()), f64::from(size.height())));
    let (w, h) = dimensions(width, height, scale)?;
    let mut pixmap = tiny_skia::Pixmap::new(w, h).ok_or(ExportError::BadSize {
        width: w as u64,
        height: h as u64,
    })?;
    let transform =
        tiny_skia::Transform::from_scale(scale, scale).pre_translate(-(x as f32), -(y as f32));
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    Ok(pixmap)
}

pub(crate) fn dimensions(width: f64, height: f64, scale: f32) -> Result<(u32, u32), ExportError> {
    if !scale.is_finite() || scale <= 0.0 {
        return Err(ExportError::BadScale(scale.to_string()));
    }
    let (w, h) = (
        (width * f64::from(scale)).round(),
        (height * f64::from(scale)).round(),
    );
    let max = f64::from(MAX_SIDE);
    if !(1.0..=max).contains(&w) || !(1.0..=max).contains(&h) {
        return Err(ExportError::BadSize {
            width: w as u64,
            height: h as u64,
        });
    }
    Ok((w as u32, h as u32))
}

fn rasterize(
    svg: &str,
    region: Option<(f64, f64, f64, f64)>,
    scale: f32,
) -> Result<Vec<u8>, ExportError> {
    pixmap(svg, region, scale)?
        .encode_png()
        .map_err(|error| ExportError::Encode(error.to_string()))
}

/// Rasterize SVG text to a PNG at the given scale (1.0 keeps the SVG's size).
/// Text is drawn with the system fonts.
pub fn svg_to_png(svg: &str, scale: f32) -> Result<Vec<u8>, ExportError> {
    rasterize(svg, None, scale)
}

/// Rasterize only a rectangle of the SVG (`x`, `y`, `width`, `height` in its own
/// coordinates), zoomed by `scale`. For close-up review pictures.
pub fn svg_to_png_region(
    svg: &str,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    scale: f32,
) -> Result<Vec<u8>, ExportError> {
    rasterize(svg, Some((x, y, width, height)), scale)
}

/// The output file type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Svg,
    Png,
    Gif,
}

impl Format {
    pub fn extension(self) -> &'static str {
        match self {
            Format::Svg => "svg",
            Format::Png => "png",
            Format::Gif => "gif",
        }
    }
}

impl FromStr for Format {
    type Err = SkyError;

    fn from_str(text: &str) -> Result<Self, SkyError> {
        match text.trim().to_lowercase().as_str() {
            "svg" => Ok(Format::Svg),
            "png" => Ok(Format::Png),
            "gif" => Ok(Format::Gif),
            other => Err(SkyError::InvalidOption(format!(
                "unknown format `{other}`. Choose svg, png or gif."
            ))),
        }
    }
}

/// Everything the `render` command needs.
#[derive(Debug, Clone)]
pub struct RenderRequest<'a> {
    pub from_file: &'a Path,
    pub out: Option<&'a Path>,
    pub format: Format,
    pub scale: f32,
    pub grain: bool,
    pub options: &'a Options,
}

/// The finished sky as SVG text.
pub fn render_svg(activity: &Activity, options: &Options, grain: bool) -> Result<String, SkyError> {
    let scene = prepare(activity, options, grain, !options.static_mode)?;
    Ok(if options.static_mode {
        scene.reference
    } else {
        scene.playback()
    })
}

fn prepare(
    activity: &Activity,
    options: &Options,
    grain: bool,
    motion: bool,
) -> Result<Timeline, SkyError> {
    let (model, layout) = plan_sky(activity, options)?;
    let theme = Theme::for_options(options);
    let art = ArtOptions {
        grain: grain || options.paper_grain,
        faces: options.faces,
        ..ArtOptions::default()
    };
    let (reference, _, extras) = compose(&model, &layout, &theme, &art, options.labels, true);
    let reference = crate::typography::outline(&reference)?;
    let reference = if (options.width, options.height) == (1200, 600) {
        reference
    } else {
        reference.replacen(
            r#"width="1200" height="600" role="img""#,
            &format!(
                r#"width="{}" height="{}" role="img""#,
                options.width, options.height
            ),
            1,
        )
    };
    if !motion {
        return Ok(Timeline::still(reference));
    }
    let labels = drawn_labels(&layout.labels, options.labels)
        .iter()
        .map(|l| l.rect)
        .collect::<Vec<_>>();
    Timeline::prepare(reference, &model, &layout, &theme, &labels, &extras)
}

/// Render SVG, PNG, or GIF bytes. Raster outputs respect the requested scale.
pub fn render_bytes(
    activity: &Activity,
    options: &Options,
    format: Format,
    scale: f32,
    grain: bool,
) -> Result<Vec<u8>, SkyError> {
    match format {
        Format::Svg => Ok(render_svg(activity, options, grain)?.into_bytes()),
        Format::Png => Ok(svg_to_png(
            &prepare(activity, options, grain, false)?.reference,
            scale,
        )?),
        Format::Gif => {
            let size = dimensions(options.width.into(), options.height.into(), scale)?;
            let frames = gif_loop::validate(size, options.static_mode)?;
            let scene = prepare(activity, options, grain, !options.static_mode)?;
            Ok(gif_loop::encode(&scene, size, scale, frames)?)
        }
    }
}

/// Read the activity file, render, write the result. Returns where it went.
pub fn render_file(request: &RenderRequest) -> Result<PathBuf, SkyError> {
    let activity = crate::files::load(request.from_file)?;
    let bytes = render_bytes(
        &activity,
        request.options,
        request.format,
        request.scale,
        request.grain,
    )?;
    let out = request.out.map_or_else(
        || PathBuf::from(format!("constellation.{}", request.format.extension())),
        Path::to_path_buf,
    );
    crate::files::write(&out, &bytes)
}

/// Lay several same-sized PNGs out in a grid (left to right, top to bottom),
/// for side-by-side review pictures.
pub fn contact_sheet(images: &[Vec<u8>], columns: usize) -> Result<Vec<u8>, ExportError> {
    let bad = |w: u64, h: u64| ExportError::BadSize {
        width: w,
        height: h,
    };
    if images.is_empty() || columns == 0 {
        return Err(bad(0, 0));
    }
    let pixmaps = images
        .iter()
        .map(|bytes| {
            tiny_skia::Pixmap::decode_png(bytes).map_err(|e| ExportError::Parse(e.to_string()))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let (cell_w, cell_h) = (pixmaps[0].width(), pixmaps[0].height());
    let rows = images.len().div_ceil(columns);
    let (width, height) = (
        u64::from(cell_w) * columns as u64,
        u64::from(cell_h) * rows as u64,
    );
    if width > u64::from(MAX_SIDE) || height > u64::from(MAX_SIDE) {
        return Err(bad(width, height));
    }
    let mut sheet =
        tiny_skia::Pixmap::new(width as u32, height as u32).ok_or_else(|| bad(width, height))?;
    for (i, pixmap) in pixmaps.iter().enumerate() {
        let (x, y) = ((i % columns) as u32 * cell_w, (i / columns) as u32 * cell_h);
        sheet.draw_pixmap(
            x as i32,
            y as i32,
            pixmap.as_ref(),
            &tiny_skia::PixmapPaint::default(),
            tiny_skia::Transform::identity(),
            None,
        );
    }
    sheet
        .encode_png()
        .map_err(|e| ExportError::Encode(e.to_string()))
}

#[cfg(test)]
mod ma2_review {
    use super::*;
    #[test]
    fn outlined_labels_survive_sampled_raster_frames() {
        let a = Activity::from_json(include_str!("../tests/fixtures/medium.json")).unwrap();
        let scene = prepare(&a, &Options::default(), false, true).unwrap();
        let expected = scene.reference.matches("data-font-size=").count();
        for seconds in [0.5, 3., 12.] {
            let frame = scene.frame(seconds);
            assert_eq!(frame.matches("data-font-size=").count(), expected);
            assert!(!frame.contains("<text"));
            let png = svg_to_png(&frame, 1.).unwrap();
            if let Ok(root) = std::env::var("MA2_REVIEW_DIR") {
                let root = std::path::Path::new(&root);
                std::fs::create_dir_all(root).unwrap();
                std::fs::write(root.join(format!("frame-{seconds}s.svg")), &frame).unwrap();
                std::fs::write(root.join(format!("frame-{seconds}s.png")), &png).unwrap();
                std::fs::write(
                    root.join(format!("frame-{seconds}s-2x.png")),
                    svg_to_png(&frame, 2.).unwrap(),
                )
                .unwrap();
            }
        }
    }
}
