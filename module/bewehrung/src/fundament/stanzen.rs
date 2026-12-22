//! Fundamentspezifische Durchstanzprüfung. Geschlossene Rundschnitte
//! mit geraden Seiten und Viertelkreisen um die Stützenecken.
use super::{kontakt::Sohle, stahl::Planung, *};
#[derive(Clone, Debug, Serialize)]
pub(super) struct Nachweis {
    pub d_mm: f64,
    pub lambda: f64,
    pub rho_xy: P,
    pub rho: f64,
    pub rand_mm: f64,
    pub kritisch: Schnitt,
    pub vrd_max_mpa: Option<f64>,
    pub rand_mpa: f64,
    pub untersuchte: usize,
    pub asw_12_mm2: f64,
    pub reihen: Vec<Buegel>,
    pub aussen_mm: Option<f64>,
    pub uout_mm: Option<f64>,
    pub vrd_aussen_mpa: f64,
    pub mindestmoment_knm_m: Option<f64>,
    pub hinweise: Vec<String>,
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct Schnitt {
    pub a_mm: f64,
    pub u_mm: f64,
    pub flaeche_m2: f64,
    pub boden_kn: f64,
    pub entlastung_kn: f64,
    pub v_red_kn: f64,
    pub w_mm2: P,
    pub momente_knm: P,
    pub beta: f64,
    pub gewichtet_kn: f64,
    pub ved_mpa: f64,
    pub vrd_mpa: f64,
    pub eta: f64,
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct Buegel {
    pub reihe: usize,
    pub a_mm: f64,
    pub sr_mm: f64,
    pub st_mm: f64,
    pub v_kn: f64,
    pub asw_min: f64,
    pub asw_erf: f64,
    pub asw_vorh: f64,
    pub eta: f64,
}
struct Modell<'a> {
    f: &'a Fundament,
    n: &'a National,
    p: &'a Planung,
    s: &'a Sohle,
    beta: f64,
    vrd: f64,
}
fn widerstand(c: f64, b: f64, a: f64) -> f64 {
    // W = ∮ |Abstand zur Achse| ds
    c * c / 2. + c * b + 2. * a * b + PI * a * c + 4. * a * a
}
impl Modell<'_> {
    fn schnitt(&self, a: f64) -> R<Schnitt> {
        let d = self.p.d;
        let [x, y] = self.f.c;
        let u = 2. * (x + y) + 2. * PI * a;
        let fl = (x * y + 2. * a * (x + y) + PI * a * a) / 1e6;
        let [boden, rx, ry] = self.s.ring(
            self.f.mitte.map(|b| b / 1000.),
            self.f.c.map(|b| b / 1000.),
            a / 1000.,
        )?;
        // Negative Beiträge (z.B. Eigengewicht im offenen Kontaktbereich)
        // werden stets vollständig erfasst.
        let entlastung = boden.min(0.) + boden.max(0.) * self.n.entlastung;
        let v = self.s.stuetze_kn - entlastung;
        let w = [widerstand(y, x, a), widerstand(x, y, a)];
        let mom: P = std::array::from_fn(|i| {
            let m = self.s.momente_sohle_knm[i];
            m.abs()
                .max(self.s.momente_kopf_knm[i].abs())
                .max((m + if i == 0 { ry } else { -rx }).abs())
        });
        // Beide Exzentrizitäten ungünstig addieren. Die Hüllkraft wird
        // direkt gebildet, damit Vred nahe null nicht im Nenner steht.
        let mz =
            (self.n.k_stanz[0] * mom[0] / w[0] + self.n.k_stanz[1] * mom[1] / w[1]) * 1000. * u;
        let gewichtet = (v.abs() * self.beta).max(v.abs() + mz);
        let beta = if v.abs() > 1e-10 {
            gewichtet / v.abs()
        } else {
            self.beta
        };
        let ved = gewichtet * 1000. / (u * d);
        let vrd = self.vrd * 2. * d / a;
        Ok(Schnitt {
            a_mm: a,
            u_mm: u,
            flaeche_m2: fl,
            boden_kn: boden,
            entlastung_kn: entlastung,
            v_red_kn: v,
            w_mm2: w,
            momente_knm: mom,
            beta,
            gewichtet_kn: gewichtet,
            ved_mpa: ved,
            vrd_mpa: vrd,
            eta: ved / vrd,
        })
    }
    fn kritisch(&self, max: f64) -> R<(Schnitt, usize)> {
        // Raster über den gesamten geschlossenen Bereich. Alle lokalen
        // Maxima mit goldener Teilung verfeinern, einschließlich Randpunkte.
        let mut raster = Vec::new();
        for j in 0..=96 {
            raster.push(self.schnitt(max * (j as f64 / 96.).max(1e-7))?);
        }
        let mut anzahl = raster.len();
        let mut best = raster
            .iter()
            .max_by(|a, b| a.eta.total_cmp(&b.eta))
            .unwrap()
            .clone();
        for w in raster.windows(3) {
            if w[1].eta < w[0].eta
                || w[1].eta < w[2].eta
                || w[0].eta == w[2].eta && w[1].eta == w[2].eta
            {
                continue;
            }
            let (mut l, mut r) = (w[0].a_mm, w[2].a_mm);
            let k = (5.0_f64.sqrt() - 1.) / 2.;
            let mut a = self.schnitt(r - k * (r - l))?;
            let mut b = self.schnitt(l + k * (r - l))?;
            anzahl += 2;
            for _ in 0..60 {
                if r - l <= 1e-6 {
                    break;
                }
                if a.eta < b.eta {
                    l = a.a_mm;
                    a = b;
                    b = self.schnitt(l + k * (r - l))?;
                } else {
                    r = b.a_mm;
                    b = a;
                    a = self.schnitt(r - k * (r - l))?;
                }
                anzahl += 1;
            }
            for n in [a, b] {
                if n.eta > best.eta {
                    best = n
                }
            }
        }
        Ok((best, anzahl))
    }
}
pub(super) fn rechnen(
    f: &Fundament,
    n: &National,
    s: &Sohle,
    last: &Last,
    e: &mut Ergebnis,
) -> R<Nachweis> {
    let p = &e.bewehrung;
    let d = p.d;
    let [x, y] = f.c;
    let u0 = 2. * (x + y);
    let rand = (0..4).map(|i| f.arm(i)).fold(f64::INFINITY, f64::min);
    let lambda = rand / d;
    let beta = n.beta_min.max(last.beta.unwrap_or(1.));
    if x.max(y) > 2. * x.min(y) || u0 > 12. * d {
        anmerkung(&mut e.offen,"Große oder längliche Stütze · Teilrundschnitte und Eckkonzentrationen gesondert untersuchen.");
    }
    if lambda < 1. {
        anmerkung(&mut e.offen,"Stütze näher als d zum Rand · Randbewehrung, offene Rundschnitte und Stabwerkmodell nachweisen.");
    }
    let rho_xy: P = std::array::from_fn(|i| {
        let j = i ^ 1;
        p.lagen[i].band(f.mitte[j], f.c[j] + 6. * d, f.b[j]) / (1000. * p.lagen[i].d)
    });
    let rho = (rho_xy[0] * rho_xy[1]).sqrt().min(n.rho_max);
    let k = (1. + (200. / d).sqrt()).min(2.);
    let v_min = n.v_min(d, f.fck);
    let vrd = (n.c_stanz * k * (100. * rho * f.fck).cbrt()).max(v_min);
    let modell = Modell {
        f,
        n,
        p,
        s,
        beta,
        vrd,
    };
    let max = (2. * d).min(rand);
    let (kritisch, anzahl) = modell.kritisch(max)?;
    let rand_schnitt = modell.schnitt((1e-6_f64).min(max))?;
    let rand_mpa = rand_schnitt.ved_mpa;
    let mut hinweise=vec![
        format!("Geschlossene Rundschnitte bis {} mm, {} ausgewertete Radien. Maximaler Quotient vEd/vRd,c maßgebend.",z(max),anzahl),
        "Clipping der Druckfläche, Abzug der Nettobodenreaktion und Betragsaddition beider Momentenanteile um die Stützenmitte.".into(),
    ];
    if kritisch.a_mm >= 0.99999 * rand && rand < 2. * d {
        anmerkung(&mut e.offen,format!("{} · Kritischer Rundschnitt erreicht den freien Rand. Teilrundschnitte separat nachweisen.",last.name));
    }
    if kritisch.v_red_kn <= 0. {
        anmerkung(
            &mut e.offen,
            format!(
                "{} · Vorzeichenwechsel am maßgebenden Rundschnitt. Gegenrichtung untersuchen.",
                last.name
            ),
        );
    }
    let [_, gx, gy] = s.ebene_kpa;
    let q0 = s.ebene_kpa[0] + (gx * f.mitte[0] + gy * f.mitte[1]) / 1000.;
    let dq = (gx.abs() * x / 2. + gy.abs() * y / 2. + gx.hypot(gy) * kritisch.a_mm) / 1000.;
    if q0 < dq - 1e-7 {
        anmerkung(&mut e.offen,format!("{} · Klaffende Fuge im kritischen Rundschnitt. Sektorweises Lastmodell und örtliche Spitzen prüfen.",last.name));
    }
    let vmax = (n.vmax > 0.).then_some(vrd * n.vmax * 2. * d / kritisch.a_mm);
    if vmax.is_some_and(|x| kritisch.ved_mpa > x + 1e-9) {
        e.fehler.push(format!(
            "{} · Druckstrebengrenze im kritischen Rundschnitt überschritten. Querschnitt ändern.",
            last.name
        ));
    }
    if n.vmax_rand > 0. && rand_mpa > n.vmax_rand {
        e.fehler.push(format!(
            "{} · Durchstanzgrenze am Stützenrand überschritten.",
            last.name
        ))
    }
    let bedarf = kritisch.eta > 1. + 1e-8;
    let asw_12 = if bedarf && n.fyd_eff > 0. {
        kritisch.gewichtet_kn * 1000. / n.fyd_eff
    } else {
        0.
    };
    let mut reihen = vec![];
    let mut aussen = None;
    let mut uout = None;
    let vrd_aussen = (n.c_schub * k * (100. * rho * f.fck).cbrt()).max(v_min);

    if bedarf || !p.ringe.is_empty() {
        hinweise.push("Steilere Druckstreben · Die ersten beiden Bügelreihen tragen gemeinsam die gesamte erhöhte Restkraft ohne Betonanteil. Außenumfang konservativ mit voller Stützenkraft.".into());
        if p.ringe.len() < 2 {
            e.fehler.push(format!(
                "{} · Mindestens zwei Durchstanzreihen erforderlich. Vorhanden {}.",
                last.name,
                p.ringe.len()
            ))
        }
        if n.fyd_eff <= 0. || !n.zwei_reihen {
            anmerkung(
                &mut e.offen,
                "Nationale Regeln und Stahlspannung für Durchstanzreihen belegen.",
            );
        }
        let mut letztes = 0.;
        let mut vorige = None;
        let mut anfang = 0.;
        for (i, q) in p.ringe.iter().enumerate() {
            let nr = i + 1;
            let a = q.a_mm;
            let sr = a - letztes;
            if i == 0 {
                anfang = q.asw_mm2
            }
            if i == 0 && !nah(a, n.erste * d)
                || i == 1 && !nah(a, n.zweite * d)
                || i > 1 && sr > n.weitere * d + 1e-6
            {
                anmerkung(
                    &mut e.fehler,
                    format!(
                        "Durchstanzreihe {nr} · Radialabstand widerspricht dem Fundamentmodell."
                    ),
                );
            }
            if i == 1 && !nah(q.asw_mm2, anfang) {
                anmerkung(
                    &mut e.fehler,
                    "Die ersten beiden Reihen müssen gleiche Bewehrungsflächen besitzen.",
                );
            }
            if a >= rand {
                anmerkung(&mut e.fehler,format!("Durchstanzreihe {nr} liegt außerhalb des geschlossenen Rundschnittbereichs."));
            }
            let nachbar = p.ringe.get(i + 1).map_or(sr, |m| m.a_mm - a);
            let sr_min = sr.max(nachbar);
            let st = q.st_mm;
            let schenkel = n.asw_min * f.fck.sqrt() / f.fyk * sr_min * st;
            let min = schenkel * q.schenkel.len() as f64;
            let kraft = if i < 2 {
                kritisch.gewichtet_kn
            } else {
                modell.schnitt(a.min(rand))?.gewichtet_kn
            };
            let asw = if i < 2 {
                0.5 * asw_12
            } else {
                n.anteil_weitere * 1000. * kraft / n.fyd_eff
            };
            let soll = asw.max(min);
            let eta = soll / q.asw_mm2;
            if eta > 1. + 1e-8 {
                e.fehler.push(format!(
                    "{} · Reihe {nr} benötigt {} mm². Vorhanden {} mm².",
                    last.name,
                    z(soll),
                    z(q.asw_mm2)
                ))
            }
            reihen.push(Buegel {
                reihe: nr,
                a_mm: a,
                sr_mm: sr_min,
                st_mm: st,
                v_kn: kraft,
                asw_min: min,
                asw_erf: soll,
                asw_vorh: q.asw_mm2,
                eta,
            });
            vorige = Some(a);
            letztes = a;
        }
        let u =
            (kritisch.gewichtet_kn.max(kritisch.beta * s.stuetze_kn)) * 1000. / (vrd_aussen * d);
        let r = ((u - u0) / (2. * PI)).max(0.);
        aussen = Some(r);
        uout = Some(u);
        if r > rand + 1e-7 {
            anmerkung(&mut e.offen,format!("{} · Rechnerischer Außenumfang trifft den freien Rand. Gesonderten Randnachweis führen.",last.name))
        }
        if vorige.is_some_and(|letzte| letzte + n.out * d + 1e-7 < r) {
            e.fehler.push(format!(
                "{} · Letzte Bügelreihe liegt mehr als {}d vor dem Außenumfang.",
                last.name,
                z(n.out)
            ))
        }
    }
    let mindestmoment = if f.de() {
        let m = 0.125 * s.stuetze_kn;
        // Zusatzvergleich für den Bereich der Lasteinleitung, konservativ
        // mit unverminderter Stützenkraft und durchgehendem Bewehrungsnetz.
        let fyd = f.fyk / n.gamma_s;
        let fcd = n.acc * f.fck / n.gamma_c;
        for i in 0..2 {
            let l = &p.lagen[i];
            let t = l.as_mm2_m * fyd;
            let a = (t / (1000. * fcd)).min(n.xi * 0.8 * l.d);
            let mrd = 1000. * fcd * a * (l.d - a / 2.) / 1e6;
            if mrd < m {
                anmerkung(&mut e.offen,format!("{} · {} · Zusatzvergleich mit dem Mindestmoment der Innenstütze nicht erfüllt. Anwendungsbereich und konzentrierte Biegung prüfen.",last.name,LAGEN[i]))
            }
        }
        Some(m)
    } else {
        None
    };
    Ok(Nachweis {
        d_mm: d,
        lambda,
        rho_xy,
        rho,
        rand_mm: rand,
        kritisch,
        vrd_max_mpa: vmax,
        rand_mpa,
        untersuchte: anzahl,
        asw_12_mm2: asw_12,
        reihen,
        aussen_mm: aussen,
        uout_mm: uout,
        vrd_aussen_mpa: vrd_aussen,
        mindestmoment_knm_m: mindestmoment,
        hinweise,
    })
}
