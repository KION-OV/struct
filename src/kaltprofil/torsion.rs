//! Vlasov-Stab mit abschnittsweise linearem T aus dem Schnittverlauf.
//! ρ = dθ/dx, −EIω ρ″ + GJ ρ = T, B = −EIω ρ′.
//! Die homogene Lösung wird mit exponentiell skalierten Hyperbelfunktionen
//! exakt fortgesetzt. Kein Ersetzen der Wölbkrafttorsion durch T/Wt.
use super::*;

#[derive(Clone, Copy, Debug, Serialize, Default)]
pub(super) struct Wert {
    pub x_m: f64,
    pub theta_mrad: f64,
    pub rho_rad_mm: f64,
    pub b_knm2: f64,
    pub t_knm: f64,
    pub t_sv_knm: f64,
    pub t_omega_knm: f64,
    pub sigma_w_mpa: f64,
    pub tau_t_mpa: f64,
    pub tau_w_mpa: f64,
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct Verlauf {
    pub ey_mm: f64,
    pub ez_mm: f64,
    pub zwangsanteil_knm: f64,
    pub theta_a_mrad: f64,
    pub theta_b_mrad: f64,
    pub verdrehung: Wert,
    pub bimoment: Wert,
    pub stationen: Vec<Wert>,
}
#[derive(Clone, Copy)]
struct Segment {
    l: f64,
    k: f64,
    anfang: f64,
    ende: f64,
}
impl Segment {
    fn form(&self, x: f64) -> (f64, f64, f64) {
        // sinh(kx)/sinh(kL), Ableitung und Integral ab 0.
        let a = self.k * x.clamp(0., self.l);
        let b = self.k * self.l;
        let faktor = (a - b).exp() / (-(-2. * b).exp_m1());
        let w = faktor * (-(-2. * a).exp_m1());
        let d = self.k * faktor * (1. + (-2. * a).exp());
        let i = faktor * (-a).exp_m1().powi(2) / self.k;
        (w, d, i)
    }
    fn integral(&self, u: f64, v: f64) -> f64 {
        let d = (self.k * self.l / 2.).tanh() / self.k;
        (self.anfang + self.ende) * self.l / 2. + (u - self.anfang + v - self.ende) * d
    }
    fn auswerten(&self, u: f64, v: f64, x: f64) -> [f64; 5] {
        let x = x.clamp(0., self.l);
        let m = (self.ende - self.anfang) / self.l;
        let (a, da, ia) = self.form(self.l - x);
        let (b, db, ib) = self.form(x);
        let p = u - self.anfang;
        let q = v - self.ende;
        let delta = p * a + q * b;
        let df = -p * da + q * db;
        let phi = x * (self.anfang + 0.5 * m * x)
            + p * ((self.k * self.l / 2.).tanh() / self.k - ia)
            + q * ib;
        [delta, df, m + df, self.anfang + m * x + delta, phi]
    }
    fn extrema(&self, u: f64, v: f64) -> Vec<f64> {
        // Nullstellen von ρ″, (ρ−T/GJ)′, ρ′ und ρ sind der Reihe
        // nach auf den so unterteilten Intervallen einschließbar.
        let mut grenzen = vec![0., self.l];
        for index in 0..4 {
            let wert = |x: f64| self.auswerten(u, v, x)[index];
            let mut zusatz = vec![];
            for pair in grenzen.windows(2) {
                let (mut a, mut b) = (pair[0], pair[1]);
                let f = wert(a);
                if f * wert(b) >= 0. {
                    continue;
                }
                for _ in 0..46 {
                    let x = (a + b) / 2.;
                    if wert(x) * f > 0. {
                        a = x
                    } else {
                        b = x
                    }
                }
                zusatz.push((a + b) / 2.)
            }
            grenzen.extend(zusatz);
            grenzen.sort_by(f64::total_cmp);
            grenzen.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        }
        grenzen
    }
}
fn loesen(seg: &[Segment], fix: [bool; 2]) -> R<(Vec<f64>, f64)> {
    let n = seg.len();
    let mut d = vec![0.; n + 1];
    let mut b = vec![0.; n + 1];
    let mut neben = vec![0.; n];
    for (i, s) in seg.iter().enumerate() {
        let a = s.form(s.l).1;
        let c = s.form(0.).1;
        let m = (s.ende - s.anfang) / s.l;
        d[i] += a;
        d[i + 1] += a;
        neben[i] = -c;
        b[i] += a * s.anfang - c * s.ende + m;
        b[i + 1] += a * s.ende - c * s.anfang - m;
    }
    if fix[0] {
        d[0] = 1.;
        b[0] = 0.;
        neben[0] = 0.
    }
    if fix[1] {
        d[n] = 1.;
        b[n] = 0.;
        neben[n - 1] = 0.
    }
    for i in 0..n {
        if d[i] <= 0. {
            return Err("Wölbfreiheitsgrad nicht bestimmbar.".into());
        }
        let f = neben[i] / d[i];
        d[i + 1] -= f * neben[i];
        b[i + 1] -= f * b[i]
    }
    if d[n] <= 0. {
        return Err("Singuläre Lagerung für Wölbkrafttorsion.".into());
    }
    b[n] /= d[n];
    for i in (0..n).rev() {
        b[i] = (b[i] - neben[i] * b[i + 1]) / d[i]
    }
    let winkel = seg
        .iter()
        .enumerate()
        .map(|(i, s)| s.integral(b[i], b[i + 1]))
        .sum::<f64>();
    if !winkel.is_finite() || b.iter().any(|x| !x.is_finite()) {
        return Err("Wölbkrafttorsion liegt außerhalb des Zahlenbereichs.".into());
    }
    Ok((b, winkel))
}

pub(super) fn elemente(f: &stabschnitt::Fall) -> R<Vec<(Probe, Probe)>> {
    let mut erg = vec![];
    let mut pos = 0;
    while pos < f.samples.len() {
        let p = f.samples[pos];
        let mut q = p;
        pos += 1;
        while pos < f.samples.len() && f.samples[pos].element_index == p.element_index {
            q = f.samples[pos];
            pos += 1;
        }
        if p.side != "right" || q.side != "left" || q.x_m <= p.x_m || !q.x_m.is_finite() {
            return Err("Für die Wölbkrafttorsion fehlen konsistente Elementenden.".into());
        }
        erg.push((p, q))
    }
    if erg.is_empty() {
        return Err("Keine Stabelemente gefunden.".into());
    }
    Ok(erg)
}
pub(super) fn innen(p: Probe, q: Probe, x_m: f64) -> Probe {
    if x_m - p.x_m < 1e-10 {
        return p;
    }
    if q.x_m - x_m < 1e-10 {
        return q;
    }
    let dx = x_m - p.x_m;
    let t = dx / (q.x_m - p.x_m);
    let mut v = p.values;
    for (i, w) in v.iter_mut().enumerate().take(4) {
        *w += t * (q.values[i] - p.values[i])
    }
    v[4] += 0.5 * dx * (p.values[2] + v[2]);
    v[5] -= 0.5 * dx * (p.values[1] + v[1]);
    Probe {
        x_m,
        side: "inside",
        element_index: p.element_index,
        values: v,
    }
}

pub(super) struct Loesung {
    pub bericht: Verlauf,
    pub werte: Vec<(Probe, Wert)>,
}
pub(super) fn berechnen(
    g: &Geometrie,
    v: &Wölbung,
    f: &stabschnitt::Fall,
    rotation: Ort,
) -> R<Loesung> {
    if !v.entkoppelt || !beleg(&v.beleg) || v.drill == Drill::Offen {
        return Err("Verdrehungs- und Wölblager, Lastangriff und Anwendbarkeit des entkoppelten Wölbstabs belegen.".into());
    }
    if !gueltig(v.y_mm, -5000., 5000.) || !gueltig(v.z_mm, -5000., 5000.) {
        return Err("Lastlinienabstand in mm prüfen.".into());
    }
    let (ey_mm, ez_mm) = match v.angriff {
        Angriff::Offen => return Err("Lastangriff für die Querlasten festlegen.".into()),
        Angriff::Schubmittelpunkt => (0., 0.),
        Angriff::Schwerpunkt => (-g.y0, 0.),
        Angriff::Exzentrisch => (v.y_mm - g.y0, v.z_mm),
    };
    if rotation.iter().any(|x| !x.is_finite())
        || v.drill != Drill::EndeB && rotation[0].abs() > 1e-7
        || v.drill != Drill::EndeA && rotation[1].abs() > 1e-7
    {
        return Err("Die als Gabellager bezeichneten Enden verdrehen sich im Gebäudemodell. Lagerung oder gekoppeltes Torsionsmodell prüfen.".into());
    }
    let elemente = elemente(f)?;
    let gj = G * g.j;
    let ew = E * g.iw;
    let k = (gj / ew).sqrt();
    let t = |p: Probe| {
        let [_, vy, vz, m, ..] = p.values;
        (1e6 * m + 1000. * (ey_mm * vz - ez_mm * vy)) / gj
    };
    let mut seg = elemente
        .iter()
        .map(|&(p, q)| Segment {
            l: (q.x_m - p.x_m) * 1000.,
            k,
            anfang: t(p),
            ende: t(q),
        })
        .collect::<Vec<_>>();
    let (mut rho, mut phi) = loesen(&seg, v.woelbfix)?;
    let mut korrektur = 0.;
    if v.drill == Drill::Beide && phi.abs() > 1e-14 {
        let einheit = seg
            .iter()
            .map(|s| Segment {
                anfang: 1.,
                ende: 1.,
                ..*s
            })
            .collect::<Vec<_>>();
        let (_, hilfe) = loesen(&einheit, v.woelbfix)?;
        if hilfe <= EPS {
            return Err("Verdrehungsverträglichkeit der Gabeln nicht bestimmbar.".into());
        }
        korrektur = -phi / hilfe;
        for s in &mut seg {
            s.anfang += korrektur;
            s.ende += korrektur;
        }
        (rho, phi) = loesen(&seg, v.woelbfix)?;
        if phi.abs() > 1e-7 {
            return Err("Beidseitige Gabeln nicht verträglich.".into());
        }
    }
    let mut winkel = if v.drill == Drill::EndeB { -phi } else { 0. };
    let mut bericht = Verlauf {
        ey_mm,
        ez_mm,
        zwangsanteil_knm: korrektur * gj / 1e6,
        theta_a_mrad: winkel * 1000.,
        theta_b_mrad: (winkel + phi) * 1000.,
        verdrehung: Wert::default(),
        bimoment: Wert::default(),
        stationen: vec![],
    };
    let mut werte = vec![];
    let mut start = 0;
    for (i, &(p, q)) in elemente.iter().enumerate() {
        let s = seg[i];
        let (a, b) = (rho[i], rho[i + 1]);
        let mut grenzen = s.extrema(a, b);
        while let Some(w) = f
            .samples
            .get(start)
            .filter(|w| w.element_index == p.element_index)
        {
            grenzen.push(((w.x_m - p.x_m) * 1000.).clamp(0., s.l));
            start += 1;
        }
        // Zusätzliche gemeinsame Prüforte für die Spannungsinteraktion.
        grenzen.extend((1..8).map(|j| s.l * j as f64 / 8.));
        grenzen.sort_by(f64::total_cmp);
        grenzen.dedup_by(|a, b| (*a - *b).abs() < 1e-7);
        for x in grenzen {
            let [delta, _, dr, tau, dphi] = s.auswerten(a, b, x);
            let beta = -ew * dr;
            let sv = gj * tau;
            let wt = -gj * delta;
            let x_m = p.x_m + x / 1000.;
            let w = Wert {
                x_m,
                theta_mrad: 1000. * (winkel + dphi),
                rho_rad_mm: tau,
                b_knm2: beta / 1e9,
                t_knm: (sv + wt) / 1e6,
                t_sv_knm: sv / 1e6,
                t_omega_knm: wt / 1e6,
                sigma_w_mpa: beta.abs() * g.omega_max / g.iw,
                tau_t_mpa: tau.abs() * G * g.t,
                tau_w_mpa: wt.abs() * g.schub_w,
            };
            if !w.theta_mrad.is_finite() || !w.sigma_w_mpa.is_finite() || !w.tau_w_mpa.is_finite() {
                return Err("Ungültige Wölbspannungen.".into());
            }
            if w.theta_mrad.abs() > bericht.verdrehung.theta_mrad.abs() {
                bericht.verdrehung = w
            }
            if w.b_knm2.abs() > bericht.bimoment.b_knm2.abs() {
                bericht.bimoment = w
            }
            bericht.stationen.push(w);
            werte.push((innen(p, q, x_m), w))
        }
        winkel += s.integral(a, b);
    }
    Ok(Loesung { bericht, werte })
}
