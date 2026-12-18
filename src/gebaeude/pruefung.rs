use super::*;
use crate::{
    arbeit,
    bettung::Bettung,
    entwurf,
    norm::{Aktion, Art as Wirkung},
    system::Lager,
};
use std::{path::Path, sync::atomic::AtomicBool};
#[test]
fn trennwand_mit_ueberlagerter_oeffnung() {
    use crate::{bilanz::Quelle, plan::Bauteil};
    let mut p = Plan::neu();
    let t = Bauteil {
        token: "W".into(),
        a: Pt { x: 1., y: 1. },
        b: Pt { x: 4., y: 5. },
        art: "Wand".into(),
        dicke: 0.1,
        hoehe: 3.,
        geschoss: 0,
        bezug: None,
        fach: Quelle::default(),
    };
    let loch = |z, h| Bauteil {
        token: "T".into(),
        a: Pt { x: 2.8, y: 3.4 },
        b: Pt { x: 2.2, y: 2.6 },
        art: "Tür".into(),
        dicke: 0.1,
        hoehe: h,
        geschoss: 0,
        bezug: Some("W".into()),
        fach: Quelle {
            bruestung_m: Some(z),
            ..Default::default()
        },
    };
    p.teile = vec![loch(0., 2.), loch(2.5, 0.5)];
    let a = Ansatz {
        wichte: 20.,
        ..Default::default()
    };
    let w = fest(&p, &t, &a, "P", 1.3).unwrap();
    assert_eq!(w.len(), 3);
    assert!(
        (w.iter()
            .map(|l| -l.v[2] * l.linie.as_ref().unwrap().laenge())
            .sum::<f64>()
            - 25.)
            .abs()
            < 1e-8
    );
    p.teile.push(loch(1.5, 1.));
    assert!(fest(&p, &t, &a, "P", 1.3).is_err());
}
fn haus(p: &Plan, land: &str, region: &str, teilung: usize) -> entwurf::Stand {
    let mut stand = entwurf::Stand::neu(p);
    let quelle =
        "Synthetische Prüfannahme zum Softwarevergleich. Kein Vorgabewert für die Bemessung."
            .to_string();
    let mut blatt = Eingabe::neu(p);
    for t in &p.teile {
        let mut a = Ansatz {
            beleg: quelle.clone(),
            ..Default::default()
        };
        match t.art.as_str() {
            "Wand" if t.dicke < 0.2 => {
                a.art = Art::Fest;
                a.wichte = 12.;
            }
            "Wand" | "Gründung" | "Decke" | "Dach" => {
                a.art = Art::Schale;
                a.material = "C30/37".into();
                a.e_gpa = 33.;
                a.nu = 0.2;
                a.wichte = 25.;
                if t.art == "Dach" {
                    a.g = 1.5;
                } else if t.art != "Wand" {
                    a.q = 2.;
                }
            }
            "Bodenaufbau" => {
                a.art = Art::Aufbau;
                a.g = 2.;
            }
            "Treppe" => {
                a.art = Art::Treppe;
                a.g = 5.;
                a.q = 3.;
            }
            "Fenster" | "Tür" => {
                a.art = Art::Fuellung;
                a.g = 0.5;
            }
            "Maß" | "Luftauslass" | "Leuchte" => {
                a.art = Art::Ohne;
                a.beleg="Zeichenhilfe oder leichte Ausstattung in der Auflast der jeweiligen Gebäudefläche enthalten. Nur Vergleichsmodell.".into();
            }
            x => panic!("Unerwartete Bauteilart {x}"),
        }
        blatt.ansaetze.insert(t.token.clone(), a);
    }
    let h = blatt.vorbereiten(p, &stand.system).unwrap();
    assert_eq!(h.frei, 0);
    blatt.bindung = h.bindung;
    let mut s = h.system;
    let g = &p.geschosse[0];
    let grund = s.teile.iter_mut().find(|t| t.id == g.platte).unwrap();
    grund.bettung = Some(Bettung {
        ks: 20.,
        nur_druck: false,
        quelle: quelle.clone(),
        grenze_kpa: Some(250.),
        setzung_mm: Some(20.),
    });
    let z = g.mitte;
    let z1 = p.geschosse[1].mitte;
    s.lager = vec![
        Lager {
            ort: [0., 0., z],
            fix: [true, true, false, false, false, false],
            ..Default::default()
        },
        Lager {
            ort: [8., 0., z],
            fix: [false, true, false, false, false, false],
            ..Default::default()
        },
        Lager {
            ort: [16., 2., z1],
            fix: [false, false, true, false, false, false],
            ..Default::default()
        },
        Lager {
            ort: [16., 8., z1],
            fix: [false, false, true, false, false, false],
            ..Default::default()
        },
    ];
    s.teilung = teilung;
    s.zielweite = std::env::var("STRUCT_HAUS_ZIELWEITE")
        .ok()
        .map(|v| v.parse().unwrap());
    if p.modell.is_none() {
        s.modellkennung = "Vergleich-Gesamtgebaeude".into();
    }
    s.annahmen="Synthetische Softwareprüfung. Massivbau mit monolithischen Anschlüssen und horizontal geführter Flächenbettung. Der Anbau steht an beiden freien Ecken auf vertikalen Einzellagern. Treppen als Einfeldläufe ohne Steifigkeitsbeitrag. Gewicht nach Wandachsen ohne Knotenabzug. Gemeinsame variable Belegung aller Geschosse zu Vergleichszwecken. Klima, Bauzustände, weitere Laststellungen, Brand, Erdbeben, Grundbruch und Detailnachweise nicht abgedeckt.".into();
    let at = land == "AT";
    s.norm = Some(crate::norm::Ansatz {
        country: land.into(),
        region: region.into(),
        generation: 1,
        basis: if at {
            "ÖNORM EN 1990:2013-03-15 + ÖNORM B 1990-1:2013-01-01"
        } else {
            "DIN EN 1990:2010-12 + DIN EN 1990/NA:2010-12 + A1:2024-05"
        }
        .into(),
        probe: true,
        geltung: quelle.clone(),
        aktionen: BTreeMap::from([
            (
                "G".into(),
                Aktion {
                    art: Wirkung::G,
                    kategorie: "Eigengewicht und ständige Auflast".into(),
                    quelle: quelle.clone(),
                    gamma: [1., 1.35],
                    ..Default::default()
                },
            ),
            (
                "Q".into(),
                Aktion {
                    art: Wirkung::Q,
                    kategorie: "Nutzung und Treppen · Kontrollstellung".into(),
                    quelle,
                    alpha: 1.,
                    gamma: [0., 1.5],
                    psi: Some([0.7, 0.5, 0.3]),
                    ..Default::default()
                },
            ),
        ]),
        ..Default::default()
    });
    let nochmal = blatt.vorbereiten(p, &s).unwrap();
    assert_eq!(nochmal.system, s);
    let mut falsch = s.clone();
    falsch.lasten.pop();
    assert!(blatt.vorbereiten(p, &falsch).is_err());
    let mut falsch = s.clone();
    falsch.teile[0].material = "Direkt bearbeitet".into();
    assert!(blatt.vorbereiten(p, &falsch).is_err());
    let m = s.netz(p).unwrap();
    eprintln!(
        "{land} · {} Knoten, {} Elemente, {} Fälle, {} Lasten",
        m.punkte.len(),
        m.schalen.len(),
        m.faelle.len(),
        s.lasten.len()
    );
    for (fall, name) in m.faelle.iter().enumerate().take(2) {
        let soll = h
            .summe
            .iter()
            .filter(|((f, _), _)| f == name)
            .map(|(_, q)| q)
            .sum::<f64>();
        let ist = m
            .lasten
            .iter()
            .filter(|(_, j, _, f)| *f == fall && *j == 2)
            .map(|(_, _, z, _)| -z)
            .sum::<f64>();
        eprintln!("{name} · {soll} / {ist} kN");
        assert!((soll - ist).abs() < 1e-6);
    }
    s.pruefer = "Softwarevergleich · keine Freigabe".into();
    s.bestaetigt = s.stand(p);
    stand.system = s;
    stand.gebaeude = Some(blatt);
    stand.markierung = Some(g.platte.clone());
    stand
}
#[test]
#[ignore = "Benötigt das lokale PLAN-Referenzhaus im Format 2"]
fn referenzhaus() {
    let datei = std::env::var_os("STRUCT_HAUS_PLAN").expect("STRUCT_HAUS_PLAN");
    let datei = Path::new(&datei);
    let p = Plan::oeffnen(datei, &AtomicBool::new(false)).unwrap();
    assert_eq!(p.geschosse.len(), 3);
    let n = std::env::var("STRUCT_HAUS_TEILUNG")
        .unwrap_or("1".into())
        .parse()
        .unwrap();
    for (land, region) in [("DE", "Bayern"), ("AT", "Tirol")] {
        let stand = haus(&p, land, region, n);
        let b = arbeit::erneut(&p, &stand).unwrap();
        assert_eq!(b["sourceModel"]["origin"], "struct-input");
        assert_eq!(b["surfaceMembers"]["members"].as_array().unwrap().len(), 25);
        assert!(b["plateBedding"]["plates"][0]["areaM2"]
            .as_f64()
            .is_some_and(|x| (x - 88.).abs() < 1e-5));
        assert_eq!(b["syntheticAssumptions"], true);
        assert_eq!(b["designApproved"], false);
        if let Some(aus) = std::env::var_os("STRUCT_HAUS_EXPORT") {
            use std::fs;
            let dir = Path::new(&aus).join(land);
            assert!(dir.is_absolute() && !dir.exists());
            fs::create_dir_all(&dir).unwrap();
            fs::copy(datei, dir.join("Haus.kplan")).unwrap();
            let pfad = dir.join("Tragwerk.json");
            entwurf::speichern(&pfad, &p, &stand).unwrap();
            assert_eq!(entwurf::lesen(&pfad, &p).unwrap(), stand);
            let bytes = serde_json::to_vec(&b).unwrap();
            eprintln!("{land} · {} Bytes", bytes.len());
            fs::write(dir.join("Bericht.json"), bytes).unwrap();
        }
    }
    p.aktuell().unwrap();
}
