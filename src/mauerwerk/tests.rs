use super::*;
use crate::{
    entwurf::Stand,
    fem,
    norm::{Aktion, Ansatz, Art},
    plan::Plan,
    system::{Lager, Last},
};
use std::collections::BTreeMap;
fn beispiel(at: bool) -> (Plan, System, Eingabe) {
    let id = format!("struct-local-mw-test-{}", if at { "AT" } else { "DE" });
    let p = Plan::lokaler_stand(crate::plan::Bezug {
        digest: hash(&id),
        projekt_id: id,
        revision: "Lokal".into(),
        beispiel: false,
    });
    let text = "Synthetische Prüfannahme, keine bauaufsichtliche Geltung".to_string();
    let mut s=System{name:"EC6 · synthetische Wand".into(),revision:"MW-1".into(),pruefer:"Softwaretest".into(),annahmen:"Ideale Scheibe unter gleichförmiger Last, ohne Eigengewicht. Vollflächige Lagerung modelliert durch Randknoten. Eigenspannungen und Anschlussdetails nicht enthalten.".into(),teilung:1,..Default::default()};
    let id = "MW-01".to_string();
    // AT gedrehter Grundriss, identisches statisches System.
    let pt = |x: f64, z: f64| {
        if at {
            [0.6 * x, 0.8 * x, z]
        } else {
            [x, 0., z]
        }
    };
    s.teile.push(Körper {
        id: id.clone(),
        rolle: Rolle::Tragend,
        geschoss: "EG".into(),
        flaeche: true,
        kontur: vec![pt(0., 0.), pt(3., 0.), pt(3., 3.), pt(0., 3.)],
        punkte: Some([pt(0., 0.), pt(3., 3.)]),
        gelenke: Some([false; 2]),
        versatz: Some([0.; 3]),
        b: 0.24,
        e_gpa: 5.,
        nu: Some(0.),
        material: "Synthetisches Mauerwerk".into(),
        ..Default::default()
    });
    for (x, k) in [(0., 0.25), (1.5, 0.5), (3., 0.25)] {
        s.lager.push(Lager {
            ort: pt(x, 0.),
            fix: [true; 6],
            ..Default::default()
        });
        s.lager.push(Lager {
            ort: pt(x, 3.),
            fix: [true, true, false, false, false, false],
            ..Default::default()
        });
        for (fall, z) in [("G", 120.), ("Q", 40.)] {
            s.lasten.push(Last {
                id: id.clone(),
                fall: fall.into(),
                punkt: Some(pt(x, 3.)),
                v: [0., 0., -k * z],
                ..Default::default()
            })
        }
    }
    let land = if at { "AT" } else { "DE" }.to_owned();
    let region = if at { "Tirol" } else { "Bayern" }.to_owned();
    s.norm = Some(Ansatz {
        country: land.clone(),
        region: region.clone(),
        generation: 1,
        probe: true,
        geltung: text.clone(),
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
                    art: Art::G,
                    gamma: [1., 1.35],
                    quelle: text.clone(),
                    kategorie: "ständig".into(),
                    ..Default::default()
                },
            ),
            (
                "Q".into(),
                Aktion {
                    art: Art::Q,
                    gamma: [0., 1.5],
                    psi: Some([0.7, 0.5, 0.3]),
                    alpha: 1.,
                    quelle: text.clone(),
                    kategorie: "A".into(),
                    ..Default::default()
                },
            ),
        ]),
        ..Default::default()
    });
    s.bestaetigt = s.stand(&p);
    let w = Wand {
        id: "Wand · FEM".into(),
        objekt: id,
        fem: true,
        l: 3.,
        h: 3.,
        t: 0.24,
        tmin: 0.115,
        rho: 1.,
        halterung: "Test · oben und unten gehalten, hef = H".into(),
        stein: "Vollstein I · Test".into(),
        moertel: "M10 · Test".into(),
        beleg: text.clone(),
        material_ok: true,
        ausgesteift: true,
        modell: s.annahmen.clone(),
        schnitte_ok: true,
        national: true,
        fk: 5.,
        emod: 5000.,
        kriechen: Some(1.),
        gamma: 1.5,
        dauer: 0.85,
        steinhoehe: 115.,
        steinlaenge: 240.,
        verband: 120.,
        vermortelt: true,
        fbt: 0.32,
        fvk0: Some(0.22),
        schubgrenze: 0.4,
        reibung: 0.4,
        quergrenze: 0.15,
        plattenbeleg: text.clone(),
        lagerfrei: true,
        ..Default::default()
    };
    let mut hand = w.clone();
    hand.fem = false;
    hand.objekt.clear();
    hand.id = "Handrechnung · Einzellast und Doppelbiegung".into();
    hand.modell = text.clone();
    hand.lagerfrei = false;
    for (art, scale) in [("ULS_STR", 1.), ("SLS_CHAR", 0.7), ("SLS_FREQ", 0.6)] {
        let mut a = Lastfall {
            name: format!("Hand {art}"),
            art: art.into(),
            beleg: text.clone(),
            ..Default::default()
        };
        for (j, mw) in [36., 18., 0.].into_iter().enumerate() {
            a.werte[j] = Schnitt {
                n: 240. * scale,
                m: 3. * scale,
                mw: mw * scale,
                v: 12. * scale,
                q: 0.,
            };
        }
        hand.faelle.push(a);
    }
    hand.lager.push(Auflager {
        name: "A1".into(),
        fall: "Hand ULS_STR".into(),
        beleg: text.clone(),
        x: 1.25,
        breite: 0.5,
        tiefe: 0.2,
        ex: 0.,
        kraft: 80.,
        hintergrund: Some(0.25),
        vollstein: true,
    });
    let mut e = Eingabe {
        land,
        region,
        norm: if at { AT } else { DE }.into(),
        geltung: text.clone(),
        parameter: format!("{} · 6.1, 6.2 und Anhang G bzw. NA.G", text),
        probe: true,
        waende: vec![w, hand],
    };
    for j in 0..e.waende.len() {
        e.waende[j].stand = e.waende[j].key(&e, &s.bestaetigt)
    }
    (p, s, e)
}
#[test]
fn schnitte_und_revision() {
    let (_, s, mut e) = beispiel(false);
    let run = &s.bestaetigt;
    let r = e.waende[1].rechnen(&e, &s, run, None).unwrap();
    assert_eq!(r["criteriaMet"], true, "{r}");
    let c = &r["cases"][0]["sections"][0];
    let nr = c["stability"]["NRd"].as_f64().unwrap();
    // 3000 × 240 × 5 × 0,85 / 1,5 × (1 − 25/240) × 0,9
    assert!((nr - 1644.75).abs() < 1e-6, "{nr}");
    assert!((r["bearings"][0]["pressureMPa"].as_f64().unwrap() - 1.05).abs() < 1e-8);
    assert_eq!(
        e.waende[1].rechnen(&e, &s, "neu", None).unwrap()["criteriaMet"],
        false
    );
    e.waende[1].faelle[0].werte[1].n = 0.;
    let v = e.waende[1].rechnen(&e, &s, run, None).unwrap();
    assert!(!v["issues"].as_array().unwrap().is_empty());
    e.waende[1].h = 7.;
    assert!(e.waende[1].rechnen(&e, &s, run, None).unwrap()["issues"]
        .as_array()
        .unwrap()
        .iter()
        .any(|v| v.as_str().unwrap().contains("Schlankheit")));
}
#[test]
fn gesamtwand() {
    for at in [false, true] {
        let (p, s, e) = beispiel(at);
        let m = s.netz(&p).unwrap();
        let l = fem::rechnen(&m, false).unwrap();
        let e: Eingabe = serde_json::from_slice(&serde_json::to_vec(&e).unwrap()).unwrap();
        let r = ausgabe(&e, &s, &s.bestaetigt, &m, &l);
        let w = &r["walls"][0];
        assert_eq!(w["criteriaMet"], true, "{w}");
        assert_eq!(r["walls"][1]["criteriaMet"], true, "{}", r["walls"][1]);
        let a = w["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| {
                f["source"]["combination"]["factors"]["G"] == 1.35
                    && f["source"]["combination"]["factors"]["Q"] == 1.5
            })
            .unwrap();
        for z in a["sections"].as_array().unwrap() {
            assert!(
                (z["actions"]["n"].as_f64().unwrap() - 222.).abs() < 1e-5,
                "{z}"
            )
        }
        if !at {
            let n = a["sections"][1]["stability"]["NRd"].as_f64().unwrap();
            assert!((n - 1481.04).abs() < 1e-5, "{n}")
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
        if let Some(dir) = std::env::var_os("STRUCT_MAUERWERK_ORDNER") {
            use std::io::Write;
            let o = std::path::Path::new(&dir);
            assert!(o.is_absolute() && o.is_dir());
            let mut stand = Stand::neu(&p);
            stand.system = s.clone();
            let mut data = serde_json::to_value(&stand).unwrap();
            data["mauerwerk"] = json!(e);
            let mut bericht = crate::arbeit::erneut(&p, &stand).unwrap();
            bericht["masonryDesign"] = r;
            let entwurf = json!({"format":"kionov.fach/1","modul":crate::profil::ID,"quelle":p.bezug,"entwurf":data});
            for (end, v) in [("", entwurf), ("-Bericht", bericht)] {
                let path = o.join(format!("Mauerwerk-{}{end}.json", e.land));
                let bytes = serde_json::to_vec_pretty(&v).unwrap();
                if path.exists() {
                    let alt: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
                    assert_eq!(
                        alt, v,
                        "Vorhandenes Beispiel weicht ab, keine Überschreibung"
                    );
                    continue;
                }
                std::fs::File::create_new(&path)
                    .unwrap()
                    .write_all(&bytes)
                    .unwrap();
                let wieder: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
                if end.is_empty() {
                    assert_eq!(
                        serde_json::from_value::<Eingabe>(wieder["entwurf"]["mauerwerk"].clone())
                            .unwrap(),
                        e
                    )
                } else {
                    assert_eq!(wieder["masonryDesign"]["run"], s.bestaetigt)
                }
            }
        }
    }
}

