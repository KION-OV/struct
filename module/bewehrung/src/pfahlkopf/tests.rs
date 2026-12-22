use super::*;
fn muster(k: &Kern) -> Detail {
    let a =
        "Synthetische Prüfannahme · keine nationale Geltung, keine Ausführungsfreigabe".to_string();
    let mut lagen = vec![];
    for (oben, zusatz, rand, d) in [
        (false, false, 85., 20.),
        (true, false, 85., 20.),
        (false, true, 350., 16.),
    ] {
        for y in [false, true] {
            let n = if y { 48 } else { 38 };
            let ende = (n - 1) as f64 * 50.;
            lagen.push(Lage {
                oben,
                y,
                zusatz,
                n,
                d,
                rand: rand + if y { 45. } else { 0. },
                start: -ende,
                ende,
                einzug: [75.; 2],
            })
        }
    }
    let mut anschluss = BTreeMap::new();
    for o in &k.punkte {
        let pf = o.pfahl;
        anschluss.insert(
            o.id.clone(),
            Kopf {
                profil: if pf { [0.; 2] } else { [1200.; 2] },
                einstand: if pf { 40. } else { 0. },
                toleranz: if pf { 30. } else { 10. },
                d: if pf { 20. } else { 28. },
                n: if pf { 8 } else { 16 },
                r: if pf { 220. } else { 505. },
                grad: if pf { 22.5 } else { 11. },
                in_platte: 900.,
                aussen: 1100.,
                lb: 480.,
                schub: 120.,
                beleg: a.clone(),
                beta: if pf { 1.6 } else { 3. },
                vrand: 2.5,
                rund: vec![
                    Rund { a: 350., vrd: 0.65 },
                    Rund { a: 700., vrd: 0.55 },
                    Rund {
                        a: 1200.,
                        vrd: 0.48,
                    },
                ],
            },
        );
    }
    Detail {
        nummer: "PG-01-TEST".into(),
        index: "01".into(),
        norm: norm(&k.land).into(),
        quelle: a.clone(),
        guete: "C35/45 · B500 · synthetisch".into(),
        fck: 35.,
        fyk: 500.,
        gc: 1.5,
        gs: 1.15,
        acc: 0.85,
        fbd: 3.6,
        deckung: 60.,
        korn: 16.,
        licht: 25.,
        phi: 8.,
        asmin: 1500.,
        lb: 300.,
        rho: 7850.,
        nu: if k.land == "DE" { 1. } else { 0.86 },
        knoten: 0.75,
        strebe: 0.6,
        spalt: 0.25,
        grenze: 250.,
        band: 850.,
        strebenbreite: 500.,
        strebenhoehe: 250.,
        winkel: 20.,
        beleg: a,
        ebenen: [145.; 2],
        lagen,
        anschluss,
        schnitt: -1050.,
        massstab: 25.,
    }
}
#[test]
fn mittellast() {
    let mut p = Platte::default();
    p.kern.masse = [4000., 4000., 1200.];
    let mut f = Fall {
        name: "Hand".into(),
        gewicht: 0.,
        ..Default::default()
    };
    for (i, (x, y)) in [
        (0., 0.),
        (1000., 1000.),
        (-1000., 1000.),
        (-1000., -1000.),
        (1000., -1000.),
    ]
    .into_iter()
    .enumerate()
    {
        let id = i.to_string();
        p.kern.punkte.push(Ort {
            id: id.clone(),
            pfahl: i != 0,
            xy: [x, y],
            d: 600.,
        });
        f.last
            .insert(id, [0., 0., if i == 0 { -1000. } else { 250. }, 0., 0., 0.]);
    }
    p.detail.ebenen = [100.; 2];
    let mut t = Pruefung::default();
    nachweis::netz::loesen(&p, &f, &mut t).unwrap();
    let v = t
        .staebe
        .iter()
        .filter(|s| s.a[2] != s.b[2])
        .collect::<Vec<_>>();
    assert_eq!(v.len(), 4);
    assert!(v.iter().all(|q| nah(q.n, -250. * 3f64.sqrt())));
    let zug = t
        .staebe
        .iter()
        .filter(|s| s.n > 0. && s.a[0] * s.b[0] < 0.)
        .map(|s| s.n)
        .sum::<f64>();
    assert!(nah(zug, 500.));
}
#[test]
fn vergleich() {
    let Some(root) = std::env::var_os("REBAR_ABGLEICH") else {
        return;
    };
    let root = Path::new(&root).join("Bemessung/Pfahlgruppe");
    let mut alle = vec![];
    for land in ["DE", "AT"] {
        let p = Plan::neu();
        let bytes = std::fs::read(root.join(format!("Bericht-{land}.json"))).unwrap();
        let mut v = import::lesen(&p, &bytes).unwrap();
        let mut falsch: Value = serde_json::from_slice(&bytes).unwrap();
        falsch["pileFoundationDesign"]["foundations"][0]["cases"][0]["piles"][0]["forceXYZ"][2] =
            json!(-310.);
        assert!(import::lesen(&p, &serde_json::to_vec(&falsch).unwrap()).is_err());
        let b = &mut v.liste[0];
        assert_eq!(b.kern.land, land);
        b.detail = muster(&b.kern);
        b.stand = b.key(&p);
        let e = b.rechnen(&p).unwrap();
        assert!(e.fehler.is_empty(), "{land} {:?}", e.fehler);
        assert_eq!(e.pos.len(), 322);
        assert_eq!(e.faelle.len(), 10);
        assert!(e.offen.iter().any(|a| a.contains("Synthetische")));
        assert!(b.kern.faelle.iter().any(|f| f.last["P2"][2] < -100.));
        let mut bad = b.clone();
        bad.detail.lagen[0].rand = 130.;
        assert_ne!(bad.key(&p), bad.stand);
        let mut sub = Ergebnis::default();
        raum::bauen(&bad, &mut sub).unwrap();
        assert!(!sub.fehler.is_empty());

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
        let dir = std::env::temp_dir().join(format!("{}-PG-{land}", p.bezug.projekt_id));
        std::fs::create_dir(&dir).unwrap();
        let save = dir.join("Bewehrung.json");
        crate::entwurf::speichern(
            &save,
            &p,
            &crate::entwurf::Stand {
                pfahlkopf: Some(v.clone()),
                ..Default::default()
            },
        )
        .unwrap();
        let (p2, s) = crate::entwurf::lokal(&save).unwrap().unwrap();
        let v2 = s.pfahlkopf.unwrap();
        assert!(v2 == v);
        for ext in ["html", "json", "dxf", "csv"] {
            let path = dir.join(format!("Pfahlplan.{ext}"));
            ausgeben(&path, &p2, &v2).unwrap();
            let data = std::fs::read_to_string(path).unwrap();
            if ext != "json" {
                assert!(data.to_uppercase().contains("ENTWURF"));
            }
            for t in &e.pos {
                assert!(data.contains(&t.nr), "{} {ext}", t.nr)
            }
            if ext == "json" {
                let a: Value = serde_json::from_str(&data).unwrap();
                assert_eq!(a["designApproved"], false);
                assert_eq!(a["results"][0]["kg"], json!(e.kg))
            }
        }
        alle.push((dir, root.join(land).join("REBAR")))
    }
    if std::env::var("REBAR_PFAHL_BEISPIELE").as_deref() == Ok("1") {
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
