//! Doppelseitige symmetrische Quersteifen ohne Ausschnitte. Spaltfreier
//! Kontakt zu beiden Gurten, zentrische Druckeinleitung und zwei Nähte je Blech.
use super::{einleitung::Kraft, querschnitt::chi, *};

impl Naht {
    pub fn fvw(&self, g: &Grundlagen) -> f64 {
        g.fu / (3_f64.sqrt() * self.beta_w * self.gamma2)
    }
}
pub(super) fn pruefen(v: &Traeger, g: &Grundlagen) -> R<()> {
    let steifen = !v.innen.is_empty() || v.rand.iter().any(|r| r.art != Art::Ohne);
    let w = &v.naht;
    if steifen && !v.beidseitig {
        return Err(
            "Quersteifen müssen symmetrisch, beidseitig angeschlossen und seitlich gehalten sein."
                .into(),
        );
    }
    if steifen || g.geschweisst {
        let beta = match g.nenn {
            235 => 0.8,
            275 => 0.85,
            355 => 0.9,
            420 if w.de_2010 => 0.88,
            460 if w.de_2010 => 0.85,
            _ => 1.,
        };
        if w.de_2010 && g.land != "DE" || w.beta_w < beta {
            return Err(format!("Für die gewählte Stahlsorte und Ausgabenzuordnung βw mindestens {beta:.2} ansetzen. Den deutschen Anhang nur für DE wählen."));
        }
        if !belegt(&w.beleg)
            || !zwischen(w.beta_w, 0.8, 1.2)
            || !zwischen(w.gamma2, 1.25, 2.)
            || !zwischen(w.minimum_mm, 3., 50.)
        {
            return Err("Durchlaufende Kehlnähte mit βw, γM2, Mindestdicke und Beleg nach EN 1993-1-8 ergänzen.".into());
        }
        let naht = |a: f64, t: f64| {
            zwischen(a, w.minimum_mm, t.min(g.profil.steg_mm))
                && a >= 3.
                && (g.land != "DE" || a >= t.max(g.profil.steg_mm).sqrt() - 0.5)
        };
        if g.geschweisst && !naht(w.steg_mm, g.profil.gurt_mm) {
            return Err(
                "Dicke der doppelten Gurt-Stegnähte oder nationale Mindestdicke prüfen.".into(),
            );
        }
        let x = v.steifen(g);
        for i in 0..x.len() {
            if let Some((b, _, _)) = angaben(v, i) {
                let frei = (g.profil.b_mm - g.profil.steg_mm) / 2. - g.profil.radius_mm;
                if !zwischen(b.breite_mm, 3., frei)
                    || !zwischen(b.dicke_mm, 3., b.breite_mm.min(g.bis_mm))
                    || !zwischen(b.knickfaktor, 0.75, 5.)
                    || !naht(w.steife_mm, b.dicke_mm)
                    || g.c() - 2. * w.steife_mm < 30_f64.max(6. * w.steife_mm)
                {
                    return Err(format!("Quersteife bei {:.3} m · Breite, Dicke, Werkstoffbereich, Knicklänge oder Schweißnaht prüfen.",x[i]));
                }
                if i > 0 {
                    if let Some((vor, _, _)) = angaben(v, i - 1) {
                        if (x[i] - x[i - 1]) * 1000. <= (vor.dicke_mm + b.dicke_mm) * 0.5 {
                            return Err("Benachbarte Quersteifen überlappen sich.".into());
                        }
                    }
                }
            }
        }
    }
    for r in &v.rand {
        let min = if r.art == Art::Ohne {
            0.
        } else {
            r.blech.dicke_mm / 2.
        };
        let e = if r.art == Art::Doppel {
            r.abstand_mm
        } else {
            0.
        };
        if !zwischen(r.ueberstand_mm, e + min, 10000.)
            || r.art == Art::Doppel
                && (!zwischen(e, 0., g.hw()) || e <= 0.1 * g.hw() || e <= r.blech.dicke_mm)
        {
            return Err("Überstand und Endpfosten prüfen. Zwei Steifenpaare benötigen e > 0,1 hw und Platz bis zur äußeren Blechkante.".into());
        }
    }
    Ok(())
}
fn angaben(v: &Traeger, i: usize) -> Option<(&Abmessung, Art, f64)> {
    if i > 0 && i <= v.innen.len() {
        return Some((&v.innen[i - 1].blech, Art::Paar, 0.));
    }
    let rand = &v.rand[usize::from(i > 0)];
    (rand.art != Art::Ohne).then_some((&rand.blech, rand.art, rand.abstand_mm))
}

