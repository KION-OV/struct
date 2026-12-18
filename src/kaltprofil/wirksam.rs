//! EN 1993-1-3 5.5 und EN 1993-1-5 4.4. Flansche mit der
//! Bruttospannungsverteilung, Steg mit den bereits wirksamen Gurten.
//! Die Reduktion der Randsteife betrifft nur Lippe und angrenzendes be2.
use super::*;
use profil::{Momente, Platte};

#[derive(Debug, Clone, Copy, Serialize)]
pub(super) struct Streifen {
    pub von: f64,
    pub bis: f64,
    pub faktor: f64,
}
#[derive(Debug, Clone, Serialize)]
pub(super) struct Breite {
    pub teil: Teil,
    pub bp: f64,
    pub psi: Option<f64>,
    pub psi_ansatz: Option<f64>,
    pub k_sigma: f64,
    pub lambda: f64,
    pub rho: f64,
    pub druckbreite: f64,
    pub anfang: f64,
    pub ende: f64,
    pub streifen: Vec<Streifen>,
}
#[derive(Debug, Clone, Serialize)]
pub(super) struct Rand {
    pub gurt: Teil,
    pub be2: f64,
    pub c_eff: f64,
    pub a_s: f64,
    pub i_s: f64,
    pub b1: f64,
    pub b2: f64,
    pub k_f: f64,
    pub k: f64,
    pub sigma_cr: f64,
    pub lambda_d: f64,
    pub chi_d: f64,
}
#[derive(Debug, Clone, Serialize)]
pub(super) struct Zustand {
    pub last: &'static str,
    pub teile: Vec<Breite>,
    pub rand: Vec<Rand>,
    pub q: Momente,
    pub winkel_grad: f64,
    pub schritte: usize,
    pub w_druck: f64,
    pub w_zug: f64,
    pub a_gurt_oben: f64,
    pub a_gurt_unten: f64,
}
#[derive(Debug, Clone, Serialize)]
pub(super) struct Breiten {
    pub druck: Zustand,
    pub my: [Zustand; 2],
    pub mz: [Zustand; 2],
    pub enz: f64,
}

pub(super) fn rho(bp: f64, t: f64, fy: f64, k: f64, psi: f64, innen: bool) -> (f64, f64) {
    let lambda = bp / (t * 28.4 * (235. / fy * k).sqrt());
    let r = if innen {
        if lambda <= 0.5 + (0.085 - 0.055 * psi).sqrt() {
            1.
        } else {
            (lambda - 0.055 * (3. + psi)) / lambda.powi(2)
        }
    } else if lambda <= 0.748 {
        1.
    } else {
        (lambda - 0.188) / lambda.powi(2)
    };
    (lambda, r.clamp(0., 1.))
}
fn beulwert(psi: f64, innen: bool, am_steg: bool) -> f64 {
    if innen {
        if psi >= 1. {
            4.
        } else if psi > 0. {
            8.2 / (1.05 + psi)
        } else if psi >= -1. {
            7.81 - 6.29 * psi + 9.78 * psi * psi
        } else {
            5.98 * (1. - psi).powi(2)
        }
    } else if !am_steg {
        0.57 - 0.21 * psi + 0.07 * psi * psi
    } else if psi >= 1. {
        0.43
    } else if psi > 0. {
        0.578 / (psi + 0.34)
    } else {
        1.7 - 5. * psi + 17.1 * psi.powi(2)
    }
}

