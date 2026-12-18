//! EC3-Komponenten der zentrischen, ungesteiften I/H-Fußplatte.
use super::*;
mod komponenten;
use std::f64::consts::{PI, SQRT_2};

#[derive(Debug, Serialize)]
pub(super) struct Linie {
    pub von: Ort,
    pub bis: Ort,
    pub a_mm: f64,
    pub l_eff_mm: f64,
}
#[derive(Debug, Serialize)]
pub(super) struct Aufbau {
    pub fcd_mpa: f64,
    pub beta_j: f64,
    pub fjd_mpa: f64,
    pub c_mm: f64,
    pub c_frei_mm: f64,
    pub flaechen: Vec<kontakt::Rechteck>,
    pub gurtflaechen: Vec<kontakt::Rechteck>,
    pub naehte: Vec<Linie>,
    pub aw_mm2: f64,
    pub iw_u_mm4: f64,
    pub iw_v_mm4: f64,
    pub fvw_mpa: f64,
    pub rand_mm: Ort,
    pub mx_mm: f64,
    pub n_mm: f64,
    pub leff1_mm: f64,
    pub leff2_mm: f64,
    pub lb_mm: f64,
    pub lb_stern_mm: f64,
    pub m1_knmm: f64,
    pub m2_knmm: f64,
    pub ft1_kn: f64,
    pub ft2_kn: f64,
    pub ft3_kn: f64,
    pub ft12_kn: f64,
    pub ft_kn: f64,
    pub druckstreifen_mm: f64,
    pub loch_rd_kn: Ort,
    pub stanzen_kn: f64,
    pub f1_vb_kn: f64,
    pub f2_vb_kn: f64,
    pub ft_b_kn: f64,
}
#[derive(Debug, Serialize)]
pub(super) struct Stahlseite {
    pub paar: Option<komponenten::Kraeftepaar>,
    pub nahtpunkt_mm: Ort,
    pub naht_mpa: [f64; 3],
    pub naht_nummer: usize,
    pub sigma_druck_mpa: f64,
    pub sigma_zug_mpa: f64,
    pub plattenweg_mm: f64,
    pub verh_weg: f64,
    pub reihen_kn: Ort,
    pub doppelter_hoechtzug_kn: Ort,
}
fn gruppe(v: &Fuss, q: &modell::Querschnitt) -> R<Vec<Linie>> {
    let mut linien = vec![];
    let mut linie = |von: Ort, bis: Ort, a: f64, teil: f64| -> R<()> {
        if !bereich(a, v.werte.min_a_mm, v.t_mm.min(teil) / SQRT_2) {
            return Err(format!("Nahtdicke an {teil:.1} mm starkem Profilteil prüfen. Mindestens {:.2} mm, Schenkel √2 a muss auf beide Bleche passen.",v.werte.min_a_mm));
        }
        let d = [bis[0] - von[0], bis[1] - von[1]];
        let l = ort(d);
        if l - 2. * a < (6. * a).max(30.) || l <= 0. {
            return Err("Wirksame Nahtlänge nach Endabzügen kürzer als max(30 mm, 6a). Freie Längen neben Ausrundungen prüfen.".into());
        }
        let e = d.map(|x| a * x / l);
        linien.push(Linie {
            von: [von[0] + e[0], von[1] + e[1]],
            bis: [bis[0] - e[0], bis[1] - e[1]],
            a_mm: a,
            l_eff_mm: l - 2. * a,
        });
        Ok(())
    };
    let (x, y) = (q.b / 2., q.h / 2.);
    let (w, r) = (q.tw / 2., q.r);
    let oben = y - q.tf;
    if x <= w + r || oben <= r || 2. * v.a_gurt_mm * SQRT_2 >= 2. * oben {
        return Err("Flansche, Steg und Radien lassen keine getrennten Nahtlinien zu.".into());
    }
    for s in [-1., 1.] {
        linie([-x, s * y], [x, s * y], v.a_gurt_mm, q.tf)?;
        for k in [-1., 1.] {
            linie(
                [k * (w + r), s * oben],
                [k * x, s * oben],
                v.a_gurt_mm,
                q.tf,
            )?;
        }
        linie([s * w, -oben + r], [s * w, oben - r], v.a_steg_mm, q.tw)?;
    }
    Ok(linien)
}
pub(super) fn aufbau(v: &Fuss, q: &modell::Querschnitt, a: &Anker) -> R<Aufbau> {
    let p = &v.werte;
    let fcd_mpa = p.alpha_cc * v.beton.fck_mpa / p.gamma_c;
    // Keine Erhöhung über eine Lastverteilungsfläche Ac1 > Ac0. Bei direktem
    // Kontakt zusätzlich die gleiche Abminderung als untere Rechenannahme.
    let beta_j = 2. / 3.;
    let fjd_mpa = if v.beton.t_moertel_mm > TOL {
        (beta_j * fcd_mpa).min(v.beton.f_moertel_mpa / p.gamma_c)
    } else {
        beta_j * fcd_mpa
    };
    let fy = v.platte.fy_mpa / p.gamma_m0;
    let c_mm = v.t_mm * (fy / (3. * fjd_mpa)).sqrt();
    let flaechen = kontakt::flaechen(v, q, c_mm, true);
    let gurtflaechen = kontakt::flaechen(v, q, c_mm, false);
    let c_frei_mm = c_mm.min(
        ((v.b_mm - q.b) / 2.)
            .max((v.l_mm - q.h) / 2.)
            .max(q.h / 2. - q.tf),
    );
    let naehte = gruppe(v, q)?;
    let aw_mm2 = naehte.iter().map(|w| w.l_eff_mm * w.a_mm).sum();
    let i = |j: usize| {
        naehte
            .iter()
            .map(|w| {
                let (x, y) = (w.von[j], w.bis[j]);
                w.a_mm * w.l_eff_mm * (x * x + x * y + y * y) / 3.
            })
            .sum::<f64>()
    };
    let (iw_u_mm4, iw_v_mm4) = (i(1), i(0));
    let fvw_mpa = v.platte.fu_mpa.min(v.profil.fu_mpa) / (3_f64.sqrt() * p.beta_w * p.gamma_m2);
    let [w, s] = v.raster_mm;
    let [e, ex] = [(v.b_mm - w) / 2., (v.l_mm - s) / 2.];
    let d0 = v.loch_mm;
    let platz = a.scheibe_mm / 2.;
    if e.min(ex) < (1.2 * d0).max(platz)
        || w.min(s) < 2.4 * d0
        || (s - q.h) / 2. < platz + SQRT_2 * v.a_gurt_mm
        || w > q.b
        || w < 2. * platz
    {
        return Err("Anker außen neben den Flanschen anordnen. Scheibe und Naht brauchen Platz, Achsen innerhalb der Flanschbreite, am Blechrand mindestens 1,2 d₀ und untereinander 2,4 d₀.".into());
    }
    // Überstehende, durch eine Flanschnaht angeschlossene Reihe mit zwei
    // Schrauben. Tabelle 6.6 in Verbindung mit Bild 6.10 und Tabelle 6.2.
    let mx_mm = (s - q.h) / 2. - 0.8 * SQRT_2 * v.a_gurt_mm;
    let n_mm = ex.min(1.25 * mx_mm);
    let lcp = (2. * PI * mx_mm)
        .min(PI * mx_mm + w)
        .min(PI * mx_mm + 2. * e);
    let lnc = (4. * mx_mm + 1.25 * ex)
        .min(e + 2. * mx_mm + 0.625 * ex)
        .min(0.5 * v.b_mm)
        .min(w / 2. + 2. * mx_mm + 0.625 * ex);
    let leff1_mm = lcp.min(lnc).min(q.b);
    let leff2_mm = lnc.min(q.b);
    let lb_mm = 8. * a.d_mm + v.beton.t_moertel_mm + v.t_mm + a.scheibe_t_mm + 0.5 * a.mutter_mm;
    let lb_stern_mm = 8.8 * mx_mm.powi(3) * a.as_mm2 / (leff1_mm * v.t_mm.powi(3));
    let m1_knmm = 0.25 * leff1_mm * v.t_mm.powi(2) * fy / 1000.;
    let m2_knmm = 0.25 * leff2_mm * v.t_mm.powi(2) * fy / 1000.;
    let ft_b_kn = (0.9 * a.as_mm2 * a.fuk_mpa / (p.gamma_m2 * 1000.)).min(a.nrks_kn / p.gamma_ms_n);
    let ft1_kn = 4. * m1_knmm / mx_mm;
    let ft2_kn = (2. * m2_knmm + 2. * n_mm * ft_b_kn) / (mx_mm + n_mm);
    let ft3_kn = 2. * ft_b_kn;
    let ft12_kn = 2. * m1_knmm / mx_mm;
    let ft_kn = if lb_mm <= lb_stern_mm {
        ft1_kn.min(ft2_kn)
    } else {
        ft12_kn
    }
    .min(ft3_kn);
    // Zusätzlich je Anker ein eigener elastischer Streifen für die Steifigkeit.
    let druckstreifen_mm = (leff1_mm / 2.).min(w).min(q.b / 2.).min(2. * e);
    let eb = [e, ex];
    let loch_rd_kn = std::array::from_fn(|i| {
        let j = 1 - i;
        let alpha = (eb[i] / (3. * d0))
            .min(v.raster_mm[i] / (3. * d0) - 0.25)
            .min(a.fuk_mpa / v.platte.fu_mpa)
            .min(1.);
        let k1 = (2.8 * eb[j] / d0 - 1.7)
            .min(1.4 * v.raster_mm[j] / d0 - 1.7)
            .min(2.5);
        // Verformungsbegrenzung als ungünstige zusätzliche Obergrenze.
        (alpha * k1).min(1.5) * v.platte.fu_mpa * a.d_mm * v.t_mm / (1000. * p.gamma_m2)
    });
    let stanzen_kn = 0.6 * PI * 1.5 * a.d_mm * v.t_mm * v.platte.fu_mpa / (1000. * p.gamma_m2);
    let f1_vb_kn =
        (0.5 * a.fuk_mpa * a.as_mm2 / (1000. * p.gamma_m2)).min(a.k7 * a.vrks0_kn / p.gamma_ms_v);
    let f2_vb_kn = (0.44 - 0.0003 * a.fyk_mpa) * a.fuk_mpa * a.as_mm2 / (1000. * p.gamma_m2);
    Ok(Aufbau {
        fcd_mpa,
        beta_j,
        fjd_mpa,
        c_mm,
        c_frei_mm,
        flaechen,
        gurtflaechen,
        naehte,
        aw_mm2,
        iw_u_mm4,
        iw_v_mm4,
        fvw_mpa,
        rand_mm: eb,
        mx_mm,
        n_mm,
        leff1_mm,
        leff2_mm,
        lb_mm,
        lb_stern_mm,
        m1_knmm,
        m2_knmm,
        ft1_kn,
        ft2_kn,
        ft3_kn,
        ft12_kn,
        ft_kn,
        druckstreifen_mm,
        loch_rd_kn,
        stanzen_kn,
        f1_vb_kn,
        f2_vb_kn,
        ft_b_kn,
    })
}

