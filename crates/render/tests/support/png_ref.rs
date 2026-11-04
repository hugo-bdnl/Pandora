//! Lecture des PNG de référence CA-60 avec la crate `png` : RGBA 8 bits uniquement, tout autre format est une erreur.

pub struct Rgba8 {
    pub size: [u32; 2],
    pub rgba: Vec<u8>,
}

pub fn decode_rgba8(bytes: &[u8]) -> Result<Rgba8, String> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .map_err(|e| e.to_string())?;
    let info = reader.info();
    if (info.color_type, info.bit_depth) != (png::ColorType::Rgba, png::BitDepth::Eight) {
        return Err(format!(
            "seul RGBA 8 bits est géré ({:?}, {:?})",
            info.color_type, info.bit_depth
        ));
    }
    let size = [info.width, info.height];
    let mut rgba = vec![0u8; reader.output_buffer_size().ok_or("taille de tampon")?];
    let frame = reader.next_frame(&mut rgba).map_err(|e| e.to_string())?;
    rgba.truncate(frame.buffer_size());
    Ok(Rgba8 { size, rgba })
}
