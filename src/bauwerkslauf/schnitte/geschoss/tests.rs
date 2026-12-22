use super::*;
use crate::{entwurf, netzpruefung::kontrolle, plan::Plan as Quelle};
use std::path::PathBuf;

#[test]
fn bewegung_mit_exzentrischer_bezugsflaeche_und_zusatzweg() {
    // Das L aus drei Quadraten hat einen von null verschiedenen Produktanteil xy.
    let mut m = Netz::default();
    let o = [3_456_789., 5_678_944., 20.];
    for z in [0., 3.] {
        let start = m.punkte.len();
        for [x, y] in [
            [0., 0.],
            [1., 0.],
            [2., 0.],
            [0., 1.],
            [1., 1.],
            [2., 1.],
            [0., 2.],
            [1., 2.],
        ] {
            m.punkte.push(plus(o, [x, y, z]));
        }
        for r in [
            [0, 1, 3],
            [3, 1, 4],
            [1, 2, 4],
            [2, 5, 4],
            [3, 4, 6],
            [4, 7, 6],
        ] {
            m.schalen.push((
                r.map(|i| i + start).to_vec(),
                0.20,
                if start == 0 { "S" } else { "D" }.into(),
            ));
        }
    }
    m.faelle.push("G".into());
    let omega = [0.1, -0.2, 0.3];
    let u = m
        .punkte
        .iter()
        .map(|&p| {
            let mut v = plus([5., -7., 11.], kreuz(omega, minus(p, o)));
            if p[2] > o[2] {
                v = plus(v, [0.25, 0.35, -0.004]);
            }
            v
        })
        .collect();
    let f = Fall {
        u,
        netzvergleich: None,
        schubfeld: None,
        schritte: vec![],
        zusatzmoment: [0.; 3],
        drehung: vec![],
        armkraefte: vec![],
        last: [0.; 6],
        reaktion: [0.; 6],
        enden: vec![],
        schalen: vec![],
        mitte: vec![],
        my: vec![],
        lager: vec![],
        fehler: 0.,
    };
    let l = Lauf {
        faelle: vec![f],
        anzahl: 1,
    };
    let mut p = Messung {
        name: "Höhe".into(),
        grundlage: "Synthetisches Lot".into(),
        bezugsplatte: "S".into(),
        a: Messort {
            id: "S".into(),
            punkt: plus(o, [0.75, 0.25, 0.]),
        },
        b: Messort {
            id: "D".into(),
            punkt: plus(o, [0.75, 0.25, 3.]),
        },
        ..Default::default()
    };
    let lesen = |p: &Messung| {
        auswerten(
            std::slice::from_ref(p),
            &System::default(),
            &m,
            &l,
            &AtomicBool::new(false),
        )
        .unwrap()
    };
    let er = lesen(&p);
    assert!((er[0].reference.as_ref().unwrap().area_m2 - 3.).abs() < 1e-10);
    let q = &er[0].cases[0];
    let k = q.rotation.as_ref().unwrap();
    assert!(norm(minus(q.relative_mm, [-0.35, 0.05, -0.004])) < 1e-11);
    assert!((q.relative_horizontal_mrad.unwrap() - 0.125_f64.sqrt() / 3.).abs() < 1e-11);
    assert!(norm(minus(k.fit.rotation_mrad, omega)) < 1e-11);
    assert!(k.fit.rms_residual_mm < 1e-11);
    assert!(norm(minus(k.remaining_mm, [0.25, 0.35, -0.004])) < 1e-11);
    p.b.punkt = plus(o, [1.375, 0.125, 3.]);
    p.richtung = Richtung::Laengs;
    let v = lesen(&p);
    let x = &v[0].cases[0];
    assert!(x.relative_horizontal_mrad.is_none());
    assert!((x.selected_mm - dot([0.25, 0.35, -0.004], einheit(p.achse()))).abs() < 1e-10);
    assert!(bezug::Basis::neu(&m, "Unbekannt").is_err());
    p.b.punkt = plus(o, [1.5, 1.5, 3.]);
    assert!(
        p.ort(&m).is_err(),
        "Das ausgesparte Viertel enthält keine Elemente."
    );
    p.b.punkt = plus(o, [1., 1., 3.]);
    p.grundlage.clear();
    assert!(pruefen(&[p], &m).is_err());
    m.punkte[3][2] += 0.01;
    assert!(bezug::Basis::neu(&m, "S").is_err());
}

