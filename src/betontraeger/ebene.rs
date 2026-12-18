//! Dehnungsebene mit Koordinaten [1, (z-zs)/h, -y/b] und Dehnungen in Promille.
use super::raum::Stab;
use super::*;
type V = [f64; 3];
fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn add(a: V, b: V, f: f64) -> V {
    std::array::from_fn(|i| a[i] + b[i] * f)
}
fn clip(poly: &[V], e: V, k: f64, sign: f64) -> Vec<V> {
    let mut p = Vec::with_capacity(6);
    for i in 0..poly.len() {
        let a = poly[i];
        let b = poly[(i + 1) % poly.len()];
        let u = (dot(e, a) - k) * sign;
        let v = (dot(e, b) - k) * sign;
        if u >= 0. {
            p.push(a)
        }
        if (u < 0.) != (v < 0.) {
            p.push(add(a, add(b, a, -1.), u / (u - v)))
        }
    }
    p
}
#[derive(Default)]
pub(super) struct Zustand {
    pub eps: V,
    pub kraft: V,
    pub rest: V,
    pub beton: [f64; 2],
    pub stab: Vec<f64>,
    pub anteile: V,
    pub platte: f64,
    pub schritte: usize,
    k: [V; 3],
}
impl Zustand {
    fn plus(&mut self, p: V, a: f64, (s, g): (f64, f64), id: usize, platte: bool) {
        self.kraft = add(self.kraft, p, s * a);
        self.anteile[id] += s * a / 1000.;
        if platte {
            self.platte += s * a / 1000.
        }
        for i in 0..3 {
            self.k[i] = add(self.k[i], p, g * a * p[i]);
        }
    }
    fn korrektur(&self) -> Option<V> {
        let [a, b, c] = self.k;
        let cross = crate::system::kreuz;
        let det = dot(a, cross(b, c));
        if det <= 1e-14 || !det.is_finite() {
            return None;
        }
        Some([cross(b, c), cross(c, a), cross(a, b)].map(|v| dot(v, self.rest) / det))
    }
}
impl Q {
    pub(super) fn punkt(&self, y: f64, z: f64) -> V {
        [1., (z - self.y) / self.h, -y / self.b]
    }
    fn zustand(&self, bars: &[Stab], e: V, ec: f64, cs: f64, uls: bool, cracked: bool) -> Zustand {
        let mut out = Zustand {
            eps: e,
            beton: [f64::INFINITY, f64::NEG_INFINITY],
            ..Default::default()
        };
        let beton = |x: f64| -> (f64, f64) {
            if x > 0. && cracked {
                (0., 0.)
            } else if !uls {
                (x * ec / 1000., ec / 1000.)
            } else if x <= -2. {
                (-self.fcd, 0.)
            } else {
                (self.fcd * x * (1. + x / 4.), self.fcd * (1. + x / 2.))
            }
        };
        let w = self.bw / 2.;
        let b = self.b / 2.;
        let h = self.h - self.hf;
        for (id, l, r, u, o, platte) in [
            (0, -w, w, 0., h, false),
            (0, -w, w, h, self.h, true),
            (1, -b, -w, h, self.h, true),
            (2, w, b, h, self.h, true),
        ] {
            if o <= u || r <= l {
                continue;
            }
            let p = [
                self.punkt(l, u),
                self.punkt(r, u),
                self.punkt(r, o),
                self.punkt(l, o),
            ];
            for v in p {
                let d = dot(e, v) + cs;
                out.beton[0] = out.beton[0].min(d);
                out.beton[1] = out.beton[1].max(d)
            }
            let poly = if cracked {
                clip(&p, e, -cs, -1.)
            } else {
                p.to_vec()
            };
            let parts = if uls
                && poly.iter().any(|v| dot(e, *v) < -2.)
                && poly.iter().any(|v| dot(e, *v) > -2.)
            {
                vec![clip(&poly, e, -2., 1.), clip(&poly, e, -2., -1.)]
            } else {
                vec![poly]
            };
            for shape in parts {
                for j in 2..shape.len() {
                    let [a, b, c] = [shape[0], shape[j - 1], shape[j]];
                    let area = ((b[1] - a[1]) * (c[2] - a[2]) - (c[1] - a[1]) * (b[2] - a[2]))
                        .abs()
                        * self.b
                        * self.h
                        / 2.;
                    // Vierpunktformel vom Grad 3, auch für die ersten Spannungsmomente.
                    let mid = add(add(a, b, 1.), c, 1.).map(|x| x / 3.);
                    out.plus(mid, -27. / 48. * area, beton(dot(mid, e) + cs), id, platte);
                    for v in [a, b, c] {
                        let q = add(mid.map(|x| x * 0.6), v, 0.4);
                        out.plus(q, 25. / 48. * area, beton(dot(q, e) + cs), id, platte)
                    }
                }
            }
        }
        for s in bars {
            let p = self.punkt(s.y, s.z);
            let d = dot(e, p);
            let (fc, kc) = beton(d + cs);
            let fs = 200. * d;
            let (sig, k) = if uls && fs.abs() > self.fyd {
                (fs.signum() * self.fyd, 0.)
            } else {
                (fs, 200.)
            };
            out.stab.push(sig);
            out.plus(p, s.a, (sig - fc, k - kc), s.teil, self.hf > 0. && s.z >= h)
        }
        out
    }
    pub(super) fn ebene(
        &self,
        bars: &[Stab],
        [n, my, mz]: V,
        ec: f64,
        cs: f64,
        uls: bool,
        cracked: bool,
    ) -> R<Zustand> {
        let soll = [n * 1e3, my * 1e6 / self.h, mz * 1e6 / self.b];
        let mut e = if cs > 0. && cracked {
            self.ebene(bars, [n, my, mz], ec, cs, false, false)?.eps
        } else {
            [0.; 3]
        };
        let mut prev = f64::INFINITY;
        let mut best = e;
        for step in 0..64 {
            let mut a = self.zustand(bars, e, ec, cs, uls, cracked);
            a.rest = add(soll, a.kraft, -1.);
            a.schritte = step;
            let err = norm(a.rest);
            if err < 1e-4 + norm(soll) * 1e-8 {
                return Ok(a);
            }
            if err >= prev {
                e = add(best, add(e, best, -1.), 0.5);
                continue;
            }
            best = e;
            prev = err;
            let Some(change) = a.korrektur() else { break };
            e = add(e, change, 1.);
        }
        Err(
            "N–My–Mz · kein Gleichgewicht, Traggrenze oder instabile Tangente. Schnitt gesperrt."
                .into(),
        )
    }
}
