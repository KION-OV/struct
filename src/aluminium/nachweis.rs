use super::*;
use verformung::{Bezug, Gebrauch, Grenze};
fn chi(x: f64, a: f64, b: f64) -> f64 {
    if x <= b {
        return 1.;
    }
    let phi = (1. + a * (x - b) + x * x) * 0.5;
    1. / (phi + (phi * phi - x * x).sqrt())
}
#[derive(Serialize)]
struct Knicken {
    lcr: f64,
    ncr: f64,
    lambda: f64,
    alpha: f64,
    plateau: f64,
    chi: f64,
    kappa: f64,
    nbrd: f64,
}
#[derive(Serialize)]
struct Halt {
    achsen: [Knicken; 2],
    lambda_lt: f64,
    chi_lt: f64,
    omega: f64,
    nb: f64,
    mb: [f64; 2],
}
fn faktor(w: &Legierung, e: &Eingabe, z: &Zone) -> f64 {
    z.r0.min(z.ru * w.fu * e.gamma1 / (w.f0 * e.gamma2))
}
impl Stab {
    fn halt(&self, e: &Eingabe, p: &Profil, k: &Klasse, z: &[Zone]) -> R<Halt> {
        let w = &self.werkstoff;
        let a = w.klasse == "A";
        let (alpha, plateau) = if a { (0.20, 0.10) } else { (0.32, 0.) };
        let omega = z.iter().map(|q| faktor(w, e, q)).fold(1., f64::min);
        let laengs = z.iter().filter(|q| q.laengs).map(|q| q.r0).reduce(f64::min);
        let achsen = [0usize, 1].map(|i| {
            let lcr = self.knick[i];
            let ncr = PI.powi(2) * E * [p.iy, p.iz][i] / (1000. * lcr).powi(2) / 1000.;
            let x = (p.a * k.rho * w.f0 / 1000. / ncr).sqrt();
            let chi = chi(x, alpha, plateau);
            let kappa = match laengs {
                None => 1.,
                Some(r) if a => {
                    1. - (1. - r) * 10f64.powf(-x) - (0.05 + 0.1 * r) * x.powf(1.3 * (1. - x))
                }
                Some(_) if x > 0.2 => {
                    1. + 0.04 * (4. * x).powf(0.5 - x) - 0.22 * x.powf(1.4 * (1. - x))
                }
                _ => 1.,
            }
            .min(1.);
            // Längsnaht und zusätzliche Quernähte ohne günstige Lage kombinieren.
            let quer = z
                .iter()
                .filter(|q| !q.laengs)
                .map(|q| faktor(w, e, q))
                .fold(1., f64::min);
            let nbrd = p.a * k.rho * w.f0 / 1000. / e.gamma1 * chi * omega.min(kappa * quer);
            Knicken {
                lcr,
                ncr,
                lambda: x,
                alpha,
                plateau,
                chi,
                kappa,
                nbrd,
            }
        });
        let nb = achsen[0].nbrd.min(achsen[1].nbrd);
        let (lambda_lt, chi_lt) = if self.gehalten || p.art == "CHS" {
            (0., 1.)
        } else {
            if !positiv(self.mcr) {
                return Err("Kleinsten positiven Mcr-Wert aus allen Lastbildern in kNm belegen oder durchgehende Halterung nachweisen".into());
            }
            let x = ((p.a * p.iy.max(p.iz)).sqrt() * w.f0 / 1e6 / self.mcr).sqrt();
            (
                x,
                if k.nummer <= 2 {
                    chi(x, 0.1, 0.6)
                } else {
                    chi(x, 0.2, 0.4)
                },
            )
        };
        let mb = [p.wy, p.wz].map(|x| x * w.f0 * k.rho * omega * chi_lt / 1e6 / e.gamma1);
        if ![nb, mb[0], mb[1]].into_iter().all(positiv) {
            return Err("Instabile oder numerisch unzulässige Lagerungsdaten".into());
        }
        Ok(Halt {
            achsen,
            nb,
            mb,
            omega,
            lambda_lt,
            chi_lt,
        })
    }
}
#[derive(Serialize)]
struct Schnitt {
    von: f64,
    bis: f64,
    element: usize,
    seite: &'static str,
    werte: [f64; 6],
    wez: f64,
    fd: f64,
    vrd: [f64; 2],
    eta_v: f64,
    eta_t: f64,
    reduktion: f64,
    nrd: f64,
    mrd: [f64; 2],
    eta_nm: Option<f64>,
    eta: f64,
}
struct Modell<'a> {
    e: &'a Eingabe,
    w: &'a Legierung,
    k: &'a Klasse,
    p: &'a Profil,
    z: &'a [Zone],
}
impl Modell<'_> {
    fn schnitt(&self, a: &stabschnitt::Probe, b: &stabschnitt::Probe) -> R<Schnitt> {
        let p = self.p;
        let w = self.w;
        let wez = self
            .z
            .iter()
            .filter(|q| q.von <= b.x_m + 1e-8 && q.bis >= a.x_m - 1e-8)
            .map(|q| faktor(w, self.e, q))
            .fold(1., f64::min);
        let fd = w.f0 / self.e.gamma1 * wez;
        let werte = std::array::from_fn(|i| {
            if a.values[i].abs() >= b.values[i].abs() {
                a.values[i]
            } else {
                b.values[i]
            }
        });
        let [n, vy, vz, t, my, mz] = werte.map(f64::abs);
        let tau = fd / 3f64.sqrt();
        let eta_t = if p.art == "CHS" {
            t * 1e6 * p.b / 2. / p.j / tau
        } else if t > 1e-7 {
            return Err("Torsion nur für Rundrohre abgedeckt".into());
        } else {
            0.
        };
        let vrd = p.av.map(|x| x * tau / 1000.);
        let eta_v = vy / vrd[0] + vz / vrd[1] + eta_t;
        let reduktion = 1. - (2. * eta_v - 1.).clamp(0., 1.).powi(2);
        let f = self.k.rho * fd * reduktion;
        let nrd = p.a * f / 1000.;
        let mrd = [p.wy, p.wz].map(|x| x * f / 1e6);
        let eta_nm = (reduktion > 0.).then(|| n / nrd + my / mrd[0] + mz / mrd[1]);
        let eta = eta_v.max(eta_nm.unwrap_or(0.));
        if reduktion == 0. && eta_v <= 1. && n + my + mz > 1e-8 {
            return Err("Schubgrenze erreicht, keine Reserven für N und M".into());
        }
        if !eta.is_finite() || werte.iter().any(|x| !x.is_finite()) {
            return Err("Ungültige Schnittwirkung".into());
        }
        Ok(Schnitt {
            von: a.x_m,
            bis: b.x_m,
            element: a.element_index,
            seite: if a.x_m == b.x_m {
                a.side
            } else {
                "intervalBound"
            },
            werte,
            wez,
            fd,
            vrd,
            eta_v,
            eta_t,
            reduktion,
            nrd,
            mrd,
            eta_nm,
            eta,
        })
    }
    fn gzt(&self, c: &stabschnitt::Fall, h: &Halt) -> R<(Value, f64)> {
        let mut station: Option<Schnitt> = None;
        let mut intervall: Option<Schnitt> = None;
        let mut max = [0f64; 3];
        for (i, a) in c.samples.iter().enumerate() {
            let v = self.schnitt(a, a)?;
            if station.as_ref().is_none_or(|x| x.eta < v.eta) {
                station = Some(v)
            }
            if let Some(b) = c
                .samples
                .get(i + 1)
                .filter(|b| b.element_index == a.element_index)
            {
                let v = self.schnitt(a, b)?;
                if intervall.as_ref().is_none_or(|x| x.eta < v.eta) {
                    intervall = Some(v)
                }
            }
            for (j, u) in [-a.values[0], a.values[4].abs(), a.values[5].abs()]
                .into_iter()
                .enumerate()
            {
                max[j] = max[j].max(u)
            }
        }
        let station = station.ok_or("Keine GZT-Schnittwerte")?;
        let intervall = intervall.ok_or("Elementgrenzen fehlen")?;
        let anteile = [max[0] / h.nb, max[1] / h.mb[0], max[2] / h.mb[1]];
        let stab = anteile.map(|v| v.powf(0.8)).iter().sum::<f64>();
        let eta = station.eta.max(intervall.eta).max(stab);
        if !eta.is_finite() {
            return Err("Instabiler Zahlenbereich".into());
        }
        Ok((
            json!({"station":station,"intervalBound":intervall,"stabilityBound":{"maxCompressionAndAbsMoments":max,"ratios":anteile,"eta":stab},"eta":eta}),
            eta,
        ))
    }
}

