//! Dehnungsverträgliche Integration im gerissenen Schalenquerschnitt.
//! Zug und die Lage an der lokalen Minus-Seite sind positiv. Dehnungen in
//! Promille, γxy als Ingenieurschub. Komponenten 3..6 sind κ mal h/2.
//! Intern N/mm und Nmm/mm. N/mm ist zahlenmäßig gleich kN/m.
use super::{Querschnitt, R};

type Vektor = [f64; 6];
type Matrix = [Vektor; 6];
const G: f64 = 0.774_596_669_241_483_4;
const GAUSS: [(f64, f64); 3] = [(-G, 5. / 9.), (0., 8. / 9.), (G, 5. / 9.)];

#[derive(Clone, Copy, Debug)]
pub(super) enum Gesetz {
    Gzt(f64),
    Gzg(f64),
}

impl Gesetz {
    /// Spannung, Tangente und zugehörige Formänderungsenergie je Volumen,
    /// mit einheitlichem Promillefaktor für Potential und Residuum.
    fn beton(self, e: f64) -> [f64; 3] {
        if e > 0. {
            return [0.; 3];
        }
        match self {
            Self::Gzt(f) if e < -2. => [-f, 0., f * (-e - 2. / 3.)],
            Self::Gzt(f) => [
                f * e * (1. + 0.25 * e),
                f * (1. + 0.5 * e),
                f * e * e * (0.5 + e / 12.),
            ],
            Self::Gzg(k) => [k * e, k, k * e * e / 2.],
        }
    }
    fn stahl(self, e: f64, fyd: f64) -> [f64; 3] {
        let k = 200.; // 200 GPa
        if let Self::Gzt(_) = self {
            if k * e.abs() > fyd {
                return [e.signum() * fyd, 0., fyd * (e.abs() - 0.5 * fyd / k)];
            }
        }
        [k * e, k, k * e * e / 2.]
    }
}

fn ebene(u: Vektor, r: f64) -> [f64; 3] {
    [u[0] + r * u[3], u[1] + r * u[4], u[2] + r * u[5]]
}

pub(super) fn haupt([x, y, g]: [f64; 3]) -> [f64; 2] {
    let a = (x + y) / 2.;
    let d = ((x - y) * (x - y) + g * g).sqrt() / 2.;
    [a + d, a - d]
}

#[derive(Clone, Copy, Debug, Default)]
struct Zustand {
    pot: f64,
    kraefte: Vektor,
    tangente: Matrix,
    stahl: [f64; 4],
}

impl Zustand {
    /// Spektrale Ableitung einschließlich Rotation der Hauptachsen.
    /// Bei isotropem Zustand verschwindet die Richtungsabhängigkeit.
    #[inline]
    fn punkt(&mut self, gesetz: Gesetz, r: f64, w: f64, u: Vektor) {
        let e = ebene(u, r);
        let [a, b] = haupt(e);
        let [fa, ta, pa] = gesetz.beton(a);
        let [fb, tb, pb] = gesetz.beton(b);
        self.pot += w * (pa + pb);
        if a > 0. && b > 0. {
            return;
        }
        let (c, s, mu) = if a - b > 1e-14 {
            ((e[0] - e[1]) / (a - b), e[2] / (a - b), (fa - fb) / (a - b))
        } else {
            (1., 0., (ta + tb) * 0.5)
        };
        let p = [0.5 * (1. + c), 0.5 * (1. - c), 0.5 * s];
        let q = [p[1], p[0], -p[2]];
        let t = [-p[2], p[2], 0.5 * c];
        for i in 0..3 {
            let force = w * (fa * p[i] + fb * q[i]);
            self.kraefte[i] += force;
            self.kraefte[i + 3] += r * force;
            for j in i..3 {
                let k = w * (ta * p[i] * p[j] + tb * q[i] * q[j] + 2. * mu * t[i] * t[j]);
                self.tangente[i][j] += k;
                self.tangente[i][j + 3] += k * r;
                self.tangente[i + 3][j + 3] += k * r * r;
            }
        }
    }
}

