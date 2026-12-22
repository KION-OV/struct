use super::*;
#[derive(Default, Debug, Serialize)]
pub(super) struct Regeln {
    pub norm: String,
    pub mu: f64,
    pub nu: f64,
    pub fcd: f64,
    pub fyd: f64,
    pub fbd_h: f64,
    pub fbd_v: f64,
    pub alpha5: f64,
    pub alpha6: Option<f64>,
    pub rolle_l: f64,
    pub rolle_u: f64,
    pub anteil_feld: f64,
    pub teilspannung: f64,
    pub reichweite: f64,
    pub teilung_mm: f64,
    pub z_mm: Punkt,
    pub d_mm: Punkt,
    pub licht: f64,
    pub betonspannung: f64,
    pub flaeche_feld_mm2_m: f64,
}
impl Regeln {
    pub fn neu(s: &Teil<'_>, w: &Teil<'_>, v: &Eingabe) -> R<Self> {
        gilt(
            [
                &v.beleg,
                &v.geometrie,
                &v.betonage,
                &v.montage,
                &v.kraftquelle,
            ]
            .into_iter()
            .all(|q| belegt(q)),
            "Anwendung, Geometrie, Betonage, Montage und Lastquelle angeben.",
        )?;
        gilt(
            wert(v.deckung_mm, 10., 120.)
                && wert(v.lieferung_mm, 250., 1e5)
                && wert(v.spannweite_mm, 5. * s.f.dicke_mm, 5e4)
                && matches!(v.arbeitsfuge.as_str(), "rau" | "glatt"),
            "Deckung, Lieferlänge, Spannweite ≥ 5 h und Arbeitsfuge prüfen.",
        )?;
        let [fc, fy, gc, gs, ac] = s.f.eingabe.material();
        let [fw, fyw, gcw, gsw, acw] = w.f.eingabe.material();
        gilt(
            (fy - fyw).abs() < EPS
                && s.f.stahl == w.f.stahl
                && (s.f.dichte - w.f.dichte).abs() < EPS
                && wert(fy, 400., 600.)
                && [fc, fw].iter().all(|x| wert(*x, 16., 50.))
                && [gc, gcw, gs, gsw].iter().all(|x| wert(*x, 1., 2.5)),
            "Normalbeton C16/20 bis C50/60, übereinstimmende Stahlsorte und Dichte prüfen.",
        )?;
        for (f, c) in [(s, fc), (w, fw)] {
            let herkunft = f.f.herkunft.as_ref().unwrap();
            let stoff = herkunft.stoff.replace(' ', "").to_ascii_uppercase();
            gilt(
                stoff.starts_with(&format!("C{c:.0}/")),
                format!(
                    "{} · Festigkeitsklasse der Verlegung stimmt nicht mit {} aus STRUCT überein.",
                    f.f.id, herkunft.stoff
                ),
            )?;
        }
        let fcd = (fc * ac / gc).min(fw * acw / gcw);
        let mut r = Self {
            fcd,
            fyd: fy / gs.max(gsw),
            betonspannung: 0.6 * fcd,
            ..Default::default()
        };
        let mut phi: Vec<f64> = s.lagen.iter().chain(&w.lagen).map(|p| p[0]).collect();
        phi.extend([v.winkel.d, v.steck.d, v.rand.d]);
        gilt(
            phi.iter().all(|q| wert(*q, 6., 19.)),
            "Begrenzt auf ungeschweißte Einzelstäbe Ø 6 bis unter 20 mm.",
        )?;
        for d in phi {
            r.licht = r
                .licht
                .max(s.f.eingabe.min_licht_fuer_mm(d))
                .max(w.f.eingabe.min_licht_fuer_mm(d));
        }
        if v.land == "DE" {
            gilt(
                v.norm == DE && v.national.is_none(),
                "Deutsche Ausgabe prüfen.",
            )?;
            r.norm = DE.into();
            let zug = |fc: f64| match fc {
                16. => 1.3,
                20. => 1.5,
                25. => 1.8,
                30. => 2.,
                35. => 2.2,
                40. => 2.5,
                45. => 2.7,
                50. => 2.9,
                _ => 0.,
            };
            r.fbd_h = 2.25 * 0.7 * zug(fc) / gc;
            r.fbd_v = 2.25 * zug(fw) / gcw;
            (r.mu, r.nu) = if v.arbeitsfuge == "rau" {
                (0.7, 0.5)
            } else {
                (0.6, 0.20)
            };
            r.alpha5 = if v.querzug { 1.5 } else { 1. };
            r.rolle_l = 20.;
            r.rolle_u = 4.;
            r.anteil_feld = 0.5;
            r.teilspannung = 0.25;
            r.reichweite = 0.2;
            r.teilung_mm = s.f.dicke_mm.clamp(150., 250.);
        } else {
            let n = v
                .national
                .as_ref()
                .ok_or("Österreichische Projektwerte angeben.")?;
            gilt(
                v.norm == AT
                    && n.beleg.contains(AT)
                    && !n.beleg.contains("DIN EN")
                    && belegt(&n.beleg)
                    && wert(n.mu, 0.1, 1.)
                    && wert(n.nu, 0.05, 1.)
                    && wert(n.alpha5, 1., 2.5)
                    && wert(n.alpha6, 1., 3.)
                    && wert(n.d_winkel, 2., 40.)
                    && wert(n.d_u, 2., 40.)
                    && wert(n.anteil_feld, 0.1, 1.)
                    && wert(n.teilspannung, 0.1, 1.)
                    && wert(n.reichweite, 0.1, 1.)
                    && wert(n.teilung_mm, 30., 500.),
                "ÖNORM B · Lokale Festlegungen mit Ausgabe und Abschnitt prüfen.",
            )?;
            r.norm = n.beleg.clone();
            r.mu = n.mu;
            r.nu = n.nu;
            r.fbd_h = n.fbd_h;
            r.fbd_v = n.fbd_v;
            r.alpha5 = n.alpha5;
            r.alpha6 = Some(n.alpha6);
            r.rolle_l = n.d_winkel;
            r.rolle_u = n.d_u;
            r.anteil_feld = n.anteil_feld;
            r.teilspannung = n.teilspannung;
            r.reichweite = n.reichweite;
            r.teilung_mm = n.teilung_mm;
        }
        gilt(
            [r.fbd_h, r.fbd_v].iter().all(|x| wert(*x, 0.1, 8.)) && wert(fcd, 5., 50.),
            "Verbundspannung und Bemessungsdruckfestigkeit prüfen.",
        )?;
        Ok(r)
    }
    pub fn a6(&self, d: f64) -> f64 {
        self.alpha6.unwrap_or(if d < 16. { 1.4 } else { 2. })
    }
    pub fn anker(&self, d: f64, zug: f64, fbd: f64) -> f64 {
        let grund = d * 1000. * zug / as_mm2(d) / (4. * fbd);
        (self.alpha5 * grund)
            .max(0.3 * d * self.fyd / (4. * fbd))
            .max(10. * d)
            .max(100.)
    }
    pub fn l0(&self, d: f64, sigma: f64, fbd: f64, a6: f64) -> f64 {
        (self.alpha5 * a6 * d * sigma / (4. * fbd))
            .max(0.3 * a6 * d * self.fyd / (4. * fbd))
            .max(15. * d)
            .max(200.)
    }
    pub fn rolle(&self, d: f64, f: f64, ab: f64, ist_l: bool) -> f64 {
        ((1. / ab + 0.5 / d) * f * 1e3 / self.fcd)
            .max(d * if ist_l { self.rolle_l } else { self.rolle_u })
    }
}
#[derive(Default, Clone, Debug, Serialize)]
pub(super) struct Lastfall {
    pub fall: String,
    pub quelle: String,
    pub element: Option<usize>,
    pub werte: [f64; 8],
    pub n: f64,
    pub m: f64,
    pub q: f64,
    pub t: f64,
    pub verschiebung_mm: f64,
    pub moment_fuge: f64,
    pub grenze_mit_achsen: Option<Punkt>,
    pub grenze_mit_deckung: Option<Punkt>,
    pub kontakt_ausreichend: Option<bool>,
    pub bereich: String,
    pub druck: Punkt,
    pub druck_mpa: f64,
    pub zug: Punkt,
    pub schub_mpa: f64,
    pub schub_grenze_mpa: f64,
    pub schub_widerstand_mpa: f64,
    pub schub_zusatz: Punkt,
    pub zug_gesamt: Punkt,
    pub as_mm2_m: Punkt,
    pub gleichgewicht: f64,
    pub erfuellt: bool,
}
pub(super) fn druckzug(n: f64, m: f64, b: &Achsen, y: Punkt, r: &Regeln) -> R<(Punkt, Punkt, f64)> {
    // Zwei getrennte Druckfelder und zwei Zugbänder. Kein Ansatz von
    // Betonzug oder von Druck in der nicht abgestützten Anschlussbewehrung.
    let a = b.breite() / 3.;
    let hebel = [b.von_y + a / 2., b.bis_y - a / 2., y[0], y[1]];
    let mut best = None;
    for i in 0..4 {
        for j in i + 1..4 {
            let l = hebel[j] - hebel[i];
            if l.abs() < EPS {
                continue;
            }
            let mut k = [0.; 4];
            k[j] = (m * 1000. - n * hebel[i]) / l;
            k[i] = n - k[j];
            if k[0] > EPS || k[1] > EPS || k[2] < -EPS || k[3] < -EPS {
                continue;
            }
            let druck = [(-k[0]).max(0.), (-k[1]).max(0.)];
            let zug = [k[2].max(0.), k[3].max(0.)];
            let rest = (k.iter().sum::<f64>() - n).abs()
                + ((0..4).map(|i| k[i] * hebel[i]).sum::<f64>() * 1e-3 - m).abs();
            let s = (druck[0].max(druck[1]) / a - r.betonspannung).max(0.) * 1e7
                + zug[0].max(zug[1])
                + 0.1 * (zug[0] + zug[1]);
            if best.is_none_or(|(q, _, _, _)| s < q) {
                best = Some((s, druck, zug, rest));
            }
        }
    }
    best.map(|(_, d, z, l)| (d, z, l)).ok_or_else(|| {
        "Kein Gleichgewicht mit belegter Fugenbreite und den angegebenen Anschlussachsen.".into()
    })
}
/// Optimistische äußere Schranke. Ohne Stahlbegrenzung liegt das Zugband
/// am ungünstigsten Hebelende, das begrenzte Druckfeld am Gegenrand.
/// Die Grenze folgt direkt aus dem Moment der Rechteckspannung um das Zugband.
pub(super) fn momentgrenze(n: f64, b: &Achsen, y: Punkt, sigma: f64) -> Option<Punkt> {
    if -n > b.breite() * sigma + EPS {
        return None;
    }
    let m = |ys: f64, arm: f64, zeichen: f64| {
        let x = arm.max(-n / sigma).clamp(0., b.breite());
        (n * ys + zeichen * sigma * x * (arm - x / 2.)) / 1000.
    };
    Some([m(y[0], b.bis_y - y[0], -1.), m(y[1], y[1] - b.von_y, 1.)])
}
fn wand(e: &mut Ergebnis, v: &Eingabe, q: Lastfall, m: f64) -> R<()> {
    let b = &e.basis;
    let r = &e.regeln;
    let (druck, zug, rest) = druckzug(q.n, m, b, v.winkel.einstand, r)?;
    let schub = q.q.hypot(q.t);
    let schub_mpa = schub / b.breite();
    let grenze = 0.5 * r.nu * r.fcd;
    let druck_mpa = 3. * druck[0].max(druck[1]) / b.breite();
    // Kein Haftverbund, kein günstiger Anpressdruck, 90° zur Fuge.
    // Fugenreibung nur mit der nach Zugbeanspruchung verbleibenden Kraft.
    let teil = schub / (2. * r.mu);
    let kraft = zug.map(|t| t + teil);
    let a = kraft.map(|f| f * 1e3 / r.fyd);
    let deck = v.deckung_mm + v.winkel.d * 0.5;
    let grenze_mit_achsen = momentgrenze(q.n, b, v.winkel.einstand, r.betonspannung);
    let grenze_mit_deckung =
        momentgrenze(q.n, b, [b.von_y + deck, b.bis_y - deck], r.betonspannung);
    let kontakt = grenze_mit_deckung.is_some_and(|[l, h]| wert(m, l - EPS, h + EPS));
    let ok =
        rest < EPS && druck_mpa <= r.betonspannung + EPS && schub_mpa <= grenze + EPS && kontakt;
    let fall = Lastfall {
        bereich: "Wand".into(),
        druck,
        zug,
        druck_mpa,
        schub_mpa,
        schub_grenze_mpa: grenze,
        schub_zusatz: [teil; 2],
        zug_gesamt: kraft,
        as_mm2_m: a,
        gleichgewicht: rest,
        erfuellt: ok,
        moment_fuge: m,
        grenze_mit_achsen,
        grenze_mit_deckung,
        kontakt_ausreichend: Some(kontakt),
        ..q
    };
    if !kontakt {
        let bereich = grenze_mit_deckung.map_or_else(
            || "Druckkraft bereits größer als der Widerstand der vollen Kontaktfläche".to_owned(),
            |[l, h]| format!("äußere Momentengrenzen {} bis {} kNm/m", z(l), z(h)),
        );
        e.fehlt(false,format!("{} · {} · Kontaktgrenze im angesetzten Druckmodell. M {} kNm/m, {bereich}. Breite oder Lastabtrag ändern. Ein engeres Raster allein reicht hier nicht.",fall.fall,fall.quelle,z(m)));
    }
    e.fehlt(
        ok,
        format!(
            "{} · {} · Druckfeld {} MPa, Fugenschub {} MPa oder Gleichgewicht unzulässig.",
            fall.fall,
            fall.quelle,
            z(druck_mpa),
            z(schub_mpa)
        ),
    );
    for i in 0..2 {
        e.as_erforderlich[i] = e.as_erforderlich[i].max(a[i]);
    }
    e.faelle.push(fall);
    Ok(())
}
fn platte(e: &mut Ergebnis, q: Lastfall, mxy: f64, nxy: f64, feld: f64) {
    let r = &e.regeln;
    let mut kraft = [0.; 2];
    let mut a = [0.; 2];
    for i in 0..2 {
        let m = (if i == 0 { q.m } else { -q.m }).max(0.) + mxy.abs();
        let m = if i == 1 {
            m.max(r.teilspannung * feld)
        } else {
            m
        };
        let z = r.z_mm[i];
        let f = q.q.abs() * r.d_mm[i] / z + q.n.max(0.) + nxy.abs();
        kraft[i] = (f.max(0.5 * q.q.abs()) + m * 1000. / z).max(0.);
        a[i] = (kraft[i] * 1000. / r.fyd).max(if i == 0 {
            r.anteil_feld * r.flaeche_feld_mm2_m
        } else {
            0.
        });
        e.as_erforderlich[2 + i] = e.as_erforderlich[2 + i].max(a[i]);
    }
    e.faelle.push(Lastfall {
        bereich: "Platte".into(),
        zug_gesamt: kraft,
        as_mm2_m: a,
        erfuellt: true,
        ..q
    });
}
fn beruehrt(t: &Teil<'_>, b: &Achsen, v: &Eingabe, wand: bool) -> BTreeMap<usize, ()> {
    let mut ids = BTreeMap::new();
    let g = if wand {
        [v.von_mm, v.bis_mm, -b.platte_mm / 2. - EPS, 0.]
    } else {
        [v.von_mm, v.bis_mm, b.rand - EPS, b.bis_y]
    };
    for el in t.f.netz.iter() {
        let p = el.punkte.map(|x| {
            let p = b.lokal(t.f.global(t.f.lokal(x), 0.));
            [p[0], p[if wand { 2 } else { 1 }], 0.]
        });
        if (0..3).any(|i| schneidet(p[i], p[(i + 1) % 3], g)) {
            ids.insert(el.id, ());
        }
    }
    ids
}
pub(super) fn bemessen(s: &Teil<'_>, w: &Teil<'_>, v: &Eingabe, e: &mut Ergebnis) -> R<()> {
    let b = &e.basis;
    let j = b.j;
    let mut faelle = BTreeSet::new();
    let wand_ids = beruehrt(w, b, v, true);
    let platte_ids = beruehrt(s, b, v, false);
    gilt(
        !wand_ids.is_empty() && !platte_ids.is_empty(),
        "Kein angeschlossenes FEM-Dreieck an beiden Bauteilen.",
    )?;
    // Effektive Höhe aus tatsächlicher Lage, konservativer Hebelarm
    // höchstens der Abstand der verlegten gegenüberliegenden Lagen.
    let d = [
        s.f.dicke_mm - s.lagen[j][2],
        s.f.dicke_mm - s.lagen[j + 2][2],
    ];
    let z0 = s.f.dicke_mm - s.lagen[j][2] - s.lagen[j + 2][2];
    gilt(z0 > 0., "Kein Hebelarm zwischen den Lagen.")?;
    e.regeln.d_mm = d;
    e.regeln.z_mm = d.map(|x| z0.min(x * 0.85));
    let feld = s
        .werte
        .iter()
        .filter(|x| x.art == "ULS_STR")
        .map(|x| x.werte[3 + j].max(0.) + x.werte[5].abs())
        .fold(0., f64::max);
    e.regeln.flaeche_feld_mm2_m =
        s.e.nachweis
            .je_element
            .values()
            .map(|x| x[j])
            .fold(0., f64::max);
    let mut vorgaben = BTreeMap::new();
    for q in &v.schnitte {
        gilt(
            [
                q.n_kn_m, q.m_knm_m, q.t_kn_m, q.q_kn_m, q.platte_n, q.platte_m, q.platte_q,
            ]
            .into_iter()
            .all(|x| x.abs() < 1e6)
                && belegt(&q.beleg)
                && vorgaben.insert(q.fall.clone(), q).is_none(),
            "Ungültige Schnittvorgabe, Beleg fehlt oder Kombination doppelt.",
        )?;
    }
    for last in w
        .werte
        .iter()
        .filter(|l| l.art == "ULS_STR" && wand_ids.contains_key(&l.element))
    {
        faelle.insert(last.fall.clone());
        let a = last.werte;
        let m = -a[4] * e.basis.seite as f64;
        let delta = a[5].abs() + a[7].abs() * e.basis.platte_mm * 0.0005;
        let q = Lastfall {
            fall: last.fall.clone(),
            quelle: format!("Wand E{}", last.element),
            element: Some(last.element),
            werte: a,
            n: a[1],
            m,
            q: a[7],
            t: a[2],
            verschiebung_mm: e.basis.platte_mm / 2.,
            ..Default::default()
        };
        wand(e, v, q.clone(), m - delta)?;
        if delta > EPS {
            wand(e, v, q, m + delta)?;
        }
    }
    let mut pfaelle = BTreeSet::new();
    for last in s
        .werte
        .iter()
        .filter(|l| l.art == "ULS_STR" && platte_ids.contains_key(&l.element))
    {
        pfaelle.insert(last.fall.clone());
        let a = last.werte;
        platte(
            e,
            Lastfall {
                fall: last.fall.clone(),
                quelle: format!("Platte E{}", last.element),
                element: Some(last.element),
                werte: a,
                n: a[j],
                m: a[j + 3],
                q: a[j + 6],
                t: a[2],
                ..Default::default()
            },
            a[5],
            a[2],
            feld,
        );
    }
    gilt(
        !faelle.is_empty() && faelle == pfaelle && vorgaben.keys().all(|x| faelle.contains(x)),
        "STR-Fälle in Wand, Platte und Anschlussschnitten stimmen nicht überein.",
    )?;
    for (fall, p) in &vorgaben {
        let q = Lastfall {
            fall: fall.clone(),
            quelle: format!("Projektvorgabe an der Fuge · {}", p.beleg),
            ..Default::default()
        };
        wand(
            e,
            v,
            Lastfall {
                n: p.n_kn_m,
                m: p.m_knm_m,
                q: p.q_kn_m,
                t: p.t_kn_m,
                ..q.clone()
            },
            p.m_knm_m,
        )?;
        platte(
            e,
            Lastfall {
                n: p.platte_n,
                m: p.platte_m,
                q: p.platte_q,
                ..q
            },
            0.,
            0.,
            feld.max(p.platte_m),
        );
    }
    if vorgaben.len() < faelle.len() {
        e.offen("Nicht für alle Kombinationen liegen belegte Schnittgrößen direkt an der Fuge vor. Abschließenden Anschlussbedarf und Gleichgewicht einschließlich Exzentrizitäten nachreichen.");
    }
    Ok(())
}
