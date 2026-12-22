//! Werkgeometrie in Bauteilkoordinaten (mm). Stirnschnitte liegen auf den
//! Originalebenen. Die polygonale Annäherung runder Bohrungen dient nur der Ansicht.
use super::*;
use holzwerk::{Achse, Auswahl, Teil};
use stahl::dot;
type Feld = Vec<Punkt>;
const EPS: f64 = 1e-6;
type Ebene = (Punkt, Punkt);
struct Schnitt {
    e: Vec<Ebene>,
    seiten: Vec<Feld>,
    min: Punkt,
    max: Punkt,
}
impl Schnitt {
    fn aus(r: &[[Punkt; 2]]) -> Self {
        let mut seiten: Vec<Feld> = (0..2).map(|k| r.iter().map(|q| q[k]).collect()).collect();
        for (a, b) in r.iter().zip(r.iter().cycle().skip(1)) {
            seiten.push(vec![a[0], a[1], b[1], b[0]]);
        }
        let mitte = mal(
            r.iter().flatten().copied().fold([0.; 3], plus),
            0.5 / r.len() as f64,
        );
        let mut e = Vec::new();
        for f in &seiten {
            let n = einheit(kreuz(minus(f[1], f[0]), minus(f[2], f[0])));
            e.push((
                f[0],
                if dot(minus(mitte, f[0]), n) > 0. {
                    n
                } else {
                    mal(n, -1.)
                },
            ))
        }
        let min = std::array::from_fn(|j| {
            r.iter()
                .flatten()
                .map(|p| p[j])
                .fold(f64::INFINITY, f64::min)
        });
        let max = std::array::from_fn(|j| {
            r.iter()
                .flatten()
                .map(|p| p[j])
                .fold(f64::NEG_INFINITY, f64::max)
        });
        Self {
            e,
            seiten,
            min,
            max,
        }
    }
    fn loch(a: &Achse) -> Self {
        let [_, u, v] = crate::stabschnitt::achsen(a.richtung);
        let ring: Vec<_> = (0..16)
            .map(|i| {
                let (s, c) = (std::f64::consts::TAU * i as f64 / 16.).sin_cos();
                let d = plus(
                    mal(u, a.durchmesser * c * 0.5),
                    mal(v, a.durchmesser * s * 0.5),
                );
                [plus(a.start, d), plus(a.ende(), d)]
            })
            .collect();
        Self::aus(&ring)
    }
    fn abtrag(a: &holzwerk::Abtrag) -> Self {
        let [x, y, z] = a.mass;
        Self::aus(
            &[[0., 0.], [y, 0.], [y, z], [0., z]]
                .map(|[v, w]| [plus(a.start, [0., v, w]), plus(a.start, [x, v, w])]),
        )
    }
    fn daneben(&self, v: &[Punkt]) -> bool {
        (0..3).any(|j| {
            v.iter().all(|p| p[j] < self.min[j] - EPS) || v.iter().all(|p| p[j] > self.max[j] + EPS)
        })
    }
    fn schneiden(&self, mut v: Feld, rest: &mut Vec<Feld>) -> Feld {
        for &(o, n) in &self.e {
            if v.len() < 3 {
                return Vec::new();
            }
            let (mut innen, mut aussen) = (vec![], vec![]);
            let wert = |p| {
                let h = dot(minus(p, o), n);
                if h.abs() < EPS {
                    0.
                } else {
                    h
                }
            };
            for (&a, &b) in v.iter().zip(v.iter().cycle().skip(1)) {
                let (x, y) = (wert(a), wert(b));
                if x >= 0. {
                    innen.push(a)
                }
                if x <= 0. {
                    aussen.push(a)
                }
                if x * y < 0. {
                    let p = plus(a, mal(minus(b, a), x / (x - y)));
                    innen.push(p);
                    aussen.push(p)
                }
            }
            if aussen.len() >= 3 && aussen.iter().any(|&a| wert(a) < 0.) {
                rest.push(aussen)
            }
            v = innen;
        }
        v
    }
}
fn abziehen(
    mut v: Vec<Feld>,
    werkzeug: &[Schnitt],
    ausnahme: Option<usize>,
    budget: &mut usize,
) -> Result<Vec<Feld>, String> {
    for (i, w) in werkzeug.iter().enumerate() {
        if Some(i) == ausnahme {
            continue;
        }
        let mut rest = Vec::with_capacity(v.len());
        *budget = budget
            .checked_sub(v.len())
            .ok_or("Viele Bearbeitungen. Werkzeugachsen in der Kantenansicht prüfen.")?;
        for p in v {
            if w.daneben(&p) {
                rest.push(p)
            } else {
                w.schneiden(p, &mut rest);
            }
        }
        if rest.len() > 24000 {
            return Err("Zu viele Schnittflächen für die Vollkörperansicht.".into());
        }
        v = rest;
        if v.is_empty() {
            break;
        }
    }
    Ok(v)
}
fn koerper(t: &Teil, ring: &[[Punkt; 2]]) -> Result<Vec<(Feld, Option<usize>)>, String> {
    let d = earcutr::earcut(t.profil().as_flattened(), &[], 2)
        .map_err(|_| "Profil kann nicht zerlegt werden")?;
    let mut roh = vec![];
    let mut prisma = vec![];
    for s in d.chunks_exact(3) {
        let e = [ring[s[0]], ring[s[1]], ring[s[2]]];
        prisma.push(Schnitt::aus(&e));
        for j in 0..2 {
            roh.push(e.iter().map(|v| v[j]).collect())
        }
    }
    for (a, b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
        roh.push(vec![a[0], a[1], b[1], b[0]])
    }
    let teile = t
        .form
        .abtrag
        .iter()
        .map(Schnitt::abtrag)
        .chain(
            t.bohrungen
                .iter()
                .filter(|b| b.achse.ok())
                .map(|b| Schnitt::loch(&b.achse)),
        )
        .collect::<Vec<_>>();
    let mut budget = 1_000_000;
    let mut flaechen = abziehen(roh, &teile, None, &mut budget)?
        .into_iter()
        .map(|q| (q, None))
        .collect::<Vec<_>>();
    for (i, a) in teile.iter().enumerate() {
        let mut schnitte = Vec::new();
        for f in &a.seiten {
            for p in &prisma {
                if p.daneben(f) {
                    continue;
                }
                let innen = p.schneiden(f.clone(), &mut vec![]);
                if innen.len() < 3 {
                    continue;
                }
                // Keine Deckel auf einer Außenfläche des Rohteils.
                if p.e
                    .iter()
                    .any(|&(o, n)| innen.iter().all(|&x| dot(minus(x, o), n).abs() < EPS))
                {
                    let mitte = mal(
                        innen.iter().copied().fold([0.; 3], plus),
                        1. / innen.len() as f64,
                    );
                    let naht = prisma
                        .iter()
                        .filter(|u| u.e.iter().all(|&(o, n)| dot(minus(mitte, o), n) >= -EPS))
                        .count();
                    if naht < 2 {
                        continue;
                    }
                }
                schnitte.push(innen);
            }
        }
        for f in abziehen(schnitte, &teile, Some(i), &mut budget)? {
            flaechen.push((f, Some(i)))
        }
    }
    Ok(flaechen)
}
fn welt_mm(p: Punkt) -> Punkt {
    mal(p, 0.001)
}
fn einbau(t: &Teil, p: Punkt) -> Punkt {
    welt_mm(t.ort(p))
}
fn bindung<'a>(s: &'a System, t: &Teil) -> Option<&'a Körper> {
    let id = t.objekt()?;
    s.teile.iter().find(|q| q.id == id)
}
impl Szene {
    pub(super) fn holzwerk(&mut self, k: &Raum, d: &Daten, wahl: Option<&str>) {
        let Some(s) = d.stand else { return };
        let Some(h) = &s.holzwerk else { return };
        self.offen.extend(h.konflikte(&s.system));
        let opt = &k.details.optionen;
        let projekt = &h.daten.werk.projekt;
        let befunde = if opt.bearbeitung_aus {
            vec![]
        } else {
            projekt.werkzeugpruefung()
        };
        let mut gezeigt = 0;
        for (i, g) in projekt.gruppen.iter().enumerate() {
            if opt.gruppe.is_some_and(|j| j != i) {
                continue;
            }
            let funde = g.funde();
            let mut ids = Vec::new();
            for (ti, t) in g.teile.iter().enumerate() {
                if !crate::module::werkbezug_ok(t, &s.system) {
                    continue;
                }
                let ziel = bindung(&s.system, t);
                if !ziel.map_or(!k.solo && k.filter.is_empty(), |q| k.sichtbar(q, wahl)) {
                    continue;
                }
                if t.basis().is_none()
                    || !t.mass.iter().all(|v| v.is_finite() && *v > 0. && *v < 1e9)
                    || !t.form_ok()
                {
                    self.offen.push(format!(
                        "{} · {} · Lage, Stirnschnitt oder Profil fehlt",
                        g.id, t.id
                    ));
                    continue;
                }
                let teil = ziel.map(|q| q.id.as_str()).unwrap_or_default();
                ids.push(&t.id);
                let hinweis = if t.lage_bestaetigt {
                    "Lage bestätigt"
                } else {
                    "Lage als Vorschau"
                };
                let info = format!(
                    "{} · {} · {}\n{:.1} × {:.1} × {:.1} mm · {} Bohrungen · {}",
                    g.id,
                    t.id,
                    t.material,
                    t.mass[0],
                    t.mass[1],
                    t.mass[2],
                    t.bohrungen.len(),
                    hinweis
                );
                let nr = self.detail(teil, info, 35, i);
                self.obj[nr as usize - 1].werkziel = Some(Auswahl::Teil(ti));
                self.obj[nr as usize - 1].fach_id = Some(format!("{}/Teil/{}", g.id, t.id));
                let col = if !t.lage_bestaetigt {
                    [223, 165, 73]
                } else if t.holz {
                    [186, 129, 73]
                } else {
                    [90, 128, 154]
                };
                let ring: Vec<_> = t.profil().into_iter().map(|e| t.stirn(e)).collect();
                // Die Innenflächen einschließlich der Lochwände gehören demselben
                // Arbeitsschritt wie seine Linien. Verdeckte Konturen bleiben so wählbar.
                let mut schnitt = vec![nr; t.form.abtrag.len()];
                for (a, b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                    for x in 0..2 {
                        self.linie(einbau(t, a[x]), einbau(t, b[x]), szene::DUNKEL, nr, 1.);
                        self.fang.push(einbau(t, a[x]));
                    }
                    self.linie(einbau(t, a[0]), einbau(t, a[1]), szene::DUNKEL, nr, 0.85);
                }
                self.namen.push((einbau(t, mal(t.mass, 0.5)), t.id.clone()));
                if !opt.bearbeitung_aus {
                    for (ai, a) in t.form.abtrag.iter().enumerate() {
                        let n = self.detail(
                            teil,
                            format!(
                                "{} · {} · {:.1} × {:.1} × {:.1} mm",
                                t.id, a.id, a.mass[0], a.mass[1], a.mass[2]
                            ),
                            35,
                            i,
                        );
                        self.obj[n as usize - 1].fach_id =
                            Some(format!("{}/Teil/{}/Abtrag/{}", g.id, t.id, a.id));
                        schnitt[ai] = n;
                        self.obj[n as usize - 1].werkziel = Some(Auswahl::Abtrag(ti, ai));
                        let q = Schnitt::abtrag(a);
                        for f in q.seiten {
                            for (a, b) in f.iter().zip(f.iter().cycle().skip(1)) {
                                self.linie(einbau(t, *a), einbau(t, *b), [163, 66, 44], n, 1.)
                            }
                        }
                    }
                    for f in befunde
                        .iter()
                        .filter(|f| f.gruppe == g.id && f.teil == t.id)
                    {
                        let c = if f.offen.is_empty() {
                            [28, 134, 107]
                        } else {
                            [188, 61, 55]
                        };
                        let n = self.detail(teil, f.text(), 35, i);
                        let ziel = t
                            .bohrungen
                            .iter()
                            .position(|b| b.id == f.vorgang)
                            .map(|j| Auswahl::Bohrung(ti, j))
                            .or_else(|| {
                                t.form
                                    .abtrag
                                    .iter()
                                    .position(|a| a.id == f.vorgang)
                                    .map(|j| Auswahl::Abtrag(ti, j))
                            });
                        self.obj[n as usize - 1].werkziel = Some(ziel.unwrap_or(Auswahl::Teil(ti)));
                        if let Some((a, b)) = f.weg {
                            self.linie(welt_mm(a), welt_mm(b), c, n, 2.)
                        }
                        if let Some(a) = f
                            .werkzeug
                            .as_ref()
                            .and_then(|w| w.schritt.as_ref())
                            .and_then(|v| t.aufspannungen.iter().find(|a| a.id == v.aufspannung))
                        {
                            for q in &f.maschine.fahrten {
                                self.linie(
                                    welt_mm(a.projekt(t, q.von)),
                                    welt_mm(a.projekt(t, q.bis)),
                                    c,
                                    n,
                                    1.4,
                                )
                            }
                        }
                    }
                }
                if !opt.bohrung_aus {
                    for (bi, b) in t.bohrungen.iter().enumerate() {
                        let a = &b.achse;
                        if !a.ok() {
                            self.offen
                                .push(format!("{} · Bohrung {} prüfen", t.id, b.id));
                            continue;
                        }
                        let n = self.detail(
                            teil,
                            format!(
                                "{} · {} · Ø {:.2} mm · Tiefe {:.2} mm · {}",
                                t.id,
                                b.id,
                                a.durchmesser,
                                a.laenge,
                                if b.sack { "Sackloch" } else { "Durchgang" }
                            ),
                            35,
                            i,
                        );
                        self.obj[n as usize - 1].fach_id =
                            Some(format!("{}/Teil/{}/Bohrung/{}", g.id, t.id, b.id));
                        schnitt.push(n);
                        self.obj[n as usize - 1].werkziel = Some(Auswahl::Bohrung(ti, bi));
                        let rohr = Schnitt::loch(a);
                        for ring in rohr.seiten.iter().take(2) {
                            for (a, b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                                self.linie(einbau(t, *a), einbau(t, *b), [10, 105, 124], n, 1.)
                            }
                        }
                        self.linie(
                            einbau(t, a.start),
                            einbau(t, a.ende()),
                            [10, 105, 124],
                            n,
                            1.4,
                        );
                    }
                }
                if !opt.durchsichtig {
                    match koerper(t, &ring) {
                        Ok(flaechen) => {
                            for (f, abtrag) in flaechen {
                                let c = if abtrag.is_some() {
                                    mix(col, [49, 66, 85], 0.48)
                                } else {
                                    col
                                };
                                for e in f[1..].windows(2) {
                                    let tri = [f[0], e[0], e[1]].map(|x| einbau(t, x));
                                    if norm(kreuz(minus(tri[1], tri[0]), minus(tri[2], tri[0])))
                                        > 1e-14
                                    {
                                        let treff = abtrag
                                            .and_then(|j| schnitt.get(j))
                                            .copied()
                                            .unwrap_or(nr);
                                        self.flaechen.push((tri, c, treff))
                                    }
                                }
                            }
                        }
                        Err(e) => self.offen.push(format!("{} · {e}", t.id)),
                    }
                }
                gezeigt += 1;
            }
            if opt.stifte_aus {
                continue;
            }
            for (si, st) in g.stifte.iter().enumerate() {
                if !st.achse.ok() || !ids.iter().any(|id| st.teile.contains(id)) {
                    continue;
                }
                let fund: Vec<_> = funde.iter().filter(|f| f.stift == st.id).collect();
                let c = if fund.len() >= 2 && fund.iter().all(|f| f.status == "Passt") {
                    [13, 140, 130]
                } else {
                    [193, 66, 54]
                };
                let info = format!(
                    "{} · {} · {} · Ø {:.2} mm\n{}",
                    g.id,
                    st.id,
                    st.typ,
                    st.achse.durchmesser,
                    fund.iter()
                        .map(|f| format!("{} · {}", f.teil, f.status))
                        .collect::<Vec<_>>()
                        .join(" / ")
                );
                let n = self.detail("", info, 35, i);
                let a = &mut self.obj[n as usize - 1];
                a.werkziel = Some(Auswahl::Stift(si));
                a.fach_id = Some(format!("{}/Stift/{}", g.id, st.id));
                a.zuordnung = g
                    .teile
                    .iter()
                    .filter(|x| st.teile.contains(&x.id))
                    .filter_map(|x| x.objekt().map(str::to_owned))
                    .collect();
                self.rohr3d(
                    welt_mm(st.achse.start),
                    welt_mm(st.achse.ende()),
                    st.achse.durchmesser,
                    c,
                    n,
                );
            }
        }
        self.lastinfo = Some(format!(
            "{gezeigt} Werkteile · mm → m · Prüfung im Anschluss"
        ));
    }
}
