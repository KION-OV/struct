//! Exakte Verläufe aus den beiden Schnittufern eines linearen FEM-Elements.
//! Polynome in der dimensionslosen Koordinate ξ = (x - x_a)/L.
use super::*;
use std::ops::{Add, Mul, Neg, Sub};

#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct Pol(pub [f64; 5]);

impl Pol {
    pub fn konstant(c: f64) -> Self {
        Self([c, 0., 0., 0., 0.])
    }
    pub fn wert(self, x: f64) -> f64 {
        self.0.iter().rev().fold(0., |s, &a| s * x + a)
    }
    pub fn ableitung(self) -> Self {
        let [_, b, c, d, e] = self.0;
        Self([b, 2. * c, 3. * d, 4. * e, 0.])
    }
    /// Integral ab der linken Grenze. Es werden höchstens Polynome 3. Grades integriert.
    pub fn integral(self) -> Self {
        let [a, b, c, d, e] = self.0;
        debug_assert!(e == 0.);
        Self([0., a, b * 0.5, c / 3., d * 0.25])
    }
    /// Quadrat eines höchstens quadratischen Verlaufs.
    pub fn quadrat(self) -> Self {
        let [a, b, c, d, e] = self.0;
        debug_assert!(d == 0. && e == 0.);
        Self([a * a, 2. * a * b, b * b + 2. * a * c, 2. * b * c, c * c])
    }
    /// Nullstellen in einem Intervall. Auf den durch Stellen mit Steigung null
    /// getrennten Abschnitten ist die Funktion monoton. Doppelte Nullstellen
    /// der Ableitung brauchen daher kein eigenes Vorzeichenwechsel-Kriterium.
    pub fn nullen(self, a: f64, b: f64, ziel: &mut Vec<f64>) {
        let Some(n) = self.0.iter().rposition(|v| *v != 0.) else {
            return;
        };
        if n == 0 {
            return;
        }
        if n == 1 {
            let x = -self.0[0] / self.0[1];
            if a < x && x < b {
                ziel.push(x)
            }
            return;
        }
        let mut innen = vec![];
        self.ableitung().nullen(a, b, &mut innen);
        let tol = self.0.iter().map(|x| x.abs()).sum::<f64>() * 1e-12;
        let mut l = a;
        for r in innen.into_iter().chain([b]) {
            let (mut ll, mut rr) = (l, r);
            let f = self.wert(l);
            let g = self.wert(r);
            if f != 0. && g != 0. && f.is_sign_positive() != g.is_sign_positive() {
                for _ in 0..53 {
                    let x = (ll + rr) * 0.5;
                    if self.wert(x).is_sign_positive() == f.is_sign_positive() {
                        ll = x
                    } else {
                        rr = x
                    }
                }
                ziel.push((ll + rr) * 0.5)
            }
            if r < b && g.abs() <= tol {
                ziel.push(r)
            }
            l = r;
        }
    }
    pub fn maximum(self, a: f64, b: f64, betrag: bool) -> [f64; 2] {
        let mut x = vec![a, b];
        self.ableitung().nullen(a, b, &mut x);
        let mut ort = [a, f64::NEG_INFINITY];
        for u in x {
            let v = self.wert(u);
            let w = if betrag { v.abs() } else { v };
            if w > ort[1] {
                ort = [u, w]
            }
        }
        ort
    }
}
impl Add for Pol {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self(std::array::from_fn(|i| self.0[i] + rhs.0[i]))
    }
}
impl Mul<f64> for Pol {
    type Output = Self;
    fn mul(self, rhs: f64) -> Self {
        Self(self.0.map(|a| a * rhs))
    }
}
impl Neg for Pol {
    type Output = Self;
    fn neg(self) -> Self {
        self * (-1.)
    }
}
impl Sub for Pol {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        self + (-rhs)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Segment {
    pub a: f64,
    pub b: f64,
    pub element: usize,
    /// N, Vy, Vz, Mt, My, Mz in kN bzw. kNm am positiven x-Schnittufer
    pub p: [Pol; 6],
}

impl Segment {
    pub fn ort(&self, xi: f64) -> f64 {
        self.a + (self.b - self.a) * xi
    }
    pub fn schnitt(&self, xi: f64) -> [f64; 6] {
        self.p.map(|p| p.wert(xi))
    }
    pub fn aus(a: f64, b: f64, element: usize, u: [f64; 6], v: [f64; 6]) -> R<Self> {
        let l = b - a;
        if l <= 0.
            || !l.is_finite()
            || u.iter()
                .chain(v.iter())
                .any(|x| !x.is_finite() || x.abs() > 1e12)
        {
            return Err("Ungültige Stablänge oder Schnittgrößen.".into());
        }
        let mut p: [Pol; 6] = std::array::from_fn(|i| Pol([u[i], v[i] - u[i], 0., 0., 0.]));
        p[3] = Pol::konstant(u[3]);
        p[4] = Pol::konstant(u[4]) + p[2].integral() * l;
        p[5] = Pol::konstant(u[5]) - p[1].integral() * l;
        if (3..6).any(|i| (p[i].wert(1.) - v[i]).abs() > 1e-6 * (1. + u[i].abs() + v[i].abs())) {
            return Err(format!(
                "Element {element} · Momentengleichgewicht nicht erfüllt."
            ));
        }
        Ok(Self { a, b, element, p })
    }
    pub fn aus_fem(f: &stabschnitt::Fall) -> R<Vec<Self>> {
        let mut links = None;
        let mut teile = Vec::new();
        for row in &f.samples {
            match row.side {
                "right" if links.is_none() => links = Some(row),
                "left" if links.is_some() => {
                    let a = links.take().unwrap();
                    if a.element_index != row.element_index {
                        return Err("Schnittufer gehören zu verschiedenen Elementen.".into());
                    }
                    teile.push(Self::aus(
                        a.x_m,
                        row.x_m,
                        a.element_index,
                        a.values,
                        row.values,
                    )?)
                }
                "inside" if links.is_some() => (),
                _ => return Err("Elementfolge an einer Sprungstelle unterbrochen.".into()),
            }
        }
        if links.is_some() || teile.is_empty() {
            return Err("Unvollständige Schnittfolge.".into());
        }
        Ok(teile)
    }
}
