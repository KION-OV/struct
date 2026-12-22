//! Konsistente, über die Schale beliebig verlaufende Streckenlast.
//! Die Gerade wird an echten Dreieckskanten geschnitten. Auf einer
//! gemeinsamen Kante wird ihre Last genau einer Netzseite zugeordnet.
use crate::{
    fem::{norm, Netz, Punkt},
    polygon::dot,
    system::{kreuz, minus, plus, Körper, Last, R},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Linie {
    pub a: Punkt,
    pub b: Punkt,
    pub faktor_b: f64,
}
impl Default for Linie {
    fn default() -> Self {
        Self {
            a: [0.; 3],
            b: [0.; 3],
            faktor_b: 1.,
        }
    }
}
impl Linie {
    pub fn laenge(&self) -> f64 {
        norm(minus(self.b, self.a))
    }
    pub fn pruefen(&self, l: &Last, k: &Körper) -> R<()> {
        if !k.flaeche
            || l.eigengewicht
            || l.manuelles_gewicht
            || l.punkt.is_some()
            || l.moment.is_some()
            || l.modell.is_some()
            || l.thermisch
        {
            return Err("Freie Streckenlast nur auf einer Schale, getrennt von Einzelkraft, Moment, Eigengewicht und Lastmodell angeben.".into());
        }
        if !self.faktor_b.is_finite()
            || self.faktor_b.abs() > 1e5
            || self
                .a
                .iter()
                .chain(&self.b)
                .any(|x| !x.is_finite() || x.abs() > 1e6)
            || self.laenge() < 1e-6
        {
            return Err(
                "Streckenlast benötigt zwei verschiedene Punkte und einen gültigen Endfaktor."
                    .into(),
            );
        }
        Ok(())
    }
    pub fn betrag(&self) -> f64 {
        self.laenge() * (1. + self.faktor_b) * 0.5
    }
    /// Erstes Moment der Last entlang der Parametrisierung a + t (b-a).
    fn erstes(&self) -> f64 {
        self.laenge() * (1. + 2. * self.faktor_b) / 6.
    }
    fn schneiden(&self, ids: [usize; 3], p: [Punkt; 3]) -> R<Option<Schnitt>> {
        let e = minus(p[1], p[0]);
        let f = minus(p[2], p[0]);
        let n = kreuz(e, f);
        let fl = norm(n);
        if !fl.is_finite() || fl <= 1e-14 {
            return Err("Entartete Dreiecksfläche unter der Streckenlast.".into());
        }
        let bary = |x: Punkt| -> R<[f64; 3]> {
            let d = minus(x, p[0]);
            if dot(d, n).abs() > 1e-7 * fl {
                return Err("Streckenlast liegt außerhalb der Schalenebene. Globale Koordinaten und Versatz prüfen.".into());
            }
            let y = dot(kreuz(d, f), n) / (fl * fl);
            let z = dot(kreuz(e, d), n) / (fl * fl);
            Ok([1. - y - z, y, z])
        };
        let (a, b) = (bary(self.a)?, bary(self.b)?);
        let mut von = 0f64;
        let mut bis = 1f64;
        for i in 0..3 {
            let mut u = a[i];
            let mut v = b[i];
            if u.abs() < 1e-10 {
                u = 0.
            }
            if v.abs() < 1e-10 {
                v = 0.
            }
            if u < 0. && v < 0. {
                return Ok(None);
            }
            if u < 0. {
                von = von.max(u / (u - v))
            }
            if v < 0. {
                bis = bis.min(u / (u - v))
            }
        }
        Ok((bis - von > 1e-13).then_some(Schnitt {
            ids,
            a,
            b,
            von,
            bis,
        }))
    }
    pub fn anteile(&self, m: &Netz, id: &str) -> R<BTreeMap<usize, f64>> {
        self.aufteilen(m, id, |_, _, _, _| {})
    }
    /// Die Teilintervalle mit ihrer eindeutigen Dreieckszuordnung auch
    /// für die geometrische Lastgrenze einzelner Wandpfeiler bereitstellen.
    pub(crate) fn aufteilen(
        &self,
        m: &Netz,
        id: &str,
        mut besuch: impl FnMut(usize, [f64; 2], [usize; 3], [f64; 3]),
    ) -> R<BTreeMap<usize, f64>> {
        let laenge = self.laenge();
        let mut seg = vec![];
        for (i, (ind, _, objekt)) in m.schalen.iter().enumerate() {
            if objekt != id {
                continue;
            }
            let ids: [usize; 3] = ind
                .as_slice()
                .try_into()
                .map_err(|_| "Streckenlast erfordert ein Dreiecksnetz.")?;
            if let Some(q) = self.schneiden(ids, ids.map(|i| m.punkte[i]))? {
                seg.push((i, q))
            }
        }
        seg.sort_by(|(_, x), (_, y)| {
            x.von
                .total_cmp(&y.von)
                .then_with(|| y.bis.total_cmp(&x.bis))
        });
        let mut ende = 0f64;
        let mut w = BTreeMap::<usize, f64>::new();
        for (element, r) in seg {
            if r.bis <= ende {
                continue;
            }
            if (r.von - ende) * laenge > 1e-7 {
                return Err(format!("Streckenlast auf {id} verläuft ab {:.4} m durch eine Öffnung oder außerhalb der Schale.",ende*laenge));
            }
            // n_i und q sind abschnittsweise linear. Das Produkt wird
            // quadratisch und lässt sich über die beiden Randwerte integrieren.
            let (a, b) = (ende, r.bis);
            let qa = 1. + a * (self.faktor_b - 1.);
            let qb = 1. + b * (self.faktor_b - 1.);
            let mut lasten = [0.; 3];
            for j in 0..3 {
                let na = r.a[j] + a * (r.b[j] - r.a[j]);
                let nb = r.a[j] + b * (r.b[j] - r.a[j]);
                let last = laenge * (b - a) * ((2. * qa + qb) * na + (qa + 2. * qb) * nb) / 6.;
                *w.entry(r.ids[j]).or_default() += last;
                lasten[j] = last;
            }
            besuch(element, [a, b], r.ids, lasten);
            ende = b;
        }
        if (1. - ende) * laenge > 1e-7 || w.is_empty() {
            return Err(format!(
                "Streckenlast auf {id} liegt ab {:.4} m außerhalb der Schale.",
                ende * laenge
            ));
        }
        let sum = w.values().sum::<f64>();
        let m1 = w.iter().fold([0.; 3], |q, (&i, &a)| {
            plus(q, minus(m.punkte[i], self.a).map(|x| a * x))
        });
        let m0 = minus(self.b, self.a).map(|x| x * self.erstes());
        let tol = 1e-7 * laenge.max(1.) * self.faktor_b.abs().max(1.);
        if !sum.is_finite()
            || m1.iter().any(|x| !x.is_finite())
            || (sum - self.betrag()).abs() > tol
            || norm(minus(m1, m0)) > tol * laenge.max(1.)
        {
            return Err(format!("Streckenlast auf {id} erfüllt das Kräfte- und Momentengleichgewicht nicht. Netz und Lastlinie prüfen."));
        }
        Ok(w)
    }
}
struct Schnitt {
    ids: [usize; 3],
    a: [f64; 3],
    b: [f64; 3],
    von: f64,
    bis: f64,
}

// Das Eigengewicht wird nur im tatsächlich vorhandenen Höhenbereich integriert.
#[derive(Clone, Copy)]
struct Ecke {
    z: f64,
    n: [f64; 3],
}
fn teil(poly: Vec<Ecke>, z: f64, oben: bool) -> Vec<Ecke> {
    let Some(&start) = poly.last() else {
        return vec![];
    };
    let drin = |q: Ecke| if oben { q.z >= z } else { q.z <= z };
    let mut neu = vec![];
    let mut a = start;
    for b in poly {
        if drin(a) != drin(b) {
            let t = (z - a.z) / (b.z - a.z);
            neu.push(Ecke {
                z,
                n: std::array::from_fn(|j| a.n[j] + t * (b.n[j] - a.n[j])),
            });
        }
        if drin(b) {
            neu.push(b)
        }
        a = b;
    }
    neu
}
pub fn band(m: &Netz, t: &Körper, l: &Last, [unten, oben]: [f64; 2]) -> R<BTreeMap<usize, f64>> {
    if !t.flaeche
        || !l.eigengewicht
        || !unten.is_finite()
        || !oben.is_finite()
        || oben - unten < 1e-6
        || l.modell.is_some()
        || l.linie.is_some()
    {
        return Err(
            "Für das Schalen-Eigengewicht eine gültige Unter- und Oberkante eingeben.".into(),
        );
    }
    let mut w = BTreeMap::<usize, f64>::new();
    let mut zmin = f64::INFINITY;
    let mut zmax = f64::NEG_INFINITY;
    for (indices, _, id) in &m.schalen {
        if *id != t.id {
            continue;
        }
        let ids: [usize; 3] = indices
            .as_slice()
            .try_into()
            .map_err(|_| "Höhenbereich erfordert Dreiecksnetz.")?;
        let p = ids.map(|i| m.punkte[i]);
        let mut v = vec![];
        for (i, b) in p.iter().enumerate() {
            zmin = zmin.min(b[2]);
            zmax = zmax.max(b[2]);
            let mut n = [0.; 3];
            n[i] = 1.;
            v.push(Ecke { z: b[2], n });
        }
        let v = teil(teil(v, unten, true), oben, false);
        let fl = norm(kreuz(minus(p[1], p[0]), minus(p[2], p[0]))) * 0.5;
        for i in 2..v.len() {
            let (a, b, c) = (v[0].n, v[i - 1].n, v[i].n);
            let d = minus(b, a);
            let e = minus(c, a);
            let f = fl * (d[1] * e[2] - d[2] * e[1]).abs() / 3.;
            for j in 0..3 {
                *w.entry(ids[j]).or_default() += f * (a[j] + b[j] + c[j]);
            }
        }
    }
    let sum = w.values().sum::<f64>();
    if !sum.is_finite() || sum <= 1e-9 || unten < zmin - 1e-7 || oben > zmax + 1e-7 {
        return Err(format!(
            "{} · Höhenbereich für das Eigengewicht passt nicht zur Schale.",
            t.id
        ));
    }
    Ok(w)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn feld(p: [Punkt; 4]) -> Netz {
        let mut m = Netz::default();
        for x in p {
            m.knoten(x);
        }
        for q in [[0, 1, 2], [0, 2, 3]] {
            m.schalen.push((q.to_vec(), 0.20, "A".into()));
        }
        m
    }
    #[test]
    fn linienmomente_und_hoehenband() {
        let m = feld([[0., 0., 0.], [3., 0., 0.], [3., 0., 4.], [0., 0., 4.]]);
        let l = Linie {
            a: m.punkte[0],
            b: m.punkte[2],
            faktor_b: -1.,
        };
        let w = l.anteile(&m, "A").unwrap();
        assert!((w[&0] - 5. / 6.).abs() < 1e-10);
        assert!((w[&2] + 5. / 6.).abs() < 1e-10);
        let t = Körper {
            id: "A".into(),
            flaeche: true,
            ..Default::default()
        };
        let last = Last {
            eigengewicht: true,
            ..Default::default()
        };
        let f = band(&m, &t, &last, [0.25, 3.75]).unwrap();
        assert!((f.values().sum::<f64>() - 10.5).abs() < 1e-10);
        assert!((f.iter().map(|(&i, &a)| m.punkte[i][2] * a).sum::<f64>() - 21.).abs() < 1e-10);
        let m = feld([[0., 0., 0.], [3., 0., 0.], [3., 4., 3.], [0., 4., 3.]]);
        let l = Linie {
            a: [0., 2., 1.5],
            b: [3., 2., 1.5],
            faktor_b: 2.,
        };
        let w = l.anteile(&m, "A").unwrap();
        assert!((w.values().sum::<f64>() - 4.5).abs() < 1e-10);
        assert!((w.iter().map(|(&i, &a)| m.punkte[i][0] * a).sum::<f64>() - 7.5).abs() < 1e-10);
    }
}

/// Geometrische Vorschau im 3D-Eingabewerkzeug. Die tatsächlich angesetzten
/// Knotenanteile entstehen erst am vollständigen FE-Netz in `anteile`.
impl Linie {
    pub(crate) fn auf_flaeche(&self, rand: &crate::polygon::Rand) -> R<()> {
        let mut teile = Vec::new();
        for &ind in &rand.dreiecke {
            if let Some(q) = self.schneiden(ind, ind.map(|i| rand.punkte[i]))? {
                teile.push((q.von, q.bis));
            }
        }
        teile.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut ende = 0f64;
        for (a, b) in teile {
            if a > ende + 1e-8 {
                break;
            }
            ende = ende.max(b);
        }
        if ende < 1. - 1e-8 {
            return Err("Strecke liegt außerhalb des Bauteils oder durchquert eine Öffnung".into());
        }
        Ok(())
    }
}
