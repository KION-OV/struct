use super::*;

#[test]
fn modelllagen_binden_quellenstand_und_ersetzen_nur_die_versatzeingabe() {
    let seiten = [seite()];
    let k = de(&seiten);
    let v = pruefeingabe(&k);
    assert!(v.lage("Unten", &[0., 8.]).is_err());
    assert!(v.lage("Oben", &[0., 8.]).is_err());
    for r in [
        vec![],
        vec![0.],
        vec![0., -1.],
        vec![1., 8.],
        vec![0., f64::INFINITY],
        vec![0., f64::NAN],
    ] {
        assert!(v.mit_lagen("Unten", &r).is_err());
        assert!(v.lage("Unten", &r).is_err());
    }
    let neu = v.mit_lagen("Unten", &[0., 8.]).unwrap();
    assert_eq!(neu.bestaetigung, "");
    assert!(neu.lage("Unten", &[0., 8.0000001]).is_ok());
    assert!(neu.lage("Unten", &[0., 8.00001]).is_err());
    assert_eq!(rechnen(&neu, &k).unwrap().offen.len(), 1);
    assert!(bericht(&rechnen(&neu, &k).unwrap()).contains("Vorläufige Werte"));
    let mut v = pruefeingabe_mit_lagen(&k, &[vec![0., 8.]]);
    sauber(&rechnen(&v, &k).unwrap());
    assert_eq!(v, v.mit_lagen("Unten", &[0., 8.]).unwrap());
    detail(&mut v).staebe[1].buendel = vec![16.0];
    assert!(lauf(&mut v, &k).offen.iter().any(|m| m.contains("Bündel")));
}

#[test]
fn ooe_2025_bezieht_sich_auf_sorte_und_nutzungsdauer() {
    let seiten = [Seite {
        ist_mm: 50.0,
        achsabstand_mm: None,
        ..seite()
    }];
    let k = Kontext {
        region: "Oberösterreich",
        ..kontext("AT", &seiten)
    };
    let mut v = pruefeingabe(&k);
    v.at_sorte = "B5".into();
    detail(&mut v).ooe = Ooe::Vertikal;
    let e = lauf(&mut v, &k);
    sauber(&e);
    assert_eq!(e.seiten["Unten"].cv_mm, 50.0);
    assert!(bericht(&e).contains("15.04.2025"));
    detail(&mut v).ooe = Ooe::Horizontal;
    let e = lauf(&mut v, &k);
    assert_eq!(e.seiten["Unten"].cv_mm, 45.0);
    assert!(e.fehler.iter().any(|m| m.contains("B7")));
    v.at_sorte = "B7".into();
    sauber(&lauf(&mut v, &k));
    v.jahre = 100;
    assert!(!lauf(&mut v, &k).offen.is_empty());
    detail(&mut v).tirol = Tirol::Mehrlagig;
    assert!(rechnen(&v, &k).is_err());
}
#[test]
fn lc_und_spannstahl_werden_getrennt_behandelt() {
    let seiten = [Seite {
        ist_mm: 100.0,
        staebe_mm: vec![8.0, 16.0],
        achsabstand_mm: None,
        ..seite()
    }];
    let k = de(&seiten);
    let mut v = pruefeingabe(&k);
    v.dg_mm = 32.0;
    v.leicht = true;
    detail(&mut v).x.get_mut("XC2").unwrap().fck = Some(20.0);
    let e = lauf(&mut v, &k);
    sauber(&e);
    assert_eq!(e.seiten["Unten"].c_nom_mm, 47.0);
    v.leicht = false;
    let b = &mut detail(&mut v).staebe[1];
    b.art = Stahl::Litze;
    b.nachweis = "Zulassung und Sofortverbund belegt, synthetisch".into();
    let e = lauf(&mut v, &k);
    sauber(&e);
    assert_eq!(e.seiten["Unten"].c_nom_mm, 50.0);
    let b = &mut detail(&mut v).staebe[1];
    b.art = Stahl::Rechteck;
    b.zweite = Some(120.0);
    let e = lauf(&mut v, &k);
    sauber(&e);
    assert_eq!(e.seiten["Unten"].c_nom_mm, 70.0);
    detail(&mut v).staebe[1].zweite = Some(250.0);
    assert_eq!(lauf(&mut v, &k).seiten["Unten"].c_nom_mm, 90.0);
}
#[test]
fn ungueltige_werte_sind_keine_erfuellung() {
    let seiten = [seite()];
    let k = de(&seiten);
    let mut v = pruefeingabe(&k);
    v.luft = Some(f64::NAN);
    assert!(rechnen(&v, &k).is_err());
    v.luft = None;
    v.datum = "2026-02-29".into();
    assert!(!lauf(&mut v, &k).offen.is_empty());
    v.datum = "2028-02-29".into();
    sauber(&lauf(&mut v, &k));
    detail(&mut v).x = BTreeMap::from([neu("XF1")]);
    assert!(lauf(&mut v, &k)
        .offen
        .iter()
        .any(|m| m.contains("Bewehrungskorrosion")));
    detail(&mut v).staebe[0].innen = 4.0;
    detail(&mut v).staebe[1].innen = 4.0;
    assert!(rechnen(&v, &k).is_err());
}