#[test]
fn beide_pfeiler_neben_dem_fenster_ohne_bruecke() {
    let (p, mut s, mut e) = beispiel(true);
    let pt = |x: f64, z: f64| [0.6 * x, 0.8 * x, z];
    s.teile[0]
        .aussparungen
        .push(vec![pt(1., 1.), pt(2., 1.), pt(2., 2.), pt(1., 2.)]);
    s.innenrotation = true;
    s.bestaetigt = s.stand(&p);
    let m = s.netz(&p).unwrap();
    let l = fem::rechnen(&m, false).unwrap();
    let g = pfeiler::Bild::neu(&s.teile[0]).unwrap();
    assert!(g.flaeche([0., 3., 0., 3.]).is_err());
    let teile = g.vorschlaege();
    assert_eq!(teile.len(), 2);
    let mut druck = 0.;
    let mut anteile = 0.;
    let mut roh = 0.;
    let mut teile_test = vec![];
    for q in teile {
        let w = &mut e.waende[0];
        w.pfeiler = Some(Pfeiler {
            bereich_m: q,
            beleg: "Synthetischer Fensterpfeiler".into(),
            zusatzhoehen_m: vec![1., 2.],
        });
        w.l = q[1] - q[0];
        w.wege = Some(Wegziel {
            familie: "SLS_QP".into(),
            grenze_mm: [10.; 3],
            beleg: "Testansatz".into(),
        });
        let (werte, netz) = w.faelle(&s, &s.bestaetigt, Some((&m, &l))).unwrap();
        assert_eq!(netz["cuts"].as_array().unwrap().len(), 8);
        let f = werte
            .iter()
            .find(|f| {
                f.bezug["combination"]["factors"]["G"] == 1.35
                    && f.bezug["combination"]["factors"]["Q"] == 1.5
            })
            .unwrap();
        assert_eq!(f.zusatz.len(), 4);
        assert!(
            f.bezug["movement"]["horizontalNormalShorteningMm"][2]
                .as_f64()
                .unwrap()
                > 0.
        );
        druck += f.werte[2].n;
        anteile += f.werte[1].n;
        roh -= f.bezug["sectionControl"][2]["control"]["raw"][0]
            .as_f64()
            .unwrap();
        assert_eq!(f.bezug["sectionControl"][2]["used"], "nodalCorrected");
        assert_eq!(f.bezug["sectionControl"][3]["used"], "rawOnly");
        assert!(f.bezug["sectionControl"][3]["control"]["open"].is_string());
        w.id = format!("Wandpfeiler {}", teile_test.len() + 1);
        teile_test.push(w.clone());
    }
    assert!(
        (druck - 222.).abs() < 1e-5 && (anteile - 222.).abs() < 1e-5,
        "{druck}, {anteile}"
    );
    assert!(
        (roh - 185.465345048032).abs() < 1e-5,
        "Gegenrechnung des unveränderten groben Felds {roh}"
    );
    e.waende = teile_test;
    for j in 0..e.waende.len() {
        e.waende[j].stand = e.waende[j].key(&e, &s.bestaetigt);
    }
    let pruef = ausgabe(&e, &s, &s.bestaetigt, &m, &l);
    for w in pruef["walls"].as_array().unwrap() {
        assert!(w["blocked"].is_null(), "{}", w["blocked"]);
        assert_eq!(w["reviewCurrent"], true);
        assert_eq!(w["criteriaMet"], false);
    }
    let mut stand = Stand::neu(&p);
    stand.system = s.clone();
    stand.mauerwerk = Some(e.clone());
    crate::nachweisplan::pruefaufgabe(
        &mut stand,
        &s.teile[0].id,
        13,
        "Beide Pfeiler der Fensteröffnung einschließlich zusätzlicher Schnitte und relativer Wege",
    );
    crate::raum::pfeilerprobe(&p, &stand, &m, &l);
    if let Some(ziel) = std::env::var_os("STRUCT_MATERIAL_PROBEN") {
        let ziel = std::path::PathBuf::from(ziel).join("Fensterpfeiler.json");
        assert!(!ziel.exists());
        crate::entwurf::speichern(&ziel, &p, &stand).unwrap();
        assert_eq!(stand, crate::entwurf::lesen(&ziel, &p).unwrap());
    }
    // Zwei durch das Fenster getrennte Schnittteile. Zusätzlich Eigenlast,
    // veränderliche Streckenlast auf nur einem Pfeiler und ein Einzelkraftsprung.
    let id = s.teile[0].id.clone();
    s.teile[0].wichte = Some(25.);
    s.lasten.push(Last {
        id: id.clone(),
        fall: "G".into(),
        eigengewicht: true,
        ..Default::default()
    });
    s.lasten.push(Last {
        id: id.clone(),
        fall: "G".into(),
        v: [0., 0., -2.],
        linie: Some(crate::streckenlast::Linie {
            a: pt(0.5, 0.),
            b: pt(0.5, 3.),
            faktor_b: 3.,
        }),
        ..Default::default()
    });
    s.lasten.push(Last {
        id: id.clone(),
        fall: "G".into(),
        punkt: Some(pt(0.5, 1.5)),
        v: [0., 0., -11.],
        ..Default::default()
    });
    use crate::bauwerkslauf::schnitte::{Bericht, Linie, Plan as Schnitte};
    s.schnitte = Some(Schnitte {
        linien: [1.5, 1.37]
            .map(|z| Linie {
                name: format!("Pfeiler {z}"),
                id: id.clone(),
                a: pt(0., z),
                b: pt(3., z),
                positive_seite: true,
                band: [0.; 2],
                anschluss: false,
                netzkante: false,
                stationen_m: vec![],
            })
            .into(),
        ..Default::default()
    });
    s.bestaetigt = s.stand(&p);
    let m = s.netz(&p).unwrap();
    let l = fem::rechnen(&m, false).unwrap();
    let j = m
        .design
        .iter()
        .find(|q| q.factors.get("G") == Some(&1.35) && q.factors.get("Q") == Some(&1.5))
        .unwrap();
    let mut sum = [0.; 2];
    for w in &e.waende {
        let (a, _) = w.faelle(&s, &s.bestaetigt, Some((&m, &l))).unwrap();
        let f = a.iter().find(|q| q.name == j.case).unwrap();
        for i in 0..2 {
            sum[i] += f.werte[i + 1].n;
        }
    }
    let soll = 222. + 1.35 * (4. * 0.24 * 25. + 1.5 * 5.);
    assert!(
        (sum[1] - soll).abs() < 1e-5 && (sum[0] - soll - 1.35 * 11.).abs() < 1e-5,
        "{sum:?}"
    );
    let b = Bericht::neu(
        &s,
        &s.bestaetigt,
        &m,
        &l,
        &std::sync::atomic::AtomicBool::new(false),
    )
    .unwrap();
    for r in &b.lines {
        let a = r.cases.iter().find(|c| c.case == j.case).unwrap();
        assert_eq!(a.spans.len(), 2);
        assert!(
            a.span_residual_global
                .is_some_and(|q| q.iter().all(|v| v.abs() < 1e-7)),
            "{:?}",
            a.span_residual_global
        );
        let z = r.line.a[2];
        let n = if z == 1.5 {
            soll
        } else {
            let g = (4. + 2. * (1.5 - z)) * 6.;
            let lin = (3. - z) * (2. + 4. * z / 3. + 6.) / 2.;
            222. + 1.35 * (g + lin + 11.)
        };
        let ist = -a.section_force.as_ref().unwrap().local[0];
        assert!(
            (n - ist).abs() < 1e-5,
            "{z} m · {n} erwartet, {ist} aus Ufer"
        );
    }
}
