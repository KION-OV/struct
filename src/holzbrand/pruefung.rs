use super::*;

fn nah(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-7 * (1. + b.abs()), "{a} ≠ {b}")
}

use crate::norm::Aktion;
fn beispiel(at: bool) -> (crate::plan::Plan, System, Eingabe) {
    use crate::system::{Lager, Last};
    let plan = crate::plan::Plan::neu();
    let mut s = crate::entwurf::Stand::neu(&plan).system;
    s.name = "Brandfall H1 · synthetischer Rechenvergleich".into();
    s.revision = "HZF".into();
    s.teilung = 3;
    let t = Körper {
        id: "H1".into(),
        rolle: Rolle::Tragend,
        punkte: Some([[0.; 3], [6., 0., 0.]]),
        versatz: Some([0.; 3]),
        gelenke: Some([false; 2]),
        b: 0.18,
        h: 0.36,
        material: "C24 · Prüfkörper".into(),
        e_gpa: 11.,
        g_gpa: Some(0.69),
        nu: Some(0.25),
        ..Default::default()
    };
    s.teile.push(t.clone());
    s.lager.push(Lager {
        fix: [true, true, true, true, false, false],
        ..Default::default()
    });
    s.lager.push(Lager {
        ort: [6., 0., 0.],
        fix: [false, true, true, false, false, false],
        ..Default::default()
    });
    for (name, q) in [("G", 2.), ("Q", 3.)] {
        s.lasten.push(Last {
            fall: name.into(),
            id: "H1".into(),
            v: [0., 0., -q],
            ..Default::default()
        });
    }
    let test = "Synthetische Prüfannahmen, keine bauaufsichtliche Geltung".to_string();
    s.norm = Some(Ansatz {
        country: if at { "AT" } else { "DE" }.into(),
        region: if at { "Tirol" } else { "Bayern" }.into(),
        generation: 1,
        probe: true,
        geltung: test.clone(),
        basis: if at {
            "ÖNORM EN 1990:2013-03-15 + ÖNORM B 1990-1:2013-01-01"
        } else {
            "DIN EN 1990:2010-12 + DIN EN 1990/NA:2010-12 + A1:2024-05"
        }
        .into(),
        aktionen: BTreeMap::from([
            (
                "G".into(),
                Aktion {
                    art: Art::G,
                    kategorie: "ständig".into(),
                    quelle: test.clone(),
                    gamma: [1., 1.35],
                    ..Default::default()
                },
            ),
            (
                "Q".into(),
                Aktion {
                    art: Art::Q,
                    kategorie: "A".into(),
                    quelle: test.clone(),
                    gamma: [0., 1.5],
                    psi: Some([0.7, 0.5, 0.3]),
                    alpha: 1.,
                    ..Default::default()
                },
            ),
        ]),
        ..Default::default()
    });
    s.lasten.push(Last {
        fall: "ETK".into(),
        thermisch: true,
        brandbeleg: "Statisch bestimmt mit Längsverschiebung am Loslager. Synthetischer Vergleich."
            .into(),
        ..Default::default()
    });
    s.norm.as_mut().unwrap().aktionen.insert(
        "ETK".into(),
        Aktion {
            art: Art::Ad,
            kategorie: "Normbrand".into(),
            quelle: test.clone(),
            unfall: Some(false),
            ..Default::default()
        },
    );
    s.pruefer = "Softwarevergleich".into();
    s.bestaetigt = s.stand(&plan);
    let mut v = Eingabe::neu(&s);
    v.geltung = test.clone();
    v.brand.insert("ETK".into());
    v.q.insert("Q".into(), QArt::Sonstige);
    v.brandbeleg = test.clone();
    v.dauer_min = 30.;
    v.holz = Holz::klasse(false, !at);
    v.holz.klebstoff = "Ungeklebt, keine Keilzinken".into();
    if at {
        v.holz.g05 = 460.;
        v.holz.beleg = test.clone();
        v.at = Some(Parameter {
            gamma_m: 1.04,
            gamma_v: 1.05,
            kfi: 1.22,
            kfi_anschluss: 1.14,
            beta_n: 0.75,
            beta_0: 0.65,
            d0_mm: 7.,
            kmod_fi: 1.,
            beta_c: 0.21,
            km: 0.7,
            kcr: [0.5, 0.5, 1.],
            psi1: Some(false),
            torsion_linear: true,
            beleg: test.clone(),
            kombination: test.clone(),
            verfahren: test.clone(),
        });
    }
    for (i, u) in v.seiten.iter_mut().enumerate() {
        u.art = if i == 3 {
            Beflammung::Abgewandt
        } else if at {
            Beflammung::Geschuetzt
        } else {
            Beflammung::Direkt
        };
        u.begruendung = "Abschirmung der Oberseite über 30 min · Prüfkörper".into();
        if at && i != 3 {
            u.schicht = gips();
        }
    }
    v.stabil.anfang = Haltung {
        knicken_m: [6.; 2],
        gehalten: false,
        kippen_m: 5.4,
    };
    v.stabil.beleg = "Gabellager und mittige Gleichlast am Einfeldträger.".into();
    v.anschlussbeleg = "Synthetische zentrische Bolzenverbindungen an A und B.".into();
    for ende in [anschluss::Ende::A, anschluss::Ende::B] {
        v.anschluesse.push(Anschluss {
            ende,
            methode: anschluss::Methode::Widerstand,
            art: anschluss::Mittel::Bolzen,
            d_mm: 12.,
            anzahl: 8,
            seite_mm: 75.,
            rk_kn: 125.,
            beleg: test.clone(),
            voraussetzungen: true,
            ..Default::default()
        });
    }
    v.grundlage = true;
    v.bestaetigt = v.schluessel(&s.bestaetigt, "H1");
    (plan, s, v)
}
fn gips() -> Schicht {
    Schicht {
        art: abbrand::ArtSchutz::GipsF,
        aussen_mm: 15.,
        tf_min: 45.,
        lf_mm: 55.,
        raster_mm: 100.,
        d_mm: 4.,
        rand_mm: 30.,
        beleg: "Synthetische Gipsplatte Typ F".into(),
        montage: "Synthetischer Montagebeleg".into(),
        ..Default::default()
    }
}