#[test]
fn din_1045_2_2008_nur_mit_auswahl_korngrenzen_und_strengerer_projektregel() {
    let seiten = [Seite {
        ist_mm: 72.0,
        achsabstand_mm: None,
        ..seite()
    }];
    let k = de(&seiten);
    let mut v = super::pruefeingabe(&k);
    v.din_f = true;
    v.fck = 35.0;
    v.wz = Some(0.55);
    v.zement = Some(300.0);
    v.luftporen = true;
    v.luft = Some(4.5);
    v.luft_einzel = Some(4.0);
    detail(&mut v).x = BTreeMap::from([neu("XC4"), neu("XF3")]);
    let e = lauf(&mut v, &k);
    sauber(&e);
    assert_eq!(e.seiten["Unten"].fck_min, 25.0);
    assert!(bericht(&e).contains("F.2.2"));
    v.luft = Some(4.49);
    let e = lauf(&mut v, &k);
    assert!(e.fehler.iter().any(|m| m.contains("Luftgehalt")));
    assert_eq!(e.seiten["Unten"].fck_min, 35.0);
    v.luft = Some(4.5);
    v.luft_einzel = Some(3.99);
    assert!(lauf(&mut v, &k)
        .fehler
        .iter()
        .any(|m| m.contains("Einzelwert")));
    v.luft_einzel = None;
    v.dg_mm = 22.0;
    assert!(lauf(&mut v, &k)
        .offen
        .iter()
        .any(|m| m.contains("Interpolation")));
    v.dg_mm = 63.0;
    v.abzug_dg63 = true;
    v.zement = Some(270.0);
    sauber(&lauf(&mut v, &k));
    detail(&mut v).x.get_mut("XF3").unwrap().zement_min = Some(300.0);
    assert!(lauf(&mut v, &k).fehler.iter().any(|m| m.contains("Zement")));
}
#[test]
fn xm2_zwei_wege_mit_oberflaechenbehandlung() {
    let seiten = [Seite {
        ist_mm: 70.0,
        achsabstand_mm: None,
        ..seite()
    }];
    let k = de(&seiten);
    let mut v = pruefeingabe(&k);
    v.din_f = true;
    v.wz = Some(0.51);
    v.zement = Some(306.0);
    detail(&mut v).x = BTreeMap::from([neu("XC2"), neu("XM2")]);
    let e = lauf(&mut v, &k);
    assert_eq!(e.seiten["Unten"].fck_min, 35.0);
    assert_eq!(e.fehler.len(), 3);
    detail(&mut v).x.get_mut("XM2").unwrap().xm2_behandlung = true;
    let e = lauf(&mut v, &k);
    sauber(&e);
    assert_eq!(e.seiten["Unten"].fck_min, 30.0);
    v.zement = Some(361.0);
    assert!(lauf(&mut v, &k)
        .fehler
        .iter()
        .any(|m| m.contains("Höchstzement")));
}