/// Schnitte der Hauptdehnungen mit den Ästen des Betonmodells über
/// det(ε(r) - εGrenze I) = 0. Die Wurzeln bleiben auch bei kleinen
/// Biegeanteilen stabil, ohne die Dehnungsebene zu diskretisieren.
struct Teilung {
    werte: [f64; 40],
    anzahl: usize,
}

impl Teilung {
    fn neu() -> Self {
        let mut t = Self {
            werte: [0.; 40],
            anzahl: 0,
        };
        t.dazu(-1.);
        t.dazu(0.);
        t.dazu(1.);
        t
    }
    fn dazu(&mut self, x: f64) {
        if (-1.0..=1.0).contains(&x) {
            self.werte[self.anzahl] = x;
            self.anzahl += 1;
        }
    }
    fn wurzeln(&mut self, u: Vektor, e: f64) {
        let [x, y, g, a, b, c] = u;
        // Ist eine Hauptdehnung über die gesamte Dicke gleich dem
        // Grenzwert, verschwindet die Determinante identisch. Dann
        // findet die Spur den Übergang der anderen Hauptdehnung.
        if a + b != 0. {
            self.dazu((2. * e - x - y) / (a + b));
        }
        if g == 0. && c == 0. {
            if a != 0. {
                self.dazu((e - x) / a);
            }
            if b != 0. {
                self.dazu((e - y) / b);
            }
            return;
        }
        let p = a * b - 0.25 * c * c;
        let q = (x - e) * b + (y - e) * a - 0.5 * g * c;
        let w = (x - e) * (y - e) - 0.25 * g * g;
        if p.abs() <= 1e-24 {
            if q.abs() > 1e-24 {
                self.dazu(-w / q)
            }
            return;
        }
        let d = q * q - 4. * p * w;
        if d < 0. {
            return;
        }
        let k = -0.5 * (q + d.sqrt().copysign(q));
        self.dazu(k / p);
        if k != 0. {
            self.dazu(w / k);
        }
    }

