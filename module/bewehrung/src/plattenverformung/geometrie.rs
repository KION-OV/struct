//! Exakte Zerlegung an Netz-, Kontur-, Öffnungs- und Stabgrenzen.
//! Innerhalb jedes Teilstücks sind die Schnittbreiten linear in x.
use super::*;
#[derive(Clone, Debug, Serialize)]
pub(super) struct Anteil {
    pub element: usize,
    pub breite_mm: P,
    /// Für beide Längsenden je zwei Breitenränder im Bezugsdreieck.
    pub rand_uv: [[P; 2]; 2],
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct Bereich {
    pub von_mm: f64,
    pub bis_mm: f64,
    pub anteile: Vec<Anteil>,
    pub as_mm2_m: [f64; 4],
    pub staebe: [usize; 4],
    pub positionen: Vec<usize>,
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct Luecke {
    pub von_mm: f64,
    pub bis_mm: f64,
    pub beton_mm: P,
    pub netz_mm: P,
    pub ursache: String,
}
#[derive(Clone)]
struct Aktiv {
    pos: usize,
    lage: usize,
    stahl: f64,
    von: f64,
    bis: f64,
}
fn kanten(q: &[P]) -> impl Iterator<Item = (P, P)> + '_ {
    q.iter().copied().zip(q.iter().copied().cycle().skip(1))
}
fn begrenzen(a: P, b: P, w: f64) -> Option<(f64, f64)> {
    let dy = b[1] - a[1];
    if dy.abs() < 1e-10 {
        return (a[1].abs() <= w + EPS).then(|| (a[0].min(b[0]), a[0].max(b[0])));
    }
    let u = (-w - a[1]) / dy;
    let v = (w - a[1]) / dy;
    let links = u.min(v).max(0.);
    let rechts = u.max(v).min(1.);
    if rechts < links {
        return None;
    }
    let x = a[0] + (b[0] - a[0]) * links;
    let y = a[0] + (b[0] - a[0]) * rechts;
    Some((x.min(y), x.max(y)))
}
fn schnitt(p: &[P], x: f64, w: f64) -> Vec<P> {
    let mut ord: Vec<f64> = kanten(p)
        .filter_map(|(a, b)| {
            if (a[0] > x) == (b[0] > x) {
                None
            } else {
                Some(a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0]))
            }
        })
        .collect();
    ord.sort_by(f64::total_cmp);
    ord.chunks_exact(2)
        .filter_map(|r| {
            let v = [r[0].max(-w), r[1].min(w)];
            (v[1] > v[0]).then_some(v)
        })
        .collect()
}
fn breite(p: &[P], x: f64, w: f64) -> f64 {
    schnitt(p, x, w).into_iter().map(|q| q[1] - q[0]).sum()
}
fn randwerte(p: P) -> P {
    [1.5 * p[0] - 0.5 * p[1], 1.5 * p[1] - 0.5 * p[0]]
}
fn beitraege(mesh: &[(usize, [P; 3])], xs: P, w: f64) -> (Vec<Anteil>, P, bool) {
    if mesh.is_empty() {
        return (
            vec![Anteil {
                element: 0,
                breite_mm: [2. * w; 2],
                rand_uv: [[[0.; 2]; 2]; 2],
            }],
            [2. * w; 2],
            true,
        );
    }
    let mut teile = Vec::new();
    let mut achsen: [Vec<P>; 2] = [vec![], vec![]];
    let mut sum = [0.; 2];
    let mut passt = true;
    for (id, p) in mesh {
        if p.iter().all(|q| q[0] < xs[0]) || p.iter().all(|q| q[0] > xs[1]) {
            continue;
        }
        let mut b = [0.; 2];
        let mut y = [[0.; 2]; 2];
        for i in 0..2 {
            if let Some(q) = schnitt(p, xs[i], w).first() {
                achsen[i].push(*q);
                y[i] = *q;
                b[i] = q[1] - q[0];
            }
        }
        let breite_mm = randwerte(b).map(|d| d.max(0.));
        if breite_mm.iter().any(|d| *d > 1e-9) {
            // Zwischen den Ereignissen bleiben die beiden Seiten linear.
            // Aus den Viertelspunkten bis zur linken und rechten Grenze
            // fortsetzen, auch wenn dort ein Dreiecksanteil verschwindet.
            let [a, u, v] = *p;
            let [ux, uy, vx, vy] = [u[0] - a[0], u[1] - a[1], v[0] - a[0], v[1] - a[1]];
            let det = ux * vy - uy * vx;
            if det.abs() < 1e-12 || b.contains(&0.) {
                passt = false;
                continue;
            }
            let rand_uv = std::array::from_fn(|i| {
                std::array::from_fn(|j| {
                    let dx = randwerte(xs)[i] - a[0];
                    let dy = randwerte([y[0][j], y[1][j]])[i] - a[1];
                    let [r, t] = [(dx * vy - dy * vx) / det, (dy * ux - dx * uy) / det];
                    if !(r >= -1e-6 && t >= -1e-6 && r + t <= 1. + 1e-6) {
                        passt = false;
                    }
                    [r, t]
                })
            });
            for i in 0..2 {
                sum[i] += breite_mm[i];
            }
            teile.push(Anteil {
                element: *id,
                breite_mm,
                rand_uv,
            });
        }
    }
    for a in &mut achsen {
        a.sort_by(|p, q| p[0].total_cmp(&q[0]));
        let mut y = -w;
        for r in a {
            if (r[0] - y).abs() > EPS * 5. {
                passt = false;
            }
            y = r[1];
        }
        if (y - w).abs() > EPS * 5. {
            passt = false;
        }
    }
    (teile, sum, passt)
}
fn profile(s: &Streifen, faelle: &Faelle<'_>, events: &mut Vec<f64>) -> R<()> {
    if s.profil.is_empty() {
        return Ok(());
    }
    let mut namen = BTreeSet::new();
    for q in &s.profil {
        pruefe(faelle.contains_key(q.fall.as_str())&&namen.insert(q.fall.as_str())&&(2..=1024).contains(&q.punkte.len()),"Pro GZG-Kombination ein eindeutiges Lastprofil mit mindestens zwei Stationen eingeben.")?;
        let mut x = -1.;
        for p in &q.punkte {
            pruefe(zwischen(p.x_mm,0.,s.laenge()+EPS)&&p.x_mm>x+EPS&&p.werte.iter().all(|v|zwischen(*v,-1e9,1e9)),"Lastprofil mit streng ansteigenden Stationen und vollständigen Schnittgrößen eingeben.")?;
            x = p.x_mm;
            events.push(x);
        }
        pruefe(
            q.punkte[0].x_mm.abs() < EPS && (x - s.laenge()).abs() < EPS,
            "Das Lastprofil muss an den Streifenenden beginnen und enden.",
        )?;
    }
    pruefe(
        namen.len() == faelle.len(),
        "Die Lastprofile müssen alle GZG-Kombinationen vollständig abdecken.",
    )
}