#[test]
fn kombination_betonangriff_frost_und_verschleiss_mit_grenzwerten() {
    let seiten = [Seite {
        ist_mm: 72.0,
        achsabstand_mm: None,
        ..seite()
    }];
    let k = de(&seiten);
    let mut v = pruefeingabe(&k);
    v.fck = 35.0;
    let d = detail(&mut v);
    d.x = BTreeMap::from([
        neu("XC4"),
        neu("XD2"),
        neu("XA2"),
        neu("XF3"),
        neu("XM1"),
        neu("XM2"),
    ]);
    d.x.get_mut("XM1").unwrap().fck = Some(30.0);
    d.x.get_mut("XM2").unwrap().fck = Some(35.0);
    d.rau = true;
    d.raster = Some(5.0);
    let e = lauf(&mut v, &k);
    sauber(&e);
    let w = &e.seiten["Unten"];
    assert_eq!(
        (w.c_min_mm, w.c_nom_mm, w.cv_mm, w.fck_min),
        (55.0, 70.0, 70.0, 35.0)
    );
    let a = detail(&mut v).x.get_mut("XA2").unwrap();
    a.wz_max = Some(0.5);
    a.zement_min = Some(340.0);
    a.luft_min = Some(4.0);
    let e = lauf(&mut v, &k);
    assert_eq!(e.fehler.len(), 2);
    assert!(e.offen.iter().any(|m| m.contains("Luftgehalt")));
    v.wz = Some(0.5);
    v.zement = Some(340.0);
    v.luft = Some(4.0);
    sauber(&lauf(&mut v, &k));
}
#[test]
fn de_vorhaltemass_nicht_blind_auf_den_groessten_mindestwert_schlagen() {
    let seiten = [Seite {
        staebe_mm: vec![8.0, 24.0],
        ..seite()
    }];
    let k = de(&seiten);
    let mut v = pruefeingabe(&k);
    let e = lauf(&mut v, &k);
    sauber(&e);
    let w = &e.seiten["Unten"];
    assert_eq!(w.c_min_mm, 24.0);
    assert_eq!(w.c_nom_mm, 35.0);
    detail(&mut v).guete = Guete::Kontrolle;
    let e = lauf(&mut v, &k);
    assert_eq!(e.seiten["Unten"].c_nom_mm, 35.0);
    assert!(!e.offen.is_empty());
    detail(&mut v).qualitaet = "Synthetische Qualitätssicherung".into();
    assert_eq!(lauf(&mut v, &k).seiten["Unten"].c_nom_mm, 30.0);
    let d = detail(&mut v);
    d.guete = Guete::Werk;
    d.untergrund = Untergrund::Uneben;
    d.uneben = 12.0;
    assert_eq!(lauf(&mut v, &k).seiten["Unten"].c_nom_mm, 49.0);
    detail(&mut v).untergrund = Untergrund::Boden;
    assert_eq!(lauf(&mut v, &k).seiten["Unten"].c_nom_mm, 79.0);
    detail(&mut v).uneben = 61.0;
    assert_eq!(lauf(&mut v, &k).seiten["Unten"].c_nom_mm, 90.0);
}

#[test]
fn at_ist_eigenstaendig_und_hat_keine_verdeckten_de_werte() {
    let seiten = [seite()];
    let k = kontext("AT", &seiten);
    let mut v = pruefeingabe(&k);
    assert!(rechnen(&v, &de(&seiten)).is_err());
    let d = detail(&mut v);
    d.x.get_mut("XC2").unwrap().gamma = None;
    d.at_dev_b = None;
    d.staebe[0].at_b = None;
    let e = lauf(&mut v, &k);
    assert!(e.offen.iter().any(|m| m.contains("Δcdur,γ")));
    assert!(e.offen.iter().any(|m| m.contains("Verbundwert")));
    assert!(e.offen.iter().any(|m| m.contains("Vorhaltemaß")));
    let d = detail(&mut v);
    d.x.get_mut("XC2").unwrap().gamma = Some(1.0);
    d.at_dev_b = Some(7.0);
    d.staebe[0].at_b = Some(8.0);
    let e = lauf(&mut v, &k);
    sauber(&e);
    assert_eq!(e.seiten["Unten"].c_nom_mm, 31.0);
    v.dg_mm = 32.0;
    detail(&mut v).tirol = Tirol::Mehrlagig;
    let e = lauf(&mut v, &k);
    assert_eq!(e.seiten["Unten"].cv_mm, 40.0);
    assert!(!e.fehler.is_empty());
    detail(&mut v).zone = Zone::Fahrbahn;
    let e = lauf(&mut v, &k);
    assert_eq!(e.seiten["Unten"].cv_mm, 50.0);
    assert!(e.offen.iter().any(|m| m.contains("B5")));
}

