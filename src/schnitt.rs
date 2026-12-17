//! Gemeinsame Schnittgeometrie vor der Elementteilung, in Metern.
use crate::{
    fem::{norm, Punkt},
    polygon::dot,
    system::{einheit, kreuz, minus, plus, R},
};
use std::collections::BTreeMap;
type Linie = [Punkt; 2];
const EPS: f64 = 1e-8;
fn ort([a, b]: Linie, t: f64) -> Punkt {
    plus(a, minus(b, a).map(|v| t * v))
}
fn kreuzung(l: Linie, r: Linie) -> Option<Punkt> {
    if (0..3).any(|i| {
        l[0][i].min(l[1][i]) > r[0][i].max(r[1][i]) + EPS
            || r[0][i].min(r[1][i]) > l[0][i].max(l[1][i]) + EPS
    }) {
        return None;
    }
    let u = minus(l[1], l[0]);
    let v = minus(r[1], r[0]);
    let n = kreuz(u, v);
    let d = dot(n, n);
    if d <= 1e-20 * dot(u, u) * dot(v, v) {
        return None;
    }
    let w = minus(r[0], l[0]);
    let a = dot(kreuz(w, v), n) / d;
    let b = dot(kreuz(w, u), n) / d;
    let p = ort(l, a.clamp(0., 1.));
    let q = ort(r, b.clamp(0., 1.));
    (norm(minus(p, q)) < EPS).then_some(p)
}
struct Ebene<'a> {
    id: &'a String,
    o: Punkt,
    n: Punkt,
    min: Punkt,
    max: Punkt,
}
impl Ebene<'_> {
    fn h(&self, p: Punkt) -> f64 {
        dot(minus(p, self.o), self.n)
    }
    fn nahe(&self, p: Punkt) -> bool {
        (0..3).all(|j| p[j] >= self.min[j] - EPS && p[j] <= self.max[j] + EPS)
    }
    fn schnitt(&self, l: Linie) -> Option<Punkt> {
        let [a, b] = l.map(|p| self.h(p));
        if a.abs() < EPS || b.abs() < EPS || a * b >= 0. {
            return None;
        }
        let p = ort(l, a / (a - b));
        self.nahe(p).then_some(p)
    }
}
pub fn sammeln(
    ringe: &BTreeMap<&String, Vec<Vec<Punkt>>>,
    kanten: &[(&String, Punkt, Punkt)],
    anker: &mut Vec<Punkt>,
) -> R<Vec<Linie>> {
    let mut ebenen = vec![];
    for (&id, r) in ringe {
        let o = r[0][0];
        let n = r[0]
            .windows(2)
            .map(|q| kreuz(minus(q[0], o), minus(q[1], o)))
            .fold([0.; 3], plus);
        if norm(n) < EPS {
            return Err(format!("{id} · Ebene nicht definiert"));
        }
        let min = std::array::from_fn(|i| r[0].iter().map(|p| p[i]).fold(f64::INFINITY, f64::min));
        let max =
            std::array::from_fn(|i| r[0].iter().map(|p| p[i]).fold(f64::NEG_INFINITY, f64::max));
        ebenen.push(Ebene {
            id,
            o,
            n: einheit(n),
            min,
            max,
        });
    }
    let mut linien = Vec::new();
    if kanten.len() > 12000 {
        return Err("Zu viele Schnittkanten".into());
    }
    for (i, &(id, a, b)) in kanten.iter().enumerate() {
        let l = [a, b];
        for &(j, c, d) in &kanten[..i] {
            if id != j {
                if let Some(p) = kreuzung(l, [c, d]) {
                    anker.push(p)
                }
            }
        }
        for e in &ebenen {
            if id != e.id {
                if let Some(p) = e.schnitt(l) {
                    anker.push(p)
                }
            }
        }
        if !ringe.contains_key(id) {
            linien.push(l)
        }
        if anker.len() > 100000 {
            return Err("Zu viele Schnittpunkte".into());
        }
    }
    // Die Randdurchstöße begrenzen jede Schnittgerade. Erst beim Einfügen
    // entscheidet der jeweilige Außen- und Innenrand über die gültigen Intervalle.
    for (i, a) in ebenen.iter().enumerate() {
        for b in &ebenen[..i] {
            let d = kreuz(a.n, b.n);
            if norm(d) < EPS
                || (0..3).any(|k| a.min[k] > b.max[k] + EPS || b.min[k] > a.max[k] + EPS)
            {
                continue;
            }
            let mut treffer: Vec<_> = anker
                .iter()
                .copied()
                .filter(|&p| a.nahe(p) && b.nahe(p) && a.h(p).abs() < EPS && b.h(p).abs() < EPS)
                .collect();
            treffer.sort_by(|x, y| dot(*x, d).total_cmp(&dot(*y, d)));
            if let (Some(&x), Some(&y)) = (treffer.first(), treffer.last()) {
                if norm(minus(y, x)) > EPS {
                    let l = [x, y];
                    for e in &ebenen {
                        if let Some(p) = e.schnitt(l) {
                            anker.push(p)
                        }
                    }
                    for &(id, u, v) in kanten {
                        if !ringe.contains_key(id) {
                            if let Some(p) = kreuzung(l, [u, v]) {
                                anker.push(p)
                            }
                        }
                    }
                    linien.push(l);
                }
            }
            if linien.len() > 12000 || anker.len() > 100000 {
                return Err("Schnittnetz zu groß".into());
            }
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    anker.retain(|p| seen.insert(p.map(|x| (x * 1e9).round() as i64)));
    Ok(linien)
}
