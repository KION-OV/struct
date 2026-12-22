//! Feldwege aus dem bestehenden linearen Lauf. Je Element sind N linear und
//! die beiden Biegemomente höchstens quadratisch. Aus den gleichen lokalen
//! Endkräften wie in stabschnitt und den beiden Knotenwegen folgt u(x).
//! Die Auswertung hat keinen eigenen Lastansatz und löst kein Ersatzsystem.
use super::{norm, Fall, Netz, Punkt};
use crate::system::{kreuz, minus, plus};
fn mal(a: Punkt, f: f64) -> Punkt {
    a.map(|x| x * f)
}
use crate::polygon::dot;

#[derive(Clone, Copy)]
pub(crate) struct Linie {
    // Globale Wegkomponenten in mm, Parameter t = x / L.
    c: [Punkt; 5],
    pub laenge: f64,
}

pub(crate) fn wert(u: Punkt, j: usize) -> f64 {
    if j == 0 {
        norm(u)
    } else {
        u[j - 1]
    }
}
impl Linie {
    pub(crate) fn paar(y: [f64; 5], z: [f64; 5], laenge: f64) -> Self {
        Self {
            c: std::array::from_fn(|i| [0., y[i], z[i]]),
            laenge,
        }
    }
    pub(crate) fn lokal(&self, achse: Punkt) -> [f64; 5] {
        self.c.map(|a| dot(a, achse))
    }
    pub fn neu(m: &Netz, f: &Fall, k: usize, i: usize) -> Option<Self> {
        if m.iteration.is_some()
            || !f.schritte.is_empty()
            || m.verhalten.contains_key(&i)
            || k >= m.faelle.len()
        {
            return None;
        }
        let &(a, b, w, h, ref id) = m.staebe.get(i)?;
        let d = minus(*m.punkte.get(b)?, *m.punkte.get(a)?);
        let l = norm(d);
        let [e, _] = *m.material.get(id)?;
        let [area, iy, iz, _] = m
            .querschnitte
            .get(id)
            .map(|&[a, y, z, j, _]| [a, y, z, j])
            .unwrap_or_else(|| Netz::rechteck(w, h));
        if [l, e, area, iy, iz]
            .iter()
            .any(|&v| !v.is_finite() || v <= 0.)
        {
            return None;
        }
        let basis = crate::stabschnitt::achsen(d);
        let q = match m.segmentlast.get(&i).or_else(|| m.linien.get(id)) {
            Some(v) => {
                let wert = *v.get(k)?;
                basis.map(|a| dot(a, wert))
            }
            None => [0.; 3],
        };
        let v = f.enden.get(i)?;
        // Schnitt am positiven x-Ufer. Unvereinbare Endwerte erlauben
        // keine Wiederherstellung im Feld (etwa bei einem anderen Lastmodell).
        let ende = [
            -v[0] - q[0] * l,
            -v[1] - q[1] * l,
            -v[2] - q[2] * l,
            -v[3],
            -v[4] - l * (v[2] + q[2] * l * 0.5),
            -v[5] + l * (v[1] + q[1] * l * 0.5),
        ];
        if ende
            .iter()
            .zip(&v[6..])
            .any(|(x, y)| !x.is_finite() || !y.is_finite() || (x - y).abs() > 1e-6 + 1e-9 * y.abs())
        {
            return None;
        }
        let global = |p: Punkt| std::array::from_fn(|j| (0..3).map(|a| p[a] * basis[a][j]).sum());
        let ky = 1000. * l * l / (e * iz);
        let kz = 1000. * l * l / (e * iy);
        // u'x = N/(EA), u''y = Mz/(EIz), u''z = -My/(EIy).
        let c2 = global([
            -500. * q[0] * l * l / (e * area),
            -0.5 * v[5] * ky,
            0.5 * v[4] * kz,
        ]);
        let c3 = global([0., v[1] * l * ky / 6., v[2] * l * kz / 6.]);
        let c4 = global([0., q[1] * l * l * ky / 24., q[2] * l * l * kz / 24.]);
        let ua = *f.u.get(a)?;
        let ub = *f.u.get(b)?;
        let c1 = minus(minus(ub, ua), plus(c2, plus(c3, c4)));
        let c = [ua, c1, c2, c3, c4];
        if c.iter().flatten().any(|x| !x.is_finite()) {
            return None;
        }
        // Die Tangente muss zum Drehsinn des Knotens passen. An einer
        // Momentenfreigabe folgt der Stabwinkel aus dem Feld selbst.
        let frei = m.frei.get(&i).copied().unwrap_or_default();
        let db = plus(c1, plus(mal(c2, 2.), plus(mal(c3, 3.), mal(c4, 4.))));
        for (j, (nr, du)) in [(a, c1), (b, db)].into_iter().enumerate() {
            if frei[j] {
                continue;
            }
            let tangente = kreuz(*f.drehung.get(nr)?, basis[0]);
            for axis in &basis[1..] {
                let soll = dot(*axis, tangente);
                let ist = dot(*axis, du) / (1000. * l);
                if (ist - soll).abs() > 1e-8 + 1e-6 * soll.abs() {
                    return None;
                }
            }
        }
        Some(Self { c, laenge: l })
    }
    /// Abweichung zur verschobenen Sehne zwischen A und B des gesamten
    /// physischen Stabs. p und q sind die Sehnenwege an den Elementgrenzen.
    pub(crate) fn relativ(mut self, p: Punkt, q: Punkt) -> Self {
        self.c[0] = minus(self.c[0], p);
        self.c[1] = minus(self.c[1], minus(q, p));
        self
    }
    pub fn u(&self, t: f64) -> Punkt {
        self.c
            .iter()
            .rev()
            .fold([0.; 3], |v, &c| plus(mal(v, t), c))
    }
    /// Parametrisierung eines Teilintervalls auf [0,1] durch Horner mit
    /// affinem Argument. Erhält alle Terme einschließlich der Linienlast.
    pub(crate) fn bereich(&self, von: f64, bis: f64) -> Self {
        let d = bis - von;
        let mut c = [[0.; 3]; 5];
        for &a in self.c.iter().rev() {
            for j in (1..5).rev() {
                c[j] = plus(mal(c[j], von), mal(c[j - 1], d));
            }
            c[0] = plus(mal(c[0], von), a);
        }
        Self {
            c,
            laenge: self.laenge * d,
        }
    }
    pub(crate) fn differenz(&self, alt: Self) -> Self {
        Self {
            c: std::array::from_fn(|j| minus(self.c[j], alt.c[j])),
            laenge: self.laenge,
        }
    }
    pub(crate) fn ueberlagert(self, q: Self, f: f64) -> Self {
        Self {
            c: std::array::from_fn(|j| plus(self.c[j], mal(q.c[j], f))),
            ..self
        }
    }
    /// Für den relativen Weg in Messrichtung. Die quadratische Vorform
    /// bezieht sich auf das ganze Messfeld, nicht auf jedes FEM-Element.
    pub(crate) fn richtung(self, dir: Punkt, a: f64, b: f64, mass: f64) -> Self {
        let d = b - a;
        let vor = [a * (1. - a), d * (1. - 2. * a), -d * d, 0., 0.];
        Self {
            c: std::array::from_fn(|j| [dot(self.c[j], dir) + 4. * mass * vor[j], 0., 0.]),
            ..self
        }
    }
    /// Alle Kandidaten im offenen Element. Beim Betrag wird |u|² abgeleitet,
    /// damit auch ein Extremum zwischen den Komponentenmaxima erfasst wird.
    pub fn innen(&self, j: usize) -> Vec<f64> {
        let mut p = [0.; 8];
        if j == 0 {
            for i in 1..5 {
                for k in 0..5 {
                    p[i - 1 + k] += i as f64 * dot(self.c[i], self.c[k]);
                }
            }
        } else {
            for i in 1..5 {
                p[i - 1] = i as f64 * self.c[i][j - 1];
            }
        }
        nullstellen(&p)
    }
    pub fn maximum(&self) -> f64 {
        self.innen(0)
            .into_iter()
            .chain([0., 1.])
            .map(|t| norm(self.u(t)))
            .fold(0., f64::max)
    }
}

