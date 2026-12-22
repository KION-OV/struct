//! Integrale auf der ausgerundeten Mittellinie. Die Eckhälften werden
//! dem jeweiligen Blech anhand von Bild 5.1 zugeordnet. Die Integration
//! über die Blechdicke folgt der Dünnwandannahme.
use super::*;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Profil {
    pub t_nom_mm: f64,
    pub beschichtung_mm: f64,
    pub toleranz_prozent: f64,
    pub radius_mm: f64,
    pub lippe_mm: f64,
    pub gespiegelt: bool,
    pub quelle: String,
}
impl Default for Profil {
    fn default() -> Self {
        Self {
            t_nom_mm: 2.,
            beschichtung_mm: 0.,
            toleranz_prozent: 5.,
            radius_mm: 2.,
            lippe_mm: 0.,
            gespiegelt: false,
            quelle: String::new(),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub(super) enum Teil {
    LippeOben,
    GurtOben,
    Steg,
    GurtUnten,
    LippeUnten,
}
impl Teil {
    pub fn titel(self) -> &'static str {
        match self {
            Self::LippeOben => "Obere Lippe",
            Self::GurtOben => "Obergurt",
            Self::Steg => "Steg",
            Self::GurtUnten => "Untergurt",
            Self::LippeUnten => "Untere Lippe",
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize)]
pub(super) struct Platte {
    pub teil: Teil,
    pub bp: f64,
    p: Ort,
    v: Ort,
    n: Ort,
    pub laenge: f64,
    pub radius: f64,
    anfang: bool,
    ende: bool,
}
impl Platte {
    fn neu(teil: Teil, p: Ort, v: Ort, n: Ort, laenge: f64, radius: f64, ende: bool) -> Self {
        let g = (1. - 1. / 2_f64.sqrt()) * radius;
        Self {
            teil,
            p,
            v,
            n,
            laenge,
            radius,
            anfang: true,
            ende,
            bp: laenge - g * if ende { 2. } else { 1. },
        }
    }
    fn grenzen(&self) -> (f64, f64) {
        let e = self.radius / 2f64.sqrt();
        (
            if self.anfang { e } else { 0. },
            if self.ende { self.bp - e } else { self.bp },
        )
    }
    fn teile(&self, u: f64) -> (f64, f64, f64) {
        let (a, b) = self.grenzen();
        let r = self.radius;
        if u < a {
            let w = (1. - u / a) * PI / 4.;
            (r * (1. - w.sin()), r * (1. - w.cos()), PI * r / (4. * a))
        } else if u > b {
            let w = (u - b) / (self.bp - b) * PI / 4.;
            (
                self.laenge - r * (1. - w.sin()),
                r * (1. - w.cos()),
                PI * r / (4. * (self.bp - b)),
            )
        } else {
            (r + u - a, 0., 1.)
        }
    }
    pub fn ort(&self, u: f64) -> Ort {
        let (x, z, _) = self.teile(u.clamp(0., self.bp));
        std::array::from_fn(|i| self.p[i] + self.v[i] * x + self.n[i] * z)
    }
    fn teile_bereich(&self, von: f64, bis: f64, mut f: impl FnMut(f64, f64, bool)) {
        let (a, b) = self.grenzen();
        for (u, v, rund) in [(0., a, true), (a, b, false), (b, self.bp, true)] {
            let a = von.max(u);
            let b = bis.min(v);
            if b > a + 1e-12 {
                f(a, b, rund)
            }
        }
    }
    pub fn integral(&self, von: f64, bis: f64, t: f64, mut f: impl FnMut(Ort, f64)) {
        self.teile_bereich(von, bis, |u, v, _| {
            for (x, w) in GL {
                let b = u + (v - u) * x;
                f(self.ort(b), t * w * (v - u) * self.teile(b).2)
            }
        })
    }
}
// Vierpunkt-Gauß auf [0,1] für die glatten Viertelkreishälften.
const GL: [(f64, f64); 4] = [
    (0.06943184420297371, 0.1739274225687269),
    (0.33000947820757187, 0.3260725774312731),
    (0.6699905217924281, 0.3260725774312731),
    (0.9305681557970262, 0.1739274225687269),
];

#[derive(Default, Debug, Clone, Copy, Serialize)]
pub(super) struct Momente {
    pub a: f64,
    pub y: f64,
    pub z: f64,
    pub iy: f64,
    pub iz: f64,
    pub iyz: f64,
}
impl Momente {
    pub fn add(&mut self, [y, z]: Ort, a: f64) {
        self.a += a;
        self.y += a * y;
        self.z += a * z;
        self.iy += a * z * z;
        self.iz += a * y * y;
        self.iyz += a * y * z;
    }
    pub fn mitte(mut self) -> R<Self> {
        if self.a <= EPS {
            return Err("Leere wirksame Fläche.".into());
        }
        self.y /= self.a;
        self.z /= self.a;
        self.iy -= self.a * self.z.powi(2);
        self.iz -= self.a * self.y.powi(2);
        self.iyz -= self.a * self.z * self.y;
        if !self.iy.is_finite() || !self.iz.is_finite() || self.iy < 0. || self.iz < 0. {
            return Err("Flächenträgheitsmomente der Profilteile prüfen.".into());
        }
        Ok(self)
    }
}

#[derive(Clone, Debug, Serialize)]
pub(super) struct Geometrie {
    pub b: f64,
    pub h: f64,
    pub hw: f64,
    pub bw: f64,
    pub c: f64,
    pub vorzeichen: f64,
    pub t_cor: f64,
    pub t: f64,
    pub r: f64,
    pub rm: f64,
    pub laenge: f64,
    pub teile: Vec<Platte>,
    pub brutto: Momente,
    pub j: f64,
    pub iw: f64,
    pub ys: f64,
    pub y0: f64,
    pub omega_max: f64,
    pub schub_vy: f64,
    pub schub_vz: f64,
    pub schub_w: f64,
    pub fem: [f64; 4],
}
impl Geometrie {
    pub fn lippe(&self) -> bool {
        self.c > 0.
    }
    pub fn platte(&self, t: Teil) -> &Platte {
        self.teile
            .iter()
            .find(|f| f.teil == t)
            .expect("Teilfläche des Profils")
    }
    pub fn randwerte(&self, q: Momente, my: f64, mz: f64) -> (f64, f64) {
        let det = q.iy * q.iz - q.iyz * q.iyz;
        let a = (my * q.iz + mz * q.iyz) / det;
        let b = -(mz * q.iy + my * q.iyz) / det;
        let mut zug = 0_f64;
        let mut druck = 0_f64;
        for y in [
            -self.vorzeichen * (self.h - self.hw) / 2.,
            self.vorzeichen * (self.b - (self.h - self.hw) / 2.),
        ] {
            for z in [-self.h / 2., self.h / 2.] {
                let x = a * (z - q.z) + b * (y - q.y);
                zug = zug.max(x);
                druck = druck.max(-x)
            }
        }
        (druck, zug)
    }
    pub fn tor(&self) -> f64 {
        self.t * self.t * self.t * self.laenge / 3.
    }
}

#[derive(Clone, Copy)]
struct Knoten {
    p: Ort,
    w: f64,
    ds: f64,
}
// Die normierte Sektorfläche ist orthogonal zu 1, y und z. Die Symmetrie
// der Mittellinie erlaubt den Ansatz ω = ω0 − ω_m − y_s z.
fn waelzen(q: &mut Geometrie) -> R<()> {
    let mut linie: Vec<Knoten> = vec![];
    for b in &q.teile {
        let rueck = matches!(b.teil, Teil::LippeOben | Teil::GurtOben);
        let mut abschnitte = vec![];
        b.teile_bereich(0., b.bp, |u, v, rund| abschnitte.push((u, v, rund)));
        if rueck {
            abschnitte.reverse()
        }
        for (lo, hi, rund) in abschnitte {
            let (lo, hi) = if rueck { (hi, lo) } else { (lo, hi) };
            let n = if rund { 16 } else { 32 };
            let start = b.ort(lo);
            if let Some(k) = linie.last() {
                if (start[0] - k.p[0]).hypot(start[1] - k.p[1]) > 1e-6 {
                    return Err("Profilmittellinie ist unterbrochen.".into());
                }
            } else {
                linie.push(Knoten {
                    p: start,
                    w: 0.,
                    ds: 0.,
                })
            }
            let ds = (hi - lo).abs() * b.teile((lo + hi) / 2.).2 / n as f64;
            let winkel = if rund { ds / q.rm } else { 0. };
            let bogen = q.vorzeichen * q.rm * q.rm * (winkel - winkel.sin());
            for i in 1..=n {
                let p = b.ort(lo + (hi - lo) * i as f64 / n as f64);
                let last = linie.last().unwrap();
                let w = last.w + last.p[0] * p[1] - p[0] * last.p[1] + bogen;
                linie.push(Knoten { p, w, ds })
            }
        }
    }
    let g = q.brutto;
    let mut w0 = 0.;
    let mut wz = 0.;
    let produkt = |a: f64, b: f64, c: f64, d: f64| (a * c + b * d) / 3. + (a * d + b * c) / 6.;
    for f in linie.windows(2) {
        let [a, b] = [f[0], f[1]];
        let da = b.ds * q.t;
        w0 += da * (a.w + b.w) / 2.;
        wz += da * produkt(a.w, b.w, a.p[1], b.p[1])
    }
    q.ys = wz / g.iy;
    q.y0 = q.ys - g.y;
    for k in &mut linie {
        k.w -= w0 / g.a + q.ys * k.p[1];
        q.omega_max = q.omega_max.max(k.w.abs());
    }
    // Für die Schubflussmaxima werden die Nulldurchgänge der jeweiligen
    // Integranden innerhalb einer Teilstrecke zusätzlich ausgewertet.
    let mut sum = [0_f64; 3];
    let mut max = [0_f64; 3];
    for f in linie.windows(2) {
        let a = f[0];
        let b = f[1];
        let da = b.ds * q.t;
        q.iw += da * produkt(a.w, b.w, a.w, b.w);
        for (j, (u, v)) in [(a.p[0] - g.y, b.p[0] - g.y), (a.p[1], b.p[1]), (a.w, b.w)]
            .into_iter()
            .enumerate()
        {
            if u * v < 0. {
                max[j] = max[j].max((sum[j] + da * u * u / (2. * (u - v))).abs())
            }
            sum[j] += da * (u + v) / 2.;
            max[j] = max[j].max(sum[j].abs())
        }
    }
    if q.iw <= EPS || !q.iw.is_finite() || !q.y0.is_finite() {
        return Err("Wölbwiderstand oder Schubmittelpunkt nicht bestimmbar.".into());
    }
    q.schub_vy = max[0] / (g.iz * q.t);
    q.schub_vz = max[1] / (g.iy * q.t);
    q.schub_w = max[2] / (q.iw * q.t);
    Ok(())
}

impl Profil {
    pub fn fem(&self, b: f64, h: f64) -> R<[f64; 4]> {
        self.geometrie(b, h).map(|q| q.fem)
    }
    pub(super) fn geometrie(&self, b: f64, h: f64) -> R<Geometrie> {
        let (b, h) = (b * 1000., h * 1000.);
        let tn = self.t_nom_mm;
        let t_cor = tn - self.beschichtung_mm;
        let r = self.radius_mm;
        let l = self.lippe_mm;
        let tol = self.toleranz_prozent;
        if !gueltig(b, 5., 4500.)
            || !gueltig(h, 10., 7500.)
            || !gueltig(tn, 0.45, 16.)
            || !gueltig(t_cor, 0.45, 15.)
            || !gueltig(self.beschichtung_mm, 0., 1.)
            || !gueltig(tol, 0., 25.)
            || !gueltig(r, 0., h / 2.)
            || !gueltig(l, 0., h / 2.)
        {
            return Err("Profilaußenmaße, Kern-, Nenn- und Überzugsdicke, untere Toleranz und Innenradius prüfen.".into());
        }
        let t = if tol > 5. {
            t_cor * (100. - tol) / 95.
        } else {
            t_cor
        };
        let lippe = l > 0.;
        let rm = r + tn / 2.;
        let hw = h - tn;
        let bw = b - if lippe { tn } else { tn / 2. };
        let c = if lippe { l - tn / 2. } else { 0. };
        if hw <= 2. * rm
            || bw <= rm * if lippe { 2. } else { 1. }
            || lippe && (c <= rm || 2. * l >= h)
            || b / t > if lippe { 60. } else { 50. }
            || h / t > 500.
            || lippe && (l / t > 50. || !gueltig(l / b, 0.2, 0.6))
        {
            return Err("Geometrie außerhalb EN 1993-1-3 Tabelle 5.1. Freie Geraden, b/t ≤ 50 bzw. 60, h/t ≤ 500, c/t ≤ 50 und 0,2 ≤ c/b ≤ 0,6 prüfen.".into());
        }
        let y = if self.gespiegelt { -1. } else { 1. };
        let mut teile = vec![];
        let rand = |z: f64, teil| {
            Platte::neu(
                teil,
                [y * bw, z * hw / 2.],
                [0., -z],
                [-y, 0.],
                c,
                rm,
                false,
            )
        };
        let gurt =
            |z: f64, teil| Platte::neu(teil, [0., z * hw / 2.], [y, 0.], [0., -z], bw, rm, lippe);
        if lippe {
            teile.push(rand(1., Teil::LippeOben))
        }
        teile.push(gurt(1., Teil::GurtOben));
        teile.push(Platte::neu(
            Teil::Steg,
            [0., hw / 2.],
            [0., -1.],
            [y, 0.],
            hw,
            rm,
            true,
        ));
        teile.push(gurt(-1., Teil::GurtUnten));
        if lippe {
            teile.push(rand(-1., Teil::LippeUnten))
        }
        if lippe && teile[0].bp / teile[1].bp > 0.6 {
            return Err("Nennbreite der Lippe größer als 0,6 der Gurtbreite. Beulwert nach 5.5.3.2 nicht anwendbar.".into());
        }
        let mut q = Momente::default();
        for f in &teile {
            f.integral(0., f.bp, t, |x, da| q.add(x, da))
        }
        let brutto = q.mitte()?;
        let laenge = brutto.a / t;
        let j = laenge * t.powi(3) / 3.;
        // Das tatsächliche Gewicht im Gebäudemodell folgt der Kerndicke.
        // Die Bemessungsdicke mindert die Tragfähigkeiten separat ab.
        let f = t_cor / t;
        let fem = [
            laenge * t_cor * 1e-6,
            f * brutto.iy * 1e-12,
            f * brutto.iz * 1e-12,
            laenge * t_cor.powi(3) / 3. * 1e-12,
        ];
        let mut geo = Geometrie {
            b,
            h,
            hw,
            bw,
            c,
            vorzeichen: y,
            t_cor,
            t,
            r,
            rm,
            laenge,
            teile,
            brutto,
            j,
            iw: 0.,
            ys: 0.,
            y0: 0.,
            omega_max: 0.,
            schub_vy: 0.,
            schub_vz: 0.,
            schub_w: 0.,
            fem,
        };
        waelzen(&mut geo)?;
        Ok(geo)
    }
}

/// Schwerpunkt in m relativ zur Mitte des Stegblechs. Das Vorzeichen
/// der Spiegelung ist bereits in den Integralen enthalten.
impl Profil {
    pub(crate) fn achse(&self, b: f64, h: f64) -> R<[f64; 2]> {
        let g = self.geometrie(b, h)?;
        Ok([g.brutto.y * 0.001, g.brutto.z * 0.001])
    }
}
