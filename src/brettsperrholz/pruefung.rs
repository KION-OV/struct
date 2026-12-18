//! Physikalische Vergleichswerte und bewusst ungültige Zuordnungen.
use super::*;
use crate::{
    arbeit, entwurf, fem,
    linienlager::Linie,
    norm::Aktion,
    plan::Plan,
    system::{Lager, Last},
};
use std::{path::PathBuf, sync::atomic::AtomicBool};
const ID: &str = "CLT-01";
const QUELLE: &str = "Synthetischer Softwaretest ohne bauaufsichtliche Projektgeltung";
const X: f64 = 2.8;
const Y: f64 = 2.4;
fn nahe(a: f64, b: f64) {
    assert!(nah(a, b), "{a:.10} ≠ {b:.10}");
}
fn basis() -> (PathBuf, Plan) {
    let tmp = std::env::temp_dir().join(Plan::neu().bezug.projekt_id);
    std::fs::create_dir_all(&tmp).unwrap();
    let path = tmp.join("Brettsperrholz.kplan");
    crate::kplan::brettsperrholz_test::quelle(&path);
    (
        path.clone(),
        Plan::oeffnen(&path, &AtomicBool::new(false)).unwrap(),
    )
}
fn beispiel(plan: &Plan, at: bool) -> entwurf::Stand {
    let mut stand = entwurf::Stand::neu(plan);
    stand.markierung = Some(ID.into());
    let s = &mut stand.system;
    s.teilung = 8;
    s.pruefer = QUELLE.into();
    s.annahmen="Einzelfeld 2,8 × 2,4 m. KLH 5s 140 DL auf vier starren Linien. Eigengewicht mit 5 kN/m³ und Nutzlast 2 kN/m². Synthetischer Vergleich.".into();
    for t in &mut s.teile {
        t.offen.clear();
        if t.id != ID {
            t.rolle = Rolle::Nichttragend;
            t.grund = "Hüllgeometrie des isolierten Prüfbeispiels.".into();
        } else {
            assert_eq!(t.material, "KLH 5s 140 DL");
            nahe(t.b, 0.14);
            t.rolle = Rolle::Tragend;
            t.versatz = Some([0.; 3]);
            t.gelenke = Some([false; 2]);
            t.wichte = Some(5.);
            t.grund = "PLAN-Produktschicht auf vier vertikalen Linienlagern.".into();
        }
    }
    let ring = ringe(teil(s, ID).unwrap()).unwrap().remove(0);
    for (i, (&a, &b)) in ring.iter().zip(ring.iter().cycle().skip(1)).enumerate() {
        s.linienlager.push(Linie {
            name: format!("Rand {}", i + 1),
            id: ID.into(),
            a,
            b,
            fix: [false, false, true],
            beleg: QUELLE.into(),
            ..Default::default()
        });
    }
    for i in [0, 1] {
        s.lager.push(Lager {
            ort: ring[i],
            fix: [i == 0, true, false, false, false, false],
            ..Default::default()
        });
    }
    s.lasten = vec![
        Last {
            id: ID.into(),
            fall: "G".into(),
            eigengewicht: true,
            ..Default::default()
        },
        Last {
            id: ID.into(),
            fall: "Q".into(),
            v: [0., 0., -2.],
            ..Default::default()
        },
    ];
    s.norm = Some(Ansatz {
        country: if at { "AT" } else { "DE" }.into(),
        region: if at { "Tirol" } else { "Bayern" }.into(),
        generation: 1,
        probe: true,
        geltung: QUELLE.into(),
        basis: if at {
            "ÖNORM EN 1990:2013-03-15 + ÖNORM B 1990-1:2013-01-01"
        } else {
            "DIN EN 1990:2010-12 + DIN EN 1990/NA:2010-12 + A1:2024-05"
        }
        .into(),
        aktionen: BTreeMap::from([
            (
                "G".into(),
                Aktion {
                    art: Art::G,
                    kategorie: "Eigengewicht".into(),
                    gamma: [1., 1.35],
                    quelle: QUELLE.into(),
                    ..Default::default()
                },
            ),
            (
                "Q".into(),
                Aktion {
                    art: Art::Q,
                    kategorie: "Nutzung A".into(),
                    gamma: [0., 1.5],
                    psi: Some([0.7, 0.5, 0.3]),
                    alpha: 1.,
                    quelle: QUELLE.into(),
                    ..Default::default()
                },
            ),
        ]),
        ..Default::default()
    });
    let mut v = Eingabe::neu(s);
    v.geltung = QUELLE.into();
    v.dauer.insert(
        "Q".into(),
        Einwirkung {
            klasse: Dauer::Mittel,
            beleg: QUELLE.into(),
        },
    );
    let mut p = Platte::neu(s, ID);
    assert_eq!(p.aufbau.katalog().unwrap().0, "5s-140-tl");
    p.aufbau.winkel_grad = if at { 90. } else { 0. };
    p.aufbau.produktbeleg = format!("{QUELLE} · KLH 5s 140 DL · Werk K · ETA-06/0138, Anhänge 2–4");
    p.name = "Deckenfeld KLH 5s 140 DL".into();
    p.nk = if at { 2 } else { 1 };
    p.breite_mm = [1000.; 2];
    p.kv = [1.; 2];
    p.detail="Vollflächige ungestörte Platte ohne Ausklinkung. Vier durchgehende Linienlager. Vergleichsstreifen 1 m.".into();
    p.masse = "Synthetische Wichte 5 kN/m³ · Eigengewicht aus der PLAN-Dicke.".into();
    p.gzg = Grenzen {
        quelle: QUELLE.into(),
        netto: if at {
            Netto::Charakteristisch
        } else {
            Netto::Quasi
        },
        l_durch_n: if at {
            [[350., 250., 250.]; 2]
        } else {
            [[300., 200., 300.]; 2]
        },
        ..Default::default()
    };
    if at {
        p.at=Some(National{
            quelle:format!("ÖNORM B 1995-1-1:2023-08-15 · BSP · {QUELLE}. Vergleich mit IHBV Sammlung I.3.4 und ETA Anhang 3, keine Bestätigung der Anhangwerte 2023."),
            gamma_m:1.25,kmod:[0.6,0.7,0.8,0.9,1.1],kdef:0.8,eta_anwendbar:true,
        });
    }
    p.uebernehmen(s, ID).unwrap();
    s.bestaetigt = s.stand(plan);
    p.stand = p.key(ID, &v, &s.bestaetigt);
    v.platten.insert(ID.into(), p);
    stand.brettsperrholz = Some(v);
    stand
}
#[test]
fn hersteller_und_transformation() {
    for &(typ, _, _) in laminat::TYPEN {
        let mut a = Aufbau::default();
        a.typ(typ);
        let q = a.schnitt().unwrap();
        assert_eq!(a.katalog().unwrap().0, typ);
        for j in 0..8 {
            assert!(q.matrix[j][j] > 0.);
        }
        nahe(q.a_mm.iter().sum(), q.hoehe_mm);
        nahe(q.i_mm3.iter().sum(), q.hoehe_mm.powi(3) / 12.);
    }
    let mut a = Aufbau::default();
    a.typ("5s-140-tl");
    let q = a.schnitt().unwrap();
    let k = &q.kennwerte_je_m;
    // KLHdesigner data+, Typ 5s 140 DL, Tabellen A/B und Handwerte je Meter.
    for j in 0..2 {
        nahe(k.ea_kn[j], [1_200_000., 480_000.][j]);
        nahe(k.ei_kn_m2[j], [2536., 208.][j]);
        nahe(k.ga_kn[j], [12700., 4420.][j]);
        nahe(k.n_zug_rk_kn[j], [1650., 660.][j]);
        nahe(k.n_druck_rk_kn[j], [2400., 960.][j]);
        nahe(k.v_roll_rk_kn[j].unwrap(), [126.8, 52.][j]);
        nahe((k.m_rk_knm[j] * 100.).round(), [7246., 1387.][j]);
    }
    nahe(k.ga2_kn, 47200.);
    a.winkel_grad = 90.;
    let c = a.schnitt().unwrap();
    for (j, h) in [1, 0, 2, 4, 3, 5, 7, 6].into_iter().enumerate() {
        nahe(c.matrix[j][j], q.matrix[h][h]);
    }
    a.winkel_grad = 31.;
    let c = a.schnitt().unwrap();
    let e = [0.0007, -0.0001, 0.0008, -0.03, 0.008, 0.003, 0.005, -0.002];
    let f = c
        .matrix
        .map(|r| r.iter().zip(e).map(|(x, y)| x * y).sum::<f64>());
    let g = laminat::kraefte(f, a.winkel_grad);
    let links = f.iter().zip(e).map(|(x, y)| x * y).sum::<f64>();
    let rechts = g
        .iter()
        .zip(q.hauptwerte)
        .map(|(x, k)| x * x / k)
        .sum::<f64>();
    nahe(links, rechts);
    assert!(c.matrix[0][2].abs() > 1e4);
    for (j, &x) in laminat::kraefte(g, -a.winkel_grad).iter().enumerate() {
        nahe(x, f[j]);
    }
    a.lagen[0].dicke_mm = 39.;
    assert!(a.schnitt().is_err());
    a.typ("3s-100-tl");
    assert!(a.schnitt().unwrap().kennwerte_je_m.v_roll_rk_kn[1].is_none());
    a.schub = Modell::Eta60;
    assert!(a.schnitt().is_err());
    a.schub_kn_m[2] = 31400.;
    a.schubbeleg = QUELLE.into();
    assert_eq!(a.schnitt().unwrap().kennwerte_je_m.ga_kn, [5000., 1000.]);
}

