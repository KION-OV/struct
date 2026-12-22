//! Ebene isotrope Schale mit innerer Rotationsanreicherung.
//! Nach Lee, Lee & Bathe, Computers and Structures 138 (2014),
//! S. 14–16, Gl. (13)–(17), Tab. 1. Keine Drillfeder.
//!
//! β = (θy, −θx) + B βb, B = 27 N0 N1 N2. An A,B,C ist B=1/2.
//! In den Differenzen an D,E,F verschwindet B. Damit besteht der
//! angenommene Schub aus dem bisherigen konstanten Anteil plus βb/2
//! und der um 6 δ skalierten Zirkulation um den Schwerpunkt.
//! Grad B verschwindet im Mittel und im Schwerpunkt, nicht im Feld.
use super::{Element, Matrix, B};

pub(super) const UMLAUF: f64 = 6.0 / 10_000.0;

#[derive(Clone, Copy, Debug)]
struct Sym(f64, f64, f64);
impl Sym {
    fn mal(self, v: [f64; 2]) -> [f64; 2] {
        [self.0 * v[0] + self.1 * v[1], self.1 * v[0] + self.2 * v[1]]
    }
    fn loese(self, v: [f64; 2]) -> [f64; 2] {
        let d = self.0 * self.2 - self.1 * self.1;
        [
            (self.2 * v[0] - self.1 * v[1]) / d,
            (self.0 * v[1] - self.1 * v[0]) / d,
        ]
    }
}

#[derive(Clone, Copy)]
struct Kondensation {
    s: f64,
    b: Sym,
}
impl Kondensation {
    fn neu(e: &Element) -> Self {
        let g = |j: usize, k: usize| e.grad.iter().map(|n| n[j] * n[k]).sum::<f64>();
        // Flächenmittel (grad B) ⊗ (grad B) = 729/180 Σ grad Ni ⊗ grad Ni.
        // ∫Nj² Nk²/A = 1/90, ∫Ni Nj Nk²/A = 1/180.
        let c = 729. / 180. * e.e * e.d.powi(3) / (12. * (1. - e.nu * e.nu));
        let h = (1. - e.nu) / 2.;
        let b = Sym(
            c * (g(0, 0) + h * g(1, 1)),
            c * (e.nu + h) * g(0, 1),
            c * (g(1, 1) + h * g(0, 0)),
        );
        Self {
            s: e.e * e.d * 5. / (12. * (1. + e.nu)),
            b,
        }
    }

    /// S_eff = S Kb (Kb + S I/4)⁻¹. Kein Abzug annähernd gleicher
    /// Terme in der dünnen Grenze. Kb und S sind je Flächeneinheit.
    fn schub(self, v: [f64; 2]) -> [f64; 2] {
        let b = self.b;
        let h = Sym(b.0 + 0.25 * self.s, b.1, b.2 + 0.25 * self.s);
        b.mal(h.loese(v)).map(|d| d * self.s)
    }
}

