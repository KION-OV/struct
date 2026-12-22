use super::*;
use std::sync::atomic::AtomicBool;

#[test]
fn wandanschluss_wandbericht_und_biegeliste() {
    use crate::wandabgleich::tests as w;
    use crate::wandanschluss::tests as wa;
    let Some(wurzel) = std::env::var_os("REBAR_WANDANSCHLUSS_ORDNER") else {
        return;
    };
    for land in ["DE", "AT"] {
        let dir = Path::new(&wurzel).join(land);
        let p = Plan::oeffnen(&dir.join("Wand.kplan"), &AtomicBool::new(false)).unwrap();
        let mut stand =
            crate::entwurf::lesen(&dir.join("REBAR").join("Bewehrung.json"), &p).unwrap();
        let f = &mut stand.flaechen[0];
        let vor = serde_json::to_value(f.rechnen().unwrap()).unwrap();
        let alt: serde_json::Value = serde_json::from_slice(
            &std::fs::read(dir.join("REBAR").join("Flaechenplan.json")).unwrap(),
        )
        .unwrap();
        assert!(
            vor == alt["members"][0]["result"],
            "Abweichung im alten Entwurf"
        );
        f.eingabe.stab_mm = [14.; 4];
        f.eingabe.teilung_mm = [126., 150., 126., 150.];
        f.eingabe.deckung_mm = [58.; 2];
        f.eingabe.rand_mm = 55.;
        f.eingabe.wand_teststand(f.dicke_mm);
        let (plan, _) = f.vorbereiten().unwrap();
        w::haken(
            f.wandabgleich.as_mut().unwrap(),
            Feld::wandstaebe(&plan),
            &f.ringe_mm,
            f.eingabe.aussen_y,
        );
        f.randstahl = Some(randstahl::pruefeingabe(&f, &plan));
        f.wandanschluss = Some(wa::vorgabe(&f.anschlussbezug().unwrap()));
        let (rand, _) = f.zusatzstaebe(&plan, None).unwrap();
        let g = geometrie::deckung(f, &plan, rand.as_ref()).unwrap();
        f.deckung = Some(g.beispiel(&f.land, &f.region, &f.id));
        f.bestaetigt = f.stand();
        let e = f.rechnen().unwrap();
        let a = e.wandanschluss.as_ref().unwrap();
        let r = e.randstahl.as_ref().unwrap();
        let wand = e.wandabgleich.as_ref().unwrap();
        let d = e.deckung.as_ref().unwrap();
        println!("{land} · {} Enden, {} Schenkel, {} Haken, {} Positionen, {:.3} kg, {} offen · Fehler {:?} {:?} {:?} {:?} {:?}",a.enden.len(),a.stoss.len(),a.quer.len(),a.positionen.len(),a.kg,e.offen.len(),a.fehler,r.fehler,wand.fehler,d.fehler,e.nachweis.fehler);
        assert!(a.fehler.is_empty(), "{land} · {:?}", a.fehler);
        assert!(r.fehler.is_empty(), "{land} · {:?}", r.fehler);
        assert!(wand.fehler.is_empty(), "{land} · {:?}", wand.fehler);
        assert!(d.fehler.is_empty(), "{land} · {:?}", d.fehler);
        assert!(
            e.nachweis.fehler.is_empty(),
            "{land} · {:?}",
            e.nachweis.fehler
        );
        assert_eq!(e.fehlerzahl(), 0);
        assert!(
            a.enden_geprueft == [true; 4] && a.haken_geprueft,
            "{land} · {:?}",
            a.offen
        );
        assert_eq!(a.enden.len(), e.plan.staebe.len() * 2);
        assert_eq!(a.quer.len(), 32);
        assert!(a.stoss.len() >= 40 && a.stoss.len() % 2 == 0);
        assert!(crate::wandanschluss::tests::paare(a));
        assert_eq!(a.horizontal.len(), 6);
        assert!(
            a.offen.iter().all(|t| !t.contains("horizontal")),
            "{:?}",
            a.offen
        );
        assert!(
            wand.offen
                .iter()
                .all(|t| !t.contains("Haken sind Verbindungspositionen")
                    && !t.contains("Endbereiche innerhalb")
                    && !t.contains("Querbedarf")),
            "{:?}",
            wand.offen
        );
        assert!(a.offen.iter().any(|t| t.contains("Stabwerk")));
        let mut konflikt = f.clone();
        wa::konflikt(konflikt.wandanschluss.as_mut().unwrap());
        assert_ne!(konflikt.stand(), konflikt.bestaetigt);
        assert!(konflikt
            .zusatzstaebe(&plan, None)
            .err()
            .unwrap()
            .contains("Haken"));
        let mut kurz = f.clone();
        wa::kurz(kurz.wandanschluss.as_mut().unwrap());
        let fehler = kurz.zusatzstaebe(&plan, None).unwrap().1.unwrap();
        assert!(
            !fehler.enden_geprueft[0] && fehler.fehler.iter().any(|q| q.contains("Verankerung"))
        );
        if std::env::var_os("REBAR_WANDANSCHLUSS_NUR_PRUEFEN").is_some() {
            continue;
        }
        let aus = dir.join("Anschluesse");
        std::fs::create_dir_all(&aus).unwrap();
        let datei = aus.join("Bewehrung.json");
        if !datei.exists() {
            crate::entwurf::speichern(&datei, &p, &stand).unwrap();
        }
        let neu = crate::entwurf::lesen(&datei, &p).unwrap();
        assert_eq!(stand, neu);
        let f = &neu.flaechen[0];
        let e = f.rechnen().unwrap();
        for ext in ["html", "json", "dxf", "csv"] {
            let dst = aus.join(format!("Flaechenplan.{ext}"));
            if !dst.exists() {
                ausgabe::speichern(&dst, &p, &[(f, &e)]).unwrap();
            }
        }
        let html = std::fs::read_to_string(aus.join("Flaechenplan.html")).unwrap();
        assert!(
            html.contains("Wandanschlüsse und Biegeliste")
                && html.contains("Übergreifungen der Steckbügel")
                && html.contains("Biegeformen")
                && !html.contains("NaN")
        );
        let doc: serde_json::Value =
            serde_json::from_slice(&std::fs::read(aus.join("Flaechenplan.json")).unwrap()).unwrap();
        assert_eq!(
            doc["members"][0]["result"],
            serde_json::to_value(&e).unwrap()
        );
        let csv = std::fs::read_to_string(aus.join("Flaechenplan.csv")).unwrap();
        assert_eq!(csv.lines().count(), e.anzahl() + 1);
        assert_eq!(csv.matches("S-Haken").count(), 32);
        let dxf = std::fs::read_to_string(aus.join("Flaechenplan.dxf")).unwrap();
        assert!(dxf.ends_with("EOF\r\n"));
        for pos in &e.wandanschluss.as_ref().unwrap().positionen {
            assert!(dxf.contains(&format!("_ZUSATZ_P{}\r\n", pos.pos)));
        }
    }
}

