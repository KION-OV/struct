use super::*;
use crate::{
    entwurf::{self, Stand},
    fem,
    norm::{Aktion, Ansatz, Art as Lastart},
    plan::Plan,
    system::{Lager, Last},
};
use std::collections::BTreeMap;
fn probe(at: bool) -> (Plan, Stand) {
    let land = if at { "AT" } else { "DE" }.to_owned();
    let region = if at { "Tirol" } else { "Bayern" }.to_owned();
    let id = format!("struct-local-betontraeger-{land}");
    let p = Plan::lokaler_stand(crate::plan::Bezug {
        digest: hash(&id),
        projekt_id: id,
        revision: "Lokal".into(),
        beispiel: false,
    });
    let mut s = System {
        name: format!("Stahlbeton · synthetischer Test {land}"),
        revision: "EC2-01".into(),
        teilung: 4,
        pruefer: "Softwaretest".into(),
        annahmen: "Synthetischer Einfeldträger mit G und Q. Ungeprüfte nationale Ansätze.".into(),
        ..Default::default()
    };
    let id = "B-01".to_string();
    s.teile.push(Körper {
        id: id.clone(),
        rolle: Rolle::Tragend,
        punkte: Some([[0.; 3], [6., 0., 0.]]),
        versatz: Some([0.; 3]),
        gelenke: Some([false; 2]),
        b: if at { 0.9 } else { 0.3 },
        beton_gurt: at.then(|| Gurt {
            steg_m: 0.3,
            dicke_m: 0.14,
            j_m4: 0.003,
            beleg: "Synthetisch · wirksame Platte nur im T, Achse im Schwerpunkt".into(),
        }),
        raster: Some(stabschnitt::Raster {
            teilung: 48,
            stationen: vec![0.15, 5.85],
        }),
        h: 0.6,

        material: "C30/37 · synthetisch".into(),
        e_gpa: 33.,
        nu: Some(0.2),
        wichte: Some(25.),
        ..Default::default()
    });
    for j in [false, true] {
        s.lager.push(Lager {
            ort: [if j { 6. } else { 0. }, 0., 0.],
            fix: [!j, true, true, true, false, false],
            ..Default::default()
        });
    }

    s.lasten.push(Last {
        id: id.clone(),
        fall: "G".into(),
        eigengewicht: true,
        ..Default::default()
    });
    s.lasten.push(Last {
        id: id.clone(),
        fall: "Q".into(),
        v: [0., 0., -15.],
        ..Default::default()
    });
    let info = "Synthetischer Softwarevergleich, keine Projektgeltung oder nationalen Vorgaben"
        .to_string();
    s.norm = Some(Ansatz {
        country: land.clone(),
        region: region.clone(),
        generation: 1,
        probe: true,
        geltung: info.clone(),
        basis: if at {
            "ÖNORM EN 1990:2013-03-15 + ÖNORM B 1990-1:2013-01-01"
        } else {
            "DIN EN 1990:2010-12 + DIN EN 1990/NA:2010-12"
        }
        .into(),
        aktionen: BTreeMap::from([
            (
                "G".into(),
                Aktion {
                    art: Lastart::G,
                    gamma: [1., 1.35],
                    quelle: info.clone(),
                    kategorie: "ständig".into(),
                    ..Default::default()
                },
            ),
            (
                "Q".into(),
                Aktion {
                    art: Lastart::Q,
                    gamma: [0., 1.5],
                    psi: Some([0.7, 0.5, 0.3]),
                    alpha: 1.,
                    quelle: info.clone(),
                    kategorie: "A".into(),
                    ..Default::default()
                },
            ),
        ]),
        ..Default::default()
    });
    s.bestaetigt = s.stand(&p);

    let t = Balken {
        raum: None,
        id,
        stand: String::new(),
        material: info.clone(),
        detail: info.clone(),
        klima: info.clone(),
        fck: 30.,
        fctm: 2.9,
        fcteff: 2.9,
        fctd: 1.35,
        acc: if at { 0.9 } else { 0.85 },
        gc: 1.5,
        fyk: 500.,
        gs: 1.15,
        anzahl: [4, 3],
        phi: [20., 20.],
        deckung: 30.,
        buegel: 10.,
        abstand: 125.,
        korn: 16.,
        achsgrenze: 150.,
        as_min: [320., 390.],
        rho_max: 0.04,
        rho_w: 0.001,
        vr: if at { [0.12, 0.15, 0.035] } else { [0.; 3] },
        z: 470.,
        cot: 1.,
        nu: if at { 0.52 } else { 0.75 },
        tef: 100.,
        seiten_as: 300.,
        flansch_as: 550.,
        cot_f: 1.,
        anker: [550.; 2],
        linie: [150.; 2],
        verbund: [1., 0.7],
        mind_l: 10.,
        spann: [0.6, 0.45, 0.8],
        wmax: 0.3,
        riss: if at {
            [0.4, 3.4, 0.425]
        } else {
            [1., 0., 1. / 3.6]
        },
        kt: 0.4,
        kriechen: 2.,
        schwinden: 0.3,
        grenze: [18., 24.],
    };
    let mut e = Eingabe {
        land,
        region,
        norm: if at { AT } else { DE }.into(),
        geltung: info.clone(),
        beleg: info,
        traeger: vec![t],
    };
    e.traeger[0].stand = e.traeger[0].key(&e, &s.bestaetigt);
    let mut ab = Stand::neu(&p);
    ab.system = s;
    ab.betontraeger = Some(e);
    (p, ab)
}
#[test]
fn betontraeger_fem() {
    let mut export = vec![];
    for at in [false, true] {
        let (p, ab) = probe(at);
        let tmp = std::env::temp_dir().join(format!("{}.json", Plan::neu().bezug.projekt_id));
        entwurf::speichern(&tmp, &p, &ab).unwrap();
        let neu = entwurf::lesen(&tmp, &p).unwrap();
        assert_eq!(ab, neu);
        let s = &neu.system;
        let run = &s.bestaetigt;
        let e = neu.betontraeger.as_ref().unwrap();
        let m = s.netz(&p).unwrap();
        let l = fem::rechnen(&m, false).unwrap();
        let report = crate::arbeit::erneut(&p, &neu).unwrap();
        let member = &report["memberResults"][0];
        assert_eq!(member["sectionM"].is_null(), at);
        assert_eq!(
            member["sectionForces"]["schema"],
            "kionov.member-sections/1"
        );
        let r = &report["concreteBeamDesign"]["members"][0];
        assert!(r["block"].is_null(), "{}", r["block"]);
        let cases = r["cases"].as_array().unwrap();
        assert_eq!(cases.len(), m.faelle.len());
        let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-5, "{a} statt {b}");
        let g = if at { 6.6 } else { 4.5 };
        for c in cases {
            assert_eq!(c["issues"], json!([]), "{}", c["case"]);
            let q = match c["case"].as_str().unwrap() {
                "G" => g,
                "Q" => 15.,
                _ => {
                    g * c["factors"]["G"].as_f64().unwrap_or_default()
                        + 15. * c["factors"]["Q"].as_f64().unwrap_or_default()
                }
            };
            let data = c["samples"].as_array().unwrap();
            for a in data {
                let x = a["xM"].as_f64().unwrap();
                near(a["values"][4].as_f64().unwrap(), -q * x * (6. - x) / 2.);
                near(a["values"][2].as_f64().unwrap(), q * (x - 3.));
            }
            if c["kind"] == "ULS_STR" {
                assert!(data[0]["check"]["anchorage"][0]["required"].is_number());
            }
            if c["kind"] == "SLS_QP" {
                assert!(c["deflection"]["maxAbsMm"].as_f64().unwrap() > 0.);
            }
        }
        let t = &e.traeger[0];
        let (_, q) = t.basis(e, s).unwrap();
        let lo = q.grenze(0., false).unwrap();
        let hi = q.grenze(0., true).unwrap();
        assert!(lo.my < 0. && hi.my > 0.);
        near(lo.n, 0.);
        near(hi.n, 0.);
        let probe = stabschnitt::Probe {
            x_m: 3.,
            element_index: 1,
            side: "inside",
            values: [-120., 0., 45., 6., 75., 0.],
        };
        if at {
            assert!(t.trag(&q, &probe, false).is_err());
        } else {
            let (_, j) = t.trag(&q, &probe, true).unwrap();
            assert!(j["shear"]["torsionPerLeg"].as_f64().unwrap() > 0.);
        }
        let line = nachweis::biegelinie(&[(0., -1e-6), (3000., -1e-6), (6000., -1e-6)], 6000.);
        near(line[1], -4.5);
        near(line[2], 0.);
        let mut alt = e.clone();
        alt.traeger[0].abstand += 1.;
        assert!(ausgabe(&alt, s, run, &m, &l)["members"][0]["block"].is_string());
        println!(
            "{} · {} Fälle · MRd {:.2} / {:.2} · η {} · Überschreitung {}",
            e.land,
            cases.len(),
            lo.my,
            hi.my,
            r["maxRatio"],
            r["exceeded"]
        );
        let mut eing = Some(e.clone());
        let mut ui_sicht = Sicht::default();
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
                            ui_sicht.zeigen(ui, s, &mut eing, run, Some((&m, &l)))
                        });
                    });
                },
            );
        }
        assert_eq!(eing.as_ref().unwrap(), e);
        export.push((e.land.clone(), ab, tmp))
    }
    if let Some(dir) = std::env::var_os("STRUCT_BETONTRAEGER_ORDNER") {
        use std::io::Write;
        for (land, ab, tmp) in export {
            let path = std::path::Path::new(&dir).join(format!("Betontraeger-{land}.json"));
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

#[test]
fn raum_und_verbund() {
    let mut export = vec![];
    for at in [false, true] {
        let (_, mut stand) = probe(at);
        let e = stand.betontraeger.as_mut().unwrap();
        let id = format!("struct-local-raumtraeger-{}", e.land);
        let p = Plan::lokaler_stand(crate::plan::Bezug {
            digest: hash(&id),
            projekt_id: id,
            revision: "Lokal".into(),
            beispiel: false,
        });
        let s = &mut stand.system;
        s.name = format!("EC2 Raumträger · {} · synthetisch", e.land);
        s.annahmen="Synthetischer Plattenbalken. Q mit Querlast, Längsdruck und Einzeltorsion. Keine normative Projektgeltung.".into();
        let info = s.annahmen.clone();
        let b = &mut e.traeger[0];
        let r = raum::Raum {
            quelle: info.clone(),
            seitlich: 2,
            ds: 20.,
            lagen: [3, 3],
            df: 16.,
            db: 8.,
            sf: 75.,
            tf: 92.,
            zy: 190.,
            lateral: 18.,
            pitch: 210.,
            quer: [140., 120.],
            ausbreitung: 0.15,
            eps_max: 25.,
            sigma_t: 1.6,
            twist: 2.,
            fugen: Some(fuge::Naht {
                art: "Synthetisch rau".into(),
                c: 0.2,
                mu: 0.6,
                normal: 0.,
                alpha: 90.,
                stahl: 850.,
                nu: 0.5,
                beta: 1.,
                riss: false,
                glatt: false,
                beleg: info.clone(),
            }),
        };
        let beam = &mut s.teile[0];
        beam.b = 0.3;
        beam.beton_gurt = None;
        let rect = Q::neu(beam, b);
        let bars = r.clone();
        let mut simple = bars;
        simple.fugen = None;
        let rectbars = simple.staebe(b, &rect).unwrap();
        let state = rect
            .ebene(&rectbars, [-30., 35., 12.], 33000., 0., true, true)
            .unwrap();
        assert!(norm(state.rest) < 0.01);
        beam.b = 0.98;
        let j = Netz::rechteck(0.3, 0.6)[3] + 2. * Netz::rechteck(0.34, 0.22)[3];
        beam.beton_gurt = Some(Gurt {
            steg_m: 0.3,
            dicke_m: 0.22,
            j_m4: j,
            beleg: info.clone(),
        });
        s.lasten[1].v = [0., 2., -12.];
        s.lasten.push(Last {
            id: b.id.clone(),
            fall: "Q".into(),
            punkt: Some([6., 0., 0.]),
            v: [-25., 0., 0.],
            ..Default::default()
        });
        s.lasten.push(Last {
            id: b.id.clone(),
            fall: "Q".into(),
            punkt: Some([3., 0., 0.]),
            moment: Some([4., 0., 0.]),
            ..Default::default()
        });
        b.raum = Some(r);
        b.flansch_as = 1100.;
        b.seiten_as = 0.;
        s.bestaetigt = s.stand(&p);
        e.traeger[0].stand = e.traeger[0].key(e, &s.bestaetigt);
        let mut ab = Stand::neu(&p);
        ab.system = s.clone();
        ab.betontraeger = Some(e.clone());
        let path = std::env::temp_dir().join(format!("{}.json", Plan::neu().bezug.projekt_id));
        entwurf::speichern(&path, &p, &ab).unwrap();
        let neu = entwurf::lesen(&path, &p).unwrap();
        assert_eq!(neu, ab);
        let report = crate::arbeit::erneut(&p, &neu).unwrap();
        let result = &report["concreteBeamDesign"]["members"][0];
        assert!(result["block"].is_null(), "{}", result["block"]);
        let cases = result["cases"].as_array().unwrap();
        let mut count = 0;
        for c in cases {
            assert_eq!(c["issues"], json!([]), "{} · {}", e.land, c["case"]);
            if c["kind"] != "ULS_STR" {
                continue;
            }
            for x in c["samples"].as_array().unwrap() {
                let a = &x["check"];
                let cells = a["cells"].as_array().unwrap();
                assert_eq!(cells.len(), 3);
                let sum: f64 = cells.iter().map(|z| z["MtKNm"].as_f64().unwrap()).sum();
                let mt = x["values"][3].as_f64().unwrap();
                assert!((sum - mt).abs() < 1e-8);
                for i in 0..3 {
                    assert!(
                        (a["target"][i].as_f64().unwrap() - a["resultant"][i].as_f64().unwrap())
                            .abs()
                            < 1e-4
                    )
                }
                if mt.abs() > 0.1 && x["connection"]["joint"]["ratio"].is_number() {
                    let lead = c["factors"]["Q"].as_f64().unwrap();
                    assert!((mt.abs() - 2. * lead).abs() < 1e-6);
                    assert!((x["values"][0].as_f64().unwrap() + 25. * lead).abs() < 1e-6);
                    let pos = x["xM"].as_f64().unwrap();
                    assert!(
                        (x["values"][5].as_f64().unwrap().abs() - lead * pos * (6. - pos)).abs()
                            < 1e-6
                    );
                    count += 1;
                }
            }
        }
        assert!(count > 20);
        println!(
            "{} · {count} räumliche Intervalle mit Torsion und Verbund · η {} · Überschreitung {}",
            e.land, result["maxRatio"], result["exceeded"]
        );
        let mesh = s.netz(&p).unwrap();
        let lauf = fem::rechnen(&mesh, false).unwrap();
        let ctx = eframe::egui::Context::default();
        crate::design::style(&ctx);
        let mut ui_sicht = Sicht::default();
        let mut input = Some(e.clone());
        let _ = ctx.run(Default::default(), |ctx| {
            eframe::egui::CentralPanel::default().show(ctx, |ui| {
                ui_sicht.zeigen(ui, s, &mut input, &s.bestaetigt, Some((&mesh, &lauf)))
            });
        });
        assert_eq!(input.as_ref().unwrap(), e);
        export.push((e.land.clone(), ab, path));
    }
    if let Some(dir) = std::env::var_os("STRUCT_BETONTRAEGER_ORDNER") {
        use std::io::Write;
        for (land, ab, tmp) in export {
            let path = std::path::Path::new(&dir).join(format!("Betontraeger-Raum-{land}.json"));
            if !path.exists() {
                std::fs::OpenOptions::new()
                    .create_new(true)
                    .write(true)
                    .open(&path)
                    .unwrap()
                    .write_all(&std::fs::read(tmp).unwrap())
                    .unwrap()
            }
            let projekt = entwurf::lokal(&path).unwrap();
            assert_eq!(entwurf::lesen(&path, &projekt).unwrap(), ab);
        }
    }
}
