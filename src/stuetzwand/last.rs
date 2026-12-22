use super::*;
#[derive(Serialize)]
pub(super) struct Band {
    pub fall: String,
    pub art: &'static str,
    pub wand: bool,
    pub grenzen: [f64; 2],
    pub p: [f64; 2],
    richtung: Punkt,
    arm: f64,
}
impl Eingabe {
    pub(super) fn lasten(&self, t: f64, b: f64, w: f64, g: f64) -> Vec<Band> {
        let mut out = vec![];
        let mut add = |i: usize, art, wand, grenzen: [f64; 2], p: [f64; 2], richtung, arm| {
            if p != [0.; 2] && grenzen[1] > grenzen[0] {
                out.push(Band {
                    fall: self.faelle[i].clone(),
                    art,
                    wand,
                    grenzen,
                    p,
                    richtung,
                    arm,
                })
            }
        };
        let h = self.h();
        let y = self.y();
        let down = mal(Z, -1.);
        let d = b / 2.;
        add(0, "Wandgewicht", true, [d, h + d], [t * w; 2], down, 0.);
        add(
            0,
            "Sohlgewicht",
            false,
            [-self.vorn, self.hinten],
            [b * g; 2],
            down,
            0.,
        );
        add(
            2,
            "Auflast Ferse",
            false,
            [t / 2., self.hinten],
            [self.q; 2],
            down,
            0.,
        );
        add(
            3,
            "Auftrieb",
            false,
            [-self.vorn, self.hinten],
            self.wasser.map(|x| x * self.gw),
            Z,
            0.,
        );
        for side in 0..2 {
            let back = side == 1;
            let top = if back { h } else { self.front };
            let water = self.wasser[side] - b;
            let dir = mal(y, if back { -1. } else { 1. });
            let foot = if back {
                [t / 2., self.hinten]
            } else {
                [-self.vorn, -t / 2.]
            };
            let mut eff = 0.;
            let mut total = 0.;
            let mut z = h;
            for (j, l) in self.profil.iter().enumerate() {
                let high = z.min(top);
                z = (z - l.d).max(0.);
                let low = if j + 1 == self.profil.len() { -b } else { z };
                if high <= low {
                    continue;
                }
                let sin = l.phi.to_radians().sin();
                let ka = (1. - sin) / (1. + sin);
                let k = if !back {
                    self.passiv / ka
                } else if self.aktiv {
                    ka
                } else {
                    l.k0
                };
                let mut a = high;

                let mut limits = [water.clamp(low, high), 0f64.clamp(low, high), low];
                limits.sort_by(|x, y| y.total_cmp(x));
                for c in limits {
                    if a <= c {
                        continue;
                    }
                    let wet = a <= water;
                    let gamma = if wet { l.satt } else { l.feucht };
                    let next = eff + (a - c) * (gamma - if wet { self.gw } else { 0. });
                    if c >= 0. {
                        total += gamma * (a - c)
                    }
                    for (i, name, p) in [
                        (
                            if back { 1 } else { 4 },
                            if back { "Erde" } else { "Erdwiderstand" },
                            [next * k, eff * k],
                        ),
                        (
                            2,
                            "Auflast seitlich",
                            [if back { k * self.q } else { 0. }; 2],
                        ),
                        (
                            3,
                            if back { "Wasser hinten" } else { "Wasser vorn" },
                            [c, a].map(|v| self.gw * (water - v).max(0.)),
                        ),
                    ] {
                        if c >= 0. {
                            add(i, name, true, [c + d, a + d], p, dir, 0.)
                        } else if p[0] + p[1] > 0. {
                            // Horizontale Stirnlast der Sohle mit exaktem Versatz zur Mittelfläche.
                            let arm = c + d + (a - c) * (p[0] + 2. * p[1]) / (3. * (p[0] + p[1]));
                            let f = (a - c) * (p[0] + p[1]) / 2. / (foot[1] - foot[0]);
                            add(i, name, false, foot, [f; 2], dir, arm)
                        }
                    }
                    eff = next;
                    a = c;
                }
            }
            add(
                1,
                if back { "Boden Ferse" } else { "Boden Zehe" },
                false,
                foot,
                [total; 2],
                down,
                0.,
            );
        }
        out
    }
    pub(crate) fn aufbringen(&self, s: &System, m: &mut Netz, basis: &[String]) -> R<()> {
        let mut loads = BTreeMap::<(usize, usize, usize), f64>::new();
        for b in self.bänder(s)? {
            let fall = basis
                .iter()
                .position(|f| f == &b.fall)
                .ok_or("Basisfall fehlt")?;
            let id = if b.wand { &self.wand } else { &self.sohle };
            let axis = if b.wand { Z } else { self.y() };
            let mut sum = 0.;
            let moment = kreuz(mal(Z, b.arm), b.richtung);
            for (nodes, _, _) in m.schalen.iter().filter(|x| &x.2 == id) {
                let ids: [usize; 3] = nodes
                    .as_slice()
                    .try_into()
                    .map_err(|_| "Dreiecksnetz erforderlich")?;
                let pts = ids.map(|j| m.punkte[j]);
                let x = pts.map(|p| dot(minus(p, self.ursprung), axis));
                let area = norm(kreuz(minus(pts[1], pts[0]), minus(pts[2], pts[0]))) / 2.;
                for (j, f) in ids.into_iter().zip(integral(x, b.grenzen, b.p, area)) {
                    sum += f;
                    for (k, v) in b.richtung.iter().chain(&moment).enumerate() {
                        if *v != 0. && f != 0. {
                            *loads.entry((j, k, fall)).or_default() += v * f;
                        }
                    }
                }
            }
            let expected = self.laenge * (b.grenzen[1] - b.grenzen[0]) * (b.p[0] + b.p[1]) / 2.;
            if !sum.is_finite() || (sum - expected).abs() > 1e-6 * (1. + expected) {
                return Err(format!(
                    "{id} · {} unvollständig, {sum} statt {expected} kN",
                    b.art
                ));
            }
        }
        for ((j, k, i), f) in loads {
            m.lasten.push((j, k, f, i));
            for (n, c) in s.kombinationen.iter().enumerate() {
                if let Some(r) = c.faktoren.get(&basis[i]) {
                    if *r != 0. {
                        m.lasten.push((j, k, f * r, basis.len() + n))
                    }
                }
            }
            if m.lasten.len() > 1_000_000 {
                return Err("Zu viele Lastanteile".into());
            }
        }
        Ok(())
    }
}
// Beschnitt in baryzentrischen Koordinaten. Integral N_i p exakt bis Grad 2.
fn integral(x: Punkt, [lo, hi]: [f64; 2], [p, q]: [f64; 2], area: f64) -> Punkt {
    let mut poly = vec![[1., 0., 0.], [0., 1., 0.], Z];
    for (k, d) in [(lo, 1.), (hi, -1.)] {
        let mut next = vec![];
        for i in 0..poly.len() {
            let a = poly[i];
            let b = poly[(i + 1) % poly.len()];
            let u = (dot(a, x) - k) * d;
            let v = (dot(b, x) - k) * d;
            if u >= 0. {
                next.push(a)
            }
            if (u < 0.) != (v < 0.) {
                next.push(plus(a, mal(minus(b, a), u / (u - v))))
            }
        }
        poly = next;
    }
    let mut sum = [0.; 3];
    for j in 2..poly.len() {
        let t = [poly[0], poly[j - 1], poly[j]];
        let f = area * dot(t[0], kreuz(t[1], t[2])).abs() / 12.;
        let pressure = t.map(|r| p + (q - p) * (dot(x, r) - lo) / (hi - lo));
        for i in 0..3 {
            let w = t.map(|r| r[i]);
            sum[i] += f * (w.iter().sum::<f64>() * pressure.iter().sum::<f64>() + dot(w, pressure));
        }
    }
    sum
}

