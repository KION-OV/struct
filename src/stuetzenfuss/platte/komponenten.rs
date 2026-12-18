//! Zweiter, vom Bettungsmodell unabhängiger Lastpfad nach 6.2.8.
//! Vorzeichen in der Drückrichtung. Die Lastgerade wird ohne Division durch
//! N oder e geschnitten, auch für N = 0 und die Übergänge der Tabelle 6.7.
use super::*;

#[derive(Debug, Serialize)]
pub(in crate::stuetzenfuss) struct Kraeftepaar {
    pub lage: &'static str,
    pub zc_mm: f64,
    pub zt_mm: f64,
    pub kraft_kn: Ort,
    pub fc_pl_kn: f64,
    pub fc_fc_kn: f64,
    pub fc_kn: f64,
    pub beff_mm: f64,
    pub omega: f64,
    pub ft_wc_kn: f64,
    pub ft_kn: f64,
    pub moment_knm: f64,
    pub mj_rd_knm: Option<f64>,
    pub sigma_quer_mpa: f64,
    pub tau_mpa: f64,
}
pub(super) fn pruefen(
    v: &Fuss,
    q: &modell::Querschnitt,
    p: &Aufbau,
    k: &Kontakt,
    w: &Wirkung,
    z: &mut Pruefer,
) -> Option<Kraeftepaar> {
    let [n, vu, vv, mu, mv, t] = w.oben;
    let fy = v.profil.fy_mpa / v.werte.gamma_m0;
    let eps = (235. / v.profil.fy_mpa).sqrt();
    if (q.h - 2. * q.tf - 2. * q.r) / q.tw > 42. * eps
        || (q.b - q.tw - 2. * q.r) / (2. * q.tf) > 14. * eps
    {
        z.offen("Bei gleichmäßigem Druck kann Klasse 4 vorliegen. Für das Kräftepaar nach 6.2.8 den wirksamen Stützenquerschnitt und die örtliche Aussteifung gesondert nachweisen.");
        return None;
    }
    let wu = 2. * q.iy_mm4 / q.h;
    let wv = 2. * q.iz_mm4 / q.b;
    let sigma_quer_mpa = 1e6 * mv.abs().max(k.last_unten[4].abs()) / wv;
    let tau_mpa =
        1000. * (vu.abs() / q.av_u_mm2 + vv.abs() / q.av_v_mm2) + 1e6 * t.abs() / q.wt_mm3;
    let norm = 1000. * n.abs() / q.a_mm2 + 1e6 * mu.abs() / wu + 1e6 * mv.abs() / wv;
    z.wert(
        "Stützenende · elastische Spannungshülle",
        "EN 1993-1-1 6.2.1, Beträge",
        "MPa",
        norm.hypot(3_f64.sqrt() * tau_mpa),
        fy,
    );
    // Spannungsreserve, konservativ auch bei Querkraft unter dem halben
    // plastischen Grenzwert. Der schwachen Achse wird keine zusätzliche
    // plastische Reserve zugeschlagen.
    let rest = (fy.powi(2) - 3. * tau_mpa.powi(2)).max(0.).sqrt() - sigma_quer_mpa;
    if rest <= TOL {
        z.offen("Keine elastische Spannungsreserve für das Kräftepaar unter N und Mu. Wechselwirkung und Stütze gesondert bemessen.");
        z.wert(
            "Stützenende · Schub und schwache Achse",
            "Elastische Spannungsgrenze",
            "MPa",
            sigma_quer_mpa.hypot(3_f64.sqrt() * tau_mpa),
            fy,
        );
        return None;
    }
    let zc_mm = (q.h - q.tf) / 2.;
    let zt_mm = v.raster_mm[1] / 2.;
    let fc_fc_kn = rest * wu / (2. * zc_mm * 1000.);
    let fc_pl_kn = 0.5
        * p.fjd_mpa
        * p.gurtflaechen
            .iter()
            .map(|x| (x.bis[0] - x.von[0]) * (x.bis[1] - x.von[1]))
            .sum::<f64>()
        / 1000.;
    let fc_kn = fc_fc_kn.min(fc_pl_kn);
    // Konservativ die geringere wirksame Breite aus angeschweißter Platte
    // und äquivalentem T-Stummel. Bei Schweißprofilen ohne günstigen Anteil
    // der Stegnaht. β = 2 liefert die kleinste Abminderung ω der Tabelle 6.3.
    let beff_mm = p
        .leff1_mm
        .min(v.t_mm + 2. * SQRT_2 * v.a_gurt_mm + 5. * (q.tf + q.r));
    let av = q.av_v_mm2.min(q.tw * (q.h - 2. * q.tf));
    let omega = 1. / (1. + 5.2 * (beff_mm * q.tw / av).powi(2)).sqrt();
    let ft_wc_kn = omega * beff_mm * q.tw * rest / 1000.;
    let ft_kn = ft_wc_kn.min(p.ft_kn);
    let moment_knm = if mu.abs() >= k.last_unten[3].abs() {
        mu
    } else {
        k.last_unten[3]
    };
    let m = 1000. * moment_knm.abs();
    let (lage, mut kraft_kn) = if n >= 0. && m <= n * zc_mm {
        (
            "Druck / Druck",
            [0.5 * (n + m / zc_mm), 0.5 * (n - m / zc_mm)],
        )
    } else if n < 0. && m <= -n * zt_mm {
        ("Zug / Zug", [0.5 * (n + m / zt_mm), 0.5 * (n - m / zt_mm)])
    } else {
        (
            "Druck und Zug",
            [
                (m + n * zt_mm) / (zc_mm + zt_mm),
                (n * zc_mm - m) / (zc_mm + zt_mm),
            ],
        )
    };
    if moment_knm < 0. {
        kraft_kn.swap(0, 1)
    }
    let mut eta = 0_f64;
    if k.mit_steg && n >= 0. {
        // Der reine Druckfall hat drei nicht überlappende Druckkomponenten.
        z.wert(
            "Stützenfuß · drei Druckkomponenten",
            "EN 1993-1-8 6.2.8.2",
            "kN",
            n,
            (p.fjd_mpa * k.flaeche_mm2 / 1000.).min(rest * q.a_mm2 / 1000.),
        );
    } else {
        for (teil, f) in ["−v", "+v"].into_iter().zip(kraft_kn) {
            eta = eta.max(z.wert(
                format!("Kräftepaar N und Mu · Seite {teil}"),
                "EN 1993-1-8 6.2.8.3, Tab. 6.7",
                "kN",
                f.abs(),
                if f >= 0. { fc_kn } else { ft_kn },
            ));
        }
    }
    let mj_rd_knm = if m > TOL && eta > TOL {
        Some(moment_knm.abs() / eta)
    } else {
        None
    };
    Some(Kraeftepaar {
        lage,
        zc_mm,
        zt_mm,
        kraft_kn,
        fc_pl_kn,
        fc_fc_kn,
        fc_kn,
        beff_mm,
        omega,
        ft_wc_kn,
        ft_kn,
        moment_knm,
        mj_rd_knm,
        sigma_quer_mpa,
        tau_mpa,
    })
}
