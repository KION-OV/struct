use super::*;
const EPS: f64 = 1e-6;
type Strecke = [f64; 2];
fn kanten(r: &[Punkt]) -> impl Iterator<Item = (Punkt, Punkt)> + '_ {
    r.iter().copied().zip(r.iter().copied().cycle().skip(1))
}
fn orient(a: Punkt, b: Punkt, p: Punkt) -> f64 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}
fn dist(a: Punkt, b: Punkt) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
fn distanz(p: Punkt, a: Punkt, b: Punkt) -> f64 {
    let [dx, dy] = [b[0] - a[0], b[1] - a[1]];
    let q = ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy);
    let u = q.clamp(0., 1.);
    dist(p, [a[0] + u * dx, a[1] + u * dy])
}
/// Kürzeste Strecke zwischen einer verlegten Stabachse und dem Betonrand.
/// Die Kapsel um das gerade Stabende ist konservativ gegenüber dem ebenen Schnitt.
pub(super) fn distanz_rand(a: Punkt, b: Punkt, c: Punkt, d: Punkt) -> f64 {
    if schnitt(a, b, c, d) {
        0.
    } else {
        distanz(a, c, d)
            .min(distanz(b, c, d))
            .min(distanz(c, a, b))
            .min(distanz(d, a, b))
    }
}
pub(super) fn deckung(
    f: &Feld,
    v: &Verlegung,
    rand: Option<&randstahl::Ergebnis>,
) -> R<crate::betondeckung::Geometrie> {
    let mut g = crate::betondeckung::Geometrie::default();
    let lagen = ec2::lagen(&f.eingabe, f.dicke_mm)?;
    let hilfe = rand.map(|r| r.staebe.as_slice()).unwrap_or_default();
    let gruppen = |q: &mut Vec<(f64, f64, Option<f64>)>,
                   abstand: &dyn Fn(&randstahl::Stab) -> f64| {
        let mut mind = BTreeMap::new();
        for s in hilfe {
            let c = abstand(s) - 0.5 * s.d;
            let m = mind.entry(s.d.to_bits()).or_insert(c);
            *m = f64::min(*m, c);
        }
        for (d, c) in mind {
            q.push((f64::from_bits(d), c, None))
        }
    };
    for (i, paar) in lagen.chunks_exact(2).enumerate() {
        let name = if f.eingabe.wand {
            ["Seite −Z", "Seite +Z"][i]
        } else {
            ["Unterseite", "Oberseite"][i]
        };
        let mut q = paar
            .iter()
            .map(|&[d, _, a]| (d, a - d / 2., Some(a)))
            .collect::<Vec<_>>();
        gruppen(&mut q, &|s| {
            s.lokal_mm
                .iter()
                .map(|p| f.dicke_mm / 2. + if i == 0 { p[2] } else { -p[2] })
                .fold(f64::INFINITY, f64::min)
        });
        g.zufuegen(name, &q)?;
    }
    for (i, r) in f.grundriss().iter().enumerate() {
        let mut naechste = [f64::INFINITY; 4];
        for s in &v.staebe {
            for (p, q) in kanten(r) {
                let a = distanz_rand(s.a, s.b, p, q);
                naechste[s.lage] = naechste[s.lage].min(a)
            }
        }
        let name = if i == 0 {
            "Außenrand".into()
        } else {
            format!("Öffnung {i}")
        };
        let mut q = lagen
            .iter()
            .zip(naechste)
            .map(|(&[d, _, _], a)| (d, a - d / 2., None))
            .collect::<Vec<_>>();
        gruppen(&mut q, &|s| {
            let mut min = f64::INFINITY;
            for st in s.lokal_mm.windows(2) {
                let [a, b] = [0, 1].map(|i| [st[i][0], st[i][1]]);
                for (u, w) in kanten(r) {
                    min = min.min(if dist(a, b) < EPS {
                        distanz(a, u, w)
                    } else {
                        distanz_rand(a, b, u, w)
                    });
                }
            }
            min
        });
        g.zufuegen(&name, &q)?;
    }
    Ok(g)
}
pub(super) fn flaeche(r: &[Punkt]) -> f64 {
    kanten(r).map(|(a, b)| orient(r[0], a, b)).sum::<f64>() * 0.5
}
fn nahe(p: Punkt, a: Punkt, b: Punkt) -> bool {
    orient(a, b, p).abs() <= 1e-4 * dist(a, b)
        && (0..2).all(|j| p[j] >= a[j].min(b[j]) - 1e-4 && p[j] <= a[j].max(b[j]) + 1e-4)
}
pub(super) fn am_rand(ringe: &[Vec<Punkt>], p: Punkt) -> bool {
    ringe.iter().any(|r| kanten(r).any(|(a, b)| nahe(p, a, b)))
}
fn schnitt(a: Punkt, b: Punkt, c: Punkt, d: Punkt) -> bool {
    if (0..2)
        .any(|i| a[i].max(b[i]) + EPS < c[i].min(d[i]) || c[i].max(d[i]) + EPS < a[i].min(b[i]))
    {
        return false;
    }
    nahe(c, a, b)
        || nahe(d, a, b)
        || nahe(a, c, d)
        || nahe(b, c, d)
        || (orient(a, b, c) * orient(a, b, d) < 0. && orient(c, d, a) * orient(c, d, b) < 0.)
}
fn innen(r: &[Punkt], p: Punkt) -> bool {
    kanten(r)
        .filter(|(a, b)| {
            (a[1] > p[1]) != (b[1] > p[1])
                && p[0] < a[0] + (p[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1])
        })
        .count()
        % 2
        == 1
}
pub(super) fn beton(ringe: &[Vec<Punkt>], p: Punkt) -> bool {
    ringe.first().is_some_and(|r| innen(r, p)) && !ringe.iter().skip(1).any(|r| innen(r, p))
}
pub(super) fn pruefen(ringe: &[Vec<Punkt>]) -> R<f64> {
    if ringe.is_empty() || ringe.iter().map(Vec::len).sum::<usize>() > 1500 {
        return Err("Außenrand und Öffnungen mit zusammen höchstens 1500 Ecken anlegen.".into());
    }
    let mut netto = 0.;
    for (i, r) in ringe.iter().enumerate() {
        if r.len() < 3
            || !r.iter().flatten().all(|n| n.is_finite() && n.abs() < 1e7)
            || flaeche(r).abs() < 1.
        {
            return Err(format!("Rand {i} benötigt mindestens drei verschiedene Ecken einer ebenen, geschlossenen Fläche."));
        }
        for (j, (a, b)) in kanten(r).enumerate() {
            let c = r[(j + 2) % r.len()];
            if dist(a, b) < 0.01 || nahe(a, b, c) || nahe(c, a, b) {
                return Err(format!(
                    "Rand {i} · Doppelte Ecke oder zurücklaufende Kante bei Punkt {}.",
                    j + 1
                ));
            }
            if kanten(r)
                .enumerate()
                .skip(j + 2)
                .any(|(k, (c, d))| !(j == 0 && k + 1 == r.len()) && schnitt(a, b, c, d))
            {
                return Err(format!("Rand {i} schneidet oder berührt sich selbst."));
            }
            if ringe[..i]
                .iter()
                .any(|alt| kanten(alt).any(|(c, d)| schnitt(a, b, c, d)))
            {
                return Err(format!(
                    "Aussparung {i} berührt oder schneidet einen anderen Rand."
                ));
            }
        }
        if i > 0
            && (!innen(&ringe[0], r[0])
                || ringe[1..i]
                    .iter()
                    .any(|alt| innen(alt, r[0]) || innen(r, alt[0])))
        {
            return Err(format!(
                "Öffnung {i} muss vollständig im Beton und außerhalb anderer Öffnungen liegen."
            ));
        }
        netto += if i == 0 { 1. } else { -1. } * flaeche(r).abs();
    }
    if netto < 1. {
        return Err("Keine nutzbare Betonfläche.".into());
    }
    Ok(netto)
}

