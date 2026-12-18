use super::*;
use crate::{
    fem,
    norm::{Aktion, Ansatz, Art},
    plan::Plan,
    system::{Lager, Last},
};
fn daten() -> Eingabe {
    Eingabe {
        land: "DE".into(),
        region: "Bayern".into(),
        norm: "DIN EN 1992-1-2:2010-12 + DIN EN 1992-1-2/NA:2010-12 + NA/A1:2015-09".into(),
        geltung: "Test".into(),
        ndp: "Test §5".into(),
        eta: 0.7,
        web: "WC".into(),
        zuschlag: Some(0.15),
        ..Default::default()
    }
}
fn schnitt() -> Nachweis {
    Nachweis {
        id: "Test".into(),
        typ: Balken,
        seiten: 3,
        b: 200.,
        h: 400.,
        fck: 30.,
        dichte: 2400.,
        zeit: 60,
        etk: true,
        oben_geschuetzt: true,
        anschluss: true,
        kalt: true,
        abplatzen: true,
        material: "Test".into(),
        detail: "Test".into(),
        konzept: "Test".into(),
        fall: "Ad".into(),
        referenz: "G".into(),
        brand: true,
        quelle: "Test".into(),
        fi: 60.,
        ed: 100.,
        as_kalt: 500.,
        gamma_s: 1.15,
        deckung: 20.,
        buegel: 8.,
        stahl: vec![Reihe {
            n: 2,
            x: 40.,
            y: 40.,
            teilung: 120.,
            d: 20.,
        }],
        ..Default::default()
    }
}
#[test]
fn ecke_und_durchlauf() {
    let mut e = daten();
    e.teile.push(schnitt());
    let r = |e: &Eingabe| {
        e.teile[0]
            .rechnung(e, &System::default(), "R", None)
            .unwrap()
    };
    let v = r(&e);
    assert_eq!(v["requirements"]["achse"], 30);
    assert_eq!(v["requirements"]["rand"], 40);
    assert_eq!(v["issues"], json!([]));
    e.teile[0].stahl[0].x = 39.;
    assert_ne!(r(&e)["issues"], json!([]));
    let n = &mut e.teile[0];
    n.typ = Durchlaufplatte;
    n.stahl[0].x = 50.;
    n.seiten = 1;
    n.zeit = 90;
    n.ei = true;
    n.raum = true;
    n.stuetzdetail = true;
    n.umlagerung = Some(15.);
    n.ly = 6.;
    n.kalt_laenge = [1.2, 0.6];
    n.weiter = [2.1, 1.8];
    n.oben = 800.;
    n.vorhanden = 800.;
    let v = r(&e);
    assert_eq!(v["issues"], json!([]), "{v}");
    e.teile[0].weiter[0] = 2.;
    assert_ne!(r(&e)["issues"], json!([]));
}
#[test]
fn tabellen() {
    let mut e = daten();
    let mut n = schnitt();
    n.typ = Wand;
    n.seiten = 2;
    assert_eq!(n.soll(&e, 3, 0.351, 8).unwrap().minimum, 220);
    n.typ = Stuetze;
    assert!(n.soll(&e, 5, 0.51, 8).is_err());
    n.b = 450.;
    n.h = 450.;
    assert_eq!(n.soll(&e, 2, 0.6, 4).unwrap().achse, 53);
    assert_eq!(n.soll(&e, 2, 0.6, 8).unwrap().achse, 40);
    n.typ = RippeFest;
    assert_eq!(n.soll(&e, 4, 0., 2).unwrap().flansch, 150);
    n.typ = Platte;
    n.seiten = 1;
    n.vier = true;
    n.lx = 3.;
    n.ly = 4.5;
    assert_eq!(n.soll(&e, 3, 0., 2).unwrap().achse, 20);
    n.ly = 4.6;
    assert_eq!(n.soll(&e, 3, 0., 2).unwrap().achse, 25);
    n.ly = 6.1;
    assert_eq!(n.soll(&e, 3, 0., 2).unwrap().achse, 40);
    e.land = "AT".into();
    e.region = "Tirol".into();
    e.teile.push(n);
    assert!(e.teile[0]
        .rechnung(&e, &System::default(), "R", None)
        .is_err());
    e.norm = "ÖNORM B 1992-1-2:2011-11-15".into();
    e.ndp = "Testannahme §5.2, keine nationale Vorgabe".into();
    e.teile[0].stand = e.teile[0].key(&e, "R");
    assert_eq!(
        e.teile[0]
            .rechnung(&e, &System::default(), "R", None)
            .unwrap()["criteriaMet"],
        true
    );
    e.eta = 0.5;
    assert_eq!(
        e.teile[0]
            .rechnung(&e, &System::default(), "R", None)
            .unwrap()["criteriaMet"],
        false
    );
}
#[test]
fn brandfall_und_revision() {
    let p = Plan::neu();
    let mut s = System {
        name: "Test".into(),
        revision: "F".into(),
        teilung: 1,
        pruefer: "Test".into(),
        ..Default::default()
    };
    for (x, id) in [(-1., "S1"), (1., "S2")] {
        let a = [x, 0., 0.];
        let b = [x, 0., 3.];
        s.teile.push(Körper {
            id: id.into(),
            rolle: Rolle::Tragend,
            punkte: Some([a, b]),
            versatz: Some([0.; 3]),
            gelenke: Some([false; 2]),
            b: 0.3,
            h: 0.3,
            e_gpa: 30.,
            nu: Some(0.2),
            material: "Test".into(),
            ..Default::default()
        });
        s.lager.push(Lager {
            ort: a,
            fix: [true; 6],
            ..Default::default()
        });
        for (k, v) in [("G", [0., 0., -100.]), ("Ad", [5., 0., 0.])] {
            s.lasten.push(Last {
                fall: k.into(),
                id: id.into(),
                punkt: Some(b),
                v,
                ..Default::default()
            });
        }
    }
    let mut n = Ansatz {
        country: "DE".into(),
        region: "Bayern".into(),
        basis: "DIN EN 1990:2010-12 + DIN EN 1990/NA:2010-12".into(),
        geltung: "Test".into(),
        generation: 1,
        probe: true,
        ..Default::default()
    };
    n.aktionen.insert(
        "G".into(),
        Aktion {
            art: Art::G,
            gamma: [1., 1.35],
            quelle: "Test".into(),
            kategorie: "G".into(),
            ..Default::default()
        },
    );
    n.aktionen.insert(
        "Ad".into(),
        Aktion {
            art: Art::Ad,
            unfall: Some(true),
            gamma: [0., 1.5],
            psi: Some([0.7, 0.6, 0.5]),
            alpha: 1.,
            quelle: "Test".into(),
            kategorie: "Ad".into(),
            ..Default::default()
        },
    );
    s.norm = Some(n);
    s.bestaetigt = s.stand(&p);
    let m = s.netz(&p).unwrap();
    let l = fem::rechnen(&m, false).unwrap();

    let mut n = schnitt();
    n.typ = Stuetze;
    n.objekt = "S1".into();
    n.fem = true;
    n.b = 300.;
    n.h = 300.;
    n.seiten = 4;
    n.fall = m
        .design
        .iter()
        .find(|k| k.kind == "ULS_ACC")
        .unwrap()
        .case
        .clone();
    n.laenge = 3.;
    n.ausgesteift = true;
    n.nrd = 500.;
    n.gleich = true;
    n.stahl[0].teilung = 220.;
    n.stahl.push(Reihe {
        y: 260.,
        ..n.stahl[0].clone()
    });
    let mut e = daten();
    n.stand = n.key(&e, &s.bestaetigt);
    e.teile.push(n);
    let mut e: Eingabe = serde_json::from_slice(&serde_json::to_vec(&e).unwrap()).unwrap();
    let v = ausgabe(&e, &s, &s.bestaetigt, &m, &l);
    let c = &v["checks"][0];
    assert_eq!(c["criteriaMet"], true, "{c}");
    assert!((c["fireEffect"].as_f64().unwrap() - 100.).abs() < 1e-6);
    if let Some(dir) = std::env::var_os("STRUCT_BETONBRAND_ORDNER") {
        for land in ["DE", "AT"] {
            let mut stand = crate::entwurf::Stand::neu(&p);
            stand.system = s.clone();
            let sys = &mut stand.system;
            sys.name = format!("Stahlbetonstützen · {land} · synthetischer Brandfall");
            sys.annahmen="Synthetische Prüfung am Kragstab. Außergewöhnliche mechanische Einwirkung am Stützenkopf. Keine bauaufsichtliche Geltung.".into();
            let mut brand = e.clone();
            if land == "AT" {
                let norm = sys.norm.as_mut().unwrap();
                norm.country = "AT".into();
                norm.region = "Tirol".into();
                norm.basis = "ÖNORM EN 1990:2013-03-15 + ÖNORM B 1990-1:2013-01-01 · Test".into();
                brand.land = "AT".into();
                brand.region = "Tirol".into();
                brand.norm = "ÖNORM EN 1992-1-2 und ÖNORM B 1992-1-2:2011-11-15 · Test".into();
                brand.emax = 0.15;
                brand.web.clear();
                brand.zuschlag = None;
                brand.ndp =
                    "Synthetische Prüfwerte für den Rechenvergleich, keine nationalen Parameter."
                        .into();
            }
            sys.bestaetigt = sys.stand(&p);
            let mut zweite = brand.teile[0].clone();
            zweite.id = "Stütze B".into();
            zweite.objekt = "S2".into();
            brand.teile[0].id = "Stütze A".into();
            brand.teile.push(zweite);
            for i in 0..brand.teile.len() {
                brand.teile[i].stand = brand.teile[i].key(&brand, &sys.bestaetigt);
            }
            stand.betonbrand = Some(brand);
            let d = crate::arbeit::erneut(&p, &stand).unwrap();
            for q in d["concreteFireDesign"]["checks"].as_array().unwrap() {
                assert!(q["blocked"].is_null(), "{q}");
                assert!((q["fireEffect"].as_f64().unwrap() - 100.).abs() < 1e-6);
            }
            let dest = std::path::Path::new(&dir).join(format!("Betonbrand-{land}.json"));
            if !dest.exists() {
                crate::entwurf::speichern(&dest, &p, &stand).unwrap();
                assert_eq!(crate::entwurf::lesen(&dest, &p).unwrap(), stand);
            }
        }
    }
    assert_eq!(
        ausgabe(&e, &s, "neu", &m, &l)["checks"][0]["criteriaMet"],
        false
    );
    let mut sicht = Sicht::default();
    let mut eingabe = Some(e.clone());
    let ctx = eframe::egui::Context::default();
    crate::design::style(&ctx);
    for (w, h) in [(720., 620.), (1280., 720.), (1440., 900.)] {
        use eframe::egui::*;
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, h))),
                ..Default::default()
            },
            |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    ScrollArea::vertical().show(ui, |ui| {
                        sicht.zeigen(ui, &s, &mut eingabe, &s.bestaetigt, Some((&m, &l)))
                    });
                });
            },
        );
    }
    assert_eq!(eingabe, Some(e.clone()));
    e.teile[0].fall = "G".into();
    assert!(ausgabe(&e, &s, &s.bestaetigt, &m, &l)["checks"][0]["blocked"].is_string());
}
