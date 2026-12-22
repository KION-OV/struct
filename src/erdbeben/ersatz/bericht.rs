use super::*;
use eframe::egui::{self, Ui};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Bericht {
    schema: &'static str,
    run: String,
    input: Ansatz,
    sources: Vec<Value>,
    sd: XY,
    lambda: XY,
    base_shear_kn: XY,
    moving_mass_t: f64,
    base_mass_t: f64,
    levels: Vec<EbeneLast>,
    base_cases: [&'static str; 4],
    load_vectors: Vec<(usize, [XY; 4])>,
    cases: Vec<Richtung>,
    open: Vec<String>,
    design_approved: bool,
    method: &'static str,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Richtung {
    case: String,
    index: usize,
    weight_kn: f64,
    factors: [f64; 4],
    resultant: [f64; 6],
    residual: [f64; 6],
    max_node: usize,
    max_ds_mm: f64,
    ds_mm: Vec<Punkt>,
    floors: Vec<Drift>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Drift {
    name: String,
    h_m: f64,
    p_tot_kn: f64,
    v_tot_kn: XY,
    mean_drift_mm: XY,
    theta: f64,
    theta_per_axis: XY,
    separate_drift_mm: XY,
    separate_shear_kn: XY,
    theta_separate: XY,
    theta_max: f64,
    upper_drift_mm: XY,
    upper_reduced_ratio: XY,
    paired_drift_mm: XY,
    paired_reduced_ratio: XY,
    unpaired: usize,
}
fn rueck(k: &Netz, name: &str) -> R<usize> {
    k.faelle
        .iter()
        .position(|f| f == name)
        .ok_or_else(|| format!("{name} · Lastfall fehlt."))
}
fn decks(e: &Geschoss, u: &[Punkt], model: &Modell) -> [(f64, f64, f64); 2] {
    let mass = e.deckenknoten.iter().map(|&i| model.masse[i]).sum::<f64>();
    std::array::from_fn(|d| {
        let mut a = f64::INFINITY;
        let mut b = f64::NEG_INFINITY;
        let mut x = 0.;
        for &i in &e.deckenknoten {
            a = a.min(u[i][d]);
            b = b.max(u[i][d]);
            x += u[i][d] * model.masse[i];
        }
        (x / mass, a, b)
    })
}
pub(crate) fn auswerten(
    s: &System,
    run: &str,
    m: &Netz,
    l: &Lauf,
    stop: &AtomicBool,
) -> R<Option<Bericht>> {
    let Some(a) = &s.ersatzbeben else {
        return Ok(None);
    };
    let b = &a.eingabe;
    let Bild {
        model,
        sd,
        lambda,
        fb,
        ebenen,
        lasten,
    } = a.bild(s, m, Some(l))?;
    let mut voll = b.clone();
    for q in voll.massen.values_mut() {
        q.phi = Some(1.);
    }
    let stat = voll.modell(s, m, l)?;
    let total = (stat.gesamt + stat.ruhend) * G;
    let mut open = std::collections::BTreeSet::new();
    let mut cases = vec![];
    let base = [
        rueck(m, FAELLE[0])?,
        rueck(m, FAELLE[1])?,
        rueck(m, FAELLE[2])?,
        rueck(m, FAELLE[3])?,
    ];
    // Mittelverschiebung je Ebene aus vier Basislasten. Die zugehörigen
    // Anteile werden vor dem 100/30-Ansatz je Richtung mit ihrem tatsächlichen
    // Torsionsvorzeichen ausgewertet. Das Kreuzglied der zweiten Richtung
    // darf eine empfindliche Richtung nicht verdecken.
    let anteile = model
        .ebenen
        .iter()
        .map(|e| base.map(|k| decks(e, &l.faelle[k].u, &model).map(|w| w.0 * b.qd)))
        .collect::<Vec<_>>();
    for k in m.design.iter().filter(|k| k.kind == "ULS_SEIS") {
        if stop.load(Ordering::Relaxed) {
            return Err("Erdbebenrechnung abgebrochen.".into());
        }
        let index = rueck(m, &k.case)?;
        let r = &l.faelle[index];
        let f = FAELLE.map(|id| k.factors[id]);
        let mut ds = vec![[0.; 3]; m.punkte.len()];
        let mut max_ds_mm = 0.;
        let mut max_node = 0;
        for (i, u) in ds.iter_mut().enumerate() {
            for j in 0..4 {
                for d in 0..3 {
                    u[d] += b.qd * f[j] * l.faelle[base[j]].u[i][d];
                }
            }
            let weg = u[0].hypot(u[1]);
            if weg > max_ds_mm {
                max_ds_mm = weg;
                max_node = i;
            }
        }
        // Unabhängige Kontrolle aller sechs Resultierenden der kombinierten
        // FEM-Lasten gegen statische G/Q und die Sollwerte pro Geschoss.
        let mut soll = [0.; 6];
        for (i, &w) in model
            .schwerkraft
            .iter()
            .enumerate()
            .filter(|(_, w)| **w != 0.)
        {
            for d in 0..6 {
                soll[d] += w * l.faelle[i].last[d];
            }
        }
        let mut p = 0.;
        let mut v = [0.; 2];
        let mut floors = vec![];
        for (j, e) in model.ebenen.iter().enumerate().rev() {
            let q = &ebenen[j];
            let [x, y, _] = q.bandmitte_m;
            let [fx, fy] = [q.fi_kn[0] * f[0], q.fi_kn[1] * f[1]];
            let mz = q.mz_knm[0] * f[2] + q.mz_knm[1] * f[3] + x * fy - y * fx;
            for (w, x) in soll
                .iter_mut()
                .zip([fx, fy, 0., -q.z_m * fy, q.z_m * fx, mz])
            {
                *w += x;
            }
            v[0] += fx;
            v[1] += fy;
            p += stat.ebenen[j].masse_t * G;
            let h = e.z
                - if j == 0 {
                    b.basis
                } else {
                    model.ebenen[j - 1].z
                };
            let oben = decks(e, &ds, &model);
            let unten = if j == 0 {
                [(0., 0., 0.); 2]
            } else {
                decks(&model.ebenen[j - 1], &ds, &model)
            };
            let mean: XY = std::array::from_fn(|d| oben[d].0 - unten[d].0);
            let upper: XY = std::array::from_fn(|d| {
                (oben[d].1 - unten[d].2)
                    .abs()
                    .max((oben[d].2 - unten[d].1).abs())
            });
            let theta = p * mean[0].hypot(mean[1]) / (1000. * h * v[0].hypot(v[1]));
            if !theta.is_finite() || !pos(h) || (0..2).any(|d| !pos(v[d].abs()) || !pos(f[d].abs()))
            {
                return Err("Unbrauchbares Verhältnis der Geschosskräfte.".into());
            }
            let theta_per_axis: XY =
                std::array::from_fn(|d| p * mean[d].abs() / (1000. * h * v[d].abs()));
            let separate_drift_mm: XY = std::array::from_fn(|d| {
                let delta =
                    |g: usize| anteile[j][g][d] - if j == 0 { 0. } else { anteile[j - 1][g][d] };
                delta(d) + f[2 + d] / f[d] * delta(2 + d)
            });
            let separate_shear_kn: XY = std::array::from_fn(|d| v[d] / f[d]);
            let theta_separate: XY = std::array::from_fn(|d| {
                p * separate_drift_mm[d].abs() / (1000. * h * separate_shear_kn[d].abs())
            });
            if theta_separate
                .iter()
                .chain(&theta_per_axis)
                .any(|x| !x.is_finite())
            {
                return Err("P-Δ je Richtung nicht auswertbar.".into());
            }
            let theta_max = theta_per_axis
                .into_iter()
                .chain(theta_separate)
                .fold(theta, f64::max);
            if theta_max > 0.1 {
                open.insert(format!(
                    "{} · θ > 0,10 in mindestens einer Auswertung. Rechnung ohne P-Δ nicht für die Bemessung verwenden.",
                    q.name
                ));
            }
            let mut unpaired = 0;
            let mut paar = [0_f64; 2];
            let key = |i: usize| [0, 1].map(|d| (m.punkte[i][d] * 1e7).round() as i64);
            let mut map = BTreeMap::new();
            if j > 0 {
                for &i in &model.ebenen[j - 1].deckenknoten {
                    if map.insert(key(i), ds[i]).is_some() {
                        return Err("Mehrdeutige Knoten für die Geschossdrift.".into());
                    }
                }
            }
            for &i in &e.deckenknoten {
                let u = if j == 0 {
                    [0.; 3]
                } else if let Some(q) = map.get(&key(i)) {
                    *q
                } else {
                    unpaired += 1;
                    continue;
                };
                for d in 0..2 {
                    paar[d] = paar[d].max((ds[i][d] - u[d]).abs());
                }
            }
            let reduziert = |a: f64| a * b.nu / (1000. * h);
            if paar.iter().any(|&v| reduziert(v) > b.grenze) {
                open.insert(format!(
                    "{} · reduzierte Drift am Knotenpaar überschreitet die Eingabe.",
                    q.name
                ));
            } else if unpaired > 0 && upper.iter().any(|&v| reduziert(v) > b.grenze) {
                open.insert(format!("{} · Deckungslücken und erhöhte Driftschranke. Versetzte Fassadenpunkte prüfen.",q.name));
            }
            floors.push(Drift {
                name: q.name.clone(),
                h_m: h,
                p_tot_kn: p,
                v_tot_kn: v,
                mean_drift_mm: mean,
                theta,
                theta_per_axis,
                separate_drift_mm,
                separate_shear_kn,
                theta_separate,
                theta_max,
                upper_drift_mm: upper,
                upper_reduced_ratio: upper.map(reduziert),
                paired_drift_mm: paar,
                paired_reduced_ratio: paar.map(reduziert),
                unpaired,
            });
        }
        floors.reverse();
        let delta = std::array::from_fn::<_, 6, _>(|j| r.last[j] - soll[j]);
        if (total + soll[2]).abs() > 1e-6 * (1. + total)
            || delta
                .iter()
                .zip(soll)
                .any(|(x, y)| !x.is_finite() || x.abs() > 1e-6 * (1. + y.abs()))
            || r.fehler > 1e-5
        {
            return Err(format!("{} · Gesamtlast, Momente oder Gleichgewicht der Erdbebenberechnung widersprüchlich.",k.case));
        }
        cases.push(Richtung {
            case: k.case.clone(),
            index,
            weight_kn: total,
            factors: f,
            resultant: soll,
            residual: delta,
            max_ds_mm,
            max_node,
            ds_mm: ds,
            floors,
        });
    }
    if cases.len() != 32 {
        return Err("Erdbeben · unvollständige Richtungsfälle.".into());
    }
    Ok(Some(Bericht{
        schema:"kionov.seismic-lateral/1",run:run.into(),input:a.as_ref().clone(),sources:model.quellen,sd,lambda,base_shear_kn:fb,moving_mass_t:model.gesamt,base_mass_t:model.ruhend,levels:ebenen,
        base_cases:FAELLE,load_vectors:lasten.into_iter().enumerate().filter(|(_,v)|v.iter().flatten().any(|&x|x!=0.)).collect(),cases,open:open.into_iter().collect(),design_approved:false,
        method:"Horizontal, linear. Je Decke Fi = Fb mi zi / Σ mj zj am Schwerpunkt des Höhenbands, mit getrennten Momentenpaaren. ds = qd × uE ohne G/Q. θ getrennt in X und Y mit jeweils zugehöriger Torsion vor 100/30. Zusätzliche Sensitivitätskontrolle im kombinierten Fall je Achse und als Resultierende. Größter Kennwert für die Warnung. Driftschranke aus den Extremen aufeinanderfolgender Decken, keine Messung an einem realen Punkt. Keine automatische P-Δ-Erhöhung, keine vertikale Anregung oder Kapazitätsbemessung."
    }))
}
impl Bericht {
    pub(crate) fn weisen(&self) -> &[String] {
        &self.open
    }
    pub(crate) fn zeigen(
        &self,
        ui: &mut Ui,
        m: &Netz,
        fall: usize,
    ) -> Option<(usize, crate::raum::Modus)> {
        use crate::raum::Modus;
        let mut ziel = None;
        ui.strong("Erdbeben · horizontale Ersatzkräfte");
        ui.label(format!(
            "{:.3} t beweglich · Fb X/Y {:.2} / {:.2} kN",
            self.moving_mass_t, self.base_shear_kn[0], self.base_shear_kn[1]
        ));
        for a in &self.open {
            ui.colored_label(crate::design::WARNUNG, a);
        }
        crate::erdbeben::gewichte::auszug(ui, &self.sources);
        ui.collapsing("Geschosslasten und maßgebende Erdbebenfälle", |ui| {
            for e in &self.levels {
                ui.label(format!(
                    "{} · F X/Y {:.2?} kN · ± Mz {:.2?} kNm",
                    e.name, e.fi_kn, e.mz_knm
                ));
            }
            ui.horizontal_wrapped(|ui| {
                for key in FAELLE {
                    if ui.button(key).clicked() {
                        ziel = rueck(m, key).ok().map(|j| (j, Modus::Knoten));
                    }
                }
            });
            let theta = |q: &Richtung| q.floors.iter().map(|u| u.theta_max).fold(0., f64::max);
            let drift = |q: &Richtung| {
                q.floors
                    .iter()
                    .flat_map(|u| u.paired_reduced_ratio)
                    .fold(0., f64::max)
            };
            for (name, k) in [("θ", 0), ("ν dr/h", 1), ("ds [mm]", 2)] {
                let wert = |q: &Richtung| match k {
                    0 => theta(q),
                    1 => drift(q),
                    _ => q.max_ds_mm,
                };
                if let Some(hit) = self.cases.iter().max_by(|a, b| wert(a).total_cmp(&wert(b))) {
                    if ui
                        .link(format!("{} · {} = {:.6}", hit.case, name, wert(hit)))
                        .clicked()
                    {
                        ziel = Some((hit.index, Modus::U(0)));
                    }
                }
            }
            egui::ScrollArea::vertical()
                .id_salt("erdbebenwerte")
                .max_height(190.)
                .show(ui, |ui| {
                    for q in &self.cases {
                        if ui
                            .selectable_label(
                                q.index == fall,
                                format!(
                                    "{} · θ {:.4} · ν dr/h {:.5} · ds {:.3} mm",
                                    q.case,
                                    theta(q),
                                    drift(q),
                                    q.max_ds_mm
                                ),
                            )
                            .clicked()
                        {
                            ziel = Some((q.index, Modus::U(0)));
                        }
                    }
                });
        });
        if let Some(r) = self.cases.iter().find(|q| q.index == fall) {
            ui.label(format!(
                "K{} · max. horizontales ds {:.4} mm · rein seismisch mit qd = {:.3}",
                r.max_node, r.max_ds_mm, self.input.eingabe.qd
            ));
            ui.small("Die 3D-Verformung des Gesamtfalls enthält die statischen Gewichte und zeigt elastische FEM-Wege. ds und Drift stehen getrennt hier.");
            for e in &r.floors {
                ui.label(format!(
                    "{} · θ max {:.5} · ν dr/h {:.6?} · {} Knoten ohne direkte Paarung",
                    e.name, e.theta_max, e.paired_reduced_ratio, e.unpaired
                ));
                ui.small(format!(
                    "θ je Richtung X/Y {:.5?} · kombiniert {:.5?} · resultierend {:.5}",
                    e.theta_separate, e.theta_per_axis, e.theta
                ));
                ui.small(format!(
                    "Vor 100/30 · P {:.3} kN · h {:.3} m · V X/Y {:.3?} kN · Drift X/Y {:.4?} mm",
                    e.p_tot_kn, e.h_m, e.separate_shear_kn, e.separate_drift_mm
                ));
            }
        }
        ziel
    }
}
