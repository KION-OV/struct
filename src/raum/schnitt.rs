//! Geometrische Schnittkappen geschlossener Volumen. Nur für die Darstellung,
//! nie als Lastfläche, FEM-Querschnitt oder zusätzliche Steifigkeit.
use super::*;
use std::collections::{BTreeMap, BTreeSet};
type Key = (i64, i64);

#[derive(Default)]
struct Kontur {
    punkte: BTreeMap<Key, Punkt>,
    nachbarn: BTreeMap<Key, BTreeSet<Key>>,
}
impl Kontur {
    fn kante(&mut self, a: Punkt, b: Punkt, j: usize) {
        let key = |p: Punkt| {
            (
                (p[(j + 1) % 3] * 1e8).round() as i64,
                (p[(j + 2) % 3] * 1e8).round() as i64,
            )
        };
        let (u, v) = (key(a), key(b));
        if u == v {
            return;
        }
        self.punkte.insert(u, a);
        self.punkte.insert(v, b);
        self.nachbarn.entry(u).or_default().insert(v);
        self.nachbarn.entry(v).or_default().insert(u);
    }
    fn ringe(mut self) -> Option<Vec<Vec<Punkt>>> {
        if self.nachbarn.values().any(|a| a.len() != 2) {
            return None;
        }
        let mut ringe = vec![];
        while let Some((&start, _)) = self.nachbarn.first_key_value() {
            let mut k = start;
            let mut ring = vec![];
            loop {
                let ziel = self.nachbarn.remove(&k)?;
                ring.push(*self.punkte.get(&k)?);
                if let Some(q) = ziel.iter().find(|q| self.nachbarn.contains_key(*q)) {
                    k = *q;
                } else if ziel.contains(&start) {
                    break;
                } else {
                    return None;
                }
            }
            if ring.len() >= 3 {
                ringe.push(ring)
            }
        }
        Some(ringe)
    }
}
fn innen(p: [f64; 2], r: &[[f64; 2]]) -> bool {
    r.iter()
        .zip(r.iter().cycle().skip(1))
        .filter(|&(&[x, y], &[u, v])| {
            (y > p[1]) != (v > p[1]) && p[0] < x + (p[1] - y) * (u - x) / (v - y)
        })
        .count()
        % 2
        == 1
}
fn deckel(ringe: &[Vec<Punkt>], j: usize) -> Option<Vec<[Punkt; 3]>> {
    if ringe.len() > 1000 {
        return None;
    }
    let flach = |p: Punkt| [p[(j + 1) % 3], p[(j + 2) % 3]];
    let r = ringe
        .iter()
        .map(|r| r.iter().copied().map(flach).collect::<Vec<_>>())
        .collect::<Vec<_>>();
    let tiefe = r
        .iter()
        .enumerate()
        .map(|(i, a)| {
            r.iter()
                .enumerate()
                .filter(|(k, b)| *k != i && innen(a[0], b))
                .count()
        })
        .collect::<Vec<_>>();
    let mut faecher = vec![];
    for (i, ring) in ringe.iter().enumerate() {
        if tiefe[i] % 2 == 1 {
            continue;
        }
        let mut punkte = ring.clone();
        let mut loecher = vec![];
        for (k, l) in ringe.iter().enumerate() {
            if tiefe[k] == tiefe[i] + 1 && innen(r[k][0], &r[i]) {
                loecher.push(punkte.len());
                punkte.extend_from_slice(l);
            }
        }
        let xy = punkte.iter().copied().flat_map(flach).collect::<Vec<f64>>();
        let t = earcutr::earcut(&xy, &loecher, 2).ok()?;
        if t.is_empty() {
            return None;
        }
        faecher.extend(
            t.chunks_exact(3)
                .map(|p| [punkte[p[0]], punkte[p[1]], punkte[p[2]]]),
        );
    }
    Some(faecher)
}
impl Szene {
    pub(super) fn kappen(&mut self, s: (usize, f64, bool), stahl: bool) {
        self.schnittkontur(s, stahl, self.flaechen.len())
    }
    pub(super) fn schnittkontur(&mut self, (j, h, rev): (usize, f64, bool), stahl: bool, n: usize) {
        // Bei einer Ecke genau auf der Schnittebene entscheidet die
        // verbleibende Seite. Auf wenige Zehntel µm versetzt abtasten.
        let ebene = h + if rev { 2e-7 } else { -2e-7 };
        let mut netze = BTreeMap::<u32, (Kontur, Rgb)>::new();
        for &(dreieck, rgb, id) in &self.flaechen[..n] {
            if dreieck.iter().all(|p| p[j] >= ebene) || dreieck.iter().all(|p| p[j] < ebene) {
                continue;
            }
            let mut punkte = [None; 2];
            let mut k = 0;
            for (&a, &b) in dreieck.iter().zip(dreieck.iter().cycle().skip(1)) {
                if (a[j] < ebene) == (b[j] < ebene) {
                    continue;
                }
                let mut p = plus(a, mal(minus(b, a), (ebene - a[j]) / (b[j] - a[j])));
                p[j] = h;
                punkte[k] = Some(p);
                k += 1;
            }
            if let [Some(a), Some(b)] = punkte {
                netze
                    .entry(id)
                    .or_insert_with(|| (Kontur::default(), rgb))
                    .0
                    .kante(a, b, j);
            }
        }
        for (id, (kontur, rgb)) in netze {
            let ringe = kontur.ringe();
            let kappe = ringe.as_ref().and_then(|r| deckel(r, j));
            let (Some(ringe), Some(flaechen)) = (ringe, kappe) else {
                self.offen.push(format!(
                    "{} · Schnittkontur nicht eindeutig geschlossen",
                    self.objekt(id).map(|t| t.id.as_str()).unwrap_or("Bauteil")
                ));
                continue;
            };
            let c = if stahl { rgb } else { [247, 200, 138] };
            self.flaechen
                .extend(flaechen.into_iter().map(|t| (t, c, id)));
            if !stahl {
                for r in ringe {
                    for (&a, &b) in r.iter().zip(r.iter().cycle().skip(1)) {
                        self.linie(a, b, [141, 78, 33], id, 1.8);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hohlprofil_im_schnitt_bleibt_hohl() {
        let t=Körper{b:0.2,h:0.2,stahlprofil:Some(serde_json::from_value(serde_json::json!({"form":"RohrWarm","steg_mm":10.,"gurt_mm":0.,"radius_mm":0.,"innenradius_mm":0.})).unwrap()),..Default::default()};
        let mut s = Szene::default();
        s.profil(
            [0.; 3],
            [0., 0., 3.],
            &profil::kontur(&t).unwrap(),
            [23, 45, 67],
            1,
        )
        .unwrap();
        let alt = s.flaechen.len();
        s.kappen((2, 1.5, false), false);
        assert!(s.offen.is_empty());
        let a = s.flaechen[alt..]
            .iter()
            .map(|([x, y, z], _, _)| 0.5 * norm(kreuz(minus(*y, *x), minus(*z, *x))))
            .sum::<f64>();
        let soll = std::f64::consts::PI * (0.1_f64.powi(2) - 0.09_f64.powi(2));
        assert!((a / soll - 1.).abs() < 1e-3, "{a}");
    }
}