impl Breite {
    fn platzieren(&mut self, ab: f64, bis: f64, faktor: f64) {
        if bis - ab > EPS {
            self.streifen.push(Streifen {
                von: ab,
                bis,
                faktor,
            })
        }
    }
    fn neu(p: &Platte, s: [f64; 2], innen: bool, fy: f64, t: f64, k_lippe: Option<f64>) -> R<Self> {
        let bp = p.bp;
        let mut v = Self {
            teil: p.teil,
            bp,
            psi: None,
            psi_ansatz: None,
            k_sigma: 0.,
            lambda: 0.,
            rho: 1.,
            druckbreite: 0.,
            anfang: bp,
            ende: 0.,
            streifen: vec![],
        };
        let gross = s[0].max(s[1]);
        if gross <= EPS {
            v.platzieren(0., bp, 1.);
            return Ok(v);
        }
        let am_steg = s[0] >= s[1];
        let ist = s[0].min(s[1]) / gross;
        // Außerhalb der Tabellenwerte keine Extrapolation. Die angenommene
        // Druckzone wird bis zum tabellierten Grenzwert vergrößert.
        let psi = ist.max(if !innen && am_steg { -1. } else { -3. });
        let k = k_lippe.unwrap_or_else(|| beulwert(psi, innen, am_steg));
        let (lambda, r) = rho(bp, t, fy, k, psi, innen);
        let bc = if psi >= 0. { bp } else { bp / (1. - psi) };
        let be = bc * r;
        let bt = bp - bc;
        let (a, b) = if innen {
            let f = if psi >= 1. - EPS {
                0.5
            } else if psi >= 0. {
                2. / (5. - psi)
            } else {
                0.4
            };
            if am_steg {
                (be * f, be * (1. - f) + bt)
            } else {
                (be * (1. - f) + bt, be * f)
            }
        } else if am_steg {
            (be, bt)
        } else {
            (bt + be, 0.)
        };
        v.psi = Some(ist);
        v.psi_ansatz = Some(psi);
        v.lambda = lambda;
        v.k_sigma = k;
        v.rho = r;
        v.druckbreite = bc;
        v.anfang = a;
        v.ende = b;
        v.platzieren(0., a, 1.);
        v.platzieren(bp - b, bp, 1.);
        Ok(v)
    }
    fn integrieren(&self, g: &Geometrie, m: &mut Momente) {
        let f = g.platte(self.teil);
        for v in &self.streifen {
            f.integral(v.von, v.bis, v.faktor * g.t, |o, a| m.add(o, a));
        }
    }
}

fn rand(g: &Geometrie, f: &Breite, l: &Breite) -> R<Rand> {
    let gurte = g.platte(f.teil);
    let lippe = g.platte(l.teil);
    let mut m = Momente::default();
    gurte.integral(f.bp - f.ende, f.bp, g.t, |o, a| m.add(o, a));
    lippe.integral(0., l.anfang, g.t, |o, a| m.add(o, a));
    let m = m.mitte()?;
    Ok(Rand {
        gurt: f.teil,
        be2: f.ende,
        c_eff: l.anfang,
        a_s: m.a,
        i_s: m.iy,
        b1: m.y.abs(),
        b2: 0.,
        k_f: 0.,
        k: 0.,
        sigma_cr: 0.,
        lambda_d: 0.,
        chi_d: 1.,
    })
}
pub(super) fn formbeulen(k: f64, i_s: f64, a_s: f64, fy: f64) -> (f64, f64, f64) {
    let sigma = 2. * (k * E * i_s).sqrt() / a_s;
    let lambda = (fy / sigma).sqrt();
    let chi = if lambda <= 0.65 {
        1.
    } else if lambda < 1.38 {
        1.47 - 0.723 * lambda
    } else {
        0.66 / lambda
    };
    (sigma, lambda, chi.min(1.))
}

fn gurte(g: &Geometrie, fy: f64, n: f64, my: f64, mz: f64) -> R<(Vec<Breite>, Vec<Rand>)> {
    let mut teile = vec![];
    let mut raender = vec![];
    let stress = |y: f64, z: f64| n - my * z + mz * (y - g.brutto.y);
    for (sign, flansch, lippe) in [
        (1., Teil::GurtOben, Teil::LippeOben),
        (-1., Teil::GurtUnten, Teil::LippeUnten),
    ] {
        let f = g.platte(flansch);
        let z = sign * g.hw / 2.;
        let sig = [stress(0., z), stress(g.bw * g.vorzeichen, z)];
        let b = Breite::neu(f, sig, g.lippe(), fy, g.t, None)?;
        if g.lippe() {
            let l = g.platte(lippe);
            let beta = l.bp / f.bp;
            let k = 0.5 + 0.83 * (beta - 0.35).max(0.).powf(2. / 3.);
            let c = Breite::neu(l, [sig[1]; 2], false, fy, g.t, Some(k))?;
            if sig[1] > EPS {
                raender.push(rand(g, &b, &c)?)
            }
            teile.push(c);
        }
        teile.push(b)
    }
    for i in 0..raender.len() {
        let andere = raender.get(1 - i).cloned();
        let r = &mut raender[i];
        if let Some(y) = andere {
            r.k_f = y.a_s / r.a_s;
            r.b2 = y.b1
        }
        let b = r.b1;
        r.k = E * g.t.powi(3)
            / (4. * (1. - NU * NU) * (b * b * g.hw + b.powi(3) + 0.5 * b * r.b2 * g.hw * r.k_f));
        (r.sigma_cr, r.lambda_d, r.chi_d) = formbeulen(r.k, r.i_s, r.a_s, fy);
        if !gueltig(r.chi_d, 1e-6, 1.) {
            return Err("Ungültige Steifensteifigkeit. Lippe und Eckbereich prüfen.".into());
        }
        // Erster, konservativer Ansatz σcom,Ed = fyb/γM0. Schritt 3
        // zur fakultativen Verbesserung der Steifenbreite entfällt.
        let lippe = if r.gurt == Teil::GurtOben {
            Teil::LippeOben
        } else {
            Teil::LippeUnten
        };
        for f in &mut teile {
            for w in &mut f.streifen {
                if f.teil == lippe || f.teil == r.gurt && w.von >= f.bp - f.ende - EPS {
                    w.faktor = r.chi_d
                }
            }
        }
    }
    Ok((teile, raender))
}

