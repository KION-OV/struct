//! Ergänzungsstäbe in Verlegeachsen. Z=0 in der Mittelebene.
use super::{dot, ec2, geometrie, hash, minus, Feld, Ort, Punkt, R};
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;
mod automatik;
mod sicht;
pub(super) use sicht::{anzeigen, bericht, zeigen};
const EPS: f64 = 1e-6;
const L: &str = "Gerade";
const U: &str = "Steckbügel";
const E: &str = "Eckdiagonale";
const FREI: &str = "Frei";
const NAH: &str = "Freier Rand nahe Last";
const LAGER: &str = "Gestützt";
const ANDERS: &str = "Separates Detail";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Eingabe {
    norm: String,
    generation: u8,
    quelle: String,
    land: String,
    stand: String,
    sigma: f64,
    fbd: f64,
    lbd: f64,
    rolle_faktor: f64,
    streifen: f64,
    kanten: Vec<Kante>,
    gruppen: Vec<Gruppe>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Kante {
    ring: usize,
    nr: usize,
    art: String,
    beleg: String,
    teilung: f64,
    as_seite: f64,
}
impl Eingabe {
    pub(super) fn anschlussspannung(&self) -> f64 {
        self.sigma
    }
    pub(super) fn wanddetails(&self) -> (f64, Vec<crate::wandabgleich::Kante>) {
        (
            self.streifen,
            self.kanten
                .iter()
                .map(|q| crate::wandabgleich::Kante {
                    ring: q.ring,
                    kante: q.nr,
                    art: q.art.clone(),
                    beleg: q.beleg.clone(),
                    teilung: q.teilung,
                    as_seite: q.as_seite,
                })
                .collect(),
        )
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Gruppe {
    ring: usize,
    nr: usize,
    form: String,
    d: f64,
    versatz: f64,
    von: f64,
    bis: f64,
    unten: f64,
    oben: f64,
    rolle: f64,
    schenkel: f64,
    anzahl: usize,
    raster: f64,
}
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Stab {
    pub pos: usize,
    pub form: String,
    pub bezug: String,
    pub d: f64,
    pub mm: f64,
    pub kg: f64,
    pub lokal_mm: Vec<Ort>,
    pub punkte_m: Vec<Ort>,
    pub rolle_mm: Option<f64>,
    pub schenkel_mm: Option<f64>,
    pub achshoehe_mm: Option<f64>,
    pub ring: usize,
    pub kante: usize,
    pub lbd_mm: f64,
}
#[derive(Clone, Debug, Default, Serialize)]
pub(super) struct Ergebnis {
    pub offen: Vec<String>,
    pub fehler: Vec<String>,
    pub kg: f64,
    pub staebe: Vec<Stab>,
    pub hinweise: Vec<String>,
    ringe: Vec<Vec<Punkt>>,
}
fn stand(v: &Eingabe, f: &Feld, p: &geometrie::Verlegung) -> String {
    let mut q = v.clone();
    q.stand.clear();
    hash(&(
        "Randstahl/1",
        q,
        f.quelle_hash(),
        &f.eingabe,
        f.winkel_grad,
        &f.stahl,
        f.dichte,
        f.lagerlaenge_mm,
        &f.quelle,
        f.randstart,
        f.rastergrenze,
        &p.staebe,
    ))
}
fn pruefe(ok: bool, m: &str) -> R<()> {
    if ok {
        Ok(())
    } else {
        Err(m.into())
    }
}
fn beleg(t: &str) -> bool {
    (5..=1000).contains(&t.trim().len())
}
fn as_mm(d: f64) -> f64 {
    d * d * PI / 4.
}
fn mal(a: Ort, t: f64) -> Ort {
    a.map(|x| x * t)
}
fn plus(a: Ort, b: Ort) -> Ort {
    std::array::from_fn(|i| a[i] + b[i])
}
fn norm(a: Ort) -> f64 {
    dot(a, a).sqrt()
}
fn einheit(a: Ort) -> Ort {
    mal(a, 1. / norm(a))
}
fn ort([x, y]: Punkt, z: f64) -> Ort {
    [x, y, z]
}
fn xy(p: Ort) -> Punkt {
    [p[0], p[1]]
}
fn paar(r: &[Punkt]) -> impl Iterator<Item = (Ort, Ort)> + '_ {
    r.iter()
        .zip(r.iter().cycle().skip(1))
        .map(|(&a, &b)| (ort(a, 0.), ort(b, 0.)))
}
fn abstand(p: Ort, a: Ort, b: Ort) -> f64 {
    let d = minus(b, a);
    let v = minus(p, a);
    norm(minus(
        v,
        mal(d, (dot(v, d) / dot(d, d).max(1e-24)).clamp(0., 1.)),
    ))
}
// Minimum an vier Seiten des Parameterquadrats oder im Inneren.
pub(super) fn dist(a: Ort, b: Ort, c: Ort, d: Ort) -> f64 {
    let u = minus(b, a);
    let v = minus(d, c);
    let w = minus(a, c);
    let uu = dot(u, u);
    let vv = dot(v, v);
    let uv = dot(u, v);
    let det = uu * vv - uv * uv;
    let mut best = abstand(a, c, d)
        .min(abstand(b, c, d))
        .min(abstand(c, a, b))
        .min(abstand(d, a, b));
    if det > 1e-14 * uu * vv {
        let s = (dot(v, w) * uv - dot(u, w) * vv) / det;
        let t = (dot(v, w) * uu - dot(u, w) * uv) / det;
        if (0.0..=1.).contains(&s) && (0.0..=1.).contains(&t) {
            best = best.min(norm(plus(w, minus(mal(u, s), mal(v, t)))));
        }
    }
    best
}
struct Basis {
    a: Ort,
    t: Ort,
    n: Ort,
    len: f64,
}
fn basis(ringe: &[Vec<Punkt>], ring: usize, nr: usize) -> R<Basis> {
    let r = ringe.get(ring).ok_or("Kontur fehlt")?;
    let a = ort(*r.get(nr).ok_or("Kante fehlt")?, 0.);
    let d = minus(ort(r[(nr + 1) % r.len()], 0.), a);
    let t = einheit(d);
    let s = geometrie::flaeche(r).signum() * if ring == 0 { 1. } else { -1. };
    Ok(Basis {
        a,
        t,
        n: [-s * t[1], s * t[0], 0.],
        len: norm(d),
    })
}
fn name(r: usize, n: usize) -> String {
    format!(
        "{} · K{}",
        if r == 0 {
            "Außen".into()
        } else {
            format!("Öffnung {r}")
        },
        n + 1
    )
}
fn anker(v: &Eingabe, d: f64) -> f64 {
    v.lbd.max(100.).max(10. * d).max(d * v.sigma / (4. * v.fbd))
}
impl Gruppe {
    fn erzeugen(
        &self,
        v: &Eingabe,
        f: &Feld,
        ringe: &[Vec<Punkt>],
        pos: usize,
        i: usize,
    ) -> R<Stab> {
        let k = basis(ringe, self.ring, self.nr)?;
        let d = self.d;
        let lb = anker(v, d);
        let bezug = name(self.ring, self.nr);
        let ab = self.versatz;
        let h = f.dicke_mm;
        let z = self.unten - h / 2.;
        let delta = self.raster * i as f64;
        pruefe(
            (5.0..=32.).contains(&d)
                && [ab, self.von, self.bis, z, delta]
                    .iter()
                    .all(|x| x.abs() < 1e7)
                && ab > 0.
                && self.bis > self.von
                && self.raster >= 0.,
            "Durchmesser, Randabstand, Anfang, Ende und Teilung prüfen.",
        )?;
        let mut kurve = vec![];
        let mut rolle = None;
        let mut schenkel = None;
        let mut hoehe = None;
        let mm = match self.form.as_str() {
            L | E => {
                let (t, n) = if self.form == L {
                    (k.t, k.n)
                } else {
                    let r = &ringe[self.ring];
                    let vor = basis(ringe, self.ring, (self.nr + r.len() - 1) % r.len())?;
                    let s = plus(k.n, vor.n);
                    pruefe(
                        norm(s) > EPS
                            && norm(minus(k.n, vor.n)) > EPS
                            && self.von <= -lb
                            && self.bis >= lb,
                        "Eckdiagonale benötigt einen Knick und beidseits die Verankerungslänge.",
                    )?;
                    let n = einheit(s);
                    ([n[1], -n[0], 0.], n)
                };
                pruefe(
                    self.bis - self.von >= 2. * lb,
                    "Stab für beidseitige Verankerung zu kurz.",
                )?;
                if self.form == L {
                    pruefe(
                        self.von < k.len && self.bis > 0.,
                        "Gerade liegt außerhalb der Bezugskante.",
                    )?;
                }
                for s in [self.von, self.bis] {
                    kurve.push(plus(
                        plus(plus(k.a, mal(n, ab + delta)), mal(t, s)),
                        [0., 0., z],
                    ));
                }
                self.bis - self.von
            }
            U => {
                pruefe(
                    self.unten > 0.
                        && self.oben > 0.
                        && self.unten < h / 2.
                        && self.oben < h / 2.
                        && self.rolle > 0.
                        && self.rolle < h,
                    "U-Achsen und Biegerolle innerhalb der Dicke eingeben.",
                )?;
                let r = (self.rolle + d) / 2.;
                let min = if f.land == "DE" {
                    if d < 20. {
                        4.
                    } else {
                        7.
                    }
                } else {
                    v.rolle_faktor
                };
                let hoch = h / 2. - self.oben;
                let span = hoch - z;
                pruefe(
                    self.rolle >= d * min
                        && span >= 2. * r
                        && self.schenkel >= lb
                        && self.schenkel < 1e6
                        && self.von >= 0.
                        && self.bis <= k.len
                        && self.anzahl >= 2,
                    "U-Reihe · Biegerolle, Achshöhe, geraden Schenkel, Lage oder Anzahl prüfen.",
                )?;
                let s = self.von + (self.bis - self.von) * i as f64 / (self.anzahl - 1) as f64;
                let p = |y: f64, z: f64| {
                    plus(plus(k.a, mal(k.t, s)), plus(mal(k.n, ab + y), [0., 0., z]))
                };
                kurve.push(p(r + self.schenkel, z));
                // Die Achslänge bleibt analytisch. Jede Sehne hat höchstens 0,025 mm Stich.
                let n = ((PI / 4.) / (1. - 0.025 / r).acos()).ceil() as usize;
                for j in 0..=n {
                    let w = j as f64 / n as f64 * PI / 2.;
                    kurve.push(p(r * (1. - w.sin()), z + r * (1. - w.cos())));
                }
                for j in 0..=n {
                    if j == 0 && (span - 2. * r).abs() < EPS {
                        continue;
                    }
                    let w = j as f64 / n as f64 * PI / 2.;
                    kurve.push(p(r * (1. - w.cos()), hoch - r + r * w.sin()));
                }
                kurve.push(p(r + self.schenkel, hoch));
                rolle = Some(self.rolle);
                schenkel = Some(self.schenkel);
                hoehe = Some(span);
                2. * self.schenkel + span - 2. * r + PI * r
            }
            _ => return Err("Stabform auswählen.".into()),
        };
        pruefe(
            f.lagerlaenge_mm.is_none_or(|max| mm <= max),
            "Lieferlänge überschritten. Stöße separat planen.",
        )?;
        let kg = as_mm(d) * mm * 1e-9 * f.dichte;
        let punkte_m = kurve.iter().map(|&p| f.global(xy(p), p[2])).collect();
        Ok(Stab {
            pos,
            form: self.form.clone(),
            bezug,
            d,
            mm,
            kg,
            lokal_mm: kurve,
            punkte_m,
            rolle_mm: rolle,
            schenkel_mm: schenkel,
            achshoehe_mm: hoehe,
            ring: self.ring,
            kante: self.nr,
            lbd_mm: lb,
        })
    }
}
fn achse(f: &Feld, lagen: &[[f64; 3]; 4], lage: usize) -> f64 {
    if lage < 2 {
        -f.dicke_mm / 2. + lagen[lage][2]
    } else {
        f.dicke_mm / 2. - lagen[lage][2]
    }
}
fn kollidiert(a: Ort, b: Ort, c: Ort, d: Ort, rad: f64, licht: f64) -> bool {
    let u = minus(b, a);
    let v = minus(d, c);
    let parallel = dot(u, v).abs() >= (1. - 1e-9) * norm(u) * norm(v);
    let min = rad + if parallel { licht } else { 0. };
    if (0..3)
        .any(|j| a[j].min(b[j]) > c[j].max(d[j]) + min || c[j].min(d[j]) > a[j].max(b[j]) + min)
    {
        return false;
    }
    dist(a, b, c, d) + EPS < min
}
fn kontrolle(
    s: &Stab,
    f: &Feld,
    p: &geometrie::Verlegung,
    l: &[[f64; 3]; 4],
    e: &Ergebnis,
) -> R<()> {
    let r = s.d / 2.;
    for (i, teil) in s.lokal_mm.windows(2).enumerate() {
        let (a, b) = (teil[0], teil[1]);
        let bogen = s.form == U && i > 0 && i + 3 <= s.lokal_mm.len();
        let extra = if bogen { 0.025 } else { 0. };
        let x = ort(xy(a), 0.);
        let y = ort(xy(b), 0.);
        pruefe(
            geometrie::beton(&e.ringe, xy(a))
                && geometrie::beton(&e.ringe, xy(b))
                && a[2].min(b[2]) + f.dicke_mm / 2. + EPS >= f.eingabe.deckung_mm[0] + r
                && f.dicke_mm / 2. - a[2].max(b[2]) + EPS >= f.eingabe.deckung_mm[1] + r,
            "Stab außerhalb des Betons oder Flächendeckung unterschritten.",
        )?;
        for ring in &e.ringe {
            for (c, d) in paar(ring) {
                pruefe(
                    dist(x, y, c, d) + EPS >= f.eingabe.rand_mm + r,
                    "Deckung am Rand oder an einer Öffnung unterschritten.",
                )?;
            }
        }
        for t in &p.staebe {
            let z = achse(f, l, t.lage);
            if kollidiert(
                a,
                b,
                ort(t.a, z),
                ort(t.b, z),
                r + t.d / 2. + extra,
                f.eingabe.min_licht_fuer_mm(s.d.max(t.d)),
            ) {
                return Err(format!(
                    "Kollision oder fehlender Parallelabstand zu Grundposition {} · {}",
                    t.pos,
                    f.lagnamen()[t.lage]
                ));
            }
        }
        for t in &e.staebe {
            let licht = f.eingabe.min_licht_fuer_mm(s.d.max(t.d));
            let aussen = licht + r + t.d / 2. + 0.05;
            let p0 = t.lokal_mm[0];
            let p1 = t.lokal_mm[t.lokal_mm.len() / 2];
            let p2 = *t.lokal_mm.last().unwrap();
            if (0..3).any(|j| {
                a[j].min(b[j]) > p0[j].max(p1[j]).max(p2[j]) + aussen
                    || a[j].max(b[j]) < p0[j].min(p1[j]).min(p2[j]) - aussen
            }) {
                continue;
            }
            for w in t.lokal_mm.windows(2) {
                if kollidiert(
                    a,
                    b,
                    w[0],
                    w[1],
                    r + t.d / 2. + extra + if t.form == U { 0.025 } else { 0. },
                    licht,
                ) {
                    return Err(format!(
                        "Kollision oder fehlender Parallelabstand zu Zusatzposition {}.",
                        t.pos
                    ));
                }
            }
        }
    }
    Ok(())
}

// Gleicher Rasterursprung, gleiche Außenkontur. Die Lochwirkung wird
// getrennt je Kontur ausgewertet, auch bei ganz entfallenen kurzen Achsen.
fn ersatz(v: &Eingabe, f: &Feld, l: [[f64; 3]; 4], e: &mut Ergebnis) -> R<()> {
    if e.ringe.len() == 1 {
        return Ok(());
    }
    let mut voll = f.clone();
    voll.ringe_mm.truncate(1);
    let grund = geometrie::verlegen(&voll, l)?;
    for (ring, r) in e.ringe.iter().enumerate().skip(1) {
        let [lo, hi] = geometrie::grenzen(r);
        for lage in 0..4 {
            let j = lage % 2;
            let k = 1 - j;
            let mut verloren = vec![];
            for st in grund.staebe.iter().filter(|s| s.lage == lage) {
                let (a, b) = (ort(st.a, 0.), ort(st.b, 0.));
                if st.a[k] + f.eingabe.rand_mm + st.d / 2. < lo[k]
                    || st.a[k] - f.eingabe.rand_mm - st.d / 2. > hi[k]
                {
                    continue;
                }
                if !geometrie::beton(&e.ringe[..1], st.a) {
                    return Err("Referenzachse außerhalb.".into());
                }
                if geometrie::beton(std::slice::from_ref(r), st.a)
                    || paar(r).any(|(c, d)| dist(a, b, c, d) + EPS < f.eingabe.rand_mm + st.d / 2.)
                {
                    verloren.push(st.a[k]);
                }
            }
            if verloren.is_empty() {
                continue;
            }
            verloren.sort_by(f64::total_cmp);
            verloren.dedup_by(|a, b| (*a - *b).abs() < EPS);
            let soll = as_mm(l[lage][0]) * verloren.len() as f64;
            let mut ist = [0.; 2];
            let mut pos = vec![];
            for s in &e.staebe {
                if s.form != L || s.ring != ring {
                    continue;
                }
                let (a, b) = (s.lokal_mm[0], s.lokal_mm[1]);
                if (a[k] - b[k]).abs() > EPS
                    || a[j].min(b[j]) > lo[j] - s.lbd_mm + EPS
                    || a[j].max(b[j]) < hi[j] + s.lbd_mm - EPS
                {
                    continue;
                }
                let z = achse(f, &l, lage);
                // Die Achse darf für die Anrechnung nicht näher an der Plattenmitte liegen.
                if a[2] * z <= 0. || a[2].abs() + EPS < z.abs() {
                    continue;
                }
                let seite = if a[k] < lo[k] && lo[k] - a[k] <= v.streifen {
                    0
                } else if a[k] > hi[k] && a[k] - hi[k] <= v.streifen {
                    1
                } else {
                    continue;
                };
                ist[seite] += as_mm(s.d);
                pos.push(s.pos);
            }
            let titel=format!("Öffnung {ring} · {} · {} unterbrochene Achsen Ø{} · As {:.1} mm² · Ersatz − / + {:.1} / {:.1} mm² · Positionen {:?}",f.lagnamen()[lage],verloren.len(),l[lage][0],soll,ist[0],ist[1],pos);
            if ist.iter().any(|a| a + EPS < soll / 2.) {
                e.fehler.push(format!(
                    "{titel} · je Seite mindestens {:.1} mm² im gewählten Umlenkmodell.",
                    soll / 2.
                ));
            }
            e.hinweise.push(titel);
        }
    }
    e.offen.push("Öffnungen · Lastumlagerung, verbleibende Verankerung der abgeschnittenen Grundstäbe, Schub und Eckrisskräfte separat nachweisen.".into());
    Ok(())
}
fn rand(v: &Eingabe, f: &Feld, e: &mut Ergebnis) -> R<()> {
    for (ri, r) in e.ringe.iter().enumerate() {
        for nr in 0..r.len() {
            let k = basis(&e.ringe, ri, nr)?;
            let id = name(ri, nr);
            let Some(a) = v.kanten.iter().find(|t| t.ring == ri && t.nr == nr) else {
                e.offen.push(format!("{id} · Randbedingung fehlt."));
                continue;
            };
            pruefe(
                beleg(&a.beleg),
                "Randtyp und Beleg für jede gewählte Kante ergänzen.",
            )?;
            e.hinweise.push(format!("{id} · {} · {}", a.art, a.beleg));
            if a.art == ANDERS || a.art == LAGER {
                e.offen.push(format!(
                    "{id} · {} · Anschluss und Ankerführung außerhalb dieser Prüfung.",
                    a.art
                ));
                continue;
            }
            pruefe(
                matches!(a.art.as_str(), FREI | NAH)
                    && a.as_seite > 0.
                    && a.as_seite < 1e6
                    && a.teilung > 0.
                    && a.teilung <= 1000.,
                "Freier Rand · Sollfläche pro Seite und maximalen U-Abstand belegen.",
            )?;
            if f.land == "DE" && f.eingabe.wand {
                let mut anteile = [0f64; 2];
                for (j, as_seite) in anteile.iter_mut().enumerate() {
                    for i in [2 * j, 2 * j + 1] {
                        let phi = f.eingabe.stab_mm[i];
                        let schritt = f.rastergrenze.unwrap_or(f.eingabe.teilung_mm)[i];
                        *as_seite = as_seite.max(as_mm(phi) / schritt / f.dicke_mm);
                    }
                }
                if anteile.into_iter().any(|a| a >= 0.003) {
                    e.hinweise.push(format!("{id} · DE 9.6.4 · Bewehrungsanteil im Nennraster ≥ 0,003 auf mindestens einer Seite. Eckstäbe mit Steckbügeln sichern."));
                }
            }
            let max = if f.land == "DE" && !f.eingabe.wand && a.art == NAH {
                a.teilung.min(100.)
            } else {
                a.teilung
            };
            let mut laengs: [Vec<&Stab>; 2] = Default::default();
            let mut steck = vec![];
            for s in e.staebe.iter().filter(|s| s.ring == ri && s.kante == nr) {
                let x = s.lokal_mm[0];
                if s.form == U {
                    steck.push((dot(minus(x, k.a), k.t), s));
                }
                if s.form == L && dot(minus(x, k.a), k.n) <= v.streifen && x[2].abs() > EPS {
                    laengs[usize::from(x[2] > 0.)].push(s)
                }
            }
            steck.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut groesste = 0f64;
            if let (Some(a), Some(b)) = (steck.first(), steck.last()) {
                groesste = a.0.max(k.len - b.0);
                for w in steck.windows(2) {
                    groesste = groesste.max(w[1].0 - w[0].0)
                }
            }
            if steck.len() < 2 || groesste > max + EPS {
                e.fehler.push(format!("{id} · {} Steckbügel · Abstand einschließlich Rand {:.1} / zulässig {max:.1} mm.",steck.len(),groesste));
            }
            for (seite, liste) in laengs.iter().enumerate() {
                let mut min = f64::INFINITY;
                for &(x, u) in &steck {
                    let a = u.lokal_mm[0];
                    let b = *u.lokal_mm.last().unwrap();
                    let vorn = u
                        .lokal_mm
                        .iter()
                        .map(|&p| dot(minus(p, k.a), k.n))
                        .fold(f64::INFINITY, f64::min);
                    let hinten = dot(minus(a, k.a), k.n);
                    let mut sum = 0.;
                    for s in liste {
                        let p = s.lokal_mm[0];
                        let q = s.lokal_mm[1];
                        let y = dot(minus(p, k.a), k.n);
                        let rad = (s.d + u.d) / 2.;
                        let bogen = (u.rolle_mm.unwrap_or(0.) + u.d) / 2.;
                        if y < vorn + bogen {
                            continue;
                        }
                        if y >= vorn + rad
                            && y <= hinten - rad
                            && p[2] >= a[2] + rad
                            && p[2] <= b[2] - rad
                            && dot(minus(p, k.a), k.t) <= x
                            && dot(minus(q, k.a), k.t) >= x
                        {
                            sum += as_mm(s.d)
                        }
                    }
                    min = min.min(sum);
                }
                if !min.is_finite() {
                    min = 0.
                }
                let text=format!("{id} · Seite {}Z · umfasster Längsstahl mindestens {min:.1} / {:.1} mm² · s,max {groesste:.1} / {max:.1} mm",if seite==0{"−"}else{"+"},a.as_seite);
                if min + EPS < a.as_seite {
                    e.fehler.push(text)
                } else {
                    e.hinweise.push(text)
                }
            }
            e.offen.push(format!("{id} · Längsstabenden am freien Rand und Kraftübertragung an den Ecken gesondert belegen."));
        }
    }
    Ok(())
}
fn berechnen(v: &Eingabe, f: &Feld, p: &geometrie::Verlegung) -> R<Ergebnis> {
    pruefe(
        v.generation == 1
            && matches!(f.land.as_str(), "AT" | "DE")
            && v.land == f.land
            && beleg(&v.norm)
            && beleg(&v.quelle),
        "Land, EC2-Ausgabe der ersten Generation und Projektbelege ergänzen.",
    )?;
    let [fck, fyk, gc, gs, _] = f.eingabe.material();
    pruefe(
        gc >= 1.
            && gs >= 1.
            && v.sigma > 0.
            && v.sigma <= fyk / gs
            && v.fbd > 0.
            && v.fbd <= fck / gc
            && v.lbd > 0.
            && v.lbd <= 1e5
            && v.streifen > 0.
            && v.streifen <= 1e5,
        "σsd, fbd, lbd und anrechenbare Breite prüfen.",
    )?;
    pruefe(
        f.dichte > 0. && f.dichte < 1e5 && f.stahl.trim().len() > 0 && p.staebe.len() <= 30000,
        "Stahl, Dichte oder Grundverlegung prüfen.",
    )?;
    pruefe(
        f.land == "DE" || (v.rolle_faktor >= 1. && v.rolle_faktor <= 50.),
        "AT · Dmin/φ aus Projektfassung erforderlich.",
    )?;
    pruefe(
        !v.gruppen.is_empty() && v.gruppen.len() <= 500 && v.kanten.len() <= 1500,
        "Mindestens eine und höchstens 500 Positionsgruppen anlegen.",
    )?;
    let lagen = ec2::lagen(&f.eingabe, f.dicke_mm)?;
    let mut e = Ergebnis {
        ringe: f.grundriss(),
        ..Default::default()
    };
    geometrie::pruefen(&e.ringe)?;
    for (i, a) in v.kanten.iter().enumerate() {
        basis(&e.ringe, a.ring, a.nr)?;
        pruefe(
            !v.kanten[..i]
                .iter()
                .any(|t| t.ring == a.ring && t.nr == a.nr),
            "Randbedingung doppelt.",
        )?;
    }
    e.hinweise.push(format!("{} · {} · {} · {} · σsd {:.2} MPa · fbd {:.3} MPa · lbd Projekt {:.1} mm · Ersatzstreifen {:.1} mm",f.land,f.region,v.norm,v.quelle,v.sigma,v.fbd,v.lbd,v.streifen));
    pruefe(
        p.staebe.iter().all(|s| {
            s.lage < 4
                && s.d == lagen[s.lage][0]
                && s.start_m == f.global(s.a, achse(f, &lagen, s.lage))
                && s.ende_m == f.global(s.b, achse(f, &lagen, s.lage))
        }),
        "Grundverlegung und Feld stimmen nicht überein.",
    )?;
    let mut seg = 0usize;
    for (index, g) in v.gruppen.iter().enumerate() {
        let pos = p.positionen.len() + index + 1;
        pruefe(
            (1..=1000).contains(&g.anzahl) && e.staebe.len() + g.anzahl <= 3000,
            "Stückzahl prüfen · maximal 3000 Ergänzungsstäbe je Feld.",
        )?;
        for i in 0..g.anzahl {
            let s = g
                .erzeugen(v, f, &e.ringe, pos, i)
                .map_err(|m| format!("Pos. {pos} · {m}"))?;
            seg += s.lokal_mm.len() - 1;
            pruefe(
                seg <= 50000,
                "Mehr als 50 000 Teilstrecken. Randdetails aufteilen.",
            )?;
            kontrolle(&s, f, p, &lagen, &e)
                .map_err(|m| format!("Pos. {pos} · Stab {} · {} · {m}", i + 1, s.bezug))?;
            e.kg += s.kg;
            e.staebe.push(s);
        }
    }
    ersatz(v, f, lagen, &mut e)?;
    rand(v, f, &mut e)?;
    if f.lagerlaenge_mm.is_none() {
        e.offen.push("Lieferlänge nicht festgelegt.".into());
    }
    if f.land == "AT" {
        e.offen.push("ÖNORM · Nationale Rand-, Eck- und Verankerungsregeln anhand der belegten Ausgabe prüfen.".into());
    }
    e.offen.push(if f.eingabe.wand{"Wand · Randstäbe, horizontale und vertikale Mindestbewehrung sowie Querbindung nach 9.6 gesondert prüfen."}else{"Platte · Drillmomente, Eckbewehrung und Anschluss an Auflager nach 9.3 gesondert prüfen."}.into());
    e.offen.push("8.3 und 8.4 · Verbundbedingungen, Spaltzug, Betondruck im Bogen und konstruktive Enddetails separat nachweisen.".into());
    Ok(e)
}
pub(super) fn rechnen(v: &Eingabe, feld: &Feld, plan: &geometrie::Verlegung) -> R<Ergebnis> {
    pruefe(
        v.stand == stand(v, feld, plan),
        "Randdetails nach Änderung erneut prüfen und bestätigen.",
    )?;
    berechnen(v, feld, plan)
}
/// Nach der räumlichen Verlegung den Randnachweis mit allen Positionen
/// wiederholen. Die eigenständige Randstahlberechnung bleibt unverändert.
pub(super) fn anschliessen(
    f: &Feld,
    v: Option<&Eingabe>,
    alt: Option<Ergebnis>,
    a: &crate::wandanschluss::Ergebnis,
) -> R<Ergebnis> {
    let mut daten = v.cloned().unwrap_or_default();
    let mut e = alt.unwrap_or_else(|| Ergebnis {
        ringe: f.grundriss(),
        ..Default::default()
    });
    if v.is_none() {
        if e.ringe.len() > 1 {
            return Err(
                "Zuerst die parallelen Ersatzstäbe der Öffnung im Bereich Randbewehrung anordnen."
                    .into(),
            );
        }
        daten.streifen = a
            .raender
            .iter()
            .map(|q| q.laenge_mm)
            .fold(f.dicke_mm, f64::max);
    }
    for r in &a.raender {
        if let Some(t) = daten
            .kanten
            .iter()
            .find(|t| t.ring == r.ring && t.nr == r.kante)
        {
            pruefe(t.art==r.art&&(r.art!=FREI||(r.teilung_mm<=t.teilung+EPS&&r.as_mm2+EPS>=t.as_seite)),
                "Wandanschluss widerspricht der Randbedingung, Bewehrungsfläche oder Teilung im Randstahl.")?;
        }
    }
    daten.kanten = a
        .raender
        .iter()
        .map(|r| Kante {
            ring: r.ring,
            nr: r.kante,
            art: r.art.clone(),
            beleg: r.beleg.clone(),
            teilung: r.teilung_mm,
            as_seite: r.as_mm2,
        })
        .collect();
    let mut neu = Ergebnis {
        ringe: std::mem::take(&mut e.ringe),
        staebe: std::mem::take(&mut e.staebe),
        kg: e.kg + a.kg,
        ..Default::default()
    };
    if let Some(h) = e.hinweise.first() {
        neu.hinweise.push(h.clone());
    }
    neu.staebe.extend(a.staebe.iter().cloned());
    ersatz(&daten, f, ec2::lagen(&f.eingabe, f.dicke_mm)?, &mut neu)?;
    rand(&daten, f, &mut neu)?;
    if f.lagerlaenge_mm.is_none() {
        neu.offen.push("Lieferlänge nicht festgelegt.".into());
    }
    if f.land == "AT" {
        neu.offen.push("ÖNORM · Nationale Rand-, Eck- und Verankerungsregeln anhand der belegten Ausgabe prüfen.".into());
    }
    neu.offen.push("Wand · Fundament- und Deckenanschlüsse sowie räumliche Schließung außerhalb der dargestellten Wand prüfen.".into());
    neu.offen.push("Spaltzug, örtliche Krafteinleitung, Betonierfolge und Montagereihenfolge am Bauwerk belegen.".into());
    Ok(neu)
}
#[cfg(test)]
mod tests;

#[cfg(test)]
pub(super) fn pruefeingabe(f: &Feld, p: &geometrie::Verlegung) -> Eingabe {
    let params = Eingabe {
        norm: "EC2 1 · synthetische Regelannahme".into(),
        generation: 1,
        land: f.land.clone(),
        quelle: "Test Umlenkung P-01 ohne bauaufsichtliche Geltung".into(),
        sigma: 180.,
        fbd: 2.,
        lbd: 350.,
        rolle_faktor: 4.,
        streifen: 1000.,
        ..Default::default()
    };
    let mut neu = automatik::anordnen(&params, f, p).unwrap();
    assert!(automatik::anordnen(&neu, f, p).is_err());
    neu.stand = stand(&neu, f, p);
    neu
}
