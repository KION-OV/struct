use super::*;
pub(super) type XY = [f64; 2];
pub(super) fn xy(a: usize, u: f64, v: f64) -> XY {
    if a == 0 {
        [u, v]
    } else {
        [v, u]
    }
}
pub(super) fn ort(q: XY, z: f64) -> Punkt {
    [q[0], q[1], z]
}
pub(super) fn nah(a: f64, b: f64) -> bool {
    (a - b).abs() < EPS
}
fn gleich(a: XY, b: XY) -> bool {
    nah(a[0], b[0]) && nah(a[1], b[1])
}
fn grenzen(r: &[XY], a: usize) -> XY {
    [
        r.iter().map(|p| p[a]).fold(f64::INFINITY, f64::min),
        r.iter().map(|p| p[a]).fold(f64::NEG_INFINITY, f64::max),
    ]
}
pub(super) fn kanten(r: &[XY]) -> impl Iterator<Item = (XY, XY)> + '_ {
    r.iter()
        .copied()
        .zip(r.iter().copied().cycle().skip(1))
        .take(r.len())
}
pub(super) fn innen(p: XY, r: &[XY]) -> bool {
    kanten(r)
        .filter(|(a, b)| (a[1] > p[1]) != (b[1] > p[1]) && a[0] > p[0])
        .count()
        % 2
        == 1
}
fn enthaelt(p: XY, r: &[XY]) -> bool {
    innen(p, r)
        || kanten(r).any(|(a, b)| {
            (0..2).all(|i| p[i] >= a[i].min(b[i]) - EPS && p[i] <= a[i].max(b[i]) + EPS)
        })
}
fn pruefe(r: &[XY]) -> R<()> {
    fordern(
        (4..=80).contains(&r.len())
            && r.iter().flatten().all(|v| v.abs() < 1e5)
            && kanten(r).all(|(a, b)| nah(a[0], b[0]) != nah(a[1], b[1])),
        "Geschlossene, achsparallele Kontur mit 4 bis 80 Eckpunkten erforderlich.",
    )?;
    crate::polygon::pruefe_ring_xy(&r.iter().map(|&q| ort(q, 0.)).collect::<Vec<_>>())
}
pub(super) fn flaeche(r: &[XY]) -> f64 {
    kanten(r)
        .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
        .sum::<f64>()
        / 2.
}
pub(super) fn teile(min: f64, max: f64, werte: impl IntoIterator<Item = f64>) -> Vec<XY> {
    let mut x = vec![min, max];
    x.extend(
        werte
            .into_iter()
            .filter(|v| *v > min + EPS && *v < max - EPS),
    );
    x.sort_by(f64::total_cmp);
    x.dedup_by(|a, b| nah(*a, *b));
    x.windows(2).map(|p| [p[0], p[1]]).collect()
}
pub(super) fn mitte(v: XY) -> f64 {
    (v[0] + v[1]) * 0.5
}
pub(super) fn laenge(v: XY) -> f64 {
    v[1] - v[0]
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Typ {
    #[default]
    Flach,
    SattelX,
    SattelY,
    PultX,
    PultY,
}
impl Typ {
    pub fn achse(self) -> usize {
        usize::from(matches!(self, Self::PultY | Self::SattelY))
    }
    pub fn sattel(self) -> bool {
        matches!(self, Self::SattelX | Self::SattelY)
    }
    pub fn pult(self) -> bool {
        matches!(self, Self::PultX | Self::PultY)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Dach {
    pub id: String,
    pub name: String,
    pub ring: Vec<XY>,
    pub form: Typ,
    pub z: f64,
    pub alpha: f64,
    pub first: f64,
    pub spann: usize,
    pub waende: Vec<String>,
}
impl Dach {
    pub fn mass(&self, a: usize) -> XY {
        grenzen(&self.ring, a)
    }
    pub fn groesse(&self, a: usize) -> f64 {
        laenge(self.mass(a))
    }
    pub fn hoehe(&self, q: XY) -> f64 {
        let a = self.form.achse();
        let k = self.alpha.to_radians().tan();
        if self.form.sattel() {
            let [l, r] = self.mass(a);
            self.z + k * ((r - self.first).max(self.first - l) - (q[a] - self.first).abs())
        } else if self.form.pult() {
            let [l, r] = self.mass(a);
            self.z + k.abs() * if k >= 0. { q[a] - l } else { r - q[a] }
        } else {
            self.z
        }
    }
    pub fn oben(&self) -> f64 {
        let a = self.form.achse();
        let u = if self.form.sattel() {
            self.first
        } else {
            self.mass(a)[usize::from(self.alpha >= 0.)]
        };
        self.hoehe(xy(a, u, 0.))
    }
    pub fn gefaelle(&self, q: XY) -> f64 {
        let k = self.alpha.to_radians().tan();
        if self.form.sattel() && q[self.form.achse()] > self.first {
            -k
        } else {
            k
        }
    }
    pub fn normalkraft(&self, q: XY) -> Punkt {
        let a = self.form.achse();
        let k = self.gefaelle(q);
        let c = (1. + k * k).sqrt().recip();
        ort(xy(a, k * c, 0.), -c)
    }
    pub fn automatische_waende(&mut self, s: &System) -> R<()> {
        pruefe(&self.ring)?;
        let kandidaten: Vec<_> = s
            .teile
            .iter()
            .filter_map(Wand::lesen)
            .filter(|w| {
                w.z[1] <= self.z + EPS
                    && [w.u[0], w.u[1], mitte(w.u)]
                        .into_iter()
                        .all(|u| enthaelt(w.ort(u), &self.ring))
            })
            .collect();
        let z = kandidaten
            .iter()
            .map(|w| w.z[1])
            .fold(f64::NEG_INFINITY, f64::max);
        self.waende = kandidaten
            .iter()
            .filter(|w| nah(w.z[1], z))
            .map(|w| w.id.clone())
            .collect();
        fordern(
            !self.waende.is_empty(),
            format!(
                "{} · Keine tragenden Wandköpfe bei z ≤ {:.3} m gefunden.",
                self.name, self.z
            ),
        )
    }
}

pub(super) fn plan(p: &Plan, s: &System) -> Vec<R<Dach>> {
    let f = p.klimaeinheit;
    p.klimakoerper
        .iter()
        .filter(|k| k["kind"] == "roof" || k["kind"] == "slab")
        .map(|k| {
            let id = k["id"].as_str().ok_or("PLAN-Kennung fehlt.")?;
            let name = k["label"].as_str().unwrap_or(id);
            let wert = |key: &str| {
                k[key]
                    .as_f64()
                    .ok_or_else(|| format!("{name} · {key} fehlt."))
            };
            let z = match &k["level"] {
                Value::Null => 0.,
                Value::String(n) => {
                    let mut g = p.geschosse.iter().filter(|g| {
                        g.kennung == *n || g.kennung.strip_prefix("storey/") == Some(n.as_str())
                    });
                    match (g.next(), g.next()) {
                        (Some(x), None) => x.ffb,
                        _ => {
                            return Err(format!(
                                "{name} · PLAN-Geschoss {n} fehlt oder ist mehrdeutig."
                            ))
                        }
                    }
                }
                _ => return Err(format!("{name} · Ungültiger Höhenbezug.")),
            } + f * wert("z")?;
            fordern(
                k["cuts"].as_array().is_some_and(Vec::is_empty),
                format!("{name} · Dachöffnungen und Einschnitte separat nachweisen."),
            )?;
            let ring = serde_json::from_value::<Vec<crate::plan::Pt>>(k["ring"].clone())
                .map_err(|_| format!("{name} · PLAN-Ring prüfen."))?
                .into_iter()
                .map(|q| [f * q.x, f * q.y])
                .collect();
            let mut d = Dach {
                id: id.into(),
                name: name.into(),
                ring,
                z,
                ..Dach::default()
            };
            pruefe(&d.ring)?;
            if k["kind"] == "roof" {
                let theta = wert("angle")?;
                d.form = if nah(theta, 90.) {
                    Typ::SattelX
                } else if nah(theta, 0.) || nah(theta, 180.) {
                    Typ::SattelY
                } else {
                    return Err(format!("{name} · First liegt schief zu X und Y."));
                };
                d.spann = d.form.achse();
                d.alpha = wert("pitch")?;
                let [l, r] = d.mass(d.spann);
                let u = wert("ridge")?;
                d.first = if nah(theta, 0.) {
                    l + u * (r - l)
                } else {
                    r - u * (r - l)
                };
            }
            let _ = d.automatische_waende(s);
            Ok(d)
        })
        .collect()
}
#[derive(Clone, Debug)]
pub(super) struct Wand {
    pub id: String,
    pub a: usize,
    pub ort_fest: f64,
    pub u: XY,
    pub z: XY,
}
impl Wand {
    pub fn lesen(t: &Körper) -> Option<Self> {
        if t.rolle != Rolle::Tragend
            || !t.flaeche
            || t.kontur.len() != 4
            || t.gesperrt
            || t.versatz
                .unwrap_or_default()
                .into_iter()
                .any(|v| v.abs() > EPS)
        {
            return None;
        }
        let mut r = [[0.; 2]; 3];
        for i in 0..3 {
            r[i] = [
                t.kontur.iter().map(|q| q[i]).fold(f64::INFINITY, f64::min),
                t.kontur
                    .iter()
                    .map(|q| q[i])
                    .fold(f64::NEG_INFINITY, f64::max),
            ];
        }
        let a = usize::from(laenge(r[0]) < EPS);
        if laenge(r[a]) < EPS || laenge(r[2]) < EPS || laenge(r[1 - a]) > EPS {
            return None;
        }
        for u in r[a] {
            for z in r[2] {
                if !t.kontur.iter().any(|q| nah(q[a], u) && nah(q[2], z)) {
                    return None;
                }
            }
        }
        Some(Self {
            id: t.id.clone(),
            a,
            u: r[a],
            ort_fest: r[1 - a][0],
            z: r[2],
        })
    }
    pub fn ort(&self, u: f64) -> XY {
        xy(self.a, u, self.ort_fest)
    }
    pub fn trifft(&self, u: f64) -> bool {
        self.u[0] - EPS <= u && u <= self.u[1] + EPS
    }
}

#[derive(Clone, Debug, Serialize)]
pub(super) enum Kanal {
    Wand { id: String },
    Oeffnung { id: String, eck: [Punkt; 2] },
    Giebel { id: String },
    Dach { achse: usize, linien: [String; 2] },
}
#[derive(Clone, Debug)]
pub(super) struct Schnitt {
    pub ring: Vec<XY>,
    pub kanten: Vec<Wand>,
    pub z: f64,
}
impl Schnitt {
    fn lesen(d: &Dach, w: &[Wand]) -> R<Self> {
        fordern(
            (4..=80).contains(&d.waende.len()),
            format!(
                "{} · Geschlossene Wandkopfgruppe mit mindestens vier Schalen auswählen.",
                d.name
            ),
        )?;
        let mut rest = Vec::new();
        for id in &d.waende {
            let a = w
                .iter()
                .find(|q| q.id == *id)
                .ok_or_else(|| format!("{id} · Gerade tragende Wandschale fehlt."))?;
            rest.push(a.clone());
        }
        let start = rest.remove(0);
        let z = start.z[1];
        let mut ring = vec![start.ort(start.u[0])];
        let mut aktuell = start.ort(start.u[1]);
        let mut rand = vec![start];
        while !rest.is_empty() {
            let treffer: Vec<_> = rest
                .iter()
                .enumerate()
                .filter(|(_, r)| r.u.into_iter().any(|u| gleich(aktuell, r.ort(u))))
                .map(|(i, _)| i)
                .collect();
            fordern(
                treffer.len() == 1,
                format!(
                    "{} · Wandköpfe bei {:.3}/{:.3} m bilden keinen eindeutigen Umlauf.",
                    d.name, aktuell[0], aktuell[1]
                ),
            )?;
            let a = rest.remove(treffer[0]);
            fordern(
                nah(a.z[1], z),
                format!("{} · Wandköpfe liegen nicht auf einer Ebene.", d.name),
            )?;
            ring.push(aktuell);
            aktuell = if gleich(aktuell, a.ort(a.u[0])) {
                a.ort(a.u[1])
            } else {
                a.ort(a.u[0])
            };
            rand.push(a);
        }
        fordern(
            gleich(aktuell, ring[0]),
            format!("{} · Wandkopf-Ring ist offen.", d.name),
        )?;
        pruefe(&ring)?;
        fordern(
            z <= d.z + EPS,
            format!("{} · Wandkopf über der tiefsten Dachkante.", d.name),
        )?;
        if flaeche(&ring) < 0. {
            ring[1..].reverse();
            rand.reverse()
        }
        for (u, v) in kanten(&ring) {
            fordern(
                enthaelt(u, &d.ring)
                    && enthaelt([(u[0] + v[0]) * 0.5, (u[1] + v[1]) * 0.5], &d.ring),
                format!(
                    "{} · Dach überdeckt den Wandkopf nicht vollständig.",
                    d.name
                ),
            )?;
        }
        Ok(Self {
            ring,
            kanten: rand,
            z,
        })
    }
    pub fn normal(&self, i: usize) -> XY {
        let [x, y] = self.ring[i];
        let [x1, y1] = self.ring[(i + 1) % self.ring.len()];
        [
            (y1 - y).signum() * if nah(y, y1) { 0. } else { 1. },
            (x - x1).signum() * if nah(x, x1) { 0. } else { 1. },
        ]
    }
    pub fn linien(&self, a: usize, p: XY) -> R<Kanal> {
        // Tragstreifen normal zu den gewählten Auflagerlinien. Außerhalb der Stirnwand
        // gilt die angrenzende Randachse, ohne den Lastangriff zu verschieben.
        let v = 1 - a;
        let [l, r] = grenzen(&self.ring, v);
        let b = p[v].clamp(l + EPS, r - EPS);
        let mut linien: Vec<_> = self
            .kanten
            .iter()
            .filter(|w| w.a == v && b > w.u[0] && b < w.u[1])
            .collect();
        linien.sort_by(|x, y| x.ort_fest.total_cmp(&y.ort_fest));
        fordern(
            linien.len() >= 2 && linien.len() % 2 == 0,
            "Tragrichtung trifft keine zusammengehörigen Auflagerlinien.",
        )?;
        let [links, rechts] = linien
            .chunks_exact(2)
            .min_by(|x, y| {
                let abstand = |k: &[&Wand]| (p[a] - p[a].clamp(k[0].ort_fest, k[1].ort_fest)).abs();
                abstand(x).total_cmp(&abstand(y))
            })
            .map(|q| [q[0], q[1]])
            .unwrap();
        let l = rechts.ort_fest - links.ort_fest;
        fordern(
            l > EPS && (p[a] - p[a].clamp(links.ort_fest, rechts.ort_fest)).abs() <= 0.5 * l + EPS,
            "Kraganteil überschreitet die halbe Feldweite. Eigenes Dachmodell erforderlich.",
        )?;
        Ok(Kanal::Dach {
            achse: a,
            linien: [links.id.clone(), rechts.id.clone()],
        })
    }
}

#[derive(Clone, Debug)]
pub(super) struct Haus {
    pub wand: Vec<Wand>,
    pub schnitt: Vec<Schnitt>,
    pub boden: f64,
}
impl Haus {
    pub fn neu(e: &Eingabe, s: &System, p: &Plan) -> R<Self> {
        let boden = zahl(e.boden, "Geländez in Modellkoordinaten [m]", -1e4, 1e4)?;
        fordern(
            (1..=12).contains(&e.daecher.len()),
            "Eine bis zwölf ausgesteifte Dachebenen zuordnen.",
        )?;
        let wand: Vec<_> = s.teile.iter().filter_map(Wand::lesen).collect();
        let plan = plan(p, s);
        let mut ids = BTreeSet::new();
        let mut schnitt: Vec<Schnitt> = vec![];
        for d in &e.daecher {
            fordern(
                !d.id.trim().is_empty() && !d.name.trim().is_empty() && ids.insert(&d.id),
                "Dachname und eindeutige Kennung angeben.",
            )?;
            fordern(
                d.spann < 2 && d.z.is_finite() && d.z > boden && d.z < 1e5,
                "Dachhöhe oder Tragrichtung prüfen.",
            )?;
            pruefe(&d.ring)?;
            if d.form.sattel() {
                let [l, r] = d.mass(d.form.achse());
                fordern(
                    (1.0..=80.).contains(&d.alpha) && d.first > l + EPS && d.first < r - EPS,
                    format!("{} · Firstlage oder Neigung prüfen.", d.name),
                )?;
            } else if d.form.pult() {
                fordern(
                    (1.0..=80.).contains(&d.alpha.abs()),
                    "Pultneigung muss 1 bis 80° betragen.",
                )?;
            } else {
                fordern(d.alpha == 0., "Flachdach muss waagrecht sein.")?
            }
            if !d.id.starts_with("FREI-") {
                let mut f = plan
                    .iter()
                    .filter_map(|v| v.as_ref().ok())
                    .filter(|q| q.id == d.id);
                let mut original = f
                    .next()
                    .ok_or_else(|| format!("{} · PLAN-Volumen fehlt.", d.name))?
                    .clone();
                original.spann = d.spann;
                original.waende = d.waende.clone();
                fordern(
                    f.next().is_none() && original == *d,
                    format!(
                        "{} · PLAN-Geometrie geändert oder mehrdeutig. Erneut zuordnen.",
                        d.name
                    ),
                )?;
            }
            let r = Schnitt::lesen(d, &wand)?;
            fordern(r.z > boden + EPS, "Wandkopf auf oder unter Gelände.")?;
            for alt in &schnitt {
                fordern(
                    !ueberschneidung(&alt.ring, &r.ring),
                    "Doppelt belegter Innenraum. Dachebenen und Umläufe prüfen.",
                )?;
            }
            pruefe_deckung(&r.ring, &d.ring)?;
            schnitt.push(r);
        }
        Ok(Self {
            wand,
            schnitt,
            boden,
        })
    }
}

fn pruefe_deckung(innenring: &[XY], dach: &[XY]) -> R<()> {
    for (p, _) in raster(innenring, dach) {
        if innen(p, innenring) && !innen(p, dach) {
            return Err("Ein Teil des Wandgrundrisses besitzt keine Dachfläche.".into());
        }
    }
    Ok(())
}
fn ueberschneidung(a: &[XY], b: &[XY]) -> bool {
    raster(a, b)
        .iter()
        .any(|(p, _)| innen(*p, a) && innen(*p, b))
}
fn raster(a: &[XY], b: &[XY]) -> Vec<(XY, f64)> {
    let schnitt = |i: usize| {
        let [l, r] = grenzen(a, i);
        teile(l, r, a.iter().chain(b).map(|q| q[i]))
    };
    let mut f = vec![];
    let y = schnitt(1);
    for x in schnitt(0) {
        for v in &y {
            f.push(([mitte(x), mitte(*v)], laenge(x) * laenge(*v)))
        }
    }
    f
}
pub(super) fn dachfelder(
    d: &Dach,
    sch: &Schnitt,
    extra: &[Vec<f64>; 2],
    a: usize,
    mut f: impl FnMut(XY, [Punkt; 4], Kanal) -> R<()>,
) -> R<()> {
    let schnitt = |i: usize| {
        let [l, r] = d.mass(i);
        teile(
            l,
            r,
            d.ring
                .iter()
                .chain(&sch.ring)
                .map(|q| q[i])
                .chain(extra[i].iter().copied())
                .chain((d.form.sattel() && i == d.form.achse()).then_some(d.first)),
        )
    };
    let y = schnitt(1 - a);
    let mut sum = 0.;
    let x = schnitt(a);
    fordern(x.len() * y.len() <= 25000, "Zu viele Dachstreifen.")?;
    for u in x {
        for &v in &y {
            let p = xy(a, mitte(u), mitte(v));
            if !innen(p, &d.ring) {
                continue;
            }
            let punkt = |x: usize, y: usize| {
                let q = xy(a, u[x], v[y]);
                ort(q, d.hoehe(q))
            };
            let ecken = [punkt(0, 0), punkt(1, 0), punkt(1, 1), punkt(0, 1)];
            let k = sch.linien(d.spann, p)?;
            f(p, ecken, k)?;
            sum += laenge(u) * laenge(v);
        }
    }
    let soll = flaeche(&d.ring).abs();
    fordern(
        (sum - soll).abs() < 1e-6 * (1. + soll),
        "Dachflächen nicht vollständig integriert.",
    )
}
