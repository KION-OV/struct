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
        ausgabe: "EC2 8.7 · synthetische Eingabe".into(),
        stahl: "B500 Test".into(),
        fyk: "500".into(),
        gs: "1,15".into(),
        gc: "1,5".into(),
        alpha_ct: "1".into(),
        at_limit: "250".into(),
        at_rolle: "4".into(),
        stoesse: vec![Satz {
            links: "L3".into(),
            rechts: "L5".into(),
            art: ZUG.into(),
            beleg: "Testansatz aus Längsbewehrung".into(),
            herkunft: "Extern".into(),
            kombi: "TEST-STR".into(),
            sigma: "180".into(),
            verbund: "gut".into(),
            zone: "Testlage im unteren Gurt".into(),
            zugelassen: true,
            alpha_at: "1,5".into(),
            anteil_at: "50".into(),
            min_at: "350".into(),
            quer_at: "150".into(),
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
fn stossbereich_anteile() {
    assert_eq!(alpha_de(true, 14, 33.), 1.2);
    assert_eq!(alpha_de(true, 16, 33.), 1.4);
    assert_eq!(alpha_de(true, 16, 100. / 3.), 2.);
    assert_eq!(alpha_de(false, 28, 100.), 1.);
    let s = |x: i32| Verbindung {
        links: "a".into(),
        rechts: "b".into(),
        von: x,
        bis: x + 600,
        uebergang: x + 300,
        soll: 0,
        nachweis: String::new(),
        anteil_prozent: None,
        erforderlich_mm: None,
        licht: 0.,
        max: 0,
    };
    assert!(!versetzt(&s(0), &s(779)));
    assert!(versetzt(&s(0), &s(780)));
}
#[test]
fn stossbereich_projekt() {
    for de in [true, false] {
        let (bl, f, e) = fall(de);
        let mut e: Eingabe = serde_json::from_slice(&serde_json::to_vec(&e).unwrap()).unwrap();
        let b = auswerten(&e, &bl, &f);
        assert!(b.fehler.is_empty(), "{:?}", b.fehler);
        assert!(b.vergleich.iter().any(|m| m.contains("ρ = 50.000 %")));
        assert!(b.vergleich.iter().any(|m| m.contains("lb,rqd 210.00")
            && m.contains(if de { "α6 1.4000" } else { "α6 1.5000" })));
        assert!(
            b.vergleich
                .iter()
                .any(|m| m.contains("ΣAst A 235.62 + B 235.62")),
            "{:?}",
            b.vergleich
        );
        e.stoesse[0].sigma = "500".into();
        assert!(auswerten(&e, &bl, &f)
            .fehler
            .iter()
            .any(|m| m.contains("Neu bestätigen")));
        e.stand = stand(&e, &bl, &f, &f.entwurf);
        assert!(auswerten(&e, &bl, &f)
            .fehler
            .iter()
            .any(|m| m.contains("|σsd|")));
        e.stoesse[0].sigma = "180".into();
        e.stoesse[0].art = DRUCK.into();
        e.stand = stand(&e, &bl, &f, &f.entwurf);
        assert_eq!(
            auswerten(&e, &bl, &f)
                .fehler
                .iter()
                .filter(|m| m.contains("äußerer Bügel"))
                .count(),
            2
        );
    }
}
#[test]
fn stossbereich_dialog() {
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
