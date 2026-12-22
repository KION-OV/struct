use super::kern::{haupt, loesen, Gesetz, Loesung};
use super::*;

pub(super) fn satz(v: &Eingabe, q: &Querschnitt, f: &Last) -> Auswertung {
    let mut a = Auswertung::default();
    if f.art == GZT {
        let k = f.werte;
        // Auch die unmodifizierte Ausgangsbeanspruchung bleibt enthalten.
        gzt(v, q, k, &mut a);
        if v.wand || v.land == "AT" {
            let mut zusatz = vec![k];
            for i in 0..2 {
                let m = (-k[i]).max(0.) * (q.h / 30.).max(20.) / 1000.;
                if m > k[i + 3].abs() + 1e-10 {
                    let n = zusatz.len();
                    for j in 0..n {
                        for vorzeichen in [-1., 1.] {
                            let mut w = zusatz[j];
                            w[i + 3] = vorzeichen * m;
                            zusatz.push(w);
                        }
                    }
                }
            }
            for w in zusatz.into_iter().skip(1) {
                gzt(v, q, w, &mut a);
            }
        }
        schub(v, q, k, &mut a);
    } else {
        gzg(v, q, f, &mut a);
    }
    a
}

fn minimum(v: &Eingabe, q: &Querschnitt, k: [f64; 8], stahl: [f64; 4]) -> [f64; 4] {
    let r = &v.regeln;
    let mut m = q.untergrenze;
    if v.wand {
        let stark = v.land == "DE" && (v.schlank || k[1].abs() >= 0.3 * q.h * q.fcd);
        let vertikal = if stark {
            0.003 * q.h * 1000.
        } else {
            (r.wand_v * q.h * 1000.).max(r.wand_v_n * k[1].abs() * 1000. / q.fyd)
        };
        let av = (stahl[1] + stahl[3]).max(vertikal);
        let horizontal = (r.wand_h * q.h * 1000.).max(av * if stark { 0.5 } else { r.wand_h_v });
        for i in 0..4 {
            m[i] = m[i].max(if i % 2 == 1 {
                vertikal / 2.
            } else {
                horizontal / 2.
            });
        }
    } else {
        for i in 0..4 {
            m[i] = m[i].max(q.as_biegung[i]).max(stahl[i ^ 1] * r.platte_quer);
        }
    }
    m
}

fn zul(v: &Eingabe, q: &Querschnitt, l: Loesung) -> bool {
    l.druckgrad() <= 1. + 1e-8 && l.zug(q) <= v.eps_ud + 1e-8
}

fn diagnose(e: &R<Loesung>, q: &Querschnitt) -> String {
    match e {
        Ok(l) => format!("εc = {} ‰ · εs = {} ‰", dez(l.druck()), dez(l.zug(q))),
        Err(t) => t.clone(),
    }
}

