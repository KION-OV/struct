use super::*;
// Gesamtsystem, A ≥ 10 m². Reihenfolge der Kennwerte siehe ZONEN.
fn interpolation<const N: usize>(x: f64, zeilen: &[(f64, [f64; N])]) -> [f64; N] {
    for p in zeilen.windows(2) {
        if x <= p[1].0 {
            let t = ((x - p[0].0) / (p[1].0 - p[0].0)).clamp(0., 1.);
            return std::array::from_fn(|i| p[0].1[i] * (1. - t) + p[1].1[i] * t);
        }
    }
    zeilen.last().unwrap().1
}
pub(super) fn din(d: &Dach, m: &Mass) -> R<Vec<Variante>> {
    let mut basis = Tafel::default();
    let w = interpolation(
        m.h / m.d,
        &[
            (0.25, [-1.2, -0.8, -0.5, 0.7, -0.3]),
            (1., [-1.2, -0.8, -0.5, 0.8, -0.5]),
            (5., [-1.4, -0.8, -0.5, 0.8, -0.5]),
        ],
    );
    basis.cpe[..5].copy_from_slice(&w.map(Some));
    let mut out = vec![];
    let mut zeile = |name: &str, dach: &[f64]| {
        let mut tafel = basis.clone();
        for (i, &v) in dach.iter().enumerate() {
            tafel.cpe[5 + i] = Some(v)
        }
        out.push(Variante {
            name: name.into(),
            werte: BTreeMap::from([(d.id.clone(), tafel)]),
            ..Default::default()
        });
    };
    let a = d.alpha.abs();
    if d.form == Typ::Flach {
        zeile("I · Sog", &[-1.8, -1.2, -0.7, -0.6]);
        zeile("I · Druck", &[-1.8, -1.2, -0.7, 0.2]);
    } else if d.form.sattel() {
        fordern((15.0..=45.).contains(&a),"Satteldach nach Tabelle hier nur von 15° bis 45°. Bei abweichendem Anwendungsbereich eigene Druckverteilungen belegen.")?;
        if m.a == d.form.achse() {
            let negativ = interpolation(
                a,
                &[
                    (15., [-0.9, -0.8, -0.3, -0.4, -1.0]),
                    (30., [-0.5, -0.5, -0.2, -0.4, -0.5]),
                    (45., [0., 0., 0., -0.2, -0.3]),
                ],
            );
            let positiv = interpolation(
                a,
                &[
                    (15., [0.2, 0.2, 0.2, 0., 0.]),
                    (30., [0.7, 0.7, 0.4, 0., 0.]),
                    (45., [0.7, 0.7, 0.6, 0., 0.]),
                ],
            );
            for (nr, v) in [negativ, positiv].iter().enumerate() {
                for (j, w) in [negativ, positiv].iter().enumerate() {
                    let name = |i: usize| if i == 0 { "min" } else { "max" };
                    zeile(
                        &format!("Luv {} · Lee {}", name(nr), name(j)),
                        &[v[0], v[1], v[2], w[3], w[4]],
                    )
                }
            }
        } else {
            zeile(
                "Wind längs zum First",
                &interpolation(
                    a,
                    &[
                        (15., [-1.3, -1.3, -0.6, -0.5]),
                        (30., [-1.1, -1.4, -0.8, -0.5]),
                        (45., [-1.1, -1.4, -0.9, -0.5]),
                    ],
                ),
            )
        }
    } else {
        fordern(
            (5.0..=75.).contains(&a),
            "Pultdach nach Tabelle hier nur von 5° bis 75°.",
        )?;
        if m.a != d.form.achse() {
            // F = hohe Traufe, K = niedrige Traufe. K ist nur ein interner Index.
            zeile(
                "Pult · 90°",
                &interpolation(
                    a,
                    &[
                        (5., [-2.1, -1.8, -0.6, -0.5, 0., -2.1]),
                        (15., [-2.4, -1.9, -0.8, -0.7, 0., -1.6]),
                        (30., [-2.1, -1.5, -1.0, -0.8, 0., -1.3]),
                        (45., [-1.5, -1.4, -1.0, -0.9, 0., -1.3]),
                        (60., [-1.2, -1.2, -1.0, -0.7, 0., -1.2]),
                        (75., [-1.2, -1.2, -1.0, -0.5, 0., -1.2]),
                    ],
                ),
            )
        } else if d.alpha * m.vorzeichen < 0. {
            zeile(
                "Pult · 180°",
                &interpolation(
                    a,
                    &[
                        (5., [-2.3, -1.3, -0.8]),
                        (15., [-2.5, -1.3, -0.9]),
                        (30., [-1.1, -0.8, -0.8]),
                        (45., [-0.6, -0.5, -0.7]),
                        (60., [-0.5, -0.5, -0.5]),
                        (75., [-0.5, -0.5, -0.5]),
                    ],
                ),
            )
        } else {
            if a <= 45. {
                zeile(
                    "Pult · 0° · Minimum",
                    &interpolation(
                        a,
                        &[
                            (5., [-1.7, -1.2, -0.6]),
                            (15., [-0.9, -0.8, -0.3]),
                            (30., [-0.5, -0.5, -0.2]),
                            (45., [0., 0., 0.]),
                        ],
                    ),
                )
            }
            zeile(
                "Pult · 0° · Maximum",
                &interpolation(
                    a,
                    &[
                        (5., [0., 0., 0.]),
                        (15., [0.2, 0.2, 0.2]),
                        (30., [0.7, 0.7, 0.4]),
                        (45., [0.7, 0.7, 0.6]),
                        (60., [0.7, 0.7, 0.7]),
                        (75., [0.8, 0.8, 0.8]),
                    ],
                ),
            )
        }
    }
    Ok(out)
}
