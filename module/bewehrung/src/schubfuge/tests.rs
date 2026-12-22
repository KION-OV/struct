use super::*;
fn fall(de: bool) -> (Blatt, Feld, Eingabe) {
    let (_, mut stand_beispiel) =
        crate::entwurf::lokal(std::path::Path::new("beispiele/Laengsbewehrung.json"))
            .unwrap()
            .unwrap();
    let mut f = stand_beispiel.fach.feld.take().unwrap();
    let mut bl = stand_beispiel.blatt;
    bl.land = if de { "DE" } else { "AT" }.into();
    bl.bundesland = if de { "Bayern" } else { "Tirol" }.into();
    bl.grundlage = "EC2 Generation 1 · Teststand".into();
    let l = f.laengs.as_mut().unwrap();
    l.verbund.land = bl.land.clone();
    l.bestaetigung = l.hash(&f.quelle);
    let mut e = Eingabe {
        profil: if de { DE } else { AT }.into(),
        quelle: "Synthetische Prüfannahmen".into(),
        stahl: "Teststahl".into(),
        fyk: "500".into(),
        gs: "1,15".into(),
        gc: "1,5".into(),
        acc: "1".into(),
        act: "1".into(),
        zonen: vec![Zone {
            name: "Test".into(),
            von: "400".into(),
            bis: "1800".into(),
            oben: "270".into(),
            beton: "C35/45".into(),
            art: "Rau".into(),
            beleg: "Testmessung".into(),
            f5: Some(false),
            sand: "1,5".into(),
            c: "0,4".into(),
            mu: "0,7".into(),
            nu: "0,5".into(),
            anker: ANKER[0].into(),
            lo: "200".into(),
            lu: "200".into(),
            anteil: "100".into(),
            sx: "200".into(),
            sy: "240".into(),
            minimum: "0".into(),
            detail: "Prüfannahme Anker".into(),
            faelle: vec![Last {
                name: "H1".into(),
                quelle: "Testlast".into(),
                art: LAST[0].into(),
                v: "150".into(),
                beta: "0,8".into(),
                z: "400".into(),
                sigma: "0".into(),
                zuschlag: "0".into(),
                ..Default::default()
            }],
            ..Default::default()
        }],
        stand: String::new(),
    };
    e.stand = stand(&e, &bl, &f, &f.entwurf);
    (bl, f, e)
}
fn auswerten(e: &Eingabe, bl: &Blatt, f: &Feld) -> Bericht {
    let mut b = Bericht::default();
    pruefen(e, bl, f, &f.entwurf, &f.layout(&f.entwurf).unwrap(), &mut b);
    b
}
#[test]
fn abschnitt_und_revision() {
    for de in [true, false] {
        let (bl, f, e) = fall(de);
        let mut e: Eingabe = serde_json::from_slice(&serde_json::to_vec(&e).unwrap()).unwrap();
        let b = auswerten(&e, &bl, &f);
        assert!(b.fehler.is_empty(), "{:?}", b.zeilen());
        assert!(b.vergleich.iter().any(|t| t.contains("785.40 mm²/m")));
        assert!(
            b.vergleich.iter().any(|t| t.contains("1.00000 MPa")
                && t.contains(if de { "1.25011 MPa" } else { "1.33011 MPa" })),
            "{:?}",
            b.zeilen()
        );
        e.zonen[0].faelle[0].art = LAST[1].into();
        let b = auswerten(&e, &bl, &f);
        assert!(b.fehler.iter().any(|s| s.contains("neu zuordnen")));
        assert!(b.fehler.iter().any(|s| s.contains("Anschlussdefizit")));
        assert!(b.vergleich.iter().any(|s| s.contains("vRdi 0.79678")));
    }
}
#[test]
fn anker_und_rauigkeit() {
    let (bl, f, mut e) = fall(true);
    e.zonen[0].lo = "250".into();
    let b = auswerten(&e, &bl, &f);
    assert!(b.fehler.iter().any(|s| s.contains("Keine ausreichend")));
    e.zonen[0].anker = ANKER[1].into();
    e.stand = stand(&e, &bl, &f, &f.entwurf);
    assert!(auswerten(&e, &bl, &f).fehler.is_empty());
    e.zonen[0].sand = "1.49".into();
    assert!(e.zonen[0].rau(true).is_err());
    e.zonen[0].art = "Sehr glatt".into();
    e.zonen[0].faelle[0].sigma = "2".into();
    e.stand = stand(&e, &bl, &f, &f.entwurf);
    assert!(auswerten(&e, &bl, &f).fehler.is_empty());
    e.zonen[0].faelle[0].sigma = "10,2".into();
    assert!(auswerten(&e, &bl, &f)
        .fehler
        .iter()
        .any(|m| m.contains("σn")));
}
#[test]
fn schubfuge_dialog() {
    let (bl, f, v) = fall(true);
    let mut e = Some(v.clone());
    for (x, y) in [(1440., 900.), (1280., 720.), (720., 620.)] {
        let ctx = egui::Context::default();
        ctx.style_mut(|s| s.animation_time = 0.);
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
                ctx.memory_mut(|m| m.set_everything_is_visible(true));
                egui::CentralPanel::default().show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| zeigen(ui, &mut e, &bl, &f));
                });
            },
        );
        assert!(!out.shapes.is_empty());
        assert_eq!(e.as_ref(), Some(&v));
    }
}

#[test]
fn gemeinsamer_bericht_wenn_vorhanden() {
    let Some(root) = std::env::var_os("REBAR_ABGLEICH") else {
        return;
    };
    for land in ["DE", "AT"] {
        let ordner = std::path::PathBuf::from(&root).join("Bemessung").join(land);
        if !ordner.join("Bewehrung.json").exists() {
            continue;
        }
        let p = crate::plan::Plan::oeffnen(
            &ordner.join("Traeger.kplan"),
            &std::sync::atomic::AtomicBool::new(false),
        )
        .unwrap();
        let mut s = crate::entwurf::lesen(&ordner.join("Bewehrung.json"), &p).unwrap();
        let mut f = s.fach.feld.take().unwrap();
        let namen = kombis(&f, &s.blatt).unwrap();
        assert!(namen.iter().any(|s| s == "ULS_STR-008"));
        let (v, _) = referenz(&f, "ULS_STR-008", 0, f.quelle.laenge()).unwrap();
        assert!(v > 0.);
        f.quelle.plan.revision_digest = Some("f".repeat(64));
        assert!(kombis(&f, &s.blatt).is_err());
    }
}