fn gzt(v: &Eingabe, q: &Querschnitt, k: [f64; 8], out: &mut Auswertung) {
    // Am rein einachsigen Schnitt ohne Querzug gilt die ungekürzte
    // Druckfestigkeit. Für das gerissene mehrachsige Feld wird derselbe
    // reduzierte Wert über die gesamte Bauteildicke angesetzt.
    let einachsig = k[2].abs() + k[5].abs() < 1e-10
        && (k[0].abs() + k[3].abs() < 1e-10 || k[1].abs() + k[4].abs() < 1e-10);
    let fc = if einachsig { q.fcd } else { q.fcd_feld };
    let gesetz = Gesetz::Gzt(fc);
    let ist = loesen(q, k, q.a, gesetz, None);
    if let Ok(l) = &ist {
        for i in 0..4 {
            out.anschluss[i][0] = out.anschluss[i][0].max(l.sigma_s[i]);
            out.anschluss[i][1] = out.anschluss[i][1].max(-l.sigma_s[i]);
        }
        out.ungesichert |= !zul(v, q, *l);
    } else {
        out.ungesichert = true;
    }
    if let Ok(l) = &ist {
        out.wert(
            "GZT · Betondruckdehnung",
            l.druckgrad(),
            k,
            format!(
                "εc = {} ‰ · fcd,angesetzt = {} MPa · {} Iterationen · Rest {:.2e} kN/m mit 2M/h",
                dez(l.druck()),
                dez(fc),
                l.iterationen,
                l.fehler
            ),
        );
        out.wert(
            "GZT · Stahlzugdehnung",
            l.zug(q) / v.eps_ud,
            k,
            format!(
                "εs = {} ‰ · Rechengrenze {} ‰",
                dez(l.zug(q)),
                dez(v.eps_ud)
            ),
        );
        if !zul(v, q, *l) {
            out.fehler.insert(
                "Grenzdehnung der vorhandenen Bewehrung oder des Betons überschritten".into(),
            );
        }
    }
    // Eine realisierbare Flächenkombination suchen. Bei ausreichender
    // Istbewehrung die Kräfte auf jeder Lage einzeln auswerten. Falls
    // nötig die vier Lagen zunächst im vorhandenen Verhältnis verstärken.
    let mut a = q.a;
    let mut z = ist.as_ref().ok().copied().filter(|x| zul(v, q, *x));
    if z.is_none() {
        let limit = (q.a_max / (a[0] + a[2]).max(a[1] + a[3])).clamp(1., 25.);
        let mut f = 1.;
        while f < limit - 1e-10 {
            f = (f * 1.6f64).min(limit);
            let probe = q.a.map(|x| x * f);
            if let Ok(l) = loesen(q, k, probe, gesetz, None) {
                if zul(v, q, l) {
                    a = probe;
                    z = Some(l);
                    break;
                }
            }
        }
        if ist.is_err() {
            out.offen.insert(
                "Für die vorhandenen Stäbe konnte das Gleichgewicht nicht belegt werden".into(),
            );
        }
    }
    let Some(mut nach) = z else {
        out.fehlt = true;
        out.offen.insert("Kein tragfähiger Flächensatz innerhalb des Suchbereichs. Querschnitt und Verteilung ändern".into());
        out.wert("GZT · Ungelöster Schnitt", 1., k, diagnose(&ist, q));
        return;
    };
    let ll = minimum(v, q, k, q.a);
    // Dynamische Mindestwerte gelten im vorhandenen und im vorgeschlagenen
    // Querschnitt. Gleichgewicht und Grenzdehnungen erneut kontrollieren.
    let mut grund = std::array::from_fn(|i| a[i].max(ll[i]));
    for _ in 0..3 {
        let m = minimum(v, q, k, grund);
        for i in 0..4 {
            grund[i] = grund[i].max(m[i]);
        }
    }
    if grund != a {
        match loesen(q, k, grund, gesetz, Some(nach)).or_else(|_| loesen(q, k, grund, gesetz, None))
        {
            Ok(x) if zul(v, q, x) => {
                a = grund;
                nach = x;
            }
            _ => {
                out.fehlt = true;
                out.offen.insert(
                    "Mit den Mindestlagen ist kein numerisch bestätigter Flächensatz verfügbar"
                        .into(),
                );
                return;
            }
        }
    }
    // Kräfte aus demselben Dehnungszustand. Ein bloßes Teilen der
    // Stahlkräfte durch fyd würde Umlagerungen und Dehnung übersehen.
    // Jede Reduktion wird deshalb mit den neuen Flächen zurückgerechnet.
    for _ in 0..3 {
        let mut ziel = std::array::from_fn(|i| (a[i] * nach.sigma_s[i].abs() / q.fyd).max(ll[i]));
        for _ in 0..3 {
            let m = minimum(v, q, k, ziel);
            for i in 0..4 {
                ziel[i] = ziel[i].max(m[i]).min(a[i]);
            }
        }
        if (0..4).all(|i| a[i] - ziel[i] < 0.5) {
            break;
        }
        let mut gefunden = None;
        for anteil in [1., 0.5, 0.2] {
            let probe = std::array::from_fn(|i| a[i] + anteil * (ziel[i] - a[i]));
            if let Ok(l) = loesen(q, k, probe, gesetz, Some(nach)) {
                if zul(v, q, l) {
                    gefunden = Some((probe, l));
                    break;
                }
            }
        }
        let Some((probe, l)) = gefunden else {
            break;
        };
        a = probe;
        nach = l;
    }
    let req = minimum(v, q, k, a);
    for j in 0..2 {
        if a[j] + a[j + 2] > q.a_max + 1e-7 {
            out.fehler.insert(format!(
                "{} · Die bemessenen Lagen überschreiten zusammen As,max",
                ["x", "y"][j]
            ));
        }
    }
    for i in 0..4 {
        if a[i] + 1e-7 < req[i] {
            out.fehlt = true;
            out.offen
                .insert("Abhängige Mindestbewehrungen nicht gemeinsam erfüllt".into());
        }
        if q.a[i] + 1e-7 < ll[i] {
            out.fehler
                .insert(format!("{} · Mindestbewehrung unterschritten", LAGEN[i]));
        }
        out.betrag[i] = out.betrag[i].max(a[i]);
        out.wert(format!("GZT · {} · Stahlfläche",LAGEN[i]),a[i]/q.a[i],k,
            format!("Ansatz {} mm²/m · mindestens {} mm²/m · vorhanden {} mm²/m · σs beim Ansatz {} MPa · Rest {:.2e} kN/m",
                dez(a[i]),dez(req[i].max(ll[i])),dez(q.a[i]),dez(nach.sigma_s[i]),nach.fehler));
    }
    if nach.sigma_s.iter().any(|&s| s < -1e-6) {
        out.offen.insert("Druckbeanspruchte Lagen im Gleichgewicht angesetzt. Seitliche Halterung und Tragwirkung am Detail prüfen".into());
    }
}

