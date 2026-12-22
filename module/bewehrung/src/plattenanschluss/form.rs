use super::*;
pub(super) fn add(a: Ort, b: Ort) -> Ort {
    std::array::from_fn(|i| a[i] + b[i])
}
pub(super) fn mal(a: Ort, x: f64) -> Ort {
    a.map(|v| v * x)
}
pub(super) fn len(a: Ort) -> f64 {
    dot(a, a).sqrt()
}
pub(super) fn ziel(a: Ort, b: Ort, x: f64) -> Ort {
    add(a, mal(b, x))
}
pub(super) fn ort(p: Punkt) -> Ort {
    [p[0], p[1], 0.]
}
pub(super) fn xy(p: Ort) -> Punkt {
    [p[0], p[1]]
}
pub(super) fn kanten(r: &[Punkt]) -> impl Iterator<Item = (Ort, Ort)> + '_ {
    r.iter()
        .zip(r.iter().cycle().skip(1))
        .map(|(&a, &b)| (ort(a), ort(b)))
}
fn punkt(p: Ort, a: Ort, b: Ort) -> f64 {
    let t = minus(b, a);
    let s = (dot(minus(p, a), t) / dot(t, t).max(1e-18)).clamp(0., 1.);
    len(minus(p, ziel(a, t, s)))
}
pub(super) fn dist(a: Ort, b: Ort, c: Ort, d: Ort) -> f64 {
    let u = minus(b, a);
    let v = minus(d, c);
    let w = minus(a, c);
    let (a2, b2, s) = (dot(u, u), dot(v, v), dot(u, v));
    let mut m = punkt(a, c, d)
        .min(punkt(b, c, d))
        .min(punkt(c, a, b))
        .min(punkt(d, a, b));
    let det = a2 * b2 - s * s;
    if det > a2 * b2 * 1e-14 {
        let g = (dot(v, w) * s - dot(u, w) * b2) / det;
        let h = (dot(v, w) * a2 - dot(u, w) * s) / det;
        if (0. ..=1.).contains(&g) && (0. ..=1.).contains(&h) {
            m = m.min(len(minus(ziel(a, u, g), ziel(c, v, h))))
        }
    }
    m
}
fn innen(r: &[Vec<Punkt>], p: Punkt) -> bool {
    r.iter()
        .flat_map(|q| kanten(q))
        .filter(|(a, b)| {
            (a[1] > p[1]) != (b[1] > p[1])
                && p[0] < a[0] + (p[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1])
        })
        .count()
        % 2
        == 1
}
#[derive(Debug, Serialize, Default)]
pub(super) struct Achsen {
    pub null_m: Ort,
    pub richtung: [Ort; 3],
    pub wand: Vec<Vec<Punkt>>,
    pub platte: Vec<Vec<Punkt>>,
    pub wand_mm: f64,
    pub platte_mm: f64,
    pub rand: f64,
    pub von_y: f64,
    pub bis_y: f64,
    pub j: usize,
    pub lauf_mm: f64,
    pub unten: bool,
    pub seite: i32,
    pub stirn: usize,
}
impl Achsen {
    pub fn lokal(&self, p: Ort) -> Ort {
        let d = mal(minus(p, self.null_m), 1e3);
        self.richtung.map(|t| dot(t, d))
    }
    pub fn welt(&self, p: Ort) -> Ort {
        std::array::from_fn(|i| {
            self.null_m[i]
                + (0..3)
                    .map(|j| self.richtung[j][i] * p[j] * 1e-3)
                    .sum::<f64>()
        })
    }
    pub fn breite(&self) -> f64 {
        self.bis_y - self.von_y
    }
    pub fn neu(s: &Feld, w: &Feld, v: &Eingabe) -> R<Self> {
        gilt(
            s.achsen[2][2] >= 1. - 1e-9 && w.achsen[1][2] >= 1. - 1e-9 && w.winkel_grad.abs() < EPS,
            "Waagrechte Platte und lotrechte Wand mit lokalen Vertikalstäben erforderlich.",
        )?;
        let t = w.achsen[0];
        let n = w.achsen[2];
        gilt(
            matches!(v.seite, -1 | 1),
            "Richtung zum Platteninneren wählen.",
        )?;
        let u = mal(n, v.seite as f64);
        let null = w.nullpunkt_m;
        let s0 = s.nullpunkt_m[2];
        let rand = w.ringe_mm.first().ok_or("Wandkontur fehlt.")?;
        let [lo, hi] = geometrie::grenzen(rand);
        let delta = 1e3 * (s0 - null[2]);
        let oben = (delta - hi[1]).abs() < 0.1;
        gilt(
            oben || (delta - lo[1]).abs() < 0.1,
            "Wandfuß oder -kopf liegt nicht auf der Plattenmittelebene.",
        )?;
        let z = if oben { -1. } else { 1. };
        let m = ziel(null, t, lo[0] * 1e-3);
        let (sin, cos) = s.winkel_grad.to_radians().sin_cos();
        let px = add(mal(s.achsen[0], cos), mal(s.achsen[1], sin));
        let py = kreuz(s.achsen[2], px);
        let j = if dot(px, u).abs() > 1. - 1e-9 {
            0
        } else if dot(py, u).abs() > 1. - 1e-9 {
            1
        } else {
            return Err(
                "Die verlegten Plattenstäbe müssen parallel und rechtwinklig zur Wand liegen."
                    .into(),
            );
        };
        let mut b = Self {
            null_m: [m[0], m[1], s0 + z * s.dicke_mm * 0.0005],
            richtung: [t, u, [0., 0., z]],
            wand_mm: w.dicke_mm,
            platte_mm: s.dicke_mm,
            lauf_mm: hi[0] - lo[0],
            j,
            unten: !oben,
            seite: v.seite,
            ..Default::default()
        };
        let proj = |f: &Feld, index: usize| {
            f.grundriss()
                .iter()
                .map(|r| {
                    r.iter()
                        .map(|&p| {
                            let x = b.lokal(f.global(p, 0.));
                            [x[0], x[index]]
                        })
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>()
        };
        let pl = proj(s, 1);
        let wa = proj(w, 2);
        b.platte = pl;
        b.wand = wa;
        gilt(
            wert(v.von_mm, 0., b.lauf_mm) && wert(v.bis_mm, v.von_mm + 250., b.lauf_mm + EPS),
            "Abschnitt ab linkem Wandende in lokaler X-Richtung angeben, mindestens 250 mm.",
        )?;
        let mut kandidaten = vec![];
        for (i, (a, c)) in kanten(&b.platte[0]).enumerate() {
            if (a[1] - c[1]).abs() > EPS
                || a[0].min(c[0]) > v.von_mm + EPS
                || a[0].max(c[0]) < v.bis_mm - EPS
                || a[1] >= b.wand_mm * 0.5 - EPS
                || a[1] < -b.wand_mm * 2.
            {
                continue;
            }
            if innen(&b.platte, [(v.von_mm + v.bis_mm) * 0.5, a[1] + 0.1]) {
                kandidaten.push((a[1], i));
            }
        }
        gilt(kandidaten.len()==1,"Keine eindeutige Plattenstirn für den gewählten Wandabschnitt. Richtung, Beginn, Ende und einspringende Ecken prüfen.")?;
        (b.rand, b.stirn) = kandidaten[0];
        b.von_y = b.rand.max(-b.wand_mm * 0.5);
        b.bis_y = b.wand_mm * 0.5;
        let fl = [v.von_mm, v.bis_mm, b.von_y, b.bis_y];
        let f = [fl[0] + 0.01, fl[1] - 0.01, fl[2] + 0.01, fl[3] - 0.01];
        gilt(b.breite()>=60.&&innen(&b.platte,[(fl[0]+fl[1])/2.,(fl[2]+fl[3])/2.])&&
            !b.platte.iter().flat_map(|r|kanten(r)).any(|(a,c)|schneidet(a,c,f)),"Auflager schmaler als 60 mm, unterbrochen oder im Bereich einer Plattenöffnung. In getrennte Abschnitte aufteilen.")?;
        let f = [v.von_mm + 0.01, v.bis_mm - 0.01, 0.01, 1.];
        gilt(
            innen(&b.wand, [(fl[0] + fl[1]) / 2., 0.5])
                && !b
                    .wand
                    .iter()
                    .flat_map(|r| kanten(r))
                    .any(|(a, c)| schneidet(a, c, f)),
            "Die Wand ist an der Fuge unterbrochen. Anschluss an den Öffnungsrändern aufteilen.",
        )?;
        Ok(b)
    }
    /// Die Wand endet an der echten Plattenfläche. Im Durchdringungsbereich
    /// darf die Fuge nur dort durchquert werden, wo beide Querschnitte tragen.
    pub fn deckung(&self, f: &Form, c: f64) -> R<f64> {
        let mut min = f64::INFINITY;
        for (i, ab) in f.orte.windows(2).enumerate() {
            let abzug = f.d * 0.5 + f.stich[i];
            let (a, b) = (ab[0], ab[1]);
            let (lo, hi) = (a[2].min(b[2]), a[2].max(b[2]));
            let deck = c + abzug;
            if lo < deck {
                let p = ort(xy(a));
                let q = ort(xy(b));
                gilt(
                    innen(&self.platte, xy(p)),
                    "Anschluss außerhalb der Platte oder innerhalb einer Aussparung.",
                )?;
                let stein = self
                    .platte
                    .iter()
                    .flat_map(|r| kanten(r))
                    .map(|(x, y)| dist(p, q, x, y))
                    .fold(f64::INFINITY, f64::min);
                min = min.min(stein.min(lo + self.platte_mm) - abzug);
            }
            if hi > -deck {
                let p = [a[0], a[2].max(0.), 0.];
                let q = [b[0], b[2].max(0.), 0.];
                let r = self.wand_mm * 0.5 - a[1].abs().max(b[1].abs());
                gilt(
                    innen(&self.wand, xy(p)),
                    "Stab außerhalb der Wand oder innerhalb einer Wandöffnung.",
                )?;
                let stein = self
                    .wand
                    .iter()
                    .flat_map(|r| kanten(r))
                    .map(|(x, y)| dist(p, q, x, y))
                    .fold(f64::INFINITY, f64::min);
                min = min.min(r.min(stein) - abzug);
            }
        }
        gilt(
            min + EPS >= c,
            format!(
                "Deckung nur {} mm statt {} mm. Rand, Öffnung, Wandhöhe oder Tiefe prüfen.",
                z(min),
                z(c)
            ),
        )?;
        Ok(min)
    }
}
pub(super) fn schneidet(a: Ort, b: Ort, r: [f64; 4]) -> bool {
    let (mut unten, mut oben) = (0f64, 1f64);
    for j in 0..2 {
        let d = b[j] - a[j];
        if d.abs() < EPS {
            if a[j] < r[2 * j] || a[j] > r[2 * j + 1] {
                return false;
            }
        } else {
            let u = (r[2 * j] - a[j]) / d;
            let v = (r[2 * j + 1] - a[j]) / d;
            unten = unten.max(u.min(v));
            oben = oben.min(u.max(v));
        }
    }
    unten <= oben
}
pub(super) struct Form {
    pub d: f64,
    pub orte: Vec<Ort>,
    pub stich: Vec<f64>,
    pub gerade: Vec<f64>,
    pub winkel: Vec<f64>,
    pub rolle: Option<f64>,
    pub bogen: f64,
}
impl Form {
    pub fn neu(d: f64, p: Ort) -> Self {
        Self {
            d,
            orte: vec![p],
            stich: vec![],
            gerade: vec![],
            winkel: vec![],
            rolle: None,
            bogen: 0.,
        }
    }
    pub fn linie(&mut self, p: Ort) {
        let l = len(minus(*self.orte.last().unwrap(), p));
        if l > EPS {
            self.orte.push(p);
            self.gerade.push(l);
            self.stich.push(0.);
        }
    }
    pub fn biegen(&mut self, o: Ort, t: Ort) {
        let u = minus(*self.orte.last().unwrap(), o);
        let r = len(u);
        let n = (PI * 0.25 / (1. - 0.02 / r).acos()).ceil() as usize;
        self.rolle = Some(2. * r - self.d);
        self.bogen += PI * 0.5 * r;
        self.winkel.push(90.);
        for i in 1..=n {
            let w = PI * 0.5 * i as f64 / n as f64;
            self.orte
                .push(add(ziel(o, u, w.cos()), mal(t, r * w.sin())));
            self.stich.push(0.02);
        }
    }
    pub fn laenge(&self) -> f64 {
        self.gerade.iter().sum::<f64>() + self.bogen
    }
}