#[test]
fn brandkombination_auflager_und_gips_de_at() {
    for at in [false, true] {
        let (p, s, v) = beispiel(at);
        let m = s.netz(&p).unwrap();
        let l = crate::fem::rechnen(&m, false).unwrap();
        let e = rechnen(&v, &s.teile[0], &s.bestaetigt, &s, &m, &l).unwrap();
        assert!(e.gesperrt.is_empty(), "{:?}", e.gesperrt);
        assert!(e.ueberschritten.is_empty(), "{:?}", e.ueberschritten);
        assert!(e.spitze.is_some());
        let z = e.zeitreihe.last().unwrap();
        let q = &z.profil;
        let d = if at { 8.095 } else { 31. };
        nah(q.wirksam_mm[0], 180. - 2. * d);
        nah(q.wirksam_mm[1], 360. - d);
        nah(q.mitte_mm[0], 0.);
        nah(q.mitte_mm[1], d / 2.);
        nah(q.gas_c, 20. + 345. * 241_f64.log10());
        let sp = z.spitze.as_ref().unwrap();
        nah(sp.station_m, 3.);
        nah(sp.fem[4].abs(), 13.05);
        let fm = 24. * if at { 1.22 / 1.04 } else { 1.25 };
        // Separater Vergleich nach 6.31 und 6.34. Für DE ist die
        // Kippgrenze kleiner als die reine Biegetragfähigkeit.
        let sigma = if at { 80.7488771542 } else { 49.9581348608 };
        let kcrit = if at { 1. } else { 0.978809130749 };
        nah(z.werte.as_ref().unwrap().sigma_crit_mpa.unwrap(), sigma);
        nah(z.werte.as_ref().unwrap().kcrit, kcrit);
        nah(
            sp.eta,
            13.05e6 * 6. / ((180. - 2. * d) * (360. - d).powi(2) * fm * kcrit),
        );
        let kraft = e.anschluesse.iter().map(|a| a.kraft_kn).fold(0., f64::max);
        nah(kraft, 8.7);
        nah(
            e.anschluesse[0].rd_kn.unwrap(),
            125. * (-1.95_f64).exp() * if at { 1.14 / 1.05 } else { 1.15 },
        );
        let liste = Liste::from([("H1".into(), v.clone())]);
        let kopie: Liste = serde_json::from_slice(&serde_json::to_vec(&liste).unwrap()).unwrap();
        assert_eq!(kopie, liste);
        let aus = ausgabe(&kopie, &s, &s.bestaetigt, &m, &l);
        assert_eq!(aus["designApproved"], false);
        assert_eq!(aus["members"][0]["result"]["stand"], v.bestaetigt);
        if let Some(dir) = std::env::var_os("STRUCT_HOLZBRAND_ORDNER") {
            let o = std::path::Path::new(&dir);
            let name = if at {
                "Holzbrand-AT.json"
            } else {
                "Holzbrand-DE.json"
            };
            assert!(o.is_absolute() && o.is_dir() && !o.join(name).exists());
            let mut stand = crate::entwurf::Stand::neu(&p);
            stand.system = s.clone();
            let mut data = serde_json::to_value(stand).unwrap();
            data["holzbrand"] = json!(liste);
            let gespeichert: crate::entwurf::Stand = serde_json::from_value(data).unwrap();
            crate::entwurf::speichern(&o.join(name), &p, &gespeichert).unwrap();
            let neu = crate::entwurf::lesen(&o.join(name), &p).unwrap();
            let bericht = crate::arbeit::erneut(&p, &neu).unwrap();
            assert_eq!(bericht["timberFireDesign"], aus);
        }
    }
}