#[test]
fn buendel_vergleichsdurchmesser_ruecksprung_und_groesstkorn() {
    let seiten = [Seite {
        ist_mm: 60.0,
        achsabstand_mm: None,
        ..seite()
    }];
    let k = de(&seiten);
    let mut v = pruefeingabe(&k);
    let d = detail(&mut v);
    d.x = BTreeMap::from([neu("XC1")]);
    let b = &mut d.staebe[1];
    b.innen = 8.0;
    b.buendel = vec![15.0];
    b.nachweis = "Prüffall, hinter Bügel und gleiche Sorte".into();
    v.dg_mm = 32.0;
    let e = lauf(&mut v, &k);
    sauber(&e);
    assert_eq!(e.seiten["Unten"].c_nom_mm, 27.0);
    v.dg_mm = 32.001;
    assert!((lauf(&mut v, &k).seiten["Unten"].c_nom_mm - 32.0).abs() < 1e-8);
    detail(&mut v).staebe[1].buendel = vec![10.0, 28.0, 30.0];
    let e = lauf(&mut v, &k);
    assert!(e.fehler.iter().any(|m| m.contains("1,70")));
    assert!(e.fehler.iter().any(|m| m.contains("28 mm")));
    assert!(e.fehler.iter().any(|m| m.contains("Vier Stäbe")));
}
#[test]
fn de_luftporen_und_28_tage_sind_keine_kumulativen_abzuege() {
    let seiten = [Seite {
        ist_mm: 65.0,
        achsabstand_mm: None,
        ..seite()
    }];
    let k = de(&seiten);
    let mut v = pruefeingabe(&k);
    v.langsam = true;
    v.r = Some(0.29);
    v.luftporen = true;
    v.luft = Some(4.5);
    v.fck = 25.0;
    let d = detail(&mut v);
    d.x = BTreeMap::from([neu("XD2"), neu("XF3")]);
    for a in d.x.values_mut() {
        a.luft_min = Some(4.5)
    }
    let a = d.x.get_mut("XD2").unwrap();
    a.niedrigere_klasse = true;
    a.abzug = true;
    let e = lauf(&mut v, &k);
    assert_eq!(e.seiten["Unten"].fck_min, 30.0);
    assert_eq!(e.fehler.len(), 1);
    assert!(e.offen.iter().any(|m| m.contains("4.3DE")));
    v.fck = 40.0;
    let e = lauf(&mut v, &k);
    sauber(&e);
    assert_eq!(e.seiten["Unten"].c_nom_mm, 50.0);
    v.luftporen = false;
    v.r = Some(0.30);
    let e = lauf(&mut v, &k);
    assert_eq!(e.seiten["Unten"].fck_min, 35.0);
    assert!(!e.offen.is_empty());
}

#[test]
fn datenschutz_html_und_achsenvergleich() {
    let seiten = [seite()];
    let k = de(&seiten);
    let mut v = pruefeingabe(&k);
    let d = detail(&mut v);
    d.brand = Some(60.5);
    d.brandquelle = "<script>alert('a & b')</script>".into();
    d.raster = Some(5.0);
    let e = lauf(&mut v, &k);
    assert_eq!(e.seiten["Unten"].cv_mm, 45.0);
    assert_eq!(e.fehler.len(), 2);
    let h = bericht(&e);
    assert!(h.contains("&lt;script&gt;") && h.contains("&amp;"));
    assert!(!h.contains("<script>"));
    let seiten = [Seite {
        achsabstand_mm: None,
        ..seite()
    }];
    let e = lauf(&mut v, &de(&seiten));
    assert!(e.offen.iter().any(|m| m.contains("Bezugsachse")));
}
#[test]
fn egui_veraendert_keine_bestaetigten_werte_bei_der_anzeige() {
    let seiten = [seite()];
    for land in ["DE", "AT"] {
        let k = kontext(land, &seiten);
        let mut v = Some(pruefeingabe(&k));
        let vorher = v.clone();
        let e = rechnen(v.as_ref().unwrap(), &k).unwrap();
        let ctx = egui::Context::default();
        for (w, h) in [(1440.0, 900.0), (1280.0, 720.0), (720.0, 620.0)] {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(w, h),
                )),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        zeigen(ui, &mut v, &k);
                        anzeigen(ui, &e);
                    });
                });
            });
            assert_eq!(vorher, v);
        }
    }
}

/// Ausschließlich synthetische Integrationsdaten. Kein Vorschlag für die Bemessung.
pub fn pruefeingabe(k: &Kontext<'_>) -> Eingabe {
    let mut v = Eingabe::fuer(k);
    let at = !v.de();
    let quelle = "Synthetische Prüfung, frei gewählte Beispielwerte, keine Projektvorgabe";
    v.fck = 30.0;
    v.dg_mm = 16.0;
    v.jahre = 50;
    v.wz = Some(0.52);
    v.zement = Some(320.0);
    v.beton = quelle.into();
    v.normen = quelle.into();
    v.pruefer = "Synthetischer Rechenfall".into();
    v.datum = "2026-12-18".into();
    for d in v.seiten.values_mut() {
        d.eingestuft = quelle.into();
        d.feuchte = "WF".into();
        let mut a = Anforderung {
            quelle: quelle.into(),
            wz_max: Some(0.55),
            zement_min: Some(300.0),
            ..Default::default()
        };
        if at {
            d.dauer_plus = Some(0.0);
            d.lebensdauer = quelle.into();
            d.qualitaet = quelle.into();
            d.at_dev_b = Some(10.0);
            d.at_faktor = Some(1.25);
            a.fck = Some(25.0);
            a.dur = Some(20.0);
            a.gamma = Some(0.0);
            a.dev = Some(10.0);
            for b in &mut d.staebe {
                b.at_b = Some(12.0);
                b.nachweis = quelle.into();
            }
        }
        d.x.insert("XC2".into(), a);
    }
    v.bestaetigung = v.hash(k).unwrap();
    v
}

