use super::*;
#[derive(Serialize)]
pub(super) struct Q {
    pub b: f64,
    pub bw: f64,
    pub h: f64,
    pub hf: f64,
    pub y: f64,
    pub a: f64,
    pub c: [f64; 2],
    pub bars: [f64; 2],
    pub ec: f64,
    pub fcd: f64,
    pub fyd: f64,
}
#[derive(Serialize)]
pub(super) struct Rand {
    pub n: f64,
    pub my: f64,
    pub x: f64,
    pub eps: [f64; 2],
    pub steel: [f64; 2],
}
#[derive(Serialize)]
pub(super) struct Dienst {
    pub sigma: [f64; 2],
    pub druck: f64,
    pub wk: [f64; 2],
    pub s_r: [f64; 2],
    pub rho: [f64; 2],
    pub k: f64,
    pub k1: f64,
    pub k2: f64,
    pub zeta: f64,
    pub ec: f64,
}
impl Q {
    pub fn neu(t: &Körper, r: &Balken) -> Self {
        let (b, h) = (t.b * 1000., t.h * 1000.);
        let (bw, hf) = t
            .beton_gurt
            .as_ref()
            .map_or((b, 0.), |g| (g.steg_m * 1000., g.dicke_m * 1000.));
        let a = bw * h + (b - bw) * hf;
        let y = (bw * h * h / 2. + (b - bw) * hf * (h - hf / 2.)) / a;
        Self {
            b,
            bw,
            h,
            hf,
            y,
            a,
            c: r.phi.map(|d| r.deckung + r.buegel + d / 2.),
            bars: std::array::from_fn(|i| {
                r.anzahl[i] as f64 * std::f64::consts::PI * r.phi[i].powi(2) / 4.
            }),
            ec: t.e_gpa * 1000.,
            fcd: r.acc * r.fck / r.gc,
            fyd: r.fyk / r.gs,
        }
    }
    fn z(&self) -> [f64; 2] {
        [self.c[0], self.h - self.c[1]]
    }
    // Integrale über Steg und Gurtüberstände in mm ab Unterkante.
    fn teile(&self) -> [(f64, f64, f64); 2] {
        [
            (0., self.h, self.bw),
            (self.h - self.hf, self.h, self.b - self.bw),
        ]
    }
    fn rand(&self, r: f64, oben: bool) -> Rand {
        let x = self.h * r / (1. - r);
        let ec = if x <= self.h {
            3.5
        } else {
            2. * x / (x - 3. * self.h / 7.)
        };
        let dehn = |z: f64| ec * ((if oben { z } else { self.h - z }) / x - 1.);
        let beton = |e: f64| -self.fcd * (1. - (1. + e.clamp(-2., 0.) / 2.).powi(2));
        let (mut n, mut m) = (0., 0.);
        for (a, b, w) in self.teile() {
            if w == 0. {
                continue;
            }
            let ort = |d: f64| (if oben { d } else { self.h - d }).clamp(a, b);
            let mut limits = [a, ort(x), ort(x * (1. - 2. / ec)), b];
            limits.sort_by(f64::total_cmp);
            for pair in limits.windows(2) {
                let dz = (pair[1] - pair[0]) / 2.;
                for z in [
                    pair[0] + dz - dz / 3f64.sqrt(),
                    pair[0] + dz + dz / 3f64.sqrt(),
                ] {
                    let f = w * dz * beton(dehn(z));
                    n += f;
                    m += f * (z - self.y)
                }
            }
        }
        let eps = self.z().map(dehn);
        let steel = eps.map(|e| (e * 200.).clamp(-self.fyd, self.fyd));
        for (i, z) in self.z().into_iter().enumerate() {
            let f = self.bars[i] * (steel[i] - beton(eps[i]));
            n += f;
            m += f * (z - self.y)
        }
        Rand {
            n: n / 1000.,
            my: m / 1e6,
            x,
            eps,
            steel,
        }
    }
    pub fn grenze(&self, n: f64, oben: bool) -> R<Rand> {
        let (mut a, mut b) = (1e-8, 1. - 1e-8);
        if n >= self.rand(a, oben).n || n <= self.rand(b, oben).n {
            return Err("Normalkraft außerhalb der Tragkurve".into());
        }
        for _ in 0..52 {
            let x = (a + b) / 2.;
            if self.rand(x, oben).n > n {
                a = x
            } else {
                b = x
            }
        }
        let g = self.rand((a + b) / 2., oben);
        if (g.n - n).abs() > 1e-5 || !g.my.is_finite() {
            return Err("N-M-Gleichgewicht verfehlt".into());
        }
        Ok(g)
    }
    // Dehnung e+k(z-y), Schwindverkürzung als positive Eingabe im Beton.
    fn elastisch(&self, n: f64, m: f64, ec: f64, cs: f64, riss: bool) -> R<[f64; 2]> {
        let (mut e, mut k) = (0f64, 0f64);
        for _ in 0..60 {
            let (mut a, mut b, mut c) = (0., 0., 0.);
            for (lo, hi, w) in self.teile() {
                let (mut l, mut r) = (lo - self.y, hi - self.y);
                if riss {
                    if k > 0. {
                        r = (-(e + cs) / k).clamp(l, r)
                    } else if k < 0. {
                        l = (-(e + cs) / k).clamp(l, r)
                    } else if e + cs > 0. {
                        continue;
                    }
                }
                a += ec * w * (r - l);
                b += ec * w * (r * r - l * l) / 2.;
                c += ec * w * (r.powi(3) - l.powi(3)) / 3.;
            }
            for (i, z) in self.z().map(|z| z - self.y).into_iter().enumerate() {
                if !riss || e + k * z + cs <= 0. {
                    let v = ec * self.bars[i];
                    a -= v;
                    b -= v * z;
                    c -= v * z * z;
                }
            }
            let (fnn, fmm) = (n * 1e3 - a * cs, m * 1e6 - b * cs);
            for (i, z) in self.z().map(|z| z - self.y).into_iter().enumerate() {
                let v = 200000. * self.bars[i];
                a += v;
                b += v * z;
                c += v * z * z;
            }
            let det = a * c - b * b;
            if det <= 0. || !det.is_finite() {
                break;
            }
            if (a * e + b * k - fnn).abs() < 1e-6 * (1. + fnn.abs())
                && (b * e + c * k - fmm).abs() < 1e-6 * (1. + fmm.abs())
            {
                return Ok([e, k]);
            }
            e = (c * fnn - b * fmm) / det;
            k = (a * fmm - b * fnn) / det;
        }
        Err("Gerissener Querschnitt ohne Gleichgewicht".into())
    }
    pub fn dienst(&self, r: &Balken, n: f64, m: f64, lang: bool, de: bool) -> R<Dienst> {
        let ec = self.ec / if lang { 1. + r.kriechen } else { 1. };
        let cs = if lang { r.schwinden * 0.001 } else { 0. };
        let [e1, k1] = self.elastisch(n, m, ec, cs, false)?;
        let zug = ec * (e1 + cs + (-self.y * k1).max((self.h - self.y) * k1));
        let gerissen = zug > r.fcteff;
        let [e, k2] = if gerissen {
            self.elastisch(n, m, ec, cs, true)?
        } else {
            [e1, k1]
        };
        let sigma = self.z().map(|z| 200000. * (e + k2 * (z - self.y)));
        let druck = (-ec * (e + cs + (-self.y * k2).min((self.h - self.y) * k2))).max(0.);
        let mut wk = [0.; 2];
        let mut s_r = [0.; 2];
        let mut rho = [0.; 2];
        if gerissen {
            for i in 0..2 {
                if sigma[i] <= 0. {
                    continue;
                }
                let depth = if i == 0 { self.y } else { self.h - self.y };
                let inc = if i == 0 { -k2 } else { k2 };
                let tension = if inc <= 0. {
                    self.h
                } else {
                    ((e + cs + inc * depth) / inc).clamp(0., self.h)
                };
                let he = (2.5 * self.c[i]).min(tension / 3.).min(self.h / 2.);
                if he <= 0. {
                    continue;
                }
                let ac = self.bw * he
                    + (self.b - self.bw)
                        * if i == 1 {
                            he.min(self.hf)
                        } else {
                            (he - self.h + self.hf).max(0.)
                        };
                rho[i] = self.bars[i] / ac;
                let delta = (sigma[i]
                    - r.kt * r.fcteff / rho[i] * (1. + 200000. / self.ec * rho[i]))
                    .max(0.6 * sigma[i])
                    / 200000.;
                let cover = self.c[i] - r.phi[i] / 2.;
                let pitch = (self.bw - 2. * self.c[i]) / (r.anzahl[i] - 1) as f64;
                s_r[i] = if pitch > 5. * self.c[i] {
                    1.3 * tension
                } else {
                    let sr = r.riss[1] * cover + r.riss[0] * r.riss[2] * r.phi[i] / rho[i];
                    if de {
                        sr.min(sigma[i] * r.phi[i] / (3.6 * r.fcteff))
                    } else {
                        sr
                    }
                };
                wk[i] = s_r[i] * delta;
            }
        }
        let zeta = if gerissen {
            1. - (if lang { 0.5 } else { 1. }) * (r.fcteff / zug).powi(2)
        } else {
            0.
        };
        Ok(Dienst {
            sigma,
            druck,
            wk,
            s_r,
            rho,
            k: k1 + zeta * (k2 - k1),
            k1,
            k2,
            zeta,
            ec,
        })
    }
}
