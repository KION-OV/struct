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
impl Detail {
    pub(super) fn fyd(&self) -> f64 {
        self.fyk / self.gs
    }
    pub(super) fn fcd(&self) -> f64 {
        self.acc * self.fck / self.gc
    }
    pub(super) fn lb(&self, d: f64, s: f64) -> f64 {
        self.lb.max(10. * d).max(100.).max(d * s / (4. * self.fbd))
    }
}
impl Ort {
    pub(super) fn profil(&self, c: &Kopf) -> P {
        if self.pfahl {
            [self.d; 2]
        } else {
            c.profil
        }
    }
}
impl Ergebnis {
    fn add(
        &mut self,
        nr: String,
        art: String,
        d: f64,
        a: Punkt,
        b: Punkt,
        lage: Option<usize>,
    ) -> R<()> {
        check(self.pos.len() < 2400, "Mehr als 2400 Stäbe")?;
        self.pos.push(Position {
            nr,
            art,
            d,
            a,
            b,
            lage,
            laenge: len(diff(a, b)),
            kg: 0.,
        });
        Ok(())
    }
}
pub(super) fn bauen(p: &Platte, e: &mut Ergebnis) -> R<()> {
    let k = &p.kern;
    let d = &p.detail;
    let h = k.masse[2];
    let de = k.land == "DE";
    check(
        [&d.nummer, &d.index, &d.quelle, &d.guete, &d.beleg]
            .iter()
            .all(|a| da(a))
            && d.norm == norm(&k.land)
            && !d.quelle.contains(if de { "ÖNORM" } else { "DIN " }),
        "Plan, EC2-Ausgabe, Stahlgüte, Modell- und Parameterbeleg ergänzen",
    )?;
    check(
        (20. ..=50.).contains(&d.fck)
            && (400. ..=600.).contains(&d.fyk)
            && (1. ..=2.).contains(&d.gs)
            && (1. ..=2.5).contains(&d.gc)
            && (0.4..=1.).contains(&d.acc)
            && (0.1..=10.).contains(&d.fbd)
            && (10. ..=300.).contains(&d.deckung)
            && (1. ..=80.).contains(&d.korn)
            && (6. ..=40.).contains(&d.phi)
            && d.licht >= 20.
            && d.asmin > 0.
            && d.lb > 0.
            && (6000. ..=9000.).contains(&d.rho),
        "Material, Verankerung, Mindeststahl je Richtung, Deckung und Licht prüfen",
    )?;
    check(
        [d.nu, d.knoten, d.strebe]
            .iter()
            .all(|x| (0.1..=1.25).contains(x))
            && (10. ..=d.fyd()).contains(&d.grenze)
            && (0.25..=1.).contains(&d.spalt)
            && (100. ..=k.masse[0].min(k.masse[1])).contains(&d.band)
            && (50. ..=d.band).contains(&d.strebenbreite)
            && (50. ..=h / 2.).contains(&d.strebenhoehe)
            && (1. ..=80.).contains(&d.winkel)
            && d.ebenen.iter().all(|x| *x > d.deckung && *x < h / 2.)
            && d.ebenen.iter().sum::<f64>() < h * 0.65,
        "Druckfeld, Spaltzug, GZG-Grenze, Band, Winkel und Ebenen prüfen",
    )?;
    check(
        !de || (d.phi >= 8. && d.nu == 1. && d.knoten <= 0.75 && d.strebe <= 0.6),
        "DE · Hauptzug Ø ≥ 8 · gerissene Strebe ν′ = 1 und Faktor ≤ 0,60 · Zugknoten ≤ 0,75",
    )?;
    check(
        d.schnitt.abs() <= k.masse[1] / 2. && (1. ..=500.).contains(&d.massstab),
        "Schnitt y oder Maßstab außerhalb des Bereichs",
    )?;
    let licht = d
        .licht
        .max(d.korn + if de && d.korn <= 16. { 0. } else { 5. });
    let mut asmin = [0.; 4];
    let mut split = [false; 2];
    for (j, l) in d.lagen.iter().enumerate() {
        let i = usize::from(l.y);
        let w = k.masse[1 - i];
        let z = if l.oben { h - l.rand } else { l.rand };
        check(
            (2..=400).contains(&l.n)
                && (d.phi..=40.).contains(&l.d)
                && l.start < l.ende
                && l.start >= -w / 2.
                && l.ende <= w / 2.
                && l.rand > 0.
                && l.rand < h / 2.
                && l.einzug.iter().all(|x| *x >= 0. && *x < k.masse[i] / 2.),
            &format!("Lage {} · Achsbereich, Anzahl, Ø oder Einzug prüfen", j + 1),
        )?;
        let s = (l.ende - l.start) / (l.n - 1) as f64;
        if l.zusatz {
            split[i] = true
        } else {
            asmin[2 * usize::from(l.oben) + i] += l.n as f64 * fl(l.d) * 1000. / w;
            e.test(
                l.rand <= d.ebenen[usize::from(l.oben)],
                format!("L{} · Zugachse innen gegenüber Rechenebene", j + 1),
            )
        }
        let art = format!(
            "{} {} {}",
            if l.zusatz { "Spaltzug" } else { "Band" },
            if l.oben { "oben" } else { "unten" },
            if l.y { "Y" } else { "X" }
        );
        e.bericht.push(format!(
            "L{} · {art} · {} Ø{} / {:.2} · z {z:.1} mm · {:.1} mm²/m im Raster",
            j + 1,
            l.n,
            l.d,
            s,
            fl(l.d) * 1000. / s
        ));
        for n in 0..l.n {
            let mut a = [0., 0., z];
            a[1 - i] = l.start + s * n as f64;
            a[i] = -k.masse[i] / 2. + l.einzug[0];
            let mut b = a;
            b[i] = k.masse[i] / 2. - l.einzug[1];
            e.add(
                format!("L{}.{}", j + 1, n + 1),
                art.clone(),
                l.d,
                a,
                b,
                Some(j),
            )?
        }
    }
    for (i, a) in asmin.iter().enumerate() {
        e.test(
            *a >= d.asmin,
            format!(
                "{} · mittlere Fläche {:.1} < {:.1} mm²/m",
                ["X unten", "Y unten", "X oben", "Y oben"][i],
                a,
                d.asmin
            ),
        )
    }
    check(
        split == [true, true],
        "Separate Spaltzuglagen X und Y ergänzen",
    )?;
    check(
        d.anschluss.len() == k.punkte.len(),
        "Anschlussdaten allen Punkten zuordnen",
    )?;
    for (i, o) in k.punkte.iter().enumerate() {
        let c = d.anschluss.get(&o.id).ok_or("Anschluss fehlt")?;
        let a = o.profil(c);
        check(a.iter().all(|x|*x>=100.)&&(4..=80).contains(&c.n)&&c.n%2==0&&(d.phi..=40.).contains(&c.d)&&c.r>0.&&c.grad.abs()<=360.&&c.toleranz>=0.&&c.einstand>=0.&&c.einstand<h/2.&&c.in_platte>c.einstand&&c.in_platte<=h-d.deckung&&c.aussen>0.&&c.aussen<=20000.&&c.lb>0.&&c.schub>0.&&da(&c.beleg)&&(1. ..=10.).contains(&c.beta)&&c.vrand>0.&&!c.rund.is_empty()&&c.rund.len()<=16&&c.rund.iter().all(|a|a.a>0.&&a.vrd>0.&&a.vrd<=c.vrand)&&c.rund.windows(2).all(|a|a[0].a<a[1].a),&format!("{} · Profil, Anschlusskreis, Einstand, Nachweise, β und Rundschnitte aufsteigend ergänzen",o.id))?;
        e.test(
            (0..2).all(|j| o.xy[j].abs() + a[j] / 2. + c.toleranz <= k.masse[j] / 2.)
                && c.r + c.d / 2. + d.deckung <= a[0].min(a[1]) / 2.,
            format!(
                "{} · Deckung am Anschluss oder Plattenrand unzureichend",
                o.id
            ),
        );
        for q in &k.punkte[..i] {
            if q.pfahl == o.pfahl {
                let u = &d.anschluss[&q.id];
                let b = q.profil(u);
                e.test(
                    (0..2).any(|j| {
                        (q.xy[j] - o.xy[j]).abs() >= (a[j] + b[j]) / 2. + c.toleranz + u.toleranz
                    }),
                    format!("{} / {} · Anschlussräume überlappen", q.id, o.id),
                )
            }
        }
        for j in 0..c.n {
            let (s, co) = (c.grad.to_radians() + 2. * PI * j as f64 / c.n as f64).sin_cos();
            let a = [
                o.xy[0] + c.r * co,
                o.xy[1] + c.r * s,
                if o.pfahl { -c.aussen } else { h - c.in_platte },
            ];
            let mut b = a;
            b[2] = if o.pfahl { c.in_platte } else { h + c.aussen };
            e.add(
                format!("A{}.{}", i + 1, j + 1),
                format!("Anschluss {}", o.id),
                c.d,
                a,
                b,
                None,
            )?
        }
        e.bericht.push(format!(
            "A{} · {} · {} Ø{} auf R {} ab {:.2}° · Einstand {} · Toleranz {} · {}",
            i + 1,
            o.id,
            c.n,
            c.d,
            c.r,
            c.grad,
            c.einstand,
            c.toleranz,
            c.beleg
        ))
    }
    let mut fehler = vec![];
    for (i, a) in e.pos.iter_mut().enumerate() {
        a.kg = a.laenge * fl(a.d) * d.rho * 1e-9;
        e.kg += a.kg;
        let deck = (0..2)
            .map(|j| k.masse[j] / 2. - a.a[j].abs().max(a.b[j].abs()))
            .fold(
                if a.lage.is_some() {
                    a.a[2].min(h - a.a[2])
                } else {
                    h
                },
                f64::min,
            )
            - a.d / 2.;
        if deck + 1e-6 < d.deckung.max(a.d) {
            fehler.push(format!("{} · Deckung nur {deck:.1} mm", a.nr))
        }
        if a.lage.is_some() {
            for o in &k.punkte {
                let c = &d.anschluss[&o.id];
                let z = if o.pfahl { a.a[2] } else { h - a.a[2] };
                if z < c.einstand + a.d / 2.
                    && dist(
                        a.a,
                        a.b,
                        [o.xy[0], o.xy[1], a.a[2]],
                        [o.xy[0], o.xy[1], a.a[2]],
                    ) < o.profil(c).into_iter().fold(0., f64::max) * 0.71 + c.toleranz + a.d / 2.
                {
                    fehler.push(format!("{} · Einstand {}", a.nr, o.id))
                }
            }
        }
        if i >= 2400 {
            return Err("Positionsgrenze".into());
        }
    }
    for (i, a) in e.pos.iter().enumerate() {
        for b in &e.pos[..i] {
            let parallel = sk(diff(a.b, a.a), diff(b.b, b.a)).abs() > 1.;
            let min = if parallel {
                licht.max(a.d).max(b.d)
            } else {
                0.
            };
            let gap = dist(a.a, a.b, b.a, b.b) - (a.d + b.d) / 2.;
            if e.luft.as_ref().is_none_or(|x| x.0 > gap) {
                e.luft = Some((gap, format!("{} / {}", a.nr, b.nr)))
            }
            if gap + 1e-6 < min && fehler.len() < 200 {
                fehler.push(format!(
                    "{} / {} · licht {gap:.2} < {min:.2} mm",
                    a.nr, b.nr
                ))
            }
        }
    }
    for t in fehler {
        e.test(false, t)
    }
    if let Some((a, b)) = &e.luft {
        e.bericht
            .push(format!("Kleinste lichte Distanz · {b} · {a:.2} mm"))
    }
    Ok(())
}
