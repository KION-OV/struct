use super::*;
use schnitte::linie::{Station, Strecke};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Beton {
    pub land: String,
    pub fck: f64,
    pub gamma_c: f64,
    pub alpha_cc: f64,
    pub de_622: bool,
    pub crdc: f64,
    pub k1: f64,
    pub vmin_faktor: f64,
    pub bewehrung: [[Lage; 2]; 2],
    pub beleg: String,
    pub achsen: bool,
    pub ungestoert: bool,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Lage {
    pub a_mm: f64,
    pub as_mm2_m: f64,
    pub lbd_mm: f64,
    pub vorhanden_mm: f64,
}
impl Beton {
    pub(super) fn pruefen(&self, land: &str, h: f64) -> R<()> {
        if self.land != land
            || !(100. ..=1600.).contains(&h)
            || !(16. ..=50.).contains(&self.fck)
            || !(1. ..=2.5).contains(&self.gamma_c)
            || !(0.5..=1.).contains(&self.alpha_cc)
            || !self.achsen
            || self.beleg.trim().chars().count() < 8
        {
            return Err("Land prüfen. Normalbeton C16 bis C50, Dicke 100–1600 mm, γc, αcc, Beleg und Bewehrungsrichtung am Schnitt bestätigen.".into());
        }
        if self.de_622 {
            if land != "DE" {
                return Err("Deutscher Anhang für dieses Land gesperrt.".into());
            }
        } else if !(0.01..=0.25).contains(&self.crdc)
            || !(0. ..=0.4).contains(&self.k1)
            || !(0.001..=0.1).contains(&self.vmin_faktor)
        {
            return Err("Nationale Werte aus dem Projektbeleg eingeben. CRd,c und Vorwert vmin einschließlich γc, k1 für die Normalspannung.".into());
        }
        for j in 0..2 {
            for (i, r) in self.bewehrung[j].iter().enumerate() {
                let d = h - r.a_mm;
                if !(1. ..h * 0.5).contains(&r.a_mm)
                    || !(1. ..=40. * d).contains(&r.as_mm2_m)
                    || !r.lbd_mm.is_finite()
                    || r.lbd_mm <= 0.
                    || !(r.lbd_mm + d..=1e6).contains(&r.vorhanden_mm)
                {
                    return Err(format!("{} / {} · Achsabstand, Längsbewehrung und Weiterführung ab Schnitt ≥ lbd + d prüfen.",["n","t"][j],["−z","+z"][i]));
                }
            }
        }
        Ok(())
    }
    pub(super) fn widerstand(&self, h: f64, j: usize, n: f64) -> R<(f64, Value)> {
        let fcd = self.fck * self.alpha_cc / self.gamma_c;
        // Normalkraft positiv bei Zug. Einschnürung / Öffnung werden nicht
        // zu einem Ersatzquerschnitt zusammengefasst. Einheit 1 m.
        if -n / h >= 0.2 * fcd {
            return Err(
                "Druck ≥ 0,2 fcd · Anwendungsbereich des Streifenansatzes verlassen.".into(),
            );
        }
        let sigma = -n.max(0.) / h;
        let mut min = f64::INFINITY;
        let mut lagen = vec![];
        for r in &self.bewehrung[j] {
            let d = h - r.a_mm;
            let (crdc, k1, faktor) = if self.de_622 {
                (
                    0.15 / self.gamma_c,
                    0.12,
                    (0.0525 - 0.015 * ((d - 600.) / 200.).clamp(0., 1.)) / self.gamma_c,
                )
            } else {
                (self.crdc, self.k1, self.vmin_faktor)
            };
            let k = (1. + (200. / d).sqrt()).min(2.);
            let rho = (r.as_mm2_m / (1000. * d)).min(0.02);
            let va = crdc * k * (100. * rho * self.fck).cbrt();
            let vb = faktor * k.powf(1.5) * self.fck.sqrt();
            let vrd = d * (va.max(vb) + k1 * sigma);
            if !vrd.is_finite() || vrd <= 0. {
                return Err("Kein positiver VRd,c unter Zug. Zugtragwirkung und Schubbewehrung gesondert untersuchen.".into());
            }
            min = min.min(vrd);
            lagen.push(json!({"dMm":d,"rho":rho,"k":k,"CRdc":crdc,"k1":k1,"vminFactor":faktor,"vminMPa":vb,"baseMPa":va,"VRdcKnM":vrd,"requiredLengthMm":r.lbd_mm+d}));
        }
        Ok((
            min,
            json!({"fcdMPa":fcd,"NknM":n,"sigmaCpMPa":sigma,"faces":lagen,"VRdcKnM":min}),
        ))
    }
}
impl Feld {
    pub(super) fn flaeche(&self, t: &Körper, e: &Ergebnis, land: &str, z: &mut Zeilen) -> R<()> {
        let linie = |v: &Strecke| v.line.id == self.id && v.line.name == self.linie;
        let p = e.schnitte.lines.iter().find(|x| linie(x)).ok_or(
            "Passende Messlinie auf dem Bauteil unter Netz und Lauf anlegen und berechnen.",
        )?;
        let h = t.b * 1000.;
        let beton = self.art == Art::Beton;
        if beton {
            if e.m.orthotrop.contains_key(&self.id)
                || e.m
                    .schalen
                    .iter()
                    .filter(|v| v.2 == self.id)
                    .any(|v| (v.1 - t.b).abs() > 1e-8)
            {
                return Err("Gleichmäßig dicke isotrope Ortbetonfläche erforderlich.".into());
            }
            self.beton.pruefen(land, h)?;
            if p.line.anschluss || !self.beton.ungestoert {
                z.offen("Anschluss oder D-Bereich. Streifenwerte nur zur Diagnose. Lastübertragung separat belegen.")
            }
            if !t
                .material
                .split(|c: char| !c.is_ascii_alphanumeric())
                .any(|x| x.eq_ignore_ascii_case(&format!("C{}", self.beton.fck)))
            {
                z.offen("Betonklasse mit dem Material der Schale abgleichen.")
            }
            z.method.push("EC2 6.2.2 · VRd,c = d · [max(CRd,c · k · ∛(100 ρl fck), vmin) + k1 σcp] in kN/m. σcp berücksichtigt nur den ungünstigen Zug. Je Richtung der kleinere Widerstand beider Lagen. Kein Abzug auflagernaher Lasten.".into());
            z.method.push("Beide Grenzwerte jedes Dreiecksstücks, n quer zur Schnittlinie, t von B nach A. Σ |Qj|/VRd,c,j ist eine zusätzliche konservative Interaktionskontrolle. Kein Nachweis von Durchstanzen, Verbund oder Schubbewehrung.".into());
        }
        z.axes = p.axes;
        z.method.push("Ein Wegabschnitt je durchgängiger Materialstrecke. Die Sehne verläuft zwischen den verschobenen Enden. Ihre Länge ist eine Messbasis, kein automatischer Auflagerabstand. GZG verwendet die modellierte Steifigkeit.".into());
        self.streifen(p, h, z, false)?;
        if let Some(v) = &e.vergleich {
            let q = v
                .section_balance
                .as_ref()
                .and_then(|b| b.lines.iter().find(|x| linie(x)))
                .ok_or("Messlinie fehlt im feineren Netz.")?;
            if p.line != q.line || p.cases.len() != q.cases.len() {
                return Err("Abweichende Messlinie oder Fallzahl.".into());
            }
            self.streifen(q, h, z, true)?;
            if let Some(q) = v.ziel.offen.get(&self.linie) {
                z.offen(format!("{} · {q}", self.linie));
            }
            if let Some(g) = v.ziel.sections.get(&self.linie) {
                for (typ, f) in g.iter().filter(|(_, r)| r.exceeded) {
                    z.offen(format!(
                        "{} · {typ} in {} um Δ {:+.4} {} verschieden.",
                        self.linie, f.case, f.delta, f.unit
                    ));
                }
            } else {
                z.offen("Messlinie ohne numerische Gegenprobe.")
            }
        }
        Ok(())
    }
    fn streifen(&self, p: &Strecke, h: f64, z: &mut Zeilen, fein: bool) -> R<()> {
        let dir = self.richtung.achse(p.axes);
        for (k, c) in p.cases.iter().enumerate() {
            let gzg = GZG.iter().position(|&a| a == c.family);
            if gzg.is_none() && !(c.family == "ULS_STR" && self.art == Art::Beton) {
                continue;
            }
            let mut start = 0;
            for (span, &[a, b]) in p.spans_m.iter().enumerate() {
                let len = b - a;
                let erst = start;
                while start < c.samples.len() && c.samples[start].x_m <= b + 1e-9 {
                    start += 1;
                }
                if start == erst || (start - erst) % 2 != 0 || len <= 0. {
                    return Err("Schnittstrecke ohne eindeutige Elementenden.".into());
                }
                let eintrag = |q: &Station,
                               i: usize,
                               label,
                               unit,
                               value: f64,
                               limit: Option<f64>,
                               details| Wert {
                    kind: c.family,
                    case: c.case.clone(),
                    case_index: k,
                    companion: None,
                    label,
                    unit,
                    element: q.face,
                    x_m: q.x_m,
                    xyz_m: minus(p.line.a, p.axes[1].map(|j| j * q.x_m)),
                    displacement_mm: q.u_mm,
                    side: if i % 2 == 0 { "right" } else { "left" },
                    simultaneous: q.local_per_m,
                    value,
                    limit,
                    utilization: limit.map(|g| value.abs() / g),
                    details,
                };
                if let Some(j) = gzg {
                    for relativ in [false, true] {
                        let wert =
                            |q: &Station| dot(dir, if relativ { q.chord_mm } else { q.u_mm });
                        let (i, q) = c.samples[erst..start]
                            .iter()
                            .enumerate()
                            .max_by(|(_, x), (_, y)| wert(x).abs().total_cmp(&wert(y).abs()))
                            .unwrap();
                        let limit = if relativ {
                            self.weg(j, len)
                        } else {
                            (self.absolut_mm[j] > 0.).then_some(self.absolut_mm[j])
                        };
                        z.fuege(eintrag(q,i,if relativ{"Sehne"}else{"Absolut"},"mm",wert(q),limit,
                            json!({"spanM":[a,b],"direction":dir,"uStartMm":c.spans[span].u0_mm,"uEndMm":c.spans[span].u1_mm,"NttMttQt":q.transverse_per_m})),fein)?;
                    }
                } else {
                    let mut max: [Option<Wert>; 3] = [None, None, None];
                    for (i, q) in c.samples[erst..start].iter().enumerate() {
                        let [n, _, v, _, _, _] = q.local_per_m;
                        let [nt, _, vt] = q.transverse_per_m;
                        let ort = |x: String| {
                            format!(
                                "{} · {} · Element {}, x = {:.4} m · {x}",
                                if fein { "Kontrollnetz" } else { "Grundnetz" },
                                c.case,
                                q.face,
                                q.x_m
                            )
                        };
                        let (rn, dn) = self.beton.widerstand(h, 0, n).map_err(ort)?;
                        let (rt, dt) = self.beton.widerstand(h, 1, nt).map_err(ort)?;
                        let sum = v.abs() / rn + vt.abs() / rt;
                        for (j, (label, unit, val, limit)) in [
                            ("Qn", "kN/m", v, rn),
                            ("Qt", "kN/m", vt, rt),
                            ("Σ |Q|/VRd,c", "–", sum, 1.),
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            if max[j]
                                .as_ref()
                                .is_none_or(|u| val.abs() / limit > u.utilization.unwrap())
                            {
                                max[j] = Some(eintrag(
                                    q,
                                    i,
                                    label,
                                    unit,
                                    val,
                                    Some(limit),
                                    json!({"spanM":[a,b],"NttMttQt":q.transverse_per_m,"surface":q.surface,"n":dn,"t":dt,"etaSum":sum}),
                                ));
                            }
                        }
                    }
                    for row in max.into_iter().flatten() {
                        z.fuege(row, fein)?;
                    }
                }
            }
            if start != c.samples.len() {
                return Err("Stichproben außerhalb der Messstrecke.".into());
            }
            if !fein {
                z.complete_cases += 1;
            }
        }
        Ok(())
    }
}
