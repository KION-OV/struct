use super::*;
fn ratio(n: f64, d: f64) -> R<f64> {
    if n <= 1e-8 {
        Ok(0.)
    } else if d > 0. && n.is_finite() && d.is_finite() {
        Ok(n / d)
    } else {
        Err("Positive Beanspruchung ohne Widerstand".into())
    }
}
impl Balken {
    pub(super) fn trag(&self, q: &Q, p: &stabschnitt::Probe, de: bool) -> R<(f64, Value)> {
        let [n, _, vz, mt, m, _] = p.values;
        let v = vz.abs() * 1e3;
        let t = mt.abs() * 1e6;
        let c = self.cot;
        let z = self.z;
        let bw = q.bw;
        if de && n > 1e-6 && c > 1. {
            return Err("DE · Längszug erfordert im vereinfachten Ansatz cot θ = 1".into());
        }
        if t > 1e-3
            && (q.hf > 0.
                || c != 1.
                || (de && q.c.iter().any(|a| (2. * a - self.tef).abs() > 1e-5)))
        {
            return Err(
                "Torsion nur im Rechteck mit 45° und für DE tef = 2 a an allen Rändern".into(),
            );
        }
        let ak = (bw - self.tef) * (q.h - self.tef);
        let uk = 2. * (bw + q.h - 2. * self.tef);
        let asw = std::f64::consts::PI * self.buegel.powi(2) / 4. / self.abstand;
        let d = q.h - q.c[usize::from(m > 0.)];
        let k = (1. + (200. / d).sqrt()).min(2.);
        let rho = (q.bars[usize::from(m > 0.)] / (bw * d)).min(0.02);
        let [cr, k1, v0] = if de {
            [
                0.15 / self.gc,
                0.12,
                (0.0525 - 0.015 * ((d - 600.) / 200.).clamp(0., 1.)) / self.gc,
            ]
        } else {
            self.vr
        };
        let cp = (-1000. * n / q.a).min(0.2 * q.fcd);
        let vrdc = ((cr * k * (100. * rho * self.fck).cbrt())
            .max(v0 * k.powf(1.5) * self.fck.sqrt())
            + k1 * cp)
            .max(0.)
            * bw
            * d
            / 1000.;
        let strut = self.nu * q.fcd / (c + 1. / c);
        let vrmax = bw * z * strut;
        let trmax = 2. * ak * self.tef * strut;
        let flow = t / (2. * ak);
        let tors = flow / (q.fyd * c);
        let shear = v / (z * q.fyd * c);
        let needed = (shear.max(self.rho_w * bw)) / 2. + tors;
        let long = flow * c / q.fyd;
        let side = long * (q.h - self.tef);
        let edge = long * (bw - self.tef);
        let interaction = v / vrmax + t / trmax;
        let mut eta = interaction
            .max(needed / asw)
            .max(ratio(side, self.seiten_as)?);
        if t > 1e-3 && self.abstand > uk / 8. {
            return Err("Torsionsbügelabstand über uk/8".into());
        }
        let low = q.grenze(n, false)?;
        let high = q.grenze(n, true)?;
        let check = |m: f64, lo: f64, hi: f64| -> R<f64> {
            if lo >= 0. || hi <= 0. {
                return Err("Asymmetrischer N-M-Bereich ohne M = 0".into());
            }
            Ok((m / lo).max(m / hi))
        };
        eta = eta.max(check(m, low.my, high.my)?);
        let delta = v * c / 2.;
        let mut zug = vec![];
        for i in 0..2 {
            let lever = if i == 0 {
                q.c[i] - q.y
            } else {
                q.h - q.c[i] - q.y
            };
            let add = delta / 1000.;
            let edge_n = edge * q.fyd / 1000.;
            let nn = n + add + 2. * edge_n;
            let mm = m + (add * lever + edge_n * (q.h - q.c[1] + q.c[0] - 2. * q.y)) / 1000.;
            let lo = q.grenze(nn, false)?;
            let hi = q.grenze(nn, true)?;
            let utilization = check(mm, lo.my, hi.my)?;
            eta = eta.max(utilization);
            zug.push(json!({"side":i,"N":nn,"My":mm,"range":[lo.my,hi.my],"ratio":utilization}));
        }
        let mut anchor = vec![];
        if p.x_m.abs() < 1e-8 || p.side == "left" && p.x_m > 0. {
            let end = usize::from(p.x_m > 1e-8);
            for i in 0..2 {
                let bending = if i == 0 { -m } else { m };
                let f = (delta + n * 1e3).max(if de { 0.5 * v } else { 0. })
                    + bending.max(0.) * 1e6 / z
                    + edge * q.fyd;
                let stress = f / q.bars[i];
                let fbd = 2.25 * self.verbund[i] * self.fctd;
                let lb = self.phi[i] * stress / (4. * fbd);
                let required = lb
                    .max(self.mind_l * self.phi[i])
                    .max(100.)
                    .max(self.linie[end]);
                let r = (required / self.anker[end]).max(stress / q.fyd);
                anchor.push(json!({"end":end,"side":i,"forceKN":f/1000.,"fbd":fbd,"sigma":stress,"lb":lb,"required":required,"available":self.anker[end],"ratio":r}));
            }
        }
        let mut flange = Value::Null;
        if q.hf > 0. {
            let vf = v / z * (q.b - bw) / (2. * q.b * q.hf);
            let cap = self.nu * q.fcd / (self.cot_f + 1. / self.cot_f);
            let af = vf * q.hf / (self.cot_f * q.fyd);
            let r = (vf / cap).max(ratio(af, self.flansch_as / 1000.)?);
            flange = json!({"vEd":vf,"vMax":cap,"AsPerM":af*1000.,"ratio":r,"method":"Näherung V/z bei gleichmäßigem Gurtfluss"});
            eta = eta.max(r);
        }
        Ok((
            eta,
            json!({"negative":low,"positive":high,"deltaFtKN":delta/1000.,"longitudinalChecks":zug,"shear":{"VRdc":vrdc,"rho":rho,"k":k,"sigmaCP":cp,"VRdMax":vrmax/1000.,"VRds":2.*asw*z*q.fyd*c/1000.,"TRdMax":trmax/1e6,"interaction":interaction,"AswPerLeg":asw,"requiredPerLeg":needed,"shearBothLegs":shear,"torsionPerLeg":tors,"Ak":ak,"uk":uk,"torsionLongTotal":long*uk,"sideAs":side,"edgeAs":edge},"anchorage":anchor,"flange":flange}),
        ))
    }
    pub(super) fn rechnen(&self, e: &Eingabe, s: &System, m: &Netz, l: &Lauf) -> R<Value> {
        let (t, q) = self.basis(e, s)?;
        let de = e.land == "DE";
        let ids: Vec<_> = m
            .staebe
            .iter()
            .enumerate()
            .filter(|(_, r)| r.4 == self.id)
            .map(|(i, _)| i)
            .collect();
        let n = s.norm.as_ref().unwrap();
        if m.regelstand != hash(&(n, &m.design, &s.kombinationen))
            || m.design.is_empty()
            || l.faelle.iter().any(|f| !f.schritte.is_empty())
        {
            return Err("Aktuellen linearen Normlauf herstellen".into());
        }
        if t.beton_gurt.is_some() && m.querschnitte.get(&self.id) != Some(&t.stabwerte()?) {
            return Err("T-Profil im Netz veraltet".into());
        }
        let serie = stabschnitt::auswerten(t, m, l, &ids)?;
        let [a, b] = t.punkte.unwrap();
        let length = norm(minus(b, a));
        let bars = self
            .raum
            .as_ref()
            .map(|r| r.staebe(self, &q))
            .transpose()?
            .unwrap_or_default();
        let [_, _, _, j, g] = t.stabwerte()?;
        let mut cases = vec![];
        let mut open = BTreeSet::<String>::new();
        let mut max = (self.as_min[0] / q.bars[0])
            .max(self.as_min[1] / q.bars[1])
            .max(
                (if bars.is_empty() {
                    q.bars.iter().sum::<f64>() + 2. * self.seiten_as
                } else {
                    bars.iter().map(|b| b.a).sum()
                }) / (self.rho_max * q.a),
            );
        let iy = t.stabwerte()?[1] * 1e12;
        let mcr = [q.y, q.h - q.y].map(|y| self.fctm * iy / y / 1e6);
        let mind = std::array::from_fn::<_, 2, _>(|i| {
            self.as_min[i].max(if de {
                mcr[i] * 1e6 / (self.z * self.fyk)
            } else {
                0.
            })
        });
        for (a, b) in mind.iter().zip(q.bars) {
            max = max.max(a / b)
        }
        let mut mass = json!({"detail":"Bewehrungsgrenzen","ratio":max});
        let mut blocked = false;
        for kind in ["ULS_STR", "SLS_CHAR", "SLS_FREQ", "SLS_QP"] {
            if !m.design.iter().any(|f| f.kind == kind) {
                open.insert(format!("{kind} fehlt"));
                blocked = true;
            }
        }
        if self.raum.is_some() {
            open.insert("Räumliche Berechnung · Risszonen, Torsionsgebrauch, Verankerung und Kraftumlagerung separat beurteilen".into());
        } else if q.hf > 0. {
            open.insert("Gurtanschluss über tatsächliche Kraftdifferenzen, Querbiegung und Rissverteilung außerhalb Steg prüfen".into());
        }
        for f in serie.cases {
            let d = m.design.iter().find(|k| k.case == f.case);
            let kind = d.map_or("BASIS_OR_MANUAL", |x| x.kind);
            let service = kind.starts_with("SLS_");
            let str_fall = kind == "ULS_STR";
            let mut samples = vec![];
            let mut curve = vec![];
            let mut horizontal = vec![];
            let mut peak = 0f64;
            let mut index = None;
            let mut errors = BTreeSet::new();
            for p in &f.samples {
                let [n, vy, _, _, my, mz] = p.values;
                let mut r = json!(p);
                if !service && !str_fall {
                    samples.push(r);
                    continue;
                }
                if p.values[3].abs() > 1e-6 {
                    open.insert(
                        "Torsion · Schubrisse, Eck- und Seitenstahl, Stöße separat prüfen".into(),
                    );
                }
                let calc = (|| -> R<(f64, Value)> {
                    if let Some(r) = &self.raum {
                        let (eta, out, k) = r.punkt(self, &q, &bars, p, kind, de, length, j, g)?;
                        if service {
                            curve.push((p.x_m * 1000., k[0]));
                            horizontal.push((p.x_m * 1000., k[1]));
                        }
                        return Ok((eta, out));
                    }
                    if vy.abs() > 1e-6 || mz.abs() > 1e-6 {
                        return Err(
                            "Querbiegung Mz oder Vy · räumlicher Nachweis erforderlich".into()
                        );
                    }
                    if str_fall {
                        let (mut ratio, mut u) = self.trag(&q, p, de)?;
                        if p.x_m > 1e-8 && (length - p.x_m).abs() > 1e-8 {
                            u["anchorage"] = json!([]);
                        }
                        for a in u["anchorage"].as_array().unwrap() {
                            ratio = ratio.max(a["ratio"].as_f64().unwrap())
                        }
                        return Ok((ratio, u));
                    }
                    let long = kind == "SLS_QP";
                    let x = q.dienst(self, n, my, long, de)?;
                    let mut eta = x.druck / (self.spann[usize::from(long)] * self.fck);
                    for i in 0..2 {
                        eta = eta
                            .max(x.sigma[i].abs() / (self.spann[2] * self.fyk))
                            .max(x.wk[i] / self.wmax)
                    }
                    curve.push((p.x_m * 1000., x.k));
                    Ok((eta, json!(x)))
                })();
                match calc {
                    Ok((eta, result)) if eta.is_finite() => {
                        if eta > peak || index.is_none() {
                            peak = eta;
                            index = Some(samples.len())
                        }
                        r["ratio"] = json!(eta);
                        r["check"] = result;
                    }
                    x => {
                        let msg = x
                            .err()
                            .unwrap_or_else(|| "Keine endliche Ausnutzung".into());
                        errors.insert(msg.clone());
                        r["block"] = json!(msg);
                        blocked = true;
                    }
                }
                samples.push(r);
            }
            if let Some(r) = &self.raum {
                if str_fall && q.hf > 0. {
                    for i in 1..samples.len() {
                        match r.anschluss(self, &q, &samples[i - 1], &samples[i]) {
                            Ok(Some((eta, out))) => {
                                samples[i]["connection"] = out;
                                if eta > peak {
                                    peak = eta;
                                    index = Some(i)
                                }
                            }
                            Ok(None) => {}
                            Err(msg) => {
                                samples[i]["jointBlock"] = json!(msg);
                                errors.insert(msg);
                                blocked = true;
                            }
                        }
                    }
                }
            }
            let mut deflection = Value::Null;
            if service && errors.is_empty() {
                let w = biegelinie(&curve, length * 1000.);
                let (j, abs) = w
                    .iter()
                    .enumerate()
                    .map(|(i, x)| (i, x.abs()))
                    .max_by(|a, b| a.1.total_cmp(&b.1))
                    .unwrap();
                let limit = self.grenze[usize::from(kind == "SLS_QP")];
                deflection = json!({"chordMm":w,"maxAbsMm":abs,"xM":f.samples[j].x_m,"limitMm":limit,"ratio":abs/limit});
                if abs / limit > peak {
                    peak = abs / limit;
                    index = Some(j);
                }
                if let Some(r) = &self.raum {
                    let y = biegelinie(&horizontal, length * 1000.);
                    let (pos, value) = y
                        .iter()
                        .enumerate()
                        .map(|(i, x)| (i, x.abs()))
                        .max_by(|a, b| a.1.total_cmp(&b.1))
                        .unwrap();
                    deflection["horizontal"] = json!({"chordMm":y,"maxMm":value,"limitMm":r.lateral,"ratio":value/r.lateral,"xM":f.samples[pos].x_m});
                    if value / r.lateral > peak {
                        peak = value / r.lateral;
                        index = Some(pos)
                    }
                }
                if curve
                    .windows(2)
                    .any(|p| p[1].0 - p[0].0 > length * 1000. / 24. + 1e-6)
                {
                    open.insert(
                        "Biegelinie · Stationsraster auf mindestens 24 Intervalle verdichten"
                            .into(),
                    );
                }
            }
            if peak > max {
                max = peak;
                mass = json!({"case":f.case,"kind":kind,"ratio":max,"sample":index,"station":index.map(|i|f.samples[i])})
            }
            cases.push(json!({"case":f.case,"kind":kind,"factors":d.map(|x|&x.factors),"samples":samples,"evaluated":(service||str_fall)&&errors.is_empty(),"complete":false,"peak":index.map(|_|peak),"criticalSample":index,"deflection":deflection,"issues":errors}));
        }
        open.insert("Knoten, tatsächliche Verankerung, Zwang, Lastgeschichte und Querbewehrungsdetails fachlich prüfen".into());
        open.insert("Biegelinie relativ zur Stabsehne. Netz, Auflagerbewegungen und Umlagerung bei Rissbildung prüfen".into());
        Ok(
            json!({"memberId":self.id,"axisM":t.punkte,"offsetM":t.versatz,"lengthM":length,"McrKNm":mcr,"AsMin":mind,"section":q,"longitudinalBars":bars,"elementIndices":ids,"review":self.stand,"cases":cases,"maxRatio":max,"governing":mass,"exceeded":max>1.,"blockedCases":blocked,"open":open,"designApproved":false}),
        )
    }
}
// w'' = -k. Beide Grenzwerte an Zwischenknoten bleiben getrennt.
pub(super) fn biegelinie(data: &[(f64, f64)], length: f64) -> Vec<f64> {
    let (mut slope, mut w) = (0., 0.);
    let mut out = vec![0.];
    for pair in data.windows(2) {
        let [(a, u), (b, v)] = [pair[0], pair[1]];
        let dx = b - a;
        w += dx * slope - dx * dx * (2. * u + v) / 6.;
        slope -= dx * (u + v) / 2.;
        out.push(w);
    }
    for (y, (x, _)) in out.iter_mut().zip(data) {
        *y -= w * x / length;
    }
    out
}
