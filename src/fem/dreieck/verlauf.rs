//! Auswertung desselben Ansatzes wie in b(n). Keine Glättung und keine
//! Extrapolation von Werten benachbarter Elemente.
use super::{
    abzug, dot,
    innen::{Innen, UMLAUF},
    Element, Punkt,
};
use crate::fem::{Fall, Netz};

/// Das interpolierte tangentiale Schubfeld ist auf dem ebenen Dreieck
/// a + c (-y,x). Seine Zirkulation ist die Summe der drei Kantenintegrale.
/// Die Durchbiegungsdifferenzen heben sich dort auf. Es verbleibt die
/// Rotation von (θy, -θx). Diese Darstellung vermeidet eine Subtraktion
/// beinahe gleicher Querkraftwerte und gilt auch in gedrehten Ebenen.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Verlauf {
    pub mitte: [f64; 8],
    pub ursprung: Punkt,
    pub achsen: [Punkt; 3],
    pub gradient: [[f64; 8]; 2],
    innen: Option<Innen>,
}
impl Verlauf {
    #[cfg(test)]
    pub(super) fn probe(
        mitte: [f64; 8],
        p: [Punkt; 3],
        achsen: [Punkt; 3],
        gradient: [[f64; 8]; 2],
        innen: Innen,
    ) -> Self {
        let ursprung = std::array::from_fn(|j| (p[0][j] + p[1][j] + p[2][j]) / 3.);
        Self {
            mitte,
            ursprung,
            achsen,
            gradient,
            innen: Some(innen),
        }
    }
    pub fn neu(m: &Netz, f: &Fall, i: usize) -> Result<Self, String> {
        let (k, d, id) = m.schalen.get(i).ok_or("Schalenelement fehlt.")?;
        let &[a, b, c] = k.as_slice() else {
            return Err(format!("{id} · Schalenfeld benötigt Dreieckselemente."));
        };
        let idx = [a, b, c];
        let basis = *m.basis(i, id).ok_or("Lokale Schalenachsen fehlen.")?;
        let mat = *m
            .material
            .get(id)
            .ok_or_else(|| format!("{id} · Schalenmaterial fehlt."))?;
        let p = idx.map(|j| m.punkte[j]);
        let e = Element::neu(p, basis, *d, mat);
        let mut curl = 0.;
        for (&j, g) in idx.iter().zip(e.grad) {
            let r = *f.drehung.get(j).ok_or("Knotendrehungen fehlen.")?;
            curl -= g[0] * dot(r, basis[0]) + g[1] * dot(r, basis[1]);
        }
        if m.innenrotation {
            curl *= UMLAUF;
        }
        let gradient = std::array::from_fn(|j| {
            let mut a = [0.; 8];
            a[7 - j] = if j == 0 { 0.5 * curl } else { -0.5 * curl };
            e.material(a, m.orthotrop.get(id))
        });
        let mitte = *f.mitte.get(i).ok_or("Schalenergebnis fehlt.")?;
        if !mitte
            .iter()
            .chain(gradient.iter().flatten())
            .all(|x| x.is_finite())
            || e.area <= 1e-14
        {
            return Err(format!("{id} · Entartetes Schalenfeld in Element {i}."));
        }
        Ok(Self {
            innen: m.innenrotation.then(|| Innen::neu(&e, mitte)),
            mitte,
            ursprung: std::array::from_fn(|j| {
                p[0][j] + ((p[1][j] - p[0][j]) + (p[2][j] - p[0][j])) / 3.
            }),
            achsen: basis,
            gradient,
        })
    }

    pub fn bei(&self, punkt: Punkt) -> [f64; 8] {
        let r = abzug(punkt, self.ursprung);
        let [x, y, _] = self.achsen.map(|a| dot(a, r));
        let mut v = std::array::from_fn(|j| {
            self.mitte[j] + x * self.gradient[0][j] + y * self.gradient[1][j]
        });
        if let Some(b) = self.innen {
            b.ergaenzen(x, y, &mut v);
        }
        v
    }
    /// Elementknotenkräfte in globalen Achsen, ohne äußere Lasten.
    /// Die drei Kantenmitten integrieren die virtuelle Arbeit exakt.
    /// Auch bei inneren Rotationen ist die äußere virtuelle Krümmung
    /// konstant. Im virtuellen Schub wirkt dieselbe reduzierte Zirkulation.
    pub fn knoten(&self, p: [Punkt; 3]) -> [[f64; 6]; 3] {
        let e = Element::neu(p, self.achsen, 0., [0.; 2]);
        let mut k = [[0.; 6]; 3];
        for i in 0..3 {
            let mut n = [0.5; 3];
            n[i] = 0.;
            let b = e.b(n);
            let mut v = self.bei(std::array::from_fn(|j| {
                0.5 * (p[(i + 1) % 3][j] + p[(i + 2) % 3][j])
            }));
            if self.innen.is_some() {
                v[3..6].copy_from_slice(&self.mitte[3..6]);
                for j in [6, 7] {
                    v[j] = self.mitte[j] + UMLAUF * (v[j] - self.mitte[j]);
                }
            }
            for (j, a) in k.iter_mut().flatten().enumerate() {
                *a += e.area / 3. * (0..8).map(|r| b[r][j] * v[r]).sum::<f64>();
            }
        }
        k
    }
}
