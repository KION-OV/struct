//! Lokale Steifigkeitsmatrizen für Stäbe und Rechteckschalen. Einheiten kN und m.
use super::{abzug, norm, Punkt};
pub type Matrix = Vec<Vec<f64>>;

pub fn rechteck(w: f64, h: f64) -> [f64; 4] {
    let d = w.min(h);
    let e = w.max(h);
    let j = e * d.powi(3) * (1. / 3. - 0.21 * (d / e) * (1. - (d / e).powi(4) / 12.));
    [w * h, w * h.powi(3) / 12., h * w.powi(3) / 12., j]
}

pub fn stab(
    a: Punkt,
    b: Punkt,
    w: f64,
    h: f64,
    [em, nu]: [f64; 2],
    gelenke: [bool; 2],
    linien: &[Punkt],
    axial: Option<bool>,
    normal: f64,
    querschnitt: Option<[f64; 5]>,
) -> (Matrix, Matrix, Vec<[f64; 12]>, Vec<[f64; 12]>) {
    let [ea, iy, iz, j, gmod] = if let Some([a, iy, iz, j, g]) = querschnitt {
        [em * a, iy, iz, j, g]
    } else {
        let [_, iy, iz, j] = rechteck(w, h);
        [em * w * h, iy, iz, j, em / (2. * (1. + nu))]
    };
    let delta = abzug(b, a);
    let laenge = norm(delta);
    let t = crate::stabschnitt::achsen(delta);
    let mut k = vec![vec![0.; 12]; 12];
    for (i, c) in [(0, ea / laenge), (3, gmod * j / laenge)] {
        k[i][i] = c;
        k[i + 6][i + 6] = c;
        k[i][i + 6] = -c;
        k[i + 6][i] = -c;
    }
    for (ids, tr, l) in [([1, 5, 7, 11], iz, laenge), ([2, 4, 8, 10], iy, -laenge)] {
        let sub = [
            [12., 6. * l, -12., 6. * l],
            [6. * l, 4. * l * l, -6. * l, 2. * l * l],
            [-12., -6. * l, 12., -6. * l],
            [6. * l, 2. * l * l, -6. * l, 4. * l * l],
        ];
        for (i, p) in ids.iter().enumerate() {
            for (j, q) in ids.iter().enumerate() {
                k[*p][*q] = sub[i][j] * em * tr / laenge.powi(3);
            }
        }
    }
    // Geometrische Steifigkeit aus dem Integral N * B'ᵀ B' der Hermite-Ansätze.
    // Zug positiv. Die zweite Ebene hat das entgegengesetzte Rotationsvorzeichen.
    for (ids, l) in [([1, 5, 7, 11], laenge), ([2, 4, 8, 10], -laenge)] {
        let g = [
            [36., 3. * l, -36., 3. * l],
            [3. * l, 4. * l * l, -3. * l, -l * l],
            [-36., -3. * l, 36., -3. * l],
            [3. * l, -l * l, -3. * l, 4. * l * l],
        ];
        for i in 0..4 {
            for j in 0..4 {
                k[ids[i]][ids[j]] += normal * g[i][j] / (30. * laenge);
            }
        }
    }
    if let Some(aktiv) = axial {
        for i in 0..12 {
            for j in 0..12 {
                if !aktiv || i % 6 != 0 || j % 6 != 0 {
                    k[i][j] = 0.;
                }
            }
        }
    }
    // Konsistente Linienlast am Balken. Beide Endmomente gehören zum Lastvektor.
    let mut lasten: Vec<[f64; 12]> = linien
        .iter()
        .map(|q| {
            let [x, y, z] =
                t.map(|achse| achse.iter().zip(q).map(|(a, b)| a * b).sum::<f64>() * laenge / 2.);
            let my = -z * laenge / 6.;
            let mz = y * laenge / 6.;
            [x, y, z, 0., my, mz, x, y, z, 0., -my, -mz]
        })
        .collect();
    // Gelenke geben beide lokalen Biegemomente frei. Torsion bleibt gekoppelt.
    for (ende, frei) in gelenke.into_iter().enumerate() {
        if frei && axial.is_none() {
            for j in [ende * 6 + 4, ende * 6 + 5] {
                let zeile = k[j].clone();
                for last in &mut lasten {
                    let faktor = last[j] / zeile[j];
                    for i in 0..12 {
                        last[i] -= faktor * zeile[i];
                    }
                    last[j] = 0.;
                }
                for r in &mut k {
                    let f = r[j] / zeile[j];
                    for i in 0..12 {
                        r[i] -= f * zeile[i];
                    }
                    r[j] = 0.;
                }
                k[j].fill(0.);
            }
        }
    }
    let mut kt = vec![vec![0.; 12]; 12];
    let mut kg = kt.clone();
    for i in 0..12 {
        for j in 0..12 {
            kt[i][j] = (0..3).map(|p| k[i][j - j % 3 + p] * t[p][j % 3]).sum();
        }
    }
    for i in 0..12 {
        for j in 0..12 {
            kg[i][j] = (0..3).map(|p| t[p][i % 3] * kt[i - i % 3 + p][j]).sum();
        }
    }
    let global = lasten
        .iter()
        .map(|f| std::array::from_fn(|i| (0..3).map(|p| t[p][i % 3] * f[i - i % 3 + p]).sum()))
        .collect();
    (kg, kt, lasten, global)
}
pub fn schale(a: f64, b: f64, d: f64, wand: bool, [em, nu]: [f64; 2]) -> Matrix {
    let gmod = em / (2. * (1. + nu));
    let mut k = vec![vec![0.; 20]; 20];
    let sx = [-1., 1., 1., -1.];
    let sy = [-1., -1., 1., 1.];
    let g = (1.0_f64 / 3.0).sqrt();
    for x in [-g, g] {
        for y in [-g, g] {
            let mut r = [[0.; 20]; 8];
            for q in 0..4 {
                let l = 5 * q;
                let dx = sx[q] * (1. + y * sy[q]) / (2. * a);
                let dy = sy[q] * (1. + x * sx[q]) / (2. * b);
                r[0][l] = dx;
                r[1][l + 1] = dy;
                r[2][l] = dy;
                r[2][l + 1] = dx;
                r[3][l + 4] = dx;
                r[4][l + 3] = -dy;
                r[5][l + 4] = dy;
                r[5][l + 3] = -dx;
                r[6][l + 2] = dx;
                r[6][l + 4] = (1. + y * sy[q]) / 4.;
                r[7][l + 2] = dy;
                r[7][l + 3] = -(1. + x * sx[q]) / 4.;
            }
            let mut add = |u: usize, v: usize, c: f64| {
                for (i, row) in k.iter_mut().enumerate() {
                    if r[u][i] != 0. {
                        for (j, s) in row.iter_mut().enumerate() {
                            *s += r[u][i] * r[v][j] * c;
                        }
                    }
                }
            };
            for (u, v, w, f) in [(0, 1, 2, d), (3, 4, 5, d.powi(3) / 12.)] {
                let c = em * f * a * b / (4. * (1. - nu * nu));
                add(u, u, c);
                add(v, v, c);
                add(u, v, c * nu);
                add(v, u, c * nu);
                add(w, w, c * (1. - nu) / 2.);
            }
            for u in [6, 7] {
                add(u, u, gmod * d * a * b * 5. / 24.);
            }
        }
    }
    if wand {
        // In P27 liegen die Wände in X/Z. Ihre lokale Normale zeigt nach −Y.
        for (i, row) in k.iter_mut().enumerate() {
            for (j, v) in row.iter_mut().enumerate() {
                if (i % 5 == 2) != (j % 5 == 2) {
                    *v = -*v;
                }
            }
        }
    }
    k
}
/// Ungemittelte Schnittgrößen am Elementzentrum, lokale Achsen wie in schale().
pub fn mitte(a: f64, b: f64, d: f64, [e, nu]: [f64; 2], u: [[f64; 5]; 4]) -> [f64; 8] {
    let dx = |j: usize| (-u[0][j] + u[1][j] + u[2][j] - u[3][j]) / (2. * a);
    let dy = |j: usize| (-u[0][j] - u[1][j] + u[2][j] + u[3][j]) / (2. * b);
    let mittel = |j: usize| u.iter().map(|q| q[j]).sum::<f64>() / 4.;
    let eben = |x: f64, y: f64, xy: f64, t: f64| {
        let c = e * t / (1. - nu * nu);
        [c * (x + nu * y), c * (y + nu * x), c * (1. - nu) * xy / 2.]
    };
    let [nx, ny, nxy] = eben(dx(0), dy(1), dy(0) + dx(1), d);
    let [mx, my, mxy] = eben(dx(4), -dy(3), dy(4) - dx(3), d.powi(3) / 12.);
    let schub = e * d * 5. / (12. * (1. + nu));
    [
        nx,
        ny,
        nxy,
        mx,
        my,
        mxy,
        schub * (dx(2) + mittel(4)),
        schub * (dy(2) - mittel(3)),
    ]
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn elemente_symmetrisch() {
        let d = mitte(
            2.,
            1.,
            0.2,
            [30e6, 0.2],
            [
                [0.; 5],
                [0.002, 0., 0., 0., 0.],
                [0.002, 0., 0., 0., 0.],
                [0.; 5],
            ],
        );
        assert!(
            (d[0] - 6250.).abs() < 1e-8
                && (d[1] - 1250.).abs() < 1e-8
                && d[2..].iter().all(|v| *v == 0.)
        );
        let (k, _, _, _) = stab(
            [0., 0., 0.],
            [1., 2., 3.],
            0.2,
            0.3,
            [30e6, 0.2],
            [false; 2],
            &[],
            None,
            0.,
            None,
        );
        for m in [
            k,
            schale(2., 1., 0.2, false, [30e6, 0.2]),
            schale(1., 3., 0.1, true, [30e6, 0.2]),
        ] {
            for i in 0..m.len() {
                for j in 0..m.len() {
                    assert!((m[i][j] - m[j][i]).abs() < 1e-6);
                }
            }
        }
    }
}