#[test]
fn wandabgleich_struktur_und_ruecklesen() {
    use crate::wandabgleich::tests as wa;
    use serde_json::{json, Value};
    let Some(wurzel) = std::env::var_os("REBAR_WANDABGLEICH_ORDNER") else {
        return;
    };
    for land in ["DE", "AT"] {
        let dir = Path::new(&wurzel).join(land);
        let p = Plan::oeffnen(&dir.join("Wand.kplan"), &AtomicBool::new(false)).unwrap();
        let data = std::fs::read(dir.join("Bericht.json")).unwrap();
        let mut f = import::lesen(&data, &p).unwrap().felder.remove(0);
        assert!(f.eingabe.wand);
        assert_eq!(f.land, land);
        assert_eq!(f.dicke_mm, 240.);
        assert!(gleich(f.achsen[0][0], 0.6) && gleich(f.achsen[0][1], 0.8));
        assert_eq!(f.ringe_mm.len(), 2);
        let mut doc: Value = serde_json::from_slice(&data).unwrap();
        let m = &doc["surfaceMembers"]["members"][0];
        let mut referenz = json!({"country":land,"region":f.region,"generation":1});
        for key in ["projectId", "modelId", "revisionId", "snapshotHash", "run"] {
            referenz[key] = m[key].clone();
        }
        doc["concreteWallDesign"]["planReference"] = referenz;
        assert!(import::lesen(&serde_json::to_vec(&doc).unwrap(), &p).is_ok());
        let schema = &mut doc["concreteWallDesign"];
        schema.as_object_mut().unwrap().remove("planReference");
        assert!(import::lesen(&serde_json::to_vec(&doc).unwrap(), &p).is_ok());
        doc["concreteWallDesign"]["planReference"] = json!({"snapshotHash":"falsch"});
        assert!(import::lesen(&serde_json::to_vec(&doc).unwrap(), &p).is_err());
        doc["concreteWallDesign"]
            .as_object_mut()
            .unwrap()
            .remove("planReference");
        for (teil, wert) in [
            ("/units", json!("N, mm")),
            ("/input/waende/0/fck", json!(60.)),
            ("/walls/0/cases/0/rows/0/raw/0", json!(1234.)),
            ("/walls/0/cases/0/rows/0/wall/4", json!(1234.)),
            ("/walls/0/cases/0/rows/0/check/eta", json!(1234.)),
            ("/walls/0/mesh/flaeche", json!(42.)),
            ("/walls/0/axisDistanceMm/0/0", json!(0.)),
            ("/walls/0/reviewCurrent", json!(false)),
            ("/walls/0/cases/0/cuts/0/height", json!(81.)),
            ("/walls/0/section", json!("Ausgetauscht")),
            ("/walls/0/open/0", json!("Fehlende Laibung")),
        ] {
            let vorher = doc["concreteWallDesign"].pointer(teil).unwrap().clone();
            *doc["concreteWallDesign"].pointer_mut(teil).unwrap() = wert;
            assert!(
                import::lesen(&serde_json::to_vec(&doc).unwrap(), &p).is_err(),
                "{land} · {teil}"
            );
            *doc["concreteWallDesign"].pointer_mut(teil).unwrap() = vorher;
        }
        f.eingabe = ec2::pruefeingabe(land, true);
        f.wandabgleich
            .as_ref()
            .unwrap()
            .uebernehmen(0, &mut f.eingabe)
            .unwrap();
        assert_eq!(f.eingabe.stab_mm, [12., 14., 12., 14.]);
        f.eingabe.wand_teststand(f.dicke_mm);
        f.dichte = 7850.;
        f.stahl = "Teststahl B500".into();
        f.lagerlaenge_mm = Some(12000.);
        f.betrachter = "Synthetischer Softwaretest".into();
        let (plan, _) = f.vorbereiten().unwrap();
        wa::ergaenzen(f.wandabgleich.as_mut().unwrap());
        wa::haken(
            f.wandabgleich.as_mut().unwrap(),
            Feld::wandstaebe(&plan),
            &f.ringe_mm,
            f.eingabe.aussen_y,
        );
        f.randstahl = Some(randstahl::pruefeingabe(&f, &plan));
        let rand = randstahl::rechnen(f.randstahl.as_ref().unwrap(), &f, &plan).unwrap();
        let g = geometrie::deckung(&f, &plan, Some(&rand)).unwrap();
        f.deckung = Some(g.beispiel(&f.land, &f.region, &f.id));
        f.bestaetigt = f.stand();
        let e = f.rechnen().unwrap();
        let er = e.wandabgleich.as_ref().unwrap();
        let pruefung = serde_json::to_value(er).unwrap();
        let abschnitte = pruefung["abschnitte"].as_array().unwrap();
        assert_eq!(abschnitte.len(), 3);
        assert_eq!(pruefung["quer"]["vorhanden"], 32);
        assert_eq!(pruefung["quer"]["belegung"]["zusatz"], json!([8, 8, 8, 8]));
        assert!(pruefung["quer"]["vert_max"].as_f64().unwrap() > 0.009);
        assert!(!pruefung["quer"]["geschlossen"].as_bool().unwrap());
        assert!(er.fehler.is_empty(), "{land} · {:?}", er.fehler);
        assert!(gleich(
            pruefung["fehlende_flaeche_m2"].as_f64().unwrap(),
            0.
        ));
        assert!(gleich(pruefung["quer"]["flaeche_m2"].as_f64().unwrap(), 8.));
        for a in abschnitte {
            assert_eq!(
                a["faelle"].as_array().unwrap().len(),
                10,
                "{land} · {}",
                a["offen"]
            );
            assert_eq!(a["vergleich"].as_array().unwrap().len(), 4);
            for l in a["vergleich"].as_array().unwrap() {
                assert!(l["wirksam_mm"].as_f64().unwrap() <= 150. + 1e-5, "{l}");
                assert!(
                    l["vorhanden_mm2_m"].as_f64().unwrap() >= l["soll_mm2_m"].as_f64().unwrap()
                );
                assert!(l["stirn_mm"].as_f64().unwrap() >= 35. - 1e-5);
            }
        }
        for u in pruefung["unterbrechungen"].as_array().unwrap() {
            assert_eq!(u["achsen_mm"].as_array().unwrap().len(), 7);
        }
        let mut ungueltig = f.clone();
        let mut verdreht = f.vorbereiten().unwrap().0;
        verdreht.staebe[0].ende_m[0] += 0.01;
        assert!(f
            .wandpruefung(
                f.wandabgleich.as_ref().unwrap(),
                &verdreht,
                Some(&rand),
                true,
                &e.nachweis.je_element
            )
            .unwrap_err()
            .contains("3D-Stabachse"));
        wa::fehlplatzieren(ungueltig.wandabgleich.as_mut().unwrap());
        assert_ne!(ungueltig.stand(), ungueltig.bestaetigt);
        assert!(ungueltig.rechnen().is_err());
        ungueltig.bestaetigt = ungueltig.stand();
        let abw = ungueltig.rechnen().unwrap().wandabgleich.unwrap();
        assert!(abw.fehler.iter().any(|t| t.contains("Haken 1 ")));
        assert!(abw
            .fehler
            .iter()
            .any(|t| t.contains("Haken 2 ") || t.contains("Haken 3 ")));
        let html = crate::wandabgleich::bericht(&abw);
        assert!(html.contains("&lt;script&gt;") && !html.contains("<script>"));
        println!("{land} · {} Grundstäbe, {} Zusatzstäbe, {} offene Punkte/{} Fehler im Wandabgleich · {:?}",e.plan.staebe.len(),rand.staebe.len(),er.offen.len(),er.fehler.len(),er.fehler);
        if std::env::var_os("REBAR_WANDABGLEICH_NUR_PRUEFEN").is_some() {
            continue;
        }
        let stand = crate::entwurf::Stand {
            flaechen: vec![f],
            ..Default::default()
        };
        let aus = dir.join("REBAR");
        std::fs::create_dir_all(&aus).unwrap();
        let datei = aus.join("Bewehrung.json");
        if !datei.exists() {
            crate::entwurf::speichern(&datei, &p, &stand).unwrap();
        }
        let neu = crate::entwurf::lesen(&datei, &p).unwrap();
        assert_eq!(stand, neu);
        let f = &neu.flaechen[0];
        let e = f.rechnen().unwrap();
        for ext in ["html", "json"] {
            let dst = aus.join(format!("Flaechenplan.{ext}"));
            if !dst.exists() {
                ausgabe::speichern(&dst, &p, &[(f, &e)]).unwrap();
            }
        }
        let html = std::fs::read_to_string(aus.join("Flaechenplan.html")).unwrap();
        assert!(
            html.contains("Wandabgleich mit STRUCT")
                && html.contains("Querabstützung")
                && html.contains("Öffnung")
                && !html.contains("NaN")
        );
        let doc: Value =
            serde_json::from_slice(&std::fs::read(aus.join("Flaechenplan.json")).unwrap()).unwrap();
        assert_eq!(doc["members"][0]["result"]["wandabgleich"], pruefung);
    }
}

