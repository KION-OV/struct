use super::*;
pub(super) struct Antwort<'a> {
    pub v: &'a Eingabe,
    pub b: &'a Basis,
    pub model: &'a Modell,
    pub m: &'a Netz,
    pub formen: &'a [Fall],
    pub torsion: &'a [Fall],
    pub l: &'a Lauf,
    pub rho: Vec<Vec<f64>>,
    pub faktoren: Vec<[f64; 3]>,
    pub faktor: f64,
}
#[derive(Serialize)]
struct Wert {
    statisch: f64,
    cqc: [f64; 3],
    torsion: [f64; 2],
    richtung: [f64; 3],
    amplitude: f64,
    intervall: [f64; 2],
}
impl Antwort<'_> {
    fn kombi(&self, x: [f64; 3]) -> f64 {
        if let Some(a) = self.v.anteil {
            let max = x.iter().copied().fold(0., f64::max);
            max + a * (x.iter().sum::<f64>() - max)
        } else {
            x[0].hypot(x[1]).hypot(x[2])
        }
    }
    fn cqc(&self, x: &[f64]) -> R<f64> {
        let mut sum = 0.;
        let mut abs = 0.;
        for (i, &a) in x.iter().enumerate() {
            for (j, &b) in x[..=i].iter().enumerate() {
                let w = a * b * self.rho[i][j] * if i == j { 1. } else { 2. };
                sum += w;
                abs += w.abs();
            }
        }
        if !sum.is_finite() || sum < -1e-10 * abs {
            return Err("CQC-Bilanz numerisch ungültig".into());
        }
        Ok(sum.max(0.).sqrt())
    }
    fn wert(&self, f: impl Fn(&Fall) -> f64, weg: bool) -> R<Wert> {
        let statisch = self
            .model
            .schwerkraft
            .iter()
            .zip(&self.l.faelle)
            .filter(|(w, _)| **w != 0.)
            .map(|(w, a)| w * f(a))
            .sum::<f64>();
        let skala = if weg {
            [self.b.qd, self.b.qd, self.v.qdz]
        } else {
            [1.; 3]
        };
        let roh: Vec<_> = self.formen.iter().map(&f).collect();
        let mut cqc = [0.; 3];
        let torsion: [f64; 2] = std::array::from_fn(|i| f(&self.torsion[i]) * skala[i]);
        let mut richtung = [0.; 3];
        for d in 0..3 {
            let w: Vec<_> = roh
                .iter()
                .zip(&self.faktoren)
                .map(|(a, g)| a * g[d] * skala[d])
                .collect();
            cqc[d] = self.cqc(&w)?;
            richtung[d] =
                self.faktor * (cqc[d] + torsion.get(d).copied().unwrap_or_default().abs());
        }
        let amplitude = self.kombi(richtung);
        if !amplitude.is_finite() || !statisch.is_finite() {
            return Err("Nicht endliche Erdbebenwirkung".into());
        }
        Ok(Wert {
            statisch,
            cqc,
            torsion,
            richtung,
            amplitude,
            intervall: [statisch - amplitude, statisch + amplitude],
        })
    }
    fn komponenten(&self, n: usize, weg: bool, f: impl Fn(&Fall, usize) -> f64) -> R<Vec<Wert>> {
        (0..n).map(|i| self.wert(|a| f(a, i), weg)).collect()
    }
    fn decke(&self, r: &Fall, j: usize, d: usize) -> f64 {
        let ind = &self.model.ebenen[j].deckenknoten;
        ind.iter()
            .map(|&i| r.u[i][d] * self.model.masse[i])
            .sum::<f64>()
            / ind.iter().map(|&i| self.model.masse[i]).sum::<f64>()
    }
    pub fn geschosse(
        &mut self,
        gravity: &Modell,
        mo: &modal::Moden,
        out: &mut Value,
        stop: &AtomicBool,
    ) -> R<()> {
        let mut zeilen = vec![];
        let mut max = 0_f64;
        let mut maxdr = 0_f64;
        let mut p = 0.;
        let mut shears = vec![[0.; 3]; mo.formen.len()];
        for (j, e) in self.model.ebenen.iter().enumerate().rev() {
            if stop.load(Ordering::Relaxed) {
                return Err("Abgebrochen".into());
            }
            let h = e.z
                - if j == 0 {
                    self.b.basis
                } else {
                    self.model.ebenen[j - 1].z
                };
            let gj = gravity.ebenen[j].masse_t * G;
            p += gj;
            for (k, f) in mo.formen.iter().enumerate() {
                for &i in &e.knoten {
                    for d in 0..3 {
                        shears[k][d] += f.last[3 * i + d]
                    }
                }
            }
            let mut pruefung = vec![];
            for d in 0..2 {
                let diff = self.wert(
                    |r| self.decke(r, j, d) - if j == 0 { 0. } else { self.decke(r, j - 1, d) },
                    true,
                )?;
                let mut v = [0.; 3];
                for a in 0..3 {
                    v[a] = self.cqc(
                        &shears
                            .iter()
                            .zip(&self.faktoren)
                            .map(|(x, f)| x[d] * f[a])
                            .collect::<Vec<_>>(),
                    )?;
                }
                if v[d] <= 1e-8 {
                    return Err(format!(
                        "{} · keine belastbare Geschossquerkraft",
                        self.b.ebenen[j].name
                    ));
                }
                let theta = p * diff.richtung[d] / (1000. * h * v[d]);
                let kombiniert = p * diff.amplitude / (1000. * h * self.kombi(v));
                max = max.max(theta).max(kombiniert);
                let mut rand = vec![];
                let mut nicht = vec![];
                let mut lokal = diff.amplitude;
                for &i in &e.deckenknoten {
                    let xy = self.m.punkte[i];
                    let unten = if j == 0 {
                        None
                    } else {
                        self.model.ebenen[j - 1]
                            .deckenknoten
                            .iter()
                            .find(|&&k| {
                                let q = self.m.punkte[k];
                                (q[0] - xy[0]).hypot(q[1] - xy[1]) < 1e-6
                            })
                            .copied()
                    };
                    if j > 0 && unten.is_none() {
                        nicht.push(i);
                        continue;
                    }
                    let delta = self.wert(|r| r.u[i][d] - unten.map_or(0., |k| r.u[k][d]), true)?;
                    lokal = lokal.max(delta.amplitude);
                    rand.push(json!({"node":i,"below":unten,"driftMm":delta.amplitude}));
                }
                let ratio = self.b.nu * lokal / (1000. * h);
                maxdr = maxdr.max(ratio);
                pruefung.push(json!({"axis":(["X","Y"])[d],"differenceMm":diff,"shearByExcitationKN":v,"directShearKN":v[d],"combinedShearKN":self.kombi(v),"theta":theta,"combinedSensitivity":kombiniert,"nodeDrift":rand,"unpairedNodes":nicht,"maxDriftMm":lokal,"firstOrderReducedDrift":ratio}));
            }
            zeilen.push(json!({"name":self.b.ebenen[j].name,"heightM":h,"levelGravityKN":gj,"PtotKN":p,"massT":e.masse_t,"directions":pruefung}));
        }
        zeilen.reverse();
        if max > 0.3 {
            out["block"] = json!("θ > 0,30 · Stabilitätsgrenze überschritten")
        } else if max > 0.2 {
            out["block"] = json!("θ > 0,20 · genauere Berechnung zweiter Ordnung erforderlich")
        } else if max > 0.1 {
            if self.v.vergroessern == Some(true) {
                self.faktor = 1. / (1. - max)
            } else {
                out["block"] =
                    json!("P-Δ berücksichtigen · vereinfachte Vergrößerung nicht gewählt")
            }
        }
        for z in &mut zeilen {
            for d in z["directions"].as_array_mut().unwrap() {
                let r = d["firstOrderReducedDrift"].as_f64().unwrap() * self.faktor;
                d["reducedDrift"] = json!(r);
                d["exceeded"] = json!(r > self.b.grenze);
            }
        }
        out["storeys"] = json!(zeilen);
        out["stability"] = json!({"maxSensitivity":max,"globalFactor":self.faktor,"firstOrderOnly":!out["block"].is_null(),"maxReducedDrift":maxdr*self.faktor,"limit":self.b.grenze,"exceeded":maxdr*self.faktor>self.b.grenze,"gravityMovingKN":p,"gravityBaseKN":gravity.ruhend*G});
        Ok(())
    }
    pub fn auswerten(&self, out: &mut Value, stop: &AtomicBool) -> R<()> {
        let m = self.m;
        let mut lager = vec![];
        for (j, &i) in m.lager.iter().enumerate() {
            lager.push(json!({"node":i,"effects":self.komponenten(6,false,|r,d|r.lager[j][d])?}))
        }
        out["supportReactions"] = json!(lager);
        out["baseReaction"] = json!(self.komponenten(6, false, |r, d| r.reaktion[d])?);
        let mut bars = vec![];
        let mut faces = vec![];
        let mut knoten = vec![];
        for (i, (_, _, _, _, id)) in m.staebe.iter().enumerate() {
            if stop.load(Ordering::Relaxed) {
                return Err("Abgebrochen".into());
            }
            bars.push(json!({"elementIndex":i,"memberId":id,"ends":self.komponenten(12,false,|r,j|r.enden[i][j])?}));
        }
        for (i, (_, _, id)) in m.schalen.iter().enumerate() {
            if stop.load(Ordering::Relaxed) {
                return Err("Abgebrochen".into());
            }
            faces.push(json!({"faceIndex":i,"memberId":id,"centre":self.komponenten(8,false,|r,j|r.mitte[i][j])?}));
        }
        for i in 0..m.punkte.len() {
            if stop.load(Ordering::Relaxed) {
                return Err("Abgebrochen".into());
            }
            knoten.push(self.komponenten(3, true, |r, j| r.u[i][j])?);
        }
        out["barEffects"] = Value::Array(bars);
        out["faceEffects"] = Value::Array(faces);
        out["nodeDisplacementMm"] = json!(knoten);
        out["status"] = json!("Räumliche skalare Erdbebenhüllen · Fachprüfung offen");
        Ok(())
    }
}
