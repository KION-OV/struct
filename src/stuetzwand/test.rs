use super::*;
use crate::{
    entwurf::{self, Stand},
    fem,
    norm::Art,
    norm::{Aktion, Ansatz},
    plan::Plan,
    system::{Kombination, Lager},
};
const TEST: &str = "Rein synthetische Prüfannahme · keine Projektgeltung";
fn probe(land: &str, region: &str) -> (Plan, Stand) {
    let id = format!("struct-local-stuetzwand-{land}");
    let p = Plan::lokaler_stand(crate::plan::Bezug {
        digest: crate::system::hash(&id),
        projekt_id: id,
        revision: "Lokal".into(),
        beispiel: false,
    });
    let mut ab = Stand::neu(&p);
    let s = &mut ab.system;
    s.name = format!("EC7 · Softwaretest {land}");
    s.revision = "Test 1".into();
    s.pruefer = "Softwaretest".into();

    s.teilung = 3;
    s.annahmen = format!(
        "{TEST} · Hinterfüllung in +Y, horizontal gehalten an den Achsenenden, Bettung linear"
    );
    let v = Eingabe {
        hyd: vec![Saeule {
            beleg: TEST.into(),
            hoehe: 2.,
            satt: 21.,
            differenz: 0.6,
            dest: 1.35,
            stb: 0.9,
        }],
        wand: "SW-01".into(),
        sohle: "F-01".into(),
        ursprung: [0.; 3],
        winkel: if land == "AT" { 30. } else { 0. },
        laenge: 4.,
        vorn: 1.2,
        hinten: 2.,
        profil: [(0.7, 18.), (1.3, 19.)]
            .map(|(d, feucht)| Schicht {
                d,
                feucht,
                satt: 21.,
                phi: 30.,
                k0: 0.5,
                quelle: TEST.into(),
            })
            .to_vec(),
        front: 0.4,
        aktiv: land == "DE",
        passiv: 0.,
        q: 5.,
        wasser: [0.4, 1.2],
        gw: 10.,
        land: land.into(),
        region: region.into(),
        regel: format!("{TEST} {land} EC7 §6/9"),
        gutachten: TEST.into(),
        situation: TEST.into(),
        mobilisierung: TEST.into(),
        faelle: ["C", "E", "Q", "W", "P"].map(String::from),
        geo: vec!["Boden".into()],
        upl: vec!["Auftrieb".into()],
        delta: 28.,
        gamma_r: 1.1,
        qr: 250.,
        s_max: 20.,
        u_max: 15.,
        stahl: [[1200.; 2]; 2],
        rand: [50.; 2],
        fck: 30.,
        fcd: 17.,
        fyd: 435.,
        vrd: [120.; 2],
        sigma: [320., 18.],
        beton: format!("{TEST} EC2 §6/7"),
    };
    let form = Sicht {
        dicke: [0.3, 0.4],
        wichte: 25.,
        ks: 40.,
        e: 33.,
        nu: 0.2,
        material: "C30/37".into(),
        ..Default::default()
    };
    form.anlegen(&v, s).unwrap();
    for x in [0., v.laenge] {
        s.lager.push(Lager {
            ort: v.ort(x, 0., 0.),
            fix: [true, true, false, false, false, false],
            ..Default::default()
        })
    }
    for (name, f) in [
        ("Boden", [1., 1.35, 1.5, 1.]),
        ("Auftrieb", [0.9, 0.9, 0., 1.2]),
    ] {
        s.kombinationen.push(Kombination {
            name: name.into(),
            faktoren: v.faelle().into_iter().zip(f).collect(),
        });
    }
    s.stuetzwand = Some(v);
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

    n.equ = true;
    n.aktionen.get_mut("Q").unwrap().equ = [0., 1.5];
    let mut g = n.aktionen.remove("G").unwrap();
    g.equ = [0.9, 1.1];
    for name in ["C", "E", "W"] {
        n.aktionen.insert(name.into(), g.clone());
    }
    s.norm = Some(n);
    s.bestaetigt = s.stand(&p);
    (p, ab)
}
#[test]
fn stuetzwand_fem() {
    let mut dateien = vec![];
    for (land, region) in [("DE", "Bayern"), ("AT", "Tirol")] {
        let (p, ab) = probe(land, region);
        let tmp = std::env::temp_dir().join(format!("{}.json", Plan::neu().bezug.projekt_id));
        entwurf::speichern(&tmp, &p, &ab).unwrap();
        let neu = entwurf::lesen(&tmp, &p).unwrap();
        assert_eq!(ab, neu);
        let s = &neu.system;
        let run = &s.bestaetigt;
        assert_eq!(run, &s.stand(&p));
        let v = s.stuetzwand.as_ref().unwrap();
        let m = s.netz(&p).unwrap();
        let l = fem::rechnen(&m, false).unwrap();
        let load = |name: &str| l.faelle[m.faelle.iter().position(|k| k == name).unwrap()].last;
        let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-6, "{a} statt {b}");
        near(load("C")[2], -25. * 4. * (0.3 * 2. + 3.2 * 0.4));
        let [a, b, z, mx, my, _] = load("W");
        near(z, 4. * 3.2 * 8.);
        near(
            dot(v.y(), [a, b, 0.]),
            -4. * 5. * (1.2_f64.powi(2) - 0.4_f64.powi(2)),
        );
        let arm = 0.4 + 3.2 * 8. / (12. * 8.);
        near(
            dot(v.x(), [mx, my, 0.]),
            z * arm + 20. * (1.44 * (1.2 / 3. - 0.2) - 0.16 * (0.4 / 3. - 0.2)),
        );
        let q = load("Q");
        near(
            dot(v.y(), [q[0], q[1], 0.]),
            -4. * 2.4 * 5. * if land == "DE" { 1. / 3. } else { 0.5 },
        );
        let report = crate::arbeit::erneut(&p, &neu).unwrap();
        let wall = &report["retainingWallDesign"]["walls"][0];
        assert!(
            wall["missing"].as_array().is_some_and(|v| v.is_empty()),
            "{wall}"
        );
        near(wall["hyd"][0]["Sdst"].as_f64().unwrap(), 8.1);
        let rows = wall["cases"].as_array().unwrap();
        let geo = rows.iter().find(|r| r["kind"] == "ULS_GEO").unwrap();
        let geo_f = &l.faelle[m.faelle.iter().position(|k| k == "Boden").unwrap()];
        let peak = m
            .lager
            .iter()
            .map(|&j| geo_f.u[j][2].abs())
            .fold(0., f64::max);
        near(geo["maxVerticalMm"].as_f64().unwrap(), peak);
        near(
            geo["pressureRange"][1].as_f64().unwrap(),
            m.lager
                .iter()
                .map(|&j| -geo_f.u[j][2] * 40.)
                .fold(f64::NEG_INFINITY, f64::max),
        );
        assert!(rows.iter().any(|r| r["geo"]["bearingEd"].is_number()));
        assert!(rows
            .iter()
            .any(|r| r["kind"] == "ULS_STR" && r["sections"][1]["ratio"].is_number()));
        println!(
            "{land} · {} Kombinationen · {} mit Hinweisen · Wasser {z} kN",
            rows.len(),
            rows.iter().filter(|r| r["issues"] != json!([])).count()
        );
        let mut changed = s.clone();
        changed.stuetzwand.as_mut().unwrap().wasser[0] = 0.6;
        assert_ne!(&changed.stand(&p), run);
        assert_ne!(changed.netz(&p).unwrap().lasten, m.lasten);
        let mut stale = neu.clone();
        stale.system = changed.clone();
        assert!(crate::arbeit::erneut(&p, &stale).is_err());
        changed.stuetzwand.as_mut().unwrap().wasser[0] = 0.9;
        assert!(changed.netz(&p).is_err());
        let mut sicht = Sicht::default();
        let mut edit = s.clone();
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
                        ScrollArea::vertical()
                            .show(ui, |ui| sicht.zeigen(ui, &mut edit, run, Some((&m, &l))));
                    });
                },
            );
        }
        assert_eq!(&edit, s);
        dateien.push((land, neu, tmp));
    }
    if let Some(dir) = std::env::var_os("STRUCT_STUETZWAND_ORDNER") {
        use std::io::Write;
        for (land, ab, tmp) in dateien {
            let path = std::path::Path::new(&dir).join(format!("Stuetzwand-{land}.json"));
            assert!(path.is_absolute());
            if !path.exists() {
                std::fs::OpenOptions::new()
                    .create_new(true)
                    .write(true)
                    .open(&path)
                    .unwrap()
                    .write_all(&std::fs::read(tmp).unwrap())
                    .unwrap();
            }
            let projekt = entwurf::lokal(&path).unwrap();
            assert_eq!(entwurf::lesen(&path, &projekt).unwrap(), ab);
        }
    }
}
