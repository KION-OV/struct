use super::*;
// Konservative Polygonsehnen. Nur vollständig in Beton liegende Segmente zählen.
fn umfang(o: &Ort, c: &Kopf, k: &Kern, a: f64) -> (f64, bool) {
    let mut punkte = vec![];
    let [x, y] = o.xy;
    let [b, h] = if o.pfahl {
        [0.; 2]
    } else {
        c.profil.map(|v| v / 2.)
    };
    let r = if o.pfahl { a + o.d / 2. } else { a };
    for (i, (u, v)) in [(b, h), (-b, h), (-b, -h), (b, -h)].into_iter().enumerate() {
        for j in 0..=90 {
            let (s, co) = ((i * 90 + j) as f64).to_radians().sin_cos();
            punkte.push([x + u + r * co, y + v + r * s])
        }
    }
    punkte.push(punkte[0]);
    let mut l = 0.;
    let mut rand = false;
    for p in punkte.windows(2) {
        if p.iter()
            .all(|q| (0..2).all(|j| q[j].abs() + c.toleranz <= k.masse[j] / 2.))
        {
            l += (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1])
        } else {
            rand = true
        }
    }
    (l, rand)
}
pub(super) fn pruefen(p: &Platte, e: &Ergebnis, f: &Fall, t: &mut Pruefung) -> R<()> {
    let d = &p.detail;
    let k = &p.kern;
    for (i, o) in k.punkte.iter().enumerate() {
        let c = &d.anschluss[&o.id];
        let id = &o.id;
        let [x, y, z, mx, my, mz] = f.last[id];
        let n = if o.pfahl { z } else { -z };
        let v = x.hypot(y);
        t.zeilen.push(format!("{id} · Wirkung auf Platte XYZ {x:.2} / {y:.2} / {z:.2} kN · M {mx:.2} / {my:.2} / {mz:.2} kNm"));
        let inn = c.in_platte - c.einstand;
        let lb = inn.min(c.aussen);
        let mut zug = 0f64;
        let mut druck = 0.;
        let mut schub = 0f64;
        let prefix = format!("A{}.", i + 1);
        for a in e.pos.iter().filter(|q| q.nr.starts_with(&prefix)) {
            let dx = a.a[0] - o.xy[0];
            let dy = a.a[1] - o.xy[1];
            let g = c.n as f64;
            let moment = 2. * (dy * mx - dx * my) * 1000. / (g * c.r * c.r);
            let kraft = n / g + if o.pfahl { moment } else { -moment };
            druck += kraft.max(0.);
            zug = zug.max(-kraft);
            schub = schub.max(
                (x - mz * 1000. * dy / c.r.powi(2)).hypot(y + mz * 1000. * dx / c.r.powi(2)) / g,
            )
        }
        if o.pfahl {
            let vertikal = t
                .staebe
                .iter()
                .filter(|a| {
                    a.n > 0.
                        && (a.a[2] - a.b[2]).abs() > 1.
                        && (a.a[0] - o.xy[0]).abs() < 1e-6
                        && (a.a[1] - o.xy[1]).abs() < 1e-6
                })
                .map(|a| a.n)
                .sum::<f64>();
            zug = zug.max(vertikal / c.n as f64);
            if vertikal > 1e-6 {
                t.test(
                    format!("{id} · vertikale Zugverbindung bis obere Ebene mm"),
                    k.masse[2] - d.ebenen[1],
                    c.in_platte,
                );
                t.zeilen.push(format!("{id} · Zugverbindung {vertikal:.3} kN · Verankerung am oberen Knoten gesondert nachweisen"));
            }
        }
        let sigma = zug * 1000. / fl(c.d);
        t.test(
            format!("{id} · Anschlusszug je Stab MPa"),
            sigma,
            if f.art == "ULS_STR" {
                d.fyd()
            } else {
                d.grenze
            },
        );
        if f.art != "ULS_STR" {
            continue;
        }
        let flaeche = if o.pfahl {
            fl(o.d)
        } else {
            c.profil[0] * c.profil[1]
        };
        t.test(
            format!(
                "{id} · Druckresultierende {:.2} kN / Bruttofläche MPa",
                druck
            ),
            druck * 1000. / flaeche,
            d.knoten * d.nu * d.fcd(),
        );
        let req = d.lb(c.d, sigma).max(c.lb);
        t.test(
            format!(
                "{id} · Anschluss lb mm · innen {inn:.1} außen {:.1}",
                c.aussen
            ),
            req,
            lb,
        );
        t.test(
            format!(
                "{id} · Projektinteraktion linear Zug und Schub · V {:.2} kN · je Stab {:.2} kN",
                v, schub
            ),
            sigma / d.fyd() + schub / c.schub,
            1.,
        );
        let tiefe = k.masse[2] - d.ebenen[usize::from(z > 0.)] - c.einstand;
        check(tiefe > 0., "Einstand verringert wirksame Tiefe auf null")?;
        for (a, vr) in std::iter::once((0., c.vrand)).chain(c.rund.iter().map(|q| (q.a, q.vrd))) {
            let (u, rand) = umfang(o, c, k, a);
            check(
                u > 0. && vr <= d.fcd() && a <= 2. * tiefe + 1e-6,
                &format!(
                    "{id} · Rundschnitt außerhalb Platte oder a > 2d oder Widerstand unplausibel"
                ),
            )?;
            let profil = o.profil(c);
            let mut sum = z.abs();
            let mut gruppe = false;
            for q in &k.punkte {
                if q.id == o.id {
                    continue;
                }
                let qa = &d.anschluss[&q.id];
                let b = q.profil(qa);
                if (0..2).all(|j| {
                    (q.xy[j] - o.xy[j]).abs()
                        <= a + (profil[j] + b[j]) / 2. + c.toleranz + qa.toleranz
                }) {
                    gruppe = true;
                    let v = f.last[&q.id][2];
                    if v * z > 0. {
                        sum += v.abs()
                    }
                }
            }
            if z < 0. {
                let area =
                    ((profil[0] + 2. * a) * (profil[1] + 2. * a)).min(k.masse[0] * k.masse[1]);
                sum += area * f.gewicht / (k.masse[0] * k.masse[1]);
                if (0..2).all(|j| o.xy[j].abs() <= profil[j] / 2. + a) {
                    sum += f.zusatz.max(0.)
                }
            }
            t.test(format!("{id} · 6.4 · a {a:.1} · u {u:.1} · d {tiefe:.1} · β {:.3} · V {sum:.2} kN · {}{} MPa",c.beta,if rand{"Rand gekürzt"}else{"innen"},if gruppe{" · Nachbar berührt"}else{""}),c.beta*sum*1000./(u*tiefe),vr)
        }
    }
    Ok(())
}