// In die räumliche Ansicht gehen dieselben Bänder, die auch in das gemeinsame
// Netz integriert werden. Keine Addition verschiedener Basislastfälle.
pub(crate) struct Wandbild {
    pub schichten: Vec<([Punkt; 4], String)>,
    pub last: Vec<(String, String, [Punkt; 2], [Punkt; 2])>,
    pub wand: String,
    pub sohle: String,
    pub wasser: Vec<([Punkt; 4], String)>,
}
impl Eingabe {
    pub(crate) fn detailbild(&self, s: &System, fall: Option<&str>) -> R<Wandbild> {
        let bands = self.bänder(s)?;
        let [w, b] = self.teile(s)?;
        let mut bild = Wandbild {
            wand: self.wand.clone(),
            sohle: self.sohle.clone(),
            schichten: vec![],
            wasser: vec![],
            last: vec![],
        };
        let d = b.b * 0.5;
        let mut oben = self.h();
        for (i, p) in self.profil.iter().enumerate() {
            let unten = oben - p.d;
            for (u, v, max) in [
                (-self.vorn, -w.b * 0.5, self.front),
                (w.b * 0.5, self.hinten, self.h()),
            ] {
                let z = oben.min(max);
                if z > unten {
                    let ort = |y, h| self.ort(0., y, h + d);
                    bild.schichten.push((
                        [ort(u, unten), ort(v, unten), ort(v, z), ort(u, z)],
                        format!(
                            "Schicht {} · {:.3} m · φ {:.1}°\n{}",
                            i + 1,
                            p.d,
                            p.phi,
                            p.quelle
                        ),
                    ));
                }
            }
            oben = unten;
        }
        for (i, &h) in self.wasser.iter().enumerate() {
            if h > 0. {
                let [u, v] = if i == 0 {
                    [-self.vorn, -w.b * 0.5]
                } else {
                    [w.b * 0.5, self.hinten]
                };
                let ort = |x, y| self.ort(x, y, h - d);
                bild.wasser.push((
                    [
                        ort(0., u),
                        ort(0., v),
                        ort(self.laenge, v),
                        ort(self.laenge, u),
                    ],
                    format!(
                        "Wasser {} · {:.3} m über Sohlenunterkante",
                        if i == 0 { "vorn" } else { "hinten" },
                        h
                    ),
                ));
            }
        }
        if let Some(f) = fall {
            for band in bands.into_iter().filter(|x| x.fall == f) {
                let ort = |a| {
                    if band.wand {
                        self.ort(self.laenge * 0.5, 0., a)
                    } else {
                        self.ort(self.laenge * 0.5, a, band.arm)
                    }
                };
                bild.last.push((
                    if band.wand {
                        self.wand.clone()
                    } else {
                        self.sohle.clone()
                    },
                    format!(
                        "{} · {}\n{:.3} bis {:.3} kN/m² · Arm {:.3} m",
                        f, band.art, band.p[0], band.p[1], band.arm
                    ),
                    band.grenzen.map(ort),
                    band.p.map(|p| mal(band.richtung, p)),
                ));
            }
            if bild.last.is_empty() {
                return Err(format!("Für {f} sind keine Lastbänder vorhanden"));
            }
        }
        Ok(bild)
    }
}
