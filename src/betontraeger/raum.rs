use super::*;
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Raum {
    pub quelle: String,
    pub seitlich: usize,
    pub ds: f64,
    pub lagen: [usize; 2],
    pub df: f64,
    pub db: f64,
    pub sf: f64,
    pub tf: f64,
    pub zy: f64,
    pub lateral: f64,
    pub pitch: f64,
    pub quer: [f64; 2],
    pub fugen: Option<super::fuge::Naht>,
    pub ausbreitung: f64,
    pub eps_max: f64,
    pub sigma_t: f64,
    pub twist: f64,
}
#[derive(Clone, Serialize)]
pub(super) struct Stab {
    pub teil: usize,
    pub y: f64,
    pub z: f64,
    pub d: f64,
    pub a: f64,
    pub rand: f64,
    pub umfang: f64,
    pub zone: f64,
}
fn area(d: f64) -> f64 {
    d * d * std::f64::consts::PI / 4.
}
impl Raum {
    pub fn staebe(&self, t: &Balken, q: &Q) -> R<Vec<Stab>> {
        if t.cot_f != 1.
            || t.cot != 1.
            || self.quelle.trim().len() < 12
            || !(1..=15).contains(&self.seitlich)
            || !(6. ..=32.).contains(&self.ds)
            || !(0.4 * q.bw..q.bw - q.c[0].max(q.c[1])).contains(&self.zy)
            || !(1. ..=300.).contains(&self.lateral)
            || !(30. ..=350.).contains(&self.pitch)
            || !(2.5..=100.).contains(&self.eps_max)
            || !(0.01..=10.).contains(&self.sigma_t)
            || !(0.01..=100.).contains(&self.twist)
            || !(0. ..=3.).contains(&self.ausbreitung)
        {
            return Err("Räumliche Bemessung · Beleg, Seitenstahl, Querhebelarm, Abstände und Gebrauchsgrenzen prüfen".into());
        }
        if q.hf > 0. {
            if self.lagen.iter().any(|n| !(2..=40).contains(n))
                || !(6. ..=32.).contains(&self.df)
                || !(6. ..=20.).contains(&self.db)
                || !(25. ..=self.pitch).contains(&self.sf)
                || !(1. ..q.hf).contains(&self.tf)
                || self.tf >= (q.b - q.bw) / 2.
                || self.quer.iter().any(|x| *x < 0.)
                || self.ausbreitung == 0.
                || t.flansch_as <= 0.
            {
                return Err(
                    "Gurtkörbe, Überstand, Fugenabschnitt und Querbewehrung ergänzen".into(),
                );
            }
            if let Some(j) = &self.fugen {
                j.pruefen()?
            }
        } else if self.fugen.is_some() {
            return Err("Fuge nur bei T-Profil".into());
        }
        let mut bars = vec![];
        for part in 0..if q.hf > 0. { 3 } else { 1 } {
            let (center, w, h, bottom, db, d, ns) = if part == 0 {
                (0., q.bw, q.h, 0., t.buegel, t.phi, t.anzahl)
            } else {
                (
                    (if part == 1 { -1. } else { 1. }) * (q.b + q.bw) / 4.,
                    (q.b - q.bw) / 2.,
                    q.hf,
                    q.h - q.hf,
                    self.db,
                    [self.df; 2],
                    self.lagen,
                )
            };
            let c = d.map(|x| t.deckung + db + x / 2.);
            if h - c[0] - c[1] < (d[0] + d[1]) / 2. + 20f64.max(t.korn + 5.) {
                return Err("Höhe für getrennte Stablagen unzureichend".into());
            }
            let vert = if part == 0 { self.seitlich } else { 0 };
            let step = (h - c[0] - c[1]) / (vert + 1) as f64;
            if step > self.pitch
                || step
                    < 20f64.max(t.korn + 5.).max(self.ds).max(d[0]).max(d[1])
                        + self.ds.max(d[0]).max(d[1])
            {
                return Err("Vertikale Eck- und Seitenstabteilung prüfen".into());
            }
            for i in 0..2 {
                let pitch = (w - 2. * c[i]) / (ns[i] - 1) as f64;
                if pitch > self.pitch || pitch - d[i] < 20f64.max(t.korn + 5.).max(d[i]) {
                    return Err("Lichte Stababstände und Umfangsteilung prüfen".into());
                }
                for j in 0..ns[i] {
                    let corner = j == 0 || j + 1 == ns[i];
                    let length = if corner { (pitch + step) / 2. } else { pitch };
                    let zone =
                        (2.5 * c[i]).min(h / 2.) * (if corner { c[i] + pitch / 2. } else { pitch });
                    bars.push(Stab {
                        teil: part,
                        y: center - w / 2. + c[i] + j as f64 * pitch,
                        z: bottom + if i == 0 { c[i] } else { h - c[i] },
                        d: d[i],
                        a: area(d[i]),
                        rand: c[i],
                        umfang: length,
                        zone,
                    });
                }
            }
            for side in [-1., 1.] {
                for j in 1..=vert {
                    let rand = t.deckung + db + self.ds / 2.;
                    bars.push(Stab {
                        teil: part,
                        y: side * (w / 2. - rand),
                        z: bottom + c[0] + step * j as f64,
                        d: self.ds,
                        a: area(self.ds),
                        rand,
                        umfang: step,
                        zone: step * (2.5 * rand).min(w / 2.),
                    });
                }
            }
        }
        Ok(bars)
    }
    fn zellen(&self, t: &Balken, q: &Q) -> Vec<[f64; 5]> {
        let mut cells = vec![[q.bw, q.h, t.tef, t.buegel, t.abstand]];
        if q.hf > 0. {
            cells.extend([[(q.b - q.bw) / 2., q.hf, self.tf, self.db, self.sf]; 2])
        }
        cells
    }
    pub(super) fn torsion(
        &self,
        t: &Balken,
        q: &Q,
        bars: &[Stab],
        p: &stabschnitt::Probe,
        de: bool,
    ) -> R<(f64, Value, Vec<f64>, Vec<f64>)> {
        let cells = self.zellen(t, q);
        let js: Vec<_> = cells
            .iter()
            .map(|a| Netz::rechteck(a[0] / 1000., a[1] / 1000.)[3])
            .collect();
        let sum = js.iter().sum::<f64>();
        let [_, vy, vz, mt, _, _] = p.values;
        if t.cot != 1. {
            return Err("Räumliches Fachwerk benötigt cot θ = 1".into());
        }
        let mut eta = 0f64;
        let mut result = vec![];
        let mut flows = vec![];
        let mut reserves = vec![0.; bars.len()];
        for (j, [w, h, te, d, s]) in cells.into_iter().enumerate() {
            let part = mt * js[j] / sum;
            let ak = (w - te) * (h - te);
            let uk = 2. * (w + h - 2. * te);
            let flow = part.abs() * 1e6 / (2. * ak);
            flows.push(flow);
            if mt.abs() > 1e-7
                && (s > uk / 8. + 1e-8
                    || s > w.min(h)
                    || bars.iter().filter(|x| x.teil == j).any(|x| {
                        if de {
                            (te - 2. * x.rand).abs() > 1e-6
                        } else {
                            te + 1e-6 < 2. * x.rand
                        }
                    }))
            {
                return Err(format!(
                    "Zelle {j} · Bügelabstand, Eckstäbe und Ersatzwanddicke für Torsion prüfen"
                ));
            }
            let v = if j == 0 { vz.abs() * 1e3 } else { 0. };
            let y = if j == 0 { vy.abs() * 1e3 } else { 0. };
            let strut = t.nu * q.fcd / 2.;
            let vr = w * t.z * strut;
            let yr = h * self.zy * strut;
            let tr = 2. * ak * te * strut;
            let interaction = v / vr + y / yr + part.abs() * 1e6 / tr;
            let legs = area(d) / s;
            let tz = flow / q.fyd;
            let need_z = tz
                + if j == 0 {
                    (v / (2. * t.z * q.fyd)).max(t.rho_w * w / 2.)
                } else {
                    0.
                };
            let need_y = tz
                + if j == 0 && y > 1e-5 {
                    (y / (2. * self.zy * q.fyd)).max(t.rho_w * h / 2.)
                } else {
                    0.
                };
            let mut ratio = interaction.max(need_z.max(need_y) / legs);
            let perimeter: f64 = bars.iter().filter(|x| x.teil == j).map(|a| a.umfang).sum();
            for (i, bar) in bars.iter().enumerate().filter(|(_, a)| a.teil == j) {
                let mut force = flow * uk * bar.umfang / perimeter;
                if j == 0 {
                    // Zusätzliche Längszugkraft beider Fachwerke. Beide gegenüberliegenden Ränder reservieren.
                    let row = if bar.z < q.h / 2. { 0 } else { 1 };
                    if (bar.z - if row == 0 { q.c[0] } else { q.h - q.c[1] }).abs() < 1e-6 {
                        force += v * 0.5 * bar.a / q.bars[row];
                    }
                    let side_area: f64 = bars
                        .iter()
                        .filter(|a| {
                            a.teil == 0
                                && (a.y.abs() + a.rand - w / 2.).abs() < 1e-6
                                && a.y.signum() == bar.y.signum()
                        })
                        .map(|a| a.a)
                        .sum();
                    if (bar.y.abs() + bar.rand - w / 2.).abs() < 1e-6 {
                        force += y * 0.5 * bar.a / side_area;
                    }
                }
                reserves[i] = force / bar.a;
                ratio = ratio.max(reserves[i] / q.fyd);
            }
            eta = eta.max(ratio);
            result.push(json!({"cell":j,"Jm4":js[j],"fraction":js[j]/sum,"MtKNm":part,"Ak":ak,"uk":uk,"tef":te,"flowNmm":flow,"AsLong":flow*uk/q.fyd,"linksProvided":legs,"verticalRequired":need_z,"horizontalRequired":need_y,"VRdzKN":vr/1000.,"VRdyKN":yr/1000.,"TRdKNm":tr/1e6,"interaction":interaction,"ratio":ratio}));
        }
        Ok((eta, json!(result), flows, reserves))
    }
}

