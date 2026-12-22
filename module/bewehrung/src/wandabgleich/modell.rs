//! Gleiche Dehnungsebene und Bewertungsreihenfolge wie in STRUCT src/betonwand/nachweis.rs.
//! Zum Abgleich einmal mit der gelieferten und dann mit der ausgeführten Bewehrung.
use super::*;

#[derive(Clone, Copy, Serialize)]
struct Streifen {
    h: f64,
    b: f64,
    a: [f64; 2],
    c: [f64; 2],
    fcd: f64,
    fyd: f64,
}
#[derive(Serialize)]
struct Grenze {
    n: f64,
    m: f64,
    x: f64,
    eps_c: f64,
    eps_s: [f64; 2],
}
impl Streifen {
    // Druckrand gegenüber der gesuchten Zugseite. Bezug Mitte, Zug positiv.
    fn rand(&self, r: f64, seite: usize) -> Grenze {
        let h = self.h;
        let x = h * r / (1. - r);
        let eps_c = if x <= h {
            3.5
        } else {
            2. * x / (x - 3. * h / 7.)
        };
        let pl = (x * (1. - 2. / eps_c)).clamp(0., h);
        let u = x.min(h) - pl;
        let v = u / (x - pl);
        let tiefe = pl + u * (1. - v * v / 3.);
        let first = pl * pl / 2. + pl * u * (1. - v * v / 3.) + u * u * (0.5 - v * v / 4.);
        let mut n = -self.b * self.fcd * tiefe;
        let mut m = self.b * self.fcd * (tiefe * h / 2. - first);
        let mut eps_s = [0.; 2];
        for (i, s) in eps_s.iter_mut().enumerate() {
            let t = if i == seite { h - self.c[i] } else { self.c[i] };
            *s = eps_c * (t / x - 1.);
            let fs = (200. * *s).clamp(-self.fyd, self.fyd);
            let fc = self.fcd * (1. - (1. - (-*s).clamp(0., 2.) / 2.).powi(2));
            let kraft = (fs + fc) * self.a[i];
            n += kraft;
            m += kraft * (t - h / 2.);
        }
        Grenze {
            n: n / 1000.,
            m: if seite == 1 { m / 1e6 } else { -m / 1e6 },
            x,
            eps_c,
            eps_s,
        }
    }
    fn grenze(&self, n: f64, i: usize) -> Option<Grenze> {
        let (mut l, mut r) = (1e-8, 1. - 1e-10);
        if n >= self.rand(l, i).n || n <= self.rand(r, i).n {
            return None;
        }
        for _ in 0..52 {
            let x = (l + r) / 2.;
            if self.rand(x, i).n > n {
                l = x
            } else {
                r = x
            }
        }
        let g = self.rand((l + r) / 2., i);
        ((g.n - n).abs() < 1e-6 * n.abs().max(1.) && g.m.is_finite()).then_some(g)
    }
    // Ebene Dehnung e(z)=e0+k*z. Beton nur im Druck, Stahl verdrängt den Beton.
    fn gzg(&self, n: f64, m: f64, ec: f64) -> R<([f64; 2], f64, f64)> {
        let h = self.h;
        let z = [self.c[0] - h / 2., h / 2. - self.c[1]];
        let mut e = 0f64;
        let mut k = 0f64;
        for _ in 0..48 {
            let mut l = -h / 2.;
            let mut r = h / 2.;
            if k > 0. {
                r = (-e / k).clamp(l, r)
            } else if k < 0. {
                l = (-e / k).clamp(l, r)
            } else if e > 0. {
                r = l
            }
            let mut a = self.b * ec * (r - l);
            let mut b = self.b * ec * (r * r - l * l) / 2.;
            let mut c = self.b * ec * (r.powi(3) - l.powi(3)) / 3.;
            for (i, &v) in z.iter().enumerate() {
                let ea = self.a[i] * (200000. - if e + k * v <= 0. { ec } else { 0. });
                a += ea;
                b += ea * v;
                c += ea * v * v;
            }
            let det = a * c - b * b;
            if det <= 0. || !det.is_finite() {
                break;
            }
            let (fnn, fmm) = (n * 1e3, m * 1e6);
            if (a * e + b * k - fnn).abs() < 1e-5 * (1. + fnn.abs())
                && (b * e + c * k - fmm).abs() < 1e-5 * (1. + fmm.abs())
            {
                return Ok((
                    z.map(|x| 200000. * (e + k * x)),
                    ec * (k.abs() * h / 2. - e).max(0.),
                    k,
                ));
            }
            e = (c * fnn - b * fmm) / det;
            k = (a * fmm - b * fnn) / det;
        }
        Err("GZG-Gleichgewicht im gerissenen Streifen nicht konvergiert".into())
    }
}
pub(super) struct Modell<'a> {
    w: &'a Wand,
    r: &'a Regeln,
    h: f64,
    fcd: f64,
    fyd: f64,
    de: bool,
}
impl Modell<'_> {
    pub(super) fn pruefen(&self, p: [f64; 8], art: &str) -> R<(Value, f64)> {
        let Self {
            w,
            r,
            h,
            fcd,
            fyd,
            de,
        } = *self;
        let uls = art == ART[0];
        let n = (-p[1]).max(0.);
        let rel = n / (h * fcd);
        let l = w.l0 * 1000.;
        let lambda = l * 12f64.sqrt() / h;
        let lim = if !de {
            w.lambda_at
        } else if rel >= 0.41 {
            25.
        } else {
            16. / rel.max(1e-12).sqrt()
        };
        let schlank = rel > 0. && lambda >= lim;
        let av = w.stahl[0][1].a() + w.stahl[1][1].a();
        let omega = av * fyd / (1000. * h * fcd);
        let kr = ((1. + omega - rel) / (0.6 + omega)).clamp(0., 1.);
        let kphi = (1. + (0.35 + w.fck / 200. - lambda / 150.) * w.phi.unwrap()).max(1.);
        let d = h - w.lage(0, 1).max(w.lage(1, 1));
        let ei = l * w.theta / 2.;
        let e2 = if schlank {
            kr * kphi * fyd / (200000. * 0.45 * d) * l * l / 8.
        } else {
            0.
        };
        let emin = (h / 30.).max(20.);
        let dm = if uls {
            (n * (ei + e2) / 1000.).max(n * emin / 1000. - p[4].abs())
        } else {
            0.
        };
        let hoch = schlank || p[1].abs() >= r.n_lim * h * fcd;
        let amin = if hoch {
            r.hoch * h * 1000.
        } else {
            (r.vert * h * 1000.).max(r.kraft * p[1].abs() * 1000. / fyd)
        };
        let mut konstr = vec![];
        let mut eta = 0f64;
        let mut begrenze = |name: &str, wert: f64, limit: f64| {
            let q = wert / limit;
            eta = eta.max(q);
            konstr.push(json!([name, wert, limit, q]));
        };
        if uls {
            begrenze(
                "Mindestdicke",
                w.dicke_min.max(if de { 120. } else { 0. }),
                h,
            );
            begrenze("As,v,max", av, r.vmax * 1000. * h);
            for (i, seite) in w.stahl.iter().enumerate() {
                let [a, b] = *seite;
                let ah = (b.a() * if hoch { r.hhoch } else { r.horizontal })
                    .max(r.hmin * 1000. * h * 0.5);
                begrenze("As,v,min je Seite", amin / 2., b.a());
                begrenze("As,h,min je Seite", ah, a.a());
                begrenze("sV", b.s, r.sv.min(if de { 2. * h } else { 3. * h }));
                begrenze("sH", a.s, r.sh);
                begrenze("ØH", r.durchmesser * b.d, a.d);
                begrenze("Deckung", w.cmin.max(a.d).max(b.d), w.decke[i]);
                for (j, a) in seite.iter().enumerate() {
                    begrenze(
                        "As,min Riss je Seite",
                        w.riss_as[j].max(500. * h * w.fct / w.fyk),
                        a.a(),
                    )
                }
            }
        }
        // Zwei Schubfelder mit Schwerpunkten bei ±h/4. Je 45°-Strebe
        // verbleiben in h und v gleich große Zuganteile für die Streifen.
        let schub = [p[2] / 2. - 2000. * p[5] / h, p[2] / 2. + 2000. * p[5] / h];
        let [s0, s1] = schub.map(f64::abs);
        let zusatz = [s0 + s1, (s1 - s0) * h / 4000.];
        let sigma = 4. * s0.max(s1) / h;
        let grenze = if uls {
            r.strebe * fcd
        } else {
            w.fck * if art == "SLS_QP" { r.s_qp } else { r.s_c }
        };
        let strebe = sigma / grenze;
        eta = eta.max(strebe);
        let mut dirs = vec![];
        let mut sum_v = 0.;
        let mut offen = vec![];
        for j in 0..2 {
            let a = [0, 1].map(|i| w.stahl[i][j].a());
            let c = [0, 1].map(|i| w.lage(i, j));
            let breite = if uls {
                1000. * (1. - strebe).max(0.)
            } else {
                1000.
            };
            let q = Streifen {
                h,
                b: breite,
                a,
                c,
                fcd,
                fyd,
            };
            let axial = p[j] + zusatz[0];
            let moment = p[j + 3] + zusatz[1];
            if uls {
                let d = h - c[0].max(c[1]);
                let k = (1. + (200. / d).sqrt()).min(2.);
                let rho = (a[0].min(a[1]) / (1000. * d)).min(0.02);
                // Kein günstiger Druckbeitrag. Zug reduziert beide Grenzen.
                let sig_cp = -axial.max(0.) / h;
                let vrd = d
                    * ((r.crdc * k * (100. * rho * w.fck).cbrt())
                        .max(r.vmin * k.powf(1.5) * w.fck.sqrt())
                        + r.k1 * sig_cp)
                        .max(0.);
                let v = p[6 + j].abs();
                if vrd > 0. {
                    sum_v += v / vrd
                } else if v > 1e-9 {
                    offen.push("Keine Querkraftreserve unter Zug")
                }
                let korrektur = if j == 1 { dm } else { 0. };
                let m = [moment - korrektur, moment + korrektur];
                let kap = [q.grenze(axial, 0), q.grenze(axial, 1)];
                let druck = (breite * h - a[0] - a[1]) * fcd + (a[0] + a[1]) * fyd.min(400.);
                let zug = (a[0] + a[1]) * fyd;
                let en = if axial >= 0. {
                    axial * 1000. / zug
                } else {
                    -axial * 1000. / druck.max(1.)
                };
                eta = eta.max(en);
                let mut em = None;
                if breite * h <= a[0] + a[1] || strebe >= 1. {
                    offen.push("Druckstrebe erschöpft")
                } else if let [Some(lo), Some(hi)] = &kap {
                    let span = hi.m - lo.m;
                    if span > 0. {
                        let mitte = (lo.m + hi.m) / 2.;
                        let wert = 2. * (m[0] - mitte).abs().max((m[1] - mitte).abs()) / span;
                        em = Some(wert);
                        eta = eta.max(wert);
                    } else {
                        offen.push("Kein zulässiges Momentenintervall")
                    }
                } else {
                    offen.push("Normalkraft außerhalb der Interaktionslinie")
                }
                dirs.push(json!({"N":axial,"M":m,"section":q,"limits":kap,"etaN":en,"etaM":em,"V":v,"VRdc":vrd,"d":d,"rho":rho,"k":k,"sigmaCP":sig_cp}));
            } else {
                let ec = w.ecm
                    / if art == "SLS_QP" {
                        1. + w.phi.unwrap()
                    } else {
                        1.
                    };
                let (fs, fc, curv) = q.gzg(axial, moment, ec)?;
                let mut risse = vec![];
                let ec_ratio = (fc + sigma) / grenze;
                eta = eta.max(ec_ratio);
                for i in 0..2 {
                    let st = w.stahl[i][j];
                    let cover = c[i] - st.d / 2.;
                    let rho = a[i] / (1000. * (2.5 * c[i]).min(h / 2.));
                    let sr = if st.s <= 5. * c[i] {
                        r.k3 * cover + r.k4 * st.d / rho
                    } else {
                        1.3 * h
                    };
                    // Voller Stahlzugdehnungsanteil als obere Abschätzung ohne tension stiffening.
                    let wk = sr * fs[i].max(0.) / 200000.;
                    let es = fs[i].abs() / (r.s_s * w.fyk);
                    eta = eta.max(es).max(wk / w.wk);
                    risse.push(json!({"steelMPa":fs[i],"etaSteel":es,"rhoEff":rho,"srMm":sr,"wkUpperMm":wk,"etaCrack":wk/w.wk}));
                }
                dirs.push(json!({"N":axial,"M":moment,"curvaturePerM":curv*1000.,"effectiveE":ec,"concreteMPa":fc+sigma,"etaConcrete":ec_ratio,"faces":risse}));
            }
        }
        eta = eta.max(sum_v);
        if !eta.is_finite() {
            return Err("Nicht endlicher Rechenwert".into());
        }
        Ok((
            json!({"eta":eta,"unresolved":offen,"criteriaMet":eta<=1.&&offen.is_empty(),"diagonal":{"layers":schub,"sigma":sigma,"limit":grenze,"eta":strebe,"tieNM":zusatz},"directions":dirs,"etaShearSum":sum_v,"detailing":konstr,"stability":if uls{json!({"lambda":lambda,"limit":lim,"slender":schlank,"n":rel,"omega":omega,"Kr":kr,"Kphi":kphi,"ei":ei,"e2":e2,"eMin":emin,"Madd":dm,"high":hoch})}else{Value::Null}}),
            eta,
        ))
    }
}

impl<'a> Modell<'a> {
    pub(super) fn neu(w: &'a Wand, p: &'a Projekt, h: f64) -> Self {
        Self {
            w,
            r: &p.regeln,
            h,
            fcd: p.regeln.acc * w.fck / p.regeln.gc,
            fyd: w.fyk / p.regeln.gs,
            de: p.land == "DE",
        }
    }
}
