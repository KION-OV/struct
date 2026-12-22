//! Von der Eingabezeile über das tatsächlich assemblierte Netz bis zur
//! Gebäuderesultierenden. Nur Lasten werden addiert, nie Ergebnisextrema.
use super::*;
use crate::{bauwerkslauf::schnitte::addiere, fem::Lauf};
use std::sync::atomic::{AtomicBool, Ordering};
type Kraft = [f64; 6];
#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Pruefung {
    run: String,
    reference: &'static str,
    rows: Vec<Position>,
    per_recipient_storey: BTreeMap<String, BTreeMap<String, Kraft>>,
    cases: Vec<Vergleich>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Position {
    index: usize,
    case: String,
    recipient: String,
    storey: String,
    source: String,
    kind: &'static str,
    actions: Kraft,
}
#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct Vergleich {
    case: String,
    leading_group: Vec<String>,
    factors: BTreeMap<String, f64>,
    expected: Kraft,
    input: Kraft,
    applied: Kraft,
    reaction: Kraft,
    second_order: Kraft,
    residual: Kraft,
    input_difference: Kraft,
    applied_difference: Kraft,
    max_nodal_input_error: Kraft,
    max_line_input_error: Punkt,
    extra_basis_actions: Kraft,
}

fn plus(a: &mut Kraft, b: Kraft) {
    for i in 0..6 {
        a[i] += b[i];
    }
}
fn delta(x: Kraft, y: Kraft) -> Kraft {
    std::array::from_fn(|j| x[j] - y[j])
}
fn typ(t: &Last) -> &'static str {
    if t.thermisch {
        "Temperaturereignis"
    } else if t.eigengewicht {
        "Eigengewicht"
    } else if t.manuelles_gewicht {
        "Eigengewicht im Aufbau"
    } else if let Some(q) = &t.raum {
        if q.einzelpruefung {
            "Örtliche Qk"
        } else if t.punkt.is_some() {
            "Einzelkraft im Raum"
        } else if q.nutzanteil {
            "Raumnutzung"
        } else {
            "Raumfläche"
        }
    } else if let Some(m) = &t.modell {
        match m.ansatz {
            crate::lastmodelle::Ansatz::Schnee(_) => "Schnee",
            crate::lastmodelle::Ansatz::Wind(_) => "Wind",
            crate::lastmodelle::Ansatz::Schichten { .. } => "Schichten",
            crate::lastmodelle::Ansatz::Nutzung { .. } => "Nutzung",
            _ => "Weitere Last",
        }
    } else if t.punkt.is_some() {
        "Einzelkraft oder Moment"
    } else if t.linie.is_some() {
        "Linienlast auf Schale"
    } else {
        "Verteilung"
    }
}
fn beschreibung(l: &Last) -> String {
    if let Some(q) = &l.raum {
        return format!("{} · {} · {}", q.raum, q.herkunft, q.quelle);
    }
    if let Some(q) = &l.modell {
        return format!("{} · {} · {}", q.ursprung, q.ausgabe, q.fundstelle);
    }
    if l.thermisch {
        return l.brandbeleg.clone();
    }
    l.quelle.clone()
}
fn pruefe_wert(w: f64, skala: f64, limit: f64) -> bool {
    w.is_finite() && skala.is_finite() && w.abs() <= limit + 1e-9 * skala
}
impl Pruefung {
    pub(crate) fn neu(s: &System, m: &Netz, l: &Lauf, run: &str, stop: &AtomicBool) -> R<Self> {
        let mut aus=Self{run:run.into(),reference:"Global XYZ · kN/kNm um (0,0,0) · Zeilenindex ab null. Geschoss des Lastempfängers. Eingaben inklusive reiner Kontrollstellungen nur innerhalb desselben Falls summieren.",..Default::default()};
        let index = m
            .faelle
            .iter()
            .enumerate()
            .map(|(i, f)| (f.as_str(), i))
            .collect::<BTreeMap<_, _>>();
        let count = m.faelle.len();
        if count != l.faelle.len()
            || count != index.len()
            || m.eingabezeilen.len() != s.lasten.len()
            || m.basisanzahl > count
        {
            return Err(
                "Lastvergleich · Zahl der Lastzeilen, Fälle oder Ergebnisse abweichend.".into(),
            );
        }
        let teile = s
            .teile
            .iter()
            .map(|t| (t.id.as_str(), t.geschoss.as_str()))
            .collect::<BTreeMap<_, _>>();
        let mut quellwerte = vec![[0.; 6]; count];
        let mut eingang = vec![[0.; 6]; count];
        let mut skala = vec![[0.; 6]; count];
        for (i, (last, &v)) in s.lasten.iter().zip(&m.eingabezeilen).enumerate() {
            let fall = *index
                .get(last.fall.as_str())
                .ok_or("Basisfall der Lastzeile fehlt.")?;
            if fall >= m.basisanzahl {
                return Err(format!(
                    "{} · Eingabe darf keine Kombination sein.",
                    last.fall
                ));
            }
            let stock = teile.get(last.id.as_str()).copied().unwrap_or("Ereignis");
            plus(&mut quellwerte[fall], v);
            plus(&mut skala[fall], v.map(f64::abs));
            plus(
                aus.per_recipient_storey
                    .entry(stock.into())
                    .or_default()
                    .entry(last.fall.clone())
                    .or_default(),
                v,
            );
            aus.rows.push(Position {
                index: i,
                case: last.fall.clone(),
                recipient: last.id.clone(),
                storey: stock.into(),
                source: beschreibung(last),
                kind: typ(last),
                actions: v,
            });
        }
        for (&i, &a) in &m.sonderlasten {
            plus(&mut quellwerte[i], a);
            plus(&mut skala[i], a.map(f64::abs));
        }
        let mut kombi = vec![];
        for (i, (name, f)) in m.faelle.iter().zip(&l.faelle).enumerate() {
            let aktion = m.design.iter().find(|q| q.case == *name);
            let gewichte = aktion.map(|a| &a.factors).or_else(|| {
                s.kombinationen
                    .iter()
                    .find(|c| c.name == *name)
                    .map(|c| &c.faktoren)
            });
            let mut faktoren = vec![];
            if i >= m.basisanzahl {
                for (id, &w) in gewichte.ok_or_else(|| format!("{name} · Faktoren fehlen."))? {
                    let j = *index
                        .get(id.as_str())
                        .ok_or_else(|| format!("{name} · Fremder Lastfall {id}."))?;
                    if j >= m.basisanzahl || !w.is_finite() {
                        return Err(format!("{name} · Ungültiger Basisfall oder Faktor."));
                    }
                    if w != 0. {
                        faktoren.push((j, w));
                    }
                }
            }
            let mut leading_group = vec![];
            if let Some(lead) = aktion.and_then(|a| a.leading.as_deref()) {
                let gruppe = s
                    .norm
                    .as_ref()
                    .and_then(|n| n.aktionen.get(lead))
                    .map(|a| a.gruppe.trim())
                    .unwrap_or_default();
                for &(j, _) in &faktoren {
                    let id = &m.faelle[j];
                    if id == lead
                        || !gruppe.is_empty()
                            && s.norm
                                .as_ref()
                                .and_then(|n| n.aktionen.get(id))
                                .is_some_and(|a| a.gruppe.trim() == gruppe)
                    {
                        leading_group.push(id.clone());
                    }
                }
            }
            let mut second_order = [0.; 6];
            second_order[3..].copy_from_slice(&f.zusatzmoment);
            let mut residual = f.last;
            plus(&mut residual, f.reaktion);
            plus(&mut residual, second_order);
            aus.cases.push(Vergleich {
                case: name.into(),
                leading_group,
                applied: f.last,
                reaction: f.reaktion,
                second_order,
                residual,
                factors: gewichte.cloned().unwrap_or_default(),
                extra_basis_actions: m.sonderlasten.get(&i).copied().unwrap_or_default(),
                ..Default::default()
            });
            kombi.push(faktoren);
        }
        // Sparsame Zeilenliste je Knoten. Dadurch genügt ein einziger
        // Fallvektor als Arbeitsbereich, auch bei vielen Kombinationen.
        let mut nach_knoten = vec![Vec::<u32>::new(); m.punkte.len()];
        for (r, &(i, _, _, _)) in m.lasten.iter().enumerate() {
            nach_knoten[i].push(r as u32);
        }
        let mut z = vec![[0.; 6]; count];
        let mut betrag = vec![[0.; 6]; count];
        for (j, zeilen) in nach_knoten
            .iter()
            .enumerate()
            .filter(|(_, r)| !r.is_empty())
        {
            if stop.load(Ordering::Relaxed) {
                return Err("Rechnung abgebrochen.".into());
            }
            z.fill([0.; 6]);
            betrag.fill([0.; 6]);
            for &r in zeilen {
                let (_, u, x, k) = m.lasten[r as usize];
                z[k][u] += x;
                betrag[k][u] += x.abs();
            }
            for i in 0..count {
                if i >= m.basisanzahl {
                    let mut soll = [0.; 6];
                    for &(k, w) in &kombi[i] {
                        for r in 0..6 {
                            soll[r] += w * z[k][r];
                            let abs = w.abs() * betrag[k][r];
                            betrag[i][r] += abs;
                        }
                    }
                    for (r, x) in delta(z[i], soll).into_iter().enumerate() {
                        if !pruefe_wert(x, betrag[i][r], 1e-7) {
                            return Err(format!(
                                "{} · K{j} · Lastanteil {} widerspricht Faktoren.",
                                m.faelle[i],
                                r + 1
                            ));
                        }
                        let q = &mut aus.cases[i].max_nodal_input_error[r];
                        *q = q.max(x.abs());
                    }
                }
                addiere(&mut eingang[i], z[i], m.punkte[j], 1.);
                let d = m.punkte[j].map(f64::abs);
                plus(&mut skala[i], betrag[i]);
                for r in 0..3 {
                    skala[i][3 + r] += d[(r + 1) % 3] * betrag[i][(r + 2) % 3]
                        + d[(r + 2) % 3] * betrag[i][(r + 1) % 3];
                }
            }
        }
        for (nr, (a, b, _, _, id)) in m.staebe.iter().enumerate() {
            let Some(v) = m.segmentlast.get(&nr).or_else(|| m.linien.get(id)) else {
                continue;
            };
            if v.len() != count {
                return Err(format!("{id} · Streckenlasten unvollständig."));
            }
            let laenge = crate::fem::norm(crate::system::minus(m.punkte[*a], m.punkte[*b]));
            let ort = crate::system::plus(m.punkte[*a], m.punkte[*b]).map(|x| 0.5 * x);
            for (i, &w) in v.iter().enumerate() {
                if i >= m.basisanzahl {
                    for j in 0..3 {
                        let (mut soll, mut mass) = (0., 0.);
                        for &(k, q) in &kombi[i] {
                            let x = v[k][j] * q;
                            soll += x;
                            mass += x.abs();
                        }
                        let diff = (w[j] - soll).abs();
                        if !pruefe_wert(diff, mass, 1e-7) {
                            return Err(format!(
                                "{} · {id} · Streckenlast widerspricht Basisfällen.",
                                m.faelle[i]
                            ));
                        }
                        let r = &mut aus.cases[i].max_line_input_error[j];
                        *r = r.max(diff);
                    }
                }
                let mut wirkung = [0.; 6];
                addiere(&mut wirkung, [w[0], w[1], w[2], 0., 0., 0.], ort, laenge);
                plus(&mut eingang[i], wirkung);
                plus(&mut skala[i], wirkung.map(f64::abs));
            }
        }
        for (i, q) in aus.cases.iter_mut().enumerate() {
            if i < m.basisanzahl
                && s.ersatzbeben.is_some()
                && crate::erdbeben::ersatz::FAELLE.contains(&q.case.as_str())
            {
                // Separate Kraft- und Torsionskontrolle des Lastgenerators in EC8.
                q.extra_basis_actions = eingang[i];
                quellwerte[i] = eingang[i];
            }
            if i >= m.basisanzahl {
                for &(k, x) in &kombi[i] {
                    let gegen = quellwerte[k].map(|w| x * w);
                    plus(&mut quellwerte[i], gegen);
                    let teil = skala[k].map(|w| x.abs() * w);
                    plus(&mut skala[i], teil);
                }
            }
            q.expected = quellwerte[i];
            q.input = eingang[i];
            q.input_difference = delta(q.input, q.expected);
            q.applied_difference = delta(q.applied, q.input);
            for j in 0..6 {
                if !pruefe_wert(q.input_difference[j], skala[i][j], 1e-5)
                    || !pruefe_wert(q.applied_difference[j], skala[i][j], 1e-5)
                {
                    return Err(format!("{} · Abweichung in {} zwischen Eingabe, FE-Netz und Lösung. Soll {:.8}, Netz {:.8}, aufgebracht {:.8}.",q.case,["Fx","Fy","Fz","Mx","My","Mz"][j],q.expected[j],q.input[j],q.applied[j]));
                }
            }
        }
        Ok(aus)
    }
}

