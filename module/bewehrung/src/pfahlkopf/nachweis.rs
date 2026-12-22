use super::*;
mod kopf;
pub(super) mod netz;
impl Pruefung {
    fn test(&mut self, l: String, wert: f64, grenze: f64) {
        let eta = if grenze > 0. { wert / grenze } else { 1e9 };
        if eta > self.eta {
            self.eta = eta;
            self.leitend = l.clone()
        }
        self.zeilen
            .push(format!("{l} · {wert:.3} / {grenze:.3} · η {eta:.4}"))
    }
}
fn band(p: &Platte, e: &Ergebnis, f: &Fall, t: &mut Pruefung) -> R<()> {
    let d = &p.detail;
    let k = &p.kern;
    let mut seg = vec![Vec::<(f64, f64)>::new(); e.pos.len()];
    let mut lb = vec![f64::INFINITY; e.pos.len()];
    let mut lasten = vec![];
    let h = k.masse[2];
    let mut spannung = 0f64;
    let mut pos = String::new();
    let mut spalt: BTreeMap<(i64, i64, i64), f64> = BTreeMap::new();
    let mut knoten = BTreeMap::new();
    let key = |a: Punkt| {
        (
            (a[0] * 1000.).round() as i64,
            (a[1] * 1000.).round() as i64,
            (a[2] * 1000.).round() as i64,
        )
    };
    let mut minimum = 90_f64;
    for q in &t.staebe {
        let l = len(diff(q.b, q.a));
        if q.n < 0. {
            let sigma = -1000. * q.n / (d.strebenbreite * d.strebenhoehe);
            if sigma > spannung {
                spannung = sigma;
                pos = format!("von {} nach {}", ort(q.a), ort(q.b))
            }
            for a in [q.a, q.b] {
                *knoten.entry(key(a)).or_insert(0.) -= q.n;
                *spalt.entry(key(a)).or_insert(0.) -= q.n * d.spalt;
            }
            if (q.b[2] - q.a[2]).abs() > 1. {
                let winkel = ((q.b[2] - q.a[2]).abs() / l).min(1.).asin().to_degrees();
                if winkel < d.winkel {
                    t.zeilen
                        .push(format!("Druckstrebe unter Mindestwinkel · {winkel:.2}°"));
                    minimum = minimum.min(winkel)
                }
            }
        } else if (q.b[2] - q.a[2]).abs() < 1e-6 {
            lasten.push((q.a, q.b, q.n, false))
        }
    }
    if minimum < d.winkel {
        t.test("Strebenwinkel ° min / ist".into(), d.winkel, minimum)
    }
    let fcd = d.fcd() * d.nu;
    if f.art == "ULS_STR" {
        t.test(
            format!("6.5.2 · höchste Strebenpressung MPa {pos}"),
            spannung,
            d.strebe * fcd,
        );
        for ((x, y, z), kraft) in knoten {
            t.test(
                format!(
                    "6.5.4 · konservative Knotensumme bei {}/{}/{} MPa",
                    x / 1000,
                    y / 1000,
                    z / 1000
                ),
                kraft * 1000. / (d.strebenbreite * d.strebenhoehe),
                d.knoten * fcd,
            )
        }
    }
    for ((x, y, z), v) in spalt {
        let a = [x as f64 / 1000., y as f64 / 1000., z as f64 / 1000.];
        for j in 0..2 {
            let mut start = a;
            let mut ende = a;
            start[j] -= d.strebenbreite / 2.;
            ende[j] += d.strebenbreite / 2.;
            lasten.push((start, ende, v, true))
        }
    }
    let mut abschnitt = 0.;
    for (a, b, n, extra) in lasten {
        let j = usize::from((a[1] - b[1]).abs() > (a[0] - b[0]).abs());
        let y = a[1 - j];
        let oben = a[2] > h / 2.;
        let mut start = a[j].min(b[j]);
        let mut ende = a[j].max(b[j]);
        for o in &k.punkte {
            if !o.pfahl {
                continue;
            }
            let c = &d.anschluss[&o.id];
            let r = o.d / 2. + c.toleranz;
            if (o.xy[1 - j] - y).abs() <= r && (start - o.xy[j]).abs() <= r {
                start = start.min(o.xy[j] - r)
            }
            if (o.xy[1 - j] - y).abs() <= r && (ende - o.xy[j]).abs() <= r {
                ende = ende.max(o.xy[j] + r)
            }
        }
        let mut nutz = vec![];
        let mut flaeche = 0.;
        for (i, r) in e.pos.iter().enumerate() {
            if let Some(idx) = r.lage {
                let l = &d.lagen[idx];
                if l.zusatz == extra
                    && (extra || l.oben == oben)
                    && usize::from(l.y) == j
                    && (r.a[1 - j] - y).abs() <= d.band / 2.
                    && r.a[j] < start
                    && r.b[j] > ende
                {
                    nutz.push(i);
                    flaeche += fl(r.d);
                    lb[i] = lb[i].min(start - r.a[j]).min(r.b[j] - ende);
                }
            }
        }
        if nutz.is_empty() {
            return Err(format!(
                "{} · kein durchlaufender Stahl um {} bis {} · {}",
                f.name,
                ort(a),
                ort(b),
                if extra { "Spaltzug" } else { "Zugband" }
            ));
        }
        let s = n * 1000. / flaeche;
        for i in nutz {
            seg[i].push((start, s));
            seg[i].push((ende, -s))
        }
        if !extra || n > abschnitt {
            t.zeilen.push(format!(
                "{} {} → {} · {:.2} kN · erforderlich {:.1} / zugeordnet {flaeche:.1} mm²",
                if extra { "Spaltzug" } else { "Zugband" },
                ort(a),
                ort(b),
                n,
                n * 1000.
                    / if f.art == "ULS_STR" {
                        d.fyd()
                    } else {
                        d.grenze
                    }
            ));
            if extra {
                abschnitt = n
            }
        }
    }
    let mut max = [0.; 2];
    let mut wer = ["", ""];
    let mut anker = 0.;
    let mut wer_a = "";
    for (i, events) in seg.iter_mut().enumerate() {
        if events.is_empty() {
            continue;
        }
        events.sort_by(|x, y| x.0.total_cmp(&y.0).then(y.1.total_cmp(&x.1)));
        let mut s = 0.;
        let mut peak = 0f64;
        for (_, v) in events {
            s += *v;
            peak = peak.max(s)
        }
        let a = &e.pos[i];
        let idx = usize::from(d.lagen[a.lage.unwrap()].zusatz);
        if peak > max[idx] {
            max[idx] = peak;
            wer[idx] = &a.nr
        }
        let eta = d.lb(a.d, peak) / lb[i];
        if eta > anker {
            anker = eta;
            wer_a = &a.nr
        }
    }
    for i in 0..2 {
        t.test(
            format!(
                "{} · {} · überlagerte σs MPa",
                ["Zugband", "Spaltzug"][i],
                wer[i]
            ),
            max[i],
            if f.art == "ULS_STR" {
                d.fyd()
            } else {
                d.grenze
            },
        )
    }
    if f.art == "ULS_STR" {
        t.test(
            format!("{} · 8.4 / 9.8.1 · Verankerung lb erf / vorh", wer_a),
            anker,
            1.,
        )
    }
    Ok(())
}
fn ort(p: Punkt) -> String {
    format!("{:.1}/{:.1}/{:.1}", p[0], p[1], p[2])
}
pub(super) fn rechnen(p: &Platte, e: &mut Ergebnis) -> R<()> {
    let d = &p.detail;
    e.bericht.push(format!("fcd {:.3} MPa · fyd {:.3} MPa · fbd {:.3} MPa · Ebenen {:.1} / {:.1} mm ab UK · Band {:.1} mm · A Druckfeld {:.0} mm²",d.fcd(),d.fyd(),d.fbd,d.ebenen[0],p.kern.masse[2]-d.ebenen[1],d.band,d.strebenbreite*d.strebenhoehe));
    for f in &p.kern.faelle {
        let mut t = Pruefung {
            name: f.name.clone(),
            art: f.art.clone(),
            ..Default::default()
        };
        t.zeilen.push(format!(
            "{} · Eigengewicht {:.2} kN · Zusatz {:.2} kN",
            f.beleg, f.gewicht, f.zusatz
        ));
        if p.quelle.is_some() {
            t.zeilen.push(format!(
                "STRUCT · η {:.3} · max |w| {:.3} mm",
                f.eta, f.setzung
            ))
        }
        netz::loesen(p, f, &mut t)?;
        band(p, e, f, &mut t)?;
        kopf::pruefen(p, e, f, &mut t)?;
        if t.eta > 1. + 1e-8 {
            e.offen(format!(
                "Überschreitung {} · {} · η {:.3}",
                f.name, t.leitend, t.eta
            ))
        }
        e.faelle.push(t)
    }
    for art in ["SLS_CHAR", "SLS_QP", "SLS_FREQ"] {
        if !p.kern.faelle.iter().any(|f| f.art == art) {
            e.offen(format!("{} fehlt", art))
        }
    }
    e.offen("Entwurf · Druckfeldbreiten, räumliche Knotenausdehnung, tatsächliche Lagen und Spaltzugmodell bestätigen");
    e.offen("Durchstanzen nur an belegten Rundschnitten · kritischen Umfang, Rand, Momentenübertragung und Gruppenwirkung nachweisen");
    e.offen("GZG nur Stahlspannung und importierte Bewegungen · Rissweite, Zwang, Langzeit und Verformung der Platte offen");
    if e.faelle.iter().any(|f| {
        f.staebe
            .iter()
            .any(|s| s.n > 0. && (s.a[2] - s.b[2]).abs() > 1.)
    }) {
        e.offen("Vertikale Zugverbindungen · Endverankerung im oberen Knoten gesondert nachweisen")
    }
    e.offen("Pfahllagetoleranz in der Verankerung berücksichtigt · As-built-Lage, Anschlussdetails, Verbund, EC7 und Ausführung prüfen");
    if p.kern.land == "AT" {
        e.offen("ÖNORM-Parameter und nationale Anwendungsgrenzen anhand Projektbeleg bestätigen")
    }
    Ok(())
}
