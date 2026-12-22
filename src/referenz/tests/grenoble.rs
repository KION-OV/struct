//! Beobachtete Biegeformen und Frequenzverhältnisse eines Wohnhauses.
//! Reale Quelle, digitalisierte Größen, modellierte Steifigkeiten und rein
//! numerische Einheitslasten trennen. Keine bekannte absolute Etagenmasse.
use super::*;
use crate::erdbeben::vergleich::{Amplitude, Eingabe, Masse, Messung};

// Michel, Guéguen und Bard, arXiv:0710.1210, Abb. 12, 1. Form,
// unten nach oben, gerundet in GN/m. Höhe nach Abb. 5 angenähert.
const X: [f64; 9] = [4.93, 3.55, 3.70, 2.23, 2.56, 2.24, 2.56, 1.66, 0.75];
const Y: [f64; 9] = [4.12, 2.80, 2.70, 1.74, 1.92, 1.31, 1.18, 0.82, 0.45];
const H: f64 = 35. / 9.;
fn ort(n: usize) -> Punkt {
    [0., 0., n as f64 * H]
}
fn beobachtung() -> Eingabe {
    let mut m=Eingabe{
        quelle:"Michel, Guéguen und Bard, https://arxiv.org/abs/0710.1210 · gleiche relative Etagenmassen nach Abschnitt 3, absolutes Gesamtgewicht offen.".into(),
        vereinfachung:"Zwei Schubketten mit einem räumlichen Ersatzstab je Ebene, X längs und Y quer. Keine Torsion, keine Bodenbewegung und keine Nachbargebäude. Gleich hohe Ebenen auf 35 m nach Abb. 5 angenähert. Steifigkeiten aus Abb. 12, erste Umgebungsformen abgelesen. Deren Vergleich ist abhängig von der Kalibrierung. Reelle Ordinaten nach Abb. 5 gerundet. Die übrigen Messungen sind keine geometrische Bestandsprüfung.".into(),
        anzahl:8,relativ:true,
        massen:(1..=9).map(|i|Masse{ort:ort(i),wert:1.,name:format!("Ebene {i}")}).collect(),
        ..Default::default()
    };
    let mut erfassen = |kanal: &str,
                        richtung: usize,
                        rang: usize,
                        hz: f64,
                        bezug: Option<&str>,
                        beleg: &str,
                        a: Option<[f64; 9]>| {
        m.formen.push(Messung {
            kanal: kanal.into(),
            richtung: Some(richtung),
            rang,
            hz,
            bezug: bezug.map(String::from),
            beleg: beleg.into(),
            anteile: a
                .into_iter()
                .flatten()
                .enumerate()
                .map(|(i, wert)| Amplitude {
                    ort: ort(i + 1),
                    richtung,
                    wert,
                })
                .collect(),
            ..Default::default()
        });
    };
    erfassen(
        "AV-Y1",
        1,
        1,
        2.28,
        None,
        "Umgebung · Tabelle 1 und Abb. 5 · Kalibrierung",
        Some([0.12, 0.21, 0.29, 0.41, 0.52, 0.64, 0.76, 0.88, 1.]),
    );
    erfassen(
        "AV-X1",
        0,
        1,
        2.73,
        Some("AV-Y1"),
        "Umgebung · Tabelle 1 und Abb. 5 · Kalibrierung",
        Some([0.12, 0.23, 0.33, 0.49, 0.60, 0.72, 0.80, 0.89, 1.]),
    );
    erfassen(
        "AV-X2",
        0,
        2,
        7.71,
        Some("AV-X1"),
        "Umgebung · Text S. 15 und Abb. 5. Tabelle 1 führt diese Form nicht separat.",
        Some([-0.42, -0.70, -0.85, -1., -0.84, -0.47, -0.08, 0.48, 1.]),
    );
    erfassen(
        "AV-Y2",
        1,
        2,
        8.69,
        Some("AV-Y1"),
        "Umgebung · Tabelle 1 und S. 15 · Form unsicher",
        None,
    );
    erfassen(
        "AV-Y3",
        1,
        3,
        15.5,
        Some("AV-Y1"),
        "Umgebung · Tabelle 1, keine Formordinaten",
        None,
    );
    erfassen(
        "BD-Y1",
        1,
        1,
        2.27,
        None,
        "Brückenabbruch · Tabelle 3",
        None,
    );
    erfassen(
        "BD-X1",
        0,
        1,
        2.75,
        Some("BD-Y1"),
        "Brückenabbruch · Tabelle 3",
        None,
    );
    erfassen(
        "BD-Y2",
        1,
        2,
        8.46,
        Some("BD-Y1"),
        "Brückenabbruch · Tabelle 3. Schwache Übereinstimmung der beiden Messformen (MAC 20 %).",
        None,
    );
    m
}
fn modell() -> (Plan, Stand) {
    let p = plan("grenoble");
    let mut d = Stand::neu(&p);
    let s = &mut d.system;
    s.name = "Grenoble · neun Ebenen · dynamisches Ersatzmodell".into();
    s.teilung = 1;
    s.revision = "Rekonstruktion nach Abb. 5 und 12".into();
    s.pruefer = "Interne Gegenrechnung".into();
    s.annahmen="Abgelesene Geschosssteifigkeiten k je Achse über 12 EI/L³. Für E=30 GPa berechnete Ersatzquerschnitte, keine tatsächlichen Bauteilabmessungen. Die gesperrten Rotationen erzwingen die Schubkinematik. X und Y sind rechnerische Prüflasten am Dach, keine beobachteten Lasten.".into();
    s.lager.push(Lager {
        ort: ort(0),
        fix: [true; 6],
        ..Default::default()
    });
    for i in 0..9 {
        let r = (X[i] / Y[i]).sqrt();
        let b = (Y[i] * 1e6 * H.powi(3) / (30e6 * r)).powf(0.25);
        let id = format!("E{}", i + 1);
        s.hoehen.insert(id.clone(), ort(i + 1)[2]);
        s.teile.push(Körper {
            id: id.clone(),
            geschoss: id,
            rolle: Rolle::Tragend,
            punkte: Some([ort(i), ort(i + 1)]),
            versatz: Some([0.; 3]),
            gelenke: Some([false; 2]),
            b,
            h: b * r,
            e_gpa: 30.,
            nu: Some(0.2),
            material: "Äquivalente Schubfeder".into(),
            ..Default::default()
        });
        s.lager.push(Lager {
            ort: ort(i + 1),
            fix: [false, false, true, true, true, true],
            ..Default::default()
        });
    }
    for (fall, v) in [("X", [1., 0., 0.]), ("Y", [0., 1., 0.])] {
        s.lasten.push(Last {
            fall: fall.into(),
            id: "E9".into(),
            punkt: Some(ort(9)),
            v,
            ..Default::default()
        });
    }
    s.eigenprobe = Some(Box::new(beobachtung()));
    s.bestaetigt = s.stand(&p);
    let mut q = Serie::neu(&Bindung::neu(s, &p, None, &s.bestaetigt).unwrap());
    q.art = Art::Handrechnung;
    q.name = "Nachgiebigkeit der beiden Schubketten".into();
    q.urheber = "Interne Gegenrechnung".into();
    q.dokument =
        "Steifigkeiten in GN/m aus Abb. 12 · Michel, Guéguen und Bard, arXiv:0710.1210".into();
    q.verfahren="Einheitslast in kN, Ebenenweg in mm aus der Summe der Kehrwerte bis einschließlich dieser Ebene geteilt durch 1000.".into();
    q.abgrenzung="Prüft die rechnerische Reproduktion der Geschosssteifigkeiten. Kein Vergleich mit gemessenen statischen Wegen.".into();
    q.grundlage = "Numerische Übereinstimmung im linearen Ersatzsystem".into();
    for (fall, k, komponente) in [("X", X, "ux"), ("Y", Y, "uy")] {
        for i in 1..=9 {
            q.punkte.push(Punktwert {
                zeichen: format!("{fall}-{i}"),
                fall: fall.into(),
                name: format!("E{i}"),
                punkt_m: Some(ort(i)),
                komponente: komponente.into(),
                einheit: "mm".into(),
                wert: Some(k[..i].iter().map(|k| 1. / (1000. * k)).sum()),
                ziel: Some(Ziel {
                    absolut: 1e-10,
                    prozent: 0.,
                }),
                ..Default::default()
            });
        }
    }
    q.zuordnung = q.schluessel();
    d.referenzen.push(q);
    (p, d)
}
// Unabhängige Eigenwerte aus der Tridiagonalmatrix per Sturm-Folge, ohne
// FEM-Matrizen, E-Modul, Querschnitte oder Inversiteration von STRUCT.
fn wurzeln(k: [f64; 9]) -> Vec<f64> {
    (1..=9)
        .map(|j| {
            let (mut unten, mut oben) = (0., 4. * k.iter().copied().fold(0., f64::max));
            for _ in 0..64 {
                let u = 0.5 * (unten + oben);
                let mut d = 0.;
                let mut kleiner = 0;
                for i in 0..9 {
                    d = k[i] + k.get(i + 1).copied().unwrap_or_default()
                        - u
                        - if i > 0 { k[i] * k[i] / d } else { 0. };
                    if d.abs() < 1e-20 {
                        d = -1e-20;
                    }
                    if d < 0. {
                        kleiner += 1;
                    }
                }
                if kleiner >= j {
                    oben = u
                } else {
                    unten = u
                }
            }
            oben.sqrt()
        })
        .collect()
}
#[test]
fn wohnhaus_geschosse_sturm_und_messung() {
    let (p, mut s) = modell();
    let d = crate::arbeit::erneut(&p, &s).unwrap();
    let r = &d["referenceComparison"]["series"][0]["comparison"];
    assert_eq!(r["compared"], 18, "{r}");
    assert_eq!(r["exceeded"], 0, "{r}");
    let m = &d["modalComparison"];
    assert_eq!(m["rows"].as_array().map(Vec::len), Some(8), "{m}");
    assert_eq!(m["open"], json!([]));
    let mut z = wurzeln(X);
    z.extend(wurzeln(Y));
    z.sort_by(f64::total_cmp);
    for i in 0..8 {
        let q = &m["modes"][i];
        assert!((q["relativeToFirst"].as_f64().unwrap() - z[i] / z[0]).abs() < 1e-6);
        assert!(q["frequencyHz"].is_null());
    }
    assert!(m["rows"][0]["mac"].as_f64().is_some_and(|x| x > 0.97));
    assert!(m["rows"][3]["deviationPercent"].as_f64().unwrap().abs() > 1.);
    speichern("Grenoble", &p, &s);
    let v = s.system.eigenprobe.as_mut().unwrap();
    v.relativ = false;
    for q in &mut v.massen {
        q.wert = 300.;
    }
    v.formen[1].bezug = None;
    v.formen[2].anteile[0].ort = [42.; 3];
    v.formen[3].bezug = Some("fehlt".into());
    s.system.bestaetigt = s.system.stand(&p);
    let d = crate::arbeit::erneut(&p, &s).unwrap();
    let q = &d["modalComparison"];
    assert_eq!(q["open"].as_array().unwrap().len(), 2);
    assert_eq!(q["totalMassT"], 2700.);
    assert!(
        (q["modes"][0]["frequencyHz"].as_f64().unwrap()
            - z[0] * (1e6_f64 / 300.).sqrt() / std::f64::consts::TAU)
            .abs()
            < 1e-6
    );
}