    /// Bei benachbarten Hauptdehnungen kann sich die Druckrichtung
    /// innerhalb eines Integrationsintervalls stark drehen. Zerlegt
    /// den Bereich um das Minimum des Eigenwertabstands entsprechend
    /// der tatsächlichen Übergangsbreite, auch bei kleinem Drillmoment.
    fn drehung(&mut self, u: Vektor) {
        let [x, y, g, a, b, c] = u;
        if g == 0. && c == 0. {
            return;
        }
        let m = a - b;
        let p = x - y;
        let n = m * m + c * c;
        if n < 1e-28 {
            return;
        }
        let r = -(p * m + g * c) / n;
        let breite = (p * c - g * m).abs() / n;
        self.dazu(r);
        if breite > 1e-12 && breite < 1. {
            for f in [1., 4., 16., 64.] {
                self.dazu(r - f * breite);
                self.dazu(r + f * breite);
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Loesung {
    pub u: Vektor,
    pub sigma_s: [f64; 4],
    pub fehler: f64,
    pub material: Gesetz,
    pub iterationen: usize,
}

impl Loesung {
    pub fn eben(self, r: f64) -> [f64; 3] {
        ebene(self.u, r)
    }
    pub fn druck(self) -> f64 {
        (-haupt(self.eben(1.))[1])
            .max(-haupt(self.eben(-1.))[1])
            .max(0.)
    }
    pub fn sigma_c(self) -> f64 {
        -self.material.beton(-self.druck())[0]
    }
    /// Beide Ränder und beide Drehpunkte nach Bild 6.1.
    /// Der Dehnungsdrehpunkt liegt bei 3/7 h vom jeweiligen Druckrand.
    pub fn druckgrad(self) -> f64 {
        let innen = haupt(self.eben(-1. / 7.))[1].min(haupt(self.eben(1. / 7.))[1]);
        (self.druck() / 3.5).max(-innen / 2.)
    }
    pub fn zug(self, q: &Querschnitt) -> f64 {
        (0..4).map(|i| self.eben(q.r[i])[i % 2]).fold(0., f64::max)
    }
}

/// r = +1 unten, r = -1 oben. Jede idealisierte Stahlfläche verdrängt
/// einen gleich großen Betonstreifen im eigenen Schwerpunkt.
struct Schnitt<'a> {
    q: &'a Querschnitt,
    a: [f64; 4],
    aussparung: [[f64; 2]; 4],
    ziel: Vektor,
    material: Gesetz,
}

impl<'a> Schnitt<'a> {
    fn neu(q: &'a Querschnitt, werte: [f64; 8], a: [f64; 4], material: Gesetz) -> R<Self> {
        let mut aussparung = [[0.; 2]; 4];
        for i in 0..4 {
            let d = a[i] / (1000. * q.h);
            aussparung[i] = [q.r[i] - d, q.r[i] + d];
            if aussparung[i][0] <= -1.
                || aussparung[i][1] >= 1.
                || (0..i).any(|j| {
                    aussparung[i][0] < aussparung[j][1] && aussparung[j][0] < aussparung[i][1]
                })
            {
                return Err(
                    "Für den untersuchten Stahlanteil überlappen sich die idealisierten Lagen."
                        .into(),
                );
            }
        }
        let ziel = std::array::from_fn(|i| {
            if i < 3 {
                werte[i]
            } else {
                werte[i] * 2000. / q.h
            }
        });
        Ok(Self {
            q,
            a,
            aussparung,
            ziel,
            material,
        })
    }

    fn zustand(&self, u: Vektor, fein: usize) -> Zustand {
        let mut z = Zustand::default();
        let mut t = Teilung::neu();
        t.wurzeln(u, 0.);
        t.drehung(u);
        if let Gesetz::Gzt(_) = self.material {
            t.wurzeln(u, -2.);
        }
        for i in 0..4 {
            let j = i % 2;
            let r = self.q.r[i];
            let e = u[j] + r * u[j + 3];
            let [s, k, p] = self.material.stahl(e, self.q.fyd);
            let area = self.a[i] / 1000.;
            z.stahl[i] = s;
            z.pot += p * area;
            z.kraefte[j] += s * area;
            z.kraefte[j + 3] += s * area * r;
            z.tangente[j][j] += k * area;
            z.tangente[j][j + 3] += k * area * r;
            z.tangente[j + 3][j + 3] += k * area * r * r;
            t.dazu(self.aussparung[i][0]);
            t.dazu(self.aussparung[i][1]);
        }
        let grenzen = &mut t.werte[..t.anzahl];
        grenzen.sort_unstable_by(f64::total_cmp);
        for b in grenzen.windows(2) {
            let m = 0.5 * (b[0] + b[1]);
            if b[1] - b[0] < 1e-13 || self.aussparung.iter().any(|a| m > a[0] && m < a[1]) {
                continue;
            }
            let delta = (b[1] - b[0]) / (2 * fein) as f64;
            for k in 0..fein {
                let mit = b[0] + (2 * k + 1) as f64 * delta;
                for (x, w) in GAUSS {
                    z.punkt(self.material, mit + x * delta, self.q.h * delta * w / 2., u);
                }
            }
        }
        for i in 0..3 {
            for j in 0..i {
                z.tangente[i][j + 3] = z.tangente[j][i + 3];
            }
        }
        for i in 0..6 {
            for j in 0..i {
                z.tangente[i][j] = z.tangente[j][i];
            }
            z.kraefte[i] -= self.ziel[i];
            z.pot -= self.ziel[i] * u[i];
        }
        z
    }
}

fn maximum(x: Vektor) -> f64 {
    x.into_iter().map(f64::abs).fold(0., f64::max)
}

/// Gedämpfter Newton-Schritt im lokalen konvexen Dehnungspotential.
/// Die Diagonalstützung stabilisiert nur den Suchschritt. Das
/// Gleichgewicht wird stets am ungestützten Originalmodell geprüft.
fn richtung(mut a: Matrix, mut b: Vektor, reg: f64) -> Option<Vektor> {
    for i in 0..6 {
        a[i][i] += reg;
    }
    for i in 0..6 {
        let d = a[i][i];
        if d <= 0. || !d.is_finite() {
            return None;
        }
        for k in i + 1..6 {
            let f = a[k][i] / d;
            b[k] -= f * b[i];
            for j in i + 1..6 {
                a[k][j] -= f * a[i][j];
            }
        }
    }
    for i in (0..6).rev() {
        for j in i + 1..6 {
            b[i] -= a[i][j] * b[j]
        }
        b[i] /= a[i][i];
    }
    b.iter().all(|x| x.is_finite()).then_some(b)
}

pub(super) fn loesen(
    q: &Querschnitt,
    werte: [f64; 8],
    as_mm2: [f64; 4],
    material: Gesetz,
    start: Option<Loesung>,
) -> R<Loesung> {
    let s = Schnitt::neu(q, werte, as_mm2, material)?;
    let skala = maximum(s.ziel).max(1.);
    let tol = 2e-8 * skala + 1e-7;
    let mut u = start.map(|v| v.u).unwrap_or_default();
    let mut fein = 1;
    let mut z = s.zustand(u, fein);
    let mut reg = 1e-9 * q.h;
    let drehung = werte[2].abs() + werte[5].abs() > 1e-10;
    for it in 1..=64 {
        let fehler = maximum(z.kraefte);
        if !z.kraefte.iter().all(|x| x.is_finite()) || !z.pot.is_finite() {
            return Err("Ungültige Zahl bei der Integration.".into());
        }
        if fehler <= tol {
            let probe = s.zustand(u, fein * 2);
            if maximum(probe.kraefte) > tol.max(skala * 2e-6) {
                if fein >= 16 {
                    return Err("Integration über die Bauteildicke nicht konvergiert.".into());
                }
                fein *= 2;
                z = probe;
                continue;
            }
            z = probe;
            return Ok(Loesung {
                u,
                sigma_s: z.stahl,
                fehler: maximum(z.kraefte),
                material,
                iterationen: it,
            });
        }
        let Some(du) = richtung(z.tangente, z.kraefte, reg) else {
            reg = (reg * 100.).max(1e-6);
            continue;
        };
        let norm = maximum(du);
        let mut schritt = (8. / norm.max(8.)).min(1.);
        let abfall = (0..6).map(|i| du[i] * z.kraefte[i]).sum::<f64>();
        let mut weiter = false;
        for _ in 0..18 {
            let v = std::array::from_fn(|i| u[i] - schritt * du[i]);
            let neu = s.zustand(v, fein);
            // Bei beweglichen Integrationsgrenzen kann der Fehler der
            // Potentialdifferenz nahe dem Minimum größer als der exakte
            // Abstieg sein. Dann ist auch eine klare Reduktion des
            // ungestützten Gleichgewichtsfehlers ein gültiger Schritt.
            if neu.pot <= z.pot - 1e-4 * schritt * abfall + 1e-12 * (1. + z.pot.abs())
                || maximum(neu.kraefte) < tol.max(0.7 * fehler)
            {
                u = v;
                z = neu;
                reg = if schritt < 0.015 {
                    (reg * 5.).clamp(1e-6 * q.h, 0.1 * q.h)
                } else {
                    (reg * 0.1).max(1e-9 * q.h)
                };
                weiter = true;
                break;
            }
            schritt *= 0.5;
        }
        if !weiter {
            // Der Verlauf der Hauptachsen kann einen feineren Ansatz erfordern.
            if drehung && fein < 16 {
                fein *= 2;
                z = s.zustand(u, fein);
            } else {
                reg *= 100.;
            }
        }
        if maximum(u) > 100. || reg > 1e5 * q.h {
            break;
        }
    }
    Err(format!(
        "Kein Gleichgewicht im Rechenbereich. Größtes Restglied {:.5} kN/m einschließlich 2M/h.",
        maximum(z.kraefte)
    ))
}
