//! Stabstabilität nach 6.3.1 bis 6.3.3 der ersten Eurocode-Generation.
//! Die maßgebenden Werte N, My und Mz sind Maxima genau EINER Kombination.
use super::{belegt, gueltig, Eingabe, Form, Modell, Schnitt, E, KRAFT_EPS, R};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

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
pub(super) struct Kippen {
    pub art: Haltung,
    pub laenge_m: f64,
    pub k: f64,
    pub kw: f64,
    pub c1: f64,
    pub c2: f64,
    pub zg_mm: f64,
    pub mcr_knm: f64,
    pub beleg: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interaktion: Option<[f64; 4]>,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub(super) struct Knicken {
    pub n_cr_kn: f64,
    pub linie: &'static str,
    pub alpha: f64,
    pub lambda: f64,
    pub chi: f64,
    pub n_b_rd_kn: f64,
    pub ausnutzung: f64,
}
#[derive(Debug, Serialize)]
pub(super) struct Kippfall {
    pub linie: &'static str,
    pub alpha: f64,
    pub lambda: f64,
    pub chi: f64,
    pub m_cr_knm: f64,
    pub m_b_rd_knm: f64,
    pub ausnutzung: f64,
}
#[derive(Debug, Serialize)]
pub(super) struct Interaktion {
    pub verfahren: &'static str,
    pub k_yy: f64,
    pub k_yz: f64,
    pub k_zy: f64,
    pub k_zz: f64,
    pub gl_661: f64,
    pub gl_662: f64,
}
#[derive(Default, Debug, Serialize)]
pub(super) struct Tragstab {
    pub y: Option<Knicken>,
    pub z: Option<Knicken>,
    pub drill: Option<Knicken>,
    pub kippen: Option<Kippfall>,
    pub interaktion: Option<Interaktion>,
    pub n_rk_kn: f64,
    pub my_rk_knm: f64,
    pub mz_rk_knm: f64,
    pub ausnutzung: f64,
}

#[derive(Clone, Copy)]
enum Linie {
    A0,
    A,
    B,
    C,
    D,
}
impl Linie {
    fn daten(self) -> (&'static str, f64) {
        match self {
            Self::A0 => ("a₀", 0.13),
            Self::A => ("a", 0.21),
            Self::B => ("b", 0.34),
            Self::C => ("c", 0.49),
            Self::D => ("d", 0.76),
        }
    }
    fn faktor(self, lambda: f64) -> f64 {
        let phi = 0.5 * (1. + self.daten().1 * (lambda - 0.2) + lambda * lambda);
        (1. / (phi + (phi * phi - lambda * lambda).max(0.).sqrt())).min(1.)
    }
    fn knicken(self, ncr: f64, nrk: f64, gamma: f64, n: f64) -> Knicken {
        let lambda = (nrk / ncr).sqrt();
        let chi = self.faktor(lambda);
        let (linie, alpha) = self.daten();
        let nb = chi * nrk / gamma;
        Knicken {
            n_cr_kn: ncr,
            linie,
            alpha,
            lambda,
            chi,
            n_b_rd_kn: nb,
            ausnutzung: n / nb,
        }
    }
}
fn linien(m: &Modell, s460: bool) -> R<[Linie; 3]> {
    use Linie::*;
    let h_b = m.q.h_mm / m.q.b_mm;
    let tf = m.profil.gurt_mm;
    // Tabellen 6.2 und 6.4. Für den allgemeinen Kippnachweis gelten
    // andere Zuordnungsgrenzen als für das Biegeknicken.
    let [y,z]=match m.profil.form {
        Form::Walz if h_b>1.2 && tf<=40.=>if s460 {[A0,A0]}else{[A,B]},
        Form::Walz if tf<=100.=>if s460 {[A,A]}else{[B,C]},
        Form::Walz if h_b<=1.2=>if s460 {[C,C]}else{[D,D]},
        Form::Walz=>return Err("Walzprofil mit h/b > 1,2 und t_f > 100 mm benötigt eine gesonderte Zuordnung der Knicklinien.".into()),
        Form::Geschweisst if tf<=40.=>[B,C],
        Form::Geschweisst=>[C,D],
        Form::KastenWarm|Form::RohrWarm=>if s460 {[A0,A0]}else{[A,A]},
        Form::KastenKalt|Form::RohrKalt|Form::Voll=>[C,C],
    };
    let lt = match m.profil.form {
        Form::Walz if h_b <= 2. => A,
        Form::Walz => B,
        Form::Geschweisst if h_b <= 2. => C,
        _ => D,
    };
    Ok([y, z, lt])
}

impl Kippen {
    fn mcr(&self, m: &Modell) -> R<f64> {
        if !belegt(&self.beleg) {
            return Err(
                "Beleg zur seitlichen Lagerung und zum maßgebenden Momentenverlauf eintragen."
                    .into(),
            );
        }
        match self.art {
            Haltung::Extern if gueltig(self.mcr_knm,1e-6,1e11)=>Ok(self.mcr_knm),
            Haltung::Extern=>Err("Belegten positiven Wert Mcr in kNm eingeben.".into()),
            Haltung::Gabel=>{
                if !gueltig(self.laenge_m,0.01,m.laenge+1e-8) || !gueltig(self.k,0.5,1.) ||
                  !gueltig(self.kw,0.5,1.) || !gueltig(self.c1,0.1,10.) || !gueltig(self.c2,-5.,5.) ||
                  !gueltig(self.zg_mm,-1e5,1e5) {
                    return Err("Abstand der seitlichen Halterungen, k, kw, C₁, C₂ und Lastangriff für den Kippnachweis prüfen.".into());
                }
                // NCCI SN003a, (1). z_g ist positiv für eine Kraft in Richtung
                // des Schubmittelpunkts. Vermeide Subtraktionsverlust für z > 0.
                let q=&m.q;
                let kl=self.k*self.laenge_m*1000.;
                let ncr=PI.powi(2)*E*q.iz_mm4/kl.powi(2);
                let d=(self.k/self.kw).powi(2)*q.iw_mm6/q.iz_mm4 + m.g*q.j_mm4/ncr;
                let z=self.c2*self.zg_mm;
                let wurzel=(d+z*z).sqrt();
                let arm=if z>0.{d/(wurzel+z)}else{wurzel-z};
                Ok(self.c1*ncr*arm*1e-6)
            }
            _=>Err("Für die starke Biegung entweder die durchgehende Halterung oder einen Kippnachweis festlegen.".into()),
        }
    }
}

// Jeweils ungünstige, konstante Momentenhülle. Cmy = Cmz = CmLT = 1.
// Die plastische Spalte wird nur bei Klasse 1 oder 2 und mit Wpl benutzt.
fn faktoren(y: &Knicken, z: &Knicken, weich: bool, plastisch: bool, i_profil: bool) -> [f64; 4] {
    let (ly, lz) = (y.lambda.min(1.), z.lambda.min(1.));
    let (ny, nz) = (y.ausnutzung, z.ausnutzung);
    if plastisch {
        let yy = 1. + (ly - 0.2) * ny;
        let zz = 1. + if i_profil { 2. * lz - 0.6 } else { lz - 0.2 } * nz;
        let zy = if weich {
            let k = 1. - 0.1 * lz / 0.75 * nz;
            if lz < 0.4 {
                (0.6 + lz).min(k)
            } else {
                k
            }
        } else {
            0.6 * yy
        };
        [yy, 0.6 * zz, zy, zz]
    } else {
        let yy = 1. + 0.6 * ly * ny;
        let zz = 1. + 0.6 * lz * nz;
        let zy = if weich {
            1. - 0.05 * lz / 0.75 * nz
        } else {
            0.8 * yy
        };
        [yy, zz, zy, zz]
    }
}

impl Tragstab {
    pub fn pruefen(
        m: &Modell,
        v: &Eingabe,
        name: &str,
        s: &Schnitt,
        offen: &mut Vec<String>,
    ) -> R<Self> {
        if s.nur_brutto {
            return Err("Stabilitätsnachweis benötigt wirksame Kennwerte.".into());
        }
        let q = &m.q;
        let f = q.form;
        let druck = s.n_druck_kn > KRAFT_EPS;
        let my = s.max_abs[4];
        let mz = s.max_abs[5];
        let plastisch = matches!(s.klasse, 1 | 2);
        let (wy, wz) = if plastisch {
            (q.wpl_y_mm3, q.wpl_z_mm3)
        } else {
            (m.druckteile.wy_eff_mm3, m.druckteile.wz_eff_mm3)
        };
        let fy = v.stahl.fy_mpa;
        let gamma = v.national.gamma_m1;
        let nrk = m.druckteile.a_eff_mm2 * fy * 1e-3;
        let myrk = wy * fy * 1e-6;
        let mzrk = wz * fy * 1e-6;
        let mut r = Self {
            n_rk_kn: nrk,
            my_rk_knm: myrk,
            mz_rk_knm: mzrk,
            ..Default::default()
        };
        if !druck && my <= KRAFT_EPS {
            return Ok(r);
        }
        let [ky, kz, lt] = linien(m, v.stahl.nenn == 460)?;
        let daten = v.je_fall.get(name).unwrap_or(&v.kippen);
        if druck {
            let [ly, lz, lt] = v.knicklaenge_m;
            if !gueltig(ly, 0.01, 2e3)
                || !gueltig(lz, 0.01, 2e3)
                || f.i() && !gueltig(lt, 0.01, 2e3)
            {
                return Err(
                    "Beide Biegeknicklängen und bei I/H die Drillknicklänge in m prüfen.".into(),
                );
            }
            let euler = |i: f64, l: f64| PI.powi(2) * E * i / (l * 1000.).powi(2) * 1e-3;
            let y = ky.knicken(euler(q.iy_mm4, ly), nrk, gamma, s.n_druck_kn);
            let z = kz.knicken(euler(q.iz_mm4, lz), nrk, gamma, s.n_druck_kn);
            r.ausnutzung = y.ausnutzung.max(z.ausnutzung);
            r.y = Some(y);
            r.z = Some(z);
            if f.i() {
                let io2 = (q.iy_mm4 + q.iz_mm4) / q.a_mm2;
                let ncr = (euler(q.iw_mm6, lt) + m.g * q.j_mm4 * 1e-3) / io2;
                let t = kz.knicken(ncr, nrk, gamma, s.n_druck_kn);
                if t.n_b_rd_kn < y.n_b_rd_kn.min(z.n_b_rd_kn) && my.max(mz) > KRAFT_EPS {
                    offen.push("Drillknicken maßgebend. Gekoppelte Stabilität unter Druck und Biegung zusätzlich untersuchen.".into());
                }
                r.ausnutzung = r.ausnutzung.max(t.ausnutzung);
                r.drill = Some(t);
            }
        }
        let kippsicher = f.rhs() || f.chs() || daten.art == Haltung::Gehalten;
        let mut chi_lt = 1.;
        if my > KRAFT_EPS && !kippsicher {
            let mcr = daten.mcr(m)?;
            let lambda = (myrk / mcr).sqrt();
            chi_lt = lt.faktor(lambda);
            let mb = chi_lt * myrk / gamma;
            let (linie, alpha) = lt.daten();
            r.kippen = Some(Kippfall {
                linie,
                alpha,
                lambda,
                chi: chi_lt,
                m_cr_knm: mcr,
                m_b_rd_knm: mb,
                ausnutzung: my / mb,
            });
            r.ausnutzung = r.ausnutzung.max(my / mb);
        } else if my > KRAFT_EPS && !f.rhs() && !f.chs() && !belegt(&daten.beleg) {
            return Err(
                "Seitliche Halterung des Druckgurts über den gesamten Stab belegen.".into(),
            );
        }
        if druck && my.max(mz) > KRAFT_EPS {
            let y = r.y.as_ref().unwrap();
            let z = r.z.as_ref().unwrap();
            // Der Einzelstab ist bereits außerhalb der Tragfähigkeit. Eine
            // Extrapolation von Tabelle B bei η_N > 1 wird vermieden.
            if y.ausnutzung.max(z.ausnutzung) > 1. {
                offen.push("Die isolierte Drucktragfähigkeit ist überschritten. Interaktionsbeiwerte werden nicht extrapoliert.".into());
                return Ok(r);
            }
            let (k, verfahren) = if f.i() || f.rhs() {
                let weich = f.i() && !kippsicher;
                let art = match (weich, plastisch) {
                    (true, true) => "B.2 · verdrehweich, plastisch",
                    (true, false) => "B.2 · verdrehweich, elastisch",
                    (false, true) => "B.1 · verdrehsteif, plastisch",
                    (false, false) => "B.1 · verdrehsteif, elastisch",
                };
                (faktoren(y, z, weich, plastisch, f.i()), art)
            } else if let Some(k) = daten.interaktion {
                if !belegt(&daten.beleg)
                    || !k.iter().all(|&x| gueltig(x, 0., 20.))
                    || k[0] <= 0.
                    || k[3] <= 0.
                {
                    return Err("Externe Interaktionsbeiwerte, Profilbezug und Beleg für die Kombination prüfen.".into());
                }
                offen.push("Interaktionsbeiwerte für Vollprofil oder Rundrohr sind extern ermittelt. Anwendung und Beleg fachlich prüfen.".into());
                (k, "Externe Interaktionsbeiwerte")
            } else {
                offen.push("Für Druck und Biegung am Vollprofil oder Rundrohr passende externe Interaktionsbeiwerte ergänzen.".into());
                return Ok(r);
            };
            let [k_yy, k_yz, k_zy, k_zz] = k;
            let my_anteil = gamma * my / (chi_lt * myrk);
            let mz_anteil = gamma * mz / mzrk;
            let gl_661 = y.ausnutzung + k_yy * my_anteil + k_yz * mz_anteil;
            let gl_662 = z.ausnutzung + k_zy * my_anteil + k_zz * mz_anteil;
            r.ausnutzung = r.ausnutzung.max(gl_661).max(gl_662);
            r.interaktion = Some(Interaktion {
                verfahren,
                k_yy,
                k_yz,
                k_zy,
                k_zz,
                gl_661,
                gl_662,
            });
        }
        Ok(r)
    }
}
