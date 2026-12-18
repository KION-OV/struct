use super::*;
use kabel::Verlust;
const ES: f64 = 200000.;
// y = 0 at mid-depth, tension positive, curvature positive in sagging.
fn solve(a: [f64; 3], n: f64, m: f64) -> R<[f64; 2]> {
    let d = a[0] * a[2] - a[1] * a[1];
    if d <= 0. || !d.is_finite() {
        return Err("Entartete Dehnungsebene".into());
    }
    Ok([(n * a[2] - m * a[1]) / d, (m * a[0] - n * a[1]) / d])
}
fn add(a: &mut [f64; 3], ea: f64, y: f64) {
    a[0] += ea;
    a[1] += ea * y;
    a[2] += ea * y * y
}
impl Träger {
    fn lagen(&self, g: Geo) -> [f64; 2] {
        [self.abstand[0] - g.h / 2., g.h / 2. - self.abstand[1]]
    }
    fn matrix(&self, g: Geo, a: f64, b: f64) -> [f64; 3] {
        let e = self.ec * g.b;
        let mut k = [
            e * (b - a),
            e * (b * b - a * a) / 2.,
            e * (b.powi(3) - a.powi(3)) / 3.,
        ];
        for (y, area) in self.lagen(g).into_iter().zip(self.stahl) {
            add(&mut k, ES * area, y)
        }
        k
    }
    pub(super) fn vor(&self, g: Geo, v: &Verlust, qp: [f64; 2], f: f64) -> R<Vec<f64>> {
        let y = v.d - g.h / 2.;
        let p = self
            .gruppen
            .iter()
            .zip(&v.end)
            .map(|(q, s)| q.anzahl() * self.ap * s * f * v.cos)
            .sum::<f64>();
        let [a, b] = solve(
            self.matrix(g, -g.h / 2., g.h / 2.),
            qp[0] - p,
            qp[1] - p * y,
        )?;
        if a + b.abs() * g.h / 2. > self.fct / self.ec {
            return Err("Quasi-ständiger Bezugszustand für Vordehnung gerissen · genauere Verlustrechnung nötig".into());
        }
        Ok(v.end
            .iter()
            .map(|s| f * s / self.ep - (a + b * y) * v.cos.powi(2))
            .collect())
    }
    pub(super) fn gzg(
        &self,
        g: Geo,
        v: &Verlust,
        r: &Regeln,
        last: [f64; 2],
        vor: &[f64],
        art: &str,
        f: f64,
    ) -> R<(Value, f64)> {
        let y = v.d - g.h / 2.;
        let h = g.h / 2.;
        let p = self
            .gruppen
            .iter()
            .zip(vor)
            .map(|(q, s)| q.anzahl() * self.ap * s * self.ep * v.cos)
            .sum::<f64>();
        let ap = self
            .gruppen
            .iter()
            .map(|q| q.anzahl() * self.ap)
            .sum::<f64>();
        let mut lo = -h;
        let mut hi = h;
        let mut elast = [0.; 2];
        for step in 0..50 {
            let mut k = self.matrix(g, lo, hi);
            add(&mut k, self.ep * ap * v.cos.powi(3), y);
            let [a, b] = solve(k, last[0] - p, last[1] - p * y)?;
            if step == 0 {
                elast = [self.ec * (a - b * h), self.ec * (a + b * h)]
            }
            let (l, u) = if a + b.abs() * h <= 0. {
                (-h, h)
            } else if a - b.abs() * h >= 0. {
                (0., 0.)
            } else if b > 0. {
                (-h, -a / b)
            } else {
                (-a / b, h)
            };
            if (lo - l).abs().max((hi - u).abs()) < 1e-7 {
                let strain = |z: f64| a + b * z;
                let beton = [self.ec * strain(-h).min(0.), self.ec * strain(h).min(0.)];
                let bar = self.lagen(g).map(|z| ES * strain(z));
                let spann: Vec<_> = vor
                    .iter()
                    .map(|ep| self.ep * (ep + strain(y) * v.cos * v.cos))
                    .collect();
                if spann.iter().any(|&s| s < 0.) {
                    return Err("Spannstahl ohne Zug im GZG".into());
                }
                let deko = r.deko;
                let radius = deko + self.rohr / (2. * v.cos);
                let zone = [(y - radius).max(-h), (y + radius).min(h)];
                let druck = zone.map(|z| -self.ec * strain(z));
                let lim = if art == "SLS_QP" {
                    r.druck[1]
                } else {
                    r.druck[0]
                } * self.fck;
                let c = -beton[0].min(beton[1]) / lim;
                let passiv = bar[0].abs().max(bar[1].abs()) / (r.passiv * self.fyk);
                let sig = spann.iter().copied().fold(0., f64::max);
                let grenze = if art == r.spannfall && f == 1. {
                    r.spann * self.fpk
                } else {
                    self.fp01
                        .min(r.sofort[0] * self.fpk)
                        .min(r.sofort[1] * self.fp01)
                };
                let eta = c.max(passiv).max(sig / grenze);
                return Ok((
                    json!({"r":f,"prestrain":vor,"grossEdgeMPa":elast,"compressionDepthRangeMm":[l+h,u+h],"strainPlane":[a,b],"concreteMPa":beton,"passiveMPa":bar,"tendonMPa":spann,"compressionLimit":lim,"tendonLimit":grenze,"zoneMm":zone.map(|z|z+h),"zoneCompressionMPa":druck,"decompressed":druck[0].min(druck[1])<0.,"ratio":eta}),
                    eta,
                ));
            }
            lo = l;
            hi = u;
        }
        Err("GZG · Druckzone konvergiert nicht".into())
    }
    // Rectangular compression block up to C50, horizontal yield plateau.
    pub(super) fn gzt(
        &self,
        g: Geo,
        v: &Verlust,
        r: &Regeln,
        last: [f64; 2],
        vor: &[f64],
    ) -> R<(Value, f64)> {
        let sign = if last[1] < -0.01 { -1. } else { 1. };
        let h = g.h / 2.;
        let y = v.d - h;
        let punkt = |x: f64| {
            let eps = |z: f64| 0.0035 * ((h + sign * z) / x - 1.);
            let c = -0.8 * x * g.b * r.acc * self.fck / r.gc;
            let mut n = c;
            let mut m = c * sign * (0.4 * x - h);
            let mut bar = [0.; 2];
            for (j, z) in self.lagen(g).into_iter().enumerate() {
                let fy = self.fyk / r.gs;
                let sigma = (ES * eps(z)).clamp(-fy, fy);
                bar[j] = sigma;
                let force = self.stahl[j] * sigma;
                n += force;
                m += force * z;
            }
            let mut steel = vec![];
            for (i, q) in self.gruppen.iter().enumerate() {
                let e = vor[i] + eps(y) * v.cos.powi(2);
                let sigma = (self.ep * e).clamp(0., self.fp01 / r.gs);
                let force = sigma * self.ap * q.anzahl() * v.cos;
                n += force;
                m += force * y;
                steel.push([e, sigma, force / 1000.]);
            }
            (n, m, bar, steel)
        };
        let mut a = g.h * 1e-6;
        let mut b = g.h;
        if punkt(a).0 < last[0] || punkt(b).0 > last[0] {
            return Err("GZT · N außerhalb des Biegebereichs mit Betonrandstauchung 3,5 ‰".into());
        }
        for _ in 0..64 {
            let x = (a + b) / 2.;
            if punkt(x).0 > last[0] {
                a = x
            } else {
                b = x
            }
        }
        let (n, m, bar, steel) = punkt(b);
        if (n - last[0]).abs() > 0.01 || sign * m <= 0. || steel.iter().any(|s| s[0] < 0.) {
            return Err(
                "GZT · Gleichgewicht, Biegerichtung oder Spannstahlzug nicht gesichert".into(),
            );
        }
        let eta = (last[1] / m).abs();
        Ok((
            json!({"prestrain":vor,"compressionFace":if sign>0.{"top"}else{"bottom"},"neutralAxisMm":b,"NRdKN":n/1000.,"MRdKNm":m/1e6,"residualN":n-last[0],"passiveMPa":bar,"tendonStrainStressAxialKN":steel,"ratio":eta}),
            eta,
        ))
    }
}
