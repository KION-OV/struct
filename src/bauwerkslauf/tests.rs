use super::*;
mod gebaeuderahmen;
use crate::{
    bilanz::Rolle,
    fem,
    plan::Plan,
    system::{Körper, Lager, Last},
};

#[test]
fn bemessung_und_feldweg_aus_demselben_gebaeudelauf() {
    let p = Plan::neu();
    let mut s = System::quelle(&p);
    s.teilung = 1;
    s.teile.push(Körper {
        id: "B".into(),
        punkte: Some([[0.; 3], [6., 0., 0.]]),
        material: "Synthetisch".into(),
        e_gpa: 30.,
        nu: Some(0.2),
        rolle: Rolle::Tragend,
        gelenke: Some([true; 2]),
        b: 0.2,
        h: 0.4,
        versatz: Some([0.; 3]),
        ..Default::default()
    });
    for (x, fix) in [
        (0., [true, true, true, true, false, false]),
        (6., [false, true, true, false, false, false]),
    ] {
        s.lager.push(Lager {
            ort: [x, 0., 0.],
            fix,
            ..Default::default()
        });
    }
    for (fall, q) in [("G", 6.), ("Q", 4.)] {
        s.lasten.push(Last {
            fall: fall.into(),
            id: "B".into(),
            v: [0., 0., -q],
            ..Default::default()
        })
    }
    s.norm = Some(crate::lastmanager::tests::pruefwerte(&["Q"]));
    s.schnitte = Some(schnitte::Plan {
        wege: vec![schnitte::geschoss::Messung {
            name: "Feldmitte ab linkem Lager".into(),
            a: schnitte::geschoss::Messort {
                id: "B".into(),
                punkt: [0.; 3],
            },
            b: schnitte::geschoss::Messort {
                id: "B".into(),
                punkt: [3., 0., 0.],
            },
            grundlage: "Synthetische Messung über die halbe Feldlänge in Z".into(),
            richtung: schnitte::geschoss::Richtung::Z,
            grenze_mm: [6., 0., 0.],
            laenge_durch: [1000., 0., 0.],
            ..Default::default()
        }],
        ebenen: vec![schnitte::Ebene {
            name: "Mitte".into(),
            punkt: [3., 0., 0.],
            normale: [1., 0., 0.],
            kasten: None,
            einschliessen: false,
        }],
        ..Default::default()
    });
    let m = s.netz(&p).unwrap();
    assert_eq!(m.staebe.len(), 1);
    let l = fem::rechnen(&m, false).unwrap();
    let a = auswerten(&s, &m, &l, None).unwrap();
    assert!(a.offen.is_empty(), "{:?}", a.offen);
    let gzt = &a.familien["ULS_STR"];
    let gzg = &a.familien["SLS_CHAR"];
    let my = &gzt.stab["My"].min;
    let schnitte = schnitte::Bericht::neu(
        &s,
        "probe",
        &m,
        &l,
        &std::sync::atomic::AtomicBool::new(false),
    )
    .unwrap();
    let mitte = &schnitte.cuts[0].cases[my.ort.fall];
    assert!((mitte.internal[4] + 63.45).abs() < 1e-8);
    assert!((mitte.external[2] + 42.3).abs() < 1e-8);
    assert!((mitte.supports[2] - 42.3).abs() < 1e-8);
    assert!(mitte.residual.iter().all(|v| v.abs() < 1e-8));
    assert!((my.wert + 63.45).abs() < 1e-8, "{}", my.wert);
    assert_eq!(my.ort.gleichzeitig[4], my.wert);
    assert!(my.ort.gleichzeitig[2].abs() < 1e-8);
    assert!((gzt.auflager["Rz"].max.wert - 42.3).abs() < 1e-8);
    assert!((my.ort.x_m.unwrap() - 3.).abs() < 1e-8);
    let w = &gzg.verschiebung["uz"].min;
    let soll = 1000. * 5. * 10. * 6_f64.powi(4) / (384. * 30e6 * (0.2 * 0.4_f64.powi(3) / 12.));
    assert!((w.wert + soll).abs() < 1e-9);
    assert!((w.ort.x_m.unwrap() - 3.).abs() < 1e-8);
    assert_eq!(w.wert, gzg.sehne["uz"].min.wert);
    assert_ne!(my.ort.name, w.ort.name);
    assert_eq!(m.familie(w.ort.fall), "SLS_CHAR");
    assert_eq!(m.familie(my.ort.fall), "ULS_STR");
    assert!(l.faelle[w.ort.fall].u.iter().all(|u| norm(*u) < 1e-8));
    let id = s.stand(&p);
    let z = auswerten(&s, &m, &l, Some("B")).unwrap();
    assert_eq!(z.familien["SLS_CHAR"].verschiebung["uz"].min.wert, w.wert);
    assert!(auswerten(&s, &m, &l, Some("nicht im Netz")).is_err());
    assert_eq!(id, s.stand(&p));

    // Dasselbe G/Q-System mit einem und drei Elementen. Der Feldweg
    // muss auch ohne Knoten in der Mitte aus beiden Rechnungen folgen.
    use crate::netzpruefung::kontrolle::{self, Vorgabe};
    use std::sync::atomic::AtomicBool;
    s.pruefer = "Softwaretest".into();
    s.kontrollnetz = Some(Vorgabe {
        lagerbild: None,
        teilung: 1,
        zielweite: None,
        auszug: "B".into(),
    });
    assert!(kontrolle::vorbereiten(&s, &p, &m).is_err());
    s.kontrollnetz.as_mut().unwrap().teilung = 3;
    s.bestaetigt = s.stand(&p);
    let z = kontrolle::vorbereiten(&s, &p, &m).unwrap().unwrap();
    let rechnen = |stop| {
        kontrolle::rechnen(
            &s,
            &s.bestaetigt,
            &m,
            &l,
            &z,
            &AtomicBool::new(stop),
            &schnitte,
        )
    };
    assert!(rechnen(true).is_err());
    let vergleich = rechnen(false).unwrap();
    let v = serde_json::to_value(&vergleich).unwrap();
    assert_eq!(v["refined"]["bars"], 3);
    let fallen = w.ort.fall;
    let messung = &schnitte.movement_pairs[0].cases[fallen];
    assert_eq!(messung.limit_mm, Some(3.));
    assert!(messung.utilization.unwrap() > 1.);
    assert!(messung.relative_horizontal_mrad.is_none());
    assert!((messung.selected_mm + soll).abs() < 1e-8);
    let zweiten = &v["sectionBalance"]["movementPairs"][0]["cases"][fallen];
    assert!((zweiten["selectedMm"].as_f64().unwrap() + soll).abs() < 1e-8);
    assert!(schnitte.movement_pairs[0].cases[my.ort.fall]
        .utilization
        .is_none());
    // Gegenseite der Ebene. Nur das rechte Auflager hat den positiven
    // Hebelarm von 3 m. Die halbe Streckenlast wirkt bei +1,5 m.
    let h = &v["supportBalance"];
    assert_eq!(h["schema"], "kionov.support-balance/1");
    assert_eq!(h["designApproved"], false);
    assert_eq!(h["open"], serde_json::json!([]));
    assert_eq!(h["groups"][1]["originM"], serde_json::json!([6., 0., 0.]));
    let f = &h["cases"][my.ort.fall];
    assert_eq!(f["case"], my.ort.name);
    let q = &f["cuts"][0];
    assert_eq!(q["geometric"], true);
    assert_eq!(q["parts"].as_array().unwrap().len(), 1);
    assert_eq!(q["parts"][0][0], 1);
    for n in 0..2 {
        let nah = |x: &serde_json::Value, y: f64| {
            assert!((x.as_f64().unwrap() - y).abs() < 1e-8, "{x} / {y}")
        };
        nah(&f["reactions"][1][n][2], 42.3);
        nah(&f["reactions"][1][n][4], 0.);
        nah(&q["parts"][0][1][n][4], -126.9);
        nah(&q["supports"][n][2], 42.3);
        nah(&q["external"][n][2], -42.3);
        nah(&q["external"][n][4], 63.45);
        nah(&q["internal"][n][4], -63.45);
        for j in 0..6 {
            nah(&q["residual"][n][j], 0.);
            nah(&f["residual"][n][j], 0.);
        }
    }
    assert_eq!(v["ziel"]["coverage"]["B"]["directlyRefined"], 1);
    assert_eq!(v["ziel"]["coverage"]["B"]["refinedElements"], 3);
    assert_eq!(v["ziel"]["coverage"]["B"]["shareByMeasure"], 1.);
    assert!(
        v["ziel"]["families"]["SLS_CHAR"]["Stabweg"]["comparisons"]
            .as_u64()
            .unwrap()
            > 0
    );
    assert!(
        v["ziel"]["families"]["ULS_STR"]["Stab M"]["absoluteDifference"]
            .as_f64()
            .unwrap()
            < 1e-7
    );
    assert_eq!(v["commonNodes"], 2);
    let felder = &v["cases"][w.ort.fall]["rows"]["uz"];
    let momente = &v["member"]["cases"][my.ort.fall]["rows"]["Stab My"];
    for netz in ["reference", "refined"] {
        assert!((felder[netz]["value"].as_f64().unwrap() + soll).abs() < 1e-8);
        assert!((momente[netz]["value"].as_f64().unwrap() + 63.45).abs() < 1e-8);
        assert!((momente[netz]["xM"].as_f64().unwrap() - 3.).abs() < 1e-8);
    }
    assert!(momente["largestChange"]["delta"].as_f64().unwrap().abs() < 1e-7);
    for f in v["cases"].as_array().unwrap() {
        for (name, row) in f["rows"].as_object().unwrap() {
            if name.starts_with("Stab ") {
                assert!(row["largestChange"]["delta"].as_f64().unwrap().abs() < 1e-7);
            }
        }
    }
    let teile = bauteile::Katalog::neu(&s, &m, &l, &s.bestaetigt, &AtomicBool::new(false)).unwrap();
    let b = &teile.members["B"];
    let k = b.response.familien["SLS_CHAR"].verschiebung["uz"]
        .min
        .ort
        .fall;
    assert!((b.field_maxima[k].maximum_mm - soll).abs() < 1e-8);
    assert!(b.field_maxima[k].complete);
    assert_eq!(b.response.familien["ULS_STR"].stab["My"].min.wert, my.wert);
    assert_eq!(vergleich.member_envelopes.members["B"].elements, 3);
    assert!(
        (vergleich.member_envelopes.members["B"].field_maxima[k].maximum_mm - soll).abs() < 1e-8
    );
    let e = crate::arbeit::Ergebnis {
        eigentest: None,
        eingang: crate::lastmanager::eingang::Pruefung::neu(
            &s,
            &m,
            &l,
            "probe",
            &std::sync::atomic::AtomicBool::new(false),
        )
        .unwrap(),
        wege: crate::tragweg::Bericht::neu(
            &s,
            "probe",
            &m,
            &l,
            &std::sync::atomic::AtomicBool::new(false),
        )
        .unwrap(),
        teile,
        m,
        l,
        schnitte,
        vergleich: Some(vergleich),
        beben: None,
    };
    bemessung::balkenprobe(&s, &e, soll);
    let mut naechste = s.clone();
    naechste.kontrollnetz.as_mut().unwrap().teilung = 6;
    let plan = naechste.stand(&p);
    assert_ne!(plan, naechste.bestaetigt);
}
