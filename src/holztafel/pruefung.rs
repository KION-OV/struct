//! Gedrehte Originalschnittstelle mit Fenster, alternativen Richtungen,
//! sechs Anschlussmodi und lokaler Rückrechnung der Ständerkräfte.
use super::*;
use crate::{
    arbeit, entwurf,
    norm::{Aktion, Ansatz, Muster},
    plan::Plan,
    system::{Lager, Last},
};
use std::{path::PathBuf, sync::atomic::AtomicBool};
const ID: &str = "BW-01";
const QUELLE: &str = "Synthetische Prüfannahme zum Softwarevergleich ohne Projektgeltung";
fn nahe(a: f64, b: f64) {
    assert!(nah(a, b), "{a:.10} ≠ {b:.10}")
}
fn basis() -> (PathBuf, Plan) {
    let tmp = std::env::temp_dir().join(Plan::neu().bezug.projekt_id);
    std::fs::create_dir_all(&tmp).unwrap();
    let path = tmp.join("Holztafel.kplan");
    crate::kplan::wand_test::quelle(&path);
    (
        path.clone(),
        Plan::oeffnen(&path, &AtomicBool::new(false)).unwrap(),
    )
}
fn beispiel(p: &Plan, at: bool) -> entwurf::Stand {
    let mut stand = entwurf::Stand::neu(p);
    stand.markierung = Some(ID.into());
    let s = &mut stand.system;
    s.regeln(p);
    s.lager.clear();
    s.lasten.clear();
    s.teilung = 2;
    s.pruefer = QUELLE.into();
    s.annahmen="Gedrehte aussteifende Ersatzwand mit PLAN-Fenster. Zwei direkt verankerte Randtafeln. G = 12 kN am Kopf. Alternative Windlasten +4 und −3 kN. Nur Rechenvergleich.".into();
    for t in &mut s.teile {
        t.offen.clear();
        if t.id != ID {
            t.rolle = Rolle::Nichttragend;
            t.grund = "Nur die Fensteröffnung und die gedrehte Wand werden ausgewertet.".into();
            continue;
        }
        assert_eq!(t.loecher.len(), 1);
        t.rolle = Rolle::Tragend;
        t.material = "Holztafel · isotrope Ersatzschale".into();
        // Die Schale ist ein globales Ersatzmodell für die diskreten Tafeln.
        t.e_gpa = if at { 0.046 } else { 0.047 };
        t.nu = Some(0.);
        t.versatz = Some([0.; 3]);
        t.gelenke = Some([false; 2]);
        t.grund = QUELLE.into();
        let q = &p.teile[p.index(ID).unwrap()];
        t.kontur = crate::polygon::rechteck([[q.a.x, q.a.y, 0.], [q.b.x, q.b.y, q.hoehe]]);
    }
    let pt = |x: f64, z: f64| [1. + 0.6 * x, 1. + 0.8 * x, z];
    for (x, k) in [(0., 0.25), (1.5, 0.5), (3., 0.25)] {
        s.lager.push(Lager {
            ort: pt(x, 0.),
            fix: [true; 6],
            ..Default::default()
        });
        for (fall, h, z) in [("G", 0., -12.), ("W+", 4., 0.), ("W-", -3., 0.)] {
            s.lasten.push(Last {
                id: ID.into(),
                fall: fall.into(),
                punkt: Some(pt(x, 3.)),
                v: [0.6 * k * h, 0.8 * k * h, k * z],
                ..Default::default()
            })
        }
    }
    let wind = Aktion {
        art: Art::Q,
        gamma: [0., 1.5],
        equ: [0., 1.5],
        psi: Some([0.6, 0.2, 0.]),
        alpha: 1.,
        gruppe: "W".into(),
        muster: Muster::Alternativ,
        kategorie: "Wind".into(),
        quelle: QUELLE.into(),
        ..Default::default()
    };
    s.norm = Some(Ansatz {
        country: if at { "AT" } else { "DE" }.into(),
        region: if at { "Tirol" } else { "Bayern" }.into(),
        generation: 1,
        probe: true,
        equ: true,
        geltung: QUELLE.into(),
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
                    equ: [0.9, 1.1],
                    quelle: QUELLE.into(),
                    kategorie: "ständig".into(),
                    ..Default::default()
                },
            ),
            ("W+".into(), wind.clone()),
            ("W-".into(), wind),
        ]),
        ..Default::default()
    });
    s.bestaetigt = s.stand(p);
    let mut e = Eingabe::neu(s);
    e.geltung = QUELLE.into();
    for k in ["W+", "W-"] {
        e.dauer.insert(
            k.into(),
            Einwirkung {
                klasse: if at { Dauer::Kurz } else { Dauer::Wind },
                beleg: QUELLE.into(),
            },
        );
    }
    let mut w = Wand::neu(ID, &e);
    w.name = "Erdgeschoss · Tafeln neben dem Fenster".into();
    w.nk = 1;
    if at {
        w.at = Some(National {
            quelle: format!(
                "ÖNORM B 1995-1-1:2023-08-15 · 9.2.4 · {QUELLE} · IHBV Aussteifungssysteme, S. 13"
            ),
            verfahren_a: true,
            holz: Feuchte {
                kmod: [0.6, 0.7, 0.8, 0.9, 1.1],
                kdef: 0.6,
            },
            gamma_h: 1.3,
            gamma_p: 1.3,
            gamma_v: 1.3,
            kcr: 0.65,
            schiefstellung_n: 70.,
            grenze_n: 100.,
            scherfaktor: [0.36, 0.56],
            beulgrenze: 30.,
        })
    }
    w.holz = Holz::c24();
    w.tiefe_mm = 160.;
    w.rahmen_mm = [100., 100.];
    w.netto_rahmen = 1.;
    w.halt_rahmen_mm = [1100., 1100.];
    w.sammler_rd_kn = 25.;
    w.kopf_rd_kn = 10.;
    w.boden_rd_mpa = 5.;
    w.kontakt_kopf_mm = 100.;
    w.verformung_n = 250.;
    w.endwert_n = 200.;
    w.lot_n = 200.;
    w.toleranz_prozent = 25.;
    w.lastpfad = QUELLE.into();
    w.ersatz = QUELLE.into();
    w.anschluss = QUELLE.into();
    w.ausfuehrung = QUELLE.into();
    w.steifer_kopf = true;
    w.steifer_fuss = true;
    w.gehalten = true;
    let p = Seite {
        art: Platte::Osb3,
        bezeichnung: "OSB/3 · Prüfansatz".into(),
        dicke_mm: 18.,
        rho_k: 550.,
        rho_m: 610.,
        g: 1080.,
        fv: 6.8,
        ft_min: 6.8,
        at: at.then_some(Feuchte {
            kmod: [0.4, 0.5, 0.7, 0.9, 1.1],
            kdef: 1.5,
        }),
        quelle: QUELLE.into(),
        vbm: ArtV::Drahtnagel,
        produkt: "Glatter Drahtnagel".into(),
        d: 3.1,
        kopf: 7.,
        laenge: 65.,
        fu: 600.,
        buendig: true,
        s_mm: 90.,
        s_mitte_mm: 150.,
        kante_mm: 35.,
        zusatz: [0., 0., 0., 12.],
        v_beleg: QUELLE.into(),
        ..Default::default()
    };
    let z = Ende {
        direkt: true,
        zug_rd_kn: 23.,
        druck_rd_kn: 36.,
        k_kn_mm: 35.,
        kdef: 0.4,
        beleg: QUELLE.into(),
    };
    let mut q = p.clone();
    if at {
        q.s_mm = 105.;
        q.produkt = "Andere Nagelung".into()
    }
    for (i, x) in [0., 2.].into_iter().enumerate() {
        w.tafeln.push(Tafel {
            name: format!("T{}", i + 1),
            von_m: x,
            bis_m: x + 1.,
            rand_mm: 100.,
            innen_mm: 80.,
            mitte_mm: vec![500.],
            netto_pfosten: 1.,
            innen_zug_rd_kn: Some(5.),
            knick_rand_mm: [2800., 2800.],
            knick_innen_mm: [2800., 2800.],
            seiten: [Some(p.clone()), Some(q.clone())],
            aehnlich: at,
            durchgehend: true,
            beleg: QUELLE.into(),
            enden: [z.clone(), z.clone()],
            winkel: Winkel {
                anzahl: 2,
                rd_kn: [8., 6.],
                k_kn_mm: 15.,
                kdef: 0.4,
                beleg: QUELLE.into(),
            },
            kopf_rd_kn: 20.,
        })
    }
    w.stand = w.key(&e, &s.bestaetigt);
    e.waende.push(w);
    stand.holztafel = Some(e);
    stand
}
#[test]
fn plan_mit_fenster_und_beiden_windrichtungen() {
    let (pfad, p) = basis();
    for at in [false, true] {
        let stand = beispiel(&p, at);
        let r = arbeit::erneut(&p, &stand).unwrap();
        let v = &r["timberWallDesign"];
        let w = &v["walls"][0];
        assert_eq!(v["designApproved"], false);
        assert!(w["blocked"].is_null(), "{}", w["blocked"]);
        assert_eq!(w["sourceId"], ID);
        assert_eq!(v["planReference"]["projectId"], p.bezug.projekt_id);
        assert_eq!(w["directions"], json!([true, true]));
        assert_eq!(w["volleHoehe_m"].as_array().unwrap().len(), 2);
        nahe(w["mesh"]["flaeche"].as_f64().unwrap(), 8.);
        let d = &w["tafelDaten"][0];
        nahe(d["c_i"].as_f64().unwrap(), 2. / 3.);
        nahe(d["additiv"].as_f64().unwrap(), if at { 0.75 } else { 1. });
        nahe(d["hebel_mm"].as_f64().unwrap(), 900.);
        let reihen = &d["seiten"][0]["reihen"];
        nahe(reihen[0]["start_mm"].as_f64().unwrap(), 50.);
        nahe(reihen[1]["start_mm"].as_f64().unwrap(), 60.);
        assert_eq!(d["seiten"][0]["anzahl"], 2 * (11 + 33 - 2) + 19);
        let mut gegen = [false; 2];
        for c in w["cases"].as_array().unwrap() {
            let f = |k: &str| c["combination"]["factors"][k].as_f64().unwrap_or(0.);
            let h = 4. * f("W+") - 3. * f("W-");
            let a = &c["wallActions"];
            let v = a["h_kn"].as_f64().unwrap();
            nahe(v.abs(), h.abs());
            nahe(a["n_kn"].as_f64().unwrap(), -12. * f("G"));
            nahe(a["m_knm"].as_f64().unwrap(), -3. * v);
            assert!(f("W+") * f("W-") == 0.);
            if c["combination"]["kind"] == "ULS_STR" && v.abs() > EPS {
                gegen[modell::index(v)] = true;
                let original = &c["variants"][0];
                assert_eq!(c["variants"].as_array().unwrap().len(), 3);
                let t = &original["tragend"]["tafeln"][0];
                nahe(t["v_ed_kn"].as_f64().unwrap(), v * 0.5);
                nahe(t["paar_9_23_kn"].as_f64().unwrap(), v * 1.5);
                nahe(t["paar_achse_kn"].as_f64().unwrap(), v * 1.5 / 0.9);
                assert_eq!(t["zugseite"], if v > 0. { "links" } else { "rechts" });
                let k = if at { 0.9 } else { 1. };
                nahe(original["tragend"]["kmod_holz"].as_f64().unwrap(), k);
                for q in c["variants"].as_array().unwrap() {
                    for z in q["weiterleitung"]["bilanz"].as_array().unwrap() {
                        nahe(z.as_f64().unwrap(), 0.)
                    }
                }
            }
            if c["combination"]["kind"] == "SLS_CHAR" && v.abs() > EPS {
                println!("AT {at} · H {v:.4} kN · {}", c["variants"][0]["gzg"]);
            }
        }
        assert_eq!(gegen, [true, true]);
        println!(
            "AT {at} · {} Kombinationen · η {} · {} · offen {}",
            w["cases"].as_array().unwrap().len(),
            w["eta"],
            w["governing"],
            w["open"]
        );
        if let Some(dir) = std::env::var_os("STRUCT_HOLZTAFEL_ORDNER") {
            let o = PathBuf::from(dir);
            let plan = o.join("Holztafel.kplan");
            let datei = o.join(if at {
                "Holztafel-AT.json"
            } else {
                "Holztafel-DE.json"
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
                entwurf::speichern(&datei, &kopie, &stand).unwrap()
            }
            let ab = entwurf::lesen(&datei, &kopie).unwrap();
            assert_eq!(ab, stand);
            let neu = arbeit::erneut(&kopie, &ab).unwrap();
            assert_eq!(neu["timberWallDesign"], *v);
        }
    }
}
#[test]
fn wechsel_und_sperren() {
    let (_, p) = basis();
    let stand = beispiel(&p, false);
    let s = &stand.system;
    let m = s.netz(&p).unwrap();
    let mut l = crate::fem::rechnen(&m, false).unwrap();
    let mut e = stand.holztafel.unwrap();
    for k in ["W+", "W-"] {
        e.dauer.get_mut(k).unwrap().klasse = Dauer::Mittel
    }
    let rechnen = |e: &Eingabe| e.waende[0].rechnen(e, s, &s.bestaetigt, Some((&m, &l)));
    assert!(rechnen(&e).unwrap_err().contains("bestätigen"));
    let neu = |e: &mut Eingabe| e.waende[0].stand = e.waende[0].key(e, &s.bestaetigt);
    neu(&mut e);
    let v = rechnen(&e).unwrap();
    let gegen = v["cases"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["combination"]["kind"] == "ULS_STR")
        .filter_map(|c| c["variants"][3]["h_kn"].as_f64())
        .collect::<Vec<_>>();
    assert!(gegen.iter().any(|&a| nah(a.abs(), 8.25)) && gegen.iter().any(|&a| nah(a.abs(), 7.5)));
    let mut falsch = e.clone();
    falsch.waende[0].tafeln[0].innen_zug_rd_kn = None;
    neu(&mut falsch);
    assert!(rechnen(&falsch).unwrap_err().contains("Zwischenständer"));
    falsch = e.clone();
    falsch.waende[0].tafeln[0].bis_m = 1.1;
    neu(&mut falsch);
    assert!(rechnen(&falsch).unwrap_err().contains("Öffnung"));
    falsch = e.clone();
    falsch.waende[0].tafeln[1].enden[1].direkt = false;
    neu(&mut falsch);
    assert!(rechnen(&falsch).unwrap_err().contains("Endverankerung"));
    falsch = e.clone();
    falsch.waende[0].tafeln[0].seiten[0]
        .as_mut()
        .unwrap()
        .s_mitte_mm = 190.;
    neu(&mut falsch);
    assert!(rechnen(&falsch).unwrap_err().contains("Zwischenständer"));
    falsch = e.clone();
    falsch.waende[0].tafeln[0].enden[0].zug_rd_kn = 0.1;
    neu(&mut falsch);
    assert!(rechnen(&falsch).unwrap()["exceeded"]
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s.as_str().unwrap().contains("Zuganker")));
    let idx = m
        .faelle
        .iter()
        .position(|k| k == &m.design[0].case)
        .unwrap();
    l.faelle[idx].mitte[0][0] += 1.;
    assert!(e.waende[0]
        .rechnen(&e, s, &s.bestaetigt, Some((&m, &l)))
        .unwrap_err()
        .contains("widersprechen"));
}
#[test]
fn steifigkeit_befestigung_und_ausgabe() {
    let (_, p) = basis();
    let ab = beispiel(&p, true);
    let mut e = ab.holztafel.clone();
    let orig = e.clone();
    let s = &ab.system;
    let m = s.netz(&p).unwrap();
    let l = crate::fem::rechnen(&m, false).unwrap();
    let v = ausgabe(e.as_ref().unwrap(), s, &s.bestaetigt, &m, &l);
    let z = &v["walls"][0];
    assert!(z["blocked"].is_null(), "{}", z["blocked"]);
    let p = &z["tafelDaten"][0]["seiten"][0];
    let d = 3.1_f64;
    nahe(p["my_rk_nmm"].as_f64().unwrap(), 180. * d.powf(2.6));
    nahe(
        p["fh_mpa"][0].as_f64().unwrap(),
        65. * d.powf(-0.7) * 18_f64.powf(0.1),
    );
    let k = (420_f64 * 610.).powf(0.75) * d.powf(0.8) / 30.;
    nahe(p["kser_n_mm"].as_f64().unwrap(), k);
    let ein = |s: f64| 1. / (s * 8000. / k / 1e6 + 3. / (1080. * 18.));
    let r = &z["stiffness"][0][0]["tafel"][0];
    nahe(
        r["seitenanteile"][0].as_f64().unwrap(),
        ein(90.) / (ein(90.) + ein(105.)),
    );
    nahe(
        r["nachgiebig_mm_kn"][2].as_f64().unwrap(),
        (3000_f64 / 900.).powi(2) / 35.,
    );
    let ctx = eframe::egui::Context::default();
    let mut sicht = Sicht::default();
    let out = ctx.run(Default::default(), |ctx| {
        eframe::egui::CentralPanel::default().show(ctx, |ui| {
            sicht.zeigen(ui, s, &mut e, &s.bestaetigt, Some((&m, &l)))
        });
    });
    assert!(!out.shapes.is_empty());
    assert_eq!(e, orig)
}
