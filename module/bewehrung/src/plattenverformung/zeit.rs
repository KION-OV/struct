//! EN 1992-1-1, 3.1.2, 3.1.4 und Anhang B für Normalbeton.
//! Die Betonalter t0, ta und t sind tatsächliche Tage. Nur das Belastungsalter
//! in β(t0) wird über Reife und Zementklasse korrigiert.
use super::*;
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub(super) enum Zement {
    S,
    #[default]
    N,
    R,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Klima {
    pub zement: Zement,
    pub rh: f64,
    pub temperatur: f64,
    pub ts: f64,
    pub t0: f64,
    pub ta: f64,
    pub t: f64,
    pub endwert: bool,
    pub beidseitig: bool,
    pub h0_mm: Option<f64>,
    pub abgleich: String,
    pub projekt: Option<Projekt>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Projekt {
    pub phi_a0: f64,
    pub phi_t0: f64,
    pub phi_ta: f64,
    pub schwinden_a_promille: f64,
    pub schwinden_t_promille: f64,
    pub beleg: String,
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct Zeit {
    pub h0_mm: f64,
    pub kh: f64,
    pub t0_reif: f64,
    pub ta_reif: f64,
    pub t0_korr: f64,
    pub ta_korr: f64,
    pub phi_rh: f64,
    pub beta_h: f64,
    pub phi_ausbau: f64,
    pub phi_ende_0: f64,
    pub phi_ende_a: f64,
    pub phi_anhang: [f64; 3],
    pub e_eff: [f64; 3],
    pub fck_0: f64,
    pub fct_0: f64,
    pub e_0: f64,
    pub ecd0: f64,
    pub trocknen: P,
    pub autogen: P,
    pub schwinden: P,
    pub projekt: bool,
}
fn kh(h: f64) -> f64 {
    if h <= 100. {
        1.
    } else if h <= 200. {
        1. - 0.15 * (h - 100.) / 100.
    } else if h <= 300. {
        0.85 - 0.10 * (h - 200.) / 100.
    } else {
        0.75 - 0.05 * ((h - 300.) / 200.).min(1.)
    }
}
pub(super) fn ermitteln(c: &Klima, k: &Kontext<'_>) -> R<Zeit> {
    pruefe(zwischen(c.rh,40.,100.)&&zwischen(c.temperatur,0.,40.),"Relative Feuchte 40 bis 100 % und mittlere Erhärtungstemperatur bis t0 zwischen 0 und 40 °C angeben.")?;
    pruefe(zwischen(c.ts,0.,365.)&&zwischen(c.t0,3.,3650.)&&zwischen(c.ta,c.t0+0.001,36500.)&&c.ts<=c.ta&&(c.endwert||zwischen(c.t,c.ta+0.001,73000.)),"Betonalter in Tagen prüfen. Belastung ab drei Tagen, danach Ausbau und Endzeitpunkt. Der Trocknungsbeginn muss vor dem Ausbau liegen.")?;
    let h = c.h0_mm.unwrap_or(if c.beidseitig { k.h } else { 2. * k.h });
    pruefe(
        zwischen(h, 20., 10000.),
        "Wirksame Dicke h0 = 2 Ac / u kontrollieren.",
    )?;
    let kh = kh(h);
    let [alpha, ds1, ds2, s] = match c.zement {
        Zement::S => [-1., 3., 0.13, 0.38],
        Zement::N => [0., 4., 0.12, 0.25],
        Zement::R => [1., 6., 0.11, 0.20],
    };
    let f = k.fck + 8.;
    let beta_f = 16.8 / f.sqrt();
    let t0_reif = c.t0 * (13.65 - 4000. / (273. + c.temperatur)).exp();
    let ta_reif = t0_reif + (c.ta - c.t0) * (13.65_f64 - 4000. / 293.).exp();
    pruefe(t0_reif>=3.,"Temperaturangepasstes Belastungsalter unter drei Tagen. Frühfestigkeit gesondert untersuchen.")?;
    let korr = |t: f64| (t * (1. + 9. / (2. + t.powf(1.2))).powf(alpha)).max(0.5);
    let t0_korr = korr(t0_reif);
    let ta_korr = korr(ta_reif);
    let a = (35. / f).min(1.);
    let phi_rh = (1. + (1. - c.rh / 100.) / (0.1 * h.cbrt()) * a.powf(0.7)) * a.powf(0.2);
    let a3 = a.sqrt();
    let beta_h = (1.5 * (1. + (0.012 * c.rh).powi(18)) * h + 250. * a3).min(1500. * a3);
    let phi = |t: f64, d: f64, ende: bool| {
        let beta_t = 1. / (0.1 + t.powf(0.2));
        let beta_c = if ende {
            1.
        } else {
            (d / (beta_h + d)).powf(0.3)
        };
        phi_rh * beta_f * beta_t * beta_c
    };
    let phi_anhang = [
        phi(t0_korr, c.ta - c.t0, false),
        phi(t0_korr, c.t - c.t0, c.endwert),
        phi(ta_korr, c.t - c.ta, c.endwert),
    ];
    let beta_rh = 1.55 * (1. - (c.rh / 100.).powi(3));
    let ecd0 = 0.85 * (220. + 110. * ds1) * (-ds2 * f / 10.).exp() * 1e-6 * beta_rh;
    let eca_end = 2.5e-6 * (k.fck - 10.);
    let alter = [c.ta, c.t];
    let trocknen = std::array::from_fn(|i| {
        let dt = (alter[i] - c.ts).max(0.);
        let beta = if i == 1 && c.endwert {
            1.
        } else {
            dt / (dt + 0.04 * h.powf(1.5))
        };
        beta * kh * ecd0
    });
    let autogen = std::array::from_fn(|i| {
        if i == 1 && c.endwert {
            eca_end
        } else {
            (1. - (-0.2 * alter[i].sqrt()).exp()) * eca_end
        }
    });
    let mut schwinden = std::array::from_fn(|i| trocknen[i] + autogen[i]);
    let mut ph = phi_anhang;
    if let Some(q) = &c.projekt {
        pruefe(belegt(&q.beleg)&&zwischen(q.phi_a0,0.,12.)&&zwischen(q.phi_t0,q.phi_a0,12.)&&zwischen(q.phi_ta,0.,12.)&&zwischen(q.schwinden_a_promille,0.,3.)&&zwischen(q.schwinden_t_promille,q.schwinden_a_promille,3.),"Für die Projektvorgabe drei Kriechzahlen, zwei Schwindmaße und einen nachvollziehbaren Beleg hinterlegen.")?;
        ph = [q.phi_a0, q.phi_t0, q.phi_ta];
        schwinden = [
            q.schwinden_a_promille / 1000.,
            q.schwinden_t_promille / 1000.,
        ];
    }
    let beta_cc = (s * (1. - (28. / t0_reif).sqrt())).exp().min(1.);
    let fck_0 = beta_cc * f - 8.;
    pruefe(
        fck_0 > 0.,
        "Die Festigkeit bei Erstbelastung ist nicht ausreichend bestimmt.",
    )?;
    let fct_0 = (k.gzg[1] * beta_cc).min(k.gzg[2]);
    let e_0 = k.gzg[0] * beta_cc.powf(0.3);
    let e_eff = ph.map(|p| k.gzg[0] / (1. + p));
    Ok(Zeit {
        h0_mm: h,
        kh,
        t0_reif,
        ta_reif,
        t0_korr,
        ta_korr,
        phi_rh,
        beta_h,
        phi_ausbau: ph[0],
        phi_ende_0: ph[1],
        phi_ende_a: ph[2],
        phi_anhang,
        e_eff,
        fck_0,
        fct_0,
        e_0,
        ecd0,
        trocknen,
        autogen,
        schwinden,
        projekt: c.projekt.is_some(),
    })
}