#[test]
fn plan_beide_laender() {
    let (pfad, p) = basis();
    let mut spitzen = vec![];
    for at in [false, true] {
        let stand = beispiel(&p, at);
        let r = arbeit::erneut(&p, &stand).unwrap();
        let v = &r["timberCltDesign"];
        let w = &v["panels"][0];
        assert_eq!(v["designApproved"], false);
        assert!(w["blocked"].is_null(), "{}", w["blocked"]);
        assert_eq!(w["memberId"], ID);
        assert_eq!(v["planReference"]["projectId"], p.bezug.projekt_id);
        assert_eq!(w["directionsSLS"], json!([true, true]));
        assert_eq!(w["criteriaMet"], false);
        assert_eq!(w["numericalCriteriaMet"], true);
        let surf = &r["surfaceMembers"]["members"][0];
        assert_eq!(surf["materialSystem"], "CLT");
        assert!(surf["blocked"].is_string());
        assert_eq!(surf["orthotropicStiffness"], w["sectionData"]["matrix"]);
        assert_eq!(r["lineSupports"]["lines"].as_array().unwrap().len(), 4);
        for z in r["lineSupports"]["cases"].as_array().unwrap() {
            let name = z["fall"].as_str().unwrap();
            let index = r["cases"]
                .as_array()
                .unwrap()
                .iter()
                .position(|v| v == name)
                .unwrap();
            let sum = z["anteile_kn"]
                .as_array()
                .unwrap()
                .iter()
                .map(|u| u[2].as_f64().unwrap())
                .sum::<f64>()
                + z["gemeinsam_gehalten"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|u| u[2].as_f64().unwrap())
                    .sum::<f64>();
            nahe(sum, r["results"][index]["reaktion"][2].as_f64().unwrap());
            nahe(sum, z["kraft_kn"][2].as_f64().unwrap());
            if name == "G" {
                nahe(sum, X * Y * 0.14 * 5.);
            }
            if name == "Q" {
                nahe(sum, X * Y * 2.);
            }
        }
        let mut gesehen = false;
        for c in w["cases"].as_array().unwrap() {
            if let Some(k) = c["uls"]["kmod"].as_f64() {
                let variabel = c["combination"]["factors"]["Q"].as_f64().unwrap_or(0.) != 0.;
                nahe(k, if variabel { 0.8 } else { 0.6 });
                if variabel {
                    gesehen = true;
                    for j in 0..2 {
                        let h = &c["uls"]["richtungen"][j];
                        let roll = &h["rollschub"];
                        let tau =
                            roll["ort"]["schnitt"][6 + j].as_f64().unwrap() * 1.2 / [126.8, 52.][j];
                        nahe(roll["wert"].as_f64().unwrap(), tau);
                        assert!(tau.abs() > EPS);
                        nahe(
                            roll["grenze"].as_f64().unwrap(),
                            1.2 * k / if at { 1.25 } else { 1.3 },
                        );
                    }
                }
            }
            if c["combination"]["kind"] == "SLS_CHAR" && c["combination"]["factors"]["Q"] == 1. {
                let b = &c["sls"];
                let u = b["netzspitze_mm"][0].as_f64().unwrap();
                let quasi = b["netzspitze_mm"][1].as_f64().unwrap();
                nahe(quasi, u * (0.7 + 0.3 * 2.) / 2.7);
                nahe(
                    b["netzspitze_mm"][2].as_f64().unwrap(),
                    u + quasi * if at { 0.8 } else { 0.6 },
                );
                spitzen.push(u);
                for feld in b["felder"].as_array().unwrap() {
                    assert_eq!(feld["direkte_lager"], json!([true, true]));
                    nahe(feld["werte"][0]["wert_mm"].as_f64().unwrap(), u);
                }
            }
        }
        assert!(gesehen);
        println!(
            "AT {at} · η {} · GZT {} · GZG {} · {} Fälle · offen {}",
            w["eta"],
            w["etaULS"],
            w["etaSLS"],
            w["cases"].as_array().unwrap().len(),
            w["open"]
        );
        if let Some(dir) = std::env::var_os("STRUCT_BRETTSPERRHOLZ_ORDNER") {
            let o = PathBuf::from(dir);
            let plan = o.join("Brettsperrholz.kplan");
            let datei = o.join(if at {
                "Brettsperrholz-AT.json"
            } else {
                "Brettsperrholz-DE.json"
            });
            if !plan.exists() {
                use std::io::Write;
                std::fs::OpenOptions::new()
                    .create_new(true)
                    .write(true)
                    .open(&plan)
                    .unwrap()
                    .write_all(&std::fs::read(&pfad).unwrap())
                    .unwrap();
            }
            let kopie = Plan::oeffnen(&plan, &AtomicBool::new(false)).unwrap();
            assert_eq!(kopie.bezug, p.bezug);
            if !datei.exists() {
                entwurf::speichern(&datei, &kopie, &stand).unwrap();
            }
            let ab = entwurf::lesen(&datei, &kopie).unwrap();
            assert_eq!(ab, stand);
            let neu = arbeit::erneut(&kopie, &ab).unwrap();
            assert_eq!(neu["timberCltDesign"], *v);
            assert_eq!(neu["lineSupports"], r["lineSupports"]);
        }
    }
    assert_eq!(spitzen.len(), 2);
    assert!((spitzen[0] - spitzen[1]).abs() > 0.01);
    println!("Anfangsverformung · {spitzen:.6?} mm");
}
#[test]
fn sperren_und_federbilanz() {
    let (_, p) = basis();
    let stand = beispiel(&p, true);
    let s = &stand.system;
    let ein = stand.brettsperrholz.unwrap();
    let m = s.netz(&p).unwrap();
    let mut l = fem::rechnen(&m, false).unwrap();
    let rechnen = |v: &Eingabe, m: &Netz, l: &Lauf| {
        v.platten[ID].berechnen(ID, v, s, &s.bestaetigt, Some((m, l)))
    };
    let mut fremd = m.clone();
    fremd.orthotrop.clear();
    assert!(rechnen(&ein, &fremd, &l).is_err());
    let mut alt = ein.clone();
    alt.platten.get_mut(ID).unwrap().at = None;
    assert!(rechnen(&alt, &m, &l)
        .unwrap_err()
        .contains("Österreichische"));
    alt = ein.clone();
    alt.platten.get_mut(ID).unwrap().aufbau.winkel_grad = 0.;
    assert!(rechnen(&alt, &m, &l).unwrap_err().contains("Isotrope"));
    l.faelle[0].mitte[0][6] += 0.01;
    assert!(rechnen(&ein, &m, &l).unwrap_err().contains("Grundlasten"));
    let mut neu = s.clone();
    neu.schichtplatten.get_mut(ID).unwrap().winkel_grad = 0.;
    assert_ne!(s.stand(&p), neu.stand(&p));
    neu.teile.iter_mut().find(|t| t.id == ID).unwrap().b = 0.15;
    assert!(neu.netz(&p).is_err());
    neu = s.clone();
    neu.lager[0].fix[2] = true;
    assert!(neu
        .netz(&p)
        .err()
        .unwrap()
        .contains("Punkt- und Linienlager"));
    neu = s.clone();
    let mut doppelt = neu.linienlager[0].clone();
    doppelt.name = "Überschneidung".into();
    doppelt.b[0] = 1.7;
    neu.linienlager.push(doppelt);
    assert!(neu.netz(&p).err().unwrap().contains("Überlappende"));
    neu = s.clone();
    neu.linienlager[0].b[1] = 0.5;
    assert!(neu.netz(&p).is_err());
    neu = s.clone();
    for a in &mut neu.linienlager {
        a.fix[2] = false;
        a.feder[2] = 14000.;
    }
    let netz = neu.netz(&p).unwrap();
    let lauf = fem::rechnen(&netz, false).unwrap();
    nahe(
        netz.federn.values().map(|a| a[2]).sum(),
        2. * (X + Y) * 14000.,
    );
    let z = crate::linienlager::ausgabe(&neu, &netz, &lauf, "Federprobe").unwrap();
    for r in z["cases"].as_array().unwrap() {
        let sum = r["anteile_kn"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x[2].as_f64().unwrap())
            .sum::<f64>();
        nahe(sum, r["kraft_kn"][2].as_f64().unwrap());
        assert_eq!(r["gemeinsam_gehalten"], json!([]));
    }
}

