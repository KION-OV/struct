//! Wirksame Breiten für getrennten zentrischen Druck und reine Biegung
//! nach 4.3. Das Bruttomodell einschließlich Walzradien bleibt unverändert.
use super::*;

#[derive(Serialize)]
pub(super) struct Platte {
    pub c_mm: f64,
    pub t_mm: f64,
    pub psi: f64,
    pub k_sigma: f64,
    pub lambda: f64,
    pub rho: f64,
    pub rho_c: f64,
    pub druckbreite_mm: f64,
    pub wirksam_mm: f64,
    pub rand1_mm: f64,
    pub rand2_mm: f64,
    pub sigma_cr_mpa: f64,
}
#[derive(Serialize)]
pub(super) struct Blech {
    pub hoehe_mm: f64,
    pub breite_mm: f64,
    pub hw_mm: f64,
    pub steg_mm: f64,
    pub gurt_mm: f64,
    pub brutto_mm2: f64,
    pub epsilon: f64,
    pub klasse_druck: u8,
    pub klasse_my: u8,
    pub klasse_mz: u8,
    pub kappa: f64,
    pub beta: f64,
    pub beta_ult: f64,
    pub gurt_druck: Platte,
    pub gurt_mz: Platte,
    pub steg_druck: Platte,
    pub steg_my: Platte,
    pub af_druck_mm2: f64,
    pub af_zug_mm2: f64,
    pub a_eff_mm2: f64,
    pub a_zug_mm2: f64,
    pub ey_n_mm: f64,
    pub ez_n_mm: f64,
    pub z_my_mm: f64,
    pub y_mz_mm: f64,
    pub iy_eff_mm4: f64,
    pub iz_eff_mm4: f64,
    pub wy_mm3: f64,
    pub wz_mm3: f64,
    pub m_y_rd_knm: f64,
    pub m_z_rd_knm: f64,
    pub n_rd_kn: f64,
    pub n_zug_rd_kn: f64,
    pub mf_rd_knm: f64,
    pub mpl_rd_knm: f64,
    pub steg_knicken_grenze: f64,
    pub rho_min: f64,
}

