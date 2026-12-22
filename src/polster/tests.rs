use super::*;
use crate::{
    bauwerkslauf::schnitte::Ebene,
    fem::rechnen,
    system::{Iteration, Körper},
};
use std::sync::atomic::AtomicBool;

pub(crate) fn platte(art: Wirkung) -> (System, Netz) {
    let mut m = Netz::default();
    m.innenrotation = true;
    m.punkte = vec![[0., 0., 0.], [2., 0., 0.], [2., 1., 0.], [0., 1., 0.]];
    m.faelle = vec!["G".into()];
    m.basisanzahl = 1;
    m.rahmen
        .insert("P".into(), [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]]);
    m.material.insert("P".into(), [30e6, 0.2]);
    m.schalen = vec![
        (vec![0, 1, 2], 0.2, "P".into()),
        (vec![0, 2, 3], 0.2, "P".into()),
    ];
    m.fix.insert(0, [true, true, false, false, false, false]);
    m.fix.insert(1, [false, true, false, false, false, false]);
    let mut s = System::default();
    s.teile.push(Körper {
        id: "P".into(),
        rolle: Rolle::Tragend,
        flaeche: true,
        b: 0.2,
        ..Default::default()
    });
    s.auflagerflaechen.push(Auflager {
        name: "F1".into(),
        id: "P".into(),
        mitte: [1., 0.5, 0.],
        laenge_m: 2.,
        breite_m: 1.,
        winkel_grad: 0.,
        ks_mn_m3: 10.,
        wirkung: Some(art),
        beleg: "Rechenprobe · analytisch".into(),
    });
    (s, m)
}
fn nahe(x: f64, y: f64) {
    assert!((x - y).abs() < 2e-7, "{x} ≠ {y}");
}

#[test]
fn halber_druckkontakt_in_zwei_durchschnittenen_dreiecken() {
    let (s, mut m) = platte(Wirkung::NurDruck);
    einsetzen(&s, &mut m).unwrap();
    // Exakte Lösung: starre Neigung w=(x−1) mm, q=10 max(1−x,0).
    // Geschlossene Integrale ∫_0^1∫_0^1 N_i q dy dx für die Diagonale 0–2.
    for (i, p) in [115., 5., 35., 85.].into_iter().enumerate() {
        m.lasten.push((i, 2, -p / 48., 0));
    }
    assert!(rechnen(&m, false).is_err());
    m.iteration = Some(Iteration {
        schritte: 2,
        limit: 30,
        toleranz: 1e-9,
    });
    let l = rechnen(&m, false).unwrap();
    let f = &l.faelle[0];
    for (i, p) in m.punkte.iter().enumerate() {
        nahe(f.u[i][2], p[0] - 1.);
        nahe(f.drehung[i][1], -0.001);
    }
    let b = bericht(&s, &m, &l, &AtomicBool::new(false)).unwrap();
    let a = &b[0].cases[0];
    nahe(a.at_centre[2], 5.);
    nahe(a.at_centre[3], 0.);
    nahe(a.at_centre[4], 10. / 3.);
    nahe(a.centroid_m.unwrap()[0], 1. / 3.);
    nahe(a.centroid_m.unwrap()[1], 0.5);
    nahe(a.separation_m2, 1.);
    nahe(a.compression_m2, 1.);
    nahe(a.tension_kn, 0.);
    nahe(a.peak_lift_mm, 1.);
    nahe(a.max_pressure_kpa, 10.);
    nahe(a.min_pressure_kpa, 0.);
    nahe(a.max_node_residual_kn, 0.);
    let e = Ebene {
        name: "Teil".into(),
        punkt: [0.5, 0.5, 0.],
        normale: [1., 0., 0.],
        kasten: None,
        einschliessen: true,
    };
    let d = abgrenzen(&m, f, e.raum().unwrap(), &[true, false, false, true]);
    let links = f.lager[0][2] + f.lager[3][2];
    nahe(d[&0][2] + links, 3.75);
    nahe(d[&0][4] + 0.5 * links, 25. / 24.);
    // Rechteck ohne FE-Knoten. Die Druckverteilung 10(1-x) auf
    // [0,25;0,75] × [0,25;0,75] hat Fz=1,25 und My=5/96.
    let mut mitte = e.clone();
    mitte.kasten = Some(crate::bauwerkslauf::schnitte::raum::Kasten {
        halb_m: [0.25, 0.25, 0.1],
        quer: [0., 1., 0.],
        grundlage: "Gegenrechnung am geschnittenen Ausschnitt".into(),
    });
    let d = abgrenzen(&m, f, mitte.raum().unwrap(), &[false; 4]);
    nahe(d[&0][2], 1.25);
    nahe(d[&0][3], 0.);
    nahe(d[&0][4], 5. / 96.);
    // Keine Lösung mit Zug auf einem abhebenden Fundament ohne Zuganker.
    for v in &mut m.lasten {
        v.2 = -v.2;
    }
    assert!(rechnen(&m, false).is_err());
}

#[test]
fn gedrehtes_teilauflager_und_uebergabe() {
    let (mut s, mut m) = platte(Wirkung::ZugUndDruck);
    let p = &mut s.auflagerflaechen[0];
    p.winkel_grad = 37.;
    p.laenge_m = 0.8;
    p.breite_m = 0.4;
    einsetzen(&s, &mut m).unwrap();
    // F und Moment für die vorgegebene Ebene u=0.2+x−2y (in mm)
    // aus dem gedrehten Flächenträgheitstensor des vollständigen Rechtecks.
    let p = &s.auflagerflaechen[0];
    let [x, y] = p.achsen();
    let a = p.laenge_m * p.breite_m;
    let moment = |i: usize| {
        a * (p.laenge_m.powi(2) * x[i] * (x[0] - 2. * x[1])
            + p.breite_m.powi(2) * y[i] * (y[0] - 2. * y[1]))
            / 12.
    };
    let mut r = [0.; 3];
    for z in &m.polster[0].zellen {
        let w = z.knoten.map(|i| {
            let [x, y, _] = m.punkte[i];
            0.001 * (0.2 + x - 2. * y)
        });
        for (&i, row) in z.knoten.iter().zip(z.k) {
            let t = dot(w, row);
            r[0] += t;
            r[1] += t * (m.punkte[i][0] - 1.);
            r[2] += t * (m.punkte[i][1] - 0.5);
        }
    }
    nahe(r[0], 2. * a);
    nahe(r[1], 10. * moment(0));
    nahe(r[2], 10. * moment(1));
    assert!(einzelwert(&m, 2).is_err());
    assert!(zusammen(&m, &BTreeMap::from([(0, m.punkte[0])])).is_err());
    zusammen(&m, &m.punkte.iter().copied().enumerate().collect()).unwrap();
    let mut doppelt = s.clone();
    doppelt.auflagerflaechen.push(Auflager {
        name: "F2".into(),
        ..p.clone()
    });
    assert!(einsetzen(&doppelt, &mut m.clone()).is_err());
    let mut ohne = m.clone();
    ohne.schalen.pop();
    assert!(einsetzen(&s, &mut ohne).is_err());
    m.fix.get_mut(&1).unwrap()[2] = true;
    assert!(einsetzen(&s, &mut m).is_err());
    assert!(bericht(
        &s,
        &m,
        &Lauf {
            faelle: vec![],
            anzahl: 0
        },
        &AtomicBool::new(false)
    )
    .is_err());
}
