//! Escrita de sidecar XMP (estrelas, rótulo de cor, flag) ao lado do RAW.
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default)]
pub struct Decision {
    /// 0..=5
    pub rating: Option<u8>,
    /// "Red", "Yellow", "Green", "Blue", "Purple" (nomes que o Lightroom usa)
    pub label: Option<String>,
    /// 1 = escolhida, -1 = rejeitada, 0 = nenhuma (palpite: xmpDM:pick, a validar no Lightroom)
    pub pick: Option<i8>,
}

pub fn sidecar_path(raw: &Path) -> PathBuf {
    raw.with_extension("xmp")
}

fn attrs(d: &Decision) -> Vec<(&'static str, String)> {
    let mut v = vec![];
    if let Some(r) = d.rating { v.push(("xmp:Rating", r.min(5).to_string())); }
    if let Some(l) = &d.label { v.push(("xmp:Label", l.clone())); }
    if let Some(p) = d.pick { v.push(("xmpDM:pick", p.to_string())); }
    v
}

fn set_attr(tag: &str, name: &str, val: &str) -> String {
    let needle = format!("{name}=\"");
    if let Some(i) = tag.find(&needle) {
        let s = i + needle.len();
        let e = tag[s..].find('"').map_or(tag.len(), |x| s + x);
        format!("{}{}{}", &tag[..s], val, &tag[e..])
    } else {
        let end = tag.rfind("/>").or_else(|| tag.rfind('>')).unwrap_or(tag.len());
        format!("{} {name}=\"{val}\"{}", tag[..end].trim_end(), &tag[end..])
    }
}

/// Gera um XMP novo ou atualiza o existente preservando o resto (ex.: ajustes crs:*).
pub fn render(existing: Option<&str>, d: &Decision) -> String {
    let a = attrs(d);
    if let Some(x) = existing {
        if let Some(start) = x.find("<rdf:Description") {
            let end = x[start..].find('>').map(|e| start + e + 1).unwrap_or(x.len());
            let mut tag = x[start..end].to_string();
            for (n, v) in &a { tag = set_attr(&tag, n, v); }
            for (ns, uri) in [("xmlns:xmp", "http://ns.adobe.com/xap/1.0/"), ("xmlns:xmpDM", "http://ns.adobe.com/xmp/1.0/DynamicMedia/")] {
                if !tag.contains(ns) { tag = set_attr(&tag, ns, uri); }
            }
            return format!("{}{}{}", &x[..start], tag, &x[end..]);
        }
    }
    let body: String = a.iter().map(|(n, v)| format!("\n   {n}=\"{v}\"")).collect();
    format!(
        "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n  <rdf:Description rdf:about=\"\"\n   xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\"\n   xmlns:xmpDM=\"http://ns.adobe.com/xmp/1.0/DynamicMedia/\"{body}/>\n </rdf:RDF>\n</x:xmpmeta>\n"
    )
}

pub fn write_decision(raw: &Path, d: &Decision) -> std::io::Result<()> {
    let p = sidecar_path(raw);
    let existing = std::fs::read_to_string(&p).ok();
    std::fs::write(p, render(existing.as_deref(), d))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn new_file() {
        let s = render(None, &Decision { rating: Some(4), label: Some("Green".into()), pick: Some(1) });
        assert!(s.contains("xmp:Rating=\"4\"") && s.contains("xmp:Label=\"Green\"") && s.contains("xmpDM:pick=\"1\""));
    }
    #[test]
    fn update_preserves() {
        let old = "<x:xmpmeta><rdf:RDF><rdf:Description rdf:about=\"\" xmp:Rating=\"1\" crs:Exposure2012=\"+0.50\"/></rdf:RDF></x:xmpmeta>";
        let s = render(Some(old), &Decision { rating: Some(5), ..Default::default() });
        assert!(s.contains("xmp:Rating=\"5\"") && s.contains("crs:Exposure2012=\"+0.50\""));
        assert!(!s.contains("xmp:Rating=\"1\""));
    }
}

/// Lê estrelas/rótulo/flag de um sidecar existente (para mostrar marcas de sessões anteriores).
pub fn read_decision(raw: &Path) -> Option<Decision> {
    let x = std::fs::read_to_string(sidecar_path(raw)).ok()?;
    let get = |name: &str| -> Option<String> {
        let n = format!("{name}=\"");
        let s = x.find(&n)? + n.len();
        Some(x[s..s + x[s..].find('"')?].to_string())
    };
    Some(Decision {
        rating: get("xmp:Rating").and_then(|v| v.parse().ok()),
        label: get("xmp:Label"),
        pick: get("xmpDM:pick").and_then(|v| v.parse().ok()),
    })
}
