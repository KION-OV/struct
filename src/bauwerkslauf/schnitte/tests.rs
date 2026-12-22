use super::*;

// Einfach gelagerte Mindlin-Platte. Ein einzelner Sinusmodus liefert eine
// geschlossene Lösung für Durchbiegung, Moment und transversale Kraft.
// Die Lastintegration geschieht unabhängig vom Programm zur Raumbelegung.
fn platte(n: usize) -> (Netz, usize) {
    let mut m = Netz::default();
    let pi = std::f64::consts::PI;
    let (a, t) = (6., 0.4);
    let kraft = |p: Punkt| 10. * (pi * p[0] / a).sin() * (pi * p[1] / a).sin();
    m.material.insert("P".into(), [30e6, 0.2]);
    m.rahmen
        .insert("P".into(), [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]]);
    m.faelle = vec!["Sinus".into()];
    m.basisanzahl = 1;
    let j = |x: usize, y: usize| y * (n + 1) + x;
    let h = a / n as f64;
    for y in 0..=n {
        for x in 0..=n {
            let i = m.knoten([h * x as f64, h * y as f64, 0.]);
            assert_eq!(i, j(x, y));
            let (rx, ry) = (x == 0 || x == n, y == 0 || y == n);
            if rx || ry {
                m.lager.insert(i);
            }
            m.fix
                .insert(i, [rx || ry, rx || ry, rx || ry, rx, ry, false]);
        }
    }
    let mut last = vec![0.; m.punkte.len()];
    let gauss = [
        (0.069431844202974, 0.173927422568727),
        (0.330009478207572, 0.326072577431273),
        (0.669990521792428, 0.326072577431273),
        (0.930568155797026, 0.173927422568727),
    ];
    for y in 0..n {
        for x in 0..n {
            let [a, b, c, d] = [j(x, y), j(x + 1, y), j(x + 1, y + 1), j(x, y + 1)];
            for k in if (x + y) % 2 == 0 {
                [[a, b, c], [a, c, d]]
            } else {
                [[a, b, d], [b, c, d]]
            } {
                for (u, p) in gauss {
                    for (v, q) in gauss {
                        let w = [1. - u, u * (1. - v), u * v];
                        let z =
                            std::array::from_fn(|r| (0..3).map(|i| m.punkte[k[i]][r] * w[i]).sum());
                        for i in 0..3 {
                            last[k[i]] += kraft(z) * p * q * w[i] * u * h * h;
                        }
                    }
                }
                m.schalen.push((k.into(), t, "P".into()));
            }
        }
    }
    m.lasten = last
        .into_iter()
        .enumerate()
        .map(|(i, v)| (i, 2, v, 0))
        .collect();
    (m, j(n / 2, n / 2))
}
#[test]
fn sinusplatte_feldweg_schub_und_freischnitt() {
    let k = std::f64::consts::PI / 6.;
    let d = 30e6 * 0.4_f64.powi(3) / (12. * (1. - 0.2 * 0.2));
    let schub = 30e6 * 0.4 * 5. / (12. * 1.2);
    let c = 10. / (4. * d * k.powi(4));
    let w = 1000. * (c + 10. / (2. * k * k * schub));
    let q = 10. * (k * 1.5).cos() / k.powi(2);
    let moment = 2. * d * c * k * 1.2 * (k * 1.5).sin();
    let stop = AtomicBool::new(false);
    let mut vor = [f64::INFINITY; 3];
    for n in [8, 20] {
        let (m, i) = platte(n);
        let l = crate::fem::rechnen(&m, false).unwrap();
        let f = &l.faelle[0];
        let u = f.u[i][2];
        let spl = Linie {
            name: "Feld".into(),
            id: "P".into(),
            a: [0., 1.5, 0.],
            b: [6., 1.5, 0.],
            positive_seite: true,
            band: [0.5, 0.5],
            anschluss: false,
            stationen_m: vec![],
            netzkante: false,
        };
        let s = System::default();
        let a = spl.rechnen(&s, &m, &l, &stop).unwrap();
        let b = &a.cases[0];
        let fehler = [
            (u / w - 1.).abs(),
            (b.global[2] / q - 1.).abs(),
            (b.global[3] / (-moment) - 1.).abs(),
        ];
        println!(
            "Sinusplatte n={n}, w={u:.6} / {w:.6} mm · Q={:.5} / {q:.5} kN · Mx={:.5} / {:.5} kNm",
            b.global[2], b.global[3], -moment
        );
        assert!(
            fehler.iter().zip(vor).all(|(&x, y)| x < y + 1e-8),
            "{fehler:?} {vor:?}"
        );
        vor = fehler;
        assert!((a.strip_area_m2 - 6.).abs() < 1e-8);
        let plane = Ebene {
            name: "Schnitt".into(),
            punkt: [3., 1.5, 0.],
            normale: [0., 1., 0.],
            kasten: None,
            einschliessen: false,
        };
        let cut = plane.rechnen(&s, &m, &l, None, &stop).unwrap();
        let z = &cut.cases[0];
        assert!(
            z.residual.iter().all(|v| v.abs() < 2e-7),
            "{:?}",
            z.residual
        );
        let roll = Verlauf::neu(&m, f, 3).unwrap();
        let points = std::array::from_fn(|j| m.punkte[m.schalen[3].0[j]]);
        let forces = roll.knoten(points);
        for j in 0..3 {
            assert!((forces[j][2] - f.schalen[3][j]).abs() < 1e-8)
        }
    }
    // Regression dieses bekannten Lastbilds, keine zulässige allgemeine Netzabweichung.
    assert!(vor[0] < 0.01 && vor[1] < 0.05 && vor[2] < 0.05, "{vor:?}");
}