#[test]
fn plattenverformung_uebergabe_und_ruecklesen() {
    let Some(wurzel) = std::env::var_os("REBAR_PLATTENVERFORMUNG_ORDNER") else {
        return;
    };
    for land in ["DE", "AT"] {
        let dir = Path::new(&wurzel).join(land);
        let p = Plan::oeffnen(&dir.join("Platte.kplan"), &AtomicBool::new(false)).unwrap();
        let mut stand =
            crate::entwurf::lesen(&dir.join("Deckung").join("Bewehrung.json"), &p).unwrap();
        let f = &mut stand.flaechen[0];
        assert_eq!(f.land, land);
        assert_eq!(f.stand(), f.bestaetigt);
        f.verformung = Some(crate::plattenverformung::tests::vorgabe(
            land,
            &f.region,
            "SLS_QP-001",
            false,
        ));
        assert_ne!(f.stand(), f.bestaetigt);
        f.bestaetigt = f.stand();
        let e = f.rechnen().unwrap();
        let er = e.verformung.as_ref().unwrap();
        let pruefung = serde_json::to_value(er).unwrap();
        let streifen = pruefung["streifen"].as_array().unwrap();
        assert_eq!(streifen.len(), 3);
        for s in &streifen[..2] {
            assert_eq!(
                s["luecken"].as_array().unwrap().len(),
                0,
                "{}",
                s["luecken"]
            );
            assert_eq!(s["faelle"].as_array().unwrap().len(), 6);
            for f in s["faelle"].as_array().unwrap() {
                assert!(f["meldung"].is_null(), "{}", f["meldung"]);
                assert!(!f["kurve"].as_array().unwrap().is_empty());
                if f["art"] == "SLS_QP" {
                    assert!(f["ende_mm"].as_f64().unwrap() > 0.);
                }
            }
        }
        assert!(!streifen[2]["luecken"].as_array().unwrap().is_empty());
        assert!(streifen[2]["faelle"].as_array().unwrap().is_empty());
        assert!(er.offen.iter().any(|t| t.contains("Drillmoment")));
        assert!(er.fehler.is_empty(), "{land} · {:?}", er.fehler);
        if std::env::var_os("REBAR_PLATTENVERFORMUNG_NUR_PRUEFEN").is_some() {
            continue;
        }
        let aus = dir.join("Verformung");
        std::fs::create_dir_all(&aus).unwrap();
        let datei = aus.join("Bewehrung.json");
        if !datei.exists() {
            crate::entwurf::speichern(&datei, &p, &stand).unwrap();
        }
        let neu = crate::entwurf::lesen(&datei, &p).unwrap();
        assert_eq!(stand, neu);
        let f = &neu.flaechen[0];
        let e = f.rechnen().unwrap();
        for ext in ["html", "json"] {
            let dst = aus.join(format!("Flaechenplan.{ext}"));
            if !dst.exists() {
                ausgabe::speichern(&dst, &p, &[(f, &e)]).unwrap();
            }
        }
        let html = std::fs::read_to_string(aus.join("Flaechenplan.html")).unwrap();
        assert!(
            html.contains("Plattenverformung")
                && html.contains("Biegelinien")
                && html.contains("Öffnung")
                && !html.contains("NaN")
        );
        let doc: serde_json::Value =
            serde_json::from_slice(&std::fs::read(aus.join("Flaechenplan.json")).unwrap()).unwrap();
        assert_eq!(doc["members"][0]["result"]["verformung"], pruefung);
    }
}