impl Stab {
    pub(super) fn rechnen(&self, e: &Eingabe, s: &System, run: &str, f: Fem) -> R<Value> {
        let (t, p) = self.basis(e, s, run)?;
        let z = self.zonen(&p)?;
        if p.form == "Geschweisst" && !z.iter().any(|a| a.laengs) {
            return Err("Beim geschweißten I-Profil durchlaufende Längsnähte erfassen".into());
        }
        if !self.national || !self.details || !self.stabil {
            return Err("Anwendungsgrenzen und nationale Belege prüfen".into());
        }
        if self.stand != self.key(e, run) {
            return Err("Eingabe und aktuellen FEM-Stand zusammen prüfen und neu binden".into());
        }
        let k = p.klasse(&self.werkstoff, !z.is_empty());
        if p.art != "CHS" && p.teile.iter().any(|(_, v, _)| *v >= 39. * k.eps) {
            return Err("Schlankes Blech · separater Schubbeulnachweis erforderlich".into());
        }
        let h = self.halt(e, &p, &k, &z)?;
        let (m, l) = f.ok_or("Bestätigten FEM-Lauf öffnen")?;
        if m.iteration.is_some()
            || hash(&(s.norm.as_ref().unwrap(), &m.design, &s.kombinationen)) != m.regelstand
            || m.material.get(&t.id).map(|a| a[0]) != Some(E * 1000.)
            || m.querschnitte.get(&t.id) != Some(&t.stabwerte()?)
        {
            return Err("FEM-Querschnitt, Material oder Kombinationen veraltet".into());
        }
        let indices: Vec<_> = m
            .staebe
            .iter()
            .enumerate()
            .filter_map(|(i, a)| (a.4 == t.id).then_some(i))
            .collect();
        let mut stab = t.clone();
        let raster = stab.raster.get_or_insert_with(Default::default);
        for q in &z {
            for x in [q.von, q.bis] {
                if raster.stationen.len() < 256
                    && !raster.stationen.iter().any(|v| (v - x).abs() < 1e-8)
                {
                    raster.stationen.push(x)
                }
            }
        }
        let reihe = stabschnitt::auswerten(&stab, m, l, &indices)?;
        let modell = Modell {
            p: &p,
            k: &k,
            z: &z,
            e,
            w: &self.werkstoff,
        };
        let mut result = vec![];
        let mut best = None;
        let mut count = [0; 4];
        for d in &m.design {
            let pos = GZG.iter().position(|&x| x == d.kind);
            if d.kind != "ULS_STR" && pos.is_none() {
                continue;
            }
            let j = m
                .faelle
                .iter()
                .position(|x| x == &d.case)
                .ok_or("Lastfall fehlt")?;
            let c = &reihe.cases[j];
            if c.case != d.case || !l.faelle[j].schritte.is_empty() {
                return Err("FEM-Fall oder Rechenart widersprüchlich".into());
            }
            let (row, eta) = if let Some(i) = pos {
                count[i + 1] += 1;
                let [y, z, r] = self.grenzen[i];
                let limit = Grenze {
                    aktiv: true,
                    bezug: if self.absolut {
                        Bezug::Absolut
                    } else {
                        Bezug::Sehne
                    },
                    relativ: false,
                    y,
                    z,
                    drill_mrad: Some(r),
                };
                limit.pruefen()?;
                let g = Gebrauch::pruefen(&p, t, m, &l.faelle[j], c, d.kind, &limit)?;
                (json!(g), g.ausnutzung.ok_or("GZG-Grenzwerte fehlen")?)
            } else {
                count[0] += 1;
                modell.gzt(c, &h)?
            };
            if best.is_none_or(|(_, u)| eta > u) {
                best = Some((result.len(), eta))
            }
            result.push(json!({"combination":d,"eta":eta,"check":row}));
        }
        if count.contains(&0) {
            return Err("ULS_STR sowie charakteristische, häufige und quasi-ständige GZG-Fälle erforderlich".into());
        }
        let (i, eta) = best.unwrap();
        let grenze=(k.nummer==4).then_some("Klasse 4 · Vorrechnung mit globaler Mindestabminderung. Wirksame Steifigkeit, Schwerpunkt und lokales Beulen separat nachweisen.");
        Ok(
            json!({"inputHash":self.stand,"profile":p,"class":k,"zones":z,"stability":h,"elements":indices,"fem":{"A_Iy_Iz_J_G_m_kN":t.stabwerte()?,"E_MPa":E,"G_MPa":G,"material":t.material,"shape":t.stahlprofil,"density_kN_m3":t.wichte,"loads":s.lasten.iter().filter(|a|a.id==t.id).collect::<Vec<_>>()},"cases":result,"governingIndex":i,"eta":eta,"criteriaMet":eta<=1.&&grenze.is_none(),"additionalCheck":grenze,
 "method":["6.1.4 · gleichförmiger Druck für alle Teile. A und Wel mit kleinstem ρ.","6.1.6 · WEZ vollflächig, kleinster Faktor aus Fließ- und Bruchgrenze.","6.2 · elastisch. ηV = Σ|V|/VRd + ηT. Reduktion 1−max(2ηV−1,0)² bis ηV = 1. Dann keine Reserve.","6.3 · Euler mit Brutto-I. χ, κ und ungünstigste WEZ ohne Lagebonus. Bei BDK Wpl ≤ √(AI) für λLT. Interaktion Ση^0,8.","Intervall- und Stabgrenzen verwenden Betragsmaxima desselben Falls. Nur station zeigt gleichzeitige Schnittwerte in der Reihenfolge N Vy Vz Mt My Mz.","GZG · lokale FEM-Knoten und integrierte Momentenlinie, Extremstellen aus Neigungsnullstellen."]}),
        )
    }
}