#[test]
fn oeffnung_teilt_messlinie_und_band() {
    let (mut m, _) = platte(6);
    m.schalen.retain(|(q, ..)| {
        let x = q.iter().map(|&i| m.punkte[i][0]).sum::<f64>() / 3.;
        let y = q.iter().map(|&i| m.punkte[i][1]).sum::<f64>() / 3.;
        !(x > 2. && x < 4. && y > 2. && y < 4.)
    });
    let mut s = Linie {
        name: "Brüstung".into(),
        id: "P".into(),
        a: [0., 3., 0.],
        b: [6., 3., 0.],
        positive_seite: true,
        band: [1., 1.],
        anschluss: false,
        stationen_m: vec![],
        netzkante: false,
    };
    let p = s.geometrie(&m).unwrap();
    assert_eq!(p.bereiche.len(), 2);
    assert!((p.streifen.iter().map(|v| v.1).sum::<f64>() - 8.).abs() < 1e-9);
    s.anschluss = true;
    assert!(s.geometrie(&m).is_err());
    s.a[1] = 0.;
    s.b[1] = 0.;
    assert!(s.geometrie(&m).is_ok());
    s.a[2] = 0.5;
    assert!(s.geometrie(&m).is_err())
}

#[test]
fn sinusplatte_innenrotation_und_schubkontrolle() {
    let k = std::f64::consts::PI / 6.;
    let d = 30e6 * 0.4_f64.powi(3) / (12. * (1. - 0.2 * 0.2));
    let c = 10. / (4. * d * k.powi(4));
    let w = 1000. * (c + 10. / (2. * k * k * (30e6 * 0.4 * 5. / (12. * 1.2))));
    let q = 10. * (k * 1.5).cos() / k.powi(2);
    let mom = 2. * d * c * k * 1.2 * (k * 1.5).sin();
    let mut s = System::default();
    s.innenrotation = true;
    s.teile.push(crate::system::Körper {
        id: "P".into(),
        flaeche: true,
        rolle: crate::bilanz::Rolle::Tragend,
        b: 0.4,
        ..Default::default()
    });
    s.schnitte = Some(Plan {
        linien: vec![Linie {
            name: "Sinus".into(),
            id: "P".into(),
            a: [0., 1.5, 0.],
            b: [6., 1.5, 0.],
            positive_seite: true,
            band: [0.5, 0.5],
            anschluss: false,
            netzkante: false,
            stationen_m: vec![0.75, 1.5, 3., 4.5, 5.25],
        }],
        ..Default::default()
    });
    let stop = AtomicBool::new(false);
    let mut vor = [f64::INFINITY; 3];
    for n in [8, 24] {
        let (mut m, i) = platte(n);
        m.innenrotation = true;
        let l = crate::fem::rechnen(&m, false).unwrap();
        let b = Bericht::neu(&s, "synthetisch", &m, &l, &stop).unwrap();
        let f = &b.shear_recovery.as_ref().unwrap().cases[0].members["P"];
        assert!(
            f.max_trace_residual_kn < 1e-8
                && f.max_fem_residual_kn < 1e-8
                && f.max_cell_residual_kn < 1e-8
                && f.force_residual_kn.abs() < 1e-8
        );
        // Diese Last ist in der Probe bewusst nur über Knoten bekannt.
        assert!(f.projected_nodes > 0);
        let a = &b.lines[0].cases[0];
        let z = a.shear_check.as_ref().unwrap();
        // Gegenrechnung aller acht Komponenten mit drei inneren
        // Gaußpunkten statt Schwerpunkt oder Kantenmitten. Aufteilung
        // des Bandes 1 ≤ y ≤ 2 über die jeweils andere Diagonale.
        let mut soll = [0.; 8];
        let band = [[0., 1.], [6., 1.], [6., 2.], [0., 2.]];
        for (j, (k, _, _)) in m.schalen.iter().enumerate() {
            let feld = Verlauf::neu(&m, &l.faelle[0], j).unwrap();
            let e = [k[0], k[1], k[2]].map(|r| [m.punkte[r][0], m.punkte[r][1]]);
            for h in [[band[0], band[1], band[3]], [band[1], band[2], band[3]]] {
                crate::lastmanager::feld::schneide(e, h, |p, f| {
                    for j in 0..3 {
                        let [x, y] = std::array::from_fn(|r| {
                            (4. * p[j][r] + p[(j + 1) % 3][r] + p[(j + 2) % 3][r]) / 6.
                        });
                        for (a, v) in soll.iter_mut().zip(feld.bei([x, y, 0.])) {
                            *a += v * f / 18.;
                        }
                    }
                });
            }
        }
        for (x, y) in a.strips_mean.unwrap().into_iter().zip(soll) {
            assert!((x - y).abs() < 1e-8, "{n} · {x} ≠ {y}");
        }
        if n == 24 {
            assert_eq!(b.lines[0].strip.len(), 2 * 24 * 4);
        }
        let t = z.transfer.as_ref().unwrap();
        assert!(t.projected_abs_kn > 0.);
        assert!((t.side_kn - t.trace_kn - t.branch_kn - t.projected_kn).abs() < 1e-8);
        assert!(t.max_residual_kn < 1e-8);
        assert!(t.interpolation_sum_kn.abs() < 1e-8);
        assert!(t.interpolation_first_moment_knm.abs() < 1e-8);
        let u = l.faelle[0].u[i][2];
        assert_eq!(z.windows.len(), 6);
        assert!(z.closure.iter().all(|v| v.abs() < 1e-7));
        assert!(
            (z.windows
                .iter()
                .map(|u| u.strip.as_ref().unwrap().area_m2)
                .sum::<f64>()
                - 6.)
                .abs()
                < 1e-8
        );
        let fehler = [
            (u / w - 1.).abs(),
            (a.global[3] / mom + 1.).abs(),
            (z.recovered_shear_kn / q - 1.).abs(),
        ];
        println!("Sinusplatte + n={n} · w={u:.8}/{w:.8} mm · M={:.6}/{:.6} kNm · Q={:.6} · Q*={:.6}/{q:.6} kN · Fehler {fehler:?}",a.global[3],-mom,a.global[2],z.recovered_shear_kn);
        assert!(
            fehler.iter().zip(vor).all(|(&x, y)| x < y + 1e-9),
            "{fehler:?} / {vor:?}"
        );
        vor = fehler;
    }
    assert!(vor[0] < 0.01 && vor[1] < 0.025 && vor[2] < 0.02, "{vor:?}");
}

