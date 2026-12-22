//! Lineare Membran und Mindlin-Biegung. Die tangentialen Schubverzerrungen
//! werden über die drei Kanten interpoliert. Rotationen um die Flächennormale
//! erhalten keine künstliche Steifigkeit.
use super::{abzug, element::Matrix, Punkt};
use crate::polygon::dot;
mod innen;
mod verlauf;
pub(crate) use verlauf::Verlauf;
type B = [[f64; 18]; 8];
struct Element {
    basis: [Punkt; 3],
    xy: [[f64; 2]; 3],
    grad: [[f64; 2]; 3],
    area: f64,
    d: f64,
    e: f64,
    nu: f64,
}
impl Element {
    fn neu(p: [Punkt; 3], basis: [Punkt; 3], d: f64, [e, nu]: [f64; 2]) -> Self {
        let xy = p.map(|q| [dot(abzug(q, p[0]), basis[0]), dot(abzug(q, p[0]), basis[1])]);
        let det = xy[1][0] * xy[2][1] - xy[1][1] * xy[2][0];
        let grad = std::array::from_fn(|i| {
            let a = xy[(i + 1) % 3];
            let b = xy[(i + 2) % 3];
            [(a[1] - b[1]) / det, (b[0] - a[0]) / det]
        });
        Self {
            basis,
            xy,
            grad,
            area: det.abs() / 2.,
            d,
            e,
            nu,
        }
    }
    fn b(&self, n: [f64; 3]) -> B {
        let mut b = [[0.; 18]; 8];
        let [x, y, z] = self.basis;
        for i in 0..3 {
            let [dx, dy] = self.grad[i];
            let j = (i + 1) % 3;
            let du = self.xy[j][0] - self.xy[i][0];
            let dv = self.xy[j][1] - self.xy[i][1];
            for a in 0..3 {
                let k = 6 * i + a;
                b[0][k] = dx * x[a];
                b[1][k] = dy * y[a];
                b[2][k] = dy * x[a] + dx * y[a];
                b[3][k + 3] = dx * y[a];
                b[4][k + 3] = -dy * x[a];
                b[5][k + 3] = dy * y[a] - dx * x[a];
                for r in 0..2 {
                    let w = n[i] * self.grad[j][r] - n[j] * self.grad[i][r];
                    b[6 + r][k] -= w * z[a];
                    b[6 + r][6 * j + a] += w * z[a];
                    for end in [i, j] {
                        b[6 + r][6 * end + 3 + a] += w * (du * y[a] - dv * x[a]) / 2.;
                    }
                }
            }
        }
        b
    }
    fn material(&self, v: [f64; 8], orthotrop: Option<&[[f64; 8]; 8]>) -> [f64; 8] {
        if let Some(c) = orthotrop {
            return c.map(|row| row.iter().zip(v).map(|(x, y)| x * y).sum());
        }
        let mut f = [0.; 8];
        for (i, d) in [(0, self.d), (3, self.d.powi(3) / 12.)] {
            let c = self.e * d / (1. - self.nu * self.nu);
            f[i] = c * (v[i] + self.nu * v[i + 1]);
            f[i + 1] = c * (v[i + 1] + self.nu * v[i]);
            f[i + 2] = c * (1. - self.nu) * v[i + 2] / 2.;
        }
        for i in 6..8 {
            f[i] = self.e * self.d * 5. / (12. * (1. + self.nu)) * v[i]
        }
        f
    }
}
pub fn matrix(
    p: [Punkt; 3],
    basis: [Punkt; 3],
    d: f64,
    mat: [f64; 2],
    orthotrop: Option<&[[f64; 8]; 8]>,
    innenrotation: bool,
) -> Matrix {
    let element = Element::neu(p, basis, d, mat);
    if innenrotation {
        return innen::matrix(&element);
    }
    let mut k = vec![vec![0.; 18]; 18];
    for i in 0..3 {
        let mut n = [0.5; 3];
        n[i] = 0.;
        let b = element.b(n);
        for j in 0..18 {
            let db = element.material(std::array::from_fn(|r| b[r][j]), orthotrop);
            for l in 0..=j {
                let v = (0..8).map(|r| b[r][l] * db[r]).sum::<f64>() * element.area / 3.;
                k[l][j] += v;
                k[j][l] = k[l][j];
            }
        }
    }
    k
}
pub fn mitte(
    p: [Punkt; 3],
    basis: [Punkt; 3],
    d: f64,
    mat: [f64; 2],
    u: [f64; 18],
    orthotrop: Option<&[[f64; 8]; 8]>,
    innenrotation: bool,
) -> [f64; 8] {
    let element = Element::neu(p, basis, d, mat);
    let v = element
        .b([1. / 3.; 3])
        .map(|row| row.iter().zip(u).map(|(x, y)| x * y).sum());
    if innenrotation {
        innen::mitte(&element, v)
    } else {
        element.material(v, orthotrop)
    }
}
/// Die Schubverzerrung ist affin. Alle Extremwerte im Dreieck liegen an seinen Ecken.
pub(crate) fn eckwerte(
    p: [Punkt; 3],
    basis: [Punkt; 3],
    c: &[[f64; 8]; 8],
    u: [f64; 18],
) -> [[f64; 8]; 3] {
    let element = Element::neu(p, basis, 0., [0.; 2]);
    std::array::from_fn(|i| {
        let mut n = [0.; 3];
        n[i] = 1.;
        element.material(
            element
                .b(n)
                .map(|row| row.iter().zip(u).map(|(x, y)| x * y).sum()),
            Some(c),
        )
    })
}