/// Die Ableitungsnullstellen teilen [0,1] in monotone Abschnitte. In jedem
/// Abschnitt genügt Bisektion. Berührungen separat an den Teilpunkten testen.
fn nullstellen(p: &[f64]) -> Vec<f64> {
    let scale = p.iter().map(|x| x.abs()).fold(0., f64::max);
    if scale == 0. || !scale.is_finite() {
        return vec![];
    }
    let n = p.iter().rposition(|v| v.abs() > scale * 1e-14).unwrap_or(0);
    if n == 0 {
        return vec![];
    }
    if n == 1 {
        let t = -p[0] / p[1];
        return if t > 0. && t < 1. { vec![t] } else { vec![] };
    }
    let mut der = [0.; 7];
    for i in 1..=n {
        der[i - 1] = i as f64 * p[i];
    }
    let punkt = |x: f64| p[..=n].iter().rev().fold(0_f64, |v, y| v.mul_add(x, *y));
    let mut result = vec![];
    let mut a = 0.;
    let mut u = punkt(a);
    for b in nullstellen(&der[..n]).into_iter().chain([1.]) {
        let v = punkt(b);
        if u != 0. && v != 0. && u.is_sign_positive() != v.is_sign_positive() {
            let (mut l, mut r) = (a, b);
            for _ in 0..50 {
                let m = 0.5 * (l + r);
                if punkt(m).is_sign_positive() == u.is_sign_positive() {
                    l = m
                } else {
                    r = m
                }
            }
            result.push((l + r) * 0.5);
        }
        if b < 1. && v.abs() <= scale * 1e-12 {
            result.push(b)
        }
        a = b;
        u = v;
    }
    result.retain(|v| *v > 1e-9 && *v < 1. - 1e-9);
    result.dedup_by(|a, b| (*a - *b).abs() < 1e-8);
    result
}
