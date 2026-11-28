//! Paints the logo (`src-tauri/icons/icono.svg` and `icono-frente.svg`) to 1024 px PNGs for
//! `pnpm tauri icon`. With resvg, which is already in the tree through `proxy-core`: this way the icon
//! does not depend on a system program that paints SVG (gradients included).
//!
//! `cargo run -p proxy-core --example icono` (from `src-tauri/`).

use std::path::Path;

fn paint(svg: &Path, png: &Path, side: u32) -> Result<(), Box<dyn std::error::Error>> {
    let data = std::fs::read(svg)?;
    let tree = resvg::usvg::Tree::from_data(&data, &resvg::usvg::Options::default())?;
    let mut canvas = tiny_skia::Pixmap::new(side, side).ok_or("empty canvas")?;
    let scale = side as f32 / tree.size().width();
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut canvas.as_mut(),
    );
    // tiny-skia stores the color premultiplied by alpha; PNG wants it unpremultiplied.
    let mut rgba = Vec::with_capacity((side * side * 4) as usize);
    for p in canvas.pixels() {
        let c = p.demultiply();
        rgba.extend_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
    }
    let img = image::RgbaImage::from_raw(side, side, rgba).ok_or("medidas")?;
    img.save(png)?;
    println!("{}", png.display());
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let icons = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../icons");
    paint(
        &icons.join("icono.svg"),
        &icons.join("icono-1024.png"),
        1024,
    )?;
    paint(
        &icons.join("icono-frente.svg"),
        &icons.join("icono-frente-1024.png"),
        1024,
    )?;
    Ok(())
}