/// Die zwei lokalen Freiheitsgrade werden je Element exakt eliminiert.
/// Der Drehanteil der Schubverzerrung ist affin und hat Flächenmittel null.
pub(super) fn matrix(e: &Element) -> Matrix {
    let b = e.b([1. / 3.; 3]);
    let c = Kondensation::neu(e);
    let mut db: B = [[0.; 18]; 8];
    for j in 0..18 {
        let v = e.material(std::array::from_fn(|i| b[i][j]), None);
        for i in 0..6 {
            db[i][j] = v[i]
        }
        [db[6][j], db[7][j]] = c.schub([b[6][j], b[7][j]]);
    }
    // <|x−xG|²> = Σ |xi−xG|²/12. Die lineare Zirkulation hat
    // Betrag |curl(β)| |x−xG| / 2. Nur Rotationen tragen dazu bei.
    let m: [f64; 2] = std::array::from_fn(|j| e.xy.iter().map(|a| a[j]).sum::<f64>() / 3.);
    let r2 =
        e.xy.iter()
            .map(|p| (p[0] - m[0]).powi(2) + (p[1] - m[1]).powi(2))
            .sum::<f64>()
            / 12.;
    let alpha = c.s * 0.25 * UMLAUF.powi(2) * r2;
    let mut curl = [0.; 18];
    for (i, [a, d]) in e.grad.into_iter().enumerate() {
        for j in 0..3 {
            curl[6 * i + 3 + j] = -(a * e.basis[0][j] + d * e.basis[1][j]);
        }
    }
    let mut k = vec![vec![0.; 18]; 18];
    for j in 0..18 {
        for i in 0..=j {
            let v = (0..8).map(|r| b[r][i] * db[r][j]).sum::<f64>() + alpha * curl[i] * curl[j];
            k[i][j] = v * e.area;
            k[j][i] = k[i][j];
        }
    }
    k
}
pub(super) fn mitte(e: &Element, v: [f64; 8]) -> [f64; 8] {
    let mut f = e.material(v, None);
    [f[6], f[7]] = Kondensation::neu(e).schub([v[6], v[7]]);
    f
}

/// Die innere Gleichgewichtszeile lautet Kb βb + Q̄/2 = 0.
/// Ableitungen von B in lokalen Koordinaten um den Schwerpunkt.
#[derive(Clone, Copy, Debug)]
pub(super) struct Innen {
    grad: [[f64; 2]; 3],
    b: [f64; 2],
    nu: f64,
    d: f64,
}
impl Innen {
    pub fn neu(e: &Element, f: [f64; 8]) -> Self {
        Self {
            grad: e.grad,
            b: Kondensation::neu(e).b.loese([-0.5 * f[6], -0.5 * f[7]]),
            nu: e.nu,
            d: e.e * e.d.powi(3) / (12. * (1. - e.nu * e.nu)),
        }
    }
    pub fn ergaenzen(&self, x: f64, y: f64, v: &mut [f64; 8]) {
        let n = self.grad.map(|[a, b]| 1. / 3. + x * a + y * b);
        let [dx, dy]: [f64; 2] = std::array::from_fn(|j| {
            27. * (0..3)
                .map(|i| self.grad[i][j] * n[(i + 1) % 3] * n[(i + 2) % 3])
                .sum::<f64>()
        });
        let [a, b] = self.b;
        v[3] += self.d * (a * dx + self.nu * b * dy);
        v[4] += self.d * (b * dy + self.nu * a * dx);
        v[5] += self.d * 0.5 * (1. - self.nu) * (a * dy + b * dx);
    }
}