fn seite() -> Seite {
    Seite {
        name: "Unten".into(),
        ist_mm: 35.0,
        staebe_mm: vec![8.0, 20.0],
        achsabstand_mm: Some(53.0),
    }
}
fn kontext<'a>(land: &'a str, seiten: &'a [Seite]) -> Kontext<'a> {
    Kontext {
        land,
        region: if land == "DE" { "Bayern" } else { "Tirol" },
        name: "Platte A",
        seiten,
    }
}
fn de(seiten: &[Seite]) -> Kontext<'_> {
    kontext("DE", seiten)
}
fn neu(x: &str) -> (String, Anforderung) {
    (
        x.into(),
        Anforderung {
            quelle: format!("Synthetische Prüffundstelle {x}"),
            wz_max: Some(0.60),
            zement_min: Some(240.0),
            ..Default::default()
        },
    )
}
fn detail(v: &mut Eingabe) -> &mut Detail {
    v.seiten.get_mut("Unten").unwrap()
}
fn lauf(v: &mut Eingabe, k: &Kontext<'_>) -> Ergebnis {
    v.bestaetigung = v.hash(k).unwrap();
    rechnen(v, k).unwrap()
}
fn sauber(e: &Ergebnis) {
    assert!(e.fehler.is_empty(), "{:?}", e.fehler);
    assert!(e.offen.is_empty(), "{:?}", e.offen);
}
#[test]
fn kontext_bleibt_gebunden_und_quellenstatus_ist_reproduzierbar() {
    let mut seiten = [
        seite(),
        Seite {
            name: "Oben".into(),
            ..seite()
        },
    ];
    for land in ["DE", "AT"] {
        let k = kontext(land, &seiten);
        let mut v = pruefeingabe(&k);
        let e = rechnen(&v, &k).unwrap();
        sauber(&e);
        let w = &e.seiten["Unten"];
        assert_eq!(w.c_min_mm, 20.0);
        assert_eq!(w.c_nom_mm, if land == "DE" { 35.0 } else { 30.0 });
        assert_eq!(e.seiten.len(), 2);
        let text = serde_json::to_string(&v).unwrap();
        let r: Eingabe = serde_json::from_str(&text).unwrap();
        assert_eq!(r, v);
        sauber(&rechnen(&r, &k).unwrap());
        assert!(v.abgleich(30.0, Some(16.0)).is_ok());
        assert!(v.abgleich(25.0, None).is_err());
        assert!(v.abgleich(30.0, Some(f64::NAN)).is_err());
        v.jahre = 51;
        assert!(!rechnen(&v, &k).unwrap().offen.is_empty());
        v.jahre = 50;
        seiten[1].ist_mm += 1.0;
        assert!(!rechnen(&v, &kontext(land, &seiten))
            .unwrap()
            .offen
            .is_empty());
    }
}

#[test]
fn de_huelle_einzelwerte_mit_na_a1() {
    let seiten = [Seite {
        ist_mm: 100.0,
        staebe_mm: vec![8.0],
        achsabstand_mm: None,
        ..seite()
    }];
    let k = de(&seiten);
    let mut v = pruefeingabe(&k);
    v.fck = 40.0;
    for (x, min, nom, f) in [
        ("X0", 10., 25., 12.),
        ("XC1", 10., 20., 16.),
        ("XC2", 20., 35., 16.),
        ("XC3", 20., 35., 20.),
        ("XC4", 25., 40., 25.),
        ("XD1", 40., 55., 30.),
        ("XD2", 40., 55., 35.),
        ("XD3", 40., 55., 35.),
        ("XS1", 40., 55., 30.),
        ("XS2", 40., 55., 35.),
        ("XS3", 40., 55., 35.),
    ] {
        let d = detail(&mut v);
        d.x = BTreeMap::from([neu(x)]);
        d.rh = Some(30.0);
        d.schutz = "Rissüberbrückende Beschichtung".into();
        let e = lauf(&mut v, &k);
        sauber(&e);
        let w = &e.seiten["Unten"];
        assert_eq!((w.c_min_mm, w.c_nom_mm, w.fck_min), (min, nom, f), "{x}");
    }
}