#[test]
fn einfeldstreifen_und_sonderpfade() {
    let (_, p) = basis();
    let stand = beispiel(&p, false);
    let mut s = stand.system;
    s.linienlager = vec![s.linienlager[1].clone(), s.linienlager[3].clone()];
    s.teilung = 18;
    let m = s.netz(&p).unwrap();
    let lauf = fem::rechnen(&m, false).unwrap();
    let index = m.faelle.iter().position(|k| k == "Q").unwrap();
    let verschiebung = |m: &Netz, l: &Lauf| {
        let i = m
            .punkte
            .iter()
            .position(|u| nah(u[0], 0.5 * X) && nah(u[1], 0.5 * Y))
            .unwrap();
        -l.faelle[index].u[i][2]
    };
    let ist = verschiebung(&m, &lauf);
    let bending = 1000. * 5. * 2. * X.powi(4) / (384. * 2536.);
    let schub = 1000. * 2. * X.powi(2) / (8. * 12700.);
    let soll = bending + schub;
    println!(
        "Plattenstreifen w = {ist:.7} mm · Handrechnung {bending:.7} + {schub:.7} = {soll:.7} mm"
    );
    assert!((ist - soll).abs() < 0.04 * soll);
    assert!((ist - bending).abs() > 0.7 * schub);
    let mut anders = m.clone();
    anders.orthotrop.clear();
    let iso = fem::rechnen(&anders, false).unwrap();
    assert!((verschiebung(&anders, &iso) - ist).abs() > 0.05 * ist);
    s.teilung = 4;
    let mut m = s.netz(&p).unwrap();
    m.faelle = vec!["N".into()];
    m.design.clear();
    m.lasten.clear();
    for (i, pt) in m.punkte.iter().enumerate() {
        if nah(pt[0], X) {
            let h = if nah(pt[1], 0.) || nah(pt[1], Y) {
                Y / 8.
            } else {
                Y / 4.
            };
            m.lasten.push((i, 0, -12. * h, 0));
        }
        if nah(pt[0], 0.) {
            m.fix.entry(i).or_default()[0] = true;
        }
    }
    let l = fem::rechnen(&m, false).unwrap();
    for r in &l.faelle[0].mitte {
        nahe(r[0], -12.);
        nahe(r[1], 0.);
        nahe(r[2], 0.);
    }
    let eingabe = serde_json::from_value(json!({"fall":"N","formen":1})).unwrap();
    let knick = crate::knicklast::ausgabe(&eingabe, &s, &s.bestaetigt, &m, &l);
    assert!(knick["blocked"].is_null(), "{}", knick["blocked"]);
    assert!(knick["alphaCr"].as_f64().unwrap() > 1.);
    let mut it = m.clone();
    it.iteration = Some(crate::system::Iteration {
        schritte: 2,
        ..Default::default()
    });
    let schritte = fem::rechnen(&it, false).unwrap();
    assert_eq!(schritte.faelle[0].schritte.len(), 2);
    for r in &schritte.faelle[0].mitte {
        nahe(r[0], -12.);
    }
}