#[test]
fn geneigtes_dreieck_krummung_und_virtuelle_arbeit() {
    use super::{matrix as k, mitte as mittel, Verlauf};
    use crate::fem::Punkt;
    let [a, b, n] = [[0.6, 0.8, 0.], [-0.48, 0.36, 0.8], [0.64, -0.48, 0.6]];
    let basis = [a, b, n];
    let mat = [30e6, 0.2];
    let t = 0.25_f64;
    let d = mat[0] * t.powi(3) / (12. * (1. - mat[1] * mat[1]));
    for xy in [
        [[0., 0.], [1.7, -0.2], [0.3, 1.8]],
        [[1.7, -0.2], [0.3, 1.8], [0., 0.]],
        [[0.3, 1.8], [1.7, -0.2], [0., 0.]],
    ] {
        let p: [Punkt; 3] =
            xy.map(|[x, y]| std::array::from_fn(|i| [12., 4., -5.][i] + x * a[i] + y * b[i]));
        let m = k(p, basis, t, mat, None, true);
        let [kx, ky, kxy] = [0.0007, -0.0002, 0.0003];
        let u = std::array::from_fn(|i| {
            let [x, y] = xy[i / 6];
            let j = i % 3;
            if i % 6 < 3 {
                n[j] * (0.001 - 0.002 * x + 0.001 * y
                    - 0.5 * (kx * x * x + ky * y * y + 2. * kxy * x * y))
            } else {
                b[j] * (0.002 + kx * x + kxy * y) - a[j] * (-0.001 + ky * y + kxy * x)
            }
        });
        let r = mittel(p, basis, t, mat, u, None, true);
        let soll = [
            0.,
            0.,
            0.,
            d * (kx + mat[1] * ky),
            d * (ky + mat[1] * kx),
            d * (1. - mat[1]) * kxy,
            0.,
            0.,
        ];
        assert!(
            (0..8).all(|j| (r[j] - soll[j]).abs() < 1e-8),
            "{r:?} / {soll:?}"
        );
        let e = Element::neu(p, basis, t, mat);
        let energie = |v: &[f64; 18]| {
            m.iter()
                .enumerate()
                .map(|(i, row)| {
                    row.iter()
                        .enumerate()
                        .map(|(j, w)| v[j] * w * v[i])
                        .sum::<f64>()
                })
                .sum::<f64>()
        };
        assert!((energie(&u) - e.area * (kx * r[3] + ky * r[4] + 2. * kxy * r[5])).abs() < 1e-9);
        let v: [f64; 18] = std::array::from_fn(|i| 0.001 * ((1 + 17 * i) as f64).sin());
        let mitte = mittel(p, basis, t, mat, v, None, true);
        let mut curl = 0.;
        for (i, [x, y]) in e.grad.into_iter().enumerate() {
            for j in 0..3 {
                curl -= UMLAUF * (x * a[j] + y * b[j]) * v[i * 6 + 3 + j];
            }
        }
        let gradient = std::array::from_fn(|j| {
            let mut r = [0.; 8];
            r[7 - j] = if j == 0 { curl / 2. } else { -curl / 2. };
            e.material(r, None)
        });
        let feld = Verlauf::probe(mitte, p, basis, gradient, Innen::neu(&e, mitte));
        // Der Flächenimport kennt nur Dreiecksgeometrie, Material,
        // Knotendrehungen und Flächenmittel. Vergleich mit der direkten
        // Kondensation in drei unterschiedlich orientierten Elementen.
        let winkel =
            std::array::from_fn(|i| [a, b].map(|q| (0..3).map(|j| q[j] * v[6 * i + 3 + j]).sum()));
        let rand = gleichungen::feld::rekonstruieren(
            xy,
            winkel,
            mat[0],
            t,
            mat[1],
            true,
            [mitte[6], mitte[7]],
        )
        .unwrap();
        let kraft = feld.knoten(p);
        for (i, &x) in kraft.iter().flatten().enumerate() {
            let y: f64 = m[i].iter().zip(v).map(|(u, v)| u * v).sum();
            assert!((x - y).abs() < 2e-8, "DOF {i} · {x} / {y}");
        }
        // Mitten, Ecken und innere Extrema sind nicht gleichzusetzen.
        let mut max = [0.0_f64; 3];
        for i in 0..3 {
            let z = feld.bei(std::array::from_fn(|k| (p[i][k] + p[(i + 1) % 3][k]) / 2.));
            for j in 0..3 {
                max[j] = max[j].max(z[3 + j].abs());
            }
        }
        for i in 0..=14 {
            for j in 0..=14 - i {
                let [r, s] = [i, j].map(|x| x as f64 / 14.);
                let z = feld.bei(std::array::from_fn(|k| {
                    p[0][k] + r * (p[1][k] - p[0][k]) + s * (p[2][k] - p[0][k])
                }));
                let aus_import = gleichungen::feld::bei(mitte, &rand, [r, s]);
                assert!(
                    (0..8).all(|j| (z[j] - aus_import[j]).abs() < 1e-8),
                    "{z:?} / {aus_import:?}"
                );
                for h in 0..3 {
                    assert!(z[3 + h].abs() <= max[h] + 1e-8);
                }
            }
        }
    }
}
