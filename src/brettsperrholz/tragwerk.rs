//! Anhang 4 Abschnitte 3.1, 3.2, 3.4, 3.8, 3.10, 3.11 und 3.14.
//! Je Prüfort ein gemeinsamer Schnittgrößensatz, ohne Hüllwerte zu mischen.
use super::*;
use netz::Feld;
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub(super) struct Ort {
    pub element: usize,
    pub knoten: usize,
    pub xy_m: [f64; 2],
    pub schnitt: [f64; 8],
}
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub(super) struct Pruefwert {
    pub ort: Ort,
    pub lage: usize,
    pub z_mm: f64,
    pub wert: f64,
    pub grenze: f64,
    pub eta: f64,
}
impl Pruefwert {
    fn pruefen(&mut self, ort: Ort, lage: usize, z_mm: f64, wert: f64, grenze: f64) -> R<()> {
        let eta = wert.abs() / grenze;
        if !eta.is_finite() || grenze <= 0. {
            return Err("Unzulässige Beanspruchung oder Tragfähigkeit.".into());
        }
        if self.grenze == 0. || eta > self.eta {
            *self = Self {
                ort,
                lage,
                z_mm,
                wert,
                grenze,
                eta,
            };
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Default, Serialize)]
pub(super) struct Richtung {
    pub ksys_platte: f64,
    pub ksys_scheibe: f64,
    pub ft0d: f64,
    pub fc0d: f64,
    pub fmd: f64,
    pub fvd: f64,
    pub frd: f64,
    pub zug: Pruefwert,
    pub druck: Pruefwert,
    pub biegung: Pruefwert,
    pub laengs_interaktion: Pruefwert,
    pub lamellenschub: Pruefwert,
    pub rollschub: Option<Pruefwert>,
    pub scheibenschub_richtungsprobe: Pruefwert,
    pub lagen_am_lesepunkt: Vec<Spannung>,
    pub eta: f64,
    pub massgebend: &'static str,
    pub bestimmend: Ort,
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct Spannung {
    lage: usize,
    z_mm: [f64; 2],
    sigma_n: Option<f64>,
    sigma_m: Option<[f64; 2]>,
    sigma_gesamt: Option<[f64; 2]>,
    s_net_mm2: f64,
    tau_v: f64,
    bei_z_mm: f64,
    schubart: &'static str,
}
#[derive(Serialize)]
pub(super) struct Gzt {
    pub kled: Dauer,
    pub kmod: f64,
    pub gamma_m: f64,
    pub richtungen: [Richtung; 2],
    pub schubfluss_n_mm: Pruefwert,
    pub max_drillmoment_knm_m: Ort,
    pub eta: f64,
    pub massgebend: String,
    pub druck: bool,
    pub element_eta: Vec<f64>,
}
fn fv(t: f64) -> f64 {
    let tab = [(19., 8.4), (20., 8.2), (30., 6.2), (40., 4.6), (45., 3.9)];
    let d = t.clamp(19., 45.);
    for pair in tab.windows(2) {
        let [(a, u), (b, v)] = [pair[0], pair[1]];
        if d <= b {
            return u + (v - u) * (d - a) / (b - a);
        }
    }
    3.9
}
fn schubwiderstand(q: &Schnitt, j: usize) -> (f64, usize) {
    // Zusätzliche Richtungsprobe 3.14.2 ohne Erhöhung der Schubfestigkeit.
    // Innenlagen erhalten gemäß Tabelle 5 den höheren Schubkraftanteil,
    // sofern in dieser Richtung auch Decklagen vorhanden sind.
    let mut vor = 0.;
    let mut nach = 0.;
    let mut t_eff = 0.;
    let mut max = 0.;
    let mut lage = 0;
    for z in q.lagen.iter().filter(|x| x.achse == j) {
        let dicke = z.oben_mm - z.unten_mm;
        let rand = j == 0 && q.lagen[..z.lage].iter().all(|l| l.achse == j);
        let ende = j == 0 && q.lagen[z.lage - 1..].iter().all(|l| l.achse == j);
        let f = if j != 0 || rand || ende { 1. } else { 1.25 };
        if rand {
            vor += dicke;
        } else if ende {
            nach += dicke;
        } else {
            t_eff += f * dicke;
        }
        let wert = f / fv(dicke);
        if wert > max {
            max = wert;
            lage = z.lage;
        }
    }
    ((t_eff + vor.min(45.) + nach.min(45.)) / max, lage)
}
fn ksys(b: f64) -> f64 {
    // Kein positiver Systemeffekt. Ohne Breitenbeleg oder bis 200 mm ×0,90.
    if b <= 200. {
        0.9
    } else {
        1.
    }
}
impl Richtung {
    fn neu(p: &Platte, q: &Schnitt, j: usize, k: f64) -> Self {
        let ks = if q.n[j] == 1 { 0.9 } else { 1. };
        let kp = ksys(p.breite_mm[j]);
        Self {
            ksys_platte: kp,
            ksys_scheibe: ks,
            ft0d: 16.5 * k * ks,
            fc0d: 24. * k * ks,
            fmd: 24. * k * kp,
            // Bei geringer wirksamer Breite zusätzlich höchstens ksys = 0,90.
            fvd: 2.7 * k * p.kv[j] * kp,
            frd: 1.2 * k * p.kv[j] * kp,
            rollschub: q.kennwerte_je_m.v_roll_rk_kn[j].map(|_| Pruefwert::default()),
            ..Default::default()
        }
    }
    fn pruefen(&mut self, ort: Ort, q: &Schnitt, j: usize, scheibe: (f64, usize)) -> R<f64> {
        let r = ort.schnitt;
        let n = r[j] / q.a_mm[j];
        let m = r[j + 3] * 1000. / q.i_mm3[j];
        let eta_n = n.abs() / if n >= 0. { self.ft0d } else { self.fc0d };
        let mut eta = eta_n;
        self.zug.pruefen(ort, 0, 0., n.max(0.), self.ft0d)?;
        self.druck.pruefen(ort, 0, 0., n.min(0.), self.fc0d)?;
        for z in &q.lagen {
            if z.achse == j {
                for h in [z.unten_mm, z.oben_mm] {
                    let bm = m * h;
                    self.biegung.pruefen(ort, z.lage, h, bm, self.fmd)?;
                    // Lineare Addition der gleichsinnigen Längsspannungen.
                    // Keine günstige Abminderung des Druckanteils.
                    let sum = if n * bm >= 0. {
                        eta_n + bm.abs() / self.fmd
                    } else {
                        eta_n.max(bm.abs() / self.fmd)
                    };
                    self.laengs_interaktion.pruefen(ort, z.lage, h, sum, 1.)?;
                    eta = eta.max(sum);
                }
            }
            let tau = r[6 + j] * z.s_max_mm2[j] / q.i_mm3[j];
            if z.achse == j {
                self.lamellenschub
                    .pruefen(ort, z.lage, z.bei_z_mm[j], tau, self.fvd)?;
                eta = eta.max(tau.abs() / self.fvd);
            } else if let Some(w) = &mut self.rollschub {
                if z.s_max_mm2[j] > EPS {
                    w.pruefen(ort, z.lage, z.bei_z_mm[j], tau, self.frd)?;
                    eta = eta.max(tau.abs() / self.frd);
                }
            }
        }
        let (grenze, lage) = scheibe;
        self.scheibenschub_richtungsprobe
            .pruefen(ort, lage, 0., r[2], grenze)?;
        Ok(eta.max(r[2].abs() / grenze))
    }
    fn abschliessen(&mut self, j: usize, q: &Schnitt) {
        for (name, v) in [
            ("Biegung", self.biegung),
            ("Zug", self.zug),
            ("Druck", self.druck),
            ("N und M", self.laengs_interaktion),
            ("Lamellenschub", self.lamellenschub),
            ("Rollschub", self.rollschub.unwrap_or_default()),
            (
                "Scheibenschub · Richtungsprobe",
                self.scheibenschub_richtungsprobe,
            ),
        ] {
            if self.massgebend.is_empty() || v.eta > self.eta {
                self.eta = v.eta;
                self.massgebend = name;
                self.bestimmend = v.ort;
            }
        }
        let r = self.bestimmend.schnitt;
        self.lagen_am_lesepunkt = q
            .lagen
            .iter()
            .map(|z| {
                let aktiv = z.achse == j;
                let h = [z.unten_mm, z.oben_mm];
                let sn = r[j] / q.a_mm[j];
                let sm = h.map(|u| r[3 + j] * 1000. * u / q.i_mm3[j]);
                Spannung {
                    lage: z.lage,
                    z_mm: h,
                    sigma_n: aktiv.then_some(sn),
                    sigma_m: aktiv.then_some(sm),
                    sigma_gesamt: aktiv.then(|| sm.map(|v| sn + v)),
                    s_net_mm2: z.s_max_mm2[j],
                    tau_v: r[6 + j] * z.s_max_mm2[j] / q.i_mm3[j],
                    bei_z_mm: z.bei_z_mm[j],
                    schubart: if aktiv {
                        "Längsschub"
                    } else if z.s_max_mm2[j] > EPS {
                        "Rollschub"
                    } else {
                        "außerhalb h_eff"
                    },
                }
            })
            .collect();
    }
}

pub(super) struct Modell<'a> {
    pub p: &'a Platte,
    pub q: &'a Schnitt,
    pub feld: &'a Feld,
    pub m: &'a Netz,
    pub national: &'a National,
}
impl Modell<'_> {
    pub fn gzt(&self, fall: &crate::fem::Fall, d: Dauer) -> R<Gzt> {
        let (p, q, b, m, n) = (self.p, self.q, self.feld, self.m, self.national);
        let kmod = d.kmod(n.kmod);
        let k = kmod / n.gamma_m;
        let mut richtungen = [0, 1].map(|j| Richtung::neu(p, q, j, k));
        let scheibe = [0, 1].map(|j| {
            let (r, l) = schubwiderstand(q, j);
            (r * k * richtungen[j].ksys_scheibe, l)
        });
        let mut fluss = Pruefwert::default();
        let mut drill = Ort::default();
        let mut druck = false;
        let mut element_eta = Vec::with_capacity(b.dreiecke.len());
        // Schubfluss je Kreuzungsfuge. Kein Auflagerabzug.
        let limit = 90. * k;
        for z in &b.dreiecke {
            let mut max = 0_f64;
            let e = b.ecken(z, m, fall, q)?;
            for (i, schnitt) in e.into_iter().enumerate() {
                let knoten = z.knoten[i];
                let r = laminat::kraefte(schnitt, p.aufbau.winkel_grad);
                let ort = Ort {
                    element: z.index,
                    knoten,
                    xy_m: b.knoten_m[&knoten],
                    schnitt: r,
                };
                if r.iter().any(|u| !u.is_finite()) {
                    return Err("Nicht endliche lokale Schnittgröße.".into());
                }
                if r[5].abs() > drill.schnitt[5].abs() || element_eta.is_empty() && i == 0 {
                    drill = ort;
                }
                druck |= 0.5 * (r[0] + r[1]) - ((r[0] - r[1]) * 0.5).hypot(r[2]) < -EPS;
                for j in 0..2 {
                    max = max.max(richtungen[j].pruefen(ort, q, j, scheibe[j])?);
                }
                let tv = r[2] / q.kreuzfugen as f64;
                fluss.pruefen(ort, 0, 0., tv, limit)?;
                max = max.max(tv.abs() / limit);
            }
            element_eta.push(max);
        }
        let mut eta = fluss.eta;
        let mut massgebend = "Schubfluss je gekreuzter Fuge".to_string();
        for j in 0..2 {
            let a = &mut richtungen[j];
            a.abschliessen(j, q);
            if a.eta > eta {
                eta = a.eta;
                massgebend = format!("{} · {}", ["x", "y"][j], a.massgebend);
            }
        }
        Ok(Gzt {
            kled: d,
            kmod,
            gamma_m: n.gamma_m,
            richtungen,
            schubfluss_n_mm: fluss,
            max_drillmoment_knm_m: drill,
            eta,
            massgebend,
            druck,
            element_eta,
        })
    }
}