#[test]
fn antwortspektrum_auf_vier_stuetzen() {
    use crate::erdbeben::{self, Ebene, Quelle, Spektrum};
    let (_, plan) = basis();
    let mut s = beispiel(&plan, false).system;
    s.teilung = 1;
    s.lager.clear();
    s.linienlager.clear();
    let r = ringe(teil(&s, ID).unwrap()).unwrap().remove(0);
    for (i, &top) in r.iter().enumerate() {
        let unten = [top[0], top[1], 0.];
        s.teile.push(Körper {
            id: format!("P{i}"),
            rolle: Rolle::Tragend,
            punkte: Some([unten, top]),
            versatz: Some([0.; 3]),
            gelenke: Some([false; 2]),
            b: 0.25,
            h: 0.27,
            e_gpa: 12.,
            nu: Some(0.2),
            material: "Prüfstütze".into(),
            grund: QUELLE.into(),
            ..Default::default()
        });
        s.lager.push(Lager {
            ort: unten,
            fix: [true; 6],
            ..Default::default()
        });
    }
    let mut v = erdbeben::Eingabe {
        erforderlich: Some(true),
        vertikal: Some(false),
        grund: QUELLE.into(),
        land: "DE".into(),
        region: "Bayern".into(),
        ausgabe: "DIN EN 1998-1/NA:2023-11".into(),
        ort: QUELLE.into(),
        boden: QUELLE.into(),
        bedeutung: QUELLE.into(),
        gefahr: QUELLE.into(),
        fundstelle: QUELLE.into(),
        steifigkeit: QUELLE.into(),
        ebenen: vec![Ebene {
            name: "EG".into(),
            z: r[0][2],
            lx: X,
            ly: Y,
        }],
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
        ziel: 0.90,
        anzahl: 12,
        ..Default::default()
    };
    for name in ["G", "Q"] {
        v.massen.insert(
            name.into(),
            Quelle {
                aktiv: Some(true),
                phi: Some(0.5),
                grund: QUELLE.into(),
            },
        );
    }
    let mut perioden = vec![];
    for winkel in [0., 90.] {
        s.schichtplatten.get_mut(ID).unwrap().winkel_grad = winkel;
        s.bestaetigt = s.stand(&plan);
        let m = s.netz(&plan).unwrap();
        let l = fem::rechnen(&m, false).unwrap();
        let mut ergebnis = Value::Null;
        for index in [[1, 2], [2, 1], [1, 3], [3, 1], [2, 3], [3, 2]] {
            v.bezugsform = index;
            v.stand.clear();
            v.stand = hash(&("struct-ec8-1", &s.bestaetigt, &v));
            ergebnis = erdbeben::ausgabe(&v, &s, &s.bestaetigt, &m, &l);
            if ergebnis["block"].is_null() {
                break;
            }
        }
        assert!(ergebnis["block"].is_null(), "{}", ergebnis["block"]);
        assert_eq!(ergebnis["faceEffects"].as_array().unwrap().len(), 2);
        nahe(
            ergebnis["movingMassT"].as_f64().unwrap(),
            X * Y * (0.14 * 5. + 2. * 0.3 * 0.5) / 9.80665,
        );
        perioden.push(ergebnis["modes"][0]["periode_s"].as_f64().unwrap());
    }
    println!("EC8 · erste Perioden für 0° und 90° · {perioden:.7?} s");
    assert!((perioden[0] - perioden[1]).abs() > 1e-6);
}
#[test]
fn oeffnung_und_lagergrenzen() {
    let (_, plan) = basis();
    let stand = beispiel(&plan, false);
    let mut s = stand.system;
    let mut e = stand.brettsperrholz.unwrap();
    let mut p = e.platten.remove(ID).unwrap();
    let t = s.teile.iter_mut().find(|t| t.id == ID).unwrap();
    let z = t.kontur[0][2];
    let ring = vec![[0.9, 0.8, z], [1.9, 0.8, z], [1.9, 1.6, z], [0.9, 1.6, z]];
    t.aussparungen.push(ring.clone());
    s.linienlager.push(Linie {
        name: "Teilrand".into(),
        id: ID.into(),
        a: [1.1, 0.8, z],
        b: ring[1],
        feder: [0., 0., 1200.],
        beleg: QUELLE.into(),
        ..Default::default()
    });
    s.teilung = 3;
    assert!(s.netz(&plan).is_err());
    p.uebernehmen(&mut s, ID).unwrap();
    s.bestaetigt = s.stand(&plan);
    p.stand = p.key(ID, &e, &s.bestaetigt);
    let m = s.netz(&plan).unwrap();
    let l = fem::rechnen(&m, false).unwrap();
    let r = p
        .berechnen(ID, &e, &s, &s.bestaetigt, Some((&m, &l)))
        .unwrap();
    nahe(r["mesh"]["flaeche_m2"].as_f64().unwrap(), X * Y - 0.8);
    assert_eq!(r["mesh"]["rand_m"].as_array().unwrap().len(), 2);
    assert!(r["open"].to_string().contains("Aussparungen"));
    nahe(m.federn.values().map(|x| x[2]).sum(), 0.8 * 1200.);
    let mut v = Some(e);
    v.as_mut().unwrap().platten.insert(ID.into(), p);
    let mut sicht = Sicht::default();
    let ctx = eframe::egui::Context::default();
    crate::design::style(&ctx);
    let key = s.bestaetigt.clone();
    for (w, h) in [(640., 580.), (1260., 850.)] {
        use eframe::egui::*;
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, h))),
                ..Default::default()
            },
            |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    ScrollArea::vertical().show(ui, |ui| {
                        crate::linienlager::zeigen(ui, &mut s);
                        sicht.zeigen(ui, &mut s, &mut v, &key, Some((&m, &l)));
                    });
                });
            },
        );
    }
}