fn schub(v: &Eingabe, q: &Querschnitt, k: [f64; 8], out: &mut Auswertung) {
    let v_ed = k[6].hypot(k[7]);
    if v_ed < 1e-8 {
        return;
    }
    let r = &v.regeln;
    let verankert = !v.verankerung.trim().is_empty();
    if !verankert {
        out.offen
            .insert("Weiterführung lbd + d nicht belegt. Querkraftvergleich nur mit ρl = 0".into());
    }
    let rho = if verankert {
        (0..4)
            .map(|i| q.a[i] / (1000. * q.d[i]))
            .fold(0.02, f64::min)
    } else {
        0.
    };
    let hauptn = haupt([k[0], k[1], 2. * k[2]]);
    // Der ungünstigste Hauptzug mindert den Widerstand in allen Richtungen.
    // Günstiger Druck wird nicht angerechnet.
    let scp = -hauptn[0].max(0.) / q.h;
    let d_min = q.d.into_iter().fold(f64::INFINITY, f64::min);
    let d_max = q.d.into_iter().fold(0., f64::max);
    // Kleinste Hebelhöhe und kleinster Beiwert über das ganze Intervall.
    let faktor = 1f64 + (200. / d_max).sqrt().min(1.);
    let koeff = |d: f64| r.v_600 + (r.v_800 - r.v_600) * ((d - 600.) / 200.).clamp(0., 1.);
    let vmin = koeff(d_min).min(koeff(d_max)) * faktor.powf(1.5) * v.fck.sqrt();
    let v_rech = r.crdc * faktor * (100. * rho * v.fck).cbrt();
    let v_rd = (vmin.max(v_rech) + r.schub_k1 * scp) * d_min;
    if v_rd <= 0. {
        out.offen.insert(
            "Bei vorliegendem Membranzug liefert (6.2) keinen positiven Querkraftwiderstand".into(),
        );
        return;
    }
    let eta = v_ed / v_rd;
    out.wert("GZT · Querkraft ohne Schubstahl",eta,k,
        format!("VEd = {} kN/m · VRd,c = {} kN/m · d ≥ {} mm · ρl = {:.6} · k = {} · σcp = {} MPa · vmin = {} MPa",
                dez(v_ed),dez(v_rd),dez(d_min),rho,dez(faktor),dez(scp),dez(vmin)));
    if eta > 1. + 1e-8 {
        if verankert {
            out.schub_ueber = true;
            out.fehler.insert("Querkraft über dem angesetzten Vergleichswiderstand. Richtungsnachweis oder Schubbewehrung erforderlich".into());
        } else {
            out.offen.insert(
                "Vergleich ohne angerechnete Längsbewehrung überschritten. Zugkraftdeckung klären"
                    .into(),
            );
        }
    }
    if -hauptn[1] / q.h >= 0.2 * q.fcd {
        out.offen.insert(
            "Hoher Membrandruck. Anwendungsbereich von (6.2) richtungsabhängig prüfen".into(),
        );
    }
    out.offen.insert("Versatzmaß, Druckstrebenobergrenze, örtliche Lasteinleitung und zusätzliche Zugkraft aus Schub abdecken".into());
}

