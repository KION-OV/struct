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
    let id = format!("struct-local-bw-test-{}", if at { "AT" } else { "DE" });
    let p = Plan::lokaler_stand(crate::plan::Bezug {
        digest: hash(&id),
        projekt_id: id,
        revision: "Lokal".into(),
        beispiel: false,
    });
    let text = "Synthetische Prüfannahme, keine bauaufsichtliche Geltung".to_string();
    let mut s=System{name:"EC2 · synthetische Wand".into(),revision:"BW-1".into(),pruefer:"Softwaretest".into(),annahmen:"Ideale Scheibe unter gleichförmiger Last, ohne Eigengewicht. Vollflächige Lagerung modelliert durch Randknoten. Eigenspannungen und Anschlussdetails nicht enthalten.".into(),teilung:1,..Default::default()};
    let id = "BW-01".to_string();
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
        aussparungen: if at {
            vec![vec![pt(1., 1.), pt(2., 1.), pt(2., 2.), pt(1., 2.)]]
        } else {
            vec![]
        },
        kontur: vec![pt(0., 0.), pt(3., 0.), pt(3., 3.), pt(0., 3.)],
        punkte: Some([pt(0., 0.), pt(3., 3.)]),
        gelenke: Some([false; 2]),
        versatz: Some([0.; 3]),
        b: 0.24,
        e_gpa: 33.,
        nu: Some(0.),
        material: "C30/37 · Softwaretest".into(),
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
    if at {
        s.lasten.push(Last {
            id: id.clone(),
            fall: "Q".into(),
            v: [0.8, -0.6, 0.],
            ..Default::default()
        });
        s.annahmen="Synthetische gedrehte Stahlbetonwand mit Fenster und 1 kN/m² Querlast, oben und unten gehalten. Öffnungsränder gesondert.".into();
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
        id,
        name: "EG · Wandfeld".into(),
        rand: 0.24,
        schnitte: vec![0.75, 2.25],
        fck: 30.,
        fyk: 500.,
        ecm: 33000.,
        fct: 2.9,
        dg: 16.,
        cmin: 30.,
        decke: [35.; 2],
        stahl: [[Stab { d: 12., s: 150. }, Stab { d: 14., s: 150. }]; 2],
        dicke_min: 120.,
        l0: 3.,
        phi: Some(1.5),
        theta: 0.005,
        lambda_at: 25.,
        wk: 0.3,
        riss_as: [700.; 2],
        material: text.clone(),
        lagerung: text.clone(),
        risse: text.clone(),
        details: text.clone(),
        d_beleg: if at { String::new() } else { text.clone() },
        fachlich: true,
        symmetrisch: true,
        ..Default::default()
    };
    let mut e = Eingabe {
        land,
        region,
        norm: if at { AT } else { DE }.into(),
        geltung: text.clone(),
        quelle: if at {
            format!("{AT} · synthetische Prüfwerte zu 5.8, 6, 7, 9.6. Keine nationalen Vorgaben")
        } else {
            text
        },
        probe: true,
        regeln: if at {
            Regeln {
                gc: 1.5,
                gs: 1.15,
                acc: 1.,
                strebe: 0.5,
                crdc: 0.12,
                vmin: 0.035,
                k1: 0.15,
                vert: 0.002,
                kraft: 0.,
                hoch: 0.003,
                n_lim: 0.3,
                vmax: 0.04,
                horizontal: 0.25,
                hhoch: 0.5,
                hmin: 0.001,
                sv: 350.,
                sh: 350.,
                durchmesser: 0.25,
                s_c: 0.6,
                s_qp: 0.45,
                s_s: 0.8,
                k3: 3.4,
                k4: 0.34,
            }
        } else {
            Regeln::de()
        },
        waende: vec![w],
    };
    e.waende[0].stand = e.waende[0].key(&e, &s.bestaetigt);
    (p, s, e)
}
#[test]
fn gesamtwand() {
    let mut export = vec![];
    for at in [false, true] {
        let (p, s, e) = beispiel(at);
        let m = s.netz(&p).unwrap();
        let l = fem::rechnen(&m, false).unwrap();
        let r = ausgabe(&e, &s, &s.bestaetigt, &m, &l);
        let w = &r["walls"][0];
        assert!(w["blocked"].is_null(), "{w}");
        assert_eq!(w["reviewCurrent"], true);
        let cases = w["cases"].as_array().unwrap();
        assert_eq!(cases.len(), m.design.len());
        let a = cases
            .iter()
            .find(|f| {
                f["combination"]["kind"] == "ULS_STR"
                    && f["combination"]["factors"]["G"] == 1.35
                    && f["combination"]["factors"]["Q"] == 1.5
            })
            .unwrap();
        for f in cases {
            for z in f["rows"].as_array().unwrap() {
                assert!(z["check"]["blocked"].is_null(), "{z}");
            }
        }
        let schnitt = &a["cuts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["height"] == 1.5 && c["side"] == "above")
            .unwrap()["segments"];
        if at {
            assert!((w["mesh"]["flaeche"].as_f64().unwrap() - 8.).abs() < 1e-6);
            assert_eq!(schnitt.as_array().unwrap().len(), 2);
            assert_eq!(w["criteriaMet"], false);
            assert!(a["rows"].as_array().unwrap().iter().any(|r| r["wall"][4]
                .as_f64()
                .unwrap()
                .abs()
                > 1e-4));
        } else {
            assert_eq!(
                w["criteriaMet"], true,
                "{} {}",
                w["open"], w["failedCaseElement"]
            );
            for z in a["cuts"].as_array().unwrap() {
                let v = z["segments"][0]["Nv_Vh_Mv_Mhv_Qv_Mplane"][0]
                    .as_f64()
                    .unwrap();
                assert!((v + 222.).abs() < 1e-5, "{v}");
            }
            let mut alt = e.clone();
            alt.waende[0].stahl[1][1].s = 160.;
            assert_eq!(
                ausgabe(&alt, &s, &s.bestaetigt, &m, &l)["walls"][0]["reviewCurrent"],
                false
            );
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
        stand.betonwand = Some(e.clone());
        export.push((p, e.land, stand));
    }
    if let Some(dir) = std::env::var_os("STRUCT_BETONWAND_ORDNER") {
        let o = std::path::Path::new(&dir);
        assert!(o.is_absolute() && o.is_dir());
        for (p, land, stand) in export {
            let path = o.join(format!("Betonwand-{land}.json"));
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
            let r = ausgabe(neu.betonwand.as_ref().unwrap(), s, &s.bestaetigt, &m, &l);
            let b = &r["walls"][0];
            assert_eq!(b["reviewCurrent"], true);
            println!(
                "{land} · {} Kombinationen · {} Dreiecke · η {} · offen {} · Überschreitungen {}",
                b["cases"].as_array().unwrap().len(),
                b["mesh"]["felder"].as_array().unwrap().len(),
                b["eta"],
                b["open"],
                b["failedCaseElement"].as_array().unwrap().len()
            );
        }
    }
}
