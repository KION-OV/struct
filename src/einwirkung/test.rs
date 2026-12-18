use super::*;
use crate::{
    norm::Ansatz,
    system::{Last, System},
};
#[test]
fn katalog_bis_fallbildung() {
    let basis = "DIN EN 1990:2010-12 + DIN EN 1990/NA:2010-12";
    let mut n = Ansatz {
        country: "DE".into(),
        region: "Bayern".into(),
        basis: basis.into(),
        generation: 1,
        probe: true,
        equ: true,
        geltung: "Synthetische Prüfung".into(),
        ..Default::default()
    };
    let mut s = System::default();
    let alt = Aktion::default();
    let muster = Wahl {
        rc: 2,
        datum: "2026-12-18".into(),
        regel: "Rechenprobe".into(),
        beleg: "Test · Lastmodell 1".into(),
        pruefung: true,
        ..Default::default()
    };
    for (id, code, wert) in [("G", "G", "4"), ("Büro", "B1", ""), ("S", "S", "1,5")] {
        let mut w = Wahl {
            code: code.into(),
            wert: wert.into(),
            ..muster.clone()
        };
        match id {
            "G" => w.bezug = "kN/m²".into(),
            "Büro" => {
                w.reduktion = 1;
                w.bezug = "50".into();
            }
            "S" => w.hoehe = "1000".into(),
            _ => unreachable!(),
        }
        let p = w.vorbereiten(id, "DE", "Bayern", basis, &alt).unwrap();
        assert_eq!(alt, Aktion::default());
        let a: Aktion = serde_json::from_slice(&serde_json::to_vec(&p.aktion).unwrap()).unwrap();
        assert_eq!(lesen(&a).unwrap(), w);
        pruefen(id, "DE", "Bayern", basis, &a).unwrap();
        assert!(pruefen(id, "DE", "Berlin", basis, &a).is_err());
        if id == "S" {
            assert_eq!(a.psi, Some([0.5, 0.2, 0.]));
            w.hoehe = "1000,1".into();
            assert_eq!(
                w.vorbereiten(id, "DE", "Bayern", basis, &alt)
                    .unwrap()
                    .aktion
                    .psi,
                Some([0.7, 0.5, 0.2])
            );
        }
        if id == "Büro" {
            assert_eq!(a.alpha, 0.7);
            assert_eq!(p.k, 2.);
            let mut b = a.clone();
            b.alpha = 1.;
            assert!(pruefen(id, "DE", "Bayern", basis, &b).is_err());
        }
        n.aktionen.insert(id.into(), a);
        s.lasten.push(Last {
            fall: id.into(),
            ..Default::default()
        });
    }
    let faelle = n.bilden(&s).unwrap();
    assert!(faelle.iter().any(|a| a.kind == "ULS_STR"
        && a.leading.as_deref() == Some("Büro")
        && a.factors.get("G") == Some(&1.35)
        && a.factors.get("S") == Some(&0.75)
        && (a.factors["Büro"] - 1.05).abs() < 1e-8));
    let f = Wahl {
        code: "F1".into(),
        flaeche: "100".into(),
        ..muster.clone()
    };
    assert!((f.vorbereiten("F", "DE", "Bayern", basis, &alt).unwrap().k - 2.55).abs() < 1e-9);
    let at = "ÖNORM EN 1990:2013-03-15 + ÖNORM B 1990-1:2013-01-01";
    let mut w = Wahl {
        code: "B".into(),
        ..muster
    };
    assert!(liste(false)
        .iter()
        .all(|z| z.q.is_none() && z.punkt.is_none()));
    assert!(w.vorbereiten("Q", "AT", "Tirol", at, &alt).is_err());
    w.beleg = "ÖNORM B 1991-1-1:2020-12-01 · Testwerte".into();
    w.abschnitt = format!("{AT} · Rechenprobe");
    w.hinweis = "Synthetische Werte".into();
    w.klasse = "B Test".into();
    w.wert = "3,2".into();
    w.gamma[1] = "1,42".into();
    w.alpha = "1".into();
    w.psi = ["0,6".into(), "0,4".into(), "0,2".into()];
    let p = w.vorbereiten("Q", "AT", "Tirol", at, &alt).unwrap();
    assert_eq!(p.aktion.gamma, [0., 1.42]);
    assert!(p.aktion.quelle.contains("Projektwerte") && !p.aktion.quelle.contains("DIN EN"));
    let ctx = eframe::egui::Context::default();
    crate::design::style(&ctx);
    let mut v = n.aktionen["Büro"].clone();
    for (w, h) in [(720., 620.), (1280., 720.), (1440., 900.)] {
        use eframe::egui::*;
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, h))),
                ..Default::default()
            },
            |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    ui.memory_mut(|m| m.set_everything_is_visible(true));
                    ScrollArea::vertical()
                        .show(ui, |ui| zeigen(ui, "Büro", "DE", "Bayern", basis, &mut v));
                });
            },
        );
    }
    assert_eq!(v, n.aktionen["Büro"]);
}
