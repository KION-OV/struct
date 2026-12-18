//! KLH®-CLT, ETA-06/0138, Anhang 4. Einheitsstreifen von 1 mm.
//! Die Membran benutzt technische Gleitung, das Drillmoment die doppelte
//! gemischte Krümmung. Erst T^T C T drehen, niemals getrennte Skalar-Ersatz-E.
use super::*;

pub(super) const TYPEN: &[(&str, &[u16], [u32; 3])] = &[
    // Dicke von −z nach +z, GA_x, GA_y und GA2 bereits schubkorrigiert in kN/m.
    // Quelle je Zeile unter https://www.klhdesigner.at/de/dataplus/klh-<slug>
    ("3s-60-tl", &[20, 20, 20], [4420, 11500, 18800]),
    ("3s-70-tl", &[20, 30, 20], [4450, 17200, 22000]),
    ("3s-80-tl", &[30, 20, 30], [7150, 11500, 25100]),
    ("3s-100-tl", &[40, 20, 40], [10500, 11500, 31400]),
    ("3s-110-tl", &[40, 30, 40], [9260, 17200, 34500]),
    ("3s-120-tl", &[40, 40, 40], [8840, 23000, 37600]),
    ("5s-100-tl", &[20, 20, 20, 20, 20], [7980, 4420, 33700]),
    ("5s-110-tl", &[20, 20, 30, 20, 20], [10100, 4450, 37100]),
    ("5s-120-tl", &[30, 20, 20, 20, 30], [10200, 4420, 40500]),
    ("5s-140-tl", &[40, 20, 20, 20, 40], [12700, 4420, 47200]),
    ("5s-150-tl", &[40, 20, 30, 20, 40], [15000, 4450, 50600]),
    ("5s-160-tl", &[40, 20, 40, 20, 40], [17600, 4710, 54000]),
    ("5s-180-tl", &[40, 30, 40, 30, 40], [16200, 6600, 60700]),
    ("5s-190-tl", &[40, 40, 30, 40, 40], [14100, 9260, 64100]),
    ("5s-200-tl", &[40, 40, 40, 40, 40], [16000, 8840, 67500]),
    (
        "7s-200-tl",
        &[20, 40, 20, 40, 20, 40, 20],
        [13000, 17600, 67500],
    ),
    (
        "7s-240-tl",
        &[30, 40, 30, 40, 30, 40, 30],
        [17600, 16200, 81000],
    ),
];
pub(super) fn typname(slug: &str) -> String {
    format!("KLH {}", slug.replace("-tl", " DL").replace('-', " "))
}
const E0: f64 = 12000.;
const G0: f64 = 690.;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Aufbau {
    pub(super) werk_w: bool,
    pub(super) querformat: bool,
    pub(super) winkel_grad: f64,
    pub(super) lagen: Vec<Lage>,
    pub(super) schub: Modell,
    pub(super) schub_kn_m: [f64; 3],
    pub(super) schubbeleg: String,
    pub(super) drillanteil: f64,
    pub(super) produktbeleg: String,
    pub(super) geometrie: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Lage {
    pub dicke_mm: f64,
    pub quer: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub(super) enum Modell {
    #[default]
    Katalog,
    Eta60,
    Belegt,
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct Zone {
    pub lage: usize,
    pub achse: usize,
    pub unten_mm: f64,
    pub oben_mm: f64,
    pub anteil_i_mm3: f64,
    pub s_max_mm2: [f64; 2],
    pub bei_z_mm: [f64; 2],
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct Schnitt {
    pub hoehe_mm: f64,
    pub lagen: Vec<Zone>,
    pub n: [usize; 2],
    pub kreuzfugen: usize,
    pub a_mm: [f64; 2],
    pub h_eff_mm: [f64; 2],
    pub i_mm3: [f64; 2],
    pub w_mm2: [f64; 2],
    pub kennwerte_je_m: Kennwerte,
    pub modellquelle: String,
    pub hauptwerte: [f64; 8],
    pub matrix: [[f64; 8]; 8],
    pub mass_m: [f64; 2],
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct Kennwerte {
    pub ea_kn: [f64; 2],
    pub ei_kn_m2: [f64; 2],
    pub d66_kn_m2: f64,
    pub ga_kn: [f64; 2],
    pub ga2_kn: f64,
    pub m_rk_knm: [f64; 2],
    pub v_roll_rk_kn: [Option<f64>; 2],
    pub v_lamelle_rk_kn: [f64; 2],
    pub n_zug_rk_kn: [f64; 2],
    pub n_druck_rk_kn: [f64; 2],
}
fn drehen(d: [f64; 8], winkel: f64) -> [[f64; 8]; 8] {
    let (s, c) = winkel.to_radians().sin_cos();
    let mut t = [[0.; 8]; 8];
    let (x, y, z) = (c * c, s * s, c * s);
    for o in [0, 3] {
        t[o][o..o + 3].copy_from_slice(&[x, y, z]);
        t[o + 1][o..o + 3].copy_from_slice(&[y, x, -z]);
        t[o + 2][o..o + 3].copy_from_slice(&[-2. * z, 2. * z, x - y]);
    }
    t[6][6] = c;
    t[6][7] = s;
    t[7][6] = -s;
    t[7][7] = c;
    let mut a = [[0.; 8]; 8];
    for i in 0..8 {
        for j in 0..=i {
            a[i][j] = (0..8).map(|k| t[k][i] * d[k] * t[k][j]).sum();
            a[j][i] = a[i][j];
        }
    }
    a
}
// Schnittgrößen sind Arbeitspartner der technischen Dehnungen und Krümmungen.
pub(super) fn kraefte(r: [f64; 8], winkel: f64) -> [f64; 8] {
    let (s, c) = winkel.to_radians().sin_cos();
    let mut a = [0.; 8];
    for i in [0, 3] {
        let (x, y, xy) = (r[i], r[i + 1], r[i + 2]);
        a[i] = c * c * x + s * s * y + 2. * s * c * xy;
        a[i + 1] = s * s * x + c * c * y - 2. * s * c * xy;
        a[i + 2] = s * c * (y - x) + (c * c - s * s) * xy;
    }
    a[6] = c * r[6] + s * r[7];
    a[7] = -s * r[6] + c * r[7];
    a
}
impl Aufbau {
    pub(super) fn typ(&mut self, slug: &str) {
        if let Some((_, folge, _)) = TYPEN.iter().find(|t| t.0 == slug) {
            self.querformat = false;
            self.schub = Modell::Katalog;
            self.schub_kn_m = [0.; 3];
            self.schubbeleg.clear();
            self.drillanteil = 0.5;
            self.lagen = folge
                .iter()
                .enumerate()
                .map(|(i, &t)| Lage {
                    dicke_mm: f64::from(t),
                    quer: i % 2 == 1,
                })
                .collect();
        }
    }
    pub(super) fn katalog(&self) -> Option<(&'static str, [f64; 3])> {
        (!self.querformat)
            .then(|| {
                TYPEN
                    .iter()
                    .find(|(_, d, _)| {
                        d.len() == self.lagen.len()
                            && d.iter().zip(&self.lagen).enumerate().all(|(i, (&t, z))| {
                                z.dicke_mm == f64::from(t) && z.quer == (i % 2 == 1)
                            })
                    })
                    .map(|(slug, _, werte)| (*slug, werte.map(f64::from)))
            })
            .flatten()
    }
    pub(super) fn hoehe(&self) -> f64 {
        self.lagen.iter().map(|z| z.dicke_mm).sum()
    }
    pub(super) fn achsen(&self, b: [Punkt; 3]) -> [Punkt; 3] {
        let (s, c) = self.winkel_grad.to_radians().sin_cos();
        [
            std::array::from_fn(|i| c * b[0][i] + s * b[1][i]),
            std::array::from_fn(|i| c * b[1][i] - s * b[0][i]),
            b[2],
        ]
    }
    pub(super) fn schnitt(&self) -> R<Schnitt> {
        let h = self.hoehe();
        if !(3..=18).contains(&self.lagen.len())
            || !ok(h, 60., 360.)
            || self.lagen[0].quer
            || self.lagen.iter().any(|a| !ok(a.dicke_mm, 10., 45.))
            || !self.lagen.iter().eq(self.lagen.iter().rev())
        {
            return Err("3 bis 18 symmetrische Brettlagen, außen x, je 10–45 mm und gesamt 60–360 mm nach ETA und Leistungserklärung eintragen.".into());
        }
        if !ok(self.winkel_grad, -360., 360.) || !ok(self.drillanteil, 0.0001, 0.5) {
            return Err("Winkel zur Schalenachse und positiven Anteil der Volldrillsteifigkeit bis höchstens 0,50 angeben.".into());
        }
        let mut a = [0.; 2];
        let mut ie = [0.; 2];
        let mut he = [0_f64; 2];
        let mut n = [0usize; 2];
        let mut kreuz = 0;
        let mut block = 0.;
        let mut z = -0.5 * h;
        let mut lagen = Vec::new();
        for (i, q) in self.lagen.iter().enumerate() {
            if i > 0 && self.lagen[i - 1].quer != q.quer {
                kreuz += 1;
                block = 0.;
            }
            block += q.dicke_mm;
            if block > 90. + EPS {
                return Err("Parallele Lagen dürfen zusammen höchstens 90 mm dick sein.".into());
            }
            let oben = z + q.dicke_mm;
            let r = usize::from(q.quer);
            n[r] += 1;
            a[r] += q.dicke_mm;
            he[r] = he[r].max(2. * z.abs().max(oben.abs()));
            let teil = (oben.powi(3) - z.powi(3)) / 3.;
            ie[r] += teil;
            lagen.push(Zone {
                lage: i + 1,
                achse: r,
                unten_mm: z,
                oben_mm: oben,
                anteil_i_mm3: teil,
                s_max_mm2: [0.; 2],
                bei_z_mm: [0.; 2],
            });
            z = oben;
        }
        if kreuz < 2 || n.contains(&0) {
            return Err(
                "Beide Haupttragrichtungen und mindestens zwei gekreuzte Klebefugen erforderlich."
                    .into(),
            );
        }
        let mut s_roll = [0_f64; 2];
        let mut s_lam = [0_f64; 2];
        // S_net(z) ist auf jeder Querlage konstant. In einer Längslage
        // liegt sein größter Betrag am der neutralen Faser nächsten Punkt.
        let mut oberhalb = [0_f64; 2];
        for q in lagen.iter_mut().rev() {
            for j in 0..2 {
                let z0 = 0_f64.clamp(q.unten_mm, q.oben_mm);
                let mut wert = oberhalb[j];
                if j == q.achse {
                    wert += (q.oben_mm.powi(2) - z0.powi(2)) * 0.5;
                    oberhalb[j] += (q.oben_mm.powi(2) - q.unten_mm.powi(2)) * 0.5;
                    s_lam[j] = s_lam[j].max(wert.abs());
                } else if z0.abs() < 0.5 * he[j] - EPS {
                    s_roll[j] = s_roll[j].max(wert.abs());
                } else {
                    wert = 0.;
                }
                q.s_max_mm2[j] = wert.abs();
                q.bei_z_mm[j] = z0;
            }
        }
        let (ga, quelle) = match self.schub {
            Modell::Katalog => {
                let (typ, werte) = self.katalog().ok_or(
                    "Kein passender DL-Typ. Belegte Schubsteifigkeiten für diesen Aufbau angeben.",
                )?;
                (
                    werte,
                    format!("https://www.klhdesigner.at/de/dataplus/klh-{typ}"),
                )
            }
            Modell::Eta60 | Modell::Belegt => {
                let [x, y, xy] = self.schub_kn_m;
                if !beleg(&self.schubbeleg) || !ok(xy, 0.001, G0 * h) {
                    return Err("Scheibenschubsteifigkeit GA2 in kN/m und Quelle des konkreten Aufbaus fehlen.".into());
                }
                if self.schub == Modell::Eta60 {
                    (
                        [60. * he[0] / 1.2, 60. * he[1] / 1.2, xy],
                        format!(
                            "ETA Anhang 4, 2.1.2 · G global 60 MPa, Schubkorrektur 1,2. GA2 aus {}",
                            self.schubbeleg
                        ),
                    )
                } else {
                    if !ok(x, 0.001, G0 * he[0]) || !ok(y, 0.001, G0 * he[1]) {
                        return Err(
                            "Beide korrigierten Schubsteifigkeiten GA in kN/m prüfen.".into()
                        );
                    }
                    ([x, y, xy], self.schubbeleg.clone())
                }
            }
        };
        let ea = a.map(|x| x * E0);
        let ei = ie.map(|x| x * E0 / 1e6);
        let w = std::array::from_fn(|r| 2. * ie[r] / he[r]);
        let d66 = self.drillanteil * G0 * h.powi(3) / 12e6;
        let d = [ea[0], ea[1], ga[2], ei[0], ei[1], d66, ga[0], ga[1]];
        let k = Kennwerte {
            ea_kn: ea,
            ei_kn_m2: ei,
            d66_kn_m2: d66,
            ga_kn: [ga[0], ga[1]],
            ga2_kn: ga[2],
            m_rk_knm: w.map(|x| 24. * x / 1000.),
            v_roll_rk_kn: std::array::from_fn(|r| {
                (s_roll[r] > EPS).then(|| 1.2 * ie[r] / s_roll[r])
            }),
            v_lamelle_rk_kn: std::array::from_fn(|r| 2.7 * ie[r] / s_lam[r]),
            n_zug_rk_kn: a.map(|x| 16.5 * x),
            n_druck_rk_kn: a.map(|x| 24. * x),
        };
        if d.iter().any(|&v| !v.is_finite() || v <= 0.) {
            return Err("Unzulässige Schichtsteifigkeit.".into());
        }
        Ok(Schnitt {
            hoehe_mm: h,
            lagen,
            n,
            kreuzfugen: kreuz,
            a_mm: a,
            h_eff_mm: he,
            i_mm3: ie,
            w_mm2: w,
            kennwerte_je_m: k,
            modellquelle: quelle,
            hauptwerte: d,
            matrix: drehen(d, self.winkel_grad),
            mass_m: [0.; 2],
        })
    }
}
