use super::*;
use std::sync::atomic::AtomicBool;
fn daten(f: &mut Feld) {
    let wand = f.eingabe.wand;
    f.eingabe = ec2::pruefeingabe(&f.land, wand);
    let st = &mut f.eingabe;
    st.stab_mm = [12., 16., 12., 16.];
    st.teilung_mm = [125.; 4];
    st.aussen_y = [!wand && f.dicke_mm > 210.; 2];
    st.rand_mm = if wand { 150. } else { 35. };
    st.deckung_mm = [35.; 2];
    if let Ok(j) = std::env::var("REBAR_PLATTENANSCHLUSS_RASTER") {
        let a: [f64; 8] = serde_json::from_str(&j).unwrap();
        let r = if f.id.ends_with("8f25") || f.id.ends_with("8f07") {
            0
        } else {
            4
        };
        let u = r + usize::from(!wand);
        for i in [1, 3] {
            if a[u] > 0. {
                st.teilung_mm[i] = a[u];
                f.randstart[i] = Some(a[u + 2]);
            }
        }
    }
    st.wand_teststand(f.dicke_mm);
    f.stahl = "Teststahl B500".into();
    f.dichte = 7850.;
    f.betrachter = "Synthetische Prüfung REBAR".into();
    f.lagerlaenge_mm = Some(12000.);
    f.bestaetigt = f.stand();
}
fn beispiel(s: &Feld, w: &Feld) -> Eingabe {
    let quelle = "Prüfannahme im PLAN-Referenzhaus, ohne Projektgeltung";
    Eingabe{
        name:"Bodenplatte und Kellerwand Süd".into(),platte:s.id.clone(),wand:w.id.clone(),land:s.land.clone(),region:s.region.clone(),
        norm:if s.land=="DE"{DE}else{AT}.into(),beleg:format!("{quelle} · B500, ungeschweißte Einzelstäbe."),
        geometrie:format!("{quelle} · halbe Wandbreite steht auf der Bodenplatte. Mittelebenen aus STRUCT."),
        betonage:format!("{quelle} · Zuerst Bodenplatte, Fuge aufrauen und reinigen, stehend betonierte Wand. Horizontal mäßiger und vertikal guter Verbund."),
        montage:format!("{quelle} · Winkelstäbe und U-Bügel vor dem Schließen des Korbs einstellen. Einbaufolge und Wandüberstand gesondert beurteilen."),
        kraftquelle:format!("{quelle} · Simultane STR-Sätze am jeweiligen Schwerpunktschnitt. Zusätzlicher Randzug 5 kN je Stab als Detailannahme."),
        von_mm:861.,bis_mm:7143.,seite:-1,deckung_mm:35.,lieferung_mm:12000.,spannweite_mm:8000.,auflager_mm:90.,stirn_mm:47.,arbeitsfuge:"rau".into(),querzug:false,
        winkel:Winkel{d:10.,rolle:200.,einstand:[60.,122.],tiefe:[145.,105.],wand_mm:1450.,platte_mm:1450.,raster_mm:190.,verschieben_mm:75.},
        steck:Steck{d:10.,rolle:40.,achse_mm:73.,schenkel_mm:1800.,raster_mm:195.,verschieben_mm:65.},
        rand:Rand{d:10.,abstand_mm:256.,tiefe_mm:90.,zug_kn:5.,ueberstand_mm:400.,as_mm2:75.},
        national:(s.land=="AT").then(||National{beleg:format!("{AT} · {quelle} · Rechenwerte für 6.2.5, 8 und 9.3 ohne normative Geltung."),mu:0.7,nu:0.5,fbd_h:2.1,fbd_v:3.,alpha5:1.,alpha6:1.5,d_winkel:20.,d_u:4.,anteil_feld:0.5,teilspannung:0.25,reichweite:0.2,teilung_mm:220.}),
        ..Default::default()
    }
}
#[test]
fn plattenanschluss_fugengleichgewicht() {
    let b = Achsen {
        von_y: 0.,
        bis_y: 180.,
        ..Default::default()
    };
    let r = Regeln {
        betonspannung: 10.,
        ..Default::default()
    };
    let (c, t, rest) = druckzug(-300., 0., &b, [60., 120.], &r).unwrap();
    assert!(rest < EPS && (c[0] - 400.).abs() < EPS && (t[1] - 100.).abs() < EPS);
    let (c, t, rest) = druckzug(100., 9., &b, [60., 120.], &r).unwrap();
    assert!(rest < EPS && c.iter().sum::<f64>() < EPS && (t[0] - 50.).abs() < EPS);
    let grenze = momentgrenze(-300., &b, [60., 120.], 10.).unwrap();
    assert!((grenze[0] + 90.).abs() < EPS && (grenze[1] - 36.).abs() < EPS);
    assert!(momentgrenze(-1801., &b, [60., 120.], 10.).is_none());
}
#[test]
fn plattenanschluss_referenzhaus() {
    let Some(wurzel) = std::env::var_os("REBAR_PLATTENANSCHLUSS_ORDNER") else {
        return;
    };
    for land in ["DE", "AT"] {
        let dir = Path::new(&wurzel).join(land);
        let p = Plan::oeffnen(&dir.join("Haus.kplan"), &AtomicBool::new(false)).unwrap();
        let bericht = super::super::import::oeffnen(&dir.join("Bericht.json"), &p).unwrap();
        let mut f = bericht.felder;
        assert_eq!(f.len(), 25, "{:?}", bericht.offen);
        let index = |endung: &str| f.iter().position(|q| q.id.ends_with(endung)).unwrap();
        let (i, j) = (index("8f25"), index("8f07"));
        let (k, l) = (index("8f24"), index("8edf"));
        daten(&mut f[i]);
        daten(&mut f[j]);
        daten(&mut f[k]);
        daten(&mut f[l]);
        let mut boden = beispiel(&f[i], &f[j]);
        boden.bestaetigt = boden.stand(&f);
        let mut v = beispiel(&f[k], &f[l]);
        v.name = "Dachplatte und Obergeschosswand Süd".into();
        v.betonage="Prüfannahme · Stehende Wand zuerst herstellen, Arbeitsfuge aufrauen. Anschließend Dachplatte betonieren.".into();
        v.steck.achse_mm = 58.;
        v.steck.rolle = 50.;
        v.rand.tiefe_mm = 80.;
        v.bis_mm = 7155.;
        if let Ok(override_json) = std::env::var("REBAR_PLATTENANSCHLUSS_VARIANTE") {
            assert!(std::env::var_os("REBAR_PLATTENANSCHLUSS_NUR_PRUEFEN").is_some());
            let mut u = serde_json::to_value(&v).unwrap();
            let changes: serde_json::Value = serde_json::from_str(&override_json).unwrap();
            for (key, value) in changes.as_object().unwrap() {
                if let Some((a, b)) = key.split_once('.') {
                    u[a][b] = value.clone()
                } else {
                    u[key] = value.clone()
                }
            }
            v = serde_json::from_value(u).unwrap();
        }
        v.bestaetigt = v.stand(&f);
        let eingaben = vec![boden, v.clone()];
        let q = rechnen(&p, &f, &eingaben).unwrap();
        let vergleich = std::env::var_os("REBAR_PLATTENANSCHLUSS_VERGLEICH").is_some();
        for e in &q.ergebnisse {
            let mut stats = serde_json::json!({"land":land,"name":e.name,"lauf":e.lauf,"snapshot":e.snapshot,"stand":e.stand,"bestand":q.bestand.len(),"eisen":e.eisen.len(),"masse_kg":e.kg,"kollisionen":q.fehlstellen.len(),"offen":e.offen.len(),"fehler":e.fehler.len(),"anzahl_faelle":e.faelle.len(),"anzahl_orte":e.orte.len(),"anker":e.tragfaehig_verankert,"bedarf":e.as_erforderlich,"vorhanden":e.as_verlegt,"nennteilung":e.nennteilung_grenze_mm,"licht":e.abstand,"teilung":e.max_teilung});
            stats["momentgrenze_verletzt"] = serde_json::json!(e
                .faelle
                .iter()
                .filter(|z| z.kontakt_ausreichend == Some(false))
                .count());
            stats["druckgrenze_verletzt"] = serde_json::json!(e
                .faelle
                .iter()
                .filter(|z| z.druck_mpa > e.regeln.betonspannung + EPS)
                .count());
            stats["orte_fehlend"] =
                serde_json::json!(e.orte.iter().filter(|z| !z.erfuellt).count());
            stats["max_druck_mpa"] =
                serde_json::json!(e.faelle.iter().map(|z| z.druck_mpa).fold(0., f64::max));
            stats["max_schub_mpa"] =
                serde_json::json!(e.faelle.iter().map(|z| z.schub_mpa).fold(0., f64::max));
            stats["max_moment"] = serde_json::json!(e
                .faelle
                .iter()
                .filter(|z| z.kontakt_ausreichend.is_some())
                .max_by(|a, b| a.moment_fuge.abs().total_cmp(&b.moment_fuge.abs()))
                .map(|z| (
                    &z.fall,
                    z.element,
                    z.moment_fuge,
                    z.grenze_mit_achsen,
                    z.grenze_mit_deckung
                )));
            println!("Werte {}", stats);
            println!("{land} · {} Felder · {} bestehende Stäbe · {} neue · {} kg · {} Kollisionen · {} offen · As {:?} / {:?} · Fehler {:?}",f.len(),q.bestand.len(),e.eisen.len(),e.kg,q.fehlstellen.len(),e.offen.len(),e.as_verlegt,e.as_erforderlich,e.fehler.iter().take(4).collect::<Vec<_>>());
            assert!(
                q.fehlstellen.is_empty(),
                "{:?}",
                q.fehlstellen.iter().take(2).collect::<Vec<_>>()
            );
            if !vergleich {
                assert!(e.fehler.is_empty());
                assert!(e.orte.iter().all(|q| q.erfuellt));
                assert!(e.faelle.iter().all(|q| q.erfuellt));
            }
            assert!(
                e.faelle.len() >= 8 && e.eisen.len() > 90 && (e.basis.breite() - 180.).abs() < EPS
            );
            assert!(e.abstand.deckung_mm.unwrap() >= v.deckung_mm - EPS);
        }
        assert!(q.ergebnisse[0].basis.unten && !q.ergebnisse[1].basis.unten);
        let mut ungueltig = v.clone();
        ungueltig.seite = 1;
        assert!(ungueltig.basis(&f).is_err());
        assert!(rechnen(&p, &f, &[ungueltig]).is_err());
        if std::env::var_os("REBAR_PLATTENANSCHLUSS_NUR_PRUEFEN").is_some() {
            continue;
        }
        let aus = dir.join("Plattenanschluss");
        std::fs::create_dir_all(&aus).unwrap();
        let datei = aus.join("Bewehrung.json");
        let s = crate::entwurf::Stand {
            flaechen: f,
            plattenanschluesse: eingaben,
            ..Default::default()
        };
        if !datei.exists() {
            crate::entwurf::speichern(&datei, &p, &s).unwrap();
        }
        let neu = crate::entwurf::lesen(&datei, &p).unwrap();
        assert!(s == neu);
        let wieder = rechnen(&p, &neu.flaechen, &neu.plattenanschluesse).unwrap();
        assert!(serde_json::to_value(&q).unwrap() == serde_json::to_value(&wieder).unwrap());
        for typ in ["html", "json", "dxf", "csv"] {
            let path = aus.join(format!("Anschlussplan.{typ}"));
            if !path.exists() {
                ausgabe::speichern(&path, &p, &neu.plattenanschluesse, &wieder).unwrap();
            }
            let t = std::fs::read_to_string(path).unwrap();
            match typ {
                "html" => {
                    assert!(t.contains("Biegeliste") && t.contains("<svg") && !t.contains("NaN"))
                }
                "json" => {
                    let data: serde_json::Value = serde_json::from_str(&t).unwrap();
                    assert!(data["result"] == serde_json::to_value(&q).unwrap());
                }
                "dxf" => assert!(t.ends_with("EOF\r\n") && t.contains("ENTWURF_A1_P")),
                "csv" => assert_eq!(
                    t.lines().count(),
                    q.bestand.len() + q.ergebnisse.iter().map(|q| q.eisen.len()).sum::<usize>() + 1
                ),
                _ => unreachable!(),
            }
        }
    }
}