fn gzg(v: &Eingabe, q: &Querschnitt, f: &Last, out: &mut Auswertung) {
    let k = f.werte;
    let r = &v.regeln;
    let dauer = f.art == DAUER;
    let lang = dauer || f.art == HAEUFIG;
    let e = v.ecm / if lang { 1. + v.phi_eff } else { 1. };
    let gesetz = Gesetz::Gzg(e / 1000.);
    let Ok(l) = loesen(q, k, q.a, gesetz, None) else {
        out.rechnung_offen = true;
        out.offen.insert(format!(
            "{} · Im gerissenen Zustand konnte das Kräftegleichgewicht nicht bestätigt werden",
            f.art
        ));
        return;
    };
    if f.art == SELTEN || dauer {
        let c = v.fck * if dauer { r.c_qp } else { r.c_char };
        let sc = l.sigma_c();
        let eta = sc / c;
        out.wert(
            if dauer {
                "GZG · Grenze des linearen Kriechens"
            } else {
                "GZG · Betondruck charakteristisch"
            },
            eta,
            k,
            format!(
                "σc = {} MPa · Grenze {} MPa · Eeff = {} MPa · Rest {:.2e} kN/m",
                dez(sc),
                dez(c),
                dez(e),
                l.fehler
            ),
        );
        if eta > 1. + 1e-8 {
            if dauer {
                out.offen.insert(
                    "Lineare Kriechannahme nicht abgedeckt. Nichtlineares Kriechen berücksichtigen"
                        .into(),
                );
            } else {
                out.fehler.insert("Vorgegebene Betondruckgrenze in der charakteristischen Kombination überschritten".into());
            }
        }
    }
    if f.art == SELTEN {
        let limit = v.fyk * r.s_char;
        for i in 0..4 {
            let eta = l.sigma_s[i].max(0.) / limit;
            out.wert(
                format!("GZG · {} · Stahlzug", LAGEN[i]),
                eta,
                k,
                format!("σs = {} MPa · Grenze {} MPa", dez(l.sigma_s[i]), dez(limit)),
            );
            if eta > 1. + 1e-8 {
                out.fehler.insert(format!(
                    "{} · Stahlzugspannung über der angesetzten Grenze",
                    LAGEN[i]
                ));
            }
        }
    }
    if l.sigma_s.iter().any(|s| s.abs() >= v.fyk) {
        out.offen.insert(
            "Stahl im GZG außerhalb des elastischen Modells. Kein belastbarer Rissvergleich".into(),
        );
        return;
    }
    if dauer || (f.art == HAEUFIG && v.haeufig_riss) || (f.art == SELTEN && v.selten_riss) {
        for seite in 0..2 {
            risse(v, q, k, l, seite, out);
        }
    }
}

fn zughoehe(e1: f64, e2: f64, h: f64) -> f64 {
    if e1 <= 0. {
        0.
    } else if e2 >= 0. {
        h
    } else {
        h * e1 / (e1 - e2)
    }
}

