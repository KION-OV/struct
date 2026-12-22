//! Räumliche Gegenrechnung in zwei Geschossen. Die Lasten an den vier
//! Stützen sind symmetrisch. Unter der horizontalen Einwirkung verschieben
//! sich die Knoten einer Ebene gleich. Die Riegel geben keine Endmomente ab.
use super::*;
use crate::{
    entwurf::{self, Stand},
    netzpruefung::kontrolle::Vorgabe,
};
use std::path::PathBuf;

const QUELLE: &str = "Synthetische Rechenprobe für die lineare FEM. Keine Bemessung oder Freigabe.";
fn stand(plan: &Plan) -> Stand {
    let mut v = Stand::neu(plan);
    let s = &mut v.system;
    s.name = "Zweigeschossiger Rahmen · 6 × 4 m · Rechenprobe".into();
    s.revision = "R1 · analytische Kontrolle".into();
    s.pruefer = "Softwarevergleich · keine Freigabe".into();
    s.annahmen=format!("{QUELLE} Vier im Fuß eingespannte, über beide Geschosse durchgehende Stützen. Alle Riegel sind beidseitig biegegelenkig. Gleiche Horizontalkräfte je Ecke, beide Richtungen gleichzeitig. G ist die vollständige vorgegebene Linienlast. Kein zusätzliches Eigengewicht. Keine Plattenwirkung, Theorie I. Ordnung, ungerissene elastische Rechtecke.");
    s.teilung = 1;
    s.zielweite = None;
    s.kontrollnetz = Some(Vorgabe {
        lagerbild: None,
        teilung: 4,
        zielweite: None,
        auszug: "R-2-A".into(),
    });
    s.schnitte = Some(schnitte::Plan {
        ebenen: [1.5, 4.5]
            .into_iter()
            .map(|z| schnitte::Ebene {
                name: format!("Geschossschnitt z = {z:.1} m"),
                punkt: [3., 2., z],
                normale: [0., 0., 1.],
                kasten: None,
                einschliessen: false,
            })
            .collect(),
        grenzen: Some(schnitte::Grenzen {
            relativ_prozent: 0.,
            kraft_kn: 1e-5,
            moment_knm: 1e-5,
            weg_mm: 1e-5,
            kraft_kn_m: 1e-5,
            moment_knm_m: 1e-5,
            quelle: format!(
                "{QUELLE} Absolute Rechentoleranz für einen analytisch lösbaren Rahmen."
            ),
        }),
        ..Default::default()
    });
    let mut n = crate::lastmanager::tests::pruefwerte(&["Q", "H"]);
    n.aktionen.get_mut("H").unwrap().kategorie =
        "Gleichzeitige Horizontallasten X und Y · Rechenprobe".into();
    n.aktionen.get_mut("Q").unwrap().kategorie = "Nutzlast der Riegel · Rechenprobe".into();
    s.norm = Some(n);
    let p = [[0., 0.], [6., 0.], [6., 4.], [0., 4.]];
    for (i, [x, y]) in p.into_iter().enumerate() {
        let ecke = ["A", "B", "C", "D"][i];
        let [x1, y1] = p[(i + 1) % 4];
        s.lager.push(Lager {
            ort: [x, y, 0.],
            fix: [true; 6],
            ..Default::default()
        });
        for (ebene, z) in [(1, 3.), (2, 6.)] {
            let kopf = [x, y, z];
            let stuetze = format!("S-{ebene}-{ecke}");
            let riegel = format!("R-{ebene}-{ecke}");
            for (id, a, b, pin, breite, hoehe) in [
                (stuetze.clone(), [x, y, z - 3.], kopf, false, 0.4, 0.4),
                (riegel.clone(), kopf, [x1, y1, z], true, 0.3, 0.55),
            ] {
                s.teile.push(Körper {
                    id,
                    geschoss: if ebene == 1 { "EG" } else { "OG" }.into(),
                    rolle: Rolle::Tragend,
                    punkte: Some([a, b]),
                    versatz: Some([0.; 3]),
                    b: breite,
                    h: hoehe,
                    material: "Homogen elastisch · Rechenprobe".into(),
                    e_gpa: 30.,
                    nu: Some(0.2),
                    gelenke: Some([pin; 2]),
                    grund: QUELLE.into(),
                    ..Default::default()
                });
            }
            for (fall, q) in [("G", 12.), ("Q", 6.)] {
                s.lasten.push(Last {
                    fall: fall.into(),
                    id: riegel.clone(),
                    v: [0., 0., -q],
                    ..Default::default()
                });
            }
            let h = ebene as f64;
            s.lasten.push(Last {
                fall: "H".into(),
                id: stuetze,
                v: [2. * h, -h, 0.],
                punkt: Some(kopf),
                ..Default::default()
            });
        }
    }
    s.bestaetigt = s.stand(plan);
    v.felder = bemessung::rahmenfelder(s);
    v.notiz = s.annahmen.clone();
    v.markierung = Some("R-2-A".into());
    v
}
fn nahe(a: f64, b: f64) {
    assert!((a - b).abs() < 2e-6, "{a} ≠ {b}");
}
fn pruefen(d: &serde_json::Value) {
    let z = &d["meshStudy"];
    assert_eq!(z["reference"]["bars"], 16);
    assert_eq!(z["refined"]["bars"], 64);
    assert_eq!(z["refinedBars"].as_array().unwrap().len(), 64);
    assert_eq!(z["supportBalance"]["open"], serde_json::json!([]));
    assert_eq!(z["ziel"]["exceeded"], 0, "{:?}", z["ziel"]["offen"]);
    assert_eq!(d["designApproved"], false);
    assert_eq!(d["syntheticAssumptions"], true);
    let teile = d["responseChecks"]["members"].as_array().unwrap();
    assert_eq!(teile.len(), 16);
    assert!(teile.iter().all(|v| v["meshCriteriaMet"] == true));
    let felder = d["responseChecks"]["fields"].as_array().unwrap();
    assert_eq!(felder.len(), 8);
    for feld in felder {
        let a = feld["rows"].as_array().unwrap();
        let b = feld["refinedRows"].as_array().unwrap();
        assert_eq!(a.len(), b.len());
        for (x, y) in a.iter().zip(b) {
            assert_eq!(x["case"], y["case"]);
            nahe(x["value"].as_f64().unwrap(), y["value"].as_f64().unwrap());
            assert_eq!(
                z["refinedBars"][y["element"].as_u64().unwrap() as usize]["id"],
                feld["memberId"]
            );
        }
    }
    assert!(felder
        .iter()
        .all(|v| v["rows"].as_array().is_some_and(|s| !s.is_empty())));
    for (i, fall) in d["cases"].as_array().unwrap().iter().enumerate() {
        let kombi = d["designBasis"]["combinations"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["case"] == *fall);
        let faktor = |name: &str| {
            kombi.map_or_else(
                || if fall == name { 1. } else { 0. },
                |v| v["factors"][name].as_f64().unwrap_or_default(),
            )
        };
        let h = faktor("H");
        let q = 12. * faktor("G") + 6. * faktor("Q");
        let f = &d["results"][i];
        // Je Ecke zwei halbe Riegel, 3 m und 2 m. Das untere Geschoss
        // trägt beide Ebenen. Die horizontalen Kräfte stehen im Verhältnis 1:2.
        for r in f["lager"].as_array().unwrap() {
            for (j, a) in [-6. * h, 3. * h, 10. * q, -15. * h, -30. * h, 0.]
                .into_iter()
                .enumerate()
            {
                nahe(r[j].as_f64().unwrap(), a);
            }
        }
        let ei = 30e6 * 0.4_f64.powi(4) / 12.;
        let ea = 30e6 * 0.4 * 0.4;
        for (k, p) in d["pointsM"].as_array().unwrap().iter().enumerate() {
            let z = p[2].as_f64().unwrap();
            let krag = |b: f64| z.min(b).powi(2) * (3. * z.max(b) - z.min(b)) / (6. * ei);
            let u = 1000. * h * (krag(3.) + 2. * krag(6.));
            let uz = -1000. * 5. * q * (z + z.min(3.)) / ea;
            for (j, a) in [2. * u, -u, uz].into_iter().enumerate() {
                nahe(f["u"][k][j].as_f64().unwrap(), a);
            }
        }
        for (j, (horizontal, vertikal, hebel)) in
            [(3., 2., 10.5), (2., 1., 3.)].into_iter().enumerate()
        {
            let soll = [
                8. * h * horizontal,
                -4. * h * horizontal,
                -20. * q * vertikal,
                4. * h * hebel,
                8. * h * hebel,
                0.,
            ];
            let schnitt = &z["supportBalance"]["cases"][i]["cuts"][j];
            for v in schnitt["internal"].as_array().unwrap() {
                for (n, y) in soll.iter().enumerate() {
                    nahe(v[n].as_f64().unwrap(), *y);
                }
            }
        }
    }
}
#[test]
fn beide_geschosse_alle_faelle_und_beide_netze() {
    let p = Plan::neu();
    let v = stand(&p);
    let daten = crate::arbeit::erneut(&p, &v).unwrap();
    pruefen(&daten);
    let dir = std::env::var_os("STRUCT_RAHMEN").map(PathBuf::from);
    let Some(dir) = dir else { return };
    let datei = dir.join("Rahmen.json");
    assert!(!datei.exists());
    entwurf::speichern(&datei, &p, &v).unwrap();
    let p = entwurf::lokal(&datei).unwrap();
    let w = entwurf::lesen(&datei, &p).unwrap();
    assert_eq!(v, w);
    let neu = crate::arbeit::erneut(&p, &w).unwrap();
    pruefen(&neu);
    assert_eq!(neu["run"], daten["run"]);
    assert_eq!(neu["results"], daten["results"]);
}