fn zustand(g: &Geometrie, fy: f64, last: &'static str, n: f64, my: f64, mz: f64) -> R<Zustand> {
    let (mut teile, rand) = gurte(g, fy, n, my, mz)?;
    let mut gurt = Momente::default();
    let mut oben = Momente::default();
    let mut unten = Momente::default();
    for x in &teile {
        x.integrieren(g, &mut gurt);
        match x.teil {
            Teil::GurtOben => x.integrieren(g, &mut oben),
            Teil::GurtUnten => x.integrieren(g, &mut unten),
            _ => {}
        }
    }
    let steg = g.platte(Teil::Steg);
    let mut anfang = gurt;
    steg.integral(0., steg.bp, g.t, |o, a| anfang.add(o, a));
    let mut q = anfang.mitte()?;
    let mut schritte = 0;
    let b = loop {
        let spannung = |z: f64| n - my * (z - q.z) - mz * q.y;
        let stress = [spannung(g.hw / 2.), spannung(-g.hw / 2.)];
        let b = Breite::neu(steg, stress, true, fy, g.t, None)?;
        let mut neu = gurt;
        b.integrieren(g, &mut neu);
        let neu = neu.mitte()?;
        schritte += 1;
        let stabil = (neu.z - q.z).abs() < 1e-6 && (neu.y - q.y).abs() < 1e-6;
        q = neu;
        if stabil && schritte >= 2 {
            break b;
        }
        if schritte >= 40 {
            return Err(format!("{last} · Wirksame Stegbreite konvergiert nicht."));
        }
    };
    teile.push(b);
    if q.iy * q.iz - q.iyz * q.iyz <= EPS || q.a > g.brutto.a * (1. + EPS) {
        return Err("Wirksame Fläche oder Trägheit nicht bestimmbar.".into());
    }
    let winkel_grad = if q.iyz.abs() < 1e-6 {
        0.
    } else {
        0.5 * (2. * q.iyz / (q.iy - q.iz)).atan().to_degrees()
    };
    let (mut w_druck, mut w_zug) = (0., 0.);
    if my != 0. || mz != 0. {
        let (d, z) = g.randwerte(q, my, mz);
        let (d0, z0) = g.randwerte(g.brutto, my, mz);
        w_druck = 1. / d.max(d0);
        w_zug = 1. / z.max(z0)
    }
    Ok(Zustand {
        last,
        teile,
        rand,
        q,
        winkel_grad,
        schritte,
        w_druck,
        w_zug,
        a_gurt_oben: oben.a,
        a_gurt_unten: unten.a,
    })
}

impl Breiten {
    pub fn neu(g: &Geometrie, fy: f64) -> R<Self> {
        let druck = zustand(g, fy, "Druck", 1., 0., 0.)?;
        let enz = druck.q.y - g.brutto.y;
        let my = [
            zustand(g, fy, "My positiv", 0., 1., 0.)?,
            zustand(g, fy, "My negativ", 0., -1., 0.)?,
        ];
        let mz = [
            zustand(g, fy, "Mz positiv", 0., 0., 1.)?,
            zustand(g, fy, "Mz negativ", 0., 0., -1.)?,
        ];
        Ok(Self { druck, my, mz, enz })
    }
    pub fn my(&self, m: f64) -> &Zustand {
        &self.my[(m < 0.) as usize]
    }
    pub fn mz(&self, m: f64) -> &Zustand {
        &self.mz[(m < 0.) as usize]
    }
}
