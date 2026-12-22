use super::*;

fn nah(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-7 * (1. + b.abs()), "{a} ≠ {b}")
}

#[test]
fn quartische_spitze_und_rechtecktorsion() {
    let p = Pol([-0.16, 1., -1., 0., 0.]);
    let mut nullen = vec![];
    p.nullen(0., 1., &mut nullen);
    assert_eq!(nullen.len(), 2);
    nah(nullen[0], 0.2);
    nah(nullen[1], 0.8);
    let [x, w] = p.quadrat().maximum(0.2, 0.8, false);
    nah(x, 0.5);
    nah(w, 0.09_f64.powi(2));
    let g = Profil::neu(&Körper {
        b: 0.1,
        h: 0.1,
        ..Default::default()
    });
    // Saint-Venant für den Quadratquerschnitt.
    assert!((g.it_mm4 / 100_f64.powi(4) - 0.14058).abs() < 0.00001);
    assert!((g.wt_mm3 / 100_f64.powi(3) - 0.208).abs() < 0.001);
    nah(g.kshape, 1.05);
}

fn beispiel(at: bool) -> (crate::plan::Plan, System, Eingabe) {
    use crate::system::{Lager, Last};
    let plan = crate::plan::Plan::neu();
    let mut s = crate::entwurf::Stand::neu(&plan).system;
    s.name = "Holzträger H1 · synthetischer Rechenvergleich".into();
    s.revision = "HZ1".into();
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
    s.pruefer = "Softwarevergleich".into();
    s.bestaetigt = s.stand(&plan);
    let mut v = Eingabe::neu(&s, &t);
    v.geltung = test.clone();
    v.holz = Stoff::c24();
    v.nk = 1;
    v.dauer.insert(
        "Q".into(),
        Dauer {
            kled: Kled::Mittel,
            quelle: test.clone(),
        },
    );
    v.stabil = Stabil {
        knicklaenge_m: [6.; 2],
        kippen: Kippform::Laenge,
        kipp_laenge_m: 5.4,
        beleg: "Gabellager und Gleichlast in der Achse · synthetisch".into(),
    };
    v.auflagerbeleg = test.clone();
    for (name, x) in [("A", 0.), ("B", 6.)] {
        v.kontakte.push(Kontakt {
            name: name.into(),
            station_m: x,
            kraft: Lagerart::Direkt,
            richtung: Achse::PlusZ,
            breite_mm: 180.,
            laenge_mm: 120.,
            rand_mm: if x == 0. { [0., 30.] } else { [30., 0.] },
            l1_mm: 5880.,
            fall_de: Kc90::Einzellager,
            kc_at: 1.,
            beleg: test.clone(),
        });
    }
    v.felder[0].grenzen = [[300., 200., 300.]; 2];
    v.feldbeleg = test.clone();
    v.gleiches_kriechen = true;
    v.voraussetzungen = true;
    if at {
        v.holz.beleg = test.clone();
        v.oesterreich = Some(Parameter {
            gamma: 1.25,
            kmod: [0.6, 0.7, 0.8, 0.9, 1.1],
            wind: 0.,
            kdef: 0.6,
            kcr: [0.67, 0.67, 1.],
            schub: Schubregel::AlleLinear,
            zweiachsig: Zweiachsig::NurGehalten,
            netto: Netto::Charakteristisch,
            kriechen_stabilitaet: true,
            materialbeleg: test.clone(),
            schubbeleg: test.clone(),
            stabilitaetsbeleg: test.clone(),
            verformungsbeleg: test,
        })
    }
    v.bestaetigt = v.schluessel(&s.bestaetigt, "H1");
    (plan, s, v)
}