#[test]
fn abbrand_versagen_und_befestigung() {
    use abbrand::ArtSchutz::{GipsAH, Steinwolle};
    let p = Parameter::de(&Holz::klasse(false, true));
    let mut s = gips();
    let f = Verlauf::schutz(&s, &p, 90.).unwrap();
    nah(f.tch_min, 28.);
    nah(f.k2, 0.73);
    nah(f.ta_min, 45. + (25. - 17. * 0.73 * 0.8) / 1.6);
    nah(f.bei(14., &p).deff_mm, 3.5);
    nah(f.bei(30., &p).dchar_n_mm, 1.168);
    nah(f.bei(f.ta_min, &p).dchar_n_mm, 25.);
    nah(f.bei(f.ta_min + 10., &p).dchar_n_mm, 33.);
    s.lf_mm = 30.;
    assert!(Verlauf::schutz(&s, &p, 90.).is_err());
    s = gips();
    s.art = GipsAH;
    s.aussen_mm = 10.;
    let ah = Verlauf::schutz(&s, &p, 60.).unwrap();
    nah(ah.tch_min, 14.);
    nah(ah.ta_min, 28.);
    nah(ah.bei(30., &p).dchar_n_mm, 24.);
    s.art = Steinwolle;
    s.aussen_mm = 45.;
    s.rho = 36.;
    s.schmelze_c = 1000.;
    s.tf_min = 32.;
    s.lf_mm = 90.;
    let w = Verlauf::schutz(&s, &p, 60.).unwrap();
    nah(w.k2, 0.6);
    nah(w.tch_min, 10.5);
    s.schmelze_c = 980.;
    assert!(Verlauf::schutz(&s, &p, 60.).is_err());
}
#[test]
fn eingabeansicht_und_auswertung_bleiben_am_lauf() {
    use eframe::egui;
    let (p, s, v) = beispiel(false);
    let m = s.netz(&p).unwrap();
    let l = crate::fem::rechnen(&m, false).unwrap();
    for [w, h] in [[1440., 900.], [1280., 720.], [720., 620.]] {
        let ctx = egui::Context::default();
        let mut sicht = Sicht::default();
        let mut liste = Liste::from([("H1".into(), v.clone())]);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(w, h),
            )),
            ..Default::default()
        };
        let result = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    sicht.zeigen(
                        ui,
                        &s,
                        &mut liste,
                        Some("H1"),
                        &s.bestaetigt,
                        Some((&m, &l)),
                    );
                });
            });
        });
        assert!(!result.shapes.is_empty());
        assert_eq!(liste["H1"], v);
    }
}

#[test]
fn spannung_am_verlagerten_schwerpunkt_und_halterung() {
    let (_, s, mut v) = beispiel(false);
    v.stabil.anfang.gehalten = true;
    v.stabil.ausfall_min = Some(27.5);
    v.stabil.danach = Haltung {
        knicken_m: [8., 9.],
        kippen_m: 8.,
        gehalten: false,
    };
    let t = &s.teile[0];
    let (p, u) = v.pruefen(t, &s).unwrap();
    let a = Querschnitt::bei(t, &v, &p, &u, 20.);
    let b = Querschnitt::bei(t, &v, &p, &u, 30.);
    let c = Kapazitaet::aus(&v, &p, &b, &a).unwrap();
    let frueh = Kapazitaet::aus(&v, &p, &a, &a).unwrap();
    assert!(frueh.lagerung.gehalten && !c.lagerung.gehalten);
    assert!(c.kc[1] < c.kc[0] && c.kcrit < 1.);
    let f = [-30., 0., 0., 0., 0., 0.];
    let seg = Segment::aus(0., 6., 0, f, f).unwrap();
    let n = Nachweis::neu(&v, &p, &b, &c, &[seg]);
    let z = &n.vergleiche["Knicken z · 6.24"];
    nah(z.bezogen[4], 0.465);
    nah(
        z.eta,
        30000. / (118. * 329. * 26.25 * c.kc[1]) + 0.7 * 465000. * 6. / (118. * 329. * 329. * 30.),
    );
    let f = [0., 2., 0., 0., 0., 0.];
    let mut g = f;
    g[5] = -12.;
    let n = Nachweis::neu(&v, &p, &b, &c, &[Segment::aus(0., 6., 0, f, g).unwrap()]);
    nah(n.vergleiche["Torsion · 6.1.8"].bezogen[3], 0.031);
    v.verfahren = Verfahren::Eigenschaften;
    let a = Querschnitt::bei(t, &v, &p, &u, 20.);
    let b = Querschnitt::bei(t, &v, &p, &u, 10.);
    let c = Kapazitaet::aus(&v, &p, &b, &a).unwrap();
    let umfang = (148. + 2. * 344.) * 0.001;
    nah(c.kmod_c, 1. - 0.5 * umfang / (0.148 * 0.344 * 125.));
    nah(c.kmod_t_e, 1. - 0.5 * umfang / (0.148 * 0.344 * 330.));
    let n = Nachweis::neu(&v, &p, &b, &c, &[Segment::aus(0., 6., 0, f, g).unwrap()]);
    assert!(!n.sperren.is_empty());
}