fn risse(
    v: &Eingabe,
    q: &Querschnitt,
    k: [f64; 8],
    l: Loesung,
    seite: usize,
    out: &mut Auswertung,
) {
    let r = &v.regeln;
    let orient = if seite == 0 { 1. } else { -1. };
    let rand = l.eben(orient);
    let rueck = l.eben(-orient);
    let brutto = |i: usize, sign: f64| k[i] / q.h + sign * 6000. * k[i + 3] / (q.h * q.h);
    let gross = [brutto(0, orient), brutto(1, orient), brutto(2, orient)];
    let mut sr = [0.; 2];
    let mut sr_unbegrenzt = [0.; 2];
    let mut ds = [0.; 2];
    for j in 0..2 {
        let i = 2 * seite + j;
        let ss = l.sigma_s[i].max(0.);
        let a = q.achse[i];
        let dg = v.stab_mm[i];
        let ht = zughoehe(rand[j], rueck[j], q.h);
        let zug = ss > 1e-7 && rand[j] > 0.;
        let hydro = rueck[j] >= 0. && rand[j] > 0.;
        let de = v.land == "DE";
        let dick = de && q.h / a > if hydro { 5. } else { 10. };
        // Bei sehr dicken Bauteilen die Obergrenze des vergrößerten
        // Wirkungsbereichs bilden und die Detaillierung gesondert markieren.
        let mut hc = (if dick { 5. } else { 2.5 }) * a;
        if !hydro {
            let mut bereich = ht / 3.;
            if de && bereich < a {
                bereich = bereich.max(zughoehe(gross[j], brutto(j, -orient), q.h) / 2.);
            }
            hc = hc.min(bereich);
        }
        hc = hc.min(q.h / 2.);
        let weit = v.teilung_mm[i] > 5. * a;
        if !zug || hc < a - 1e-8 {
            sr[j] = 1.3 * q.h;
            sr_unbegrenzt[j] = sr[j];
            if zug {
                out.offen.insert(format!("{} · Stabachse außerhalb des rechnerischen Wirkungsbereichs. Rissabstand mit oberem Grenzwert vergleichen",LAGEN[i]));
            } else {
                if rand[j] > 1e-7 {
                    out.offen.insert(format!(
                        "{} · Äußere Zugzone erreicht die Längsbewehrung nicht",
                        LAGEN[i]
                    ));
                }
                continue;
            }
        } else if weit {
            sr[j] = 1.3 * ht;
            sr_unbegrenzt[j] = sr[j];
        } else {
            let rho = q.a[i] / (1000. * hc);
            sr[j] = r.riss_k3 * (a - dg / 2.) + r.riss_k14 * dg / rho;
            sr_unbegrenzt[j] = sr[j];
            if de && v.verbundgrenze_de.is_some() {
                sr[j] = sr[j].min(ss * dg / (3.6 * v.fct_eff));
            }
        }
        if dick {
            out.offen.insert(
                "Erweiterten Wirkungsbereich bei dicken Bauteilen nach NA.7.1d prüfen".into(),
            );
        }
        let rho = q.a[i] / (1000. * hc.max(a));
        ds[j] =
            ((ss - r.kt * v.fct_eff * (1. + 200000. / v.ecm * rho) / rho).max(0.6 * ss)) / 200000.;
        let wk = sr[j] * ds[j];
        out.wert(
            format!("GZG · {} · Riss", LAGEN[i]),
            wk / v.w_max,
            k,
            format!(
                "wk = {} mm · sr,max = {} mm · Δε = {} ‰ · hceff = {} mm · σs = {} MPa{}",
                dez(wk),
                dez(sr[j]),
                dez(ds[j] * 1000.),
                dez(hc),
                dez(ss),
                if sr[j] < sr_unbegrenzt[j] {
                    format!(
                        " · NA 7.3.4 (3), ohne Begrenzung {} mm",
                        dez(sr_unbegrenzt[j])
                    )
                } else if weit {
                    " · weite Teilung".into()
                } else {
                    String::new()
                }
            ),
        );
        if wk > v.w_max + 1e-8 {
            out.fehler
                .insert(format!("{} · Rissbreite über der Eingabegrenze", LAGEN[i]));
        }
    }
    // Richtung der Hauptzugspannung am ungerissenen Rand. Für die
    // diagonale Dehnung wird keine günstige Betonmitwirkung abgezogen.
    let [pr, sec] = haupt([gross[0], gross[1], 2. * gross[2]]);
    if pr > 1e-9 && pr - sec > 1e-9 {
        let theta = 0.5 * (2. * gross[2]).atan2(gross[0] - gross[1]);
        let (s, c) = (theta.sin().abs(), theta.cos().abs());
        if c.min(s) > 15_f64.to_radians().sin() {
            // Für die zusätzliche Randdehnungshülle keinen Vorteil aus einer
            // kleinen Stahlspannung nur in einer Hauptrichtung ableiten.
            let sdiag = 1. / (c / sr_unbegrenzt[0] + s / sr_unbegrenzt[1]);
            let dif = haupt(rand)[0].max(0.) / 1000.;
            let wk = sdiag * dif;
            let name = ["Unten", "Oben"][seite];
            out.wert(
                format!("GZG · {name} · Schrägrissvergleich"),
                wk / v.w_max,
                k,
                format!(
                    "θ = {}° · sr,max = {} mm · Hauptdehnung am Rand {} ‰ · Vergleich {} mm",
                    dez(theta.to_degrees()),
                    dez(sdiag),
                    dez(1000. * dif),
                    dez(wk)
                ),
            );
            if wk > v.w_max + 1e-8 {
                out.fehler.insert(format!("{name} · Schrägrissvergleich über der Rissgrenze. Konservativen Randdehnungsansatz durch eine vertiefte Untersuchung prüfen"));
            }
        }
    }
}
