use super::*;
const EPS: f64 = 1e-7;
fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1]]
}
fn plus(a: P, b: P) -> P {
    [a[0] + b[0], a[1] + b[1]]
}
fn mul(p: P, t: f64) -> P {
    [p[0] * t, p[1] * t]
}
fn cross(a: P, b: P) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}
fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
pub(super) fn dist(a: P, b: P) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
fn kanten(r: &[P]) -> impl Iterator<Item = (P, P)> + '_ {
    r.iter().copied().zip(r.iter().copied().cycle().skip(1))
}
fn ab(p: P, a: P, b: P) -> f64 {
    let t = sub(b, a);
    dist(
        p,
        plus(a, mul(t, (dot(sub(p, a), t) / dot(t, t)).clamp(0., 1.))),
    )
}
fn innen(p: P, r: &[P]) -> bool {
    kanten(r)
        .filter(|&(a, b)| {
            (a[1] > p[1]) != (b[1] > p[1])
                && p[0] < a[0] + (p[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1])
        })
        .count()
        % 2
        == 1
}
fn trifft(a: P, b: P, c: P, d: P) -> bool {
    let t = sub(b, a);
    let u = sub(d, c);
    (cross(t, sub(c, a)) * cross(t, sub(d, a)) < 0.
        && cross(u, sub(a, c)) * cross(u, sub(b, c)) < 0.)
        || ab(a, c, d)
            .min(ab(b, c, d))
            .min(ab(c, a, b))
            .min(ab(d, a, b))
            < EPS
}
pub(super) fn pruefe_ringe(r: &[Vec<P>]) -> R<()> {
    ok(
        !r.is_empty() && r.iter().map(Vec::len).sum::<usize>() <= 1500,
        "Plattenkontur fehlt oder zu komplex.",
    )?;
    for (j, l) in r.iter().enumerate() {
        ok(
            l.len() >= 3
                && l.iter().flatten().all(|x| x.abs() < 1e8)
                && kanten(l).all(|(a, b)| dist(a, b) > EPS),
            "Ungültige Konturpunkte.",
        )?;
        for (i, (a, b)) in kanten(l).enumerate() {
            ok(
                !kanten(l)
                    .enumerate()
                    .skip(i + 2)
                    .any(|(m, (c, d))| !(i == 0 && m + 1 == l.len()) && trifft(a, b, c, d))
                    && !r[..j]
                        .iter()
                        .any(|q| kanten(q).any(|(c, d)| trifft(a, b, c, d))),
                "Konturen schneiden oder berühren sich.",
            )?;
        }
        if j > 0 {
            ok(
                innen(l[0], &r[0]) && !r[1..j].iter().any(|q| innen(l[0], q) || innen(q[0], l)),
                "Aussparung außerhalb oder verschachtelt.",
            )?;
        }
    }
    Ok(())
}
fn flaeche(r: &[P]) -> f64 {
    kanten(r).map(|(a, b)| cross(a, b)).sum::<f64>().abs() / 2.
}
// Polygonales Loch gegen konvexen Rundschnitt schneiden.
fn anteil(r: &[P], poly: &[P]) -> f64 {
    let mut q = r.to_vec();
    for (a, b) in kanten(poly) {
        if q.is_empty() {
            break;
        }
        let mut out = vec![];
        for (p, t) in kanten(&q) {
            let h = cross(sub(b, a), sub(p, a));
            let k = cross(sub(b, a), sub(t, a));
            if h >= 0. {
                out.push(p)
            }
            if (h >= 0.) != (k >= 0.) {
                out.push(plus(p, mul(sub(t, p), h / (h - k))))
            }
        }
        q = out;
    }
    flaeche(&q)
}
pub(super) struct Gebiet {
    pub(super) ringe: Vec<Vec<P>>,
    basis: P,
    r: f64,
    d: f64,
    schatten: Vec<(f64, f64)>,
    nah: Vec<f64>,
}
pub(super) struct Schnitt {
    pub(super) u: f64,
    pub(super) brutto: f64,
    pub(super) area: f64,
    pub(super) rang: usize,
    pub(super) wx: f64,
    pub(super) wy: f64,
    pub(super) teile: Vec<[P; 2]>,
}
fn winkel(p: P) -> f64 {
    p[1].atan2(p[0]).rem_euclid(TAU)
}
fn ray(a: f64) -> P {
    [a.cos(), a.sin()]
}
impl Gebiet {
    pub(super) fn neu(k: &Kontext, s: &Stuetze, d: f64) -> R<Self> {
        let ringe: Vec<Vec<P>> = k
            .ringe_mm
            .iter()
            .map(|r| r.iter().map(|&p| sub(p, [s.x, s.y])).collect())
            .collect();
        ok(
            innen([0.; 2], &ringe[0]) && !ringe[1..].iter().any(|q| innen([0.; 2], q)),
            "Stützenachse liegt nicht im Beton.",
        )?;
        let mut g = Self {
            ringe,
            basis: if s.rund() { [0.; 2] } else { s.halb() },
            r: if s.rund() { s.cx / 2. } else { 0. },
            d,
            schatten: vec![],
            nah: vec![],
        };
        for (i, q) in g.ringe.iter().enumerate() {
            let h = kanten(q)
                .map(|(a, b)| g.nahe(a, b))
                .fold(f64::INFINITY, f64::min);
            ok(
                if i == 0 { h >= -EPS } else { h > EPS },
                "Stützenkopf überschneidet Plattenrand oder Loch.",
            )?;
            if i == 0 {
                continue;
            }
            g.nah.push(h);
            let mut w: Vec<_> = q.iter().copied().map(winkel).collect();
            w.sort_by(f64::total_cmp);
            let (mut start, mut gap) = (0., 0.);
            for (a, b) in w.iter().zip(w.iter().cycle().skip(1)) {
                let diff = (b - a).rem_euclid(TAU);
                if diff > gap {
                    start = *b;
                    gap = diff
                }
            }
            ok(
                gap > PI || h > 6. * d,
                "Öffnung umgreift Stütze. Separates Tragmodell erforderlich.",
            )?;
            // Ersatzbreite nach Bild 6.14, konservative einhüllende Projektion.
            let mitte = start + (TAU - gap) / 2.;
            let v = ray(mitte);
            let vorne = q.iter().map(|&x| dot(x, v)).fold(f64::INFINITY, f64::min);
            let hinten = q
                .iter()
                .map(|&x| dot(x, v))
                .fold(f64::NEG_INFINITY, f64::max);
            let breite = 2. * q.iter().map(|&x| cross(x, v).abs()).fold(0., f64::max);
            let ersatz = breite.max((breite * (hinten - vorne)).sqrt());
            let delta = ((TAU - gap) / 2.).max((ersatz / 2.).atan2(vorne));
            g.schatten.push((mitte - delta, 2. * delta));
        }
        Ok(g)
    }
    fn nahe(&self, a: P, b: P) -> f64 {
        if self.r > 0. {
            return ab([0.; 2], a, b) - self.r;
        }
        let f = |p: P| (p[0].abs() - self.basis[0]).max(p[1].abs() - self.basis[1]);
        let t = sub(b, a);
        let mut m = f(a).min(f(b));
        for j in 0..2 {
            for sign in [-1., 1.] {
                if t[j].abs() > EPS {
                    let p = plus(
                        a,
                        mul(t, ((sign * self.basis[j] - a[j]) / t[j]).clamp(0., 1.)),
                    );
                    m = m.min(f(p));
                }
                let den = t[0] - sign * t[1];
                if den.abs() > EPS {
                    let u = ((self.basis[0] - self.basis[1]) * (if j == 0 { 1. } else { -1. })
                        - a[0]
                        + sign * a[1])
                        / den;
                    m = m.min(f(plus(a, mul(t, u.clamp(0., 1.)))));
                }
            }
        }
        m
    }
    pub(super) fn abstand(&self, p: P) -> f64 {
        self.ringe
            .iter()
            .flat_map(|q| kanten(q))
            .map(|(a, b)| ab(p, a, b))
            .fold(f64::INFINITY, f64::min)
    }
    pub(super) fn kopf(&self) -> Vec<P> {
        self.pfad(0., [None; 4]).0
    }
    // Richtungen +x,+y,-x,-y. Freie Seiten werden bis zur realen Kante verlängert.
    fn pfad(&self, r: f64, rand: [Option<f64>; 4]) -> (Vec<P>, Vec<[P; 2]>) {
        let radius = r + self.r;
        let mut poly = vec![];
        let mut teile = vec![];
        let achse = |i: usize| ray(i as f64 * PI / 2.);
        for i in 0..4 {
            let j = (i + 1) % 4;
            let l = (i + 3) % 4;
            let e = |m: usize| mul(achse(m), rand[m].unwrap_or(self.basis[m % 2]));
            let p = plus(e(i), e(j));
            if rand[i].is_none() {
                let x = mul(achse(i), self.basis[i % 2] + radius);
                let a = plus(x, e(l));
                let b = plus(x, e(j));
                poly.push(a);
                if dist(a, b) > EPS {
                    teile.push([a, b]);
                    poly.push(b)
                }
                if rand[j].is_none() && radius > 0. {
                    let mut prev = b;
                    for n in 1..=64 {
                        let q = plus(p, mul(ray((i as f64 + n as f64 / 64.) * PI / 2.), radius));
                        teile.push([prev, q]);
                        poly.push(q);
                        prev = q;
                    }
                }
            } else if rand[j].is_some() {
                poly.push(p)
            }
        }
        (poly, teile)
    }
    pub(super) fn schnitt(&self, r: f64) -> R<Schnitt> {
        let mut grenzen = [None; 4];
        let mut spann = [[0.; 2]; 4];
        for (a, b) in kanten(&self.ringe[0]) {
            let grenze = r.max(2. * self.d);
            let reichweite = 2. * (self.basis[0] + self.basis[1]) + PI * grenze + 2. * self.r;
            if self.nahe(a, b) > reichweite + EPS {
                continue;
            }
            if self.nahe(a, b) > r + EPS && (a[0] - b[0]).abs() >= EPS && (a[1] - b[1]).abs() >= EPS
            {
                return Err(
                    "Schräger Rand im möglichen Einzugsbereich. Separates Randmodell erforderlich."
                        .into(),
                );
            }
            let j = if (a[0] - b[0]).abs() < EPS {
                0
            } else if (a[1] - b[1]).abs() < EPS {
                1
            } else {
                return Err(
                    "Schräger freier Rand im Prüfbereich. Gesonderten Randrundschnitt führen."
                        .into(),
                );
            };
            let id = j + if a[j] < 0. { 2 } else { 0 };
            let z = 1 - j;
            if a[j].abs()
                > self.basis[j]
                    + self.r
                    + (self.basis[z] + PI * (grenze + self.r) / 2.).max(grenze)
                    + EPS
            {
                continue;
            }
            ok(
                a[j].abs() + EPS >= self.basis[j] + self.r
                    && a[z].min(b[z]) <= EPS
                    && a[z].max(b[z]) >= -EPS
                    && grenzen[id].is_none(),
                "Versprung oder einspringende Ecke im Prüfbereich.",
            )?;
            spann[id] = [a[z].min(b[z]), a[z].max(b[z])];
            grenzen[id] = Some(a[j].abs());
        }
        ok(
            (0..2).all(|i| grenzen[i].is_none() || grenzen[i + 2].is_none()),
            "Gegenüberliegende freie Ränder im Durchstanzbereich.",
        )?;
        let mut best: Option<Schnitt> = None;
        let mask =
            grenzen
                .iter()
                .enumerate()
                .fold(0usize, |x, (i, g)| if g.is_some() { x | 1 << i } else { x });
        for m in 0usize..16 {
            if m & mask != m
                || (0..4).any(|i| {
                    m & (1 << i) == 0
                        && grenzen[i].is_some_and(|x| x + EPS < self.basis[i % 2] + self.r + r)
                })
            {
                continue;
            }
            let rand = std::array::from_fn(|i| if m & (1 << i) == 0 { None } else { grenzen[i] });
            let (poly, abschnitte) = self.pfad(r, rand);
            for i in 0..4 {
                if rand[i].is_some() {
                    let z = 1 - i % 2;
                    ok(
                        poly.iter()
                            .all(|p| p[z] >= spann[i][0] - EPS && p[z] <= spann[i][1] + EPS),
                        "Rand endet vor dem Schnitt. Gesonderte Eckgeometrie prüfen.",
                    )?;
                }
            }
            let mut area = flaeche(&poly);
            let mut keile = vec![];
            for (i, q) in self.ringe[1..].iter().enumerate() {
                if self.nah[i] <= r + EPS {
                    area -= anteil(q, &poly);
                }
                if self.nah[i] <= r.max(6. * self.d) + EPS {
                    ok(
                        self.schatten[i].1 < PI,
                        "Umschließende Öffnung im Außenumfang.",
                    )?;
                    keile.push(self.schatten[i]);
                }
            }
            let mut brutto = 0.;
            let mut teile = vec![];
            for [a, b] in abschnitte {
                let t = sub(b, a);
                brutto += dist(a, b);
                let mut teil = vec![0., 1.];
                for &(w, z) in &keile {
                    for v in [ray(w), ray(w + z)] {
                        let x = cross(v, a) / cross(t, v);
                        if x > 0. && x < 1. {
                            teil.push(x)
                        }
                    }
                }
                teil.sort_by(f64::total_cmp);
                for pair in teil.windows(2) {
                    let p = plus(a, mul(t, pair[0]));
                    let q = plus(a, mul(t, pair[1]));
                    let phi = winkel(plus(p, q));
                    if dist(p, q) > EPS
                        && !keile.iter().any(|&(w, z)| (phi - w).rem_euclid(TAU) <= z)
                    {
                        teile.push([p, q]);
                    }
                }
            }
            let u = teile.iter().map(|&[a, b]| dist(a, b)).sum::<f64>();
            let w = |j: usize| {
                let center = teile
                    .iter()
                    .map(|&[a, b]| dist(a, b) * (a[j] + b[j]) / 2.)
                    .sum::<f64>()
                    / u;
                teile
                    .iter()
                    .map(|&[a, b]| {
                        let x = a[j] - center;
                        let y = b[j] - center;
                        dist(a, b)
                            * if x * y < 0. {
                                (x * x + y * y) / (2. * (x - y).abs())
                            } else {
                                (x.abs() + y.abs()) / 2.
                            }
                    })
                    .sum::<f64>()
            };
            if best.as_ref().is_none_or(|b| u < b.u) {
                best = Some(Schnitt {
                    u,
                    brutto,
                    area: area * 1e-6,
                    rang: m.count_ones() as usize,
                    wx: w(1),
                    wy: w(0),
                    teile,
                });
            }
        }
        let b = best.ok_or("Kein auswertbarer Rundschnitt.")?;
        ok(
            b.u > EPS && b.wx > EPS && b.wy > EPS && b.area > 0.,
            "Wirksamer Rundschnitt durch Aussparungen entfallen.",
        )?;
        Ok(b)
    }
}