#[test]
fn sperren_wind_stand_und_vollstaendiger_abbrand() {
    let (p, s, mut v) = beispiel(false);
    let m = s.netz(&p).unwrap();
    let l = crate::fem::rechnen(&m, false).unwrap();
    let t = &s.teile[0];
    v.q.insert("Q".into(), QArt::Wind);
    assert!(v.pruefen(t, &s).is_err());
    v.q.insert("Q".into(), QArt::Sonstige);
    v.anschluesse.clear();
    v.dauer_min = 120.;
    assert!(rechnen(&v, t, &s.bestaetigt, &s, &m, &l).is_err());
    v.bestaetigt = v.schluessel(&s.bestaetigt, "H1");
    let e = rechnen(&v, t, &s.bestaetigt, &s, &m, &l).unwrap();
    assert!(e.spitze.is_none() && !e.ueberschritten.is_empty());
    nah(e.querschnittsverlust_min.unwrap(), 103.75);
    assert!(e.zeitreihe[103].werte.is_some() && e.zeitreihe[104].werte.is_none());
    assert_eq!(e.zeitreihe.last().unwrap().profil.wirksam_mm[0], 0.);
    let (_, at, mut x) = beispiel(true);
    x.at.as_mut().unwrap().verfahren.clear();
    assert!(x.pruefen(&at.teile[0], &at).is_err());
}

#[test]
fn anschluss_grunddauer_zugaben_schutz_und_einsatzgrenzen() {
    let (_, _, v) = beispiel(false);
    let p = v.parameter().unwrap();
    let mut a = v.anschluesse[0].clone();
    let f = [-8., 0., 0., 0., 0., 0.];
    let seg = [Segment::aus(0., 6., 0, f, f).unwrap()];
    a.methode = anschluss::Methode::Dauer;
    a.art = anschluss::Mittel::Stabduebel;
    a.zusatz_mm = [12.; 4];
    a.pruefen(&p, 30.).unwrap();
    let z = a.werten(&p, 30., "Brand", &seg).unwrap();
    nah(z.zusatz_mm, 12.);
    assert!(z.verletzungen.is_empty() && z.sperren.is_empty());
    a.zusatz_mm[0] = 10.;
    assert!(!a
        .werten(&p, 30., "Brand", &seg)
        .unwrap()
        .verletzungen
        .is_empty());
    assert!(!a.werten(&p, 45., "Brand", &seg).unwrap().sperren.is_empty());
    a.schutz = Some(gips());
    let z = a.werten(&p, 45., "Brand", &seg).unwrap();
    assert!(
        z.sperren.is_empty() && z.verletzungen.is_empty(),
        "{:?}",
        z.verletzungen
    );
    a.schutz = None;
    a.methode = anschluss::Methode::Widerstand;
    assert!(a.pruefen(&p, 30.).is_err());
    a.bolzen = 2;
    a.d_bolzen_mm = 12.;
    a.rk_bolzen_kn = 15.;
    a.pruefen(&p, 30.).unwrap();
    let z = a.werten(&p, 30., "Brand", &seg).unwrap();
    nah(
        z.rd_kn.unwrap(),
        1.15 * (125. * (-1.2_f64).exp() + 15. * (-1.95_f64).exp()),
    );
    assert!(a.werten(&p, 41., "Brand", &seg).unwrap().rd_kn.is_none());
}
