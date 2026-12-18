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
    let id = format!("struct-local-pt-{land}");
    let p = Plan::lokaler_stand(crate::plan::Bezug {
        digest: hash(&id),
        projekt_id: id,
        revision: "Lokal".into(),
        beispiel: false,
    });
    let mut s = System {
        name: format!("Spannbeton · synthetischer Test {land}"),
        revision: "EC2-01".into(),
        teilung: 4,
        pruefer: "Softwaretest".into(),
        annahmen: "Einfach gelagerter Rechteckstab, keine Spanngliedersatzlasten, EC2 separat."
            .into(),
        ..Default::default()
    };
    let id = "PT-01".to_string();
    s.teile.push(Körper {
        id: id.clone(),
        rolle: Rolle::Tragend,
        punkte: Some([[0.; 3], [12., 0., 0.]]),
        versatz: Some([0.; 3]),
        gelenke: Some([false; 2]),
        b: 0.65,
        h: 0.9,

        material: "C30/37 · synthetisch".into(),
        e_gpa: 33.,
        nu: Some(0.2),
        wichte: Some(25.),
        ..Default::default()
    });
    for j in [false, true] {
        s.lager.push(Lager {
            ort: [if j { 12. } else { 0. }, 0., 0.],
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
        v: [0., 0., -6.],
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

    let m = s.netz(&p).unwrap();
    let dauer = m
        .design
        .iter()
        .find(|k| k.kind == "SLS_QP" && k.factors.get("Q").is_some_and(|x| *x > 0.))
        .unwrap()
        .case
        .clone();
    let t = Träger {
        id,
        uebergabe: "G".into(),
        dauer,
        lastbeleg: s.annahmen.clone(),
        zulassung: format!("{} · erfundenes System S, Klasse 2", info),
        beton: info.clone(),
        verlust: info.clone(),
        exposition: format!("{} · alle GZG-Kombinationen", info),
        frei: true,
        fck: 30.,
        fct: 2.9,
        ec: 33000.,
        ec0: 30000.,
        fc0: 25.,
        fcm0: 32.,
        minimum: 30.,
        fyk: 500.,
        stahl: [900., 1800.],
        abstand: [55., 55.],
        fpk: 1860.,
        fp01: 1640.,
        ep: 195000.,
        ap: 300.,
        rohr: 54.,
        rand: 45.,
        licht: 40.,
        radius: 8.,
        anker: 450.,
        achse: 145.,
        anker_rand: 110.,
        profil: [450., 670., 450.],
        mu: 0.18,
        k: Some(0.005),
        phi: 1.6,
        schwinden: 250.,
        stunden: 100000.,
        rho: 2.5,
        gruppen: vec![
            Gruppe {
                name: "Mitte".into(),
                paar: false,
                seite: 0.,
                von_b: false,
                kraft: 370.,
                schlupf: Some(2.),
            },
            Gruppe {
                name: "Außen".into(),
                paar: true,
                seite: 180.,
                von_b: true,
                kraft: 360.,
                schlupf: Some(2.),
            },
        ],
        stand: String::new(),
    };
    let mut e = Eingabe {
        land,
        region,
        norm: if at { AT } else { DE }.into(),
        geltung: info.clone(),
        quelle: info,
        regeln: if at {
            Regeln {
                press: [0.78, 0.89],
                sofort: [0.73, 0.84],
                streu: [0.9, 1.1],
                druck: [0.58, 0.44],
                spann: 0.7,
                passiv: 0.78,
                spannfall: "SLS_CHAR".into(),
                deko: 80.,
                gc: 1.5,
                gs: 1.15,
                acc: 0.9,
            }
        } else {
            Regeln::de()
        },
        traeger: vec![t],
    };
    e.traeger[0].stand = e.traeger[0].key(&e, &s.bestaetigt);
    let mut ab = Stand::neu(&p);
    ab.system = s;
    ab.vorspannung = Some(e);
    (p, ab)
}
#[test]
fn traeger_und_verluste() {
    let mut export = vec![];
    for at in [false, true] {
        let (p, ab) = probe(at);
        let tmp = std::env::temp_dir().join(format!("{}.json", Plan::neu().bezug.projekt_id));
        entwurf::speichern(&tmp, &p, &ab).unwrap();
        let ab = entwurf::lesen(&tmp, &p).unwrap();
        let s = &ab.system;
        let run = &s.bestaetigt;
        let e = ab.vorspannung.as_ref().unwrap();
        let mut m = s.netz(&p).unwrap();
        let l = fem::rechnen(&m, false).unwrap();
        let r = ausgabe(e, s, run, &m, &l);
        let b = &r["beams"][0];
        assert!(b["blocked"].is_null(), "{}", b["blocked"]);
        assert_eq!(b["cases"].as_array().unwrap().len(), m.design.len());
        let mid = b["stations"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["source"]["xM"] == 6.)
            .unwrap();
        let v = &mid["calculation"];
        assert!((mid["source"]["values"][4].as_f64().unwrap() + 14.625 * 18.).abs() < 1e-6);
        assert!(v["P0KN"].as_f64().unwrap() > v["PmtKN"].as_f64().unwrap());
        assert!(v["losses"][0]["elasticKN"].as_f64().unwrap() > 0.);
        for c in b["cases"].as_array().unwrap() {
            if c["combination"]["kind"] == "ULS_STR" {
                for row in c["rows"].as_array().unwrap() {
                    assert!(row["checks"][0]["residualN"].as_f64().unwrap().abs() < 0.01)
                }
            }
        }
        let mut t = e.traeger[0].clone();
        let (_, g) = t.basis(e, s, run).unwrap();
        let q = t.gruppen[0].clone();
        t.mu = 0.;
        t.profil = [450.; 3];
        let z = t.spannen(g, &q).unwrap();
        let soll = q.kraft - t.ep * t.ap * 2. / 12000. / 1000.;
        assert!((z.start - soll).abs() < 1e-7 && (z.ende - soll).abs() < 1e-7);
        t.profil[1] = 900.;
        assert!(t.lage(g).is_err());
        let mut alt = e.clone();
        alt.traeger[0].gruppen[0].kraft += 1.;
        assert_eq!(
            ausgabe(&alt, s, run, &m, &l)["beams"][0]["reviewCurrent"],
            false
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
        let ende = m.staebe.last().unwrap().1;
        m.fix.get_mut(&ende).unwrap()[0] = true;
        assert!(e.traeger[0].rechnen(e, s, run, &m, &l).is_err());
        println!(
            "{} · P0 {} · Pmt {} · η {} · Dekompression verletzt {} · Fälle {}",
            e.land,
            v["P0KN"],
            v["PmtKN"],
            b["maxRatio"],
            b["decompressionViolation"],
            m.design.len()
        );
        export.push((e.land.clone(), ab, tmp))
    }
    if let Some(dir) = std::env::var_os("STRUCT_VORSPANNUNG_ORDNER") {
        use std::io::Write;
        for (land, ab, tmp) in export {
            let path = std::path::Path::new(&dir).join(format!("Vorspannung-{land}.json"));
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