impl Schnitt {
    pub(super) fn verteilen(&self, n: usize) -> R<(Vec<P>, f64)> {
        let mut wege: Vec<Vec<[P; 2]>> = vec![];
        for &[a, b] in &self.teile {
            if wege
                .last()
                .is_none_or(|v| dist(v.last().unwrap()[1], a) > EPS)
            {
                wege.push(vec![])
            }
            wege.last_mut().unwrap().push([a, b]);
        }
        if wege.len() > 1 && dist(wege[0][0][0], wege.last().unwrap().last().unwrap()[1]) < EPS {
            let anfang = wege.remove(0);
            wege.last_mut().unwrap().extend(anfang);
        }
        ok(
            n >= wege.len(),
            "Mindestens ein Schenkel pro wirksamem Abschnitt.",
        )?;
        let len: Vec<f64> = wege
            .iter()
            .map(|w| w.iter().map(|&[a, b]| dist(a, b)).sum())
            .collect();
        let mut zahlen = vec![1usize; wege.len()];
        for _ in wege.len()..n {
            let mut i = 0;
            for j in 1..wege.len() {
                if len[j] / zahlen[j] as f64 > len[i] / zahlen[i] as f64 {
                    i = j
                }
            }
            zahlen[i] += 1;
        }
        let mut punkte = vec![];
        let mut max: f64 = 0.;
        for (i, w) in wege.iter().enumerate() {
            let st = len[i] / zahlen[i] as f64;
            max = max.max(st);
            for j in 0..zahlen[i] {
                let mut x = (j as f64 + 0.5) * st;
                for &[a, b] in w {
                    let l = dist(a, b);
                    if x <= l {
                        punkte.push(plus(a, mul(sub(b, a), x / l)));
                        break;
                    }
                    x -= l;
                }
            }
        }
        ok(
            punkte.len() == n,
            "Schenkelverteilung numerisch nicht auflösbar.",
        )?;
        Ok((punkte, max))
    }
}