#[test]
fn kragplatte_mit_unstetigkeit_auf_dem_schnitt() {
    use crate::{
        bilanz::Rolle,
        plan::Plan as Quelle,
        system::{Körper, Lager, Last},
    };
    let p = Quelle::neu();
    let mut s = System::quelle(&p);
    s.teilung = 1;
    s.zielweite = Some(0.61);
    let id = "K";
    s.teile.push(Körper {
        id: id.into(),
        material: "Test".into(),
        e_gpa: 30.,
        nu: Some(0.2),
        rolle: Rolle::Tragend,
        gelenke: Some([false; 2]),
        b: 0.30,
        h: 0.3,
        flaeche: true,
        versatz: Some([0.; 3]),
        kontur: vec![[0., 0., 0.], [2., 0., 0.], [2., 5., 0.], [0., 5., 0.]],
        ..Default::default()
    });
    for x in [0., 1., 2.] {
        s.lager.push(Lager {
            ort: [x, 0., 0.],
            fix: [true, true, true, true, true, false],
            ..Default::default()
        });
    }
    let a = [0., 1.75, 0.];
    let b = [2., 1.75, 0.];
    let last = |fall: &str, q: f64| Last {
        id: id.into(),
        fall: fall.into(),
        v: [0., 0., -q],
        ..Default::default()
    };
    s.lasten = vec![
        last("G", 6.),
        Last {
            linie: Some(crate::streckenlast::Linie { a, b, faktor_b: 2. }),
            ..last("Q", 2.)
        },
        Last {
            punkt: Some([0.25, 1.75, 0.]),
            ..last("Q", 3.)
        },
    ];
    s.norm = Some(crate::lastmanager::tests::pruefwerte(&["Q"]));
    let oben = Linie {
        name: "rechts".into(),
        id: id.into(),
        a,
        b,
        positive_seite: true,
        band: [0.; 2],
        anschluss: false,
        stationen_m: vec![],
        netzkante: true,
    };
    let unten = Linie {
        name: "links".into(),
        positive_seite: false,
        netzkante: false,
        ..oben.clone()
    };
    let teil = Linie {
        name: "Teilstrecke".into(),
        b: [1., 1.75, 0.],
        netzkante: false,
        ..oben.clone()
    };
    let frei = Linie {
        name: "Frei".into(),
        a: [0., 2.34, 0.],
        b: [2., 2.34, 0.],
        netzkante: false,
        ..oben.clone()
    };
    s.schnitte = Some(Plan {
        linien: vec![oben, unten, teil, frei],
        ebenen: vec![Ebene {
            name: "Bilanz".into(),
            punkt: [1., 1.75, 0.],
            normale: [0., 1., 0.],
            kasten: None,
            einschliessen: true,
        }],
        ..Default::default()
    });
    let m = s.netz(&p).unwrap();
    let l = crate::fem::rechnen(&m, false).unwrap();
    let r = Bericht::neu(&s, "synthetisch", &m, &l, &AtomicBool::new(false)).unwrap();
    assert!(
        r.lines[0].section_reference.follows_edges && r.lines[1].section_reference.follows_edges
    );
    assert!(!r.lines[3].section_reference.follows_edges);
    assert!(r.lines[2].cases.iter().all(|v| v.section_force.is_none()));
    for (i, c) in m.faelle.iter().enumerate() {
        let f = lastgrenze::Faktoren::neu(&s, &m, i);
        let (g, q) = (f.wert("G"), f.wert("Q"));
        let naht = r.lines[0].cases[i].joint_balance.as_ref().unwrap();
        let kraft = naht.geometric.as_ref().unwrap();
        for (a, b) in [
            (&naht.max_node_residual, [0.; 6]),
            (
                &kraft.remaining_load,
                [0., 0., -9. * q, (2. / 3. - 2.25) * q, 0., 0.],
            ),
            (&kraft.negative_minus_positive, kraft.remaining_load),
        ] {
            for j in 0..6 {
                assert!((a[j] - b[j]).abs() < 1e-6, "{c} · {a:?} / {b:?}");
            }
        }
        assert!(r.lines[3].cases[i].joint_balance.is_none());
        assert!(r.lines[2].cases[i].joint_balance.is_none());
        for j in [0, 1, 3] {
            let a = r.lines[j].cases[i].section_force.as_ref().unwrap();
            let l = if j == 3 { 5. - 2.34 } else { 5. - 1.75 };
            let add = if j == 1 { q } else { 0. };
            // 6 kN/m² auf 2 m Breite. Nur unterhalb des Sprungs tragen
            // zusätzlich 6 kN bei x = 10/9 und 3 kN bei x = 1/4 bei.
            let soll = [
                0.,
                0.,
                -12. * g * l - 9. * add,
                -6. * g * l * l,
                (2. / 3. - 2.25) * add,
                0.,
            ];
            assert!(a.load_correction.is_some());
            for k in 0..6 {
                assert!(
                    (a.global[k] - soll[k]).abs() < 1e-6,
                    "{c} · {j} · {:?} / {soll:?}",
                    a.global
                );
                if j == 0 {
                    assert!(
                        (a.global[k] - r.cuts[0].cases[i].geometric.as_ref().unwrap().internal[k])
                            .abs()
                            < 1e-8
                    );
                }
            }
        }
    }
    // Eine linear veränderliche, durchgehende Streckenlast hat einen
    // exakt darstellbaren Sprung. Die Einzellast für diese Probe entfernen.
    s.lasten.pop();
    s.innenrotation = true;
    // Ein geschlossener Streifen von y=0,91 bis 1,75 m. Seine obere
    // Schnittkante verläuft genau auf der Linienlast. Die Feldspur
    // kommt beide Male von innen. Nur die Lastzuordnung wechselt.
    for einschliessen in [false, true] {
        s.schnitte.as_mut().unwrap().ebenen.push(Ebene {
            name: format!("Prüfbereich · Rand innen {einschliessen}"),
            punkt: [1., 1.33, 0.],
            normale: [1., 0., 0.],
            einschliessen,
            kasten: Some(raum::Kasten {
                halb_m: [1.1, 0.42, 0.2],
                quer: [0., 1., 0.],
                grundlage: "Unabhängiger Sprung auf der Grenze".into(),
            }),
        });
    }
    for z in &mut s.schnitte.as_mut().unwrap().linien[..2] {
        z.stationen_m = vec![0.3, 1.1, 1.88];
        z.band = [0.35, 0.2];
    }
    let m = s.netz(&p).unwrap();
    let l = crate::fem::rechnen(&m, false).unwrap();
    let r = Bericht::neu(&s, "Streifen", &m, &l, &AtomicBool::new(false)).unwrap();
    let raum = &r.cuts[2];
    let grenze = raum.plane.raum().unwrap();
    let mut zweite = s.clone();
    zweite
        .verdichtung
        .push(crate::netzpruefung::lokal::Bereich::fuer_raum(
            &raum.plane.name,
            false,
        ));
    let fein = zweite.netz(&p).unwrap();
    for (netz, faktor) in [(&m, 1.), (&fein, 0.5)] {
        let innen: Vec<_> = netz
            .schalen
            .iter()
            .enumerate()
            .filter(|(_, (t, ..))| grenze.teilt(std::array::from_fn(|j| netz.punkte[t[j]])))
            .map(|(i, _)| i)
            .collect();
        let mut u = raum::Umfang::neu(grenze, netz, &innen, &AtomicBool::new(false)).unwrap();
        u.aufloesung(raum.boundary.as_ref().unwrap(), &m, netz)
            .unwrap();
        assert_eq!(u.mesh_resolution.len(), 2);
        for z in u.mesh_resolution {
            assert!((z.length_m - 2.).abs() < 1e-7);
            assert_eq!(z.fully_finer, faktor < 1.);
            let paar = z.critical.unwrap();
            assert!((paar.largest_ratio - faktor).abs() < 1e-6);
            crate::raum::kantenprobe(
                &p,
                &s,
                &m,
                &l,
                raum::Kantenblick {
                    raum: raum.plane.name.clone(),
                    fall: m.faelle[0].clone(),
                    id: id.into(),
                    ort: [paar.from_m, paar.to_m],
                    art: raum::Markierung::Teilung {
                        seite: z.side,
                        paar,
                    },
                },
            );
        }
    }
    let z = &raum.cases[0].boundary_field.as_ref().unwrap().members[id];
    let e = &z.shear_balance.as_ref().unwrap().largest_edges[0];
    crate::raum::kantenprobe(
        &p,
        &s,
        &m,
        &l,
        raum::Kantenblick {
            raum: raum.plane.name.clone(),
            fall: m.faelle[0].clone(),
            id: id.into(),
            // Die Nummern eines Kontrollnetzes sind für das Grundnetz fremd.
            ort: [e.a_m, e.b_m],
            art: raum::Markierung::Sprung {
                netz: "Kontrollnetz",
                knoten: [m.punkte.len() + 8, m.punkte.len() + 19],
                q: e.raw_kn,
                q_stern: e.recovered_kn,
            },
        },
    );
    for (i, c) in m.faelle.iter().enumerate() {
        let f = lastgrenze::Faktoren::neu(&s, &m, i);
        let (g, q) = (f.wert("G"), f.wert("Q"));
        let b = &r.shear_recovery.as_ref().unwrap().cases[i].members[id];
        assert_eq!(b.edge_load_indices, vec![1]);
        assert!((b.edge_load_kn + 6. * q).abs() < 1e-7);
        assert!((b.face_load_kn + 60. * g).abs() < 1e-7);
        for (j, rand) in [(1, 0.), (2, 6. * q)] {
            let z = &r.cuts[j].cases[i].boundary_field.as_ref().unwrap().members[id];
            let w = z.shear_balance.as_ref().unwrap();
            let flaeche = 12. * 0.84 * g;
            assert!(
                (z.balance_shear_kn - flaeche - rand).abs() < 1e-6,
                "{c} · Bilanz {} / {}",
                z.balance_shear_kn,
                flaeche + rand
            );
            assert!(
                (z.recovered_shear_kn.unwrap() - flaeche).abs() < 1e-6,
                "{c} · Q* {:?} / {flaeche}",
                z.recovered_shear_kn
            );
            assert!((w.difference_kn.unwrap() + rand).abs() < 1e-6);
            assert!((w.edge_kn.unwrap() + rand).abs() < 1e-6);
            assert!((w.distributed_kn.unwrap() + w.load_correction_kn).abs() < 1e-6);
            assert!(w.residual_kn.unwrap().abs() < 1e-6 && w.raw_residual_kn.abs() < 1e-6);
            let k = w
                .largest_edges
                .iter()
                .filter_map(|x| x.recovered_kn)
                .sum::<f64>();
            assert!((k + w.remaining_kn.unwrap() + rand).abs() < 1e-6);
        }
        let [a, b] = [0, 1].map(|j| r.lines[j].cases[i].shear_check.as_ref().unwrap());
        for (z, v) in [(a, -39. * g), (b, -39. * g - 6. * q)] {
            assert!(
                (z.recovered_shear_kn - v).abs() < 1e-6,
                "{c} · Q* {}/{v}",
                z.recovered_shear_kn
            );
            assert!(
                (z.joint_shear_kn.unwrap() - v).abs() < 1e-6,
                "{c} · Anschluss {:?}/{v}",
                z.joint_shear_kn
            );
            assert_eq!(z.weighted_joint.len(), 5);
            let t = z.transfer.as_ref().unwrap();
            assert!((t.trace_kn - v).abs() < 1e-6 && (t.side_kn - v).abs() < 1e-6);
            assert!(t.branch_abs_kn < 1e-6 && t.projected_abs_kn < 1e-6);
            assert!(
                t.interpolation_sum_kn.abs() < 1e-6
                    && t.interpolation_first_moment_knm.abs() < 1e-6
            );
            for w in &z.weighted_joint {
                let h = &w.transfer;
                let x = w.recovered_weighted_kn + h.interpolation_kn + h.branch_kn + h.projected_kn;
                assert!((x - w.corrected_side_shear_kn.unwrap()).abs() < 1e-6);
            }
            assert!(z
                .weighted_joint
                .iter()
                .all(|p| p.residual.iter().all(|x| x.abs() < 1e-6)));
        }
        for (u, v) in a.windows.iter().zip(&b.windows) {
            // Streckenlast −(2+x) kN/m
            let [x, y] = [u.from_m, u.to_m];
            assert!(
                (v.recovered_shear_kn - u.recovered_shear_kn + q * (y - x) * (2. + 0.5 * (y + x)))
                    .abs()
                    < 1e-6
            );
        }
    }
}

