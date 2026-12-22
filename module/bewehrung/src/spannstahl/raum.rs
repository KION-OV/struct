use super::*;
pub(super) fn dist(a: Punkt, b: Punkt, c: Punkt, d: Punkt) -> f64 {
    let (u, v, w) = (diff(b, a), diff(d, c), diff(a, c));
    let (p, q, r, s, t) = (sk(u, u), sk(u, v), sk(v, v), sk(w, u), sk(w, v));
    let det = p * r - q * q;
    let mut best = f64::INFINITY;
    let mut test = |x: f64, y: f64| best = best.min(len(plus(plus(w, u, x), v, -y)));
    if det > 1e-14 * p * r {
        let (x, y) = ((q * t - r * s) / det, (p * t - q * s) / det);
        if (0. ..=1.).contains(&x) && (0. ..=1.).contains(&y) {
            test(x, y)
        }
    }
    for x in [0., 1.] {
        test(x, ((t + q * x) / r.max(1e-15)).clamp(0., 1.));
        test(((q * x - s) / p.max(1e-15)).clamp(0., 1.), x)
    }
    best
}
fn bogen(path: &mut Vec<Punkt>, p: Punkt, u: Punkt, v: Punkt, r: f64, grad: i32) -> f64 {
    let w = (grad as f64).to_radians();
    let n = (w * (r / 0.32).sqrt()).ceil().max(1.) as usize;
    for j in 1..=n {
        let t = w * j as f64 / n as f64;
        path.push(plus(plus(p, u, r * t.sin()), v, r * (1. - t.cos())))
    }
    r * w
}
pub(super) fn ring(
    e: &mut Ergebnis,
    d: &Detail,
    nr: String,
    art: &str,
    mitte: Punkt,
    [b, h]: P,
    dia: f64,
    rolle: f64,
) -> R<()> {
    let r = (rolle + dia) / 2.;
    check(
        (6. ..=32.).contains(&dia)
            && (dia..=2000.).contains(&rolle)
            && b > 2. * r
            && h > 2. * r
            && b <= 5000.
            && h <= 5000.,
        "Ringmaße, Ø oder Biegerolle nicht verlegbar",
    )?;
    e.test(
        rolle >= d.rolle_min * dia,
        format!("{nr} · Mindestrolle unterschritten"),
    );
    let mut path = vec![plus(mitte, [0., -b / 2. + r, -h / 2.], 1.)];
    let y = [0., 1., 0.];
    let z = [0., 0., 1.];
    let ny = [0., -1., 0.];
    let nz = [0., 0., -1.];
    let mut laenge = 0.;
    for (u, v, a) in [(y, z, b), (z, ny, h), (ny, nz, b), (nz, y, h)] {
        let p = plus(*path.last().unwrap(), u, a - 2. * r);
        path.push(p);
        laenge += a - 2. * r + bogen(&mut path, p, u, v, r, 90)
    }
    check(e.pos.len() < 2400, "Mehr als 2400 Stabpositionen")?;
    e.add(Position {
        nr,
        art: art.into(),
        text: format!("Achsen {b:.1} × {h:.1} · 4×90° D{rolle} · Naht nach Biegen, Mitte oben"),
        d: dia,
        kg: laenge * fl(dia) * d.rho * 1e-9,
        laenge,
        achse: path,
        toleranz: 0.041,
    });
    Ok(())
}
pub(super) fn bauen(s: &Balken, e: &mut Ergebnis) -> R<()> {
    let k = &s.kern;
    let d = &s.detail;
    check(
        (1. ..=500.).contains(&d.massstab) && (0. ..=k.l).contains(&d.schnitt),
        "Blattmaßstab 1 bis 500 und Schnitt x im Träger angeben",
    )?;
    check(
        da(&d.nummer)
            && da(&d.index)
            && da(&d.quelle)
            && da(&d.guete)
            && da(&d.nahtbeleg)
            && (6000. ..=9000.).contains(&d.rho)
            && (1. ..=100.).contains(&d.korn)
            && (5. ..=200.).contains(&d.deckung)
            && (1. ..=500.).contains(&d.frei)
            && (1. ..=500.).contains(&d.rohrlicht)
            && (1. ..=50.).contains(&d.rolle_min)
            && d.naht > 0.,
        "Plankopf, Stahl, Dichte, Deckung, Abstände und Schließform mit Nachweis ergänzen",
    )?;
    check(
        (1..=200).contains(&d.litzen)
            && nah(d.litzen as f64 * d.litze, k.ap)
            && (0.01..=500.).contains(&d.kg_m)
            && d.auflager.iter().all(|v| *v > 0. && *v < k.l / 2.),
        "Litzenzahl × Einzelquerschnitt muss Ap entsprechen. Kabelmasse und Auflagerkanten angeben",
    )?;
    let p = k.form(0.)[1];
    let q = k.form(k.l)[1];
    let t = if p == q {
        0.
    } else {
        (p / (p - q)).clamp(0., 1.)
    };
    let z = k.form(t * k.l);
    let max = p.abs().max(q.abs());
    let rho = (q - p).abs() / k.l / z[1].hypot(1.).powi(3);
    let r = k.rohr / 2. * max.hypot(1.);
    let min = k.profil[0].min(k.profil[2]).min(z[0]);
    let hoch = k.profil[0].max(k.profil[2]).max(z[0]);
    e.test(
        max <= 0.15 && rho * k.radius * 1000. <= 1.,
        "Profilneigung über 15 % oder Krümmungsradius unterschritten",
    );
    e.test(
        min.min(k.h - hoch) >= r + k.rand.max(d.deckung),
        "Vertikale Hüllrohrdeckung unterschritten",
    );
    e.test(
        k.profil[0]
            .min(k.h - k.profil[0])
            .min(k.profil[2].min(k.h - k.profil[2]))
            >= k.anker_rand,
        "Vertikaler Ankerrand unterschritten",
    );
    let kabel = k.kabel();
    e.test(
        kabel.len() as f64 * PI * r * r <= 0.10 * k.b * k.h,
        "Rohrabzug über dem STRUCT-Bereich",
    );
    let schritt = (4. * (k.profil[1] - (k.profil[0] + k.profil[2]) / 2.).abs() / 0.16)
        .sqrt()
        .ceil()
        .max(2.) as usize;
    let weg = k.weg(k.l);
    e.bericht.push(format!("Profil · A/M/B {:.2}/{:.2}/{:.2} mm ab OK · Neigung {:.3} / {:.3} % · Radius {} · Achslänge {weg:.2} mm",k.profil[0],k.profil[1],k.profil[2],100.*p,100.*q,if rho>0.{format!("{:.3} m",1./rho/1000.)}else{"gerade".into()}));
    for (i, &(j, y)) in kabel.iter().enumerate() {
        let g = &k.gruppen[j];
        let nr = format!("T{}", i + 1);
        e.test(
            y.min(k.b - y) >= (k.rohr / 2. + k.rand.max(d.deckung)).max(k.anker_rand),
            format!("{nr} · Seitenrand unterschritten"),
        );
        if i > 0 {
            let a = y - kabel[i - 1].1;
            e.test(
                a >= k
                    .achse
                    .max(k.rohr + k.licht.max(d.rohrlicht).max(d.korn + 5.).max(k.rohr)),
                format!("{nr} · Rohrlicht oder Ankerachsabstand unterschritten"),
            )
        }
        check(
            k.press.iter().all(|v| *v > 0. && *v <= 1.)
                && (k.land != "DE" || k.press == Regeln::de().press),
            "Pressenfaktoren prüfen",
        )?;
        let zul = (k.press[0] * k.fpk).min(k.press[1] * k.fp01);
        e.test(
            g.kraft <= k.anker && g.kraft * 1000. / k.ap <= zul,
            format!("{nr} · Spannkraft oder Pressengrenze überschritten"),
        );
        let last = g.kraft * rho * 1000.;
        e.test(
            last <= d.umlenkung,
            format!("{nr} · Umlenklast über Projektwiderstand"),
        );
        let mut zulage = 0.;
        for (h, a) in d.enden.iter().enumerate() {
            zulage += a.zugabe[usize::from(g.von_b == (h == 1))]
        }
        let laenge = weg + zulage;
        e.bericht.push(format!("{nr} · {} · Schritt {} · Pressende {} · {:.2} kN · Umlenkung bis {:.3} kN/m · Zuschlag {:.1} mm",g.name,j+1,if g.von_b{"B"}else{"A"},g.kraft,last,zulage));
        e.add(Position {
            nr,
            art: "Spannstahl".into(),
            text: format!(
                "{} · {} × {:.2} mm² · Hüllrohr Ø{} · Achse {weg:.2} mm + {zulage:.2} mm",
                g.name, d.litzen, d.litze, k.rohr
            ),
            d: k.rohr,
            laenge,
            kg: d.kg_m * laenge / 1000.,
            achse: (0..=schritt)
                .map(|h| {
                    let x = k.l * h as f64 / schritt as f64;
                    [x, y, k.form(x)[0]]
                })
                .collect(),
            toleranz: 0.041,
        })
    }
    let mut area = [0.; 2];
    let mut moment = [0.; 2];
    for (i, a) in d.lagen.iter().enumerate() {
        let n = usize::from(a.unten);
        let z = if n == 0 { a.z } else { k.h - a.z };
        check(
            (1..=120).contains(&a.n)
                && (6. ..=40.).contains(&a.d)
                && a.y > 0.
                && a.y <= k.b / 2.
                && a.z > 0.
                && a.z < k.h / 2.
                && a.von >= 0.
                && a.bis <= k.l
                && a.bis > a.von
                && (0. ..=k.fyk / k.gs).contains(&a.sigma)
                && (0.01..=20.).contains(&a.fbd)
                && da(&a.beleg)
                && a.lb.iter().all(|x| *x > 0.),
            &format!("L{} · Lage, Verbund oder Beleg fehlt", i + 1),
        )?;
        let anker = (a.d * a.sigma / (4. * a.fbd)).max(10. * a.d).max(100.);
        e.test(
            d.auflager[0] - a.von >= anker.max(a.lb[0])
                && a.bis - (k.l - d.auflager[1]) >= anker.max(a.lb[1]),
            format!("L{} · Verankerung ab Auflagerkante zu kurz", i + 1),
        );
        let as_v = a.n as f64 * fl(a.d);
        area[n] += as_v;
        moment[n] += as_v * a.z;
        e.bericht.push(format!("L{} · {} Ø{} · As {:.2} mm² · lb {:.2} / {:.2} erforderlich · {:.2} / {:.2} mm vorhanden · {}",i+1,a.n,a.d,as_v,anker.max(a.lb[0]),anker.max(a.lb[1]),d.auflager[0]-a.von,a.bis-k.l+d.auflager[1],a.beleg));
        for j in 0..a.n {
            let y = if a.n == 1 {
                k.b / 2.
            } else {
                a.y + j as f64 * (k.b - 2. * a.y) / (a.n - 1) as f64
            };
            let laenge = a.bis - a.von;
            e.add(Position {
                nr: format!("L{}.{}", i + 1, j + 1),
                art: "Längsstahl".into(),
                d: a.d,
                text: "gerade".into(),
                laenge,
                kg: laenge * fl(a.d) * d.rho * 1e-9,
                achse: vec![[a.von, y, z], [a.bis, y, z]],
                toleranz: 0.,
            })
        }
    }
    for n in 0..2 {
        let name = ["oben", "unten"][n];
        let z = moment[n] / area[n].max(1e-8);
        e.bericht.push(format!(
            "{name} · As {:.2} / Modell {:.2} mm² · Achsrand {:.2} / {:.2} mm",
            area[n], k.stahl[n], z, k.abstand[n]
        ));
        e.test(
            area[n] + 1e-6 >= k.stahl[n],
            format!("Längsstahl {name} unter Modellfläche"),
        );
        if !nah(area[n], k.stahl[n])
            || d.lagen
                .iter()
                .any(|a| usize::from(a.unten) == n && !nah(a.z, k.abstand[n]))
        {
            e.offen(format!("Längsstahl {name} · Fläche oder Lage geändert. GZT, GZG und Verluste erneut in STRUCT rechnen"))
        }
    }
    let mut last: Option<(f64, f64)> = None;
    for (i, a) in d.buegel.iter().enumerate() {
        check(
            a.von >= 0.
                && a.bis <= k.l
                && a.bis > a.von
                && a.s >= a.d
                && a.s <= 2000.
                && da(&a.beleg)
                && a.rand.iter().all(|x| *x > 0.),
            "Bügelzone, Achsrand und Abstandsbeleg prüfen",
        )?;
        let n = ((a.bis - a.von) / a.s).ceil().max(1.) as usize;
        check(n <= 2000, "Bügelzone zu lang")?;
        let s = (a.bis - a.von) / n as f64;
        let skip = if let Some((x, vor)) = last {
            e.test(
                a.von >= x && a.von - x <= a.s.min(vor),
                format!("B{} · Lücke oder überlappende Zone", i + 1),
            );
            usize::from(nah(x, a.von))
        } else {
            e.test(a.von <= a.s, "Erster Bügel zu weit von A");
            0
        };
        for j in skip..=n {
            let x = a.von + j as f64 * s;
            ring(
                e,
                d,
                format!("B{}.{}", i + 1, j + 1),
                "Feldbügel",
                [x, k.b / 2., k.h / 2.],
                [k.b - 2. * a.rand[0], k.h - 2. * a.rand[1]],
                a.d,
                a.rolle,
            )?
        }
        e.bericht.push(format!(
            "B{} · x {:.2} bis {:.2}, s {:.2} mm · {}",
            i + 1,
            a.von,
            a.bis,
            s,
            a.beleg
        ));
        last = Some((a.bis, a.s))
    }
    e.test(
        last.is_some_and(|(x, s)| k.l - x <= s),
        "Letzter Bügel fehlt oder zu weit von B",
    );
    e.offen("Querkraftbedarf, Eckrückhalt, Ringnähte und Verbund projektbezogen nachweisen");
    Ok(())
}
fn boxen(p: &Position) -> [Punkt; 2] {
    let mut a = p.achse[0];
    let mut b = a;
    for v in &p.achse {
        for j in 0..3 {
            a[j] = a[j].min(v[j]);
            b[j] = b[j].max(v[j])
        }
    }
    [a, b]
}
fn kreuzt(a: Punkt, b: Punkt, k: &Kasten, d: f64) -> bool {
    let (mut l, mut r) = (0f64, 1f64);
    for i in 0..3 {
        let u = b[i] - a[i];
        let x = k.von[i] - a[i] - d;
        let y = k.bis[i] - a[i] + d;
        if u.abs() < 1e-10 {
            if x >= 0. || y <= 0. {
                return false;
            }
        } else {
            l = l.max((x / u).min(y / u));
            r = r.min((x / u).max(y / u))
        }
    }
    l < r
}
pub(super) fn pruefen(s: &Balken, e: &mut Ergebnis) -> R<()> {
    let k = &s.kern;
    let d = &s.detail;
    let mut error = vec![];
    let boxes = e.pos.iter().map(boxen).collect::<Vec<_>>();
    let mut budget = 8_000_000usize;
    for (i, p) in e.pos.iter().enumerate() {
        let [a, b] = boxes[i];
        let rad = p.d / 2. + p.toleranz;
        let kabel = p.art == "Spannstahl";
        if !kabel {
            let c = a[0]
                .min(k.l - b[0])
                .min(a[1])
                .min(k.b - b[1])
                .min(a[2])
                .min(k.h - b[2])
                - rad;
            if c + 1e-6 < d.deckung.max(p.d) {
                error.push(format!("{} · Deckung nur {c:.2} mm", p.nr))
            }
        }
        for an in &e.anker {
            if kabel && an.gruppe == i {
                continue;
            }
            if p.achse
                .windows(2)
                .any(|l| kreuzt(l[0], l[1], an, rad + d.frei - 1e-6))
            {
                error.push(format!(
                    "{} · Ankerraum {} einschließlich Freiraum verletzt",
                    p.nr, an.nr
                ))
            }
        }
        for (j, q) in e.pos[..i].iter().enumerate() {
            let [c, h] = boxes[j];
            let duct = kabel || q.art == "Spannstahl";
            let r = rad + q.d / 2. + q.toleranz;
            let parallel = p.art == "Längsstahl" && q.art == "Längsstahl";
            let frei = if duct {
                d.frei
            } else if parallel {
                d.frei.max(20.).max(d.korn + 5.).max(p.d).max(q.d)
            } else {
                0.
            };
            let bounds = (0..3)
                .map(|a0| (a[a0] - h[a0]).max(c[a0] - b[a0]))
                .fold(0., f64::max)
                - r;
            if bounds > frei.max(e.luft.as_ref().map_or(f64::INFINITY, |t| t.0)) {
                continue;
            }
            let mut gap = f64::INFINITY;
            let mut ort = 0.;
            for x in p.achse.windows(2) {
                for y in q.achse.windows(2) {
                    if gap.is_finite()
                        && (0..3).any(|j| {
                            x[0][j].min(x[1][j]) - y[0][j].max(y[1][j]) > gap + r
                                || y[0][j].min(y[1][j]) - x[0][j].max(x[1][j]) > gap + r
                        })
                    {
                        continue;
                    }
                    budget = budget
                        .checked_sub(1)
                        .ok_or("Zu viele Stabsegmente für die Kollisionsprüfung")?;
                    let dist = dist(x[0], x[1], y[0], y[1]) - r;
                    if dist < gap {
                        gap = dist;
                        ort = x[0][0].min(x[1][0]).max(y[0][0].min(y[1][0]))
                    }
                }
            }
            if e.luft.as_ref().is_none_or(|t| gap < t.0) {
                e.luft = Some((gap, format!("{} / {}", p.nr, q.nr)))
            }
            if gap + 1e-6 < frei && error.len() < 250 {
                error.push(format!(
                    "{} / {} · Segment ab x ≈ {ort:.1} mm · licht {gap:.2} mm, gefordert {frei:.2}",
                    p.nr, q.nr
                ))
            }
        }
    }
    for msg in error {
        e.test(false, msg)
    }
    if let Some((a, b)) = &e.luft {
        e.bericht.push(format!(
            "Kleinste konservative lichte Distanz · {b} · {a:.2} mm"
        ))
    }
    Ok(())
}