fn block(v: &Fuss, p: &Aufbau, k: &Kontakt, i: usize) -> (f64, f64, f64) {
    // Rechteckige Blockpfade durch je eine oder zwei Reihen. Beide
    // Außenseiten sowie Einzel- und Doppelspalten einschließlich Randpfad.
    let j = 1 - i;
    let fy = v.platte.fy_mpa / v.werte.gamma_m0;
    let fu = v.platte.fu_mpa / v.werte.gamma_m2;
    let mut max = (0., 1., 0.);
    for s in [-1., 1.] {
        for tief in [false, true] {
            let laenge =
                p.rand_mm[i] - 0.5 * v.loch_mm + if tief { v.raster_mm[i] - v.loch_mm } else { 0. };
            for seite in [-1., 0., 1.] {
                let ed = k
                    .anker
                    .iter()
                    .filter(|x| {
                        (tief || x.ort_mm[i] * s > 0.) && (seite == 0. || x.ort_mm[j] * seite > 0.)
                    })
                    .map(|x| (s * x.quer_kn[i]).max(0.))
                    .sum::<f64>();
                let quer = if seite == 0. {
                    v.raster_mm[j] - v.loch_mm
                } else {
                    0.
                };
                let rd = |schnitt: f64, n: f64| {
                    v.t_mm / 1000. * (0.5 * fu * schnitt + n * laenge * fy / 3_f64.sqrt())
                };
                let trag = rd(quer, 2.).min(rd(quer + p.rand_mm[j] - 0.5 * v.loch_mm, 1.));
                if ed / trag >= max.2 {
                    max = (ed, trag, ed / trag)
                }
            }
        }
    }
    max
}
pub(super) fn rechnen(
    v: &Fuss,
    profil: &modell::Querschnitt,
    p: &Aufbau,
    k: &Kontakt,
    w: &Wirkung,
    z: &mut Pruefer,
) -> R<Stahlseite> {
    let [n, vu, vv, mu, mv, mz] = w.oben;
    let mut nahtpunkt_mm = [0.; 2];
    let mut naht_mpa = [0.; 3];
    let mut naht_nummer = 1;
    let mut max = 0.;
    let ju = p.iw_u_mm4;
    let jv = p.iw_v_mm4;
    for (i, l) in p.naehte.iter().enumerate() {
        // Auf jeder Geraden ist der Vektor der Nahtspannungen affin. Seine
        // euklidische Norm hat ein Maximum an einem der beiden Endpunkte.
        for [u, w] in [l.von, l.bis] {
            let tau_u = 1000. * vu / p.aw_mm2 - 1e6 * mz * w / (ju + jv);
            let tau_v = 1000. * vv / p.aw_mm2 + 1e6 * mz * u / (ju + jv);
            let sigma = -1000. * n / p.aw_mm2 + 1e6 * (mu * w / ju - mv * u / jv);
            let x = tau_u.hypot(tau_v).hypot(sigma);
            if x >= max {
                max = x;
                naht_nummer = i + 1;
                nahtpunkt_mm = [u, w];
                naht_mpa = [tau_u, tau_v, sigma]
            }
        }
    }
    z.wert(
        "Nahtgruppe · Resultierende",
        "EN 1993-1-8 4.5.3.3 (4.2)–(4.4)",
        "MPa",
        max,
        p.fvw_mpa,
    );
    z.wert(
        "Kontakt · größte Pressung",
        "EN 1993-1-8 6.2.5 (6.6)",
        "MPa",
        k.max_mpa,
        p.fjd_mpa,
    );
    z.wert(
        "Druck-T-Stummel · wirksame Fläche",
        "EN 1993-1-8 6.2.5 (6.4)–(6.6)",
        "kN",
        k.druck_kn,
        p.fjd_mpa * k.flaeche_mm2 / 1000.,
    );
    if k.druckflaeche_mm2 > TOL {
        z.wert(
            "Druck-T-Stummel · aktive Zone",
            "EN 1993-1-8 6.2.6.10 und Kontaktmodell",
            "kN",
            k.druck_kn,
            p.fjd_mpa * k.druckflaeche_mm2 / 1000.,
        );
    }
    let reihen_kn = std::array::from_fn(|i| k.anker[2 * i].zug_kn + k.anker[2 * i + 1].zug_kn);
    let doppelt: [f64; 2] =
        std::array::from_fn(|i| 2. * k.anker[2 * i].zug_kn.max(k.anker[2 * i + 1].zug_kn));
    for (i, t) in doppelt.iter().enumerate() {
        z.wert(
            format!("Zug-T-Stummel · Reihe {} · 2 × größter Zug", i + 1),
            "EN 1993-1-8 6.2.6.11, Tab. 6.2 und 6.6",
            "kN",
            *t,
            p.ft_kn,
        );
    }
    let tmax = doppelt[0].max(doppelt[1]) / 2.;
    if tmax > TOL && p.lb_mm <= p.lb_stern_mm {
        z.anker_offen("Abstützkräfte nach Tabelle 6.2 möglich. Die T-Stummel-Modi 1–3 sind erfasst. Ankerkräfte und Betonnachweise gelten nur als Grundwerte ohne die zusätzlichen Hebelkräfte. Elastische Platte und Anker einschließlich dieser Kräfte vertieft bemessen.");
    }
    let fy = v.platte.fy_mpa / v.werte.gamma_m0;
    let sigma_druck_mpa = 3. * k.max_mpa * (p.c_frei_mm / v.t_mm).powi(2);
    let sigma_zug_mpa = 6. * tmax * 1000. * p.mx_mm / (p.druckstreifen_mm * v.t_mm.powi(2));
    let tau = 1.5 * tmax * 1000. / (p.druckstreifen_mm * v.t_mm);
    let elastisch = z.wert(
        "Platte · elastische Streifenhülle",
        "EC3 6.2.5 und elastischer Zusatzvergleich",
        "MPa",
        (sigma_druck_mpa + sigma_zug_mpa).hypot(3_f64.sqrt() * tau),
        fy,
    );
    // Einseitig eingespannter Vergleichsstreifen unter der größten Zugkraft.
    let plattenweg_mm =
        4. * tmax * 1000. * p.mx_mm.powi(3) / (ES * p.druckstreifen_mm * v.t_mm.powi(3));
    let verh_weg = if tmax > TOL {
        plattenweg_mm * k.anker_kn_mm / tmax
    } else {
        0.
    };
    if elastisch > 1. || verh_weg > 0.1 {
        z.anker_offen("Starre Platte rechnerisch fraglich. Elastische Streifenhülle oder Prüfhinweis δPlatte/δAnker > 0,10. Die 10 % sind ein Modellhinweis. Vor Nutzung der Ankerlasten die Verteilung mit einer elastischen Platte verifizieren.");
    }
    for (i, anker) in k.anker.iter().enumerate() {
        let nr = i + 1;
        let t = anker.zug_kn;
        let q = ort(anker.quer_kn);
        let quer = z.wert(
            format!("Anker {nr} · Abscheren am Fuß, ohne Reibung"),
            "EN 1993-1-8 (6.2) und (6.3)",
            "kN",
            q,
            p.f1_vb_kn.min(p.f2_vb_kn),
        );
        let zug = z.wert(
            format!("Anker {nr} · Zug an Stahlplatte"),
            "EN 1993-1-8 Tab. 3.4 und 6.2.6.12",
            "kN",
            t,
            p.ft_b_kn,
        );
        if t > TOL && q > TOL {
            z.wert(
                format!("Anker {nr} · Zug und Abscheren EC3"),
                "EN 1993-1-8 Tab. 3.4",
                "–",
                quer + zug / 1.4,
                1.,
            );
        }
        z.wert(
            format!("Anker {nr} · Durchstanzen"),
            "EN 1993-1-8 Tab. 3.4",
            "kN",
            t,
            p.stanzen_kn,
        );
        let loch = (0..2)
            .map(|j| anker.quer_kn[j].abs() / p.loch_rd_kn[j])
            .sum::<f64>();
        z.wert(
            format!("Platte · Lochleibung {nr} in u und v"),
            "EN 1993-1-8 Tab. 3.4, lineare Überlagerung",
            "–",
            loch,
            1.,
        );
    }
    let mut sum_block = 0.;
    let mut sum_netto = 0.;
    for i in 0..2 {
        let dir = ["u", "v"][i];
        let (ed, rd, eta) = block(v, p, k, i);
        z.wert(
            format!("Platte · Blockversagen {dir}"),
            "EN 1993-1-8 3.10.2 (3.10b)",
            "kN",
            ed,
            rd,
        );
        sum_block += eta;
        let b = [v.l_mm, v.b_mm][i];
        let netto = (b - 2. * v.loch_mm) * v.t_mm;
        let rd = netto * fy.min(0.9 * v.platte.fu_mpa / v.werte.gamma_m2) / 1000.;
        let kraft = k.anker.iter().map(|x| x.quer_kn[i].abs()).sum();
        sum_netto += z.wert(
            format!("Platte · Nettostreifen {dir}"),
            "EN 1993-1-1 6.2.3, Beträge",
            "kN",
            kraft,
            rd,
        );
    }
    z.wert(
        "Platte · Blockpfade in zwei Richtungen",
        "Zusatzvergleich · Beträge",
        "–",
        sum_block,
        1.,
    );
    z.wert(
        "Platte · Nettostreifen in zwei Richtungen",
        "Zusatzvergleich · Beträge",
        "–",
        sum_netto,
        1.,
    );
    Ok(Stahlseite {
        paar: komponenten::pruefen(v, profil, p, k, w, z),
        nahtpunkt_mm,
        naht_mpa,
        naht_nummer,
        sigma_druck_mpa,
        sigma_zug_mpa,
        plattenweg_mm,
        verh_weg,
        reihen_kn,
        doppelter_hoechtzug_kn: doppelt,
    })
}