pub(super) fn schneiden(s: &Streifen, k: &Kontext<'_>, faelle: &Faelle<'_>) -> R<Auswertung> {
    let l = s.laenge();
    let w = s.breite / 2.;
    let [c, t] = s.richtung();
    let achse = |p: P| {
        let x = p[0] - s.a[0];
        let y = p[1] - s.a[1];
        [c * x + t * y, -t * x + c * y]
    };
    let ringe = k
        .ringe
        .iter()
        .map(|r| r.iter().copied().map(achse).collect::<Vec<_>>())
        .collect::<Vec<_>>();
    pruefe(
        !ringe.is_empty()
            && ringe
                .iter()
                .all(|r| r.len() >= 3 && r.iter().flatten().all(|x| x.is_finite())),
        "Keine gültige äußere Plattenkontur.",
    )?;
    let mesh = k
        .netz
        .iter()
        .map(|(i, r)| (*i, r.map(achse)))
        .collect::<Vec<_>>();
    let mut events = vec![0., l];
    for p in ringe
        .iter()
        .map(Vec::as_slice)
        .chain(mesh.iter().map(|(_, r)| r.as_slice()))
    {
        for (u, v) in kanten(p) {
            if let Some((a, b)) = begrenzen(u, v, w) {
                events.extend([a, b]);
            }
        }
    }
    let mut staebe = vec![];
    for st in &k.staebe {
        let a = achse(st.a);
        let b = achse(st.b);
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let laenge = dx.hypot(dy);
        pruefe(
            laenge > EPS && st.lage < 4 && (st.d - k.lagen[st.lage][0]).abs() < EPS,
            "Stabgeometrie stimmt nicht mit der Flächenbewehrung überein.",
        )?;
        let cos = (dx / laenge).abs();
        if cos < 1e-8 {
            continue;
        }
        if let Some((von, bis)) = begrenzen(a, b, w) {
            if bis <= 0. || von >= l || bis - von <= EPS {
                continue;
            }
            // Am Streifenrand exakt geteilte Stabachsen nur zur Hälfte.
            let anteil = if dy.abs() < EPS && (a[1].abs() - w).abs() < EPS {
                0.5
            } else {
                1.
            };
            // Bei Schrägschnitten für die zylindrische Vergleichsbiegung:
            // ε entlang des Stabs mit cos², Schnittkraftkomponente mit cos.
            let stahl = anteil * PI * st.d.powi(2) / 4. * cos.powi(3) * 1000. / s.breite;
            staebe.push(Aktiv {
                pos: st.pos,
                lage: st.lage,
                stahl,
                von,
                bis,
            });
            events.extend([von, bis]);
        }
    }
    profile(s, faelle, &mut events)?;
    events.retain(|x| *x >= 0. && *x <= l);
    events.sort_by(f64::total_cmp);
    events.dedup_by(|a, b| (*a - *b).abs() < EPS);
    *events.last_mut().unwrap() = l;
    let aufwand = events
        .len()
        .saturating_mul(mesh.len() + staebe.len() + ringe.iter().map(Vec::len).sum::<usize>());
    pruefe(
        events.len() <= 4096 && aufwand <= 12_000_000,
        "Zu viele Schnittwechsel. Den Bereich in eigenständige, belegte Spannweiten aufteilen.",
    )?;
    let mut bereiche = Vec::new();
    let mut luecken = Vec::new();
    for q in events.windows(2) {
        let (von_mm, bis_mm) = (q[0], q[1]);
        let mitte = (von_mm + bis_mm) / 2.;
        let viertel = (bis_mm - von_mm) / 4.;
        let xs = [mitte - viertel, mitte + viertel];
        let aussen = randwerte(xs.map(|x| breite(&ringe[0], x, w)));
        let mut oeffnung = vec![];
        let mut beton_mm = aussen;
        for (i, r) in ringe.iter().enumerate().skip(1) {
            let h = randwerte(xs.map(|x| breite(r, x, w)));
            if h.iter().any(|v| *v > EPS) {
                oeffnung.push(i.to_string());
            }
            for j in 0..2 {
                beton_mm[j] = (beton_mm[j] - h[j]).max(0.);
            }
        }
        let (anteile, netz_mm, ok) = beitraege(&mesh, xs, w);
        let grund = if !oeffnung.is_empty() {
            Some(format!("Öffnung {}", oeffnung.join(", ")))
        } else if aussen.iter().any(|x| (*x - s.breite).abs() > EPS * 5.) {
            Some("Außenkontur".into())
        } else if !ok || netz_mm.iter().any(|x| (*x - s.breite).abs() > EPS * 10.) {
            Some("Lücke oder Überlagerung im Dreiecksnetz".into())
        } else {
            None
        };
        if let Some(ursache) = grund {
            luecken.push(Luecke {
                von_mm,
                bis_mm,
                beton_mm,
                netz_mm: if mesh.is_empty() { beton_mm } else { netz_mm },
                ursache,
            });
            continue;
        }
        let mut as_mm2_m = [0.; 4];
        let mut anz = [0; 4];
        let mut pos = BTreeSet::new();
        for r in staebe.iter().filter(|r| r.von < mitte && r.bis > mitte) {
            as_mm2_m[r.lage] += r.stahl;
            anz[r.lage] += 1;
            pos.insert(r.pos);
        }
        bereiche.push(Bereich {
            von_mm,
            bis_mm,
            anteile,
            as_mm2_m,
            staebe: anz,
            positionen: pos.into_iter().collect(),
        });
    }
    let mut offen = vec![];
    if !luecken.is_empty() {
        offen.push("Die Breite ist nicht durchgehend geschlossen oder nicht vollständig durch das Netz belegt. Keine Verformung über die Lücke. Lastumlagerung und Randstreifen gesondert untersuchen.".into());
    }
    if c.abs().min(t.abs()) > 1e-8 {
        offen.push("Schräger Streifen. Projektion der tatsächlich kreuzenden Bewehrung unter Annahme zylindrischer Biegung. Querkrümmung und Rissrichtung gesondert nachweisen.".into());
    }
    if !s.einachsig || s.system == System::Flachdecke {
        offen.push("Zweidimensionale Tragwirkung. Die Streifenkurve liefert keinen globalen Plattennachweis.".into());
    }
    Ok(Auswertung {
        name: s.name.clone(),
        laenge_mm: l,
        breite_mm: s.breite,
        winkel_grad: t.atan2(c).to_degrees(),
        richtung: [c, t],
        bereiche,
        luecken,
        geometrie: None,
        faelle: vec![],
        offen,
        fehler: vec![],
    })
}