impl Pruefung {
    pub(crate) fn deckt(&self, run: &str, m: &Netz) -> bool {
        self.run == run && self.cases.iter().map(|q| &q.case).eq(m.faelle.iter())
    }
    pub(crate) fn anzeigen(
        &self,
        ui: &mut eframe::egui::Ui,
        m: &Netz,
        i: usize,
        wahl: &mut Option<String>,
    ) {
        let Some(v) = self
            .cases
            .get(i)
            .filter(|q| m.faelle.get(i) == Some(&q.case))
        else {
            return;
        };
        let zeile = |name: &str, [a, b, c, x, y, z]: Kraft| {
            format!("{name} · F [{a:.4}, {b:.4}, {c:.4}] kN · M [{x:.4}, {y:.4}, {z:.4}] kNm")
        };
        ui.collapsing("Lastquellen und Kräftegleichgewicht", |ui| {
            ui.strong(&v.case);
            ui.small(self.reference);
            for (name, k) in [
                ("Aus Ansätzen", v.expected),
                ("Im Netz", v.input),
                ("Aufgebracht", v.applied),
                ("Reaktion", v.reaction),
                ("II. Ordnung", v.second_order),
                ("Rest", v.residual),
            ] {
                if name != "II. Ordnung" || k != [0.; 6] {
                    ui.label(zeile(name, k));
                }
            }
            if !v.leading_group.is_empty() {
                ui.label(format!(
                    "Führende Stellung · {}",
                    v.leading_group.join(", ")
                ));
            }
            ui.small(format!(
                "Maximaler Fehler der Knotenbeiträge {:.3e} · der Stablasten {:.3e}",
                v.max_nodal_input_error.into_iter().fold(0., f64::max),
                v.max_line_input_error.into_iter().fold(0., f64::max)
            ));
            let basis = if v.factors.is_empty() {
                BTreeMap::from([(v.case.clone(), 1.)])
            } else {
                v.factors.clone()
            };
            for (id, x) in basis {
                if x == 0. {
                    continue;
                }
                let name = format!("{x:.4} × {id}");
                ui.collapsing(name, |ui| {
                    if let Some(q) = self
                        .cases
                        .iter()
                        .find(|q| q.case == id && q.extra_basis_actions != [0.; 6])
                    {
                        ui.label(zeile("Lastgenerator", q.extra_basis_actions.map(|w| w * x)));
                    }
                    for (stock, d) in &self.per_recipient_storey {
                        if let Some(f) = d.get(&id) {
                            ui.collapsing(zeile(stock, f.map(|q| q * x)), |ui| {
                                for q in self
                                    .rows
                                    .iter()
                                    .filter(|q| q.storey == *stock && q.case == id)
                                {
                                    if ui
                                        .link(zeile(
                                            &format!(
                                                "Z{} · {} · {}",
                                                q.index + 1,
                                                q.recipient,
                                                q.kind
                                            ),
                                            q.actions.map(|w| w * x),
                                        ))
                                        .clicked()
                                        && !q.recipient.is_empty()
                                    {
                                        *wahl = Some(q.recipient.clone());
                                    }
                                    if !q.source.is_empty() {
                                        ui.small(&q.source);
                                    }
                                }
                            });
                        }
                    }
                });
            }
        });
    }
}
