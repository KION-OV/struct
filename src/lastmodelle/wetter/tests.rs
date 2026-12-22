use super::*;
use crate::{
    norm::Ansatz as Norm,
    system::{Körper, Lager},
};
const TEST: &str = "Synthetische Rechenprobe ohne Projektgeltung";
pub(super) fn faktoren(name: &str) -> Aktion {
    Aktion {
        art: Art::Q,
        quelle: TEST.into(),
        kategorie: name.into(),
        gamma: [0., 1.5],
        psi: Some([0.6, 0.2, 0.]),
        alpha: 1.,
        ..Default::default()
    }
}
#[test]
fn scheibe_traegt_wind_auf_zwei_raender_zonen_und_zweite_innendruckstellung() {
    let p = Plan::neu();
    let mut s = System::quelle(&p);
    // 6 x 4, ein mittiges Loch 2 x 2. Ein Feld mit pe = 1 + x/6,
    // pi = ±0,2. Der Außennormale +Y entspricht eine Last nach −Y.
    let rand = |x: f64, z: f64| {
        vec![
            [x, 0., z],
            [6. - x, 0., z],
            [6. - x, 0., 4. - z],
            [x, 0., 4. - z],
        ]
    };
    let t = Körper {
        id: "Fassade".into(),
        rolle: Rolle::Tragend,
        material: TEST.into(),
        e_gpa: 30.,
        nu: Some(0.2),
        flaeche: true,
        b: 0.25,
        versatz: Some([0.; 3]),
        gelenke: Some([false; 2]),
        kontur: rand(0., 0.),
        aussparungen: vec![rand(2., 1.)],
        ..Default::default()
    };
    let h = Empfaenger {
        wind: true,
        aussen: Some([0., 1., 0.]),
        geometrie: stand(&t),
        oeffnungen: vec![Loch::Rand13],
        begruendung: TEST.into(),
        ..Default::default()
    };
    s.teile.push(t);
    for x in [0., 6.] {
        s.lager.push(Lager {
            ort: [x, 0., 0.],
            fix: [true; 6],
            ..Default::default()
        })
    }
    s.norm = Some(Norm {
        country: "DE".into(),
        region: "Bayern".into(),
        basis: "DIN EN 1990:2010-12 + DIN EN 1990/NA:2010-12".into(),
        geltung: TEST.into(),
        generation: 1,
        probe: true,
        ..Default::default()
    });
    let mut b = Buch::neu(&s);
    b.umfang = TEST.into();
    b.empfaenger.insert("Fassade".into(), h);
    b.wind = Beleg {
        ausgabe: "DIN EN 1991-1-4/NA:2024-08".into(),
        quelle: TEST.into(),
        abschnitt: TEST.into(),
        aktion: faktoren("Wind"),
    };
    b.bilder.push(Bild {
        fall: "W1".into(),
        innen: Some(("W2".into(), -0.2)),
        beleg: TEST.into(),
        last: Ansatz::Wind(Wind {
            ort: TEST.into(),
            richtung: "−Y".into(),
            gelaende: TEST.into(),
            ze: 4.,
            zi: 4.,
            qp: [1., 1.],
            cpi: Some(0.2),
            ..Default::default()
        }),
        winkel: Some(-90.),
        luv: Some(1.),
        felder: BTreeMap::from([(
            "Fassade".into(),
            Korrektur {
                grund: TEST.into(),
                zonen: vec![Zone {
                    name: "Linear".into(),
                    bis: [6., 4.],
                    werte: [Some(1.), Some(2.)],
                    ..Default::default()
                }],
                ..Default::default()
            },
        )]),
        ..Default::default()
    });
    let (a, mut neu) = b.ableiten(&s, &p).unwrap();
    // ∫q = 24(1,5 − pi), ∫xq = 3∫q+12, ∫zq = 2∫q.
    assert_eq!(a.zeilen.len(), 6);
    for (f, w) in [("W1", 31.2), ("W2", 40.8)] {
        let r = a.cases[f].expected;
        assert!(
            (r[1] + w).abs() < 1e-8
                && (r[3] - 2. * w).abs() < 1e-8
                && (r[5] + 3. * w + 12.).abs() < 1e-8,
            "{r:?}"
        );
    }
    let m = neu.netz(&p).unwrap();
    assert!(m
        .design
        .iter()
        .all(|f| !f.factors.contains_key("W1") || !f.factors.contains_key("W2")));
    let v = neu.wetter.as_ref().unwrap().bericht(&neu, &p, &m).unwrap();
    assert_eq!(v["meshAudit"].as_object().unwrap().len(), 2);
    let s2: System = serde_json::from_slice(&serde_json::to_vec(&neu).unwrap()).unwrap();
    assert_eq!(s2, neu);
    neu.teile[0].aussparungen.clear();
    assert!(neu.netz(&p).is_err());
    let mut geaendert = s2;
    geaendert.lasten[1].v[1] *= 2.;
    assert!(geaendert.netz(&p).is_err());
}
