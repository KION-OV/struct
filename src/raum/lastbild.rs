//! Stützstellen der Darstellung liegen immer innerhalb der belasteten
//! Nettofläche. Die rechnerische Integration bleibt im Lastmodell.
use super::{stahl::dot, *};
use crate::{
    polygon::{ringe, Rand},
    system::{Last, R},
};
const FARBE: Rgb = [190, 49, 66];

pub(super) fn schneiden(v: &[Punkt], f: impl Fn(Punkt) -> f64) -> Vec<Punkt> {
    let mut neu = vec![];
    for (&a, &b) in v.iter().zip(v.iter().cycle().skip(1)) {
        let (s, t) = (f(a), f(b));
        if s >= 0. {
            neu.push(a)
        }
        if (s >= 0.) != (t >= 0.) {
            neu.push(plus(a, mal(minus(b, a), s / (s - t))))
        }
    }
    neu
}
struct Feld<'a> {
    t: &'a Körper,
    r: Rand,
    xy: [f64; 2],
}
impl<'a> Feld<'a> {
    fn neu(t: &'a Körper) -> R<Self> {
        let r = super::darstellungsrand(&ringe(t)?)?;
        let xy = std::array::from_fn(|j| {
            r.punkte
                .iter()
                .map(|&p| dot(p, r.achsen[j]))
                .fold(f64::INFINITY, f64::min)
        });
        Ok(Self { t, r, xy })
    }
    fn koord(&self, q: Punkt, j: usize) -> f64 {
        dot(q, self.r.achsen[j]) - self.xy[j]
    }
    fn oben(&self, q: Punkt, seite: f64) -> Punkt {
        plus(q, mal(self.r.achsen[2], self.t.b * 0.5 * seite))
    }
    fn pfeile(
        &self,
        z: &mut Szene,
        id: u32,
        v: Punkt,
        hoehe: Option<[f64; 2]>,
        modell: Option<&crate::lastmodelle::Ergebnis>,
    ) -> R<()> {
        // Raster in der lokalen Ebene, mindestens ein Punkt je angeschnittener Zone.
        let mut liste = vec![];
        let kanten = modell.map_or(0, |m| m.grenzen.len());
        let mut summen = vec![0usize; kanten + 1];
        for i in 0..=kanten {
            let zone = if i == 0 {
                None
            } else {
                Some(&modell.unwrap().grenzen[i - 1])
            };
            let mut proben = vec![];
            for tri in &self.r.dreiecke {
                let mut poly = tri.map(|k| self.r.punkte[k]).to_vec();
                if let Some([h1, h2]) = hoehe {
                    poly = schneiden(&poly, |p| p[2] - h1);
                    poly = schneiden(&poly, |p| h2 - p[2])
                }
                if let Some(q) = zone {
                    for j in 0..2 {
                        poly = schneiden(&poly, |p| self.koord(p, j) - q.von[j]);
                        poly = schneiden(&poly, |p| q.bis[j] - self.koord(p, j))
                    }
                }
                if poly.len() < 3 {
                    continue;
                }
                if zone.is_some() || hoehe.is_some() {
                    for (&a, &b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
                        let grenze = if let Some(q) = zone {
                            (0..2).any(|j| {
                                [q.von[j], q.bis[j]].iter().any(|&x| {
                                    (self.koord(a, j) - x).abs() < 1e-6
                                        && (self.koord(b, j) - x).abs() < 1e-6
                                })
                            })
                        } else {
                            hoehe.is_some_and(|h| {
                                h.iter()
                                    .any(|&x| (a[2] - x).abs() < 1e-6 && (b[2] - x).abs() < 1e-6)
                            })
                        };
                        if grenze {
                            for s in [-1., 1.] {
                                z.linie(self.oben(a, s), self.oben(b, s), [190, 99, 36], id, 1.8)
                            }
                        }
                    }
                }
                for j in 2..poly.len() {
                    let [a, b, c] = [poly[0], poly[j - 1], poly[j]];
                    let area = norm(kreuz(minus(b, a), minus(c, a)));
                    if area <= 1e-12 {
                        continue;
                    }
                    for w in [
                        [1. / 3.; 3],
                        [0.68, 0.16, 0.16],
                        [0.16, 0.68, 0.16],
                        [0.16, 0.16, 0.68],
                    ] {
                        let p = plus(mal(a, w[0]), plus(mal(b, w[1]), mal(c, w[2])));
                        let innerhalb = |g: &crate::lastmodelle::Zone| {
                            (0..2).all(|j| (g.von[j]..=g.bis[j]).contains(&self.koord(p, j)))
                        };
                        if i == 0 && modell.is_some_and(|m| m.grenzen.iter().any(innerhalb)) {
                            continue;
                        }
                        let (wert, info) = if let (Some(m), Some(g)) = (modell, zone) {
                            let j = usize::from(g.entlang_y);
                            let [v, w] = m.zonen[i - 1];
                            let a = (self.koord(p, j) - g.von[j]) / (g.bis[j] - g.von[j]);
                            let q = v + (w - v) * a;
                            (
                                mal(m.richtung, q),
                                format!(
                                    "{} · Zone {i} · {} · {:.3} m² netto\nXYZ {:.4?} kN/m² · {}",
                                    self.t.id,
                                    g.name,
                                    m.netto[i - 1],
                                    mal(m.richtung, q),
                                    ort(p)
                                ),
                            )
                        } else {
                            (v, String::new())
                        };
                        if norm(wert) > 1e-10 {
                            proben.push((area, p, wert, info))
                        }
                    }
                }
            }
            proben.sort_by(|a, b| b.0.total_cmp(&a.0));
            for (_, p, v, info) in proben {
                if summen[i] >= if i == 0 { 10 } else { 5 } {
                    break;
                }
                if summen[i] > 0
                    && liste
                        .iter()
                        .any(|&q| norm(minus(q, p)) < self.r.netto.sqrt() * 0.16)
                {
                    continue;
                }
                liste.push(p);
                let idx = if info.is_empty() {
                    id
                } else {
                    z.teil(&self.t.id, info, z.objekt(id).and_then(|o| o.ziel))
                };
                z.einheiten.insert(idx, "kN/m²");
                z.marke(p, idx, Some(v), FARBE, "F");
                summen[i] += 1;
            }
        }
        if liste.is_empty() {
            return Err("Keine belastete Nettofläche in der aktuellen Darstellung".into());
        }
        Ok(())
    }
}
impl Szene {
    pub(super) fn flaechenlast(
        &mut self,
        t: &Körper,
        l: &Last,
        id: u32,
        v: Punkt,
        modell: Option<&crate::lastmodelle::Ergebnis>,
    ) -> R<()> {
        Feld::neu(t)?.pfeile(self, id, v, l.gewichtshoehe, modell)
    }
}
