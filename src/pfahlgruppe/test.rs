use super::*;
use crate::{
    bilanz::Rolle,
    entwurf::{self, Stand},
    fem,
    norm::{Aktion, Ansatz},
    plan::Plan,
    system::{Körper, Lager, Last},
};
const TEST: &str = "Rein synthetische Prüfannahme · keine Projektgeltung";
fn probe(land: &str, region: &str) -> (Plan, Stand) {
    let id = format!("struct-local-pfahlgruppe-{land}");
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
    s.annahmen="Zwei Einzelstützen · 400 und 200 kN abwärts, Q 250 kN quer am rechten Kopf. Platte und Mantelzug separat.".into();
    for (x, id, g) in [(-1., "S1", 400.), (1., "S2", 200.)] {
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
        for (fall, z) in [("G", g), ("Q", 250.)] {
            if fall == "Q" && x < 0. {
                continue;
            }
            s.lasten.push(Last {
                fall: fall.into(),
                id: id.into(),
                punkt: Some(b),
                v: if fall == "G" {
                    [0., 0., -z]
                } else {
                    [0., z, 0.]
                },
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

    let mut g=Gruppe{id:"PG-01".into(),ort:[0.,0.,-1.],platte:[5.,4.,1.],wichte:24.,rand:0.3,abstand:0.9,
gutachten:format!("{TEST} · fiktive Bohrpfähle, keine Wasserlast, Pfahlgewicht in Nettowiderständen"),
steifigkeit:format!("{TEST} · isotrope horizontale und vertikale Nachgiebigkeit, freie Setzung 1 mm einschließlich Mantelzug"),
lastbeleg:s.annahmen.clone(),block:format!("{TEST} · Interaktion linear, Blockwerte je Stellung"),toleranz:TEST.into(),modell:true,
knoten:m.lager.iter().map(|&i|(i,m.punkte[i])).collect(),bindung:s.bestaetigt.clone(),grenzen:[25.,20.,12.,0.005],..Default::default()};
    let mut typ = Typ {
        name: "B60".into(),
        d: 0.6,
        l: 15.,
        kz: 100000.,
        kh: 25000.,
        quelle: format!("{TEST} · hypothetische Widerstände und Probebelastungen"),
        rt: 850.,
        rh: 550.,
        beton: format!(
            "{TEST} · Stahlbeton, lineare N-V-M-Hülle als Eingabe, kein zugelassener Widerstand"
        ),
        innen: [4000., 1100., 950., 900.],
        hebel: 2.,
        schaft: format!("{TEST} · oberste 2 m ausgeschlossen bei positiver Mantelreibung"),
        negativ: vec![Zone {
            oben: 0.,
            unten: 2.,
            tau: 10.,
        }],
        ..Default::default()
    };
    if de {
        typ.versuche = vec![3200., 3100., 3300.];
        typ.xi = [1.25, 1.15]
    } else {
        typ.rb = 1200.;
        typ.rs = 1400.;
    }
    g.typen.push(typ);
    for (i, xy) in [[-1.5, -1.], [1.5, -1.], [1.5, 1.], [-1.5, 1.]]
        .into_iter()
        .enumerate()
    {
        let id = format!("P{}", i + 1);
        for a in &g.pfaehle {
            g.paare.push(Paar {
                a: a.id.clone(),
                b: id.clone(),
                az: 0.1,
                ah: 0.05,
            })
        }
        g.pfaehle.push(Pfahl {
            id,
            typ: "B60".into(),
            xy,
            frei: Some(1.),
        });
    }
    for d in m.design.iter().filter(|d| familie(d.kind)) {
        for geo in [false, true] {
            if geo && d.kind != "ULS_STR" {
                continue;
            }
            let sls = d.kind.starts_with("SLS");
            let faktoren = if geo {
                BTreeMap::from([
                    ("G".into(), if d.factors["G"] > 1. { 1.25 } else { 1. }),
                    (
                        "Q".into(),
                        if d.factors.get("Q").is_some_and(|x| *x > 0.) {
                            1.4
                        } else {
                            0.
                        },
                    ),
                ])
            } else {
                BTreeMap::new()
            };
            let beton = if geo { faktoren["G"] } else { d.factors["G"] };
            g.faelle.push(Fall {
                name: format!("{} {}", if geo { "GEO" } else { d.kind }, d.case),
                situation: "Synthetische Dauerstellung".into(),
                beleg: format!("{TEST} · eigene Rechenfaktoren, kein nationaler Ansatz"),
                vorlage: d.case.clone(),
                geo,
                faktoren,
                beton,
                negativ: Some(if sls { 1. } else { beton }),
                zusatz: Some(0.),
                widerstand: [1.4, 1.3, 1.4, 1.5, 1.2],
                gruppe: [5400., 1600., 1300.],
                reduktion: [0.9, 0.9, 0.9],
            });
        }
    }
    let mut e = Eingabe {
        land: land.into(),
        region: region.into(),
        norm: if de { DE } else { AT }.into(),
        geltung: TEST.into(),
        gruppen: vec![g],
    };
    e.gruppen[0].stand = e.gruppen[0].key(&e, &s.bestaetigt);
    ab.pfahlgruppe = Some(e);
    (p, ab)
}
fn nah(x: &Value, y: f64) {
    assert!((x.as_f64().unwrap() - y).abs() < 1e-6, "{x} ≠ {y}")
}
#[test]
fn raumgruppe() {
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
        let e = neu.pfahlgruppe.as_ref().unwrap();
        let m = s.netz(&p).unwrap();
        let l = fem::rechnen(&m, false).unwrap();
        let r = ausgabe(e, s, run, &m, &l);
        let b = &r["foundations"][0];
        assert_eq!(b["reviewCurrent"], true, "{} {}", b["block"], b["missing"]);
        assert_eq!(b["missing"], json!([]));
        let f = b["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| {
                f["kind"] == "SLS_CHAR" && f["source"]["referenceCombination"]["factors"]["Q"] == 1.
            })
            .unwrap();
        for (x, y) in f["source"]["resultant"]
            .as_array()
            .unwrap()
            .iter()
            .zip([0., 250., -1080., -1000., -200., 250.])
        {
            nah(x, y)
        }
        let g = &e.gruppen[0];
        for (p, a) in g.pfaehle.iter().zip(f["piles"].as_array().unwrap()) {
            let [x, y] = p.xy;
            let n = 270. + 250. * y - 200. * x / 9.;
            nah(&a["headCompression"], n);
            nah(&a["forceXYZ"][0], -250. * y / 13.);
            nah(&a["forceXYZ"][1], 62.5 + 250. * x / 13.);
            nah(&a["downdragKN"], 12. * PI);
            nah(&a["service"]["settlementMm"], 1. + (0.9 * n + 108.) / 100.);
        }
        assert!(f["piles"][1]["maxTension"].as_f64().unwrap() > 0.);
        if land == "DE" {
            let geo = b["cases"]
                .as_array()
                .unwrap()
                .iter()
                .find(|f| f["kind"] == "ULS_GEO")
                .unwrap();
            nah(&geo["piles"][0]["geo"]["origin"]["Rck"], 2560.);
        }
        let mut alt = e.clone();
        alt.gruppen[0].pfaehle[0].xy[0] += 0.1;
        assert_eq!(
            ausgabe(&alt, s, run, &m, &l)["foundations"][0]["reviewCurrent"],
            false
        );
        let mut instabil = g.clone();
        instabil.paare[0].az = 0.99;
        instabil.paare[1].az = 0.99;
        assert!(instabil.rechnen(e, s, run, &m, &l).is_err());
        let mut defekt = g.clone();
        defekt
            .faelle
            .iter_mut()
            .find(|f| f.geo)
            .unwrap()
            .faktoren
            .clear();
        assert_eq!(
            defekt.rechnen(e, s, run, &m, &l).unwrap()["blockedCases"],
            true
        );
        let mut sicht = Sicht::default();
        let mut eing = Some(e.clone());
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
                            .show(ui, |ui| sicht.zeigen(ui, s, &mut eing, run, Some((&m, &l))));
                    });
                },
            );
        }
        assert_eq!(eing.as_ref().unwrap(), e);
        println!(
            "{land} · {} Fälle · {}",
            b["cases"].as_array().unwrap().len(),
            b["maxima"]
        );
        dateien.push((land, neu, tmp));
    }
    if let Some(dir) = std::env::var_os("STRUCT_PFAHLGRUPPE_ORDNER") {
        use std::io::Write;
        for (land, ab, tmp) in dateien {
            let path = std::path::Path::new(&dir).join(format!("Pfahlgruppe-{land}.json"));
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
