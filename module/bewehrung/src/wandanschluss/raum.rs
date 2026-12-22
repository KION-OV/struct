use super::*;
pub(super) fn plus(a: Ort, b: Ort) -> Ort {
    std::array::from_fn(|i| a[i] + b[i])
}
pub(super) fn minus(a: Ort, b: Ort) -> Ort {
    std::array::from_fn(|i| a[i] - b[i])
}
pub(super) fn mal(a: Ort, f: f64) -> Ort {
    a.map(|x| x * f)
}
pub(super) fn dot(a: Ort, b: Ort) -> f64 {
    (0..3).map(|i| a[i] * b[i]).sum()
}
pub(super) fn len(a: Ort) -> f64 {
    dot(a, a).sqrt()
}
pub(super) fn ort([x, y]: P, z: f64) -> Ort {
    [x, y, z]
}
pub(super) const Z: Ort = [0., 0., 1.];
pub(super) fn ziel(a: Ort, b: Ort, x: f64) -> Ort {
    plus(a, mal(b, x))
}
fn punkt(p: Ort, a: Ort, b: Ort) -> f64 {
    let t = minus(b, a);
    let s = (dot(minus(p, a), t) / dot(t, t).max(1e-20)).clamp(0., 1.);
    len(minus(p, ziel(a, t, s)))
}
fn dist(a: Ort, b: Ort, c: Ort, d: Ort) -> f64 {
    let u = minus(b, a);
    let v = minus(d, c);
    let w = minus(a, c);
    let uu = dot(u, u);
    let vv = dot(v, v);
    let uv = dot(u, v);
    let mut best = punkt(a, c, d)
        .min(punkt(b, c, d))
        .min(punkt(c, a, b))
        .min(punkt(d, a, b));
    let det = uu * vv - uv * uv;
    if det > 1e-14 * uu * vv {
        let s = (dot(v, w) * uv - dot(u, w) * vv) / det;
        let t = (dot(v, w) * uu - dot(u, w) * uv) / det;
        if (0. ..=1.).contains(&s) && (0. ..=1.).contains(&t) {
            best = best.min(len(minus(ziel(a, u, s), ziel(c, v, t))));
        }
    }
    best
}
pub(super) fn paare(r: &[P]) -> impl Iterator<Item = (Ort, Ort)> + '_ {
    r.iter()
        .zip(r.iter().cycle().skip(1))
        .map(|(a, b)| (ort(*a, 0.), ort(*b, 0.)))
}
fn innen(ringe: &[Vec<P>], p: Ort) -> bool {
    ringe
        .iter()
        .flat_map(|r| paare(r))
        .filter(|(a, b)| {
            (a[1] > p[1]) != (b[1] > p[1])
                && p[0] < a[0] + (p[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1])
        })
        .count()
        % 2
        == 1
}
#[derive(Clone, Copy)]
pub(super) struct Kante {
    pub a: Ort,
    pub t: Ort,
    pub n: Ort,
    pub lang: f64,
    pub j: usize,
}
impl Kante {
    pub fn neu(b: &Bezug<'_>, ring: usize, nr: usize) -> R<Self> {
        let r = b.kontur.get(ring).ok_or("Kontur fehlt.")?;
        let a = ort(*r.get(nr).ok_or("Randkante fehlt.")?, 0.);
        let u = minus(ort(r[(nr + 1) % r.len()], 0.), a);
        let lang = len(u);
        gilt(lang > EPS, "Leere Kante.")?;
        let t = mal(u, 1. / lang);
        let s = paare(r)
            .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
            .sum::<f64>()
            .signum()
            * if ring == 0 { 1. } else { -1. };
        let j = usize::from(t[1].abs() < t[0].abs());
        Ok(Self {
            a,
            t,
            n: [-s * t[1], s * t[0], 0.],
            lang,
            j,
        })
    }
    pub fn p(&self, x: f64, y: f64, z: f64) -> Ort {
        ziel(ziel(ziel(self.a, self.t, x), self.n, y), Z, z)
    }
    pub fn x(&self, p: Ort) -> f64 {
        dot(minus(p, self.a), self.t)
    }
    pub fn y(&self, p: Ort) -> f64 {
        dot(minus(p, self.a), self.n)
    }
}
#[derive(Clone, Debug)]
pub(super) struct Form {
    pub punkte: Vec<Ort>,
    pub stich: Vec<f64>,
    pub gerade: Vec<f64>,
    pub winkel: Vec<f64>,
    pub bogen: f64,
    pub rolle: Option<f64>,
    pub d: f64,
}
impl Form {
    pub fn neu(d: f64, p: Ort) -> Self {
        Self {
            punkte: vec![p],
            stich: vec![],
            gerade: vec![],
            winkel: vec![],
            bogen: 0.,
            rolle: None,
            d,
        }
    }
    pub fn linie(&mut self, p: Ort) {
        let l = len(minus(*self.punkte.last().unwrap(), p));
        if l > EPS {
            self.gerade.push(l);
            self.punkte.push(p);
            self.stich.push(0.);
        }
    }
    /// Kreis mit Einheitstangente am Anfang. Die exakte Bogenlänge geht
    /// in die Biegeliste, die gesicherten Sehnen in die Geometrieprüfung.
    pub fn biegen(&mut self, mitte: Ort, tangente: Ort, winkel: f64, zeichen: f64) {
        let u = minus(*self.punkte.last().unwrap(), mitte);
        let r = len(u);
        let n = (winkel / (2. * (1. - STICH / r).acos())).ceil() as usize;
        let n = (n + 1) & !1;
        self.rolle = Some(2. * r - self.d);
        self.winkel.push(zeichen * winkel.to_degrees());
        self.bogen += winkel * r;
        for i in 1..=n {
            let w = winkel * i as f64 / n as f64;
            self.punkte
                .push(ziel(ziel(mitte, u, w.cos()), tangente, r * w.sin()));
            self.stich.push(STICH);
        }
    }
    pub fn laenge(&self) -> f64 {
        self.bogen + self.gerade.iter().sum::<f64>()
    }
}
#[derive(Default, Debug, Serialize, Clone)]
pub(crate) struct Abstand {
    pub deckung_mm: [Option<f64>; 3],
    pub licht_parallel_mm: Option<f64>,
    pub abstand_kreuzung_mm: Option<f64>,
    pub gepruefte_paare: usize,
    pub verworfene_varianten: usize,
}
fn minimum(a: &mut Option<f64>, b: f64) {
    *a = Some(a.map_or(b, |v| v.min(b)));
}
#[derive(Clone)]
struct Koerper {
    pos: usize,
    d: f64,
    achse: Vec<Ort>,
    stich: Vec<f64>,
    min: Ort,
    max: Ort,
}
impl Koerper {
    fn neu(pos: usize, d: f64, achse: Vec<Ort>, stich: Vec<f64>) -> Self {
        let min = std::array::from_fn(|i| achse.iter().map(|p| p[i]).fold(f64::INFINITY, f64::min));
        let max =
            std::array::from_fn(|i| achse.iter().map(|p| p[i]).fold(f64::NEG_INFINITY, f64::max));
        Self {
            pos,
            d,
            achse,
            stich,
            min,
            max,
        }
    }
}
pub(super) struct Raum<'a> {
    b: &'a Bezug<'a>,
    stahl: &'a Stahl,
    deckung: [f64; 3],
    dichte: f64,
    lieferung: Option<f64>,
    eisen: Vec<Koerper>,
    naechste: usize,
    pub abstand: Abstand,
    aufwand: usize,
}
impl<'a> Raum<'a> {
    pub fn neu(k: &'a Kontext<'a>, v: &Eingabe) -> R<Self> {
        let mut eisen = vec![];
        for s in &k.grund {
            let z = k.achse(s.lage);
            eisen.push(Koerper::neu(
                s.pos,
                s.d,
                vec![ort(s.a, z), ort(s.b, z)],
                vec![0.],
            ));
        }
        for s in k.zusatz {
            gilt(s.lokal_mm.len() >= 2, "Unvollständige Zusatzposition.")?;
            let n = s.lokal_mm.len() - 1;
            let mut stich = vec![if s.rolle_mm.is_some() { 0.025 } else { 0. }; n];
            stich[0] = 0.;
            stich[n - 1] = 0.;
            eisen.push(Koerper::neu(s.pos, s.d, s.lokal_mm.clone(), stich));
        }
        let naechste = eisen.iter().map(|s| s.pos).max().unwrap_or_default() + 1;
        Ok(Self {
            b: &k.b,
            stahl: k.stahl,
            deckung: v.deckung_mm,
            dichte: k.dichte,
            lieferung: k.lager,
            eisen,
            naechste,
            abstand: Default::default(),
            aufwand: 50_000_000,
        })
    }
    pub fn pruefen(&mut self, f: &Form) -> R<Abstand> {
        gilt(
            f.punkte.len() >= 2
                && f.punkte.len() <= 500
                && f.punkte.iter().flatten().all(|p| p.abs() < 1e7)
                && f.laenge() > f.d,
            "Ungültige Stabgeometrie.",
        )?;
        gilt(
            self.lieferung.is_none_or(|l| f.laenge() <= l + EPS),
            "Zuschnitt überschreitet die Lieferlänge.",
        )?;
        let mut min = self.abstand.clone();
        let anzahl = f
            .stich
            .len()
            .saturating_mul(self.b.kontur.iter().map(Vec::len).sum::<usize>())
            .saturating_add(self.eisen.len());
        self.aufwand = self.aufwand.saturating_sub(anzahl);
        gilt(
            self.aufwand > 0,
            "Zu viele geometrische Vergleiche. Suche oder Bereich verkleinern.",
        )?;
        let rad = f.d / 2.;
        gilt(
            innen(self.b.kontur, f.punkte[0]),
            "Stab beginnt außerhalb der Wand.",
        )?;
        for (i, s) in f.punkte.windows(2).enumerate() {
            let mut a = s[0];
            let mut b = s[1];
            let unten = self.b.dicke / 2. + a[2].min(b[2]) - rad - f.stich[i];
            let oben = self.b.dicke / 2. - a[2].max(b[2]) - rad - f.stich[i];
            a[2] = 0.;
            b[2] = 0.;
            let stirn = self
                .b
                .kontur
                .iter()
                .flat_map(|r| paare(r))
                .map(|(p, q)| dist(a, b, p, q))
                .fold(f64::INFINITY, f64::min)
                - rad
                - f.stich[i];
            for (j, c) in [unten, oben, stirn].into_iter().enumerate() {
                if c + EPS < self.deckung[j] {
                    return Err(format!(
                        "Deckung {} nur {} statt {} mm.",
                        ["−n", "+n", "am Rand"][j],
                        z(c),
                        z(self.deckung[j])
                    ));
                }
                minimum(&mut min.deckung_mm[j], c);
            }
        }
        let k = Koerper::neu(0, f.d, f.punkte.clone(), f.stich.clone());
        for t in &self.eisen {
            let rad = (k.d + t.d) / 2.;
            let licht = self.stahl.min_licht_fuer_mm(f.d.max(t.d));
            let boxen = rad + licht + 0.1;
            if (0..3).any(|j| k.min[j] > t.max[j] + boxen || t.min[j] > k.max[j] + boxen) {
                continue;
            }
            self.aufwand = self
                .aufwand
                .saturating_sub(f.stich.len().saturating_mul(t.stich.len()));
            gilt(
                self.aufwand > 0,
                "Zu viele Kollisionsprüfungen. Suchraum oder Anzahl der Haken reduzieren.",
            )?;
            for (i, x) in f.punkte.windows(2).enumerate() {
                for (j, y) in t.achse.windows(2).enumerate() {
                    if (0..3).any(|n| {
                        x[0][n].min(x[1][n]) > y[0][n].max(y[1][n]) + boxen
                            || y[0][n].min(y[1][n]) > x[0][n].max(x[1][n]) + boxen
                    }) {
                        continue;
                    }
                    let a = minus(x[1], x[0]);
                    let b = minus(y[1], y[0]);
                    let parallel = f.stich[i] == 0.
                        && t.stich[j] == 0.
                        && dot(a, b).abs() >= (1. - 1e-9) * len(a) * len(b);
                    let frei = dist(x[0], x[1], y[0], y[1]) - rad - f.stich[i] - t.stich[j];
                    min.gepruefte_paare += 1;
                    if frei + EPS < if parallel { licht } else { 0. } {
                        return Err(format!(
                            "{} mit Pos. {} · {} mm licht, mindestens {} mm.",
                            if parallel {
                                "Parallelabstand"
                            } else {
                                "Kollision"
                            },
                            t.pos,
                            z(frei),
                            z(if parallel { licht } else { 0. })
                        ));
                    }
                    minimum(
                        if parallel {
                            &mut min.licht_parallel_mm
                        } else {
                            &mut min.abstand_kreuzung_mm
                        },
                        frei,
                    );
                }
            }
        }
        Ok(min)
    }
    pub fn verworfen(&mut self) -> R<()> {
        self.abstand.verworfene_varianten += 1;
        gilt(
            self.aufwand > 0 && self.abstand.verworfene_varianten < 40000,
            "Anordnung zu aufwändig. Suchfenster verkleinern oder Lagen und Randabstände ändern.",
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub fn setzen(
        &mut self,
        e: &mut Ergebnis,
        f: Form,
        min: Abstand,
        ring: usize,
        kante: usize,
        art: &str,
        bezug: String,
        schenkel: Option<f64>,
        hoehe: Option<f64>,
        lbd: f64,
    ) -> R<usize> {
        gilt(
            e.staebe.len() < 3000,
            "Über 3000 Anschlussstäbe. Wandabschnitte trennen.",
        )?;
        self.abstand = min;
        let mm = f.laenge();
        let kg = mm * as_mm2(f.d) * self.dichte * 1e-9;
        let pos = if let Some(g) = e.positionen.iter_mut().find(|q| {
            q.form == art
                && q.bezug == bezug
                && (q.d_mm - f.d).abs() < EPS
                && (q.laenge_mm - mm).abs() < EPS
                && q.winkel_grad == f.winkel
                && q.gerade_mm.len() == f.gerade.len()
                && q.gerade_mm
                    .iter()
                    .zip(&f.gerade)
                    .all(|(a, b)| (a - b).abs() < EPS)
        }) {
            g.anzahl += 1;
            g.kg += kg;
            g.pos
        } else {
            let pos = self.naechste;
            self.naechste += 1;
            e.positionen.push(Position {
                pos,
                bezug: bezug.clone(),
                form: art.into(),
                anzahl: 1,
                d_mm: f.d,
                laenge_mm: mm,
                kg,
                gerade_mm: f.gerade.clone(),
                rolle_mm: f.rolle,
                winkel_grad: f.winkel,
                bogen_mm: f.bogen,
            });
            pos
        };
        let punkte_m = f.punkte.iter().map(|p| self.b.welt(*p)).collect();
        self.eisen
            .push(Koerper::neu(pos, f.d, f.punkte.clone(), f.stich));
        e.kg += kg;
        e.staebe.push(Stab {
            pos,
            form: art.into(),
            bezug,
            d: f.d,
            mm,
            kg,
            lokal_mm: f.punkte,
            punkte_m,
            rolle_mm: f.rolle,
            schenkel_mm: schenkel,
            achshoehe_mm: hoehe,
            ring,
            kante,
            lbd_mm: lbd,
        });
        Ok(pos)
    }
}
