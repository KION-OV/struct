use super::*;
fn beispiel(wand: bool) -> (Feld, geometrie::Verlegung, Eingabe) {
    let land = if wand { "AT" } else { "DE" };
    let mut f = Feld {
        id: "Testfeld".into(),
        land: land.into(),
        region: if wand { "Tirol" } else { "Bayern" }.into(),
        dicke_mm: 350.,
        dichte: 7850.,
        stahl: "Test B500".into(),
        eingabe: ec2::pruefeingabe(land, wand),
        lagerlaenge_mm: Some(6000.),
        ringe_mm: vec![
            vec![[0., 0.], [2082., 0.], [2082., 2082.], [0., 2082.]],
            vec![[980., 980.], [1102., 980.], [1102., 1102.], [980., 1102.]],
        ],
        ..Default::default()
    };
    if wand {
        f.achsen = [[1., 0., 0.], [0., 0., 1.], [0., -1., 0.]];
    }
    let l = ec2::lagen(&f.eingabe, f.dicke_mm).unwrap();
    let plan = geometrie::verlegen(&f, l).unwrap();
    let mut v = Eingabe {
        norm: "Prüfannahme Generation 1".into(),
        generation: 1,
        land: land.into(),
        quelle: "Test <Quelle>".into(),
        sigma: 100.,
        fbd: 2.,
        lbd: 150.,
        rolle_faktor: 4.,
        streifen: 250.,
        ..Default::default()
    };
    for nr in 0..4 {
        for plus in [false, true] {
            let z = if nr % 2 == 0 { 40. } else { 52. };
            v.gruppen.push(Gruppe {
                form: L.into(),
                ring: 1,
                nr,
                d: 10.,
                versatz: 126.5,
                von: -210.,
                bis: 332.,
                unten: if plus { 350. - z } else { z },
                anzahl: 1,
                ..Default::default()
            });
        }
    }
    v.stand = stand(&v, &f, &plan);
    (f, plan, v)
}
#[test]
fn umlenkung_und_revision() {
    for wand in [false, true] {
        let (f, p, v) = beispiel(wand);
        let mut v: Eingabe = serde_json::from_slice(&serde_json::to_vec(&v).unwrap()).unwrap();
        let e = rechnen(&v, &f, &p).unwrap();
        assert!(e.fehler.is_empty(), "{:?}", e.fehler);
        assert_eq!(e.staebe.len(), 8);
        assert_eq!(
            e.hinweise
                .iter()
                .filter(|x| x.contains("1 unterbrochene"))
                .count(),
            4
        );
        assert!((e.kg - 8. * PI * 25. * 542. * 7850. * 1e-9).abs() < 1e-8);
        let html = bericht(&e);
        assert!(html.contains("&lt;Quelle&gt;") && !html.contains("<Quelle>"));
        if wand {
            assert!((e.staebe[0].punkte_m[0][2] - 0.8535).abs() < 1e-7);
        }
        v.gruppen.pop();
        assert!(rechnen(&v, &f, &p).is_err());
        v.stand = stand(&v, &f, &p);
        assert_eq!(rechnen(&v, &f, &p).unwrap().fehler.len(), 1);
        v.gruppen.push(v.gruppen[0].clone());
        v.stand = stand(&v, &f, &p);
        assert!(rechnen(&v, &f, &p).unwrap_err().contains("Kollision"));
    }
}
#[test]
fn bogen_kante_und_ecke() {
    let (f, p, mut v) = beispiel(false);
    v.kanten.push(Kante {
        ring: 0,
        nr: 0,
        art: NAH.into(),
        beleg: "Synthetische Kante".into(),
        teilung: 180.,
        as_seite: 70.,
    });
    v.gruppen.push(Gruppe {
        form: U.into(),
        d: 10.,
        versatz: 90.,
        von: 91.,
        bis: 1991.,
        unten: 100.,
        oben: 100.,
        rolle: 40.,
        schenkel: 200.,
        anzahl: 20,
        ..Default::default()
    });
    for z in [138., 212.] {
        v.gruppen.push(Gruppe {
            form: L.into(),
            d: 10.,
            versatz: 150.,
            von: 50.,
            bis: 2032.,
            unten: z,
            anzahl: 1,
            ..Default::default()
        });
    }
    v.gruppen.push(Gruppe {
        ring: 1,
        nr: 0,
        form: E.into(),
        d: 10.,
        versatz: 120.,
        von: -200.,
        bis: 200.,
        unten: 175.,
        anzahl: 1,
        ..Default::default()
    });
    v.stand = stand(&v, &f, &p);
    let e = rechnen(&v, &f, &p).unwrap();
    assert!(e.fehler.is_empty(), "{:?}", e.fehler);
    assert_eq!(e.staebe.len(), 31);
    let u = &e.staebe[8];
    assert!((u.mm - (500. + PI * 25.)).abs() < 1e-7);
    assert_eq!(u.punkte_m.len(), u.lokal_mm.len());
    assert!(u.punkte_m.len() > 20);
    v.gruppen[8].anzahl = 19;
    v.stand = stand(&v, &f, &p);
    assert!(rechnen(&v, &f, &p)
        .unwrap()
        .fehler
        .iter()
        .any(|m| m.contains("100.0")));
    v.gruppen[8].rolle = 39.;
    v.stand = stand(&v, &f, &p);
    assert!(rechnen(&v, &f, &p).is_err());
}
#[test]
fn editor() {
    let (f, p, v) = beispiel(false);
    let mut q = Some(v.clone());
    let e = rechnen(&v, &f, &p).unwrap();
    for (x, y) in [(1440., 900.), (1280., 720.), (720., 620.)] {
        let ctx = egui::Context::default();
        let screen_rect = Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(x, y),
        ));
        let out = ctx.run(
            egui::RawInput {
                screen_rect,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        zeigen(ui, &mut q, &f, &p);
                        anzeigen(ui, &e);
                    });
                });
            },
        );
        assert!(!out.shapes.is_empty());
        assert_eq!(q.as_ref(), Some(&v));
    }
}
