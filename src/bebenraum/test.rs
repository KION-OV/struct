use super::*;
use crate::{
    bilanz::Rolle,
    entwurf::{self, Stand},
    erdbeben::{Ebene, Quelle},
    fem,
    norm::{Aktion, Ansatz, Art},
    plan::Plan,
    system::{Körper, Lager, Last},
};
const TEST: &str = "Reine Softwareprüfung · frei gewählte Parameter, keine Landesgeltung";
fn probe(land: &str, region: &str) -> (Plan, Stand) {
    let at = land == "AT";
    let id = format!("struct-local-bebenraum-{land}");
    let p = Plan::lokaler_stand(crate::plan::Bezug {
        digest: hash(&id),
        projekt_id: id,
        revision: "Lokal".into(),
        beispiel: false,
    });
    let mut s = System {
        name: "Softwaretest".into(),
        revision: "1".into(),
        teilung: 1,
        pruefer: "Test".into(),
        ..Default::default()
    };
    let stab = |id: &str, a, b| Körper {
        id: id.into(),
        rolle: Rolle::Tragend,
        punkte: Some([a, b]),
        versatz: Some([0.; 3]),
        gelenke: Some([false; 2]),
        b: 0.25,
        h: 0.4,
        e_gpa: 30.,
        nu: Some(0.2),
        material: "Test".into(),
        ..Default::default()
    };

    s.annahmen="Synthetischer zweigeschossiger Rahmen. Konzentrierte Massen, keine weiteren Gewichte. Prüfwerte ohne normative Geltung.".into();
    let punkte = [[0., 0.], [4., 0.], [4., 3.], [0., 3.]];
    for stock in 1..=2 {
        let z = stock as f64 * 3.;
        for (i, [x, y]) in punkte.into_iter().enumerate() {
            let a = [x, y, z - 3.];
            let b = [x, y, z];
            let id = format!("S-{stock}-{i}");
            s.teile.push(stab(&id, a, b));
            if stock == 1 {
                s.lager.push(Lager {
                    ort: a,
                    fix: [true; 6],
                    ..Default::default()
                })
            }
            for (k, mass) in [("G", 9.), ("Q", 4.)] {
                s.lasten.push(Last {
                    fall: k.into(),
                    id: id.clone(),
                    punkt: Some(b),
                    v: [0., 0., -mass * G],
                    ..Default::default()
                })
            }
            let [xx, yy] = punkte[(i + 1) % 4];
            s.teile
                .push(stab(&format!("R-{stock}-{i}"), b, [xx, yy, z]));
        }
    }
    let mut n = Ansatz {
        country: land.into(),
        region: region.into(),
        basis: if at {
            "ÖNORM EN 1990:2013-03-15 + ÖNORM B 1990-1:2013-01-01"
        } else {
            "DIN EN 1990:2010-12 + DIN EN 1990/NA:2010-12"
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
            psi: Some([0.7, 0.6, 0.5]),
            alpha: 1.,
            quelle: TEST.into(),
            kategorie: "Q".into(),
            ..Default::default()
        },
    );
    s.norm = Some(n);
    s.bestaetigt = s.stand(&p);
    let m = s.netz(&p).unwrap();
    let l = fem::rechnen(&m, false).unwrap();
    let mut v = Basis {
        erforderlich: Some(true),
        vertikal: Some(true),
        grund: TEST.into(),
        land: land.into(),
        region: region.into(),
        ausgabe: if at {
            "ÖNORM B 1998-1:2017-07-01"
        } else {
            "DIN EN 1998-1/NA:2023-11"
        }
        .into(),
        ort: TEST.into(),
        boden: TEST.into(),
        bedeutung: TEST.into(),
        gefahr: TEST.into(),
        fundstelle: TEST.into(),
        steifigkeit: TEST.into(),
        ebenen: vec![
            Ebene {
                name: "EG".into(),
                z: 3.,
                lx: 4.,
                ly: 3.,
            },
            Ebene {
                name: "OG".into(),
                z: 6.,
                lx: 4.,
                ly: 3.,
            },
        ],
        spektrum: Spektrum {
            tabelle: vec![[0., 2.], [5., 2.]],
            ..Default::default()
        },
        daempfung: 0.05,
        qd: 1.,
        nu: 0.5,
        grenze: 0.005,
        exz: 0.05,
        lambda: 1.,
        ziel: 0.95,
        anzahl: 24,
        ..Default::default()
    };
    for name in ["G", "Q"] {
        v.massen.insert(
            name.into(),
            Quelle {
                aktiv: Some(true),
                phi: Some(0.5),
                grund: TEST.into(),
            },
        );
    }
    let b = v.modell(&s, &m, &l).unwrap();
    let stop = AtomicBool::new(false);
    let mo = modal::loesen(&v, &m, &b, &stop).unwrap();

    v.bezugsform =
        std::array::from_fn(|i| 1 + mo.formen.iter().position(|f| f.anteil[i] > 0.3).unwrap());
    let mut raum = Eingabe {
        z: if at {
            Spektrum {
                agr: 1.2,
                gamma: 1.,
                boden: 1.,
                q: 1.2,
                tb: 0.02,
                tc: 0.1,
                td: 1.,
                beta: 0.2,
                ..Default::default()
            }
        } else {
            Spektrum {
                tabelle: vec![[0., 1.5], [5., 1.5]],
                ..Default::default()
            }
        },
        plateau: 2.5,
        qdz: 1.,
        quelle: TEST.into(),
        richtung: TEST.into(),
        anteil: if at { Some(0.3) } else { None },
        vergroessern: Some(true),
        stabilitaet: TEST.into(),
        regel: TEST.into(),
        scheibe: Some(false),
        symmetrie: Some(true),
        kompakt: Some(true),
        stetig: Some(true),
        klasse: "DCM".into(),
        duktil: TEST.into(),
        qmax: 2.,
        qh: 1.5,
        tc: 0.4,
        q0: [1.5; 2],
        kapazitaet: [Some(3.), None],
        stand: String::new(),
    };
    raum.stand = schluessel(&raum, &v, &s.bestaetigt);
    let mut ab = Stand::neu(&p);
    ab.system = s;
    ab.erdbeben = Some(v);
    ab.bebenraum = Some(raum);
    (p, ab)
}
#[test]
fn ersatzkraft_im_gesamtlauf() {
    for (land, region) in [("DE", "Bayern"), ("AT", "Tirol")] {
        let (p, a) = probe(land, region);
        crate::erdbeben::ersatz::probe(&p, a, land);
    }
}
#[test]
fn vertikal_und_raum() {
    let mut dateien = vec![];
    for (land, region) in [("DE", "Bayern"), ("AT", "Tirol")] {
        let (p, ab) = probe(land, region);
        let tmp = std::env::temp_dir().join(format!("{}.json", Plan::neu().bezug.projekt_id));
        entwurf::speichern(&tmp, &p, &ab).unwrap();
        let neu = entwurf::lesen(&tmp, &p).unwrap();
        assert_eq!(ab, neu);
        let s = &neu.system;
        let run = &s.bestaetigt;
        let v = neu.bebenraum.as_ref().unwrap();
        let b = neu.erdbeben.as_ref().unwrap();
        let m = s.netz(&p).unwrap();
        let l = fem::rechnen(&m, false).unwrap();
        let r = ausgabe(v, s, run, &m, &l, Some(b));
        assert!(r["block"].is_null(), "{}", r["block"]);
        let nah = |x: &Value, y: f64| assert!((x.as_f64().unwrap() - y).abs() < 1e-6, "{x} ≠ {y}");
        nah(&r["movingMassT"], 80.);
        nah(&r["gravityKN"], 88. * G);
        nah(&r["storeys"][0]["PtotKN"], 88. * G);
        nah(&r["storeys"][1]["PtotKN"], 44. * G);
        for k in 0..3 {
            nah(&r["coverage"][k], 1.)
        }
        // Zwei gleiche axiale Federn in Reihe, je Geschoss 10 t pro Stützenlinie.
        let k = 30e6 * 0.25 * 0.4 / 3.;
        let mut vert = vec![];
        for a in r["modes"].as_array().unwrap() {
            if a["fraction"][2].as_f64().unwrap() > 1e-5 {
                vert.push(a)
            }
        }
        assert_eq!(vert.len(), 2);
        let mut base = vec![];
        for (form, faktor) in vert
            .iter()
            .zip([(3. - 5_f64.sqrt()) / 2., (3. + 5_f64.sqrt()) / 2.])
        {
            let t = std::f64::consts::TAU * (10. / (k * faktor)).sqrt();
            nah(&form["periodS"], t);
            let u = 2. - faktor;
            let masse = 40. * (1. + u).powi(2) / (1. + u * u);
            nah(&form["effectiveMassT"][2], masse);
            base.push(masse * v.sd(t).unwrap());
        }
        let ratio = vert[1]["periodS"].as_f64().unwrap() / vert[0]["periodS"].as_f64().unwrap();
        let roh = 8. * 0.05_f64.powi(2) * (1. + ratio) * ratio.powf(1.5)
            / ((1. - ratio.powi(2)).powi(2) + 4. * 0.05_f64.powi(2) * ratio * (1. + ratio).powi(2));
        nah(
            &r["baseReaction"][2]["cqc"][2],
            (base[0].powi(2) + base[1].powi(2) + 2. * roh * base[0] * base[1]).sqrt(),
        );
        assert_eq!(r["regularity"]["numericAndDeclaredCriteria"], false);
        assert_eq!(r["ductility"]["capacityOpen"], true);
        assert_eq!(r["barEffects"].as_array().unwrap().len(), m.staebe.len());
        let mut alt = b.clone();
        alt.ebenen[0].lx += 1.;
        assert!(ausgabe(v, s, run, &m, &l, Some(&alt))["block"].is_string());
        let mut klein = b.clone();
        klein.anzahl = 3;
        assert!(rechnen(v, &klein, s, run, &m, &l, &AtomicBool::new(false))
            .map_or(true, |x| x["block"].is_string()));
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
                            sicht.zeigen(ui, s, &mut eing, run, Some((&m, &l)), Some(b))
                        });
                    });
                },
            );
        }
        assert_eq!(eing.as_ref().unwrap(), v);
        println!(
            "{land} · Abdeckung {} · Basis Z {} · {}",
            r["coverage"], r["baseReaction"][2]["cqc"][2], r["stability"]
        );
        dateien.push((land, neu, tmp));
    }
    if let Some(dir) = std::env::var_os("STRUCT_BEBENRAUM_ORDNER") {
        use std::io::Write;
        for (land, ab, tmp) in dateien {
            let path = std::path::Path::new(&dir).join(format!("Bebenraum-{land}.json"));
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
