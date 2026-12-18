//! Elastische Bemessung mit zusammengehörigen Schnittgrößen. Für den
//! Stabilitätsnachweis werden getrennt davon die Maxima eines Falls geführt.
use super::{Eingabe, Form, Modell, Profil, Werte, KRAFT_EPS, R};
use crate::stabschnitt::Probe;
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub(super) struct Druckteile {
    pub epsilon: f64,
    pub schlankheit_steg: f64,
    pub schlankheit_gurt: f64,
    pub klasse_druck: u8,
    pub klasse_my: u8,
    pub klasse_mz: u8,
    pub a_eff_mm2: f64,
    pub wy_eff_mm3: f64,
    pub wz_eff_mm3: f64,
    pub rho_steg: f64,
    pub beulen_vz: bool,
    pub beulen_vy: bool,
    pub beulen_grenze: f64,
    pub klasse4_berechnet: bool,
    pub detail: String,
}

fn klasse(w: f64, grenze: [f64; 3]) -> u8 {
    grenze
        .iter()
        .position(|&g| w <= g + 1e-10)
        .map_or(4, |i| i as u8 + 1)
}

impl Druckteile {
    pub fn ermitteln(p: &Profil, q: &Werte, v: &Eingabe) -> Self {
        Self::mit_epsilon(p, q, (235. / v.stahl.fy_mpa).sqrt(), v.national.eta_schub)
    }