#[test]
fn traeger_im_gesamtmodell() {
    for at in [false, true] {
        let (p, s, mut v) = beispiel(at);
        let m = s.netz(&p).unwrap();
        let l = crate::fem::rechnen(&m, false).unwrap();
        let t = &s.teile[0];
        let b = rechnen(&v, t, &s.bestaetigt, &s, &m, &l).unwrap();
        assert_eq!(b.gzt.len(), 4);
        assert!(b.gzt.iter().any(|z| z.kmod == 0.6 && z.bestimmend == ["G"]));
        let z = b
            .gzt
            .iter()
            .max_by(|a, b| a.querdruck[0].kraft_kn.total_cmp(&b.querdruck[0].kraft_kn))
            .unwrap();
        nah(z.kmod, 0.8);
        for k in &z.querdruck {
            nah(k.kraft_kn, 21.6);
            nah(k.sigma_mpa, 0.8);
            nah(k.geo.kc90, if at { 1. } else { 1.5 });
        }
        let x = &z.vergleiche["N und Biegung y · 6.1.6 und 6.2.3/4"];
        nah(x.station_m, 3.);
        nah(x.werte[4], -32.4);
        nah(
            x.eta,
            32.4e6 * 6. / (180. * 360. * 360.) * (if at { 1.25 } else { 1.3 }) / (24. * 0.8),
        );
        // Handrechnung für den Einfeldträger mit Gleichlast. Schubanteil aus
        // virtueller Arbeit, unabhängig von der FEM-Elementteilung.
        let w = |q: f64| {
            5. * q * 6000_f64.powi(4) / (384. * 11000. * (180. * 360_f64.powi(3) / 12.))
                + 1.2 * q * 6000_f64.powi(2) / (8. * 690. * 180. * 360.)
        };
        let g = b
            .gzg
            .iter()
            .max_by(|a, b| a.maximal.total_cmp(&b.maximal))
            .unwrap();
        let [anfang, ende, netto] = &g.richtungen[1];
        nah(anfang.ort_m, 3.);
        nah(anfang.wert_mm, -w(5.));
        assert!(g.quer.iter().all(|q| q.abgleich_mm < 1e-7));
        nah(ende.wert_mm, -w(5. + 2.9 * 0.6));
        nah(
            netto.wert_mm,
            -w(if at { 5. + 2.9 * 0.6 } else { 2.9 * 1.6 }),
        );
        let liste = Liste::from([("H1".into(), v.clone())]);
        let kopie: Liste = serde_json::from_slice(&serde_json::to_vec(&liste).unwrap()).unwrap();
        assert_eq!(kopie, liste);
        let aus = ausgabe(&kopie, &s, &s.bestaetigt, &m, &l);
        assert_eq!(aus["designApproved"], false);
        assert_eq!(aus["members"][0]["result"]["stand"], v.bestaetigt);
        if let Some(dir) = std::env::var_os("STRUCT_MATERIAL_PROBEN").filter(|_| at) {
            let mut stand = crate::entwurf::Stand::neu(&p);
            stand.system = s.clone();
            let mut q = v.clone();
            q.felder[0].quer = Some([16., 23., 21.].map(|x| Some(crate::querweg::Ziel::probe(x))));
            q.bestaetigt = q.schluessel(&s.bestaetigt, "H1");
            let neu = rechnen(&q, t, &s.bestaetigt, &s, &m, &l).unwrap();
            let g = neu
                .gzg
                .iter()
                .max_by(|a, b| {
                    a.quer[0]
                        .eta()
                        .unwrap()
                        .total_cmp(&b.quer[0].eta().unwrap())
                })
                .unwrap();
            nah(g.quer[0].eta().unwrap(), w(5.) / 16.);
            nah(g.quer[1].eta().unwrap(), w(5. + 2.9 * 0.6) / 23.);
            stand.holzbau.insert("H1".into(), q);
            crate::nachweisplan::pruefaufgabe(
                &mut stand,
                "H1",
                7,
                "Holzträger, Auflagerpressung und Querweg mit zeitabhängigen Anteilen",
            );
            let datei = std::path::Path::new(&dir).join("Holz-Querweg.json");
            assert!(!datei.exists());
            crate::entwurf::speichern(&datei, &p, &stand).unwrap();
            assert_eq!(stand, crate::entwurf::lesen(&datei, &p).unwrap());
        }
        if let Some(dir) = std::env::var_os("STRUCT_HOLZ_ORDNER") {
            let o = std::path::Path::new(&dir);
            let name = if at { "Holz-AT.json" } else { "Holz-DE.json" };
            assert!(o.is_absolute() && o.is_dir() && !o.join(name).exists());
            let mut stand = crate::entwurf::Stand::neu(&p);
            stand.system = s.clone();
            let mut data = serde_json::to_value(stand).unwrap();
            data["holzbau"] = json!(liste);
            let gespeichert: crate::entwurf::Stand = serde_json::from_value(data).unwrap();
            crate::entwurf::speichern(&o.join(name), &p, &gespeichert).unwrap();
            let neu = crate::entwurf::lesen(&o.join(name), &p).unwrap();
            let bericht = crate::arbeit::erneut(&p, &neu).unwrap();
            assert_eq!(bericht["timberDesign"], aus);
        }
        v.nk = 2;
        assert!(rechnen(&v, t, &s.bestaetigt, &s, &m, &l).is_err());
        if let Some(p) = v.oesterreich.as_mut() {
            p.materialbeleg.clear();
            assert!(v.pruefen(t, &s).is_err());
        }
    }
}

