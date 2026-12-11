//! Núcleo do Oliveira Wedding: leitura de ARW (JPEG embutido) e listagem de pasta.
pub mod xmp;
use rawler::decoders::RawDecodeParams;
use rawler::rawsource::RawSource;
use rayon::prelude::*;
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct PhotoInfo {
    pub path: String,
    pub file_name: String,
    pub width: u32,
    pub height: u32,
    pub camera: String,
    pub iso: Option<u32>,
    pub shutter: Option<String>,
    pub fnumber: Option<String>,
    pub taken_at: Option<String>,
}

/// Lista arquivos .arw da pasta (não recursivo), ordenados por nome.
pub fn list_arw(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().map_or(false, |x| x.eq_ignore_ascii_case("arw")))
        .collect();
    v.sort();
    Ok(v)
}

/// Extrai o maior JPEG embutido (preview/thumbnail) sem revelar o RAW.
pub fn extract_preview_jpeg(path: &Path) -> Result<Vec<u8>, String> {
    let src = RawSource::new(path).map_err(|e| e.to_string())?;
    let dec = rawler::get_decoder(&src).map_err(|e| e.to_string())?;
    let params = RawDecodeParams::default();
    let img = dec
        .preview_image(&src, &params)
        .ok()
        .flatten()
        .or_else(|| dec.thumbnail_image(&src, &params).ok().flatten())
        .ok_or("sem preview embutido")?;
    let mut out = Vec::new();
    img.write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 85))
        .map_err(|e| e.to_string())?;
    Ok(out)
}

pub fn read_info(path: &Path) -> Result<PhotoInfo, String> {
    let src = RawSource::new(path).map_err(|e| e.to_string())?;
    let dec = rawler::get_decoder(&src).map_err(|e| e.to_string())?;
    let md = dec
        .raw_metadata(&src, &RawDecodeParams::default())
        .map_err(|e| e.to_string())?;
    Ok(PhotoInfo {
        path: path.to_string_lossy().into(),
        file_name: path.file_name().unwrap_or_default().to_string_lossy().into(),
        width: 0,
        height: 0,
        camera: format!("{} {}", md.make, md.model),
        iso: md.exif.iso_speed_ratings.map(|v| v as u32),
        shutter: md.exif.exposure_time.map(|r| format!("{}/{}", r.n, r.d)),
        fnumber: md.exif.fnumber.map(|r| format!("{:.1}", r.n as f32 / r.d as f32)),
        taken_at: md.exif.date_time_original.clone(),
    })
}

/// Lê metadados de todos os ARW em paralelo.
pub fn scan_folder(dir: &Path) -> std::io::Result<Vec<PhotoInfo>> {
    Ok(list_arw(dir)?
        .par_iter()
        .filter_map(|p| read_info(p).ok())
        .collect())
}
