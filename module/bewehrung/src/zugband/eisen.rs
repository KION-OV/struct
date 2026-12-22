use super::*;
pub(super) fn loecher(m: &Modell) -> impl Iterator<Item = [f64; 4]> + '_ {
    m.oeffnungen.iter().map(|a| a.map(|x| 1000. * x))
}
pub(super) fn trifft(a: Punkt, b: Punkt, r: [f64; 4], c: f64) -> bool {
    let (mut l, mut h) = (0f64, 1f64);
    for i in 0..2 {
        let (x, y) = (r[2 * i] - c, r[2 * i + 1] + c);
        let v = b[i] - a[i];
        if v.abs() < 1e-10 {
            if a[i] <= x || a[i] >= y {
                return false;
            }
        } else {
            let (t, u) = ((x - a[i]) / v, (y - a[i]) / v);
            l = l.max(t.min(u));
            h = h.min(t.max(u))
        }
    }
    l < h
}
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
pub(super) fn haken(
    p: Punkt,
    u: Punkt,
    v: Punkt,
    d: f64,
    h: &Haken,
) -> R<(Vec<Punkt>, f64, String)> {
    let mut path = vec![p];
    if h.winkel == 0 {
        check(
            h == &Haken::default(),
            "Gerades Ende ohne Hakenwerte eingeben",
        )?;
        return Ok((path, 0., "gerade".into()));
    }
    check(
        matches!(h.winkel, -180 | -135 | -90 | 90 | 135 | 180)
            && (d..=3000.).contains(&h.rolle)
            && (d..=20000.).contains(&h.schenkel)
            && h.ab > 0.
            && h.wirksam >= 0.,
        "Biegewinkel ±90/135/180°, Rolle, Schenkel, a_b und Anrechnung prüfen",
    )?;
    let v = v.map(|x| x * h.winkel.signum() as f64);
    let ang = h.winkel.abs();
    let t = (ang as f64).to_radians();
    let l = bogen(&mut path, p, u, v, (h.rolle + d) / 2., ang);
    let q = *path.last().unwrap();
    path.push(plus(
        plus(q, u, h.schenkel * t.cos()),
        v,
        h.schenkel * t.sin(),
    ));
    check(
        h.wirksam <= l + h.schenkel,
        "Wirksamer Zuschlag über der abgewickelten Länge",
    )?;
    Ok((
        path,
        l + h.schenkel,
        format!(
            "{}° D{:.1} Bogen {:.2} Schenkel {:.1}",
            h.winkel, h.rolle, l, h.schenkel
        ),
    ))
}
struct Bau<'a> {
    m: &'a Modell,
    d: &'a Detail,
    out: &'a mut Ergebnis,
}
impl Bau<'_> {
    fn stab(
        &mut self,
        pos: &str,
        name: &str,
        d: f64,
        form: String,
        path: Vec<Punkt>,
        mm: f64,
        kurve: bool,
    ) -> R<()> {
        check(
            self.out.staebe.len() < 1600 && mm > 0. && mm <= 200000.,
            "Maximal 1600 Einzelstäbe und 200 m je Abwicklung. Modell unterteilen.",
        )?;
        let kg = fl(d) * mm * self.d.dichte * 1e-9;
        self.out.kg += kg;
        self.out.staebe.push(Eisen {
            pos: pos.into(),
            zuordnung: name.into(),
            d,
            form,
            achse: path,
            mm,
            kg,
            abweichung: if kurve { 0.041 } else { 0. },
        });
        Ok(())
    }
    fn gruppe(&mut self, i: usize, g: &Gruppe) -> R<()> {
        let m = self.m;
        let d = g.d;
        let name = g.zweck.name();
        check(
            (6. ..=32.).contains(&d)
                && (1..=128).contains(&g.n)
                && g.teilung >= 0.
                && g.teilung <= 50000.
                && g.ende
                    .iter()
                    .all(|&x| x.abs() < 100000. && (x >= 0. || g.zweck == Zweck::Frei))
                && [g.lage, g.versatz, g.abstand, g.halb]
                    .iter()
                    .all(|x| x.abs() < 100000.),
            "Ø 6–32, 1–128 Stäbe, Maße und Teilung prüfen",
        )?;
        self.out.fehlt(
            da(&g.beleg),
            format!("P{} · Lage, Verbund und Endausbildung belegen", i + 1),
        );
        let pos = format!("P{}", i + 1);
        if let Zweck::Schlaufe(vert) = g.zweck {
            let r = (g.haken[0].rolle + d) / 2.;
            let a = g.halb;
            let b = m.dicke / 2. - g.lage;
            check(
                r >= d
                    && r <= 1500.
                    && a > r
                    && b > r
                    && g.lage > 0.
                    && g.haken[0].winkel == 0
                    && g.haken[1] == Haken::default()
                    && g.ueber.is_none(),
                "Ring · halbe Achsbreite, w-Randabstand und Rolle A prüfen",
            )?;
            self.out.pruefe(
                g.haken[0].rolle >= self.d.form_min * d,
                format!("{pos} · Biegerolle zu klein"),
            );
            self.out.fehlt(false,format!("{pos} · geschweißter Ring, Naht, Biegedruck und Zulässigkeit separat nachweisen"));
            let u = if vert { [0., 1., 0.] } else { [1., 0., 0.] };
            for j in 0..g.n {
                let p = plus(
                    [g.anfang[0], g.anfang[1], m.dicke / 2.],
                    quer(u),
                    j as f64 * g.teilung,
                );
                let mut path = vec![plus(plus(p, u, -a + r), W, -b)];
                let mut l = 0.;
                for (x, y, h) in [
                    (u, W, a),
                    (W, u.map(|v| -v), b),
                    (u.map(|v| -v), W.map(|v| -v), a),
                    (W.map(|v| -v), u, b),
                ] {
                    let q = plus(*path.last().unwrap(), x, 2. * (h - r));
                    path.push(q);
                    l += 2. * (h - r) + bogen(&mut path, q, x, y, r, 90)
                }
                self.stab(
                    &pos,
                    &name,
                    d,
                    format!(
                        "Ring {:.1} × {:.1} Achse, 4×90° D{:.1}",
                        2. * a,
                        2. * b,
                        g.haken[0].rolle
                    ),
                    path,
                    l,
                    true,
                )?
            }
            return Ok(());
        }
        for j in 0..g.n {
            let w = g.lage + (j as f64 - (g.n - 1) as f64 / 2.) * g.teilung;
            let (a, b, v) = match g.zweck {
                Zweck::Zug(k) => {
                    let s = &m.staebe[k];
                    let a = ort(m, s.a);
                    let b = ort(m, s.b);
                    let u = ein(diff(b, a));
                    let v = quer(u);
                    let offset = plus(v.map(|x| x * g.versatz), W, w);
                    (
                        plus(plus(a, offset, 1.), u, -g.ende[0]),
                        plus(plus(b, offset, 1.), u, g.ende[1]),
                        v,
                    )
                }
                Zweck::Strebe(k, h) => {
                    let s = &m.staebe[k];
                    let a = ort(m, [s.a, s.b][h]);
                    let b = ort(m, [s.b, s.a][h]);
                    let u = ein(diff(b, a));
                    check(
                        g.abstand > 0. && g.abstand < len(diff(a, b)) / 2. && g.halb > 0.,
                        "Spaltstab in die zugehörige Strebenhälfte legen",
                    )?;
                    let p = plus(plus(a, u, g.abstand), W, w);
                    (plus(p, quer(u), -g.halb), plus(p, quer(u), g.halb), u)
                }
                Zweck::Knoten(k, h) => {
                    let pl = m.knoten[k].pressung.as_ref().unwrap();
                    let u = [pl.normal[0], pl.normal[1], 0.];
                    let v = if h == 0 { quer(u) } else { W };
                    let t = if h == 0 { W } else { quer(u) };
                    check(
                        g.abstand > 0.
                            && g.abstand <= pl.tiefe
                            && g.halb > 0.
                            && w.abs() + d / 2. <= pl.verteilung[1 - h] / 2.,
                        "Stab außerhalb der Lastverteilung",
                    )?;
                    let p = plus(plus(ort(m, k), u, g.abstand), t, w);
                    (plus(p, v, -g.halb), plus(p, v, g.halb), u)
                }
                Zweck::Frei => {
                    let [x, y] = g.anfang;
                    let [l, h] = g.ende;
                    let z = m.dicke / 2. + w;
                    let a = [x, y, z];
                    let b = [l, h, z];
                    (a, b, quer(ein(diff(b, a))))
                }
                _ => unreachable!(),
            };
            let l = len(diff(b, a));
            check(l > d, "Stablänge fehlt")?;
            let u = ein(diff(b, a));
            let mut teile = vec![(a, b, String::new(), true, true)];
            if let Some(s) = &g.ueber {
                check(
                    matches!(g.zweck, Zweck::Zug(_))
                        && s.laenge > 0.
                        && s.sprung.abs() >= d
                        && s.mitte - s.laenge / 2. > g.ende[0]
                        && s.mitte + s.laenge / 2. < l - g.ende[1],
                    "Stoß vollständig zwischen den Zugknoten anordnen, Achssprung mindestens Ø",
                )?;
                let shift = W.map(|x| x * s.sprung / 2.);
                teile = vec![
                    (
                        diff(a, shift),
                        diff(plus(a, u, s.mitte + s.laenge / 2.), shift),
                        "a".into(),
                        true,
                        false,
                    ),
                    (
                        plus(plus(a, u, s.mitte - s.laenge / 2.), shift, 1.),
                        plus(b, shift, 1.),
                        "b".into(),
                        false,
                        true,
                    ),
                ]
            }
            for (a, b, teil, links, rechts) in teile {
                let leer = Haken::default();
                let (mut path, l1, t1) = haken(
                    a,
                    u.map(|x| -x),
                    v,
                    d,
                    if links { &g.haken[0] } else { &leer },
                )?;
                path.reverse();
                let (rest, l2, t2) = haken(b, u, v, d, if rechts { &g.haken[1] } else { &leer })?;
                path.extend(rest);
                let mitte = len(diff(b, a));
                self.stab(
                    &format!("{pos}{teil}"),
                    &name,
                    d,
                    format!("{t1} / {mitte:.2} / {t2}"),
                    path,
                    l1 + mitte + l2,
                    l1 + l2 > 0.,
                )?
            }
        }
        Ok(())
    }
    fn netz(&mut self, n: &Netz, de: bool) -> R<()> {
        let m = self.m;
        let d = n.d;
        check(
            (6. ..=32.).contains(&d)
                && n.s > d
                && n.rand >= d / 2. + m.deckung
                && n.lage >= d
                && n.min > 0.,
            "Netz · Ø, Achsrand, Achsabstand, Lagenversatz und Mindestfläche angeben",
        )?;
        self.out.fehlt(
            da(&n.beleg),
            "9.7 · Mindestbewehrung je Seite und Richtung belegen",
        );
        let min = if de {
            n.min.max(150.).max(0.75 * m.dicke)
        } else {
            n.min
        };
        let [x, y, z, t] = self.d.rand;
        let c = d / 2. + m.deckung;
        for h in 0..2 {
            let (a, b, l, r) = if h == 0 { (x, y, z, t) } else { (z, t, x, y) };
            let breite = r - l - 2. * n.rand;
            check(
                breite > 0. && b - a > 2. * c,
                "Netz passt nicht in den Querschnitt",
            )?;
            let count = (breite / n.s).ceil().max(1.) as usize;
            check(count <= 400, "Netz zu groß")?;
            let s = breite / count as f64;
            let area = fl(d) * 1000. / s;
            self.out.pruefe(
                area >= min && s <= 300f64.min(2. * m.dicke) && n.rand <= s,
                format!(
                    "9.7 · Richtung {} · Mindestfläche, Rand oder Teilung",
                    h + 1
                ),
            );
            self.out.nachweis.push(format!(
                "9.7 · Netz {} beidseits · s = {s:.2} mm, As {area:.1} / min {min:.1} mm²/m",
                h + 1
            ));
            for j in 0..=count {
                let w = l + n.rand + s * j as f64;
                let mut parts = vec![(a + c, b - c)];
                for o in loecher(m) {
                    let [a, b, l, r] = if h == 0 { o } else { [o[2], o[3], o[0], o[1]] };
                    if w > l - c && w < r + c {
                        parts = parts
                            .into_iter()
                            .flat_map(|(x, y)| [(x, y.min(a - c)), (x.max(b + c), y)])
                            .filter(|(x, y)| y > x)
                            .collect()
                    }
                }
                for (i, (a, b)) in parts.into_iter().enumerate() {
                    check(b - a >= d, "Netzrest kürzer als Ø")?;
                    let tief = n.rand + h as f64 * n.lage;
                    for v in [tief, m.dicke - tief] {
                        let p = |k| if h == 0 { [k, w, v] } else { [w, k, v] };
                        self.stab(
                            &format!("N{}-{}-{}", h + 1, j + 1, i + 1),
                            "Netz",
                            d,
                            "gerade".into(),
                            vec![p(a), p(b)],
                            b - a,
                            false,
                        )?
                    }
                }
            }
        }
        self.out.fehlt(false,"Netz · Randverankerung, Aufhängung und Zulagen an Unterbrechungen projektspezifisch abgleichen");
        Ok(())
    }
}
pub(super) fn bauen(m: &Modell, d: &Detail, de: bool, e: &mut Ergebnis) -> R<()> {
    let z = zwecke(m);
    let mut bau = Bau { m, d, out: e };
    for (i, g) in d.positionen.iter().enumerate() {
        check(z.contains(&g.zweck), "Ungültige Stabzuordnung")?;
        bau.gruppe(i, g).map_err(|s| format!("P{} · {s}", i + 1))?
    }
    if let Some(n) = &d.netz {
        bau.netz(n, de)?
    } else {
        e.fehlt(
            m.konsole,
            "Wandträger · Netz auf beiden Seiten nach 9.7 oder abweichende Einstufung nachweisen",
        )
    }
    let mut boxes = vec![];
    let mut meld = vec![];
    let [l, r, b, t] = d.rand;
    let mut budget = 8_000_000usize;
    for (i, s) in e.staebe.iter().enumerate() {
        let lo: Punkt =
            std::array::from_fn(|j| s.achse.iter().map(|p| p[j]).fold(f64::INFINITY, f64::min));
        let hi: Punkt = std::array::from_fn(|j| {
            s.achse
                .iter()
                .map(|p| p[j])
                .fold(f64::NEG_INFINITY, f64::max)
        });
        let radius = s.d / 2. + s.abweichung;
        let c = (lo[0] - l)
            .min(r - hi[0])
            .min(lo[1] - b)
            .min(t - hi[1])
            .min(lo[2])
            .min(m.dicke - hi[2])
            - radius;
        if c + 1e-6 < m.deckung.max(s.d) {
            meld.push(format!("{} Nr.{} · Deckung nur {c:.2} mm", s.pos, i + 1))
        }
        for (j, o) in loecher(m).enumerate() {
            if s.achse
                .windows(2)
                .any(|p| trifft(p[0], p[1], o, radius + m.deckung.max(s.d) - 1e-6))
            {
                meld.push(format!(
                    "{} Nr.{} · Öffnung {} oder Deckungszone",
                    s.pos,
                    i + 1,
                    j + 1
                ))
            }
        }

        for (j, &(a, b)) in boxes.iter().enumerate() {
            let q = &e.staebe[j];
            let rad = radius + q.d / 2. + q.abweichung;
            let frei = d
                .licht
                .max(20.)
                .max(s.d)
                .max(q.d)
                .max(if de && m.korn <= 16. {
                    m.korn
                } else {
                    m.korn + 5.
                });
            let a: Punkt = a;
            let b: Punkt = b;
            if (0..3).any(|k| a[k] - hi[k] > rad + frei || lo[k] - b[k] > rad + frei) {
                continue;
            }
            let mut parallel = false;
            let mut kleinster = f64::INFINITY;
            let mut min = f64::INFINITY;
            for x in s.achse.windows(2) {
                for y in q.achse.windows(2) {
                    budget = budget
                        .checked_sub(1)
                        .ok_or("Zu viele Segmentpaare. Bereich unterteilen.")?;
                    let gap = dist(x[0], x[1], y[0], y[1]) - rad;
                    let gerade = sk(ein(diff(x[1], x[0])), ein(diff(y[1], y[0]))).abs() > 0.99999;
                    let rest = gap - if gerade { frei } else { 0. };
                    if rest < kleinster {
                        kleinster = rest;
                        parallel = gerade;
                        min = gap
                    }
                }
            }
            if min + 1e-6 < if parallel { frei } else { 0. } && meld.len() < 200 {
                meld.push(format!(
                    "{} Nr.{} / {} Nr.{} · licht {min:.2} mm{} ",
                    s.pos,
                    i + 1,
                    q.pos,
                    j + 1,
                    if parallel {
                        format!(" < {frei:.2}")
                    } else {
                        " · Kollision".into()
                    }
                ))
            }
        }
        boxes.push((lo, hi))
    }
    for s in meld {
        e.pruefe(false, s)
    }
    Ok(())
}
pub(super) fn grenzen(m: &Modell, d: &Detail, e: &mut Ergebnis) -> R<()> {
    let [l, r, b, t] = d.rand;
    check(
        d.rand.iter().all(|v| v.abs() < 1e7) && l < r && b < t,
        "Außenmaße von links unten nach rechts oben angeben",
    )?;
    for (i, &[x, y]) in d.knoten.iter().enumerate() {
        let [a, h, _] = ort(m, i);
        check(
            x > 0. && y > 0.,
            &format!("K{} · wirksame Knotenabmessungen fehlen", i + 1),
        )?;
        e.pruefe(
            a - x / 2. >= l
                && a + x / 2. <= r
                && h - y / 2. >= b
                && h + y / 2. <= t
                && !loecher(m).any(|o| {
                    a + x / 2. > o[0] && a - x / 2. < o[1] && h + y / 2. > o[2] && h - y / 2. < o[3]
                }),
            format!("K{} · Knoten außerhalb oder in Öffnung", i + 1),
        )
    }
    for (i, s) in m.staebe.iter().enumerate() {
        let a = ort(m, s.a);
        let b = ort(m, s.b);
        let v = quer(ein(diff(b, a)));
        let breite = if s.zug { s.d } else { s.ausbreitung };
        for p in [a, b] {
            for f in [-0.5, 0.5] {
                let [x, y, _] = plus(p, v, f * breite);
                e.pruefe(
                    x >= l && x <= r && y >= d.rand[2] && y <= t,
                    format!("Stab {} · wirksame Breite außerhalb", i + 1),
                )
            }
        }
    }
    Ok(())
}
