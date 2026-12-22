use super::*;
use crate::{
    anschluss::{Anschluss, Stelle},
    bilanz::Rolle,
    plan::Plan,
    system::{Kombination, Körper, Lager, Last},
};
#[test]
fn gleichzeitige_beitraege_mit_hebelarm_und_ungueltiger_drehfessel() {
    let p = Plan::neu();
    let mut s = System::quelle(&p);
    for (id, a, b) in [
        ("W", [0., 0., -3.], [0.; 3]),
        ("T", [0., 0.4, 0.], [3., 0.4, 0.]),
    ] {
        s.teile.push(Körper {
            id: id.into(),
            punkte: Some([a, b]),
            rolle: Rolle::Tragend,
            versatz: Some([0.; 3]),
            gelenke: Some([false; 2]),
            b: 0.2,
            h: 0.3,
            material: "Rechenprobe".into(),
            e_gpa: 28.,
            nu: Some(0.23),
            ..Default::default()
        });
    }
    s.lager.push(Lager {
        ort: [0., 0., -3.],
        fix: [true; 6],
        ..Default::default()
    });
    s.arme.push(Anschluss {
        id: "T".into(),
        stelle: Stelle::Anfang,
        ziel: "W".into(),
        bezug: Stelle::Ende,
    });
    s.lasten.push(Last {
        id: "T".into(),
        fall: "P".into(),
        punkt: Some([3., 0.4, 0.]),
        v: [0., 0., -10.],
        ..Default::default()
    });
    s.lasten.push(Last {
        id: "T".into(),
        fall: "G".into(),
        v: [0., 0., -2.],
        ..Default::default()
    });
    s.kombinationen.push(Kombination {
        name: "K".into(),
        faktoren: BTreeMap::from([("P".into(), 1.5), ("G".into(), 1.)]),
    });
    let mut m = s.netz(&p).unwrap();
    let l = crate::fem::rechnen(&m, false).unwrap();
    let mut b = Bericht::neu(&s, "synthetisch", &m, &l, &AtomicBool::new(false)).unwrap();
    assert!(b.balance_available, "{:?}", b.limitations);
    assert_eq!(b.unbalanced, 0);
    let g = &mut b.topology;
    assert_eq!(g.components.len(), 1);
    assert_eq!(g.components[0].restraint_rank, 6);
    let r = g.routes["T"][2].as_ref().unwrap();
    assert!((r.length_m - 6.4).abs() < 1e-9);
    assert_eq!(g.weg(r.start, 2).last(), Some(&r.end));
    let a = g
        .joints
        .iter()
        .find(|q| q.nodes.contains(&m.arme[0].bezug))
        .unwrap();
    let z = a.cases.iter().find(|q| q.case == "K").unwrap();
    let f = z.from_members[0];
    assert!(
        (f[2] - 21.).abs() < 1e-7 && (f[3] - 8.4).abs() < 1e-7 && (f[4] + 54.).abs() < 1e-7,
        "{f:?}"
    );
    let i = *m.lager.iter().next().unwrap();
    m.fix.insert(i, [true, true, true, false, false, false]);
    assert_eq!(Graph::neu(&m, &s).components[0].restraint_rank, 3);
}
