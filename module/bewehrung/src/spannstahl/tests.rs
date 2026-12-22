use super::*;
fn muster() -> Detail {
    let a = "Synthetische Prüfannahme · keine Zulassung oder Projektgeltung".to_string();
    let ende = Ende {
        platte: [110., 110.],
        netto: 9500.,
        tiefe: 150.,
        breite: [154., 220.],
        hoehe: [650., 800.],
        beta: 32.,
        zone: 1850.,
        sigma: 55.,
        beleg: a.clone(),
        zugabe: [150., 900.],
        teilkraft: [40., 70.],
        gesamt: [140., 340.],
        min_as: [300., 400.],
        max_s: 145.,
        anker_kg: 10.,
        ringe: Ring {
            erste: 195.,
            n: 14,
            s: 120.,
            b: 128.,
            h: 200.,
            d: 8.,
            rolle: 32.,
        },
        block: Ring {
            erste: 245.,
            n: 14,
            s: 120.,
            b: 500.,
            h: 700.,
            d: 12.,
            rolle: 48.,
        },
    };
    let lage = Lage {
        n: 5,
        d: 16.,
        z: 55.,
        y: 65.,
        von: 40.,
        bis: 11960.,
        lb: [420., 420.],
        fbd: 2.5,
        sigma: 250.,
        beleg: a.clone(),
        unten: false,
    };
    Detail {
        nummer: "PT-Vergleich".into(),
        index: "01".into(),
        quelle: a.clone(),
        guete: "B500 / Y1860 · synthetisch".into(),
        nahtbeleg: a.clone(),
        umlenkbeleg: a.clone(),
        korn: 16.,
        deckung: 30.,
        frei: 15.,
        rohrlicht: 54.,
        kg_m: 2.355,
        rho: 7850.,
        litzen: 2,
        litze: 150.,
        spannung: 250.,
        gamma: 1.35,
        rolle_min: 4.,
        naht: 25.,
        schnitt: 245.,
        massstab: 50.,
        umlenkung: 8.,
        auflager: [650., 650.],
        enden: [ende.clone(), ende],
        lagen: vec![
            lage.clone(),
            Lage {
                n: 6,
                d: 20.,
                unten: true,
                ..lage
            },
        ],
        buegel: vec![Raster {
            von: 50.,
            bis: 11950.,
            s: 150.,
            d: 8.,
            rolle: 32.,
            rand: [36., 36.],
            beleg: a,
        }],
    }
}
#[test]
fn geometrie() {
    let k = Kern {
        l: 12000.,
        profil: [450., 670., 450.],
        ..Default::default()
    };
    assert_eq!(k.form(6000.), [670., 0.]);
    let sum = (0..10000)
        .map(|i| 1.2f64.hypot(k.form(1.2 * (i + 1) as f64)[0] - k.form(1.2 * i as f64)[0]))
        .sum::<f64>();
    assert!(nah(k.weg(k.l), sum));
    let mut e = Ergebnis::default();
    raum::ring(
        &mut e,
        &muster(),
        "A".into(),
        "Ring",
        [10., 200., 200.],
        [128., 200.],
        8.,
        32.,
    )
    .unwrap();
    let t = &e.pos[0];
    assert!(nah(t.laenge, 496. + 40. * PI));
    assert!(len(diff(t.achse[0], *t.achse.last().unwrap())) < 1e-8);
}
#[test]
fn vergleich() {
    let Some(root) = std::env::var_os("REBAR_ABGLEICH") else {
        return;
    };
    let root = Path::new(&root).join("Bemessung/Vorspannung");
    let mut alle = vec![];
    for land in ["DE", "AT"] {
        let p = Plan::neu();
        let bytes = std::fs::read(root.join(format!("Bericht-{land}.json"))).unwrap();
        let mut v = import::lesen(&p, &bytes).unwrap();
        let mut falsch: Value = serde_json::from_slice(&bytes).unwrap();
        falsch["prestressDesign"]["beams"][0]["decompressionViolation"] = json!(false);
        assert!(import::lesen(&p, &serde_json::to_vec(&falsch).unwrap()).is_err());
        let b = &mut v.liste[0];
        assert_eq!(b.kern.land, land);
        b.detail = muster();
        b.stand = b.key(&p);
        let e = b.rechnen(&p).unwrap();
        assert!(e.fehler.is_empty(), "{land} {:?}", e.fehler);
        assert_eq!(e.pos.len(), 207);
        assert_eq!(e.anker.len(), 6);
        assert!(e.offen.iter().any(|a| a.contains("Dekompression")));
        assert!(e.offen.iter().any(|a| a.contains("Fläche oder Lage")));
        let mut bad = b.clone();
        bad.detail.lagen[0].z = 430.;
        bad.detail.lagen[0].y = 145.;
        assert_ne!(bad.key(&p), bad.stand);
        assert!(bad
            .rechnen(&p)
            .unwrap()
            .fehler
            .iter()
            .any(|a| a.contains("Ankerraum")));
        let mut gui = Sicht::default();
        for (w, h) in [(1440., 900.), (1280., 720.), (720., 620.)] {
            let ctx = eframe::egui::Context::default();
            let mut edit = Some(v.clone());
            for i in 0..8 {
                gui.seite(i);
                let frame = ctx.run(
                    eframe::egui::RawInput {
                        screen_rect: Some(eframe::egui::Rect::from_min_size(
                            eframe::egui::Pos2::ZERO,
                            eframe::egui::vec2(w, h),
                        )),
                        ..Default::default()
                    },
                    |c| {
                        eframe::egui::CentralPanel::default()
                            .show(c, |ui| gui.zeigen(ui, &p, &mut edit));
                    },
                );
                assert!(!frame.shapes.is_empty());
            }
            assert!(edit.as_ref() == Some(&v))
        }
        let dir = std::env::temp_dir().join(format!("{}-PT-{land}", p.bezug.projekt_id));
        std::fs::create_dir(&dir).unwrap();
        let save = dir.join("Bewehrung.json");
        crate::entwurf::speichern(
            &save,
            &p,
            &crate::entwurf::Stand {
                spannstahl: Some(v.clone()),
                ..Default::default()
            },
        )
        .unwrap();
        let (p2, s) = crate::entwurf::lokal(&save).unwrap().unwrap();
        let v2 = s.spannstahl.unwrap();
        assert!(v2 == v);
        for ext in ["html", "json", "dxf", "csv"] {
            let path = dir.join(format!("Spannplan.{ext}"));
            ausgeben(&path, &p2, &v2).unwrap();
            let data = std::fs::read_to_string(path).unwrap();
            assert!(data.to_uppercase().contains("DEKOMPRESSION"));
            for t in &e.pos {
                assert!(data.contains(&t.nr), "{} {ext}", t.nr)
            }
            if ext == "json" {
                let a: Value = serde_json::from_str(&data).unwrap();
                assert_eq!(a["designApproved"], false);
                assert_eq!(a["results"][0]["massen"], json!(e.massen))
            }
        }
        alle.push((dir, root.join(land).join("REBAR")))
    }
    if std::env::var("REBAR_SPANN_BEISPIELE").as_deref() == Ok("1") {
        for (dir, out) in alle {
            if !out.exists() {
                std::fs::create_dir_all(&out).unwrap();
                for a in std::fs::read_dir(dir).unwrap() {
                    let f = a.unwrap();
                    std::fs::copy(f.path(), out.join(f.file_name())).unwrap();
                }
            }
        }
    }
}
