//! The brand mark's texture.

/// The OddEinR logo as a texture, decoded once and kept in the context.
pub fn brand_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let id = egui::Id::unique("oddeinr-brand-texture");
    if let Some(texture) = ctx.data(|data| data.get_temp::<egui::TextureHandle>(id)) {
        return Some(texture);
    }
    let image = image::load_from_memory_with_format(
        include_bytes!("../../../packaging/icons/oddeinr-brand.png"),
        image::ImageFormat::Png,
    )
    .ok()?
    .into_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    let texture = ctx.load_texture(
        "oddeinr-brand",
        egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw()),
        egui::TextureOptions::LINEAR,
    );
    ctx.data_mut(|data| data.insert_temp(id, texture.clone()));
    Some(texture)
}
