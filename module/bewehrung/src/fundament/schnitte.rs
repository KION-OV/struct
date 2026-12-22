//! Kragstreifen. Vorzeichen positiv bedeutet Zug unten. Der Sohldruck
//! ist über die Querrichtung monoton. Die äußeren Zellen umhüllen die
//! dazwischenliegenden Streifen gleicher oder größerer Breite.
use super::{kontakt::Sohle, stahl::Raster, *};
#[derive(Clone, Debug, Serialize)]
pub(super) struct Schnitt {
    pub rand: String,
    pub streifen: String,
    pub breite_m: f64,
    pub arm_m: f64,
    pub m_anschnitt_knm: f64,
    pub v_anschnitt_kn: f64,
    pub v_d_kn: f64,
    pub v_max_kn_m: f64,
    pub m_unten_knm_m: f64,
    pub m_oben_knm_m: f64,
    pub vrd_kn_m: f64,
    pub eta_v: f64,
    pub lagen: Vec<Nachweis>,
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct Nachweis {
    pub lage: String,
    pub d_mm: f64,
    pub moment_knm_m: f64,
    pub widerstand_knm_m: f64,
    pub as_vorh: f64,
    pub as_biegung: f64,
    pub as_min: f64,
    pub as_zwang: f64,
    pub as_erf: f64,
    pub eta: f64,
    pub anker: Option<Anker>,
    pub gzg: Option<Gebrauch>,
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct Anker {
    pub x_mm: f64,
    pub reaktion_kn_m: f64,
    pub ze_mm: f64,
    pub zi_mm: f64,
    pub fs_kn_m: f64,
    pub sigma_mpa: f64,
    pub fbd_mpa: f64,
    pub lb_rqd_mm: f64,
    pub lb_min_mm: f64,
    pub lb_mm: f64,
    pub frei_mm: f64,
    pub eta: f64,
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct Gebrauch {
    pub x_mm: f64,
    pub sigma_s: f64,
    pub sigma_c: f64,
    pub rho_eff: f64,
    pub sr_mm: f64,
    pub wk_mm: f64,
}
struct Streifen<'a> {
    f: &'a Fundament,
    sohle: &'a Sohle,
    i: usize,
    quer: P,
}
impl Streifen<'_> {
    fn breite(&self) -> f64 {
        self.quer[1] - self.quer[0]
    }
    fn arm(&self) -> f64 {
        self.f.arm(self.i) / 1000.
    }
    /// Resultierende des Streifens bis x vom freien Rand und Moment um diesen Schnitt.
    fn mv(&self, x: f64) -> (f64, f64) {
        if x <= 0. {
            return (0., 0.);
        }
        let a = self.i / 2;
        let s = kennung(self.i);
        let rand = s * self.sohle.b_m[a] / 2.;
        let schnitt = rand - s * x;
        let mut lo = [0.; 2];
        let mut hi = [0.; 2];
        lo[a] = rand.min(schnitt);
        hi[a] = rand.max(schnitt);
        lo[a ^ 1] = self.quer[0];
        hi[a ^ 1] = self.quer[1];
        let r = self.sohle.rechteck(lo, hi);
        (s * (r[1 + a] - schnitt * r[0]), r[0])
    }
    fn linie(&self, x: f64) -> f64 {
        let a = self.i / 2;
        let s = kennung(self.i);
        let q = self.sohle.ebene_kpa;
        let p = q[0] + q[a + 1] * s * (self.sohle.b_m[a] / 2. - x);
        let k = q[1 + (a ^ 1)];
        let (p0, p1) = (p + k * self.quer[0], p + k * self.quer[1]);
        let m = if p0.min(p1) >= 0. {
            (p0 + p1) / 2.
        } else if p0.max(p1) <= 0. {
            0.
        } else {
            p0.max(p1).powi(2) / (2. * (p0 - p1).abs())
        };
        m - self.sohle.g_kpa
    }
    fn null(&self, wert: impl Fn(f64) -> f64) -> f64 {
        let (mut l, mut r) = (0., self.arm());
        let pos = self.linie(0.) > 0.;
        for _ in 0..52 {
            let m = (l + r) / 2.;
            if (wert(m) > 0.) == pos {
                l = m
            } else {
                r = m
            }
        }
        (l + r) / 2.
    }
    fn huelle(&self) -> (f64, f64, f64) {
        let (m, v) = self.mv(self.arm());
        let mut pos = m.max(0.);
        let mut neg = (-m).max(0.);
        let mut maxv = v.abs();
        let anfang = self.linie(0.);
        if anfang * self.linie(self.arm()) < 0. {
            let x = self.null(|x| self.linie(x));
            maxv = maxv.max(self.mv(x).1.abs());
        }
        if anfang * v < 0. {
            let x = self.null(|x| self.mv(x).1);
            let e = self.mv(x).0;
            pos = pos.max(e);
            neg = neg.max(-e);
        }
        (
            pos / self.breite(),
            neg / self.breite(),
            maxv / self.breite(),
        )
    }
    fn anker(&self, n: &National, l: &Raster, oben: bool) -> R<Option<Anker>> {
        let a = self.i / 2;
        let x = (self.f.h / 2000.).min(self.arm());
        let (m, v) = self.mv(x);
        // Gleichung 9.13. Druckknoten e = 0,15b hinter dem Stützenrand.
        // Direkte Momentenbildung bleibt auch bei R nahe null stabil.
        let hebel = self.arm() - x + 0.15 * self.f.c[a] / 1000.;
        let ze = if v.abs() > 1e-8 {
            (m / v + hebel) * 1000.
        } else {
            0.
        };
        let zi = 0.9 * l.d;
        let fs = (if oben { -1. } else { 1. }) * (m + v * hebel) * 1000. / (zi * self.breite());
        if fs <= 1e-9 {
            return Ok(None);
        }
        let sigma = fs * 1000. / l.as_mm2_m;
        let fyd = self.f.fyk / n.gamma_s;
        let eta1 = if l.achse_mm <= n.verbund_unten || self.f.h - l.achse_mm >= 300. {
            1.
        } else {
            0.7
        };
        let fbd = 2.25 * eta1 * n.act_b * 0.7 * self.f.fctm() / n.gamma_c;
        let lb_rqd = l.phi * sigma / (4. * fbd);
        let grund = if n.anker_min_fyd {
            l.phi * fyd / (4. * fbd)
        } else {
            lb_rqd
        };
        let min = (l.phi * n.lb_min_phi)
            .max(n.lb_min_faktor * grund)
            .max(n.lb_min_mm);
        let lb = (lb_rqd * if self.f.querzug { n.faktor_querzug } else { 1. }).max(min);
        let frei = x * 1000. - self.f.deck[2 + self.i];
        pruefe(frei>0.,"Kein gerades Stabende vor dem maßgebenden Verankerungsschnitt. Bewehrungsgeometrie ändern.")?;
        Ok(Some(Anker {
            x_mm: x * 1000.,
            reaktion_kn_m: v / self.breite(),
            ze_mm: ze,
            zi_mm: zi,
            fs_kn_m: fs,
            sigma_mpa: sigma,
            fbd_mpa: fbd,
            lb_rqd_mm: lb_rqd,
            lb_min_mm: min,
            lb_mm: lb,
            frei_mm: frei,
            eta: (lb / frei).max(sigma / fyd),
        }))
    }
}
/// Rissmoment mit linearer Druckzone und Stahlspannung fyk.
fn as_min(f: &Fundament, n: &National, d: f64) -> f64 {
    if !f.de() {
        return 1000. * d * n.as_min.max(n.as_fct * f.fctm() / f.fyk);
    }
    let m = f.fctm() * 1000. * f.h.powi(2) / 6.;
    let (mut a, mut b) = (0., d);
    for _ in 0..52 {
        let x = (a + b) / 2.;
        let druck = 500. * x * x * f.ec() * f.fyk / 200000. / (d - x);
        if druck * (d - x / 3.) < m {
            a = x
        } else {
            b = x
        }
    }
    m / ((d - (a + b) / 6.) * f.fyk)
}
fn gebrauch(f: &Fundament, n: &National, l: &Raster, m: f64, lang: bool) -> Gebrauch {
    let alpha = 200000. / f.ec() * if lang { 1. + f.kriechen } else { 1. };
    let t = l.as_mm2_m * alpha / 1000.;
    let x = (t * t + 2. * t * l.d).sqrt() - t;
    let fs = m * 1e6 / (l.d - x / 3.);
    let ss = fs / l.as_mm2_m;
    let sc = 2. * fs / (1000. * x);
    let c = f.h - l.d;
    let hc = (2.5 * c).min((f.h - x) / 3.).min(f.h / 2.);
    let rho = l.as_mm2_m / 1000. / hc;
    let mut sr = n.riss_k3 * (c - l.phi / 2.) + n.riss_k14 * l.phi / rho;
    if f.de() {
        sr = sr.min(ss * l.phi / (3.6 * f.fctm()))
    }
    if l.teilung > 5. * c {
        sr = sr.max(1.3 * (f.h - x));
    }
    let eps = (ss - n.kt * f.fctm() * (1. + 200000. / f.ec() * rho) / rho).max(0.6 * ss) / 200000.;
    Gebrauch {
        x_mm: x,
        sigma_s: ss,
        sigma_c: sc,
        rho_eff: rho,
        sr_mm: sr,
        wk_mm: sr * eps,
    }
}

fn stahl(f: &Fundament, n: &National, l: &Raster, index: usize, m: f64) -> Nachweis {
    let fcd = f.fck * n.acc / n.gamma_c;
    let fyd = f.fyk / n.gamma_s;
    let xi = n.xi.min(0.0035 / (0.0035 + fyd / 200000.));
    let block = (l.as_mm2_m * fyd / (1000. * fcd)).min(0.8 * xi * l.d);
    let trag = 1000. * fcd * block * (l.d - block / 2.) / 1e6;
    let mu = m * 1e6 / (1000. * fcd * l.d * l.d);
    let hebel = l.d / 2. * (1. + (1. - 2. * mu).max(0.).sqrt());
    let a = m * 1e6 / (hebel * fyd);
    let min = as_min(f, n, l.d);
    let bedarf = a.max(min).max(f.zwang[index]);
    Nachweis {
        lage: LAGEN[index].into(),
        d_mm: l.d,
        moment_knm_m: m,
        widerstand_knm_m: trag,
        as_vorh: l.as_mm2_m,
        as_biegung: a,
        as_min: min,
        as_zwang: f.zwang[index],
        as_erf: bedarf,
        eta: (bedarf / l.as_mm2_m).max(m / trag),
        anker: None,
        gzg: None,
    }
}
pub(super) fn vrd(f: &Fundament, n: &National, d: f64, as_mm2_m: f64) -> f64 {
    let rho = (as_mm2_m / 1000. / d).min(0.02);
    let k = (1. + (200. / d).sqrt()).min(2.);
    n.v_min(d, f.fck)
        .max(n.c_schub * k * (100. * rho * f.fck).cbrt())
}
pub(super) fn rechnen(
    f: &Fundament,
    n: &National,
    sohle: &Sohle,
    last: &Last,
    e: &mut Ergebnis,
) -> R<Vec<Schnitt>> {
    let mut alle = Vec::new();
    let p = &e.bewehrung;
    let gzt = last.art == "ULS_STR";
    for (i, &rand) in KANTEN.iter().enumerate() {
        let a = i / 2;
        let b = f.b[a ^ 1] / 1000.;
        let d = p.lagen[a].d;
        let schmal = p.lagen[a].teilung.min(p.lagen[a + 2].teilung) / 1000.;
        let breite = (schmal / 2. + f.deck[2 + 2 * (a ^ 1)].min(f.deck[3 + 2 * (a ^ 1)]) / 1000.)
            .min(schmal);
        for (titel, quer) in [
            ("Gesamt", [-b / 2., b / 2.]),
            ("Randstreifen −", [-b / 2., -b / 2. + breite]),
            ("Randstreifen +", [b / 2. - breite, b / 2.]),
        ] {
            let s = Streifen { f, sohle, i, quer };
            let (m, v) = s.mv(s.arm());
            let vd = s.mv((s.arm() - d / 1000.).max(0.)).1;
            let (pos, neg, maxv) = s.huelle();
            let mut lagen = Vec::new();
            let mut trag = f64::INFINITY;
            for (j, moment) in [(a, pos), (a + 2, neg)] {
                let l = &p.lagen[j];
                let bez = format!("{} · {rand} · {}", last.name, LAGEN[j]);
                let mut w = stahl(f, n, l, j, moment);
                if gzt {
                    if w.eta > 1. + 1e-8 {
                        anmerkung(&mut e.fehler,format!("{bez} · Biegetragfähigkeit oder Mindeststahl im Streifen {titel} überschritten (η = {}).",z(w.eta)))
                    }
                    let anker = s.anker(n, l, j >= 2)?;
                    if let Some(q) = &anker {
                        if q.eta > 1. + 1e-8 {
                            anmerkung(&mut e.fehler,format!("{bez} · Verankerung {titel} · {} von {} mm verfügbar, σsd {} MPa.",z(q.frei_mm),z(q.lb_mm),z(q.sigma_mpa)))
                        }
                    }
                    w.anker = anker;
                } else {
                    let g = gebrauch(f, n, l, moment, last.art == "SLS_QP");
                    if last.art == "SLS_CHAR"
                        && (g.sigma_s > n.char_s * f.fyk || g.sigma_c > n.char_c * f.fck)
                    {
                        anmerkung(&mut e.fehler,format!("{bez} · Charakteristische Spannungsgrenze im Streifen {titel} überschritten."))
                    }
                    if last.art == "SLS_QP" {
                        if g.sigma_c > n.qp_c * f.fck {
                            anmerkung(
                                &mut e.offen,
                                format!("{bez} · Nichtlineares Kriechen im Druckbereich prüfen."),
                            )
                        }
                        if g.wk_mm > f.wlim {
                            anmerkung(
                                &mut e.fehler,
                                format!(
                                    "{bez} · Rissbreite im Streifen {titel} {} mm über {} mm.",
                                    z(g.wk_mm),
                                    z(f.wlim)
                                ),
                            )
                        }
                        if moment > 1e-8 && (f.h - g.x_mm) / 3. < f.h - l.d {
                            anmerkung(&mut e.offen,format!("{bez} · Wirkungsbereich des Rissnachweises erreicht die Bewehrung nicht."))
                        }
                    }
                    w.gzg = Some(g);
                }
                if moment > 1e-9 || j < 2 {
                    // Konservativ ohne Reduktion der Querkraft nahe der Stütze.
                    // Keine Anrechnung von Zugstahl, der nicht bis mindestens
                    // d + lbd hinter den Schnitt an der Stützenseite reicht.
                    let lbd = l.phi * (f.fyk / n.gamma_s)
                        / (4. * 2.25 * 0.7 * n.act_b * 0.7 * f.fctm() / n.gamma_c);
                    let hinten = f.b[a] - f.arm(i) - f.deck[2 + (i ^ 1)];
                    let as_l = if hinten >= l.d + lbd { l.as_mm2_m } else { 0. };
                    trag = trag.min(vrd(f, n, l.d, as_l) * l.d);
                }
                lagen.push(w);
            }
            if gzt && maxv > trag + 1e-7 {
                anmerkung(&mut e.fehler,format!("{} · {rand} · {titel} · Querkraft {} kN/m über {} kN/m ohne Querkraftbewehrung.",last.name,z(maxv),z(trag)));
            }
            alle.push(Schnitt {
                rand: rand.into(),
                streifen: titel.into(),
                breite_m: s.breite(),
                arm_m: s.arm(),
                m_anschnitt_knm: m,
                v_anschnitt_kn: v,
                v_d_kn: vd,
                v_max_kn_m: maxv,
                m_unten_knm_m: pos,
                m_oben_knm_m: neg,
                vrd_kn_m: trag,
                eta_v: maxv / trag,
                lagen,
            });
        }
    }
    Ok(alle)
}
