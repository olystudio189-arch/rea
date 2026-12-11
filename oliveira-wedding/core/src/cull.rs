//! Culling por regras clássicas (sem IA ainda): agrupa parecidas, marca borradas e exposição ruim.
//! Todos os limiares são palpites a ajustar com fotos reais.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize)]
pub struct CullInput {
    pub path: String,
    pub taken_at: Option<String>,
    pub sharp: f32,
    pub mean: f32,
    pub dhash: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct CullResult {
    pub path: String,
    pub group: usize,
    pub group_size: usize,
    pub is_best: bool,
    pub blurry: bool,
    /// "dark" | "bright" | null
    pub exposure: Option<String>,
    pub score: f32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Params {
    pub max_hamming: u32,
    pub max_gap_secs: i64,
    pub blur_ratio: f32,
}
impl Default for Params {
    fn default() -> Self { Params { max_hamming: 12, max_gap_secs: 30, blur_ratio: 0.4 } }
}

/// "2024:05:11 14:03:09" -> segundos aproximados (só para diferença entre fotos).
fn secs(s: &Option<String>) -> Option<i64> {
    let s = s.as_ref()?;
    let n: Vec<i64> = s.split(|c: char| !c.is_ascii_digit()).filter(|x| !x.is_empty()).filter_map(|x| x.parse().ok()).collect();
    if n.len() < 6 { return None; }
    Some((((n[0] * 12 + n[1]) * 31 + n[2]) * 24 + n[3]) * 3600 + n[4] * 60 + n[5])
}

pub fn run(items: &[CullInput], p: &Params) -> Vec<CullResult> {
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_by(|&a, &b| (secs(&items[a].taken_at), &items[a].path).cmp(&(secs(&items[b].taken_at), &items[b].path)));
    let hashes: Vec<u64> = items.iter().map(|i| u64::from_str_radix(&i.dhash, 16).unwrap_or(0)).collect();

    let mut sharps: Vec<f32> = items.iter().map(|i| i.sharp).collect();
    sharps.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let median = sharps.get(sharps.len() / 2).copied().unwrap_or(0.0);

    // Agrupamento em cadeia: cada foto compara com a anterior (por horário).
    let mut groups: Vec<Vec<usize>> = vec![];
    for &i in &order {
        let joins = groups.last().and_then(|g| g.last()).map_or(false, |&j| {
            let close = (hashes[i] ^ hashes[j]).count_ones() <= p.max_hamming;
            let gap_ok = match (secs(&items[i].taken_at), secs(&items[j].taken_at)) {
                (Some(a), Some(b)) => (a - b).abs() <= p.max_gap_secs,
                _ => true,
            };
            close && gap_ok
        });
        if joins { groups.last_mut().unwrap().push(i) } else { groups.push(vec![i]) }
    }

    let mut out: Vec<Option<CullResult>> = vec![None; items.len()];
    for (gi, g) in groups.iter().enumerate() {
        let gmax = g.iter().map(|&i| items[i].sharp).fold(0.0f32, f32::max).max(1e-3);
        let scores: Vec<f32> = g.iter().map(|&i| {
            let expo = 1.0 - ((items[i].mean - 118.0).abs() / 118.0).min(1.0);
            0.7 * (items[i].sharp / gmax) + 0.3 * expo
        }).collect();
        let best = scores.iter().enumerate().max_by(|a, b| a.1.partial_cmp(b.1).unwrap()).map(|x| x.0).unwrap_or(0);
        for (k, &i) in g.iter().enumerate() {
            let m = items[i].mean;
            out[i] = Some(CullResult {
                path: items[i].path.clone(),
                group: gi,
                group_size: g.len(),
                is_best: k == best,
                blurry: items[i].sharp < p.blur_ratio * median,
                exposure: if m < 45.0 { Some("dark".into()) } else if m > 215.0 { Some("bright".into()) } else { None },
                score: scores[k],
            });
        }
    }
    out.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn it(path: &str, t: &str, sharp: f32, hash: &str) -> CullInput {
        CullInput { path: path.into(), taken_at: Some(t.into()), sharp, mean: 120.0, dhash: hash.into() }
    }
    #[test]
    fn groups_and_best() {
        let r = run(&[
            it("a", "2024:01:01 10:00:00", 100.0, "00000000000000ff"),
            it("b", "2024:01:01 10:00:02", 300.0, "00000000000000fe"),
            it("c", "2024:01:01 10:05:00", 200.0, "ffffffff00000000"),
        ], &Params::default());
        let a = r.iter().find(|x| x.path == "a").unwrap();
        let b = r.iter().find(|x| x.path == "b").unwrap();
        let c = r.iter().find(|x| x.path == "c").unwrap();
        assert_eq!(a.group, b.group);
        assert_ne!(a.group, c.group);
        assert!(b.is_best && !a.is_best && c.is_best);
    }
    #[test]
    fn blur_flag() {
        let r = run(&[
            it("a", "2024:01:01 10:00:00", 500.0, "0000000000000000"),
            it("b", "2024:01:01 11:00:00", 480.0, "ffffffffffffffff"),
            it("c", "2024:01:01 12:00:00", 20.0, "f0f0f0f0f0f0f0f0"),
        ], &Params::default());
        assert!(r.iter().find(|x| x.path == "c").unwrap().blurry);
        assert!(!r.iter().find(|x| x.path == "a").unwrap().blurry);
    }
}