#[test]
#[ignore = "Schreibt ausschließlich das explizit angeforderte synthetische Haus mit Wegmessungen"]
fn haus_geschosse_und_anbau() {
    let quelle = PathBuf::from(std::env::var_os("STRUCT_HAUS_PROBE").unwrap());
    let plan = Quelle::oeffnen(&quelle.join("Haus.kplan"), &AtomicBool::new(false)).unwrap();
    let mut stand = entwurf::lesen(&quelle.join("Haus-Halbierung.json"), &plan).unwrap();
    let s = &mut stand.system;
    assert_eq!(
        s.stand(&plan),
        "sha256:9e56bf20e8449bec9ea0d41dd21919caad0ddc58d2e96102b274de095d5afff4"
    );
    assert!(s.norm.as_ref().unwrap().probe);
    s.bestaetigt.clear();
    s.name = "Haus · Geschosswege, Drehung und Setzung · Rechenprobe".into();
    let id = |k: &str| {
        s.teile
            .iter()
            .find(|t| t.id.ends_with(k))
            .unwrap()
            .id
            .clone()
    };
    let lot = |k: &str, z: f64| Messort {
        id: id(k),
        punkt: [8., 2., z],
    };
    let boden = lot("8f25", -3.10);
    let ug = lot("8f26", -0.22);
    let eg = lot("8f27", 3.11);
    let dach = lot("8f24", 6.18);
    let mut anf = Vec::new();
    for (name, a, b) in [
        ("Rücksprung · Untergeschoss", boden.clone(), ug.clone()),
        ("Rücksprung · Erdgeschoss", ug.clone(), eg.clone()),
        ("Rücksprung · Obergeschoss", eg, dach.clone()),
        ("Rücksprung · Boden bis Dach", boden.clone(), dach),
        (
            "Gebäudeecke · Boden bis Dach",
            Messort {
                id: id("8f25"),
                punkt: [12., 8., -3.1],
            },
            Messort {
                id: id("8f24"),
                punkt: [12., 8., 6.18],
            },
        ),
    ] {
        anf.push(Messung{name:name.into(),a,b,bezugsplatte:boden.id.clone(),
            grundlage:"Synthetische Prüfung der horizontalen Relativbewegung. L/2000, L/3000 und L/4000 sind ausschließlich Testvorgaben ohne normative Geltung. Keine starre Decke angenommen.".into(),
            laenge_durch:[2000.,3000.,4000.],..Default::default()});
    }
    for (name, a, b) in [
        (
            "Anbau · Weg zum Ecklager",
            Messort {
                id: id("E.03"),
                punkt: [12., 8., -0.22],
            },
            Messort {
                id: id("E.03"),
                punkt: [16., 8., -0.22],
            },
        ),
        (
            "Plattenfeld · Boden bis Decke",
            Messort {
                id: id("8f25"),
                punkt: [3.60, 4.27, -3.10],
            },
            Messort {
                id: id("8f26"),
                punkt: [3.60, 4.27, -0.22],
            },
        ),
        (
            "Setzung · Diagonale",
            Messort {
                id: id("8f25"),
                punkt: [0., 0., -3.10],
            },
            Messort {
                id: id("8f25"),
                punkt: [12., 8., -3.10],
            },
        ),
    ] {
        anf.push(Messung{name:name.into(),a,b,bezugsplatte:boden.id.clone(),richtung:Richtung::Z,
            grundlage:"Synthetische Prüfung des vertikalen Relativwegs. 2 mm sind eine Testvorgabe für den charakteristischen Gebrauchszustand. Weitere Grenzen und reale Ausführung offen.".into(),
            grenze_mm:[2.,0.,0.],..Default::default()});
    }
    s.schnitte.as_mut().unwrap().wege = anf;
    let m = s.netz(&plan).unwrap();
    let z = kontrolle::vorbereiten(s, &plan, &m).unwrap().unwrap();
    assert_eq!((m.schalen.len(), z.m.schalen.len()), (4744, 18976));
    s.bestaetigt = s.stand(&plan);
    stand.felder = crate::bauwerkslauf::bemessung::hausprobe(s);
    let ziel =
        PathBuf::from(std::env::var_os("STRUCT_HAUS_NEU").unwrap()).join("Haus-Geschosswege.json");
    assert!(!ziel.exists());
    entwurf::speichern(&ziel, &plan, &stand).unwrap();
    assert!(entwurf::lesen(&ziel, &plan).unwrap() == stand);
}
