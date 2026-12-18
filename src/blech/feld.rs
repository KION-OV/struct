//! Schubfeld und gleichzeitiger N–M–V-Nachweis. Die Intervallobergrenze
//! bleibt von den tatsächlich gleichzeitig auftretenden Werten getrennt.
use super::{
    querschnitt::{self, Blech},
    *,
};

#[derive(Serialize)]
pub(super) struct Feld {
    pub von_m: f64,
    pub bis_m: f64,
    pub a_mm: f64,
    pub starr: bool,
    pub k_tau: f64,
    pub tau_cr_mpa: f64,
    pub lambda_w: f64,
    pub chi_w: f64,
    pub grenze_hw_tw: f64,
    pub schubbeulen: bool,
    pub vbw_kn: f64,
    pub grenze_kn: f64,
    pub breite_bf_mm: f64,
    pub c_mm: f64,
    pub vbf0_kn: f64,
}
#[derive(Clone, Serialize)]
pub(super) struct Schnitt {
    pub x_m: f64,
    pub ufer: &'static str,
    pub element: usize,
    pub werte: [f64; 6],
    pub eta1: f64,
    pub eta3: f64,
    pub eta1_strich: f64,
    pub eta3_strich: f64,
    pub mf_knm: f64,
    pub mpl_knm: f64,
    pub v_kn: f64,
    pub vbf_kn: f64,
    pub vb_kn: f64,
    pub ganzer_steg_druck: bool,
    pub interaktion: f64,
    pub formel: &'static str,
    pub schubfluss_n_mm: f64,
    pub naht_rd_n_mm: Option<f64>,
    pub naht: f64,
    pub ausnutzung: f64,
}
#[derive(Serialize)]
pub(super) struct Pruefung {
    pub massgebend: Schnitt,
    pub maximalwerte: [f64; 6],
    pub eta1_max: f64,
    pub eta3_max: f64,
    pub interaktion_max: f64,
    pub naht_max: f64,
    pub v_max_kn: f64,
    pub druck_oben_mpa: f64,
    pub auswertungen: usize,
    pub intervallgrenze: f64,
}
pub(super) struct Kontext<'a> {
    pub v: &'a Traeger,
    pub g: &'a Grundlagen,
    pub q: &'a Blech,
    pub f: &'a Feld,
}
impl Feld {
    pub fn alle(v: &Traeger, g: &Grundlagen, q: &Blech) -> Vec<Self> {
        let x = v.steifen(g);
        let hw = g.hw();
        let tw = q.steg_mm;
        x.windows(2)
            .enumerate()
            .map(|(i, w)| {
                let a = (w[1] - w[0]) * 1000.;
                let erste = i == 0;
                let letzte = i + 3 == x.len();
                let frei =
                    erste && v.rand[0].art == Art::Ohne || letzte && v.rand[1].art == Art::Ohne;
                let starr = (!erste || v.rand[0].art == Art::Doppel)
                    && (!letzte || v.rand[1].art == Art::Doppel);
                let k_tau = if frei {
                    5.34
                } else if a >= hw {
                    5.34 + 4. * (hw / a).powi(2)
                } else {
                    4. + 5.34 * (hw / a).powi(2)
                };
                let tau_cr_mpa = k_tau * querschnitt::sigma_e(tw, hw);
                let lambda_w = 0.76 * (g.fy / tau_cr_mpa).sqrt();
                let chi_w = if lambda_w < 0.83 / g.eta {
                    g.eta
                } else if starr && lambda_w >= 1.08 {
                    1.37 / (0.7 + lambda_w)
                } else {
                    0.83 / lambda_w
                };
                let v0 = g.fy * g.aw() / (3_f64.sqrt() * g.gamma1) * 1e-3;
                let grenze_hw_tw = if frei || v.innen.is_empty() {
                    72. * g.eps() / g.eta
                } else {
                    31. * g.eps() * k_tau.sqrt() / g.eta
                };
                let bf = (q.af_druck_mm2 / q.gurt_mm).min(30. * g.eps() * q.gurt_mm);
                let c = a * (0.25 + 1.6 * bf * q.gurt_mm.powi(2) / (tw * hw * hw));
                let vbf0 = if v.flanschbeitrag && !frei {
                    bf * q.gurt_mm.powi(2) * g.fy / (c * g.gamma1) * 1e-3
                } else {
                    0.
                };
                Self {
                    von_m: w[0],
                    bis_m: w[1],
                    a_mm: a,
                    starr,
                    k_tau,
                    tau_cr_mpa,
                    lambda_w,
                    chi_w,
                    grenze_hw_tw,
                    schubbeulen: hw / tw > grenze_hw_tw,
                    vbw_kn: v0 * chi_w,
                    grenze_kn: v0 * g.eta,
                    breite_bf_mm: bf,
                    c_mm: c,
                    vbf0_kn: vbf0,
                }
            })
            .collect()
    }
    pub fn enthaelt(&self, p: &Probe) -> bool {
        if p.x_m < self.von_m - TOL || p.x_m > self.bis_m + TOL {
            return false;
        }
        if (p.x_m - self.von_m).abs() < TOL && p.side == "left" {
            return false;
        }
        if (p.x_m - self.bis_m).abs() < TOL && p.side == "right" {
            return false;
        }
        true
    }
}
impl Kontext<'_> {
    fn moment(&self, n: f64) -> (f64, f64) {
        let q = self.q;
        let g = self.g;
        let nf = 2. * q.af_druck_mm2 * g.fyd() * 1e-3;
        let mf = q.mf_rd_knm * (1. - n.abs() / nf).max(0.);
        // 7.1(4), 5.4(2) und EN 1993-1-1 (6.36). Der axiale Anteil
        // wird konservativ auf die kleinere wirksame Druckfläche bezogen.
        let a = (g.aw() / (2. * q.af_druck_mm2 + g.aw())).min(0.5);
        let npl = nf + g.aw() * g.fyd() * 1e-3;
        let anteil = n.abs() / q.n_rd_kn.min(npl);
        let mpl = q.mpl_rd_knm * ((1. - anteil) / (1. - 0.5 * a)).clamp(0., 1.);
        (mf.min(mpl), mpl)
    }
    fn druck(&self, n: f64, my: f64, mz: f64) -> bool {
        let q = self.q;
        n < -TOL
            && -1000. * n / q.a_eff_mm2
                >= 1e6
                    * (my.abs() * (q.hw_mm / 2. + q.z_my_mm.abs()) / q.iy_eff_mm4
                        + mz.abs() * (q.steg_mm / 2. + q.y_mz_mm.abs()) / q.iz_eff_mm4)
    }
    pub fn schnitt(&self, p: &Probe, druckgrenze: bool) -> Schnitt {
        let (g, q, f) = (self.g, self.q, self.f);
        let [n, vy, vz, t, my, mz] = p.values;
        let (mf, mpl) = self.moment(n);
        let voll = druckgrenze || self.druck(n, my, mz);
        // Die zusätzliche Schubspannung wird bei räumlicher Beanspruchung
        // konservativ auf die Stegfläche bezogen. Der 3D-Nachweis bleibt offen.
        let tau = 1000. * vy.abs() / g.profil.av_el_y_mm2 + 1e6 * t.abs() / g.profil.wt_mm3;
        let v = vz.abs() + tau * g.aw() * 1e-3;
        let eta1 = n.abs() / if n < 0. { q.n_rd_kn } else { q.n_zug_rd_kn }
            + my.abs() / q.m_y_rd_knm
            + mz.abs() / q.m_z_rd_knm;
        let eta1_strich = if mpl > 0. {
            my.abs() / mpl
        } else {
            eta1.max(1.)
        };
        let eta3_strich = v / f.vbw_kn;
        let vbf = if mf > my.abs() && !voll && mz.abs() < TOL && vy.abs() < TOL && t.abs() < TOL {
            f.vbf0_kn * (1. - (my / mf).powi(2))
        } else {
            0.
        };
        let vb = (f.vbw_kn + vbf).min(f.grenze_kn);
        let eta3 = v / vb;
        let (interaktion, formel) = if eta3_strich <= 0.5 {
            (0., "7.1(1) · Schubanteil bis 0,5")
        } else if voll {
            (
                eta1 + (2. * eta3_strich - 1.).powi(2),
                "7.1(4) und (5) · Steg vollständig gedrückt",
            )
        } else if my.abs() < mf {
            (0., "7.1(1) · Moment allein über die Gurte")
        } else if mpl <= 0. {
            (
                eta1.max(1.),
                "7.1(4) · Normalkraft erschöpft den Widerstand",
            )
        } else {
            (
                eta1_strich + (1. - mf / mpl) * (2. * eta3_strich - 1.).powi(2),
                "7.1(1) · reduziertes Mf und Mpl",
            )
        };
        let schubfluss_n_mm = if v <= f.vbw_kn {
            v * 1000. / g.hw()
        } else {
            f.grenze_kn * 1000. / g.hw()
        };
        let naht_rd_n_mm = g
            .geschweisst
            .then(|| 2. * self.v.naht.steg_mm * self.v.naht.fvw(g));
        let naht = naht_rd_n_mm.map_or(0., |w| schubfluss_n_mm / w);
        Schnitt {
            x_m: p.x_m,
            ufer: p.side,
            element: p.element_index,
            werte: p.values,
            eta1,
            eta3,
            eta1_strich,
            eta3_strich,
            mf_knm: mf,
            mpl_knm: mpl,
            v_kn: v,
            vbf_kn: vbf,
            vb_kn: vb,
            ganzer_steg_druck: voll,
            interaktion,
            formel,
            schubfluss_n_mm,
            naht_rd_n_mm,
            naht,
            ausnutzung: eta1.max(eta3).max(interaktion).max(naht),
        }
    }
    pub fn pruefen(&self, werte: &[Probe]) -> R<Pruefung> {
        let mut innen = werte.iter().filter(|x| self.f.enthaelt(x));
        let mut a = innen
            .next()
            .ok_or("Am Beulfeld fehlt die Anfangsstation.")?;
        let mut erg = Pruefung {
            massgebend: self.schnitt(a, false),
            maximalwerte: [0.; 6],
            eta1_max: 0.,
            eta3_max: 0.,
            interaktion_max: 0.,
            naht_max: 0.,
            v_max_kn: 0.,
            druck_oben_mpa: 0.,
            auswertungen: 0,
            intervallgrenze: 0.,
        };
        if (a.x_m - self.f.von_m).abs() > TOL {
            return Err("Schnitt am Feldanfang fehlt.".into());
        }
        erg.punkt(self, a);
        for b in innen {
            erg.punkt(self, b);
            if a.element_index == b.element_index && b.x_m - a.x_m > TOL {
                erg.intervall(self, a, b, 0);
            }
            a = b;
        }
        if (a.x_m - self.f.bis_m).abs() > TOL || !erg.intervallgrenze.is_finite() {
            return Err("Schnitt am Feldende fehlt oder numerisch ungültiger Nachweis.".into());
        }
        Ok(erg)
    }
}
fn mittel(a: &Probe, b: &Probe) -> Probe {
    let v = a.values;
    let u = b.values;
    let l = b.x_m - a.x_m;
    let mut w = std::array::from_fn(|i| 0.5 * (v[i] + u[i]));
    w[4] += l * (v[2] - u[2]) / 8.;
    w[5] -= l * (v[1] - u[1]) / 8.;
    Probe {
        x_m: (a.x_m + b.x_m) / 2.,
        element_index: a.element_index,
        side: "inside",
        values: w,
    }
}
impl Pruefung {
    fn punkt(&mut self, c: &Kontext<'_>, p: &Probe) {
        let s = c.schnitt(p, false);
        self.auswertungen += 1;
        self.eta1_max = self.eta1_max.max(s.eta1);
        self.eta3_max = self.eta3_max.max(s.eta3);
        self.naht_max = self.naht_max.max(s.naht);
        self.interaktion_max = self.interaktion_max.max(s.interaktion);
        self.v_max_kn = self.v_max_kn.max(s.v_kn);
        self.intervallgrenze = self.intervallgrenze.max(s.ausnutzung);
        for (i, &x) in p.values.iter().enumerate() {
            if x.abs() > self.maximalwerte[i].abs() {
                self.maximalwerte[i] = x;
            }
        }
        if s.ausnutzung > self.massgebend.ausnutzung {
            self.massgebend = s;
        }
    }
    fn intervall(&mut self, c: &Kontext<'_>, a: &Probe, b: &Probe, tiefe: u8) {
        // Das Freischnittmodul fügt die Nullstellen beider Querkräfte ein.
        // Auf jedem Teilintervall sind damit N, V und beide Momente monoton.
        let mut grenze = *a;
        let min = |i: usize| {
            let (x, y) = (a.values[i], b.values[i]);
            if x * y <= 0. {
                0.
            } else {
                x.abs().min(y.abs())
            }
        };
        for (i, x) in grenze.values.iter_mut().enumerate() {
            *x = x.abs().max(b.values[i].abs());
        }
        let [n, _, _, _, my, mz] = grenze.values;
        let druck = a.values[0].min(b.values[0]).min(0.);
        let voll = c.druck(druck, min(4), min(5));
        // Der kleinere Normalkraftwiderstand in Druckrichtung liefert die obere Grenze.
        grenze.values[0] = -n;
        let mut oben = c.schnitt(&grenze, voll);
        // Bei Zug im gesamten Intervall den tatsächlichen Zugwiderstand benutzen.
        if druck == 0. {
            grenze.values[0] = n;
            oben = c.schnitt(&grenze, false);
        }
        let sigma = -1000. * druck / c.q.a_eff_mm2 + 1e6 * (my / c.q.wy_mm3 + mz / c.q.wz_mm3);
        self.druck_oben_mpa = self.druck_oben_mpa.max(sigma);
        if oben.ausnutzung > self.massgebend.ausnutzung + 0.0001
            && tiefe < 8
            && self.auswertungen < 12000
        {
            let p = mittel(a, b);
            self.punkt(c, &p);
            self.intervall(c, a, &p, tiefe + 1);
            self.intervall(c, &p, b, tiefe + 1);
        } else {
            self.intervallgrenze = self.intervallgrenze.max(oben.ausnutzung);
            self.v_max_kn = self.v_max_kn.max(oben.v_kn);
        }
    }
}