fn beispiel() -> Feld {
    let mut f = Feld {
        id: "P-01".into(),
        land: "DE".into(),
        region: "Bayern".into(),
        grundlage: "Synthetische Prüfung, nur Softwarevergleich".into(),
        quelle: "Manueller Bezug auf die ganze Fläche".into(),
        betrachter: "Test".into(),
        eingabe: ec2::pruefeingabe("DE", false),
        dicke_mm: 240.,
        stahl: "B500 Test".into(),
        dichte: 7850.,
        ringe_mm: vec![
            vec![[0., 0.], [5000., 0.], [5000., 4000.], [0., 4000.]],
            vec![
                [2000., 1500.],
                [3000., 1500.],
                [3000., 2500.],
                [2000., 2500.],
            ],
        ],
        ..Default::default()
    };
    for (i, art) in FAMILIEN.iter().enumerate() {
        f.lasten.push(Last {
            feld: None,
            fall: format!("K{i}"),
            art: art.to_string(),
            element: 0,
            werte: [0., 0., 0., 8., 5., 1., 3., 1.],
        });
    }
    f.bestaetigt = f.stand();
    f
}
#[test]
fn stablagen_mit_oeffnung() {
    for winkel in [0., 33., -60., 90.] {
        let mut f = beispiel();
        f.winkel_grad = winkel;
        let (plan, _) = f.vorbereiten().unwrap();
        assert!(gleich(plan.netto_m2, 19.));
        assert_eq!(
            plan.positionen.iter().map(|p| p.anzahl).sum::<usize>(),
            plan.staebe.len()
        );
        let laenge = plan.staebe.iter().map(|s| s.mm as f64).sum::<f64>();
        assert!(gleich(
            plan.kg,
            laenge * 36. * std::f64::consts::PI * 1e-9 * 7850.
        ));
        for st in &plan.staebe {
            let differenz = minus(st.start_m, st.ende_m);
            assert!(gleich(
                dot(differenz, differenz).sqrt() * 1000.,
                st.mm as f64
            ));
            for i in 0..=120 {
                let t = i as f64 / 120.;
                let [x, y, _] = std::array::from_fn(|j| {
                    (st.start_m[j] + t * (st.ende_m[j] - st.start_m[j])) * 1000.
                });
                assert!(x.min(5000. - x).min(y).min(4000. - y) >= 41. - 1e-5);
                let rand = (x - x.clamp(2000., 3000.)).hypot(y - y.clamp(1500., 2500.));
                assert!(
                    rand >= 41. - 1e-5,
                    "Achse bei {x},{y} · Öffnung nur {rand} mm"
                );
            }
        }
    }
    let mut f = beispiel();
    let n = f.rechnen().unwrap();
    assert!(!n.plan.staebe.is_empty());
    assert!(n.nachweis.je_element.contains_key(&0));
    f.ringe_mm[1][0][0] = 2001.;
    assert!(f.rechnen().is_err());
    f.ringe_mm[1][0][0] = -1.;
    assert!(f.vorbereiten().is_err());
}
#[test]
fn tensor_und_vorzeichen() {
    let v = [11., 22., 3., 4., 5., 6., 7., 8.];
    assert_eq!(drehen(v, 0., 1., 1.), [22., 11., -3., 5., 4., -6., 8., -7.]);
    assert_eq!(
        drehen(v, 1., 0., -1.),
        [11., 22., -3., -4., -5., 6., -7., 8.]
    );
    let (s, c) = 0.37_f64.sin_cos();
    let w = drehen(drehen(v, c, s, 1.), c, -s, 1.);
    for i in 0..8 {
        assert!(gleich(v[i], w[i]));
    }
}

