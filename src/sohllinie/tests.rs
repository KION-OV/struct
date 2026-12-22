use super::*;
use crate::{
    bilanz::Rolle,
    entwurf::{self, Stand},
    plan::Plan,
    system::{Kombination, Körper, Lager, Last},
};

const BELEG: &str = "Rein synthetische Softwareprüfung ohne normative Geltung.";
fn nahe(a: f64, b: f64) {
    assert!((a - b).abs() < 2e-6, "{a} ≠ {b}");
}
#[test]
fn messstrecke_auf_gemeinsamer_kante_und_ueber_fuge() {
    let mut m = Netz::default();
    for x in 0..3 {
        for y in 0..3 {
            m.punkte.push([x as f64, y as f64, 0.])
        }
    }
    for j in [0, 1, 3, 4] {
        for ind in [vec![j, j + 3, j + 4], vec![j, j + 4, j + 1]] {
            m.schalen.push((ind, 0.24, "P".into()));
        }
    }
    let mut l = Linie {
        platte: "P".into(),
        a: [0., 1.],
        b: [2., 1.],
        ..Default::default()
    };
    let t = geometrie::schneiden(&l, &m).unwrap();
    assert_eq!(t.len(), 3);
    let kippen = Profil::bilden(&t, |i| {
        let x = m.punkte[i][0];
        (1. + 3. * x, 1.)
    })
    .unwrap();
    nahe(kippen.tilt_mrad, 3.);
    nahe(kippen.critical_slope_mrad, 0.);
    nahe(kippen.sag_mm, 0.);
    let p = Profil::bilden(&t, |i| ([1., 6., 7.][i / 3], 4.)).unwrap();
    nahe(p.sag_mm, 2.);
    nahe(p.critical_slope_mrad.abs(), 2.);
    l.a = [0., 0.];
    l.b = [2., 2.];
    assert_eq!(geometrie::schneiden(&l, &m).unwrap().len(), 3);
    m.schalen.truncate(6);
    assert!(geometrie::schneiden(&l, &m).is_err());
}
fn projekt() -> (Plan, Stand) {
    let p = Plan::neu();
    let mut st = Stand::neu(&p);
    let s = &mut st.system;
    s.name = "Softwareprüfung · Platte mit Schacht".into();
    s.revision = "Rechenprobe 1".into();
    s.annahmen = BELEG.into();
    s.pruefer = "Softwaretest".into();
    s.teilung = 4;
    s.innenrotation = true;
    s.teile.push(Körper {
        id: "P".into(),
        rolle: Rolle::Tragend,
        flaeche: true,
        kontur: vec![[0., 0., 0.], [5., 0., 0.], [5., 4., 0.], [0., 4., 0.]],
        aussparungen: vec![vec![[2., 2., 0.], [3., 2., 0.], [3., 3., 0.], [2., 3., 0.]]],
        versatz: Some([0.; 3]),
        gelenke: Some([false; 2]),
        b: 0.24,
        e_gpa: 33.,
        nu: Some(0.2),
        material: "Beton · Rechenprobe".into(),
        grund: BELEG.into(),
        bettung: Some(Bettung {
            ks: 10.,
            nur_druck: false,
            quelle: BELEG.into(),
            grenze_kpa: Some(10.),
            setzung_mm: Some(1.),
        }),
        ..Default::default()
    });
    for x in [0., 5.] {
        s.lager.push(Lager {
            ort: [x, 0., 0.],
            fix: [x == 0., true, false, false, false, false],
            ..Default::default()
        });
    }
    for (fall, p) in [("G", 6.), ("Q", 2.)] {
        s.lasten.push(Last {
            fall: fall.into(),
            id: "P".into(),
            v: [0., 0., -p],
            ..Default::default()
        });
    }
    s.norm = Some(crate::lastmanager::tests::pruefwerte(&["Q"]));
    s.kombinationen.push(Kombination {
        name: "GEO-P".into(),
        faktoren: BTreeMap::from([("G".into(), 1.1), ("Q".into(), 1.25)]),
    });
    s.bestaetigt = s.stand(&p);
    let mut l = Linie {
        name: "Messung 1".into(),
        platte: "P".into(),
        a: [0., 0.5],
        b: [5., 1.5],
        familie: "SLS_QP".into(),
        grenzen: [2., 1., 1., 0.25],
        beleg: BELEG.into(),
        bearbeiter: "Test".into(),
        druck: vec![Druck {
            kombination: "GEO-P".into(),
            situation: "Synthetische Druckkontrolle".into(),
            widerstand_kpa: 10.,
            beleg: BELEG.into(),
        }],
        ..Default::default()
    };
    l.bestaetigt = l.schluessel(&s.bestaetigt);
    st.sohllinien.push(l);
    (p, st)
}
#[test]
fn bettung_wiedereroeffnung_und_eigener_geo_fall() {
    let (p, mut st) = projekt();
    let s = &st.system;
    let m = s.netz(&p).unwrap();
    let lauf = crate::fem::rechnen(&m, false).unwrap();
    let l = &mut st.sohllinien[0];
    let profil = rechnen(l, s, &s.bestaetigt, &m, &lauf).unwrap();
    nahe(profil.area_m2, 19.);
    assert!(profil.confirmed && !profil.exceeded);
    let geo = profil.cases.iter().find(|f| f.case == "GEO-P").unwrap();
    nahe(geo.reaction, 19. * 9.1);
    nahe(geo.max_pressure, 9.1);
    nahe(geo.pressure_ratio.unwrap(), 0.91);
    nahe(
        l.vergleich(s, &m, &lauf, geo.index)
            .unwrap()
            .unwrap()
            .anteil,
        0.91,
    );
    assert!(l.vergleich(s, &m, &lauf, 0).unwrap().is_none());
    for v in &geo.profile.settlement_mm {
        nahe(*v, 0.91)
    }
    nahe(geo.profile.sag_mm, 0.);
    let mut falsch = l.clone();
    falsch.druck[0].kombination = m
        .design
        .iter()
        .find(|k| k.kind == "ULS_STR")
        .unwrap()
        .case
        .clone();
    assert!(rechnen(&falsch, s, &s.bestaetigt, &m, &lauf).is_err());
    falsch = l.clone();
    falsch.druck[0].widerstand_kpa = 8.;
    assert!(falsch.vergleich(s, &m, &lauf, geo.index).is_err());
    let q = rechnen(&falsch, s, &s.bestaetigt, &m, &lauf).unwrap();
    assert!(q.exceeded && !q.confirmed);
    falsch.a = [0., 2.5];
    falsch.b = [5., 2.5];
    assert!(geometrie::schneiden(&falsch, &m)
        .unwrap_err()
        .contains("Öffnung"));
    st.system.lasten.push(Last {
        fall: "Q".into(),
        id: "P".into(),
        punkt: Some([1., 1., 0.]),
        v: [0., 0., -30.],
        ..Default::default()
    });
    st.system.bestaetigt = st.system.stand(&p);
    l.bestaetigt = l.schluessel(&st.system.bestaetigt);
    crate::nachweisplan::pruefaufgabe(
        &mut st,
        "P",
        34,
        "Plattenbewehrung ergänzen und Setzungslinie mit lokalem Druckvergleich prüfen",
    );
    let path = std::env::var_os("STRUCT_MATERIAL_PROBEN")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join(&p.bezug.projekt_id));
    std::fs::create_dir_all(&path).unwrap();
    let datei = path.join("Bodenplatte.json");
    entwurf::speichern(&datei, &p, &st).unwrap();
    let neu = entwurf::lesen(&datei, &p).unwrap();
    assert_eq!(st, neu);
    let v = crate::arbeit::erneut(&p, &neu).unwrap();
    let q = &v["plateSettlement"]["lines"][0];
    assert_eq!(q["confirmed"], true);
    let geo = q["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["case"] == "GEO-P")
        .unwrap();
    nahe(geo["reactionKN"].as_f64().unwrap(), 19. * 9.1 + 37.5);
    let m = neu.system.netz(&p).unwrap();
    let lauf = crate::fem::rechnen(&m, false).unwrap();
    let i = geo["index"].as_u64().unwrap() as usize;
    let akt = neu.sohllinien[0]
        .vergleich(&neu.system, &m, &lauf, i)
        .unwrap()
        .unwrap();
    assert!(matches!(akt.ort,Ort::Knoten(k) if k as u64==geo["node"].as_u64().unwrap()));
    assert!(akt.anteil > 1.);
    nahe(akt.anteil, geo["pressureRatio"].as_f64().unwrap());
    assert!(geo["profile"]["sagMm"].as_f64().unwrap().abs() > 1e-4);
}