    fn mit_epsilon(p: &Profil, q: &Werte, eps: f64, eta: f64) -> Self {
        let (b, h, tf, tw, r) = (q.b_mm, q.h_mm, p.gurt_mm, p.steg_mm, p.radius_mm);
        let limit = 72. * eps / eta;
        let mut d = Self {
            epsilon: eps,
            schlankheit_steg: 0.,
            schlankheit_gurt: 0.,
            klasse_druck: 1,
            klasse_my: 1,
            klasse_mz: 1,
            a_eff_mm2: q.a_mm2,
            wy_eff_mm3: q.wy_mm3,
            wz_eff_mm3: q.wz_mm3,
            rho_steg: 1.,
            beulen_vz: false,
            beulen_vy: false,
            beulen_grenze: limit,
            klasse4_berechnet: false,
            detail: "Vollquerschnitt ohne freie Plattenteile".into(),
        };
        if p.form == Form::Voll {
            return d;
        }
        if p.form.chs() {
            let ct = b / tw;
            let k = klasse(ct / (eps * eps), [50., 70., 90.]);
            d.klasse_druck = k;
            d.klasse_my = k;
            d.klasse_mz = k;
            d.schlankheit_steg = ct;
            d.detail = if k == 4 {
                "Rundrohr der Klasse 4. Schalenbeulen nach EN 1993-1-6 erfassen."
            } else {
                "Rundrohr · d/t nach Tabelle 5.2"
            }
            .into();
            return d;
        }
        let i = p.form.i();
        // Gewalzte Profile mit Ausrundung. Bei geschweißten Profilen wird
        // keine entlastende Nahtbreite zur freien Plattenbreite angerechnet.
        let rand = r.min(tw + p.innenradius_mm);
        let steg = if i { h - 2. * (tf + r) } else { h - 2. * rand };
        let gurt = if i {
            (b - tw - 2. * r) / 2.
        } else {
            b - 2. * rand
        };
        let w = steg / tw;
        let f = gurt / if i { tf } else { tw };
        d.schlankheit_steg = w;
        d.schlankheit_gurt = f;
        let uniform = [33., 38., 42.];
        let biegung = [72., 83., 124.];
        let web = klasse(w / eps, uniform);
        let web_m = klasse(w / eps, biegung);
        let g = klasse(f / eps, if i { [9., 10., 14.] } else { uniform });
        d.klasse_druck = web.max(g);
        d.klasse_my = web_m.max(g);
        d.klasse_mz = if i {
            g
        } else {
            web.max(klasse(f / eps, biegung))
        };
        d.beulen_vz = (if i { h - 2. * tf } else { h - 2. * tw }) / tw > limit;
        d.beulen_vy = !i && (b - 2. * tw) / tw > limit;
        d.detail="Tabelle 5.2 · getrennte Klassen für gleichmäßigen Druck und reine Biegung. Für freie Flanschenden gilt der gleichmäßige Druck als obere Beanspruchung.".into();
        if web == 4 && web_m < 4 && g < 4 {
            // 1993-1-5, 4.4 und Tabelle 4.1. Im Druckquerschnitt sind alle Stege
            // gleichmäßig gedrückt. Die beiden erhaltenen Randstreifen sind gleich
            // breit. Daraus folgt keine Schwerpunktverschiebung infolge N.
            let lambda = w / (28.4 * eps * 4f64.sqrt());
            let rho = if lambda <= 0.5 + (0.085 - 0.055f64).sqrt() {
                1.
            } else {
                ((lambda - 0.22) / (lambda * lambda)).min(1.)
            };
            let abzug = steg * (1. - rho) * tw;
            d.rho_steg = rho;
            d.a_eff_mm2 = q.a_mm2 - abzug * if i { 1. } else { 2. };
            // W_eff für reine starke Biegung ist hier unvermindert. Bei Mz
            // bleibt der I-Steg auf der Nulllinie. Beim Rohr ist nur die
            // Druckwand betroffen. Der Bezug liegt auf dem neuen Schwerpunkt.
            if !i {
                let y = (b - tw) / 2.;
                let rest = q.a_mm2 - abzug;
                let dy = abzug * y / rest;
                let iz = q.iz_mm4 - abzug * (tw * tw / 12. + y * y) - rest * dy * dy;
                d.wz_eff_mm3 = iz / (b / 2. + dy);
            }
            d.klasse4_berechnet = true;
            d.detail="Steg unter Druck in Klasse 4. Wirksame Breite nach EN 1993-1-5, 4.4 mit ψ = 1. Reine Biegung und gleichmäßiger Druck nach Gleichung (6.44) getrennt.".into();
        } else if d.klasse_druck == 4 {
            d.detail="Wirksame Werte für schlanke Flansche oder Biegestege separat nach EN 1993-1-5 bestimmen.".into();
        }
        d
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub(super) struct Stelle {
    pub station_m: f64,
    pub ufer: &'static str,
    pub schnittgroessen: [f64; 6],
    pub sigma_mpa: f64,
    pub tau_mpa: f64,
    pub sigma_v_mpa: f64,
    pub ausnutzung: f64,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(super) struct Schnitt {
    pub massgebend: Stelle,
    pub obere_grenze: f64,
    pub klasse: u8,
    pub n_druck_kn: f64,
    pub n_zug_kn: f64,
    pub max_abs: [f64; 6],
    pub orte_m: [f64; 6],
    pub nrd_kn: f64,
    pub ntrd_kn: f64,
    pub myrd_knm: f64,
    pub mzrd_knm: f64,
    pub vy_rd_kn: f64,
    pub vz_rd_kn: f64,
    pub mt_rd_knm: f64,
    pub nur_brutto: bool,
    pub schubanteil: f64,
}

struct Spannungen<'a> {
    q: &'a Werte,
    druck: &'a Druckteile,
    fyd: f64,
}

impl Spannungen<'_> {
    fn punkt(&self, x: f64, ufer: &'static str, w: [f64; 6]) -> Stelle {
        let [n, vy, vz, t, my, mz] = w;
        let a = if n < 0. {
            self.druck.a_eff_mm2
        } else {
            self.q.a_mm2
        };
        let sigma = 1000. * n.abs() / a
            + 1e6 * (my.abs() / self.druck.wy_eff_mm3 + mz.abs() / self.druck.wz_eff_mm3);
        // Hüllwerte am gleichen Stabschnitt. Die Maxima aus Biegung und
        // Schub liegen i. A. an verschiedenen Punkten des Querschnitts.
        let tau = 1000. * (vy.abs() / self.q.av_el_y_mm2 + vz.abs() / self.q.av_el_z_mm2)
            + 1e6 * t.abs() / self.q.wt_mm3;
        let sigma_v = sigma.hypot(3f64.sqrt() * tau);
        Stelle {
            station_m: x,
            ufer,
            schnittgroessen: w,
            sigma_mpa: sigma,
            tau_mpa: tau,
            sigma_v_mpa: sigma_v,
            ausnutzung: sigma_v / self.fyd,
        }
    }
    fn pruefe(&self, result: &mut Schnitt, punkt: Stelle) {
        if result.massgebend.ufer.is_empty() || punkt.ausnutzung > result.massgebend.ausnutzung {
            result.massgebend = punkt;
        }
        result.obere_grenze = result.obere_grenze.max(punkt.ausnutzung);
        result.n_druck_kn = result.n_druck_kn.max(-punkt.schnittgroessen[0]);
        result.n_zug_kn = result.n_zug_kn.max(punkt.schnittgroessen[0]);
        result.schubanteil = result
            .schubanteil
            .max(punkt.tau_mpa * 3f64.sqrt() / self.fyd);
        for (i, w) in punkt.schnittgroessen.iter().enumerate() {
            if w.abs() > result.max_abs[i] {
                result.max_abs[i] = w.abs();
                result.orte_m[i] = punkt.station_m;
            }
        }
    }

    fn bogen(&self, r: &mut Schnitt, a: &Probe, b: &Probe) {
        let dx = b.x_m - a.x_m;
        // Beide Momente sind quadratisch, N, Vy und Vz linear, Mt konstant.
        // Der mittlere Kontrollwert ist kein physischer Schnitt. Er begrenzt
        // die konvexe Ausnutzung des gesamten quadratischen Bézier-Segments.
        let mut k = mittel(a.values, b.values);
        k[4] = a.values[4] + 0.5 * dx * a.values[2];
        k[5] = a.values[5] - 0.5 * dx * a.values[1];
        // Unabhängig vom Raster auch die beiden einachsigen Extrema sichern.
        for j in [1, 2] {
            let dv = b.values[j] - a.values[j];
            if dv != 0. {
                let t = -a.values[j] / dv;
                if t > 0. && t < 1. {
                    let w = std::array::from_fn(|i| {
                        (1. - t).powi(2) * a.values[i]
                            + 2. * t * (1. - t) * k[i]
                            + t * t * b.values[i]
                    });
                    self.pruefe(r, self.punkt(a.x_m + t * dx, "innen", w));
                }
            }
        }
        self.verfeinern(r, [a.x_m, b.x_m], [a.values, k, b.values], 0);
    }
    fn verfeinern(
        &self,
        r: &mut Schnitt,
        [x0, x1]: [f64; 2],
        [a, k, b]: [[f64; 6]; 3],
        tiefe: usize,
    ) {
        let oben = self.punkt(0., "", k).ausnutzung;
        if oben <= r.massgebend.ausnutzung + 1e-8 || tiefe >= 18 {
            r.obere_grenze = r.obere_grenze.max(oben);
            return;
        }
        let (u, w) = (mittel(a, k), mittel(k, b));
        let m = mittel(u, w);
        let x = (x0 + x1) / 2.;
        self.pruefe(r, self.punkt(x, "innen", m));
        self.verfeinern(r, [x0, x], [a, u, m], tiefe + 1);
        self.verfeinern(r, [x, x1], [m, w, b], tiefe + 1);
    }
}

fn mittel(a: [f64; 6], b: [f64; 6]) -> [f64; 6] {
    std::array::from_fn(|i| (a[i] + b[i]) / 2.)
}

/// Geometrie für EN 1993-1-2, Generation 1. Die Kontur einer Hohlform
/// umfasst ausschließlich die Außenseite. Umfang in mm, Profilfaktor
/// in m⁻¹ = 1000 * umfang_mm / a_mm2. Keine automatische Feuereinwirkung.
#[derive(Clone, Debug, Serialize)]
pub struct Brandprofil {
    pub form: &'static str,
    pub i_profil: bool,
    pub hohl: bool,
    pub rund: bool,
    pub b_mm: f64,
    pub h_mm: f64,
    pub steg_mm: f64,
    pub gurt_mm: f64,
    pub radius_mm: f64,
    pub innenradius_mm: f64,
    pub a_mm2: f64,
    pub iy_mm4: f64,
    pub iz_mm4: f64,
    pub j_mm4: f64,
    pub iw_mm6: f64,
    pub wy_mm3: f64,
    pub wz_mm3: f64,
    pub wpl_y_mm3: f64,
    pub wpl_z_mm3: f64,
    pub av_el_y_mm2: f64,
    pub av_el_z_mm2: f64,
    pub wt_mm3: f64,
    pub dicke_mm: f64,
    pub umfang_mm: f64,
    pub umfang_drei_mm: Option<f64>,
    pub kasten_mm: f64,
    pub kasten_drei_mm: f64,
    pub epsilon_fi: f64,
    pub klasse_druck: u8,
    pub klasse_my: u8,
    pub klasse_mz: u8,
}

impl Profil {
    /// b und h in m wie in Körper. f_y ist die charakteristische
    /// Streckgrenze bei Normaltemperatur, kein temperaturreduzierter Wert.
    pub fn brandwerte(&self, b: f64, h: f64, fy_mpa: f64) -> R<Brandprofil> {
        use std::f64::consts::PI;
        if !super::gueltig(fy_mpa, 150., 460.) {
            return Err(
                "Für die Brandklassifizierung die Streckgrenze bei Normaltemperatur in MPa prüfen."
                    .into(),
            );
        }
        let q = self.werte(b, h)?;
        let (b, h, r) = (q.b_mm, q.h_mm, self.radius_mm);
        let kasten = 2. * (b + h);
        let (umfang, drei) = if self.form.i() {
            // Je Zwickel ersetzen πr/2 den rechtwinkligen Weg 2r.
            let u = kasten + 2. * (b - self.steg_mm) - 2. * (4. - PI) * r;
            (u, Some(u - b))
        } else if self.form.chs() {
            (PI * b, None)
        } else {
            let u = kasten - 2. * (4. - PI) * r;
            // Nur die ebene Kontaktbreite ist vollständig verdeckt.
            (u, Some(u - (b - 2. * r)))
        };
        let epsilon_fi = 0.85 * (235. / fy_mpa).sqrt();
        // Hier werden ausschließlich die Klassen aus Tabelle 5.2 übernommen,
        // keine Schubbeul- oder Reduktionswerte aus der Kaltbemessung.
        let d = Druckteile::mit_epsilon(self, &q, epsilon_fi, 1.);
        Ok(Brandprofil {
            form: self.form.titel(),
            i_profil: self.form.i(),
            hohl: self.form.rhs() || self.form.chs(),
            rund: self.form.chs(),
            b_mm: b,
            h_mm: h,
            steg_mm: self.steg_mm,
            gurt_mm: self.gurt_mm,
            radius_mm: r,
            innenradius_mm: self.innenradius_mm,
            a_mm2: q.a_mm2,
            iy_mm4: q.iy_mm4,
            iz_mm4: q.iz_mm4,
            j_mm4: q.j_mm4,
            iw_mm6: q.iw_mm6,
            wy_mm3: q.wy_mm3,
            wz_mm3: q.wz_mm3,
            wpl_y_mm3: q.wpl_y_mm3,
            wpl_z_mm3: q.wpl_z_mm3,
            av_el_y_mm2: q.av_el_y_mm2,
            av_el_z_mm2: q.av_el_z_mm2,
            wt_mm3: q.wt_mm3,
            dicke_mm: q.dicke_mm,
            umfang_mm: umfang,
            umfang_drei_mm: drei,
            kasten_mm: kasten,
            kasten_drei_mm: kasten - b,
            epsilon_fi,
            klasse_druck: d.klasse_druck,
            klasse_my: d.klasse_my,
            klasse_mz: d.klasse_mz,
        })
    }
}

impl Schnitt {
    pub fn pruefen(m: &Modell, v: &Eingabe, zeilen: &[Probe], offen: &mut Vec<String>) -> R<Self> {
        let q = &m.q;
        let d = &m.druckteile;
        let fyd = v.stahl.fy_mpa / v.national.gamma_m0;
        if zeilen.is_empty() || d.a_eff_mm2 <= 0. || d.wz_eff_mm3 <= 0. || d.wy_eff_mm3 <= 0. {
            return Err("Es fehlen Schnitte oder gültige wirksame Querschnittswerte.".into());
        }
        let vergleich = Spannungen { q, druck: d, fyd };
        let schub = fyd / 3f64.sqrt();
        let mut r = Self {
            nrd_kn: d.a_eff_mm2 * fyd * 1e-3,
            ntrd_kn: q.a_mm2 * fyd * 1e-3,
            myrd_knm: d.wy_eff_mm3 * fyd * 1e-6,
            mzrd_knm: d.wz_eff_mm3 * fyd * 1e-6,
            vy_rd_kn: q.av_el_y_mm2 * schub * 1e-3,
            vz_rd_kn: q.av_el_z_mm2 * schub * 1e-3,
            mt_rd_knm: q.wt_mm3 * schub * 1e-6,
            ..Default::default()
        };
        for a in zeilen {
            if !a.values.iter().all(|v| v.is_finite()) {
                return Err("Ungültige Stabschnittgrößen.".into());
            }
            let ufer = match a.side {
                "left" => "links",
                "right" => "rechts",
                "manuell" => "manuell",
                _ => "innen",
            };
            vergleich.pruefe(&mut r, vergleich.punkt(a.x_m, ufer, a.values));
        }
        if !v.manuell {
            for w in zeilen.windows(2) {
                if w[0].element_index == w[1].element_index && w[1].x_m > w[0].x_m {
                    vergleich.bogen(&mut r, &w[0], &w[1]);
                }
            }
        }
        let [_, vy, vz, t, my, mz] = r.max_abs;
        r.klasse = match (r.n_druck_kn > KRAFT_EPS, my > KRAFT_EPS, mz > KRAFT_EPS) {
            (false, false, false) => 0,
            (false, true, false) => d.klasse_my,
            (false, false, true) => d.klasse_mz,
            _ => d.klasse_druck,
        };
        if r.klasse == 4 && !d.klasse4_berechnet {
            offen.push(format!(
                "Klasse 4 · {} Es werden nur Bruttospannungen angezeigt.",
                d.detail
            ));
            r.nur_brutto = true;
        }
        if r.klasse == 4 && r.schubanteil > 0.5 {
            offen.push("Klasse 4 und hohe Schubbeanspruchung. Wechselwirkung nach EN 1993-1-5 zusätzlich nachweisen.".into());
        }
        if (d.beulen_vz && vz > KRAFT_EPS) || (d.beulen_vy && vy > KRAFT_EPS) {
            offen.push("Schubbeulgrenze überschritten. Platte, Aussteifung und Schubtragfähigkeit nach EN 1993-1-5, Abschnitt 5 gesondert untersuchen.".into());
        }
        if t > KRAFT_EPS && m.profil.form.i() {
            offen.push("Offenes Profil mit Torsion. Mt/Wt erfasst nur den Saint-Venant-Anteil bei freier Verwölbung. Bimoment, Wölbnormal- und Wölbschubspannungen mit der tatsächlichen Lagerung prüfen.".into());
        }
        if r.obere_grenze > 1. && r.massgebend.ausnutzung <= 1. {
            offen.push(
                "Intervallgrenze überschreitet 1. Das rechnerische Maximum weiter eingrenzen."
                    .into(),
            );
        }
        Ok(r)
    }
}
