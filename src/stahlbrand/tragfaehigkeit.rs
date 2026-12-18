//! Vereinfachtes Bauteilverfahren, EN 1993-1-2, 4.2.3.
//! Quer- und Normalkräfte werden in kN, Momente in kNm gespeichert.
//! Querschnittswerte und Materialsteifigkeiten stehen in mm und MPa.
use super::{
    belegt, im_bereich,
    schnitt::Schnitt,
    temperatur::{Punkt, Verlauf},
    Brandprofil, Eingabe, Modell, Szenario, R,
};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

const EPS: f64 = 1e-7;
const E: f64 = 210_000.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) enum Haltung {
    #[default]
    Offen,
    Gehalten,
    Gabel,
    Extern,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Lagerung {
    pub knicklaenge_m: [f64; 2],
    pub kippen: Haltung,
    pub laenge_lt_m: f64,
    pub k: f64,
    pub kw: f64,
    pub c1: f64,
    pub c2: f64,
    pub zg_mm: f64,
    pub mcr_knm: f64,
    pub beta: [f64; 3],
    pub beleg: String,
}
impl Lagerung {
    fn mcr(&self, m: &Modell) -> R<Option<f64>> {
        match self.kippen {
            Haltung::Offen => Err("Haltung des Druckgurts im Brandfall wählen.".into()),
            Haltung::Gehalten => Ok(None),
            Haltung::Extern if im_bereich(self.mcr_knm, 1e-6, 1e11) => Ok(Some(self.mcr_knm)),
            Haltung::Extern => Err(
                "Elastisches Mcr in kNm bei 20 °C mit der Lagerung des Brandfalls belegen.".into(),
            ),
            Haltung::Gabel => {
                let q = &m.q;
                if !q.i_profil
                    || !im_bereich(self.laenge_lt_m, 0.01, m.laenge + 1e-8)
                    || !im_bereich(self.k, 0.5, 1.)
                    || !im_bereich(self.kw, 0.5, 1.)
                    || !im_bereich(self.c1, 0.1, 10.)
                    || !im_bereich(self.c2, -5., 5.)
                    || !im_bereich(self.zg_mm, -1e5, 1e5)
                {
                    return Err("Für SN003a ein doppelt symmetrisches I-Profil, die seitlich ungestützte Länge, k, kw, C₁, C₂ und die vorzeichenrichtige Lasthöhe prüfen.".into());
                }
                // SN003a, symmetrischer Querschnitt, z_j=0. z_g positiv
                // für destabilisierenden Lastangriff. Mcr hier bei 20 °C.
                let n = PI.powi(2) * E * q.iz_mm4 / (self.k * self.laenge_lt_m * 1000.).powi(2);
                let d = (self.k / self.kw).powi(2) * q.iw_mm6 / q.iz_mm4 + m.g * q.j_mm4 / n;
                let z = self.c2 * self.zg_mm;
                let wurzel = (d + z * z).sqrt();
                let arm = if z > 0. { d / (wurzel + z) } else { wurzel - z };
                let wert = self.c1 * n * arm * 1e-6;
                if !im_bereich(wert, 1e-6, 1e11) {
                    return Err("Mcr außerhalb des Rechenbereichs.".into());
                }
                Ok(Some(wert))
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
pub(super) struct Grenze {
    pub zeit_s: u32,
    pub stahl_c: f64,
    pub kriterium: &'static str,
    pub ausnutzung: f64,
}
#[derive(Clone, Copy, Debug, Serialize)]
pub(super) struct Zustand {
    pub grenze: Grenze,
    pub k_y: f64,
    pub k_e: f64,
    pub f_yd_mpa: f64,
    pub e_mpa: f64,
    pub n_zug_rd_kn: f64,
    pub v_el_rd_kn: [f64; 2],
    pub m_rd_knm: [f64; 2],
    pub sigma_v_grad: f64,
    pub schub_grad: f64,
    pub lambda_theta: [f64; 3],
    pub chi: [f64; 3],
    pub n_b_rd_kn: [Option<f64>; 2],
    pub m_b_rd_knm: Option<f64>,
    pub mu: [f64; 3],
    pub k: [f64; 3],
    pub interaktion: [f64; 2],
}
#[derive(Serialize)]
pub(super) struct Nachweis {
    pub schnitt: Schnitt,
    pub klasse: u8,
    pub methode: &'static str,
    pub alpha: f64,
    pub ncr_kn: Option<[f64; 2]>,
    pub mcr_knm: Option<f64>,
    pub lambda_20: [f64; 3],
    pub widerstand_mm3: [f64; 2],
    pub beta: [f64; 3],
    pub klasse4_grenze_c: Option<f64>,
    pub anfang: Option<Zustand>,
    pub ende: Option<Zustand>,
    pub massgebend: Option<Zustand>,
    pub erste_grenze: Option<Grenze>,
    pub offen: Vec<String>,
}

fn chi(lambda: f64, alpha: f64) -> f64 {
    let phi = 0.5 * (1. + alpha * lambda + lambda * lambda);
    1. / (phi + (phi * phi - lambda * lambda).max(0.).sqrt())
}

impl Nachweis {
    pub fn bestimmen(
        v: &Eingabe,
        m: &Modell,
        z: &Szenario,
        verlauf: &Verlauf,
        s: Schnitt,
    ) -> R<Self> {
        let q = &m.q;
        let [_, vy, vz, t, my, mz] = s.max_abs;
        let druck = s.druck_kn > EPS;
        let y = my > EPS;
        let z_biegung = mz > EPS;
        let klasse = match (druck, y, z_biegung) {
            (false, false, false) => 0, // Nur Zug oder Schub. Kein Druckfeld aus N und M.
            (false, true, false) => q.klasse_my,
            (false, false, true) => q.klasse_mz,
            _ => q.klasse_druck, // Konservative Einordnung unter gleichmäßigem Druck.
        };
        let mut offen = Vec::new();
        if s.max_abs.iter().all(|&x| x < EPS) {
            offen.push("Der Stab ist in dieser Kombination praktisch unbelastet. Lastpfad und Zwang prüfen.".into());
        }
        if t > EPS {
            offen.push("Torsion liegt vor. Die Vergleichsspannung enthält Mt/Wt. Wölbung, Bimomente, Schub und Stabilität unter Torsion sind zusätzlich zu untersuchen.".into());
        }
        if (q.i_profil || q.hohl) && !q.rund {
            let tw = q.steg_mm;
            let hw = q.h_mm - 2. * if q.i_profil { q.gurt_mm } else { tw };
            let grenze = 72. * q.epsilon_fi / 1.2;
            if (vz > EPS && hw / tw > grenze)
                || (vy > EPS && q.hohl && (q.b_mm - 2. * tw) / tw > grenze)
            {
                offen.push("Schlanke Schubfelder. Den Einfluss des Schubbeulens und der Aussteifung gesondert untersuchen.".into());
            }
        }
        let fy = v.fy_mpa;
        let mut r = Self {
            schnitt: s,
            klasse,
            methode: match klasse {
                0 => "4.2.3.1 · Zug und elastische Schubspannungen",
                1 | 2 => "4.2.3.2, 4.2.3.3, 4.21a/b · Stabilität mit Wpl",
                3 => "4.2.3.2, 4.2.3.4, 4.21c/d · Stabilität mit Wel",
                _ => "4.2.3.6 · Temperaturkriterium für Klasse 4",
            },
            alpha: 0.65 * (235. / fy).sqrt(),
            ncr_kn: None,
            mcr_knm: None,
            lambda_20: [0.; 3],
            widerstand_mm3: if matches!(klasse, 1 | 2) {
                [q.wpl_y_mm3, q.wpl_z_mm3]
            } else {
                [q.wy_mm3, q.wz_mm3]
            },
            beta: [0.; 3],
            klasse4_grenze_c: None,
            anfang: None,
            ende: None,
            massgebend: None,
            erste_grenze: None,
            offen,
        };
        // Ab der ersten Überschreitung der Produktgrenze liefert die
        // Wärmebilanz keinen zulässigen Eingang für die Tragfähigkeit.
        let bis = verlauf
            .erste_ueberschreitung_s
            .map_or(verlauf.sekunden.len(), |x| x as usize);
        let punkte = &verlauf.sekunden[..bis];
        if klasse == 4 {
            let grenze = v.theta4_c;
            if !im_bereich(grenze, 20.01, 700.) || !belegt(&z.waerme.maximum_belegt) {
                return Err("Klasse 4 benötigt die national belegte Grenztemperatur und einen Beleg, dass die verwendete Temperatur an jeder Stelle des Querschnitts ausreicht.".into());
            }
            if z.waerme.dreiseitig {
                return Err("Klasse 4 und einseitig verdeckte Oberfläche. Der Mittelwert liefert keine gesicherte Höchsttemperatur für 4.2.3.6.".into());
            }
            r.klasse4_grenze_c = Some(grenze);
            r.erste_grenze = punkte.iter().find(|p| p.stahl_c >= grenze).map(|p| Grenze {
                zeit_s: p.zeit_s,
                stahl_c: p.stahl_c,
                kriterium: "θa < θcrit an jeder Stelle",
                ausnutzung: p.stahl_c / grenze,
            });
            return Ok(r);
        }
        let lager = z.je_fall.get(&r.schnitt.fall).unwrap_or(&z.lagerung);
        if (druck || y) && !belegt(&lager.beleg) {
            return Err("Lagerung, verbleibende Aussteifungen und maßgebende Momentenverläufe im Brandfall belegen.".into());
        }
        if druck {
            if lager
                .knicklaenge_m
                .iter()
                .any(|&x| !im_bereich(x, 0.01, 1e4))
            {
                return Err("Beide Knicklängen für die Branddauer in m angeben.".into());
            }
            let ncr = std::array::from_fn(|i| {
                PI.powi(2) * E * [q.iy_mm4, q.iz_mm4][i] / (lager.knicklaenge_m[i] * 1000.).powi(2)
                    * 1e-3
            });
            r.ncr_kn = Some(ncr);
            for (i, n) in ncr.iter().enumerate() {
                r.lambda_20[i] = (q.a_mm2 * fy * 1e-3 / n).sqrt();
            }
            if y && r.lambda_20[0] > 1.1 {
                return Err("Für die Interaktion mit My liegt λy bei 20 °C über 1,1. Ein weitergehender Nachweis ist erforderlich.".into());
            }
        }
        if y {
            r.mcr_knm = lager.mcr(m)?;
            if let Some(mcr) = r.mcr_knm {
                r.lambda_20[2] = (r.widerstand_mm3[0] * fy * 1e-6 / mcr).sqrt();
            }
        }
        let benutzt = [druck && y, druck && z_biegung, druck && r.mcr_knm.is_some()];
        for (i, aktiv) in benutzt.into_iter().enumerate() {
            if aktiv {
                if !im_bereich(lager.beta[i], 1.1, 2.5) {
                    return Err("Für die aktive Druck-Biege-Interaktion βM nach Bild 4.2 für y, z und gegebenenfalls LT prüfen.".into());
                }
                r.beta[i] = lager.beta[i];
            }
        }
        for &p in punkte {
            let zustand = r.zustand(q, p, v.fy_mpa, v.gamma_mech);
            if !zustand.grenze.ausnutzung.is_finite() {
                return Err("Ergebnis außerhalb des Rechenbereichs.".into());
            }
            r.anfang.get_or_insert(zustand);
            if zustand.grenze.ausnutzung > 1. {
                r.erste_grenze.get_or_insert(zustand.grenze);
            }
            if r.massgebend
                .is_none_or(|a| a.grenze.ausnutzung < zustand.grenze.ausnutzung)
            {
                r.massgebend = Some(zustand);
            }
            r.ende = Some(zustand);
        }
        if let Some(a) = r.ende {
            if a.schub_grad > 0.5 && (y || z_biegung || druck) {
                r.offen.push("Die elastische Schubspannung übersteigt 50 % der Schubfestigkeit. Wechselwirkung mit hohen Querkräften nach EN 1993-1-1, 6.2.8 und 6.2.10 gesondert untersuchen.".into());
            }
            if a.sigma_v_grad > 1. && r.schnitt.sigma_v_mpa <= a.f_yd_mpa {
                r.offen.push("Die obere Schranke der Spannung überschreitet den Grenzwert. Das Maximum weiter eingrenzen.".into());
            }
        }
        Ok(r)
    }
    fn zustand(&self, q: &Brandprofil, p: Punkt, fy: f64, gamma: f64) -> Zustand {
        let w = p.stoff;
        let f = w.k_y * fy / gamma;
        let s = &self.schnitt;
        let schub = f / 3_f64.sqrt();
        let sigma_v_grad = s.obere_grenze_mpa / f;
        let schub_grad = s.tau_max_mpa / schub;
        let n_zug_rd_kn = q.a_mm2 * f * 1e-3;
        let v_el_rd_kn = [q.av_el_y_mm2, q.av_el_z_mm2].map(|a| a * schub * 1e-3);
        let m_rd_knm = self.widerstand_mm3.map(|x| x * f * 1e-6);
        let lambda = self.lambda_20.map(|l| l * (w.k_y / w.k_e).sqrt());
        let chi = lambda.map(|l| chi(l, self.alpha));
        let nb = [chi[0], chi[1]].map(|x| x * n_zug_rd_kn);
        let n_b_rd_kn = nb.map(|n| self.ncr_kn.map(|_| n));
        let mb = chi[2] * m_rd_knm[0];
        let m_b_rd_knm = self.mcr_knm.map(|_| mb);
        let n = if self.ncr_kn.is_some() {
            s.druck_kn
        } else {
            0.
        };
        let ny = n / nb[0];
        let nz = n / nb[1];
        let [by, bz, blt] = self.beta;
        let mu = [
            if by > 0. {
                ((2. * by - 5.) * lambda[0] + 0.44 * by + 0.29).min(0.8)
            } else {
                0.
            },
            if bz > 0. {
                ((1.2 * bz - 3.) * lambda[1] + 0.71 * bz - 0.29).min(0.8)
            } else {
                0.
            },
            if blt > 0. {
                (0.15 * lambda[1] * blt - 0.15).min(0.9)
            } else {
                0.
            },
        ];
        // Es werden keine günstigen Abminderungen beansprucht. Für k_z
        // umhüllt der Ansatz auch den Drucktext ohne μ_z. Für k_LT wird
        // direkt die obere Schranke 1 verwendet.
        let k = [
            (1. - mu[0] * ny).clamp(1., 3.),
            (1. - mu[1] * nz).clamp(1., 3.),
            1.,
        ];
        let (my, mz) = (s.max_abs[4], s.max_abs[5]);
        let interaktion = [
            ny.max(nz) + k[0] * my / m_rd_knm[0] + k[1] * mz / m_rd_knm[1],
            nz + k[2] * my / mb + k[1] * mz / m_rd_knm[1],
        ];
        let mut grenze = Grenze {
            zeit_s: p.zeit_s,
            stahl_c: p.stahl_c,
            kriterium: "Elastische Vergleichsspannung",
            ausnutzung: sigma_v_grad,
        };
        for (grad, kriterium) in [
            (ny, "Biegeknicken um y"),
            (nz, "Biegeknicken um z"),
            (my / mb, "Biegung um y einschließlich Kippen"),
            (interaktion[0], "Stabilität in der Ebene, 4.21a/c"),
            (interaktion[1], "Stabilität aus der Ebene, 4.21b/d"),
        ] {
            if grad > grenze.ausnutzung {
                grenze.kriterium = kriterium;
                grenze.ausnutzung = grad;
            }
        }
        Zustand {
            grenze,
            k_y: w.k_y,
            k_e: w.k_e,
            f_yd_mpa: f,
            e_mpa: E * w.k_e,
            n_zug_rd_kn,
            v_el_rd_kn,
            m_rd_knm,
            sigma_v_grad,
            schub_grad,
            lambda_theta: lambda,
            chi,
            n_b_rd_kn,
            m_b_rd_knm,
            mu,
            k,
            interaktion,
        }
    }
}