#[test]
#[ignore = "Übergabe aus dem STRUCT-Integrationsfall mit REBAR_PLATTE_ORDNER"]
fn plan_struct_rebar() {
    let root = std::env::var_os("REBAR_PLATTE_ORDNER").expect("Ausgabe des STRUCT-Prüffalls");
    for land in ["DE", "AT"] {
        let dir = Path::new(&root).join(land);
        let p = Plan::oeffnen(&dir.join("Platte.kplan"), &AtomicBool::new(false)).unwrap();
        let data = std::fs::read(dir.join("Bericht.json")).unwrap();
        let mut r = import::lesen(&data, &p).unwrap();
        assert!(r.offen.is_empty());
        assert_eq!(r.felder.len(), 1);
        let mut f = r.felder.remove(0);
        assert_eq!(f.land, land);
        assert_eq!(f.id, "P-01");
        assert_eq!(f.dicke_mm, 240.);
        assert_eq!(f.lasten.len(), 10 * f.netz.len());
        f.eingabe = ec2::pruefeingabe(land, false);
        f.dichte = 7850.;
        f.stahl = "Teststahl B500".into();
        f.lagerlaenge_mm = Some(12000.);
        f.betrachter = "Synthetischer Softwaretest".into();
        f.bestaetigt = f.stand();
        let e = f.rechnen().unwrap();
        assert!(gleich(e.plan.netto_m2, 19.));
        assert!(!e.nachweis.je_element.is_empty());
        assert!(e.nachweis.ohne_bedarf.is_empty());
        assert_eq!(e.nachweis.raster_mm, e.plan.abstand_mm);
        assert!(e.nachweis.fehler.iter().any(|e| e.contains("Schrägriss")));
        assert!(!e
            .nachweis
            .offen
            .iter()
            .any(|m| m.contains("Gleichgewicht nicht") || m.contains("Kräftegleichgewicht nicht")));
        println!("{land} · {} Elemente · {} Datensätze · {} Stäbe · {:.3} kg · {} offen · {} Überschreitungen", f.netz.len(),f.lasten.len(),e.plan.staebe.len(),e.plan.kg,e.offen.len(),e.nachweis.fehler.len());
        let mut falsch: serde_json::Value = serde_json::from_slice(&data).unwrap();
        falsch["results"][2]["mitte"][0][3] = serde_json::json!(900.);
        assert!(import::lesen(&serde_json::to_vec(&falsch).unwrap(), &p).is_err());
        let stand = crate::entwurf::Stand {
            flaechen: vec![f],
            ..Default::default()
        };
        let datei = dir.join("Bewehrung.json");
        if !datei.exists() {
            crate::entwurf::speichern(&datei, &p, &stand).unwrap();
        }
        let geladen = crate::entwurf::lesen(&datei, &p).unwrap();
        assert_eq!(geladen, stand);
        for ext in ["html", "csv", "json", "dxf"] {
            let path = dir.join(format!("Flaechenplan.{ext}"));
            if !path.exists() {
                ausgabe::speichern(&path, &p, &[(&geladen.flaechen[0], &e)]).unwrap();
            }
        }
        let mut neu = geladen.clone();
        let f = &mut neu.flaechen[0];
        let v = varianten::suchen(
            f,
            [true, true, false, false],
            10.,
            45.,
            &AtomicBool::new(false),
        )
        .unwrap();
        println!(
            "{land} {:?}",
            v.ergebnisse
                .iter()
                .map(|z| (z.raster, z.kg, z.fehler.len(), z.unvollstaendig))
                .collect::<Vec<_>>()
        );
        let beste = v
            .ergebnisse
            .iter()
            .find(|q| q.unvollstaendig == 0 && q.fehler.is_empty())
            .unwrap();
        f.rastergrenze = Some(beste.raster);
        assert!(f.rechnen().is_err());
        f.bestaetigt = f.stand();
        let verbessert = f.rechnen().unwrap();
        let mut mit = f.clone();
        mit.randstahl = Some(randstahl::pruefeingabe(&mit, &verbessert.plan));
        let rand =
            randstahl::rechnen(mit.randstahl.as_ref().unwrap(), &mit, &verbessert.plan).unwrap();
        assert!(rand.fehler.is_empty() && !rand.staebe.is_empty());
        let geo = geometrie::deckung(&mit, &verbessert.plan, Some(&rand)).unwrap();
        mit.deckung = Some(geo.beispiel(&mit.land, &mit.region, &mit.id));
        assert!(mit.rechnen().is_err());
        mit.bestaetigt = mit.stand();
        let geprueft = mit.rechnen().unwrap();
        let d = geprueft.deckung.as_ref().unwrap();
        assert_eq!(d.seiten.len(), 4);
        assert!(gleich(d.seiten["Unterseite"].ist_mm, 35.));
        assert!(d.seiten["Öffnung 1"].ist_mm >= 35. - 1e-6);
        assert!(d.seiten["Außenrand"].ist_mm >= 35. - 1e-6);
        let pfad = dir.join("Deckung");
        std::fs::create_dir_all(&pfad).unwrap();
        assert!(gleich(geprueft.kg(), verbessert.plan.kg + rand.kg));
        println!("{land} · Zusatzstäbe {} · Zusatzmasse {:.3} kg · gesamt {:.3} kg · Überschreitungen {} · offen {}",rand.staebe.len(),rand.kg,geprueft.kg(),geprueft.fehlerzahl(),geprueft.offen.len());
        for ext in ["html", "csv", "json", "dxf"] {
            let dst = pfad.join(format!("Flaechenplan.{ext}"));
            if !dst.exists() {
                ausgabe::speichern(&dst, &p, &[(&mit, &geprueft)]).unwrap();
            }
        }
        let mit_deckung = crate::entwurf::Stand {
            flaechen: vec![mit],
            ..Default::default()
        };
        if !pfad.join("Bewehrung.json").exists() {
            crate::entwurf::speichern(&pfad.join("Bewehrung.json"), &p, &mit_deckung).unwrap();
        }
        assert_eq!(
            crate::entwurf::lesen(&pfad.join("Bewehrung.json"), &p).unwrap(),
            mit_deckung
        );
        assert!(verbessert.nachweis.fehler.is_empty());
        assert_eq!(verbessert.plan.abstand_mm, beste.tatsaechlich);
        assert!(gleich(verbessert.plan.kg, beste.kg) && beste.kg > e.plan.kg);
        let ziel = dir.join("Teilung");
        std::fs::create_dir_all(&ziel).unwrap();
        let datei = ziel.join("Bewehrung.json");
        if !datei.exists() {
            crate::entwurf::speichern(&datei, &p, &neu).unwrap();
        }
        assert_eq!(crate::entwurf::lesen(&datei, &p).unwrap(), neu);
        for ext in ["html", "csv", "json", "dxf"] {
            let path = ziel.join(format!("Flaechenplan.{ext}"));
            if !path.exists() {
                ausgabe::speichern(&path, &p, &[(&neu.flaechen[0], &verbessert)]).unwrap();
            }
        }
    }
}
