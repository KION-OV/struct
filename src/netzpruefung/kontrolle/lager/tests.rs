use super::*;
use crate::{
    bilanz::Rolle,
    linienlager::Linie,
    system::{Körper, Lager},
};

#[test]
fn gemeinsame_ecke_ist_eindeutig_und_parallele_federn_teilen_nach_steifigkeit() {
    let p = vec![[0., 0., 0.], [2., 0., 0.], [2., 2., 0.], [0., 2., 0.]];
    let linie = |j, k| Linie {
        name: format!("Rand {j}"),
        id: "B".into(),
        a: p[0],
        b: p[j],
        fix: [true, false, false],
        feder: [0., k, 0.],
        drehung: Default::default(),
        beleg: "Rechenprobe · Ecke".into(),
    };
    let mut s = System {
        teile: vec![Körper {
            id: "B".into(),
            kontur: p.clone(),
            flaeche: true,
            rolle: Rolle::Tragend,
            ..Default::default()
        }],
        linienlager: vec![linie(1, 8.), linie(3, 24.)],
        lager: vec![Lager {
            ort: p[0],
            fix: [false, false, true, false, false, false],
            ..Default::default()
        }],
        ..Default::default()
    };
    let mut m = Netz::default();
    for q in &p {
        m.knoten(*q);
    }
    m.schalen = vec![
        (vec![0, 1, 2], 0.2, "B".into()),
        (vec![0, 2, 3], 0.2, "B".into()),
    ];
    m.lager.insert(0);
    m.fix.insert(0, s.lager[0].fix);
    crate::linienlager::einsetzen(&s, &mut m).unwrap();
    let g = gruppen(&s, &m, &m).unwrap();
    assert_eq!(g.len(), 4);
    let gewicht = |typ: &str, l: &[usize]| {
        let e = g
            .iter()
            .find(|q| q.kind == typ && q.line_indices == l)
            .unwrap();
        e.reference.iter().find(|w| w.node == 0).unwrap().weight
    };
    assert_eq!(gewicht("point", &[]), [0., 0., 1., 0., 0., 0.]);
    assert_eq!(gewicht("connected", &[0, 1]), [1., 0., 0., 0., 0., 0.]);
    let gruppe = g.iter().find(|q| q.kind == "connected").unwrap();
    assert_eq!(gruppe.reference.len(), 3);
    assert_eq!(gruppe.origin_m, [1., 1., 0.]);
    assert_eq!(gewicht("line", &[0]), [0., 0.25, 0., 0., 0., 0.]);
    assert_eq!(gewicht("line", &[1]), [0., 0.75, 0., 0., 0., 0.]);
    s.lager[0].fix[0] = true;
    assert!(zuordnen(&s, &m).is_err());
    s.lager[0].fix[0] = false;
    s.linienlager[0].feder[1] = 7.;
    assert!(zuordnen(&s, &m).is_err());
}
#[test]
fn vier_kanten_ohne_einzelnen_randknoten_bleiben_ein_lagerzug() {
    let p = vec![[0., 0., 0.], [2., 0., 0.], [2., 2., 0.], [0., 2., 0.]];
    let s = System {
        teile: vec![Körper {
            id: "B".into(),
            kontur: p.clone(),
            flaeche: true,
            rolle: Rolle::Tragend,
            ..Default::default()
        }],
        linienlager: (0..4)
            .map(|j| Linie {
                name: format!("Rand {j}"),
                id: "B".into(),
                a: p[j],
                b: p[(j + 1) % 4],
                fix: [false, false, true],
                feder: [0.; 3],
                drehung: Default::default(),
                beleg: "Rechenprobe".into(),
            })
            .collect(),
        ..Default::default()
    };
    let netz = |geteilt: bool| {
        let mut m = Netz::default();
        for &q in &p {
            m.knoten(q);
        }
        let mut rand = vec![];
        for i in 0..4 {
            rand.push(i);
            if geteilt {
                rand.push(m.knoten(plus(p[i], p[(i + 1) % 4]).map(|x| x * 0.5)));
            }
        }
        let innen = m.knoten([1., 1., 0.]);
        m.schalen = rand
            .iter()
            .zip(rand.iter().cycle().skip(1))
            .map(|(&i, &j)| (vec![i, j, innen], 0.2, "B".into()))
            .collect();
        crate::linienlager::einsetzen(&s, &mut m).unwrap();
        m
    };
    let g = gruppen(&s, &netz(false), &netz(true)).unwrap();
    assert_eq!(g.len(), 1);
    assert_eq!(g[0].line_indices, [0, 1, 2, 3]);
    assert_eq!((g[0].reference.len(), g[0].refined.len()), (4, 8));
    assert!(g[0]
        .reference
        .iter()
        .chain(&g[0].refined)
        .all(|p| p.weight == [0., 0., 1., 0., 0., 0.]));
}
#[test]
fn hebelarm_in_drei_achsen_samt_direktem_moment() {
    let w = [2., 4., 5., 1., -3., 6.];
    let a = [10., 5., -1.];
    let b = [6., 1., 2.];
    // r × F = (32, −26, 8)
    let u = umsetzen(w, a, b);
    assert_eq!(u, [2., 4., 5., 33., -29., 14.]);
    assert_eq!(umsetzen(u, b, a), w);
    assert_eq!(umsetzen(umsetzen(w, a, [0.; 3]), [0.; 3], b), u);
}