pub(super) fn grenzen(r: &[Punkt]) -> [Punkt; 2] {
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    for p in r {
        for j in 0..2 {
            lo[j] = lo[j].min(p[j]);
            hi[j] = hi[j].max(p[j]);
        }
    }
    [lo, hi]
}

/// Intervall der Geraden y = konstant in der offenen r-Umgebung einer Kante.
/// Der Abstand wird zur Strecke gemessen, an den Enden also zum Kreisbogen.
fn randzone(a: Punkt, b: Punkt, y: f64, r: f64, verbote: &mut Vec<Strecke>) {
    if y <= a[1].min(b[1]) - r + EPS || y >= a[1].max(b[1]) + r - EPS {
        return;
    }
    for [cx, cy] in [a, b] {
        let wurzel = r * r - (cy - y).powi(2);
        if wurzel > EPS {
            let dx = wurzel.sqrt();
            verbote.push([cx - dx, cx + dx]);
        }
    }
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let l = dx.hypot(dy);
    // Im geraden Teil müssen Projektion und Normalabstand gleichzeitig passen.
    let mut intervall = [f64::NEG_INFINITY, f64::INFINITY];
    for (m, t, lo, hi) in [
        (dx, dy * (y - a[1]), 0., l * l),
        (-dy, dx * (y - a[1]), -r * l, r * l),
    ] {
        if m.abs() < 1e-12 {
            if t < lo || t > hi {
                return;
            }
        } else {
            let u = (lo - t) / m + a[0];
            let v = (hi - t) / m + a[0];
            intervall[0] = intervall[0].max(u.min(v));
            intervall[1] = intervall[1].min(u.max(v));
        }
    }
    if intervall[1] > intervall[0] + EPS {
        verbote.push(intervall);
    }
}