/// Schräg im Raum liegende Kragplatte. In Bauteilkoordinaten ist der
/// Kontrollbereich 0 ≤ x ≤ 2, 2,31 ≤ y ≤ 5. Alle sechs Resultierenden
/// folgen allein aus Lastfläche, Trapez und ihren Hebelarmen.
#[test]
fn sechs_komponenten_am_freien_auskragenden_teil() {
    use crate::{
        bilanz::Rolle,
        plan::Plan as Quelle,
        system::{Körper, Lager, Last},
    };
    let p = Quelle::neu();
    let mut s = System::quelle(&p);
    let ex = [0.6, 0.8, 0.];
    let ey = [-0.64, 0.48, 0.6];
    let ez = kreuz(ex, ey);
    let d = |x, y, z| plus(plus(mal(ex, x), mal(ey, y)), mal(ez, z));
    let pos = |x, y| plus([54.31, 7.23, 1.], d(x, y, 0.));
    s.teilung = 1;
    s.zielweite = Some(0.52);
    s.schubkontrolle = true;
    s.teile.push(Körper {
        id: "K".into(),
        material: "Synthetisch".into(),
        e_gpa: 30.,
        nu: Some(0.2),
        rolle: Rolle::Tragend,
        gelenke: Some([false; 2]),
        b: 0.3,
        h: 0.3,
        flaeche: true,
        versatz: Some([0.; 3]),
        kontur: vec![pos(0., 0.), pos(2., 0.), pos(2., 5.), pos(0., 5.)],
        ..Default::default()
    });
    for x in [0., 1., 2.] {
        s.lager.push(Lager {
            ort: pos(x, 0.),
            fix: [true; 6],
            ..Default::default()
        });
    }
    let g = d(1., -4., -3.);
    let q = d(-2., -3., -6.);
    s.lasten = vec![
        Last {
            id: "K".into(),
            fall: "G".into(),
            v: g,
            ..Default::default()
        },
        Last {
            id: "K".into(),
            fall: "Q".into(),
            v: q,
            linie: Some(crate::streckenlast::Linie {
                a: pos(0., 5.),
                b: pos(2., 5.),
                faktor_b: 2.,
            }),
            ..Default::default()
        },
    ];
    s.norm = Some(crate::lastmanager::tests::pruefwerte(&["Q"]));
    let bezug = plus(pos(0.76, 3.8), mal(ez, 0.13));
    s.schnitte = Some(Plan {
        ebenen: vec![Ebene {
            name: "3D am Kragarm".into(),
            punkt: bezug,
            normale: ex,
            einschliessen: true,
            kasten: Some(raum::Kasten {
                halb_m: [1.4, 1.49, 0.2],
                quer: ey,
                grundlage: "Synthetische Schnittprobe".into(),
            }),
        }],
        ..Default::default()
    });
    for innen in [false, true] {
        s.innenrotation = innen;
        let m = s.netz(&p).unwrap();
        let l = crate::fem::rechnen(&m, false).unwrap();
        let b = Bericht::neu(&s, "Analytisch", &m, &l, &AtomicBool::new(false)).unwrap();
        for (i, c) in b.cuts[0].cases.iter().enumerate() {
            let f = lastgrenze::Faktoren::neu(&s, &m, i);
            let u = mal(g, -2. * (5. - 2.31) * f.wert("G"));
            let v = mal(q, -3. * f.wert("Q"));
            let k = plus(u, v);
            let mom = plus(
                kreuz(minus(pos(1., (5. + 2.31) * 0.5), bezug), u),
                kreuz(minus(pos(10. / 9., 5.), bezug), v),
            );
            let soll = [k[0], k[1], k[2], mom[0], mom[1], mom[2]];
            let a = &c.boundary_field.as_ref().unwrap().members["K"];
            for wert in [a.balance, a.equilibrated.unwrap()] {
                for h in 0..6 {
                    assert!(
                        (wert[h] - soll[h]).abs() < 1e-5,
                        "{} · {wert:.8?} ↔ {soll:.8?}",
                        c.case
                    );
                }
            }
            let t = a.flux_balance.as_ref().unwrap();
            for w in [
                t.direct.residual,
                t.with_shear.residual,
                t.equilibrated.residual,
                t.load_residual,
            ] {
                assert!(w.iter().all(|v| v.abs() < 1e-6), "{w:?}");
            }
        }
    }
}