#[derive(Serialize)]
pub(super) struct Nachweis {
    pub x_m: f64,
    pub art: &'static str,
    pub a_st_mm2: f64,
    pub steganteil_mm: f64,
    pub i_st_mm4: f64,
    pub i_min_mm4: f64,
    pub a_min_paar_mm2: f64,
    pub drillen: f64,
    pub schlankheit_blech: f64,
    pub last_kn: f64,
    pub schub_kn: f64,
    pub n_st_kn: f64,
    pub delta_n_kn: f64,
    pub sigma_m_n_mm2: f64,
    pub w0_mm: f64,
    pub auslenkung_mm: Option<f64>,
    pub n_cr_kn: f64,
    pub lambda: f64,
    pub chi_c: f64,
    pub n_b_rd_kn: f64,
    pub grenze_zweitordnung_kn: f64,
    pub sigma_mpa: Option<f64>,
    pub druck: f64,
    pub knicken: f64,
    pub kontakt: f64,
    pub naht: f64,
    pub verformung: Option<f64>,
    pub spannung: Option<f64>,
    pub steifigkeit: f64,
    pub paarflaeche: f64,
    pub ausnutzung: f64,
}

pub(super) fn rechnen(
    v: &Traeger,
    g: &Grundlagen,
    felder: &[feld::Feld],
    werte: &[feld::Pruefung],
    lasten: &[Kraft],
    offen: &mut BTreeSet<String>,
) -> Vec<Nachweis> {
    let x = v.steifen(g);
    let mut erg = vec![];
    let hw = g.hw();
    let tw = g.profil.steg_mm;
    let b = hw + g.profil.gurt_mm;
    let eps = g.eps();
    for (i, &ort) in x.iter().enumerate() {
        let Some((r, art, e)) = angaben(v, i) else {
            continue;
        };
        let innen = i > 0 && i + 1 < x.len();
        let (w, t) = (r.breite_mm, r.dicke_mm);
        let mut mit = 0.;
        let mut a_min = b;
        let mut imin = 0_f64;
        let mut sigma_m = 0_f64;
        let mut schub = 0.;
        for j in i.saturating_sub(1)..=(i.min(felder.len() - 1)) {
            let f = &felder[j];
            let z = &werte[j];
            let a = f.a_mm;
            // Die halbe Feldbreite verhindert eine doppelte Zuordnung am kurzen Feld.
            mit += (15. * eps * tw).min(a / 2.);
            a_min = a_min.min(a);
            let soll = if a / hw < 2_f64.sqrt() {
                1.5 * hw.powi(3) * tw.powi(3) / (a * a)
            } else {
                0.75 * hw * tw.powi(3)
            };
            if innen {
                imin = imin.max(soll);
            }
            // Größte Druckspannung über die volle Stegfläche ist eine obere
            // Grenze des Druckresultierenden. Je Feld derselbe Lastfall.
            let n = z.druck_oben_mpa * g.aw();
            let verh = (g.c() / a).powi(2) / 4.;
            sigma_m = sigma_m.max(verh * n / b);
            let v0 = g.fy * g.aw() / (3_f64.sqrt() * g.gamma1 * f.lambda_w.powi(2)) * 1e-3;
            schub += (z.v_max_kn - v0).max(0.);
        }
        sigma_m *= (i.saturating_sub(1)..=(i.min(felder.len() - 1)))
            .map(|j| 1. / felder[j].a_mm)
            .sum::<f64>();
        let last = lasten
            .iter()
            .filter(|z| (z.x_m - ort).abs() < TOL)
            .map(|z| z.oben_kn.max(z.unten_kn))
            .sum::<f64>();
        let n_st = last + schub;
        let n_delta = sigma_m * b * b / std::f64::consts::PI.powi(2) * 1e-3;
        let a_paar = 2. * w * t;
        let a = a_paar + mit * tw;
        let y = tw * 0.5 + w;
        let i_st = 2. * t * (y.powi(3) - (tw * 0.5).powi(3)) / 3. + mit * tw.powi(3) / 12.;
        let a_min_paar = if art == Art::Doppel {
            4. * hw * tw * tw / e
        } else {
            0.
        };
        let paarflaeche = a_min_paar / a_paar;
        let steifigkeit = imin / i_st;
        let schlankheit_blech = w / (14. * eps * t);
        // Offene Steifen, St.-Venant-Torsion des Rechtecks ohne Steg.
        let it = w * t.powi(3) * (1. / 3. - 0.21 * t / w);
        let ip = w * t * (w * w / 3. + t * t / 12.);
        let drillen = 5.3 * g.fy * ip / (E * it);
        let euler = |l: f64| std::f64::consts::PI.powi(2) * E * i_st / (l * l) * 1e-3;
        let n_cr = euler(r.knickfaktor * hw);
        let lambda = (a * g.fy * 1e-3 / n_cr).sqrt();
        let chi_c = chi(lambda, 0.49);
        let n_b_rd = chi_c * a * g.fy / g.gamma1 * 1e-3;
        let druck = n_st * 1000. / (a * g.fyd());
        let knicken = n_st / n_b_rd;
        let kontakt = last * 1000. / (a_paar * g.fyd());
        let naht = n_st * 1000.
            / (4. * v.naht.steife_mm * (g.c() - 2. * v.naht.steife_mm) * v.naht.fvw(g));
        // Gelenkige Quersteife mit sinusförmiger Vorverformung nach 9.2.1.
        let w0 = a_min / 300.;
        let grenze = euler(b);
        let p = (n_st + n_delta) / grenze;
        let auslenkung = (p < 1.).then(|| w0 * p / (1. - p));
        let sigma = auslenkung.map(|d| 1000. * (n_st / a + (n_st + n_delta) * (w0 + d) * y / i_st));
        let verformung = auslenkung.map(|d| d * 300. / b);
        let spannung = sigma.map(|s| s * g.gamma1 / g.fy);
        let ausnutzung = [
            paarflaeche,
            steifigkeit,
            schlankheit_blech,
            drillen,
            druck,
            knicken,
            kontakt,
            naht,
            verformung.unwrap_or(p),
            spannung.unwrap_or(p),
        ]
        .into_iter()
        .fold(0., f64::max);
        if p >= 1. {
            offen.insert(format!("Quersteife bei {ort:.3} m · elastische Verzweigung erreicht. Kein Gleichgewicht der vorverformten Steife."));
        }
        if schlankheit_blech > 1. {
            offen.insert(format!(
                "Quersteife bei {ort:.3} m · freie Plattenkante der Steife in Klasse 4."
            ));
        }
        if ausnutzung > 1. {
            offen.insert(format!("Quersteife bei {ort:.3} m · Bedingung für die angesetzte Feldbegrenzung oder Lasteinleitung verletzt. Felder neu zuordnen."));
        }
        erg.push(Nachweis {
            x_m: ort,
            art: if innen {
                "Zwischensteife"
            } else if art == Art::Doppel {
                "Starrer Endpfosten"
            } else {
                "Verformbare Endsteife"
            },
            a_st_mm2: a,
            steganteil_mm: mit,
            i_st_mm4: i_st,
            i_min_mm4: imin,
            a_min_paar_mm2: a_min_paar,
            drillen,
            schlankheit_blech,
            last_kn: last,
            schub_kn: schub,
            n_st_kn: n_st,
            delta_n_kn: n_delta,
            sigma_m_n_mm2: sigma_m,
            w0_mm: w0,
            auslenkung_mm: auslenkung,
            n_cr_kn: n_cr,
            lambda,
            chi_c,
            n_b_rd_kn: n_b_rd,
            grenze_zweitordnung_kn: grenze,
            sigma_mpa: sigma,
            druck,
            knicken,
            kontakt,
            naht,
            verformung,
            spannung,
            steifigkeit,
            paarflaeche,
            ausnutzung,
        });
    }
    erg
}
