use super::*;
use crate::{
    bilanz::Rolle,
    entwurf::Stand,
    fem,
    norm::{Aktion, Ansatz, Art as Lastart},
    plan::Plan,
    system::{Körper, Lager, Last as Basislast},
};
use std::collections::BTreeMap;
fn probe(at: bool) -> (Plan, System, Eingabe) {
    let land = if at { "AT" } else { "DE" }.to_owned();
    let region = if at { "Tirol" } else { "Bayern" }.to_owned();
    let id = format!("struct-local-stm-{land}");
    let p = Plan::lokaler_stand(crate::plan::Bezug {
        digest: hash(&id),
        projekt_id: id,
        revision: "Lokal".into(),
        beispiel: false,
    });
    let mut s = System {
        name: format!("D-Bereich · synthetischer Test {land}"),
        revision: "EC2-01".into(),
        teilung: 4,
        pruefer: "Softwaretest".into(),
        annahmen: "Gleichlast auf Einfeldträger. Rechteckträger, Lagerreaktion für Stabwerk."
            .into(),
        ..Default::default()
    };
    let id = "TR-01".to_string();
    s.teile.push(Körper {
        id: id.clone(),
        rolle: Rolle::Tragend,
        punkte: Some([[0.; 3], [6., 0., 0.]]),
        versatz: Some([0.; 3]),
        gelenke: Some([false; 2]),
        b: 0.15,
        h: 0.3,

        material: "C30/37 · synthetisch".into(),
        e_gpa: 33.,
        nu: Some(0.3),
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

    for (fall, q) in [("G", 8.), ("Q", 4.)] {
        s.lasten.push(Basislast {
            id: id.clone(),
            fall: fall.into(),
            v: [0., 0., -q],
            ..Default::default()
        });
    }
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

    let m = s.netz(&p).unwrap();
    let mut a = Modell {
        name: if at { "Fenstersturz" } else { "Konsole" }.into(),
        bauteil: if at { "ST-01" } else { "KO-01" }.into(),
        geometrie: info.clone(),
        bewehrung: info.clone(),
        details: info.clone(),
        fachlich: true,
        fck: 30.,
        fctk: 2.,
        fyk: 500.,
        ecm: 33000.,
        dicke: 300.,
        deckung: 35.,
        korn: 16.,
        fem: !at,
        null: [-0.8, 0., -0.8],
        x: [1., 0., 0.],
        y: [0., 0., 1.],
        ..Default::default()
    };
    if at {
        a.vorlage(2., 0.8, false);
        a.oeffnungen.push([0.2, 1.8, -1.7, -0.2]);
        a.faelle.push(Lastfall {
            name: "STR · manuell".into(),
            beleg: "Synthetisch · 1,3 × 50 + 1,5 × 10 = 80 kN".into(),
            lasten: vec![Last {
                ziel: 2,
                f: [0., -80.],
            }],
        });
    } else {
        a.vorlage(0.8, 0.8, true);
        a.quellen.push(Quelle {
            ziel: 2,
            umkehren: true,
            ort: [0.; 3],
            lager: *m.lager.iter().find(|&&i| m.punkte[i] == [0.; 3]).unwrap(),
            beleg: "Last des Trägers auf die Konsole, linkes Auflager".into(),
            ..Default::default()
        });
    }
    for (i, k) in a.knoten.iter_mut().enumerate() {
        k.beleg = info.clone();
        if !k.anker {
            k.pressung = Some(Platte {
                normal: if i == 2 {
                    [0., -1.]
                } else if at {
                    [0., 1.]
                } else {
                    [0.5f64.sqrt(); 2]
                },
                breite: [120., 150.],
                ex: [0.; 2],
                verteilung: [180., 225.],
                tiefe: 150.,
                spalt: [200.; 2],
                spaltbedarf: [15.; 2],
                beleg: info.clone(),
            })
        }
    }
    for k in &mut a.staebe {
        k.beleg = info.clone();
        if k.zug {
            k.anzahl = 3;
            k.d = 14.;
            k.laenge = [390.; 2];
            k.gut = true;
        } else {
            k.breite = [100., 150.];
            k.risse = 1;
            k.quer_as = [150.; 2];
            k.ausbreitung = 220.;
            k.hoehe = 900.;
        }
    }
    let mut e = Eingabe {
        land,
        region,
        norm: if at { AT } else { DE }.into(),
        geltung: info.clone(),
        beleg: if at {
            format!("{AT} · synthetische Belege zu 3, 6 und 8, keine normative Festlegung")
        } else {
            info
        },
        probe: true,
        regeln: if at {
            Regeln {
                gc: 1.5,
                gs: 1.15,
                acc: 1.,
                act: 1.,
                nu: [0.88; 3],
                knoten: [0.88, 0.748, 0.66],
                verbund: 0.7,
                quer: 1.5,
                ohne_spalt: 0.,
            }
        } else {
            Regeln::de()
        },
        modelle: vec![a],
    };
    e.modelle[0].stand = e.modelle[0].key(&e, &s.bestaetigt);
    (p, s, e)
}
#[test]
fn gleichgewicht() {
    let mut export = vec![];
    for at in [false, true] {
        let (p, s, e) = probe(at);
        let m = s.netz(&p).unwrap();
        let l = fem::rechnen(&m, false).unwrap();
        let r = ausgabe(&e, &s, &s.bestaetigt, &m, &l);
        let a = &r["models"][0];
        assert!(a["blocked"].is_null(), "{a}");
        assert_eq!(a["reviewCurrent"], true);
        let cases = a["cases"].as_array().unwrap();
        let c = if at {
            &cases[0]
        } else {
            cases
                .iter()
                .find(|f| {
                    f["source"]["combination"]["factors"]["G"] == 1.35
                        && f["source"]["combination"]["factors"]["Q"] == 1.5
                })
                .unwrap()
        };
        for z in cases {
            let q = &z["check"];
            assert!(q["blocked"].is_null(), "{q}");
            assert_eq!(q["issues"], json!([]), "{q}");
            for v in q["solution"]["bilanz"].as_array().unwrap() {
                assert!(v.as_f64().unwrap().abs() < 1e-6)
            }
        }
        let q = &c["check"];
        let nah = |x: &Value, y: f64| assert!((x.as_f64().unwrap() - y).abs() < 1e-5, "{x} ≠ {y}");
        if at {
            nah(&q["solution"]["kraefte"][2], 50.);
            nah(&q["solution"]["reaktionen"][0][1], 40.);
            let mut w = e.modelle[0].clone();
            w.oeffnungen[0][3] = 0.1;
            assert!(solver::System2::neu(&w).is_err());
        } else {
            nah(&q["solution"]["kraefte"][0], -50.4 * 2f64.sqrt());
            nah(&q["solution"]["kraefte"][1], 50.4);
            nah(
                &q["members"][0]["splitting"][0]["T"],
                0.25 * 50.4 * 2f64.sqrt() * 120. / 220.,
            );
            let mut w = e.modelle[0].clone();
            w.quellen[0].umkehren = false;
            let zw = w.rechnen(&e, &s, &s.bestaetigt, Some((&m, &l))).unwrap();
            assert_eq!(zw["reviewCurrent"], false);
            assert!(!zw["cases"][0]["check"]["issues"]
                .as_array()
                .unwrap()
                .is_empty());
            let mut schnitt = e.modelle[0].clone();
            schnitt.quellen[0].schnitt = true;
            schnitt.quellen[0].id = "TR-01".into();
            schnitt.quellen[0].umkehren = false;
            let serie = schnitt.lesen(&s, Some((&m, &l))).unwrap();
            let rand = serie
                .iter()
                .find(|f| f.name == c["case"].as_str().unwrap())
                .unwrap();
            assert!((rand.werte[2][1] + 50.4).abs() < 1e-6);
            let mut ziel = vec![[0f64; 2]; 3];
            let mut k = w.quellen[0].clone();
            k.paar = Some(1);
            w.verteilen(&k, [0.; 3], [0., 0., -50., 0., -8., 0.], &mut ziel)
                .unwrap();
            assert!((ziel[1][1] + 10.).abs() < 1e-8);
        }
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
        let mut stand = Stand::neu(&p);
        stand.system = s;
        stand.stabwerk = Some(e.clone());
        export.push((p, e.land, stand));
    }
    if let Some(dir) = std::env::var_os("STRUCT_STABWERK_ORDNER") {
        let o = std::path::Path::new(&dir);
        assert!(o.is_absolute() && o.is_dir());
        for (p, land, stand) in export {
            let path = o.join(format!("Stabwerk-{land}.json"));
            if !path.exists() {
                crate::entwurf::speichern(&path, &p, &stand).unwrap();
            }
            let p = crate::entwurf::lokal(&path).unwrap();
            let neu = crate::entwurf::lesen(&path, &p).unwrap();
            assert_eq!(
                neu, stand,
                "Vorhandene Datei weicht ab, keine Überschreibung"
            );
            let s = &neu.system;
            assert_eq!(s.bestaetigt, s.stand(&p));
            let m = s.netz(&p).unwrap();
            let l = fem::rechnen(&m, false).unwrap();
            let r = ausgabe(neu.stabwerk.as_ref().unwrap(), s, &s.bestaetigt, &m, &l);
            let b = &r["models"][0];
            assert_eq!(b["reviewCurrent"], true);
            println!(
                "{land} · {} Fälle · η {} · offen {}",
                b["cases"].as_array().unwrap().len(),
                b["eta"],
                b["cases"][0]["check"]["open"]
            );
        }
    }
}
