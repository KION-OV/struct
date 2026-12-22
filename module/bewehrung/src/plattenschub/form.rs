use super::*;
fn ort(a: Punkt, z: f64) -> Ort {
    [a[0], a[1], z]
}
fn bereich(v: &[Ort]) -> [Ort; 2] {
    [
        std::array::from_fn(|j| v.iter().map(|p| p[j]).fold(f64::INFINITY, f64::min)),
        std::array::from_fn(|j| v.iter().map(|p| p[j]).fold(f64::NEG_INFINITY, f64::max)),
    ]
}
struct Hindernis {
    nr: usize,
    d: f64,
    achse: Vec<Ort>,
    boxen: [Ort; 2],
}
impl Hindernis {
    fn neu(nr: usize, d: f64, achse: Vec<Ort>) -> Self {
        Self {
            nr,
            d,
            boxen: bereich(&achse),
            achse,
        }
    }
}
fn pruefen(
    achse: &[Ort],
    phi: f64,
    deckung: f64,
    ringe: &[Vec<Punkt>],
    alt: &[Hindernis],
    rest: &mut usize,
) -> R<()> {
    let [a, b] = bereich(achse);
    let ab = phi / 2. + deckung + 0.05;
    let u = [a[0], a[1]];
    let v = [b[0], b[1]];
    check(
        geometrie::beton(ringe, u)
            && geometrie::beton(ringe, v)
            && ringe.iter().all(|r| {
                r.iter()
                    .zip(r.iter().cycle().skip(1))
                    .all(|(&c, &d)| geometrie::distanz_rand(u, v, c, d) >= ab)
            }),
        "Plattenrand oder Aussparung einschließlich Deckung getroffen",
    )?;
    for q in alt {
        let [lo, hi] = q.boxen;
        let grenze = (phi + q.d) / 2. + 0.10;
        if (0..3).any(|j| a[j] > hi[j] + grenze || b[j] < lo[j] - grenze) {
            continue;
        }
        for x in achse.windows(2) {
            for y in q.achse.windows(2) {
                *rest = rest
                    .checked_sub(1)
                    .ok_or("Zu viele Kollisionspaare · Zone teilen")?;
                let dist = randstahl::dist(x[0], x[1], y[0], y[1]);
                if dist < grenze - 1e-6 {
                    return Err(format!(
                        "Konflikt mit P{} · licht {:.2} mm, Sehnenreserve 0,10 mm",
                        q.nr,
                        dist - (phi + q.d) / 2.
                    ));
                }
            }
        }
    }
    Ok(())
}
fn z(m: &Modell, i: usize) -> f64 {
    let a = m.f.dicke_mm / 2. - m.lagen[i][2];
    if i < 2 {
        -a
    } else {
        a
    }
}
fn pfad(zone: &Zone, x: f64, u: f64, w: f64, unten: f64, oben: f64) -> (Vec<Ort>, f64) {
    let r = (zone.d + zone.rolle) / 2.;
    let mut v = vec![];
    let p = |y: f64, z: f64| {
        let h = if zone.oben { z } else { -z };
        if zone.y {
            [y, x, h]
        } else {
            [x, y, h]
        }
    };
    let (a, b) = if zone.oben {
        (unten, oben)
    } else {
        (-oben, -unten)
    };
    v.push(p(u + r, b - zone.haken));
    for (y, h, start, ende) in [
        (u, b, 0., PI),
        (u, a, PI, 1.5 * PI),
        (w, a, 1.5 * PI, 2. * PI),
        (w, b, 0., PI),
    ] {
        let n = ((ende - start) * (r / 0.32).sqrt()).ceil() as usize;
        for i in 0..=n {
            let (s, c) = (start + (ende - start) * i as f64 / n as f64).sin_cos();
            v.push(p(y + r * c, h + r * s))
        }
    }
    v.push(p(w - r, b - zone.haken));
    (v, 2. * zone.haken + 2. * (b - a) + w - u + 3. * PI * r)
}
pub(super) fn bauen(
    m: &Modell,
    p: &geometrie::Verlegung,
    rand: Option<&randstahl::Ergebnis>,
    e: &mut Ergebnis,
) -> R<()> {
    let f = m.f;
    let h = f.dicke_mm;
    let v = m.v;
    let mindest = v.at.as_ref().map_or(200., |a| a.hmin);
    check(
        h >= mindest,
        "Mindestdicke der Vollplatte für Bügel nicht erreicht",
    )?;
    let mut alt: Vec<_> = p
        .staebe
        .iter()
        .map(|s| {
            Hindernis::neu(
                s.pos,
                s.d,
                vec![ort(s.a, z(m, s.lage)), ort(s.b, z(m, s.lage))],
            )
        })
        .collect();
    if let Some(q) = rand {
        for s in &q.staebe {
            alt.push(Hindernis::neu(s.pos, s.d, s.lokal_mm.clone()))
        }
    }
    let mut pos = alt.iter().map(|q| q.nr).max().unwrap_or(0);
    let mut rest = 12_000_000;
    let mut namen = BTreeSet::new();

    let soll = f.eingabe.schubdeckung();
    let mut anzahl = 0;
    for q in &v.zonen {
        let j = usize::from(q.y);
        let k = 1 - j;
        check(
            da(&q.name)
                && namen.insert(&q.name)
                && da(&q.beleg)
                && (6. ..=16.).contains(&q.d)
                && q.rolle_min >= 4. * q.d
                && q.rolle >= q.rolle_min
                && q.rolle <= h
                && q.haken_min >= (5. * q.d).max(50.)
                && q.haken >= q.haken_min
                && (1..=1000).contains(&q.n)
                && (1..=1000).contains(&q.paare)
                && q.s >= q.d + 20.
                && q.s <= h
                && q.start.abs() < 1e7
                && q.quer.abs() < 1e7,
            "Zone, Beleg, Biegerolle, Haken, Anzahl und Raster prüfen",
        )?;
        anzahl += q.n * q.paare;
        check(
            anzahl <= 3000 && anzahl * (alt.len() + anzahl) < 18_000_000,
            "Zu viele Bügel für die räumliche Prüfung",
        )?;
        let r = (q.rolle + q.d) / 2.;
        let unten = z(m, j);
        let oben = z(m, j + 2);
        let hoehe = oben - unten;
        let platz = f.eingabe.groesstkorn() + 5.;
        check(
            h / 2. - oben >= r + q.d / 2. + soll && h / 2. + unten >= r + q.d / 2. + soll,
            "Deckung am Bügelbogen fehlt. Längslagen nach innen verlegen und erneut bemessen",
        )?;
        check(
            hoehe - q.haken >= platz.max(20.) + q.d,
            "Hakenschenkel reicht in die gegenüberliegende Bewehrung",
        )?;
        let s = p.abstand_mm[j].ok_or("Grundraster fehlt")?;
        check(
            p.abstand_mm[j + 2].is_some_and(|a| (a - s).abs() < 1e-5)
                && s - 2. * r - q.d >= platz.max(20.),
            "Obere und untere Stäbe benötigen gleiches Raster und Platz für die Haken",
        )?;
        let quer: Vec<_> = p
            .staebe
            .iter()
            .filter(|a| a.lage == j)
            .map(|a| a.a[k])
            .collect();
        let erste = quer
            .into_iter()
            .min_by(|a, b| (a - q.quer).abs().total_cmp(&(b - q.quer).abs()))
            .ok_or("Bezugsstab fehlt")?;
        check(
            (erste - q.quer).abs() <= s / 2.,
            "Startachse außerhalb des Stabfelds",
        )?;
        let xy = |x, y| if q.y { [y, x] } else { [x, y] };
        let feld = [
            xy(q.start - q.s / 2., erste - s / 2.),
            xy(
                q.start + (q.n as f64 - 0.5) * q.s,
                erste + (2. * q.paare as f64 - 0.5) * s,
            ),
        ];
        check(
            !e.details.iter().any(|d| {
                (0..2).all(|a| d.feld[0][a] < feld[1][a] - 1e-6 && d.feld[1][a] > feld[0][a] + 1e-6)
            }),
            "Bügelzonen überlappen · gemeinsame Schenkel werden nicht mehrfach gezählt",
        )?;
        let mut kg = 0.;
        pos += 1;
        let mut bindung = BTreeSet::new();
        for i in 0..q.n {
            let x = q.start + q.s * i as f64;
            for t in 0..q.paare {
                let u = erste + 2. * t as f64 * s;
                let w = u + s;
                for y in [u, w] {
                    for idx in [j, j + 2] {
                        let a = p
                            .staebe
                            .iter()
                            .find(|a| {
                                a.lage == idx
                                    && (a.a[k] - y).abs() < 1e-4
                                    && a.a[j].min(a.b[j]) <= x - q.d / 2.
                                    && a.a[j].max(a.b[j]) >= x + q.d / 2.
                            })
                            .ok_or_else(|| {
                                format!(
                                    "{} · kein durchgehender Haltestab an {:.2}/{:.2} in Lage {}",
                                    q.name,
                                    x,
                                    y,
                                    idx + 1
                                )
                            })?;
                        bindung.insert(a.pos);
                    }
                }
                let (lokal_mm, mm) = pfad(q, x, u, w, unten, oben);
                check(
                    f.lagerlaenge_mm.is_none_or(|a| mm <= a as f64),
                    "Bügellänge über Liefergrenze",
                )?;
                pruefen(&lokal_mm, q.d, soll, &e.ringe, &alt, &mut rest)
                    .map_err(|a| format!("{} · Reihe {}, Paar {} · {a}", q.name, i + 1, t + 1))?;
                let punkte_m = lokal_mm
                    .iter()
                    .map(|p| f.global([p[0], p[1]], p[2]))
                    .collect();
                let masse = mm * fl(q.d) * f.dichte * 1e-9;
                kg += masse;
                alt.push(Hindernis::neu(pos, q.d, lokal_mm.clone()));
                e.staebe.push(Buegel {
                    pos,
                    d: q.d,
                    mm,
                    kg: masse,
                    lokal_mm,
                    punkte_m,
                    form: format!(
                        "U · 2×90° + 2×180° · Haken {} · Breite Achse {:.1}",
                        if q.oben { "oben" } else { "unten" },
                        s + 2. * r
                    ),
                    bezug: format!("{} R{} P{}", q.name, i + 1, t + 1),
                    rolle_mm: Some(q.rolle),
                    schenkel_mm: Some(q.haken),
                    achshoehe_mm: Some(hoehe + 2. * r),
                    lbd_mm: q.haken_min,
                })
            }
        }
        e.kg += kg;
        let st = (s + 2. * r).max(s - 2. * r);
        e.details.push(Detail {
            zone: q.name.clone(),
            pos,
            feld,
            anzahl: q.n * q.paare,
            y: q.y,
            sl: q.s,
            st,
            asw: fl(q.d) * 1e6 / (s * q.s),
            kg,
            bindung: format!(
                "Grundpositionen {} · {}",
                bindung
                    .iter()
                    .map(|n| n.to_string())
                    .collect::<Vec<_>>()
                    .join(", "),
                q.beleg
            ),
        })
    }
    e.offen.push("8.5 · Haltestäbe geometrisch umfasst. Biegedruck, Hakenbeleg, Einbaureihenfolge und ggf. Durchstanzbewehrung koordinieren".into());
    Ok(())
}
