use super::*;
use crate::{
    entwurf::Stand,
    fem,
    norm::{Aktion, Ansatz, Art as Lastart},
    plan::Plan,
    system::{Lager, Last},
};
use std::collections::BTreeMap;
fn probe(at: bool) -> (Plan, System, Eingabe) {
    let land = if at { "AT" } else { "DE" }.to_owned();
    let region = if at { "Tirol" } else { "Bayern" }.to_owned();
    let id = format!("struct-local-ec9-{land}");
    let p = Plan::lokaler_stand(crate::plan::Bezug {
        digest: hash(&id),
        projekt_id: id,
        revision: "Lokal".into(),
        beispiel: false,
    });
    let mut s = System {
        name: format!("Aluminium · synthetischer Test {land}"),
        revision: "EC9-01".into(),
        teilung: 4,
        pruefer: "Softwaretest".into(),
        annahmen: "Gleichlast auf Einfeldträger. Aluminium mit axialer Druckkraft am Loslager."
            .into(),
        ..Default::default()
    };
    let id = "AL-01".to_string();
    s.teile.push(Körper {
        id: id.clone(),
        rolle: Rolle::Tragend,
        punkte: Some([[0.; 3], [3., 0., 0.]]),
        versatz: Some([0.; 3]),
        gelenke: Some([false; 2]),
        b: if at{0.1}else{0.08},
        h: 0.1,
        stahlprofil: Some(serde_json::from_value(json!({"form":if at{"RohrWarm"}else{"KastenWarm"},"steg_mm":5.0,"gurt_mm":0.0,"radius_mm":if at{0.}else{8.},"innenradius_mm":if at{0.}else{3.}})).unwrap()),
        material: if at{"EN AW-6060 T6"}else{"EN AW-6082 T6"}.into(),
        e_gpa: 70.,g_gpa:Some(27.),
        nu: Some(0.3),
        wichte: Some(27.),
        ..Default::default()
    });
    for j in [false, true] {
        s.lager.push(Lager {
            ort: [if j { 3. } else { 0. }, 0., 0.],
            fix: [!j, true, true, true, false, false],
            ..Default::default()
        });
    }

    for (fall, v, punkt) in [
        ("G", [0., 0., -0.3], None),
        ("Q", [0., 0., -0.5], None),
        ("Q", [-4., 0., 0.], Some([3., 0., 0.])),
    ] {
        s.lasten.push(Last {
            id: id.clone(),
            fall: fall.into(),
            v,
            punkt,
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

    let t = Stab {
        id,
        zeugnis: info.clone(),
        werkstoff: katalog()
            .into_iter()
            .find(|x| {
                x.aw == if at { "6060" } else { "6082" }
                    && x.zustand == "T6"
                    && x.produkt.contains("EP")
            })
            .unwrap(),
        naehte: if at {
            vec![Naht {
                x: 1.5,
                partner: 5.,
                zwischen: Some(60.),
                beleg: info.clone(),
                ..Default::default()
            }]
        } else {
            vec![]
        },
        schweissbeleg: info.clone(),
        auslagerung: Some(4.),
        temperatur_ok: true,
        knick: [3.; 2],
        gehalten: true,
        lagerung: info.clone(),
        gzg: info.clone(),
        grenzen: [[15., 15., 12.]; 3],
        national: true,
        details: true,
        stabil: true,
        ..Default::default()
    };
    let mut e = Eingabe {
        land,
        region,
        norm: if at { AT } else { DE }.into(),
        geltung: info.clone(),
        parameter: info,
        probe: true,
        gamma1: 1.1,
        gamma2: 1.25,
        staebe: vec![t],
    };
    e.staebe[0].stand = e.staebe[0].key(&e, &s.bestaetigt);
    (p, s, e)
}
#[test]
fn lasten_und_steifigkeit() {
    let (p, s, mut e) = probe(false);
    let mut m = s.netz(&p).unwrap();
    let l = fem::rechnen(&m, false).unwrap();
    let ctx = eframe::egui::Context::default();
    crate::design::style(&ctx);
    let mut sicht = Sicht::default();
    let mut eingabe = Some(e.clone());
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

    let check = |m: &Netz, e: &Eingabe| e.staebe[0].rechnen(e, &s, &s.bestaetigt, Some((m, &l)));
    check(&m, &e).unwrap();
    let mut falsch = s.clone();
    falsch.teile[0].material = "EN AW-6082 T66".into();
    assert!(e.staebe[0].basis(&e, &falsch, &s.bestaetigt).is_err());
    e.staebe[0].knick[0] = 4.;
    assert!(check(&m, &e).is_err());
    e.staebe[0].knick[0] = 3.;
    m.querschnitte.get_mut("AL-01").unwrap()[1] *= 1.1;
    assert!(check(&m, &e).is_err());
}
#[test]
fn traeger_und_waermeeinfluss() {
    let mut dateien = vec![];
    for at in [false, true] {
        let (p, s, e) = probe(at);
        let e: Eingabe = serde_json::from_value(json!(e)).unwrap();
        let m = s.netz(&p).unwrap();
        let l = fem::rechnen(&m, false).unwrap();
        let r = ausgabe(&e, &s, &s.bestaetigt, &m, &l);
        let v = &r["members"][0];
        assert!(v["blocked"].is_null(), "{v}");
        let c = v["cases"].as_array().unwrap();
        let u = &c
            .iter()
            .find(|v| {
                v["combination"]["kind"] == "ULS_STR"
                    && v["combination"]["factors"]["G"] == 1.35
                    && v["combination"]["factors"]["Q"] == 1.5
            })
            .unwrap()["check"];
        let nah = |x: &Value, y: f64| {
            assert!(
                (x.as_f64().unwrap() - y).abs() < 1e-6 * y.abs().max(1.),
                "{x} ≠ {y}"
            )
        };
        nah(&u["stabilityBound"]["maxCompressionAndAbsMoments"][0], 6.);
        nah(
            &u["stabilityBound"]["maxCompressionAndAbsMoments"][1],
            1.155 * 9. / 8.,
        );
        if at {
            let i = PI * (100f64.powi(4) - 90f64.powi(4)) / 64.;
            nah(
                &v["stability"]["achsen"][0]["ncr"],
                PI * PI * 70000. * i / 9e9,
            );
            nah(&v["zones"][0]["von"], 1.48);
            nah(&u["station"]["fd"], 60. / 1.1);
            let g = &c
                .iter()
                .find(|v| {
                    v["combination"]["kind"] == "SLS_CHAR" && v["combination"]["factors"]["Q"] == 1.
                })
                .unwrap()["check"];
            nah(
                &json!(g["z_mm"]["wert"].as_f64().unwrap().abs()),
                5. * 0.8 * 3000f64.powi(4) / 384. / 70000. / i,
            );
            let mut t = e.staebe[0].clone();
            t.naehte[0].wig = true;
            let pr = Profil::lesen(&s.teile[0]).unwrap();
            let zone = t.zonen(&pr).unwrap();
            assert_eq!(zone[0].breite, 30.);
            assert_eq!(zone[0].r0, 48. / 140.);
            t.naehte[0].partner = 7.;
            assert!(t.zonen(&pr).is_err());
        }
        let mut stand = Stand::neu(&p);
        stand.system = s.clone();
        stand.aluminium = Some(e.clone());
        let bericht = crate::arbeit::erneut(&p, &stand).unwrap();
        assert_eq!(bericht["aluminiumDesign"], r);
        assert!(bericht.get("steelDesign").is_none());
        let stab = &bericht["memberResults"][0];
        assert!(stab["aluminiumSection"].is_object());
        assert!(stab.get("steelSection").is_none());
        assert!(stab["envelopeM"].is_array() && stab["sectionM"].is_null());
        let mut konflikt = stand.clone();
        konflikt
            .stahlbau
            .insert("AL-01".to_string(), Default::default());
        assert!(crate::arbeit::erneut(&p, &konflikt)
            .unwrap_err()
            .contains("Baustoff"));
        if std::env::var_os("STRUCT_ALUMINIUM_ORDNER").is_some() {
            let data = serde_json::to_value(&stand).unwrap();
            let entwurf = json!({"format":"kionov.fach/1","modul":crate::profil::ID,"quelle":p.bezug,"entwurf":data});
            for (end, v) in [("", entwurf), ("-Bericht", bericht)] {
                dateien.push((format!("Aluminium-{}{end}.json", e.land), v));
            }
        }
    }
    if let Some(dir) = std::env::var_os("STRUCT_ALUMINIUM_ORDNER") {
        use std::io::Write;
        let o = std::path::Path::new(&dir);
        assert!(o.is_absolute() && o.is_dir());
        for (name, v) in dateien {
            let path = o.join(name);
            let bytes = serde_json::to_vec_pretty(&v).unwrap();
            if !path.exists() {
                std::fs::File::create_new(&path)
                    .unwrap()
                    .write_all(&bytes)
                    .unwrap();
            }
            assert_eq!(
                std::fs::read(path).unwrap(),
                bytes,
                "Vorhandene Datei weicht ab, keine Überschreibung"
            );
        }
    }
}
