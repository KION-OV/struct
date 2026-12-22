use super::*;
#[test]
fn achse_und_bogen() {
    let h = Haken {
        winkel: 90,
        rolle: 80.,
        schenkel: 130.,
        ab: 40.,
        wirksam: 0.,
    };
    let (p, l, _) = eisen::haken([0.; 3], [1., 0., 0.], W, 10., &h).unwrap();
    assert!(nah(l, 45. * PI / 2. + 130.) && len(diff(*p.last().unwrap(), [45., 0., 175.])) < 1e-8);
    assert!(nah(
        eisen::dist([0.; 3], [10., 0., 0.], [4., -1., 2.], [4., 5., 2.]),
        2.
    ));
    assert!(eisen::trifft([0.; 3], [10., 0., 0.], [4., 6., 1., 3.], 1.1));
    assert!(!eisen::trifft(
        [0.; 3],
        [10., 0., 0.],
        [4., 6., 1., 3.],
        0.99
    ));
}
fn muster(m: &Modell) -> Detail {
    let probe = String::from("Synthetische Eingabe zum Softwarevergleich, keine Projektgeltung");
    let mut d = Detail {
        rand: if m.konsole {
            [-600., 1400., -500., 1300.]
        } else {
            [-600., 2600., -1820., 1200.]
        },
        schnitt: 400.,
        massstab: 20.,
        nummer: "Test <D>".into(),
        index: "01".into(),
        licht: 20.,
        dichte: 7850.,
        form_min: 4.,
        beleg: probe.clone(),
        regel: probe.clone(),
        stahl: "B500 Versuch".into(),
        knoten: vec![[180., 180.]; m.knoten.len()],
        ..Detail::neu(m)
    };
    d.positionen[0].teilung = 66.;
    d.positionen[0].beleg = probe.clone();
    for zweck in zwecke(m) {
        let mut g = Gruppe {
            zweck,
            d: 8.,
            n: 2,
            teilung: 80.,
            beleg: probe.clone(),
            ..Default::default()
        };
        match g.zweck {
            Zweck::Strebe(_, _) => {
                g.teilung = if m.konsole { 196. } else { 180. };
                g.abstand = 350.;
                g.halb = 285.;
            }
            Zweck::Knoten(_, 0) => {
                g.abstand = 50.;
                g.halb = 290.;
            }
            Zweck::Knoten(_, 1) => {
                g.n = 3;
                g.teilung = 36.;
                g.abstand = 130.;
                g.halb = if m.konsole { 72. } else { 48. };
                g.haken = std::array::from_fn(|_| Haken {
                    winkel: 90,
                    rolle: if m.konsole { 64. } else { 36. },
                    schenkel: 170.,
                    wirksam: 170.,
                    ab: 18.,
                });
            }
            _ => continue,
        }
        d.positionen.push(g)
    }
    if m.konsole {
        d.konsole = Some(Konsole {
            ac: 700.,
            hc: 1500.,
            z: 800.,
            k1: 0.25,
            k2: 0.5,
            vrd: 45.,
            knoten: 2,
            zug: 1,
            beleg: probe.clone(),
        });
        d.positionen.push(Gruppe {
            zweck: Zweck::Schlaufe(false),
            anfang: [400., 400.],
            halb: 550.,
            lage: 70.,
            d: 8.,
            n: 2,
            teilung: 60.,
            haken: [
                Haken {
                    rolle: 48.,
                    ..Default::default()
                },
                Haken::default(),
            ],
            beleg: probe,
            ..Default::default()
        });
    } else {
        d.netz = Some(Netz {
            d: 8.,
            s: 180.,
            rand: 39.,
            lage: 8.,
            min: 250.,
            beleg: probe,
        });
    }
    d
}
#[test]
fn zugband_de_at_berichte() {
    let Some(root) = std::env::var_os("REBAR_ABGLEICH") else {
        return;
    };
    for land in ["DE", "AT"] {
        let path = Path::new(&root)
            .join("Bemessung/Stabwerk")
            .join(format!("Bericht-{land}.json"));
        let p = Plan::neu();
        let bytes = std::fs::read(path).unwrap();
        let mut v = import::neu(&bytes, &p).unwrap();
        let b = v.daten(&p).unwrap();
        assert_eq!(b.land, land);
        let de = land == "DE";
        let m = &b.modelle[0];
        let g = if de { "Z2" } else { "Z3" };
        let mut d = muster(m);
        d.stand = d.schluessel(&v.pruefwert);
        v.details[0] = d;
        let e = rechnen::rechnen(&v, &b, 0).unwrap();
        assert!(nah(e.bedarf[g], if de { 115.92 } else { 115. }));
        assert!(e.fehler.is_empty(), "{land} {:?}", e.fehler);
        assert!(!e.offen.is_empty());
        if de {
            assert!(nah(e.bedarf["Bügel H"], fl(14.) * 0.75));
            assert!(nah(
                e.staebe.last().unwrap().mm,
                4. * (550. + 80. - 56.) + 56. * PI
            ));
        } else {
            assert!(e.staebe.iter().filter(|s| s.zuordnung == "Netz").count() > 60);
        }
        let mut sto = v.clone();
        sto.details[0].positionen[0].ueber = Some(Stoss {
            mitte: 700.,
            laenge: 250.,
            sprung: 40.,
            min: 500.,
            alpha6: 1.5,
            beleg: "Versuch".into(),
        });
        let abgeschnitten = rechnen::rechnen(&sto, &b, 0).unwrap();
        assert!(abgeschnitten.fehler.iter().any(|s| s.contains("Stoßlänge")));
        assert!(nah(
            abgeschnitten.staebe[0].mm + abgeschnitten.staebe[1].mm,
            e.staebe[0].mm + 250.
        ));
        assert!(nah(e.staebe[0].mm, if de { 1580. } else { 2780. }));
        assert!(nah(e.staebe[0].kg, fl(14.) * e.staebe[0].mm * 7.85e-6));
        let dir = std::env::temp_dir().join(format!("{}-Zugband-{land}", p.bezug.projekt_id));
        std::fs::create_dir(&dir).unwrap();
        let save = dir.join("Bewehrung.json");
        crate::entwurf::speichern(
            &save,
            &p,
            &crate::entwurf::Stand {
                zugband: Some(v.clone()),
                ..Default::default()
            },
        )
        .unwrap();
        let (p2, s) = crate::entwurf::lokal(&save).unwrap().unwrap();
        let v2 = s.zugband.unwrap();
        assert_eq!(v2, v);
        for ext in ["html", "json", "dxf", "csv"] {
            ausgeben(&dir.join(format!("Zugbandplan.{ext}")), &p2, &v2).unwrap()
        }
        let h = std::fs::read_to_string(dir.join("Zugbandplan.html")).unwrap();
        assert!(
            h.contains("A–A")
                && h.contains("Test &lt;D&gt;")
                && h.contains("P1")
                && h.contains("100 mm")
        );
        assert!(h.contains(if de { "ULS_STR-008" } else { "STR · manuell" }));
        let json: Value =
            serde_json::from_slice(&std::fs::read(dir.join("Zugbandplan.json")).unwrap()).unwrap();
        assert_eq!(json["designApproved"], false);
        assert_eq!(json["results"][0]["kg"], e.kg);
        let mut gui = Sicht::default();
        for (w, h) in [(1440., 900.), (1280., 720.), (720., 620.)] {
            let ctx = eframe::egui::Context::default();
            let mut edit = Some(v.clone());
            for page in 0..6 {
                gui.test_seite(page);
                let frame = ctx.run(
                    eframe::egui::RawInput {
                        screen_rect: Some(eframe::egui::Rect::from_min_size(
                            eframe::egui::Pos2::ZERO,
                            eframe::egui::vec2(w, h),
                        )),
                        ..Default::default()
                    },
                    |c| {
                        eframe::egui::CentralPanel::default().show(c, |ui| {
                            gui.zeigen(ui, &p, &mut edit);
                        });
                    },
                );
                assert!(!frame.shapes.is_empty());
            }
            assert_eq!(edit.as_ref(), Some(&v))
        }
        let mut bad = v.clone();
        bad.details[0].positionen[0].teilung = 1.;
        assert!(!rechnen::rechnen(&bad, &b, 0).unwrap().fehler.is_empty());
        bad.details[0].positionen[0].teilung = 66.;
        bad.details[0].positionen[0].ende[1] = 0.;
        assert!(!rechnen::rechnen(&bad, &b, 0).unwrap().fehler.is_empty());
        assert!(!v.passt(&Plan::neu()));
        for pointer in [
            "/strutTieDesign/models/0/cases/0/check/members/0/N",
            "/strutTieDesign/input/modelle/0/dicke",
            "/strutTieDesign/revision",
            "/strutTieDesign/models/0/cases/0/loads/0/0",
            "/strutTieDesign/models/0/cases",
            "/run",
        ] {
            let mut q = v.quelle.clone();
            *q.pointer_mut(pointer).unwrap() = json!(123);
            assert!(import::lesen(&q, &p).is_err(), "{pointer}")
        }
    }
}
