//! EC5-1-2, 4.2 und 4.3. Stabbeanspruchung mit den Regeln des EC5-1-1.
//! Die Normalkraft und die Querkräfte greifen an der alten Stabachse an.
use super::*;
use abbrand::Tiefe;

#[derive(Clone, Debug, Serialize)]
pub(super) struct Querschnitt {
    pub zeit_min: f64,
    pub gas_c: f64,
    pub seiten: [Tiefe; 4],
    pub anfang_mm: [f64; 2],
    pub rest_mm: [f64; 2],
    pub wirksam_mm: [f64; 2],
    pub mitte_mm: [f64; 2],
    pub flaeche_mm2: f64,
    pub umfang_m: f64,
}
impl Querschnitt {
    pub fn bei(
        t: &Körper,
        v: &Eingabe,
        p: &Parameter,
        profil: &[Verlauf; 4],
        zeit_min: f64,
    ) -> Self {
        let anfang_mm = [1000. * t.b, 1000. * t.h];
        let seiten = profil.map(|s| s.bei(zeit_min, p));
        let nominell = seiten.map(|s| s.dchar_n_mm);
        let abtrag = if v.verfahren == Verfahren::Querschnitt {
            seiten.map(|s| s.deff_mm)
        } else {
            nominell
        };
        let abmessung =
            |a: [f64; 4]| std::array::from_fn(|i| (anfang_mm[i] - a[2 * i] - a[2 * i + 1]).max(0.));
        let rest_mm = abmessung(nominell);
        let wirksam_mm = abmessung(abtrag);
        let mitte_mm = std::array::from_fn(|i| 0.5 * (abtrag[2 * i] - abtrag[2 * i + 1]));
        let umfang_m = profil
            .iter()
            .enumerate()
            .filter(|(_, r)| r.art != Beflammung::Abgewandt)
            .map(|(i, _)| rest_mm[1 - i / 2] * 0.001)
            .sum();
        Self {
            zeit_min,
            gas_c: 20. + 345. * (8. * zeit_min + 1.).log10(),
            seiten,
            anfang_mm,
            rest_mm,
            wirksam_mm,
            mitte_mm,
            flaeche_mm2: wirksam_mm[0] * wirksam_mm[1],
            umfang_m,
        }
    }
    pub fn vorhanden(&self) -> bool {
        self.wirksam_mm.iter().all(|&x| x > EPS)
    }
    /// M_S = M_A − r_AS × F, Kräfte in kN, Momente in kNm.
    fn transfer(&self, mut f: [Pol; 6]) -> [Pol; 6] {
        let [y, z] = self.mitte_mm.map(|a| a * 0.001);
        f[3] = f[3] - f[2] * y + f[1] * z;
        f[4] = f[4] - f[0] * z;
        f[5] = f[5] + f[0] * y;
        f
    }
}