impl Raum {
    pub(super) fn punkt(
        &self,
        t: &Balken,
        q: &Q,
        bars: &[Stab],
        p: &stabschnitt::Probe,
        kind: &str,
        de: bool,
        length: f64,
        j: f64,
        g: f64,
    ) -> R<(f64, Value, [f64; 2])> {
        let [n, _, _, mt, my, mz] = p.values;
        let target = [n, my, mz];
        let uls = kind == "ULS_STR";
        let dauer = kind == "SLS_QP";
        let (steel_ratio, cells, flows, reserve) = self.torsion(t, q, bars, p, de)?;
        let mut eta = if uls { steel_ratio } else { 0. };
        let ec = q.ec / if dauer { 1. + t.kriechen } else { 1. };
        let cs = if dauer { t.schwinden } else { 0. };
        let linear = q.ebene(bars, target, ec, cs, false, false)?;
        let zug = linear.beton[1] * ec / 1000.;
        let cracked = uls || zug > t.fcteff;
        let zeta = if uls {
            1.
        } else if cracked {
            1. - (if dauer { 0.5 } else { 1. }) * (t.fcteff / zug).powi(2)
        } else {
            0.
        };
        let a = if cracked {
            q.ebene(bars, target, ec, cs, uls, true)?
        } else {
            q.ebene(bars, target, ec, cs, false, false)?
        };
        let k = std::array::from_fn::<_, 2, _>(|i| {
            (linear.eps[i + 1] * (1. - zeta) + a.eps[i + 1] * zeta)
                / if i == 0 { q.h } else { q.b }
                / 1000.
        });
        let mut diag = vec![];
        let mut wk = [0f64; 3];
        let mut concrete = if uls {
            (-a.beton[0] / 3.5).max(-(4. * a.beton[0] + 3. * a.beton[1]) / 14.)
        } else {
            -a.beton[0] * ec / (1000. * t.fck * t.spann[usize::from(dauer)])
        };
        if !uls && concrete < 0. {
            concrete = 0.
        }
        eta = eta.max(concrete);
        let twist = 1000. * mt.abs() / (j * g);
        let mut shear = 0f64;
        if !uls {
            for (i, cell) in self.zellen(t, q).iter().enumerate() {
                shear = shear.max(flows[i] / cell[2])
            }
            eta = eta.max(shear / self.sigma_t).max(twist / self.twist);
        }
        let mut anchor = vec![];
        for (i, bar) in bars.iter().enumerate() {
            let strain = a
                .eps
                .iter()
                .zip(q.punkt(bar.y, bar.z))
                .map(|(x, y)| x * y)
                .sum::<f64>();
            let stress = a.stab[i];
            let mut w = 0.;
            let mut sr = 0.;
            let r = if uls {
                let required = stress.max(0.) + reserve[i];
                if p.x_m.abs() < 1e-8 || (length - p.x_m).abs() < 1e-8 {
                    let end = usize::from(p.x_m > 1e-8);
                    let fbd = 2.25 * t.fctd * t.verbund[usize::from(bar.z > q.h / 2.)];
                    let lb = (bar.d * required / (4. * fbd))
                        .max(t.mind_l * bar.d)
                        .max(100.)
                        .max(t.linie[end]);
                    eta = eta.max(lb / t.anker[end]);
                    anchor.push(json!({"bar":i,"end":end,"fbd":fbd,"lbRequired":lb,"available":t.anker[end]}));
                }
                (required / q.fyd)
                    .max(stress.abs() / q.fyd)
                    .max(strain.abs() / self.eps_max)
            } else {
                if cracked && stress > 0. {
                    let rho = bar.a / bar.zone;
                    let delta = (stress - t.kt * t.fcteff / rho * (1. + 200000. / q.ec * rho))
                        .max(0.6 * stress)
                        / 200000.;
                    sr = t.riss[1] * (bar.rand - bar.d / 2.) + t.riss[0] * t.riss[2] * bar.d / rho;
                    if de {
                        sr = sr.min(stress * bar.d / (3.6 * t.fcteff))
                    }
                    w = sr * delta;
                    wk[bar.teil] = wk[bar.teil].max(w);
                }
                (stress.abs() / (t.spann[2] * t.fyk)).max(w / t.wmax)
            };
            eta = eta.max(r);
            diag.push(json!({"bar":i,"strainPermille":strain,"sigma":stress,"addedMPa":if uls{reserve[i]}else{0.},"sr":sr,"width":w,"ratio":r}));
        }
        let equilibrium = [
            a.kraft[0] / 1e3,
            a.kraft[1] * q.h / 1e6,
            a.kraft[2] * q.b / 1e6,
        ];
        let mut out = json!({"target":target,"resultant":equilibrium,"steps":a.schritte,"planePermille":a.eps,"concreteEdgePermille":a.beton,"concreteRatio":concrete,"partForceKN":a.anteile,"slabForceKN":a.platte,"bars":diag,"cells":cells,"flow":flows,"anchorage":anchor});
        if !uls {
            out["service"] = json!({"wk":wk,"zeta":zeta,"EcEff":ec,"curvature":k,"twistMradM":twist,"tauMPa":shear,"cracked":cracked});
        }
        Ok((eta, out, k))
    }
}
