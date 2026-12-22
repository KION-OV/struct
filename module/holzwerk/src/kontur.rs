//! Polygonprofil längs X. Schnittpunkte der Grenzflächen zerlegen die Achse
//! in Intervalle konstanter Materialzugehörigkeit, auch bei konkaven Profilen.
use crate::werk::*;
use serde::{Deserialize, Serialize};
pub type P = [f64; 2];
const EPS: f64 = 1e-6;
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Abtrag {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub werkzeug: Option<crate::werkzeug::Werkzeug>,
    pub id: String,
    pub schlitz: bool,
    pub start: V,
    pub mass: V,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kontur {
    pub yz: Vec<P>,
    pub anfang: V,
    pub ende: V,
    pub abtrag: Vec<Abtrag>,
}
fn orient(a: P, b: P, c: P) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}
fn kreuz(a: P, b: P, c: P, d: P) -> bool {
    (0..2).all(|i| a[i].min(b[i]) <= c[i].max(d[i]) + EPS && c[i].min(d[i]) <= a[i].max(b[i]) + EPS)
        && orient(a, b, c) * orient(a, b, d) <= 0.
        && orient(c, d, a) * orient(c, d, b) <= 0.
}
fn innen(poly: &[P], q: P) -> bool {
    let mut drin = false;
    for (a, b) in kanten(poly) {
        if orient(a, b, q).abs() < 1e-9
            && (0..2).all(|i| q[i] >= a[i].min(b[i]) && q[i] <= a[i].max(b[i]))
        {
            return false;
        }
        if (a[1] > q[1]) != (b[1] > q[1])
            && q[0] < a[0] + (b[0] - a[0]) * (q[1] - a[1]) / (b[1] - a[1])
        {
            drin = !drin
        }
    }
    drin
}
fn kanten(p: &[P]) -> impl Iterator<Item = (P, P)> + '_ {
    p.iter().copied().zip(p.iter().copied().cycle().skip(1))
}
impl Teil {
    pub fn profil(&self) -> Vec<P> {
        let [_, b, h] = self.mass;
        if self.form.yz.is_empty() {
            vec![[0., 0.], [b, 0.], [b, h], [0., h]]
        } else {
            self.form.yz.clone()
        }
    }
    pub fn stirn(&self, [y, z]: P) -> [V; 2] {
        let x = |v: V| dot(v, [1., y, z]);
        [
            [x(self.form.anfang), y, z],
            [self.mass[0] - x(self.form.ende), y, z],
        ]
    }
    pub fn form_ok(&self) -> bool {
        let p = self.profil();
        let n = p.len();
        if !(3..=128).contains(&n) || self.form.abtrag.len() > 128 {
            return false;
        }
        if self
            .form
            .anfang
            .iter()
            .chain(&self.form.ende)
            .any(|x| !x.is_finite() || x.abs() > 1e9)
        {
            return false;
        }
        for (i, (a, b)) in kanten(&p).enumerate() {
            let [l, r] = self.stirn(a);
            if !(0. ..=self.mass[1]).contains(&a[0])
                || !(0. ..=self.mass[2]).contains(&a[1])
                || l[0] < -EPS
                || r[0] > self.mass[0] + EPS
                || r[0] - l[0] < EPS
                || orient(a, b, p[(i + 2) % n]).abs() < 1e-9
            {
                return false;
            }
            for (j, (c, d)) in kanten(&p).enumerate().skip(i + 2) {
                if !(i == 0 && j + 1 == n) && kreuz(a, b, c, d) {
                    return false;
                }
            }
        }
        let mut ids = std::collections::BTreeSet::new();
        self.form.abtrag.iter().all(|v| {
            let end = add(v.start, v.mass);
            if v.id.trim().is_empty()
                || !ids.insert(&v.id)
                || !(0..3)
                    .all(|k| v.start[k] >= 0. && v.mass[k] > EPS && end[k] <= self.mass[k] + EPS)
                || !(0..3).any(|k| v.start[k] < EPS || end[k] >= self.mass[k] - EPS)
                || (0..3).all(|k| v.mass[k] >= self.mass[k] - EPS)
            {
                return false;
            }
            let q = add(v.start, mul(v.mass, 0.5));
            let [a, b] = self.stirn([q[1], q[2]]);
            innen(&p, [q[1], q[2]]) && end[0] > a[0] && v.start[0] < b[0]
        })
    }
    pub fn segmente(&self, a: &Achse) -> Vec<(f64, f64)> {
        if !self.geometrie() || !a.ok() {
            return vec![];
        }
        let p = self.lokal(a.start);
        let d = self.lokal_richtung(unit(a.richtung).unwrap());
        let poly = self.profil();
        let mut cuts = vec![];
        let mut plane = |x: f64, y: f64| {
            if y.abs() > 1e-12 {
                cuts.push(-x / y)
            }
        };
        for (i, r) in [self.form.anfang, self.form.ende].into_iter().enumerate() {
            let sign = if i == 0 { 1. } else { -1. };
            plane(
                p[0] - i as f64 * self.mass[0] - sign * dot(r, [1., p[1], p[2]]),
                d[0] - sign * dot(r, [0., d[1], d[2]]),
            );
        }
        for (u, v) in kanten(&poly) {
            plane(
                orient(u, v, [p[1], p[2]]),
                (v[0] - u[0]) * d[2] - (v[1] - u[1]) * d[1],
            );
        }
        for r in &self.form.abtrag {
            for k in 0..3 {
                plane(p[k] - r.start[k], d[k]);
                plane(p[k] - r.start[k] - r.mass[k], d[k]);
            }
        }
        cuts.sort_by(f64::total_cmp);
        let mut out: Vec<(f64, f64)> = vec![];
        for w in cuts.windows(2) {
            let (l, h) = (w[0], w[1]);
            if h - l < EPS {
                continue;
            }
            let q = add(p, mul(d, (l + h) * 0.5));
            let yz = [q[1], q[2]];
            let [x, y] = self.stirn(yz);
            if q[0] <= x[0]
                || q[0] >= y[0]
                || !innen(&poly, yz)
                || self
                    .form
                    .abtrag
                    .iter()
                    .any(|r| (0..3).all(|k| q[k] >= r.start[k] && q[k] <= r.start[k] + r.mass[k]))
            {
                continue;
            }
            if let Some(last) = out.last_mut() {
                if (last.1 - l).abs() < EPS {
                    last.1 = h;
                    continue;
                }
            }
            out.push((l, h));
        }
        out
    }
    pub fn schnitt(&self, a: &Achse) -> Option<(f64, f64, Achse)> {
        let spans = self.segmente(a);
        let lo = spans.first()?.0;
        let hi = spans.last()?.1;
        let d = self.lokal_richtung(unit(a.richtung)?);
        Some((
            lo,
            hi,
            Achse {
                start: add(self.lokal(a.start), mul(d, lo)),
                richtung: d,
                laenge: hi - lo,
                durchmesser: a.durchmesser,
            },
        ))
    }
    pub fn bohrbar(&self, b: &Bohrung) -> bool {
        let a = &b.achse;
        let spans = self.segmente(&b_global(self, a));
        let Some((lo, hi)) = spans.first() else {
            return false;
        };
        if lo.abs() > EPS {
            return false;
        }
        if b.sack {
            a.laenge < hi - EPS
        } else {
            a.laenge + EPS >= spans.last().unwrap().1
        }
    }
    pub fn vorschlag(&self, a: &Achse) -> Option<(Achse, bool)> {
        let (lo, hi, mut b) = self.schnitt(a)?;
        if lo >= -EPS && hi <= a.laenge + EPS {
            return Some((b, false));
        }
        if lo < -EPS && hi <= a.laenge + EPS {
            b.start = b.ende();
            b.richtung = mul(b.richtung, -1.);
            b.laenge = hi;
        } else if lo >= -EPS && hi > a.laenge + EPS {
            b.laenge = a.laenge - lo;
        } else {
            return None;
        }
        self.bohrbar(&Bohrung {
            sack: true,
            achse: b.clone(),
            ..Default::default()
        })
        .then_some((b, true))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn schraegprofil_mit_schlitz_und_sackloch() {
        let mut t = Teil {
            mass: [120., 50., 50.],
            lage_bestaetigt: true,
            ..Default::default()
        };
        t.form.yz = vec![[0., 0.], [50., 0.], [50., 30.], [30., 50.], [0., 50.]];
        t.form.anfang = [0., 0.5, 0.];
        t.form.abtrag.push(Abtrag {
            werkzeug: None,
            id: "S".into(),
            schlitz: true,
            start: [0., 20., 0.],
            mass: [70., 10., 50.],
        });
        t.form.abtrag.push(Abtrag {
            werkzeug: None,
            id: "A".into(),
            schlitz: false,
            start: [90., 0., 0.],
            mass: [30., 10., 20.],
        });
        let mut a = Achse {
            start: [50., 0., 10.],
            richtung: [0., 1., 0.],
            laenge: 50.,
            durchmesser: 8.,
        };
        assert_eq!(t.segmente(&a), [(0., 20.), (30., 50.)]);
        a.start[0] = 100.;
        assert_eq!(t.segmente(&a), [(10., 50.)]);
        a.laenge = 33.;
        let (b, sack) = t.vorschlag(&a).unwrap();
        assert!(sack);
        assert_eq!(b.laenge, 23.);
        let mut bohrung = Bohrung {
            sack,
            achse: b,
            ..Default::default()
        };
        assert!(t.bohrbar(&bohrung));
        bohrung.achse.laenge = 40.;
        assert!(!t.bohrbar(&bohrung));
        a.start = [0., 40., 10.];
        a.richtung = [1., 0., 0.];
        assert_eq!(t.segmente(&a), [(20., 120.)]);
        a.start[2] = 45.;
        assert!(t.segmente(&a).is_empty());
        t.form.yz.swap(0, 1);
        assert!(!t.form_ok());
    }
}