fn klasse(w: f64, grenzen: [f64; 3]) -> u8 {
    (grenzen.iter().position(|&x| w <= x).unwrap_or(3) + 1) as u8
}
fn beta(k: f64, ort: Bereich) -> f64 {
    if k <= 0.02 {
        return 1.;
    }
    let (b1, b2) = if k <= 0.70 {
        (
            1. / (1. + 6.4 * k * k),
            1. / (1. + 6. * (k - 1. / (2500. * k)) + 1.6 * k * k),
        )
    } else {
        (1. / (5.9 * k), 1. / (8.6 * k))
    };
    let b0 = (0.55 + 0.025 / k).min(1.) * b1;
    match ort {
        Bereich::Feld => b1,
        Bereich::Stuetzmoment | Bereich::Kragarm => b2,
        Bereich::Endauflager => b0,
        Bereich::Huelle => b0.min(b1).min(b2),
    }
}
/// Die freie Gurtkante ist bei schwacher Biegung die stärker gedrückte Kante.
/// Im Steg liegt die stärkere Druckspannung am Druckgurt.
fn platte(c: f64, t: f64, psi: f64, eps: f64, gurt: bool) -> R<Platte> {
    if !zwischen(psi, -3., 1.) || c <= 0. || t <= 0. {
        return Err(
            "Freie Blechbreite oder Spannungsverhältnis außerhalb der Tabellen 4.1 und 4.2.".into(),
        );
    }
    let k = if gurt {
        0.57 - 0.21 * psi + 0.07 * psi * psi
    } else if psi == 1. {
        4.
    } else if psi > 0. {
        8.2 / (1.05 + psi)
    } else if psi == -1. {
        23.9
    } else if psi > -1. {
        7.81 - 6.29 * psi + 9.78 * psi * psi
    } else {
        5.98 * (1. - psi).powi(2)
    };
    let l = (c / t) / (28.4 * eps * k.sqrt());
    let rho = if gurt {
        if l <= 0.748 {
            1.
        } else {
            (l - 0.188) / (l * l)
        }
    } else if l <= 0.5 + (0.085 - 0.055 * psi).sqrt() {
        1.
    } else {
        (l - 0.055 * (3. + psi)) / (l * l)
    };
    let rho = rho.min(1.);
    let bc = c / (1. - psi.min(0.));
    let eff = bc * rho;
    let b1 = if gurt {
        eff
    } else if psi < 0. {
        0.4 * eff
    } else {
        2. * eff / (5. - psi)
    };
    Ok(Platte {
        c_mm: c,
        t_mm: t,
        psi,
        k_sigma: k,
        lambda: l,
        rho,
        rho_c: rho,
        druckbreite_mm: bc,
        wirksam_mm: eff,
        rand1_mm: b1,
        rand2_mm: eff - b1,
        sigma_cr_mpa: k * sigma_e(t, c),
    })
}
pub(super) fn sigma_e(t: f64, b: f64) -> f64 {
    std::f64::consts::PI.powi(2) * E / (12. * (1. - 0.3 * 0.3)) * (t / b).powi(2)
}
pub(super) fn chi(lambda: f64, alpha: f64) -> f64 {
    let phi = 0.5 * (1. + alpha * (lambda - 0.2) + lambda * lambda);
    (1. / (phi + (phi * phi - lambda * lambda).max(0.).sqrt())).min(1.)
}
impl Platte {
    /// Für kurze Felder 4.4(6) und 4.5.4. Der Langplattenbeiwert
    /// unterschätzt σcr,p bei erzwungener kurzer Halbwelle. Deshalb
    /// wird keine Erhöhung gegenüber dem Langplattenwert angesetzt.
    fn kurze_felder(mut self, v: &Traeger, g: &Grundlagen) -> Self {
        for w in v.steifen(g).windows(2) {
            let a = (w[1] - w[0]) * 1000.;
            if a >= self.c_mm {
                continue;
            }
            let sigma = sigma_e(self.t_mm, a);
            let knicken = chi((g.fy / sigma).sqrt(), 0.21);
            let xi = (self.sigma_cr_mpa / sigma - 1.).clamp(0., 1.);
            let rho = (self.rho - knicken) * xi * (2. - xi) + knicken;
            self.rho_c = self.rho_c.min(rho);
        }
        let f = self.rho_c / self.rho;
        self.wirksam_mm *= f;
        self.rand1_mm *= f;
        self.rand2_mm *= f;
        self
    }
}
/// Fläche, statisches Moment und Trägheitsmoment um die ursprüngliche Achse.
/// Abgezogene Randstreifen müssen mit ihrem tatsächlichen Hebelarm eingehen.
struct Integral {
    a: f64,
    s: f64,
    i: f64,
}
impl Integral {
    fn abzug(&mut self, breite: f64, von: f64, bis: f64) {
        if bis <= von {
            return;
        }
        self.a -= breite * (bis - von);
        self.s -= breite * (bis * bis - von * von) / 2.;
        self.i -= breite * (bis.powi(3) - von.powi(3)) / 3.;
    }
    fn werte(self) -> R<(f64, f64)> {
        let e = self.s / self.a;
        let i = self.i - self.a * e * e;
        if self.a <= 0. || !i.is_finite() || i <= 0. {
            return Err("Die wirksamen Querschnittswerte sind nicht positiv.".into());
        }
        Ok((e, i))
    }
}
impl Blech {
    pub fn neu(v: &Traeger, g: &Grundlagen) -> R<Self> {
        let q = &g.profil;
        let (b, h, tf, tw, r) = (q.b_mm, q.h_mm, q.gurt_mm, q.steg_mm, q.radius_mm);
        let hw = g.hw();
        let c = g.c();
        let cf = 0.5 * (b - tw) - r;
        let eps = g.eps();
        if tw < 3. || tf < 3. || c <= 0. || cf <= 0. {
            return Err("Dieses Verfahren setzt Steg und Gurte ab 3 mm sowie positive ebene Blechbreiten voraus.".into());
        }
        let gurt = klasse(cf / (tf * eps), [9., 10., 14.]);
        let steg = klasse(c / (tw * eps), [33., 38., 42.]);
        let biegung = klasse(c / (tw * eps), [72., 83., 124.]);
        // Ohne Längssteifen ist α₀ = 1. Die Lastzone wird vom Tragwerksplaner
        // für den gesamten Stab festgelegt oder konservativ eingehüllt.
        let kappa = b * 0.5 / (1000. * v.le_m);
        let beta = beta(kappa, v.ort);
        let beta_ult = beta.powf(kappa).max(beta);
        let gurt_druck = platte(cf, tf, 1., eps, true)?;
        let gurt_mz = platte(cf, tf, (tw + 2. * r) / b, eps, true)?;
        let steg_druck = platte(c, tw, 1., eps, false)?.kurze_felder(v, g);
        let b_zug = b * beta_ult;
        let b_druck = (b - 2. * (cf - gurt_druck.wirksam_mm)) * beta_ult;
        let b_mz = (b * 0.5 - cf + gurt_mz.wirksam_mm) * beta_ult;
        if b_druck < tw + 2. * r || b_mz < tw * 0.5 + r {
            return Err("Mittragende Breite kleiner als der Gurtanschluss. Genauere Schubverzerrungsanalyse erforderlich.".into());
        }
        let a_eff = q.a_mm2 - 2. * tf * (b - b_druck) - tw * (c - steg_druck.wirksam_mm);
        let a_zug = q.a_mm2 - 2. * tf * (b - b_zug);
        // Reine starke Biegung. Der Druckgurt liegt für die Berechnung oben.
        // Für ψ gelten bereits die wirksamen Gurte und der volle Steg.
        let mut y = Integral {
            a: q.a_mm2,
            s: 0.,
            i: q.iy_mm4,
        };
        y.abzug(b - b_druck, h * 0.5 - tf, h * 0.5);
        y.abzug(b - b_zug, -h * 0.5, -h * 0.5 + tf);
        let e = y.s / y.a;
        if e.abs() >= c * 0.5 {
            return Err("Nulllinie liegt außerhalb des ebenen Stegs.".into());
        }
        let psi = (-c * 0.5 - e) / (c * 0.5 - e);
        let steg_my = platte(c, tw, psi, eps, false)?.kurze_felder(v, g);
        let oben = c * 0.5 - steg_my.rand1_mm;
        let unten = c * 0.5 - steg_my.druckbreite_mm + steg_my.rand2_mm;
        y.abzug(tw, unten, oben);
        let (z_my, iy) = y.werte()?;
        // Schwache Biegung. Je Flansch wird die gedrückte freie Kante reduziert.
        let mut z = Integral {
            a: q.a_mm2,
            s: 0.,
            i: q.iz_mm4,
        };
        z.abzug(2. * tf, b_mz, b * 0.5);
        z.abzug(2. * tf, -b * 0.5, -b_zug * 0.5);
        let (y_mz, iz) = z.werte()?;
        let wy = iy / (h * 0.5 + z_my.abs());
        let wz = iz / (b * 0.5 + y_mz.abs());
        let af = b_druck * tf;
        let mf = af * (h - tf) * g.fyd() * 1e-6;
        // Für 7.1 zählt die wirksame Fläche der Gurte und die volle Stegfläche.
        // Der kleinere Gurt wird auf beiden Seiten angesetzt, Radien entfallen.
        let mpl = mf + tw * hw * hw * 0.25 * g.fyd() * 1e-6;
        let rho_min = gurt_druck
            .rho
            .min(steg_druck.rho_c)
            .min(steg_my.rho_c)
            .min(gurt_mz.rho);
        if ![a_eff, a_zug, wy, wz, mf, mpl]
            .iter()
            .all(|v| v.is_finite() && *v > 0.)
        {
            return Err("Keine belastbare wirksame Querschnittsfläche.".into());
        }
        Ok(Self {
            hoehe_mm: h,
            breite_mm: b,
            hw_mm: hw,
            steg_mm: tw,
            gurt_mm: tf,
            brutto_mm2: q.a_mm2,
            epsilon: eps,
            klasse_druck: gurt.max(steg),
            klasse_my: gurt.max(biegung),
            klasse_mz: gurt,
            kappa,
            beta,
            beta_ult,
            gurt_druck,
            gurt_mz,
            steg_druck,
            steg_my,
            af_druck_mm2: af,
            af_zug_mm2: b_zug * tf,
            a_eff_mm2: a_eff,
            a_zug_mm2: a_zug,
            ey_n_mm: 0.,
            ez_n_mm: 0.,
            z_my_mm: z_my,
            y_mz_mm: y_mz,
            iy_eff_mm4: iy,
            iz_eff_mm4: iz,
            wy_mm3: wy,
            wz_mm3: wz,
            m_y_rd_knm: wy * g.fyd() * 1e-6,
            m_z_rd_knm: wz * g.fyd() * 1e-6,
            n_rd_kn: a_eff * g.fyd() * 1e-3,
            n_zug_rd_kn: a_zug * g.fyd() * 1e-3,
            mf_rd_knm: mf,
            mpl_rd_knm: mpl,
            // Bruttofläche des Druckgurts liefert die kleinere, sichere Schranke.
            steg_knicken_grenze: 0.55 * E / g.fy * (g.aw() / (b * tf)).sqrt(),
            rho_min,
        })
    }
}
