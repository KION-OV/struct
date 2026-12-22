use super::*;
#[derive(Clone, Copy)]
struct K {
    a: Punkt,
    f: Punkt,
}
fn add(v: &mut Vec<K>, a: Punkt, f: Punkt) {
    if let Some(q) = v.iter_mut().find(|q| len(diff(q.a, a)) < 1e-7) {
        q.f = plus(q.f, f, 1.)
    } else {
        v.push(K { a, f })
    }
}
fn stab(t: &mut Pruefung, a: Punkt, b: Punkt, n: f64) {
    if n.abs() > 1e-7 && len(diff(a, b)) > 1e-6 {
        t.staebe.push(Stab { a, b, n })
    }
}
fn produkt(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
// Vollständiger ebener Graph. Symmetrische Kraftdichtematrix C mit CX=−F und C1=0.
// Diagonale Zugstäbe statisch äquivalent durch Randzüge und Gegendiagonale ersetzen.
fn ebene(v: &[K], t: &mut Pruefung) -> R<()> {
    let n = v.len();
    let center = [0, 1].map(|j| v.iter().map(|q| q.a[j]).sum::<f64>() / n as f64);
    let x: Vec<P> = v
        .iter()
        .map(|q| [q.a[0] - center[0], q.a[1] - center[1]])
        .collect();
    let xx = x.iter().map(|p| p[0] * p[0]).sum::<f64>();
    let yy = x.iter().map(|p| p[1] * p[1]).sum::<f64>();
    let xy = x.iter().map(|p| p[0] * p[1]).sum::<f64>();
    let det = xx * yy - xy * xy;
    check(det > 1e-9 * xx * yy, "Kollineare Knoten")?;
    let w: Vec<P> = x
        .iter()
        .map(|p| [(yy * p[0] - xy * p[1]) / det, (xx * p[1] - xy * p[0]) / det])
        .collect();
    let f: Vec<P> = v.iter().map(|q| [q.f[0], q.f[1]]).collect();
    let mut g = f.clone();
    for i in 0..n {
        for j in 0..n {
            let u = 0.5 * produkt(w[i], x[j]);
            for k in 0..2 {
                g[i][k] -= u * f[j][k]
            }
        }
    }
    for i in 0..n {
        for j in 0..i {
            let a = v[i].a;
            let b = v[j].a;
            let c = -produkt(g[i], w[j]) - produkt(g[j], w[i]);
            let l = len(diff(a, b));
            if c > 0. && (a[0] - b[0]).abs() > 1e-6 && (a[1] - b[1]).abs() > 1e-6 {
                let h = [a[0], b[1], a[2]];
                let u = [b[0], a[1], a[2]];
                // Gekreuzte Zugdiagonalen teilen sich die Randzüge.
                let partner = v
                    .iter()
                    .position(|q| len(diff(q.a, h)) < 1e-7)
                    .zip(v.iter().position(|q| len(diff(q.a, u)) < 1e-7));
                let andere = partner.map_or(0., |(r, s)| {
                    (-produkt(g[r], w[s]) - produkt(g[s], w[r])).max(0.)
                });
                let rand = if partner.is_some_and(|(r, s)| (i, j) > (r.max(s), r.min(s))) {
                    (c - andere).max(0.)
                } else {
                    c
                };
                for r in [a, b] {
                    for s in [h, u] {
                        stab(t, r, s, rand * len(diff(r, s)))
                    }
                }
                stab(t, h, u, -(c - andere).max(0.) * l)
            } else {
                stab(t, a, b, c * l)
            }
        }
    }
    Ok(())
}
pub(in crate::pfahlkopf) fn loesen(p: &Platte, f: &Fall, t: &mut Pruefung) -> R<()> {
    let k = &p.kern;
    let d = &p.detail;
    let [x, y, h] = k.masse;
    let z0 = d.ebenen[0];
    let z1 = h - d.ebenen[1];
    let lever = z1 - z0;
    let mut load = vec![];
    for o in &k.punkte {
        let [x, y] = o.xy;
        let [fx, fy, fz, mx, my, mz] = f.last[&o.id];
        let z = if o.pfahl { 0. } else { h };
        let hx = (my * 1000. + (z - z0) * fx) / lever;
        let hy = (-mx * 1000. + (z - z0) * fy) / lever;
        add(
            &mut load,
            [x, y, z1],
            [hx, hy, if o.pfahl { 0. } else { fz }],
        );
        add(
            &mut load,
            [x, y, z0],
            [fx - hx, fy - hy, if o.pfahl { fz } else { 0. }],
        );
        if mz.abs() > 1e-8 {
            let r = d.anschluss[&o.id].r;
            for s in [-1., 1.] {
                add(&mut load, [x + s * r, y, z1], [0., mz * s * 500. / r, 0.])
            }
        }
    }
    for a in [-x / 4., x / 4.] {
        for b in [-y / 4., y / 4.] {
            add(&mut load, [a, b, z1], [0., 0., -f.gewicht / 4.]);
            add(&mut load, [a, b, z0], [0.; 3])
        }
    }
    if f.zusatz.abs() > 1e-9 {
        add(&mut load, [0., 0., z1], [0., 0., -f.zusatz])
    }
    let mut v = load.clone();
    for q in &load {
        let oben = q.a[2] == z1;
        let z = q.f[2];
        if oben && z > 0. || !oben && z < 0. {
            let a = [q.a[0], q.a[1], if oben { z0 } else { z1 }];
            stab(t, a, q.a, z.abs());
            add(&mut v, q.a, [0., 0., -z]);
            add(&mut v, a, [0., 0., z]);
            if oben {
                return Err("Abhebende Stütze benötigt gesonderten Zugpfad".into());
            }
        }
    }
    let mut links = vec![];
    for (i, a) in v.iter().enumerate() {
        if a.f[2] < 0. {
            for (j, b) in v.iter().enumerate() {
                if b.f[2] > 0. {
                    links.push((len(diff(a.a, b.a)), i, j))
                }
            }
        }
    }
    links.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut fluss = vec![vec![0.; v.len()]; v.len()];
    for (_, i, j) in links {
        let kraft = (-v[i].f[2]).min(v[j].f[2]);
        if kraft < 1e-9 {
            continue;
        }
        fluss[i][j] = kraft;
        v[i].f[2] += kraft;
        v[j].f[2] -= kraft;
    }
    // Durch Tausch zweier Strebenanteile beide Vertikalsummen erhalten
    // und das Torsionsgleichgewicht der beiden Ebenen getrennt herstellen.
    let cross = |a: Punkt, b: Punkt| a[0] * b[1] - a[1] * b[0];
    let mut restmoment = v
        .iter()
        .filter(|q| q.a[2] == z1)
        .map(|q| cross(q.a, q.f))
        .sum::<f64>()
        * lever;
    for (i, row) in fluss.iter().enumerate() {
        for (j, &kraft) in row.iter().enumerate() {
            restmoment -= kraft * cross(v[i].a, v[j].a)
        }
    }
    for _ in 0..256 {
        if restmoment.abs() < 1e-4 {
            break;
        }
        let mut best = 0.;
        let mut wahl = None;
        let mut vorhanden = vec![];
        for (i, row) in fluss.iter().enumerate() {
            for (j, &a) in row.iter().enumerate() {
                if a > 1e-9 {
                    vorhanden.push((i, j, a))
                }
            }
        }
        for (idx, &(i, j, a)) in vorhanden.iter().enumerate() {
            for &(m, n, b) in &vorhanden[..idx] {
                let delta = cross(diff(v[i].a, v[m].a), diff(v[n].a, v[j].a));
                if delta * restmoment <= 0. || delta.abs() < 1e-6 {
                    continue;
                }
                let anteil = (restmoment / delta).min(a.min(b));
                if (anteil * delta).abs() > best {
                    best = (anteil * delta).abs();
                    wahl = Some((i, j, m, n, anteil, delta))
                }
            }
        }
        let Some((i, j, m, n, a, delta)) = wahl else {
            break;
        };
        fluss[i][j] -= a;
        fluss[m][n] -= a;
        fluss[i][n] += a;
        fluss[m][j] += a;
        restmoment -= a * delta;
    }
    // Resttorsion als geschlossener Umlauf zwischen drei Pfahlachsen.
    // Jede zusätzliche Vertikalkomponente braucht dort eine verankerte Zugverbindung.
    if restmoment.abs() >= 1e-3 {
        let pf: Vec<_> = k
            .punkte
            .iter()
            .filter(|o| o.pfahl)
            .map(|o| [o.xy[0], o.xy[1], z1])
            .collect();
        let mut area = 0.;
        let mut dreieck = [0; 3];
        for i in 0..pf.len() {
            for j in 0..i {
                for r in 0..j {
                    let a = cross(diff(pf[j], pf[i]), diff(pf[r], pf[i]));
                    if a.abs() > area {
                        area = a.abs();
                        dreieck = if a * restmoment > 0. {
                            [i, j, r]
                        } else {
                            [i, r, j]
                        }
                    }
                }
            }
        }
        check(
            area > 1.,
            "Torsion · drei nicht kollineare Pfahlköpfe erforderlich",
        )?;
        let n = restmoment.abs() / area;
        t.zeilen.push(format!("Räumliche Torsion · Restmoment {:.3} kNm · Zusatzankerzug {:.3} kN je beteiligtem Pfahl",restmoment/lever/1000.,n));
        for i in 0..3 {
            let a = pf[dreieck[i]];
            let mut b = pf[dreieck[(i + 1) % 3]];
            b[2] = z0;
            let mut u = diff(a, b);
            stab(t, a, b, -n * len(u) / lever);
            let mut unten = a;
            unten[2] = z0;
            stab(t, a, unten, n);
            u[2] = 0.;
            add(&mut v, a, u.map(|v| v * n / lever));
            add(&mut v, b, u.map(|v| -v * n / lever));
        }
    }
    for (i, row) in fluss.iter().enumerate() {
        for (j, &kraft) in row.iter().enumerate() {
            if kraft <= 1e-10 {
                continue;
            }
            let q = kraft / lever;
            let mut u = diff(v[i].a, v[j].a);
            stab(t, v[i].a, v[j].a, -q * len(u));
            u[2] = 0.;
            v[i].f = plus(v[i].f, u, q);
            v[j].f = plus(v[j].f, u, -q);
        }
    }
    for z in [z0, z1] {
        ebene(
            &v.iter()
                .copied()
                .filter(|q| q.a[2] == z)
                .collect::<Vec<_>>(),
            t,
        )?
    }
    let mut rest = load;
    for q in &t.staebe {
        let u = diff(q.b, q.a);
        let a = plus([0.; 3], u, q.n / len(u));
        add(&mut rest, q.a, a);
        add(&mut rest, q.b, a.map(|x| -x))
    }
    let maximum = rest.iter().map(|q| len(q.f)).fold(0., f64::max);
    check(
        maximum < 1e-4,
        &format!("{} · Knotenrest {maximum:.6} kN", f.name),
    )?;
    t.zeilen.push(format!(
        "Räumliches Stabwerk · {} Stäbe · {} Knoten · größter Kraftrest {:.8} kN",
        t.staebe.len(),
        rest.len(),
        maximum
    ));
    Ok(())
}
