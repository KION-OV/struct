//! Lokale Steifigkeitsmatrizen des Katalogversuchs. Einheiten kN und m.
use super::{abzug, kreuz, norm, Punkt};
pub type Matrix = Vec<Vec<f64>>;
const E: f64 = 30_000_000.;
const NU: f64 = 0.2;
const G: f64 = E / (2. * (1. + NU));
fn einheit(x: Punkt) -> Punkt {
    let l = norm(x);
    x.map(|v| v / l)
}
pub fn stab(a: Punkt, b: Punkt, w: f64, h: f64) -> (Matrix, Matrix) {
    let delta = abzug(b, a);
    let laenge = norm(delta);
    let x = einheit(delta);
    let oben = if x[2].abs() > 0.95 {
        [1., 0., 0.]
    } else {
        [0., 0., 1.]
    };
    let z = einheit(kreuz(x, kreuz(oben, x)));
    let t = [x, kreuz(z, x), z];
    let d = w.min(h);
    let e = w.max(h);
    let j = e * d.powi(3) * (1. / 3. - 0.21 * (d / e) * (1. - (d / e).powi(4) / 12.));
    let mut k = vec![vec![0.; 12]; 12];
    for (i, c) in [(0, E * w * h / laenge), (3, G * j / laenge)] {
        k[i][i] = c;
        k[i + 6][i + 6] = c;
        k[i][i + 6] = -c;
        k[i + 6][i] = -c;
    }
    for (ids, tr, l) in [
        ([1, 5, 7, 11], h * w.powi(3) / 12., laenge),
        ([2, 4, 8, 10], w * h.powi(3) / 12., -laenge),
    ] {
        let sub = [
            [12., 6. * l, -12., 6. * l],
            [6. * l, 4. * l * l, -6. * l, 2. * l * l],
            [-12., -6. * l, 12., -6. * l],
            [6. * l, 2. * l * l, -6. * l, 4. * l * l],
        ];
        for (i, p) in ids.iter().enumerate() {
            for (j, q) in ids.iter().enumerate() {
                k[*p][*q] = sub[i][j] * E * tr / laenge.powi(3);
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
    (kg, kt)
}
pub fn schale(a: f64, b: f64, d: f64, wand: bool) -> Matrix {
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
                let c = E * f * a * b / (4. * (1. - NU * NU));
                add(u, u, c);
                add(v, v, c);
                add(u, v, c * NU);
                add(v, u, c * NU);
                add(w, w, c * (1. - NU) / 2.);
            }
            for u in [6, 7] {
                add(u, u, G * d * a * b * 5. / 24.);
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
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn elemente_symmetrisch() {
        let (k, _) = stab([0., 0., 0.], [1., 2., 3.], 0.2, 0.3);
        for m in [k, schale(2., 1., 0.2, false), schale(1., 3., 0.1, true)] {
            for i in 0..m.len() {
                for j in 0..m.len() {
                    assert!((m[i][j] - m[j][i]).abs() < 1e-6);
                }
            }
        }
    }
}
