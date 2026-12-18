//! Druckeinleitung am Flansch. Die Querkräfte werden am linken und rechten
//! Elementufer desselben Knotens gelesen. Einzelne Punktlasten bleiben auch
//! dann erhalten, wenn ihre Resultierende im Freischnitt verschwindet.
use super::{
    feld::{Feld, Kontext},
    querschnitt::Blech,
    *,
};
use crate::{fem::norm, polygon::dot, system::minus};

#[derive(Serialize)]
pub(super) struct Kraft {
    pub x_m: f64,
    pub knoten: usize,
    pub links: Option<[f64; 6]>,
    pub rechts: Option<[f64; 6]>,
    pub fz_kn: f64,
    pub oben_kn: f64,
    pub unten_kn: f64,
    pub lager: bool,
    pub direkt: bool,
    pub punktlasten_kn: Vec<f64>,
    pub anschluss_kn: f64,
}

pub(super) fn kraefte(
    v: &Traeger,
    g: &Grundlagen,
    s: &System,
    t: &Körper,
    m: &Netz,
    werte: &[Probe],
    faktoren: &BTreeMap<String, f64>,
) -> R<Vec<Kraft>> {
    let [a, b] = t.punkte.ok_or("Stabachse fehlt.")?;
    let z = stabschnitt::achsen(minus(b, a))[2];
    let mut ufer: BTreeMap<usize, [Option<Probe>; 2]> = BTreeMap::new();
    for &p in werte {
        let (a, b, ..) = m.staebe[p.element_index];
        let (k, j) = match p.side {
            "left" => (b, 0),
            "right" => (a, 1),
            _ => continue,
        };
        if ufer.entry(k).or_default()[j].replace(p).is_some() {
            return Err("Mehrdeutige Schnittufer am selben Knoten.".into());
        }
    }
    let mut lasten: BTreeMap<usize, Vec<f64>> = BTreeMap::new();
    for l in s
        .lasten
        .iter()
        .filter(|l| l.id == t.id && l.punkt.is_some())
    {
        let f = faktoren.get(&l.fall).copied().unwrap_or_default();
        let k = f * if l.lokal { l.v[2] } else { dot(l.v, z) };
        if k.abs() <= TOL {
            continue;
        }
        let ort = l.punkt.unwrap();
        let i = ufer
            .keys()
            .find(|&&i| norm(minus(m.punkte[i], ort)) < TOL)
            .ok_or("Punktlast keiner Stelle des FEM-Stabes zuordenbar.")?;
        lasten.entry(*i).or_default().push(k);
    }
    let mut kr = vec![];
    for (i, [a, b]) in ufer {
        let x = a.or(b).ok_or("Knotenschnitt fehlt.")?.x_m;
        if a.is_none() && x > TOL || b.is_none() && x < g.laenge_m - TOL {
            return Err("An einem inneren Lastknoten fehlt ein Schnittufer.".into());
        }
        let fz = a.map_or(0., |p| p.values[2]) - b.map_or(0., |p| p.values[2]);
        let punkt = lasten.remove(&i).unwrap_or_default();
        let rest = fz - punkt.iter().sum::<f64>();
        let mut oben = 0.;
        let mut unten = 0.;
        for k in punkt.iter().copied().chain([rest]) {
            if k > 0. {
                unten += k;
            } else {
                oben -= k;
            }
        }
        if oben.max(unten) < 1e-6 {
            continue;
        }
        let direkt = (x < TOL && v.rand[0].art != Art::Ohne)
            || ((x - g.laenge_m).abs() < TOL && v.rand[1].art != Art::Ohne)
            || v.innen.iter().any(|q| (q.x_m - x).abs() < TOL);
        kr.push(Kraft {
            x_m: x,
            knoten: i,
            links: a.map(|p| p.values),
            rechts: b.map(|p| p.values),
            fz_kn: fz,
            oben_kn: oben,
            unten_kn: unten,
            lager: m.lager.contains(&i)
                && m.fix.get(&i).is_none_or(|fix| {
                    (0..3).any(|j| {
                        z[j].abs() > TOL && (fix[j] || m.federn.get(&i).is_some_and(|c| c[j] > 0.))
                    })
                }),
            direkt,
            punktlasten_kn: punkt,
            anschluss_kn: rest,
        });
    }
    kr.sort_by(|a, b| a.x_m.total_cmp(&b.x_m));
    Ok(kr)
}

