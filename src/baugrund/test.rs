use super::*;
use crate::{
    bilanz::Rolle,
    entwurf::{self, Stand},
    fem,
    gruendung::Fall,
    norm::{Aktion, Ansatz, Art},
    plan::Plan,
    system::{Körper, Lager, Last},
};
const TEST: &str = "Rein synthetische Prüfannahme · keine Projektgeltung";
fn probe(land: &str, region: &str) -> (Plan, Stand) {
    let id = format!("struct-local-baugrund-{land}");
    let p = Plan::lokaler_stand(crate::plan::Bezug {
        digest: hash(&id),
        projekt_id: id,
        revision: "Lokal".into(),
        beispiel: false,
    });
    let mut ab = Stand::neu(&p);
    let s = &mut ab.system;
    s.name = format!("EC7 · Softwaretest {land}");
    s.revision = "Test 1".into();
    s.pruefer = "Softwaretest".into();
    s.teilung = 1;
    s.annahmen="Zwei lotrechte Einzelstützen mit gleichzeitigen Kopflasten. Fundamente, Boden und Wasser ausschließlich im Gründungsmodell.".into();
    for (x, id, g) in [(0., "S1", 400.), (4., "S2", 200.)] {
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
            material: "C30/37".into(),
            ..Default::default()
        });
        s.lager.push(Lager {
            ort: a,
            fix: [true; 6],
            ..Default::default()
        });
        for (fall, z) in [("G", g), ("Q", 100.)] {
            s.lasten.push(Last {
                fall: fall.into(),
                id: id.into(),
                punkt: Some(b),
                v: [0., 0., -z],
                ..Default::default()
            });
        }
    }
    let de = land == "DE";
    let mut n = Ansatz {
        country: land.into(),
        region: region.into(),
        basis: if de {
            "DIN EN 1990:2010-12 + DIN EN 1990/NA:2010-12"
        } else {
            "ÖNORM EN 1990:2013-03-15 + ÖNORM B 1990-1:2013-01-01"
        }
        .into(),
        geltung: TEST.into(),
        generation: 1,
        probe: true,
        ..Default::default()
    };
    n.aktionen.insert(
        "G".into(),
        Aktion {
            art: Art::G,
            gamma: [1., 1.35],
            quelle: TEST.into(),
            kategorie: "G".into(),
            ..Default::default()
        },
    );
    n.aktionen.insert(
        "Q".into(),
        Aktion {
            art: Art::Q,
            gamma: [0., 1.5],
            psi: Some([0.7, 0.5, 0.3]),
            alpha: 1.,
            quelle: TEST.into(),
            kategorie: "A".into(),
            ..Default::default()
        },
    );
    s.norm = Some(n);
    s.bestaetigt = s.stand(&p);
    let m = s.netz(&p).unwrap();
    let fall = m
        .design
        .iter()
        .find(|k| k.kind == "SLS_CHAR" && k.factors.get("Q") == Some(&1.))
        .unwrap()
        .case
        .clone();
    let mut g = Basis {
        land: land.into(),
        region: region.into(),
        ausgabe: if de {
            "DIN EN 1997-1/NA:2010-12 + DIN 1054:2021-04"
        } else {
            "ÖNORM B 1997-1-1:2021-06-01 + ÖNORM B 1997-1-2:2021-08-15"
        }
        .into(),
        geltung: TEST.into(),
        fundamente: vec![],
    };
    for (name, x) in [("F1", 0.), ("F2", 4.)] {
        let i = *m.lager.iter().find(|&&i| m.punkte[i][0] == x).unwrap();
        let f = Fundament {
            id: name.into(),
            ort: [x, 0., -1.],
            bx: 2.,
            by: 2.,
            dicke: 0.5,
            tiefe: 1.,
            beton: 24.,
            erde: 18.,
            satt: 20.,
            wasser: 10.,
            gutachten: TEST.into(),
            annahmen: s.annahmen.clone(),
            oberbau_allein: true,
            knoten: std::collections::BTreeMap::from([(i, m.punkte[i])]),
            bindung: s.bestaetigt.clone(),
            faelle: vec![Fall {
                name: "Nutzung".into(),
                art: ArtFall::Charakteristisch,
                situation: TEST.into(),
                quelle: TEST.into(),
                bezug: Bezug::Lauf,
                fall: fall.clone(),
                gw: Some(0.5),
                ks: 30000.,
                s_limit: 20.,
                neigung_limit: 0.002,
                kontakt_min: 1.,
                ..Default::default()
            }],
            ..Default::default()
        };
        g.fundamente.push(f)
    }
    for i in 0..2 {
        g.fundamente[i].stand = g.fundamente[i].schluessel(&g, &s.bestaetigt)
    }
    let mut v=Eingabe{gutachten:"Testprofil A · synthetisch, kein Gutachten".into(),regel:format!("{} · EN 1997-1 §2.4, §6, §10 · Testfaktoren",g.ausgabe),freigabe:TEST.into(),modell:"Test A · gleichzeitiger Aushub unter Wasser, unveränderter Spiegel je Bauzustand. Zwei Schichten über steifer Basis. Keine Konsolidationsprognose. HYD separater Austritt an der Baugrubensohle.".into(),interaktion:true,grenzen:[25.,10.,0.002],..Default::default()};
    for (name, dicke, es, k) in [("Sand A", 2., 20000., 1e-4), ("Sand B", 2., 30000., 1e-4)] {
        v.schichten.push(Schicht {
            name: name.into(),
            dicke,
            es,
            ew: 2. * es,
            satt: 20.,
            k,
            quelle: TEST.into(),
        })
    }
    for (name, ab_aushub) in [("Vor Aushub", false), ("Ab Aushub", true)] {
        v.zustaende.push(Zustand {
            name: name.into(),
            fall: fall.clone(),
            ab_aushub,
            quelle: TEST.into(),
        })
    }
    v.wasser.push(Wasser {
        name: "Wasserprobe".into(),
        quelle: TEST.into(),
        upl: true,
        hyd: true,
        pegel: Some(0.),
        oben: Some(-1.),
        unten: Some(1.),
        g: [1.1, 0.9, 0.9],
        h: [1.2, 0.8],
        widerstand: Some(0.),
        ..Default::default()
    });
    v.stand = key(&v, &g, &s.bestaetigt);
    ab.gruendung = Some(g);
    ab.baugrund = Some(v);
    (p, ab)
}
fn nah(x: &Value, y: f64) {
    assert!((x.as_f64().unwrap() - y).abs() < 1e-6, "{x} ≠ {y}")
}
#[test]
fn schichten_und_wasser() {
    for (land, region) in [("DE", "Bayern"), ("AT", "Tirol")] {
        let (p, ab) = probe(land, region);
        let root = std::env::temp_dir().join(Plan::neu().bezug.projekt_id);
        std::fs::create_dir(&root).unwrap();
        let name = format!("Baugrund-{land}.json");
        let datei = root.join(&name);
        entwurf::speichern(&datei, &p, &ab).unwrap();
        let ab = entwurf::lesen(&datei, &p).unwrap();
        let s = &ab.system;
        let run = &s.bestaetigt;
        assert_eq!(&s.stand(&p), run);
        let g = ab.gruendung.as_ref().unwrap();
        let mut v = ab.baugrund.clone().unwrap();
        let m = s.netz(&p).unwrap();
        let l = fem::rechnen(&m, false).unwrap();
        let r = ausgabe(&v, s, run, &m, &l, Some(g));
        assert_eq!(r["reviewCurrent"], true, "{r}");
        let a = &r["result"]["cases"];
        nah(&a[0]["pressures"][0]["netKPa"], 127.);
        nah(&a[0]["pressures"][1]["netKPa"], 77.);
        nah(&a[0]["pairs"][0]["distanceM"], 4.);
        nah(&a[2]["footings"][0]["VdstKN"], 44.);
        nah(&a[2]["footings"][0]["GstbKN"], 0.9 * 488.);
        nah(&a[3]["ratio"], 0.75);
        let mm = |i: usize, j: usize| a[i]["footings"][j]["settlementMm"].as_f64().unwrap();
        assert!(mm(1, 0) > mm(0, 0) && mm(0, 0) > mm(0, 1));
        nah(&a[0]["pairs"][0]["beta"], (mm(0, 0) - mm(0, 1)) / 4000.);
        // Unabhängige Tiefenintegration 0..4 m: Boussinesq-Punktlast zuerst
        // über z integrieren, regulären Rest per Mittelpunktregel über das Quadrat.
        let mut integral = 8. * 1_f64.asinh() / std::f64::consts::PI;
        for i in 0..400 {
            for j in 0..400 {
                let r2 = ((i as f64 + 0.5) / 400.).powi(2) + ((j as f64 + 0.5) / 400.).powi(2);
                let r = (16. + r2).sqrt();
                integral += 4. * (-3. / r + r2 / r.powi(3)) / (std::f64::consts::TAU * 400. * 400.);
            }
        }
        let sch = &a[0]["footings"][0]["layers"];
        let selbst = |i: usize| sch[i]["sources"][0]["influence"].as_f64().unwrap();
        assert!((2. * (selbst(0) + selbst(1)) - integral).abs() < 1e-6);
        let mut sicht = Sicht::default();
        let mut eing = Some(v.clone());
        use eframe::egui::*;
        let ctx = Context::default();
        crate::design::style(&ctx);
        for (w, h) in [(720., 620.), (1280., 720.), (1440., 900.)] {
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, h))),
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |ui| {
                        ScrollArea::vertical().show(ui, |ui| {
                            sicht.zeigen(ui, s, &mut eing, run, Some((&m, &l)), Some(g))
                        });
                    });
                },
            );
        }
        assert_eq!(eing, Some(v.clone()));
        v.interaktion = false;
        assert_eq!(ausgabe(&v, s, run, &m, &l, Some(g))["reviewCurrent"], false);
        let x = rechnen(&v, g, s, run, &m, &l).unwrap();
        assert!(
            x["cases"][0]["footings"][0]["settlementMm"]
                .as_f64()
                .unwrap()
                < mm(0, 0)
        );
        v.wasser[0].unten = Some(3.);
        assert_eq!(rechnen(&v, g, s, run, &m, &l).unwrap()["exceeded"], true);
        v.schichten[0].k = 0.;
        assert_eq!(
            rechnen(&v, g, s, run, &m, &l).unwrap()["blockedCases"],
            true
        );
        println!(
            "{land} · {} und {} mm · β {}",
            mm(0, 0),
            mm(0, 1),
            a[0]["pairs"][0]["beta"]
        );
        if let Some(dir) = std::env::var_os("STRUCT_BAUGRUND_ORDNER") {
            let path = std::path::Path::new(&dir).join(name);
            use std::io::Write;
            assert!(path.is_absolute());
            if !path.exists() {
                std::fs::OpenOptions::new()
                    .create_new(true)
                    .write(true)
                    .open(&path)
                    .unwrap()
                    .write_all(&std::fs::read(datei).unwrap())
                    .unwrap();
            }
            let projekt = entwurf::lokal(&path).unwrap();
            assert_eq!(entwurf::lesen(&path, &projekt).unwrap(), ab);
        }
    }
}
