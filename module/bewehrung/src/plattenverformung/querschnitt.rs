//! Dehnungsebenen je Meter Plattenbreite. z nach unten ab Plattenmitte.
//! N positiv ist Zug, M positiv zieht unten. Größen in N, mm und MPa.
use super::*;

#[derive(Clone, Copy, Debug, Serialize, Default)]
pub(super) struct Zustand {
    pub e_mpa: f64,
    pub fct_mpa: f64,
    pub mcr_knm_m: Option<f64>,
    pub zugrand: i8,
    pub sigma_zug_i: f64,
    pub sigma_c: f64,
    pub sigma_s: f64,
    pub i_i: f64,
    pub i_ii: Option<f64>,
    pub x_ii: Option<f64>,
    pub zeta_aktuell: f64,
    pub zeta_vorher: f64,
    pub zeta: f64,
    pub k_i: f64,
    pub k_ii: Option<f64>,
    pub ks_i: f64,
    pub ks_ii: Option<f64>,
    pub last: f64,
    pub schwinden: f64,
    pub axial: bool,
}
impl Zustand {
    pub fn k(&self) -> f64 {
        self.last + self.schwinden
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Gedaechtnis {
    pub unten: f64,
    pub oben: f64,
}
impl Gedaechtnis {
    pub fn merken(&mut self, q: Zustand) {
        if q.zugrand > 0 {
            self.unten = self.unten.max(q.zeta)
        } else if q.zugrand < 0 {
            self.oben = self.oben.max(q.zeta)
        }
    }
    fn anteil(&self, z: i8) -> f64 {
        if z > 0 {
            self.unten
        } else if z < 0 {
            self.oben
        } else {
            0.
        }
    }
}
#[derive(Clone, Copy)]
struct Form {
    a: f64,
    c: f64,
    i: f64,
    s: f64,
}
impl Form {
    fn k(self, kraft: P, e: f64) -> f64 {
        (kraft[1] - kraft[0] * self.c) / (self.i * e)
    }
    fn sigma(self, kraft: P, z: f64) -> f64 {
        kraft[0] / self.a + (kraft[1] - kraft[0] * self.c) * (z - self.c) / self.i
    }
}
pub(super) struct Querschnitt {
    h: f64,
    z: [f64; 4],
    stahl: [f64; 4],
}
impl Querschnitt {
    pub fn neu(k: &Kontext<'_>, b: &geometrie::Bereich) -> Self {
        Self {
            h: k.h,
            z: std::array::from_fn(|i| {
                if i < 2 {
                    k.h / 2. - k.lagen[i][2]
                } else {
                    k.lagen[i][2] - k.h / 2.
                }
            }),
            stahl: b.as_mm2_m,
        }
    }
    /// In der Druckzone wird der vom Stahl verdrängte Beton abgezogen.
    /// Bei einer Spannungsnullstelle genau auf der Stabachse tragen beide
    /// Definitionen zum Gleichgewicht den gleichen Nullwert bei.
    fn form(&self, x: f64, richtung: f64, n: f64) -> Option<Form> {
        let mitte = richtung * (x - self.h) / 2.;
        let ac = 1000. * x;
        let mut a = ac;
        let mut s = ac * mitte;
        let faktor: [f64; 4] = std::array::from_fn(|i| {
            let st = self.stahl[i]
                * (n - if richtung * self.z[i] + self.h / 2. <= x {
                    1.
                } else {
                    0.
                });
            a += st;
            s += st * self.z[i];
            st
        });
        if a <= 1e-8 {
            return None;
        }
        let c = s / a;
        let mut i = ac * (x * x / 12. + (mitte - c).powi(2));
        let mut s = 0.;
        for j in 0..4 {
            i += faktor[j] * (self.z[j] - c).powi(2);
            s += self.stahl[j] * (self.z[j] - c);
        }
        (i > 1e-6 && i.is_finite()).then_some(Form { a, c, i, s })
    }
    fn gerissen(&self, kraft: P, n: f64, richtung: f64) -> R<(Form, f64)> {
        // Verschwindende Betonzugspannung am Druckzonenrand. Die Lage
        // wird für die gleichzeitig wirkenden N und M iteriert.
        if let Some(q) = self.form(0., richtung, n) {
            if [self.h / 2., -self.h / 2.]
                .iter()
                .all(|&z| q.sigma(kraft, z) >= -1e-10)
            {
                return Ok((q, 0.));
            }
        }
        let (mut unten, mut oben) = (0., self.h);
        for _ in 0..48 {
            let x = (unten + oben) / 2.;
            let Some(q) = self.form(x, richtung, n) else {
                unten = x;
                continue;
            };
            let sigma = q.sigma(kraft, richtung * (x - self.h / 2.));
            if sigma > 0. {
                oben = x
            } else {
                unten = x
            }
        }
        let x = (unten + oben) / 2.;
        if x > 1e-7 {
            if let Some(q) = self.form(x, richtung, n) {
                let fehler = q.sigma(kraft, richtung * (x - self.h / 2.));
                let rand = q.sigma(kraft, richtung * self.h / 2.);
                if rand > 0. && fehler.abs() <= 1e-7 * rand.max(1.) {
                    return Ok((q, x));
                }
            }
        }
        Err("Im gerissenen Streifen fehlt eine tragende Zuglage oder ein stabiles N-M-Gleichgewicht.".into())
    }
    pub fn rechnen(
        &self,
        nm: P,
        e: f64,
        fct: f64,
        lang: bool,
        schwinden: f64,
        vor: Gedaechtnis,
    ) -> R<Zustand> {
        let kraft = [nm[0] * 1000., nm[1] * 1e6];
        let n = ES / e;
        let i = self
            .form(self.h, 1., n)
            .ok_or("Ungültige Querschnittswerte in Zustand I.")?;
        let k_i = i.k(kraft, e);
        let ks_i = schwinden * n * i.s / i.i;
        let richtung = if k_i >= 0. { 1. } else { -1. };
        let zug = richtung * self.h / 2.;
        let sigma = i.sigma(kraft, zug);
        let gegen = i.sigma(kraft, -zug);
        let zugrand = if sigma <= 1e-10 {
            0
        } else if richtung > 0. {
            1
        } else {
            -1
        };
        let mcr = if zugrand == 0 {
            None
        } else {
            Some(((fct - kraft[0] / i.a) * i.i / (zug - i.c) + kraft[0] * i.c) / 1e6)
        };
        // Bei proportionaler Steigerung des gesamten N-M-Paares ist
        // σsr/σs gleich dem Skalierungsfaktor bis zur Erstrissbildung.
        let zeta = if sigma > fct {
            1. - (if lang { 0.5 } else { 1. }) * (fct / sigma).powi(2)
        } else {
            0.
        };
        // Für die gleiche Zugseite wird eine einmal entstandene Rissbildung
        // bei einer späteren Steifigkeitsänderung nicht automatisch gelöscht.
        // Die beiden Anteile bleiben getrennt prüfbar.
        let zeta_aktuell = zeta;
        let zeta_vorher = vor.anteil(zugrand);
        let zeta = zeta_aktuell.max(zeta_vorher).clamp(0., 1.);
        let stahl = |q: Form| {
            self.z
                .iter()
                .zip(self.stahl)
                .filter(|(_, a)| *a > EPS)
                .map(|(&z, _)| n * q.sigma(kraft, z).abs())
                .fold(0., f64::max)
        };
        let mut wert = Zustand {
            e_mpa: e,
            fct_mpa: fct,
            mcr_knm_m: mcr,
            zugrand,
            sigma_zug_i: sigma.max(0.),
            sigma_c: (-gegen).max(0.),
            sigma_s: stahl(i),
            i_i: i.i,
            zeta_aktuell,
            zeta_vorher,
            zeta,
            k_i,
            ks_i,
            last: k_i,
            schwinden: ks_i,
            axial: gegen > EPS,
            ..Default::default()
        };
        if zeta > 0. {
            let (ii, x) = self.gerissen(kraft, n, richtung)?;
            let k = ii.k(kraft, e);
            let ks = schwinden * n * ii.s / ii.i;
            wert.i_ii = Some(ii.i);
            wert.x_ii = Some(x);
            wert.k_ii = Some(k);
            wert.ks_ii = Some(ks);
            wert.last = k_i + zeta * (k - k_i);
            wert.schwinden = ks_i + zeta * (ks - ks_i);
            wert.sigma_c = wert.sigma_c.max(-ii.sigma(kraft, -zug));
            wert.sigma_s = wert.sigma_s.max(stahl(ii));
            wert.axial |= x == 0.;
        }
        pruefe(
            wert.k().is_finite() && wert.sigma_c.is_finite() && wert.sigma_s.is_finite(),
            "Nicht endliche Krümmung oder Spannung im GZG.",
        )?;
        Ok(wert)
    }
}