#[derive(Clone, Copy, Serialize)]
struct Tragwert {
    typ: &'static str,
    ss_mm: f64,
    c_mm: Option<f64>,
    kf: f64,
    fcr_kn: f64,
    m1: f64,
    m2: f64,
    le_mm: Option<f64>,
    ly_mm: f64,
    lambda_f: f64,
    chi_f: f64,
    leff_mm: f64,
    frd_kn: f64,
}
impl Tragwert {
    fn neu(g: &Grundlagen, kf: f64, a: f64, ss: f64, c: Option<f64>, typ: &'static str) -> Self {
        let (tw, tf, hw) = (g.profil.steg_mm, g.profil.gurt_mm, g.hw());
        let fcr = 0.9 * kf * E * tw.powi(3) / hw;
        let m1 = g.profil.b_mm / tw;
        let le = c.map(|c| (kf * E * tw * tw / (2. * g.fy * hw)).min(ss + c));
        let laenge = |m2: f64| {
            let l = (ss + 2. * tf * (1. + (m1 + m2).sqrt())).min(a);
            if let Some(e) = le {
                l.min(e + tf * (m1 / 2. + (e / tf).powi(2) + m2).sqrt())
                    .min(e + tf * (m1 + m2).sqrt())
            } else {
                l
            }
        };
        // Zuerst m₂ = 0. Nur bei λF > 0,5 steigt die Ausbreitungslänge.
        let m2 = if laenge(0.) * tw * g.fy / fcr > 0.25 {
            0.02 * (hw / tf).powi(2)
        } else {
            0.
        };
        let ly = laenge(m2);
        let lambda_f = (ly * tw * g.fy / fcr).sqrt();
        let chi_f = (0.5 / lambda_f).min(1.);
        let leff = chi_f * ly;
        Self {
            typ,
            ss_mm: ss,
            c_mm: c,
            kf,
            fcr_kn: fcr * 1e-3,
            m1,
            m2,
            le_mm: le,
            ly_mm: ly,
            lambda_f,
            chi_f,
            leff_mm: leff,
            frd_kn: g.fy * tw * leff / g.gamma1 * 1e-3,
        }
    }
}
#[derive(Serialize)]
pub(super) struct Nachweis {
    pub von_m: f64,
    pub bis_m: f64,
    pub seite: &'static str,
    pub anzahl: usize,
    pub f_ed_kn: f64,
    tragwert: Tragwert,
    pub eta2: f64,
    pub eta72: f64,
    pub na7: Option<f64>,
    pub sigma_z_mpa: f64,
    pub zugflansch: bool,
    pub vergleich: f64,
    pub schnitt: feld::Schnitt,
    pub ausnutzung: f64,
}
impl Nachweis {
    pub fn detail(&self) -> String {
        let f = &self.tragwert;
        format!("Typ {} · ss {:.1} mm · kF {:.3} · Fcr {:.2} kN · ly {:.1} mm · λF {:.3} · χF {:.3} · Leff {:.1} mm · FRd {:.2} kN",
            f.typ,f.ss_mm,f.kf,f.fcr_kn,f.ly_mm,f.lambda_f,f.chi_f,f.leff_mm,f.frd_kn)
    }
}
struct Gruppe {
    von: f64,
    bis: f64,
    seite: &'static str,
    z: f64,
    anzahl: usize,
    f: f64,
    paar: bool,
}
impl Gruppe {
    fn wert(&self, c: &Kontext<'_>, offen: &mut BTreeSet<String>) -> R<Tragwert> {
        let (g, v, f) = (c.g, c.v, c.f);
        let hw = g.hw();
        let platte = v.kontakt.iter().find(|p| (p.x_m - self.von).abs() < TOL);
        let ss = if self.anzahl > 1 {
            (self.bis - self.von) * 1000.
        } else {
            platte.map_or(v.lagerlaenge_mm, |p| if p.folgt { p.ss_mm } else { 0. })
        };
        let x = (self.von + self.bis) / 2.;
        let links = x * 1000. + v.rand[0].ueberstand_mm - ss / 2.;
        let rechts = (g.laenge_m - x) * 1000. + v.rand[1].ueberstand_mm - ss / 2.;
        if links < -TOL || rechts < -TOL {
            return Err(format!("Lastplatte bei {x:.3} m ragt über das Trägerende. Kontaktlänge oder Überstand prüfen."));
        }
        let enden = [
            (f.von_m < TOL && v.rand[0].art == Art::Ohne, links),
            (
                f.bis_m > g.laenge_m - TOL && v.rand[1].art == Art::Ohne,
                rechts,
            ),
        ];
        let abstand = enden
            .iter()
            .filter(|a| a.0)
            .map(|p| p.1.max(0.))
            .min_by(f64::total_cmp);
        let zusatz = if abstand.is_some() {
            0.
        } else {
            2. * (hw / f.a_mm).powi(2)
        };
        let k = if self.paar { 3.5 } else { 6. };
        let mut wert = Tragwert::neu(
            g,
            k + zusatz,
            f.a_mm,
            ss,
            None,
            if self.paar { "b" } else { "a" },
        );
        if let Some(rand) = abstand.filter(|z| *z < hw) {
            let k = (2. + 6. * (ss + rand) / hw).min(6.);
            let ende = Tragwert::neu(g, k, f.a_mm, ss, Some(rand), "c");
            if self.paar {
                offen.insert(format!(
                    "Gegenlasten am freien Ende bei {x:.3} m · Typen b und c gesondert beurteilen."
                ));
                if ende.frd_kn < wert.frd_kn {
                    wert = ende;
                }
            } else {
                wert = ende;
            }
        }
        if self.anzahl == 1
            && ((self.von - f.von_m) * 1000. < ss / 2. && f.von_m > TOL
                || (f.bis_m - self.bis) * 1000. < ss / 2. && f.bis_m < g.laenge_m - TOL)
        {
            offen.insert(format!("Die Kontaktfläche bei {x:.3} m trifft eine Quersteife außerhalb ihrer Achse. Lastverteilung prüfen."));
        }
        Ok(wert)
    }
    fn nachweis(
        &self,
        c: &Kontext<'_>,
        werte: &[Probe],
        offen: &mut BTreeSet<String>,
    ) -> R<Nachweis> {
        let g = c.g;
        let w = self.wert(c, offen)?;
        let eta2 = self.f / w.frd_kn;
        // z = 0 am belasteten Stegrand. Kein günstiger Einfluss benachbarter Steifen.
        let sz = self.f * 1000. / ((w.ss_mm + 2. * g.profil.gurt_mm) * g.profil.steg_mm);
        let mut r: Option<Nachweis> = None;
        for p in werte
            .iter()
            .filter(|p| p.x_m >= self.von - TOL && p.x_m <= self.bis + TOL)
        {
            let s = c.schnitt(p, false);
            let [n, vy, vz, t, my, mz] = p.values;
            let q = c.q;
            let sx = n * 1000. / if n < 0. { q.a_eff_mm2 } else { q.a_zug_mm2 };
            let sx = sx + 1e6 * my * self.z / q.wy_mm3 + 1e6 * mz.abs() / q.wz_mm3;
            let zugflansch = self.paar || sx > 0.;
            let tau = 1000. * (vz.abs() / g.profil.av_el_z_mm2 + vy.abs() / g.profil.av_el_y_mm2)
                + 1e6 * t.abs() / g.profil.wt_mm3;
            let sx_grenze = s.eta1 * g.fyd();
            let vergleich = if zugflansch {
                (sx_grenze * sx_grenze + sz * sz + sx_grenze * sz + 3. * tau * tau).sqrt() / g.fyd()
            } else {
                0.
            };
            let eta72 = (eta2 + 0.8 * s.eta1) / 1.4;
            let na7 = (g.land == "DE").then(|| {
                // Kein negativer Potenzansatz und keine Division durch V = 0.
                // Bei nicht eindeutig zuordenbarer Entlastung entfällt der Abzug.
                let v = if self.paar || self.anzahl > 1 || 2. * s.v_kn + 1e-6 < self.f {
                    s.v_kn
                } else {
                    (s.v_kn - self.f * 0.5).max(0.)
                };
                s.eta1_strich.powf(3.6) + (v / c.f.vbw_kn).powf(1.6) + eta2
            });
            let grad = eta2.max(eta72).max(na7.unwrap_or(0.)).max(vergleich);
            if r.as_ref().is_none_or(|vor| grad > vor.ausnutzung) {
                r = Some(Nachweis {
                    von_m: self.von,
                    bis_m: self.bis,
                    seite: self.seite,
                    anzahl: self.anzahl,
                    f_ed_kn: self.f,
                    tragwert: w,
                    eta2,
                    eta72,
                    na7,
                    sigma_z_mpa: sz,
                    zugflansch,
                    vergleich,
                    schnitt: s,
                    ausnutzung: grad,
                });
            }
        }
        r.ok_or("Keine gleichzeitigen Kräfte im Bereich der Lasteinleitung.".into())
    }
}
pub(super) fn rechnen(
    v: &Traeger,
    g: &Grundlagen,
    q: &Blech,
    felder: &[Feld],
    kraefte: &[Kraft],
    werte: &[Probe],
    offen: &mut BTreeSet<String>,
) -> R<Vec<Nachweis>> {
    let mut r = vec![];
    for feld in felder {
        let c = Kontext { v, g, q, f: feld };
        let innen = kraefte
            .iter()
            .filter(|p| !p.direkt && p.x_m >= feld.von_m - TOL && p.x_m <= feld.bis_m + TOL)
            .collect::<Vec<_>>();
        let mut einzel = vec![];
        for p in innen {
            let paar = p.oben_kn.min(p.unten_kn) > 1e-6;
            if p.lager && feld.schubbeulen {
                offen.insert(format!(
                    "Auflager bei {:.3} m · erforderliche Quersteife nach 5.1(2) fehlt.",
                    p.x_m
                ));
            }
            if paar && p.fz_kn.abs() > 1e-6 {
                offen.insert(format!("Bei {:.3} m wirken gegenläufige und einseitige Kräfte gemeinsam. Ungünstiges Lasteinleitungsmodell im Detail prüfen.",p.x_m));
            }
            let z = if p.oben_kn > p.unten_kn { 1. } else { -1. };
            let seite = if paar {
                "beide Gurte"
            } else if z > 0. {
                "oben"
            } else {
                "unten"
            };
            let gruppe = Gruppe {
                von: p.x_m,
                bis: p.x_m,
                seite,
                z,
                anzahl: 1,
                f: p.oben_kn.max(p.unten_kn),
                paar,
            };
            r.push(gruppe.nachweis(&c, werte, offen)?);
            einzel.push(gruppe);
        }
        // 6.3(2). Alle zusammenhängenden Lastgruppen derselben Seite mit
        // äußerem Achsabstand unter hw, zusätzlich zum Einzelkraftnachweis.
        for (i, a) in einzel.iter().enumerate() {
            let mut f = a.f;
            let mut anzahl = 1;
            for b in &einzel[i + 1..] {
                if (b.von - a.von) * 1000. >= g.hw() {
                    break;
                }
                if b.seite != a.seite {
                    if a.paar || b.paar {
                        offen.insert(
                            "Benachbarte beidseitige und einseitige Lasten im Detail untersuchen."
                                .into(),
                        );
                    }
                    continue;
                }
                f += b.f;
                anzahl += 1;
                if r.len() >= 4096 {
                    return Err(
                        "Zu viele überlagerte Kontaktzonen. Lastverteilung örtlich nachweisen."
                            .into(),
                    );
                }
                let gruppe = Gruppe {
                    von: a.von,
                    bis: b.von,
                    seite: a.seite,
                    z: a.z,
                    anzahl,
                    f,
                    paar: a.paar,
                };
                r.push(gruppe.nachweis(&c, werte, offen)?);
            }
        }
    }
    Ok(r)
}
