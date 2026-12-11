//! Núcleo do Oliveira Wedding: leitura de ARW (JPEG embutido) e listagem de pasta.
pub mod xmp;
pub mod cull;
use rawler::decoders::RawDecodeParams;
use rawler::rawsource::RawSource;
use serde::{Deserialize, Serialize};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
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


fn analysis_key(path: &Path) -> String {
    let md = std::fs::metadata(path).ok();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    path.hash(&mut h);
    md.as_ref().map(|m| m.len()).hash(&mut h);
    md.and_then(|m| m.modified().ok()).hash(&mut h);
    format!("v1-{:016x}", h.finish())
}

fn laplacian_variance(g: &image::GrayImage) -> f32 {
    let (w, h) = (g.width() as usize, g.height() as usize);
    if w < 3 || h < 3 { return 0.0; }
    let d = g.as_raw();
    let (mut sum, mut sum2, mut n) = (0f64, 0f64, 0f64);
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let c = d[y * w + x] as i32;
            let l = 4 * c - d[(y - 1) * w + x] as i32 - d[(y + 1) * w + x] as i32 - d[y * w + x - 1] as i32 - d[y * w + x + 1] as i32;
            let l = l as f64;
            sum += l; sum2 += l * l; n += 1.0;
        }
    }
    let m = sum / n;
    (sum2 / n - m * m) as f32
}

fn dhash(g: &image::GrayImage) -> u64 {
    let s = image::imageops::resize(g, 9, 8, image::imageops::FilterType::Triangle);
    let mut bits = 0u64;
    for y in 0..8 {
        for x in 0..8 {
            bits <<= 1;
            if s.get_pixel(x, y)[0] > s.get_pixel(x + 1, y)[0] { bits |= 1; }
        }
    }
    bits
}

/// Resultado da análise de uma foto: metadados, métricas de qualidade e miniatura.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Analysis {
    pub info: PhotoInfo,
    /// Variância do Laplaciano (maior = mais nítida), medida numa versão de 800 px.
    pub sharp: f32,
    /// Brilho médio 0..255.
    pub mean: f32,
    /// Hash perceptual de 64 bits, em hexadecimal.
    pub dhash: String,
}

/// Uma única decodificação do preview gera miniatura + métricas. Usa cache em disco.
pub fn analyze(path: &Path, cache_dir: &Path) -> Result<(Analysis, Vec<u8>), String> {
    let key = analysis_key(path);
    let (cj, cp) = (cache_dir.join(format!("{key}.json")), cache_dir.join(format!("{key}.jpg")));
    if let (Ok(j), Ok(t)) = (std::fs::read(&cj), std::fs::read(&cp)) {
        if let Ok(a) = serde_json::from_slice::<Analysis>(&j) { return Ok((a, t)); }
    }
    let src = RawSource::new(path).map_err(|e| e.to_string())?;
    let dec = rawler::get_decoder(&src).map_err(|e| e.to_string())?;
    let params = RawDecodeParams::default();
    let img = dec
        .preview_image(&src, &params)
        .ok()
        .flatten()
        .or_else(|| dec.thumbnail_image(&src, &params).ok().flatten())
        .ok_or("sem preview embutido")?;
    let mut info = read_info_with(&*dec, &src, path)?;
    info.width = img.width();
    info.height = img.height();

    let gray = img.to_luma8();
    let small = if gray.width() > 800 {
        let nh = (gray.height() as f32 * 800.0 / gray.width() as f32).max(1.0) as u32;
        image::imageops::resize(&gray, 800, nh, image::imageops::FilterType::Triangle)
    } else { gray };
    let mean = small.as_raw().iter().map(|&v| v as f64).sum::<f64>() / small.as_raw().len().max(1) as f64;
    let analysis = Analysis { info, sharp: laplacian_variance(&small), mean: mean as f32, dhash: format!("{:016x}", dhash(&small)) };

    let th = img.thumbnail(480, 480).to_rgb8();
    let mut jpg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 78)
        .encode_image(&th)
        .map_err(|e| e.to_string())?;
    let _ = std::fs::create_dir_all(cache_dir);
    let _ = std::fs::write(&cp, &jpg);
    let _ = serde_json::to_vec(&analysis).map(|j| std::fs::write(&cj, j));
    Ok((analysis, jpg))
}

fn read_info_with(dec: &dyn rawler::decoders::Decoder, src: &RawSource, path: &Path) -> Result<PhotoInfo, String> {
    let md = dec.raw_metadata(src, &RawDecodeParams::default()).map_err(|e| e.to_string())?;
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