#[derive(Clone, Debug, Serialize)]
pub(super) struct Kapazitaet {
    pub i_mm4: [f64; 2],
    pub w_mm3: [f64; 2],
    pub wt_mm3: f64,
    pub kshape: f64,
    pub kmod_m: f64,
    pub kmod_c: f64,
    pub kmod_t_e: f64,
    pub fm_mpa: [f64; 2],
    pub ft_mpa: f64,
    pub fc_mpa: f64,
    pub fv_mpa: Option<f64>,
    pub e_mpa: f64,
    pub g_mpa: Option<f64>,
    pub lagerung: Haltung,
    pub lambda_rel: [f64; 2],
    pub kc: [f64; 2],
    pub stark: usize,
    pub sigma_crit_mpa: Option<f64>,
    pub lambda_rel_m: Option<f64>,
    pub kcrit: f64,
}
fn kc(x: f64, beta: f64) -> f64 {
    if x <= 0.3 {
        return 1.;
    }
    let k = 0.5 * (1. + beta * (x - 0.3) + x * x);
    1. / (k + (k * k - x * x).max(0.).sqrt())
}
fn kcrit(x: f64) -> f64 {
    if x <= 0.75 {
        1.
    } else if x <= 1.4 {
        1.56 - 0.75 * x
    } else {
        1. / (x * x)
    }
}
impl Kapazitaet {
    pub fn aus(v: &Eingabe, p: &Parameter, q: &Querschnitt, nach_20: &Querschnitt) -> R<Self> {
        if !q.vorhanden() {
            return Err("Kein wirksamer Restquerschnitt vorhanden.".into());
        }
        let (km, kcfi, kt) = match v.verfahren {
            Verfahren::Querschnitt => (p.kmod_fi, p.kmod_fi, p.kmod_fi),
            Verfahren::Eigenschaften => {
                let basis = if q.zeit_min < 20. { nach_20 } else { q };
                if !basis.vorhanden() {
                    return Err(
                        "Keine Restfläche für die Eigenschaftsreduktion ab Minute 20.".into(),
                    );
                }
                let u = basis.umfang_m / (basis.flaeche_mm2 * 1e-6) * (q.zeit_min / 20.).min(1.);
                (1. - u / 200., 1. - u / 125., 1. - u / 330.)
            }
        };
        if km <= 0. || kt <= 0. || kcfi <= 0. {
            return Err("Mindestens ein reduzierter Materialkennwert erreicht null. Anwendungsbereich der Methode verlassen.".into());
        }
        let stoff = &v.holz;
        let faktor = p.kfi / p.gamma_m;
        let fm_mpa = stoff.fm.map(|f| f * km * faktor);
        let fc_mpa = stoff.fc * kcfi * faktor;
        let ft_mpa = stoff.ft * kt * faktor;
        let e_mpa = stoff.e05 * kt * faktor;
        let g_mpa = (v.verfahren == Verfahren::Querschnitt).then_some(stoff.g05 * kt * faktor);
        let fv_mpa = (v.verfahren == Verfahren::Querschnitt).then_some(stoff.fv * km * faktor);
        let [b, h] = q.wirksam_mm;
        let (d, a) = (b.min(h), b.max(h));
        let stark = usize::from(b > h);
        let i_mm4 = [b * h.powi(3) / 12., h * b.powi(3) / 12.];
        let w_mm3 = [b * h * h / 6., h * b * b / 6.];
        // Saint-Venant, Rechteck wie bei der kalten Holzbemessung.
        let mut j = 0.;
        let mut tau = 0.;
        for k in (1..=201).step_by(2) {
            let n = k as f64;
            let u = n * PI * a / (2. * d);
            j += u.tanh() / n.powi(5);
            if u < 40. {
                tau += 1. / (n * n * u.cosh())
            }
        }
        let it = a * d.powi(3) / 3. * (1. - 192. * d / (PI.powi(5) * a) * j);
        let wt_mm3 = it / d / (1. - 8. / PI.powi(2) * tau);
        let kshape = (1. + 0.05 * a / d).min(1.3);
        let lagerung = v.stabil.zum(q.zeit_min).clone();
        let lambda_rel = std::array::from_fn(|i| {
            lagerung.knicken_m[i] * 1000. / PI
                * (q.flaeche_mm2 * fc_mpa / (i_mm4[i] * e_mpa)).sqrt()
        });
        let kc = lambda_rel.map(|x| kc(x, p.beta_c));
        let mut sigma_crit_mpa = None;
        let mut lambda_rel_m = None;
        let mut kippen = 1.;
        if !lagerung.gehalten {
            let l = lagerung.kippen_m * 1000.;
            let s32 = 0.78 * d * d * e_mpa / (a * l);
            let sigma = g_mpa.map_or(s32, |g| {
                s32.min(PI * (e_mpa * i_mm4[1 - stark] * g * it).sqrt() / (l * w_mm3[stark]))
            });
            let x = (fm_mpa[stark] / sigma).sqrt();
            kippen = kcrit(x);
            sigma_crit_mpa = Some(sigma);
            lambda_rel_m = Some(x);
        }
        if kc
            .iter()
            .chain([&kippen, &wt_mm3])
            .any(|&x| !x.is_finite() || x <= 0.)
        {
            return Err("Restquerschnitt und Stabilitätskennwerte sind nicht auswertbar.".into());
        }
        Ok(Self {
            i_mm4,
            w_mm3,
            wt_mm3,
            kshape,
            kmod_m: km,
            kmod_c: kcfi,
            kmod_t_e: kt,
            fm_mpa,
            ft_mpa,
            fc_mpa,
            fv_mpa,
            e_mpa,
            g_mpa,
            lagerung,
            lambda_rel,
            kc,
            stark,
            sigma_crit_mpa,
            lambda_rel_m,
            kcrit: kippen,
        })
    }
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct Spitze {
    pub regel: &'static str,
    pub eta: f64,
    pub station_m: f64,
    pub element: usize,
    pub ufer: &'static str,
    pub fem: [f64; 6],
    pub bezogen: [f64; 6],
    pub normal_mpa: f64,
    pub biegung_mpa: [f64; 2],
    pub torsion_mpa: f64,
}
#[derive(Default, Serialize)]
pub(super) struct Nachweis {
    pub vergleiche: BTreeMap<&'static str, Spitze>,
    pub sperren: BTreeSet<&'static str>,
}
impl Nachweis {
    pub fn spitze(&self) -> Option<&Spitze> {
        self.vergleiche
            .values()
            .max_by(|a, b| a.eta.total_cmp(&b.eta))
    }
    pub fn neu(
        v: &Eingabe,
        p: &Parameter,
        q: &Querschnitt,
        c: &Kapazitaet,
        seg: &[Segment],
    ) -> Self {
        let mut e = Self::default();
        for a in seg {
            let f = q.transfer(a.p);
            let mut grenzen = vec![0., 1.];
            for x in f {
                x.nullen(0., 1., &mut grenzen)
            }
            grenzen.sort_by(f64::total_cmp);
            grenzen.dedup();
            for w in grenzen.windows(2) {
                let (l, r) = (w[0], w[1]);
                let m = 0.5 * (l + r);
                let betrag = |x: Pol| if x.wert(m) < 0. { -x } else { x };
                let mut pruefe = |regel: &'static str, ausnutzung: Pol| {
                    let [x, eta] = ausnutzung.maximum(l, r, false);
                    if e.vergleiche.get(regel).is_some_and(|o| o.eta >= eta) {
                        return;
                    }
                    let bezogen = f.map(|u| u.wert(x));
                    let spitze = Spitze {
                        regel,
                        eta: eta.max(0.),
                        station_m: a.ort(x),
                        element: a.element,
                        ufer: if x == 0. {
                            "rechts"
                        } else if x == 1. {
                            "links"
                        } else {
                            "innen"
                        },
                        fem: a.schnitt(x),
                        bezogen,
                        normal_mpa: bezogen[0] * 1000. / q.flaeche_mm2,
                        biegung_mpa: std::array::from_fn(|i| bezogen[4 + i] * 1e6 / c.w_mm3[i]),
                        torsion_mpa: bezogen[3] * 1e6 / c.wt_mm3,
                    };
                    e.vergleiche.insert(regel, spitze);
                };
                let normal = f[0] * (1000. / q.flaeche_mm2);
                let druck = normal.wert(m) < 0.;
                let nc = if druck {
                    -normal * (1. / c.fc_mpa)
                } else {
                    Pol::default()
                };
                let nt = if druck {
                    Pol::default()
                } else {
                    normal * (1. / c.ft_mpa)
                };
                let b: [Pol; 2] =
                    std::array::from_fn(|i| betrag(f[4 + i]) * (1e6 / (c.w_mm3[i] * c.fm_mpa[i])));
                if druck {
                    pruefe("Druck parallel · 6.1.4", nc)
                } else {
                    pruefe("Zug parallel · 6.1.2", nt)
                }
                let n = nt + nc.quadrat();
                pruefe("Biegung y und N · 6.2.3/4", n + b[0] + b[1] * p.km);
                pruefe("Biegung z und N · 6.2.3/4", n + b[0] * p.km + b[1]);
                if druck && c.lambda_rel.iter().any(|&x| x > 0.3) {
                    pruefe("Knicken y · 6.23", nc * (1. / c.kc[0]) + b[0] + b[1] * p.km);
                    pruefe("Knicken z · 6.24", nc * (1. / c.kc[1]) + b[0] * p.km + b[1]);
                }
                let i = c.stark;
                let stark = b[i] * (1. / c.kcrit);
                let schwach = b[1 - i];
                let ns = nc * (1. / c.kc[i]);
                let nw = nc * (1. / c.kc[1 - i]);
                let hat_stark = stark.maximum(l, r, false)[1] > 1e-10;
                let hat_schwach = schwach.maximum(l, r, false)[1] > 1e-10;
                pruefe("Kippen · 6.33", stark);
                if druck && hat_stark {
                    pruefe("Kippen und Druck · 6.35", stark.quadrat() + nw);
                }
                if hat_stark && hat_schwach {
                    let [b, h] = q.wirksam_mm;
                    if v.land == "DE" && b.max(h) / b.min(h) <= 4. {
                        pruefe("Zweiachsig · NA.60", ns + stark + schwach.quadrat());
                        pruefe("Zweiachsig · NA.61", nw + stark.quadrat() + schwach);
                    } else if !c.lagerung.gehalten {
                        e.sperren.insert("Zweiachsige Biegung ohne Kipphalterung liegt außerhalb des belegten Stabilitätsnachweises.");
                    }
                }
                if let Some(fv) = c.fv_mpa {
                    let torsion = betrag(f[3]) * (1e6 / (c.wt_mm3 * c.kshape * p.kcr[2] * fv));
                    let schub: [Pol; 2] = std::array::from_fn(|i| {
                        betrag(f[1 + i]) * (1500. / (p.kcr[i] * q.flaeche_mm2 * fv))
                    });
                    pruefe("Torsion · 6.1.8", torsion);
                    if p.torsion_linear {
                        pruefe(
                            "Torsion und Schub · τT + τy² + τz²",
                            torsion + schub[0].quadrat() + schub[1].quadrat(),
                        );
                    } else {
                        pruefe(
                            "Torsion und Schub · lineare Projektregel",
                            torsion + schub[0] + schub[1],
                        );
                    }
                } else if f[3].maximum(l, r, true)[1] > EPS {
                    e.sperren.insert(
                        "Torsion im Restschwerpunkt. Methode mit reduziertem Querschnitt wählen.",
                    );
                }
            }
        }
        e
    }
}