#[test]
fn gemeinsamer_schnitt_zwischen_einzelmaxima() {
    let (_, s, mut v) = beispiel(false);
    v.kontakte.clear();
    v.nk = 2;
    let g = Profil::neu(&s.teile[0]);
    let p = v.parameter().unwrap();
    // My = 12 − (x − 2)², Mz = 4 − (x − 3)² / 2.
    // Die Interaktion hat ihr Maximum zwischen beiden Biegeextrema.
    let a = Segment::aus(
        0.,
        4.,
        0,
        [-100., -3., 4., 0.8, 8., -0.5],
        [-100., 1., -4., 0.8, 8., 3.5],
    )
    .unwrap();
    let mut f = Fall {
        case: "Synthetisch".into(),
        kind: "ULS_STR",
        leading: None,
        factors: BTreeMap::from([("G".into(), 1.), ("Q".into(), 0.)]),
        formel: "6.10",
    };
    let pruefen = |f: &Fall| {
        tragfaehigkeit::bemessen(
            &v,
            &g,
            &p,
            f,
            &[a],
            &Netz::default(),
            &[],
            &mut BTreeSet::new(),
        )
        .unwrap()
    };
    let z = pruefen(&f);
    nah(z.kmod, 0.6);
    nah(z.stabilitaet.steifigkeitsfaktor, 1. / 1.8);
    let stelle = &z.vergleiche["N und Biegung y · 6.1.6 und 6.2.3/4"];
    let x = 8.2 / 3.4;
    nah(stelle.station_m, x);
    nah(stelle.werte[4], 12. - (x - 2.).powi(2));
    nah(stelle.werte[5], 4. - (x - 3.).powi(2) / 2.);
    let fd = 0.6 / 1.3;
    let druck = 100000. / (180. * 360. * 21. * fd);
    let n = stelle.werte[4] * 1e6 / (3888000. * 24. * fd);
    let m = stelle.werte[5] * 1e6 / (1944000. * 24. * fd);
    nah(stelle.eta, druck * druck + n + 0.7 * m);
    let torsion = &z.vergleiche["Querkraft und Torsion"];
    let schub = (1500. / (180. * 360. * 0.5 * 4. * fd)).powi(2) * (3. * 3. + 4. * 4.);
    nah(torsion.station_m, 0.);
    nah(torsion.eta, schub + 0.8e6 / (g.wt_mm3 * 1.1 * 4. * fd));
    assert!(z.stabilitaet.kc[1] < z.stabilitaet.kc[0]);
    assert!(z.vergleiche.contains_key("Zweiachsige Stabilität · stark"));
    f.factors.insert("Q".into(), 1.5);
    nah(pruefen(&f).kmod, 0.8);
    v.holz.keilgezinkt = true;
    v.nk = 3;
    assert!(v.parameter().is_err());
    v.holz = Stoff::gl24h();
    nah(v.parameter().unwrap().kcr[0], 2.5 / 3.5);
}

#[test]
fn kragarm_beide_richtungen_und_vorform() {
    let (_, s, mut v) = beispiel(true);
    let g = Profil::neu(&s.teile[0]);
    let p = v.parameter().unwrap();
    let f = Fall {
        case: "Synthetisch".into(),
        kind: "SLS_CHAR",
        leading: Some("Q".into()),
        factors: BTreeMap::from([("Q".into(), 1.)]),
        formel: "6.14b",
    };
    for links in [true, false] {
        let (vz, ma, mb) = if links { (-8., 32., 0.) } else { (8., 0., 32.) };
        let seg = Segment::aus(
            0.,
            4.,
            0,
            [0., 0., vz, 0., ma, 0.],
            [0., 0., vz, 0., mb, 0.],
        )
        .unwrap();
        let feld = Feld {
            anfang_m: 0.,
            ende_m: 4.,
            system: if links {
                Systemart::KragarmA
            } else {
                Systemart::KragarmB
            },
            ueberhoehung_mm: [0., 1.],
            grenzen: [[150., 100., 150.]; 2],
            quer: None,
        };
        let z = verformung::bemessen(&v, &g, &p, &f, &[seg], None, None, &feld, None).unwrap();
        let [anfang, ende, netto] = &z.richtungen[1];
        let w = 8000. * 4000_f64.powi(3) / (3. * 11000. * g.i_mm4[0])
            + 1.2 * 8000. * 4000. / (690. * 180. * 360.);
        nah(anfang.wert_mm, -w);
        nah(ende.wert_mm, -w);
        nah(netto.wert_mm, 1. - w);
        nah(netto.ort_m, if links { 4. } else { 0. });
    }
    v.felder[0].ende_m = 4.;
    assert!(verformung::pruefen(&v.felder, g.laenge_m).is_err());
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