fn frei(ringe: &[Vec<Punkt>], y: f64, r: f64) -> Vec<Strecke> {
    let mut kreuze = Vec::new();
    let mut verbote = Vec::new();
    for ring in ringe {
        for (a, b) in kanten(ring) {
            if (a[1] > y) != (b[1] > y) {
                kreuze.push(a[0] + (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]))
            }
            randzone(a, b, y, r, &mut verbote);
        }
    }
    kreuze.sort_by(f64::total_cmp);
    verbote.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let mut freie = Vec::new();
    let mut pos = 0;
    for paar in kreuze.chunks_exact(2) {
        let (mut u, v) = (paar[0], paar[1]);
        while pos < verbote.len() && verbote[pos][1] <= u {
            pos += 1
        }
        for &[a, b] in &verbote[pos..] {
            if a >= v || u >= v {
                break;
            }
            if a > u + EPS {
                freie.push([u, a])
            }
            u = u.max(b);
        }
        if v > u + EPS {
            freie.push([u, v])
        }
    }
    freie
}

#[derive(Clone, Debug, Serialize)]
pub(super) struct Stab {
    pub lage: usize,
    pub pos: usize,
    pub mm: u64,
    pub d: f64,
    pub a: Punkt,
    pub b: Punkt,
    pub start_m: Ort,
    pub ende_m: Ort,
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct Position {
    pub pos: usize,
    pub lage: usize,
    pub d: f64,
    pub mm: u64,
    pub anzahl: usize,
    pub kg: f64,
}
#[derive(Serialize)]
pub(super) struct Verlegung {
    pub netto_m2: f64,
    pub staebe: Vec<Stab>,
    pub positionen: Vec<Position>,
    pub kg: f64,
    pub abstand_mm: [Option<f64>; 4],
    pub offen: Vec<String>,
}
pub(super) fn verlegen(f: &Feld, mut lagen: [[f64; 3]; 4]) -> R<Verlegung> {
    if let Some(raster) = f.rastergrenze {
        for (i, s) in raster.into_iter().enumerate() {
            if !s.is_finite() || s <= lagen[i][0] || s > lagen[i][1] + EPS {
                return Err(format!("{} · Die gewählte Verlegevariante passt nicht mehr zur angegebenen Teilung. Variante zurücksetzen oder Bewehrungsangaben anpassen.",f.lagnamen()[i]));
            }
            lagen[i][1] = s;
        }
    }
    let ringe = f.grundriss();
    let netto_m2 = pruefen(&ringe)? * 1e-6;
    let mut staebe = Vec::new();
    let mut mengen = BTreeMap::new();
    let mut abstand_mm = [None; 4];
    let mut offen = Vec::new();
    if f.lagerlaenge_mm
        .is_some_and(|l| !l.is_finite() || l < 100. || l > 100000.)
    {
        return Err("Lieferlänge in mm prüfen.".into());
    }
    if f.lagerlaenge_mm.is_none() {
        offen.push("Keine maximale Lieferlänge angegeben.".into())
    }
    if ringe.len() > 1 {
        offen.push(
            "Zusatzbewehrung an Öffnungen und lokale Verankerung unterbrochener Stäbe nachweisen."
                .into(),
        )
    }
    let mut ueberlang = 0;
    for (lage, [d, s, rand]) in lagen.into_iter().enumerate() {
        let z = if lage < 2 {
            -f.dicke_mm / 2. + rand
        } else {
            f.dicke_mm / 2. - rand
        };
        let r = f.eingabe.rand_mm + d / 2.;
        if ![d, s, r, rand].iter().all(|n| n.is_finite() && *n > 0.)
            || s <= d
            || r < d / 2.
            || rand < d / 2.
            || rand >= f.dicke_mm / 2.
        {
            return Err(format!(
                "{} · Ungültige Lage oder Randdeckung.",
                f.lagnamen()[lage]
            ));
        }
        let tausche = |[x, y]: Punkt| if lage % 2 == 0 { [x, y] } else { [y, x] };
        let gedreht: Vec<Vec<Punkt>> = ringe
            .iter()
            .map(|r| r.iter().copied().map(tausche).collect())
            .collect();
        let [lo, hi] = grenzen(&gedreht[0]);
        let start = f.randstart[lage].unwrap_or(r);
        if !start.is_finite() || start + EPS < r || start > r + s {
            return Err(format!(
                "{} · Abstand der ersten Achse muss zwischen {r:.2} und {:.2} mm liegen.",
                f.lagnamen()[lage],
                r + s
            ));
        }
        let breite = hi[1] - lo[1] - start - r;
        if breite < -EPS {
            return Err(format!(
                "{} · Kein Platz zwischen den Randzonen.",
                f.lagnamen()[lage]
            ));
        }
        let n = (breite / s - 1e-10).ceil().max(0.) as usize;
        if n > 10000 {
            return Err("Mehr als 10 001 Stabachsen pro Lage.".into());
        }
        let schritt = if n == 0 { 0. } else { breite / n as f64 };
        if n > 0 {
            if schritt <= d {
                return Err(format!(
                    "{} · Kein lichter Abstand zwischen den Stäben.",
                    f.lagnamen()[lage]
                ));
            }
            abstand_mm[lage] = Some(schritt);
            let licht = f.eingabe.min_licht_fuer_mm(d);
            if schritt - d + EPS < licht {
                return Err(format!("{} · Nach der Einteilung bleiben {:.2} mm licht. Erforderlich sind mindestens {licht:.2} mm.",f.lagnamen()[lage],schritt-d));
            }
        } else {
            offen.push(format!(
                "{} · Nur eine Achse. Flächenbewehrung am Rand prüfen.",
                f.lagnamen()[lage]
            ))
        }
        let anfang = staebe.len();
        let mut fehlend = 0;
        for i in 0..=n {
            let y = lo[1] + start + i as f64 * schritt;
            let abschnitte = frei(&gedreht, y, r);
            if abschnitte.is_empty() {
                fehlend += 1
            }
            for [u, v] in abschnitte {
                // Auf ganze mm nach innen kürzen. Beide Stabenden bleiben im zulässigen Bereich.
                let laenge = (v - u + 1e-7).floor() as u64;
                if (laenge as f64) < d {
                    fehlend += 1;
                    continue;
                }
                let mitte = (v + u) / 2.;
                let a = tausche([mitte - 0.5 * laenge as f64, y]);
                let b = tausche([mitte + 0.5 * laenge as f64, y]);
                if f.lagerlaenge_mm.is_some_and(|l| laenge as f64 > l) {
                    ueberlang += 1
                }
                *mengen.entry((lage, laenge)).or_insert(0_usize) += 1;
                staebe.push(Stab {
                    lage,
                    pos: 0,
                    mm: laenge,
                    d,
                    a,
                    b,
                    start_m: f.global(a, z),
                    ende_m: f.global(b, z),
                });
                if staebe.len() > 30000 {
                    return Err(
                        "Mehr als 30 000 Abschnitte einer Fläche. Verlegung in Teilflächen prüfen."
                            .into(),
                    );
                }
            }
        }
        if staebe.len() == anfang {
            return Err(format!(
                "{} · Kein Stab liegt vollständig im Beton.",
                f.lagnamen()[lage]
            ));
        }
        if fehlend > 0 {
            offen.push(format!("{} · {fehlend} Achsen oder Abschnitte zu kurz. Randbereiche gesondert untersuchen.",f.lagnamen()[lage]))
        }
    }
    if ueberlang > 0 {
        offen.push(format!(
            "{ueberlang} Stäbe überschreiten die Lieferlänge. Stoßlage und Übergreifung planen."
        ))
    }
    let mut positionen = Vec::new();
    let mut nummern = BTreeMap::new();
    let mut kg = 0.;
    for ((lage, mm), anzahl) in mengen {
        let d = lagen[lage][0];
        let masse = d * d * std::f64::consts::PI / 4. * mm as f64 * anzahl as f64 * 1e-9 * f.dichte;
        kg += masse;
        let pos = positionen.len() + 1;
        nummern.insert((lage, mm), pos);
        positionen.push(Position {
            pos,
            lage,
            d,
            mm,
            anzahl,
            kg: masse,
        });
    }
    for stab in &mut staebe {
        stab.pos = nummern[&(stab.lage, stab.mm)];
    }
    Ok(Verlegung {
        netto_m2,
        staebe,
        positionen,
        kg,
        abstand_mm,
        offen,
    })
}
