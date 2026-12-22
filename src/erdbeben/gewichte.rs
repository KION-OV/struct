//! Fachliche Zuordnung von G/Q im Lastmanager zum Massenmodell. Schwere
//! und seismisch wirksame Masse haben verschiedene Kombinationsbeiwerte.
use super::*;
use crate::{
    lastmodelle::Ansatz as Klima,
    norm::{Ansatz, Muster},
};
use eframe::egui;

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Anteil {
    ebene: String,
    z: f64,
    phi: Option<f64>,
    beleg: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Zeile {
    level: String,
    elevation_m: f64,
    weight_kn: f64,
    static_gravity_kn: f64,
    phi: f64,
    psi_e: f64,
    pub mass_t: f64,
    fixed: bool,
    reason: String,
}

fn gesperrt(s: &System, id: &str) -> Option<&'static str> {
    for v in s.lasten.iter().filter(|l| l.fall == id) {
        if v.thermisch {
            return Some("Temperaturereignis");
        };
        if v.raum.as_ref().is_some_and(|q| q.einzelpruefung) {
            return Some("örtliche Qk-Prüfstellung");
        }
        if let Some(q) = v.modell.as_ref() {
            match &q.ansatz {
                Klima::Wind(_) => return Some("Winddruck oder Sog"),
                Klima::Nutzung { ort: Some(_), .. } => return Some("örtlicher Einzellastnachweis"),
                _ => {}
            }
        }
    }
    None
}

pub(super) fn auszug(ui: &mut egui::Ui, quellen: &[Value]) {
    ui.collapsing("Schwere und Masse je Basisfall und Ebene", |ui| {
        ui.small("Statische Schwere in kN mit ψ₂. Dynamischer Massenanteil in t mit ψE = φ × ψ₂.");
        for q in quellen {
            let id = q["case"].as_str().unwrap_or_default();
            if q["excluded"] == true {
                ui.label(format!(
                    "{id} · ausgenommen · {}",
                    q["reason"].as_str().unwrap_or_default()
                ));
                continue;
            }
            if let Some(v) = q["levels"].as_array() {
                ui.strong(id);
                for a in v {
                    let wert = |k: &str| {
                        a[k].as_f64()
                            .map(|n| format!("{n:.4}"))
                            .unwrap_or_else(|| "offen".into())
                    };
                    ui.label(format!(
                        "{} · {} kN → {} kN statisch · φ {} · ψE {} · {} t",
                        a["level"].as_str().unwrap_or_default(),
                        wert("weightKn"),
                        wert("staticGravityKn"),
                        wert("phi"),
                        wert("psiE"),
                        wert("massT")
                    ));
                    ui.small(a["reason"].as_str().unwrap_or_default());
                }
            }
        }
    });
}

impl Eingabe {
    pub(super) fn massenwahl(&self, s: &System, n: &Ansatz) -> R<()> {
        if self.massen.keys().ne(n.aktionen.keys()) {
            return Err(
                "Seismische Massenquellen mit Basisfällen und Laststellungen abgleichen.".into(),
            );
        }
        for (id, a) in &n.aktionen {
            let q = &self.massen[id];
            if q.aktiv == Some(true) {
                if let Some(m) = gesperrt(s, id) {
                    return Err(format!("{id} · {m} ist keine Gebäudemasse. Lastfall ausschließen oder eigenständige Massengrundlage klären."));
                }
                if a.art != Art::G && a.art != Art::Q {
                    return Err(format!(
                        "{id} · Keine ständige oder veränderliche Gewichtslast."
                    ));
                }
                if !a.gruppe.is_empty()
                    && a.muster == Muster::Zusammen
                    && n.aktionen
                        .iter()
                        .any(|(b, v)| v.gruppe == a.gruppe && self.massen[b].aktiv != Some(true))
                {
                    return Err(format!("{id} · Die zusammen wirkende Gruppe {} nur vollständig für die Massen wählen.",a.gruppe));
                }
            }
        }
        for (id, v) in &self.phi_je_ebene {
            if n.aktionen.get(id).is_none_or(|a| a.art != Art::Q)
                || self.massen.get(id).is_none_or(|q| q.aktiv != Some(true))
            {
                return Err(format!("{id} · Geschossabhängige φ nur für aktive Q-Fälle. Veraltete Zuordnung entfernen."));
            }
            if v.len() != self.ebenen.len()
                || v.is_empty()
                || v.iter()
                    .zip(&self.ebenen)
                    .any(|(a, b)| a.ebene != b.name || (a.z - b.z).abs() > 1e-8 || !a.z.is_finite())
            {
                return Err(format!(
                    "{id} · Ebenen geändert. Geschossabhängige Massenbelegung aktualisieren."
                ));
            }
            for z in v {
                if z.beleg.trim().len() < 8 || z.phi.is_none_or(|x| !(0.0..=1.).contains(&x)) {
                    return Err(format!("{id} · {} · φ zwischen 0 und 1 und Abschnitt im Gutachten oder Regelwerk erforderlich.",z.ebene));
                }
            }
        }
        Ok(())
    }

    pub(super) fn beitragen(
        &self,
        m: &Netz,
        gewicht: &mut [f64],
        anteil: &[f64],
        name: &str,
        phi: f64,
        psi: f64,
    ) -> R<Vec<Zeile>> {
        let ebenen = self.phi_je_ebene.get(name);
        let mut v = vec![];
        for j in 0..=self.ebenen.len() {
            let e = j.checked_sub(1).map(|k| &self.ebenen[k]);
            let quelle = ebenen.and_then(|a| j.checked_sub(1).and_then(|k| a.get(k)));
            let wert = quelle.and_then(|a| a.phi).unwrap_or(phi);
            v.push(Zeile {
                level: e.map_or_else(|| "Basis".into(), |x| x.name.clone()),
                elevation_m: e.map_or(self.basis, |x| x.z),
                weight_kn: 0.,
                static_gravity_kn: 0.,
                phi: wert,
                psi_e: psi * wert,
                mass_t: 0.,
                fixed: j == 0,
                reason: quelle.map_or_else(|| self.massen[name].grund.clone(), |x| x.beleg.clone()),
            });
        }
        for (i, (w, &f)) in gewicht.iter_mut().zip(anteil).enumerate() {
            if f == 0. {
                continue;
            }
            let z = m.punkte[i][2];
            let j = if z <= self.basis + 1e-6 {
                0
            } else {
                1 + self
                    .ebenen
                    .iter()
                    .position(|g| z <= g.z + 1e-6)
                    .ok_or_else(|| format!("{name} · K{i} oberhalb des obersten Massenniveaus."))?
            };
            let r = &mut v[j];
            if ebenen.is_some() && j != 0 && (z - r.elevation_m).abs() > 1e-6 {
                return Err(format!("{name} · K{i} auf z = {z:.5} m zwischen den Geschossen. Bei verschiedenen φ die Gewichtslast getrennt den tatsächlichen Massenebenen zuordnen."));
            }
            let beitrag = f * psi * r.phi;
            *w += beitrag;
            r.weight_kn += f;
            r.static_gravity_kn += f * psi;
            r.mass_t += beitrag / G;
        }
        v.retain(|a| a.weight_kn != 0.);
        Ok(v)
    }
    pub(super) fn vorschlaege(&mut self, ui: &mut egui::Ui, s: &System, n: &Ansatz) {
        let mut v = vec![];
        for (id, a) in &n.aktionen {
            if self
                .massen
                .get(id)
                .is_some_and(|q| q.aktiv.is_some() || !q.grund.is_empty() || q.phi.is_some())
            {
                continue;
            }
            if let Some(z) = gesperrt(s, id)
                .or_else(|| (a.art == Art::Ad).then_some("außergewöhnliche Einwirkung"))
            {
                v.push((
                    id.clone(),
                    Quelle {
                        aktiv: Some(false),
                        grund: format!("{z} · keine Masse des Gebäudes"),
                        ..Default::default()
                    },
                ));
            } else if a.art == Art::G
                && s.lasten.iter().any(|l| l.fall == *id)
                && s.lasten.iter().filter(|l| l.fall == *id).all(|l| {
                    l.eigengewicht
                        || !l.lokal
                            && l.moment.is_none()
                            && l.v[0] == 0.
                            && l.v[1] == 0.
                            && l.v[2] < 0.
                })
            {
                v.push((
                    id.clone(),
                    Quelle {
                        aktiv: Some(true),
                        grund: format!("Ständige Gewichtslast aus {id} · {}", a.quelle),
                        ..Default::default()
                    },
                ));
            }
        }
        if !v.is_empty() {
            ui.collapsing(format!("{} Vorschläge aus dem Lastmanager",v.len()),|ui|{
                for (id,x) in &v{ui.label(format!("{id} · {}",x.grund));}
                ui.small("Nur noch unbearbeitete Quellen werden ergänzt. Für veränderliche Gewichtslasten bleiben Stellungen, ψ₂ und φ zu prüfen.");
                if ui.button("Diese Vorschläge als Eingabe übernehmen").clicked(){
                    for k in n.aktionen.keys(){self.massen.entry(k.clone()).or_default();}
                    self.massen.extend(v);
                    self.stand.clear();
                }
            });
        }
    }
    pub(super) fn gewichtsebenen(&mut self, ui: &mut egui::Ui, n: &Ansatz) {
        ui.collapsing("Geschossabhängige Massenanteile",|ui|{
            ui.small("Für eine Q-Einwirkung auf mehreren Decken lassen sich Korrelation und Nutzung je Geschoss festlegen. φ des Basisfalls gilt dann nur noch für Anteile an der festen Basis. Für die statische Schwere bleibt ψ₂ maßgebend.");
            let mut ids=self.phi_je_ebene.keys().cloned().collect::<std::collections::BTreeSet<_>>();
            ids.extend(n.aktionen.iter().filter(|(k,a)|a.art==Art::Q&&self.massen.get(*k).is_some_and(|q|q.aktiv==Some(true))).map(|(k,_)|k.clone()));
            for id in ids{
                ui.push_id(&id,|ui|{
                    let mut aktiv=self.phi_je_ebene.contains_key(&id);
                    if ui.checkbox(&mut aktiv,format!("{id} · φ je Ebene")).changed()&&!aktiv{self.phi_je_ebene.remove(&id);}
                    if !aktiv{return}
                    let anteile=self.phi_je_ebene.entry(id.clone()).or_default();
                    if anteile.is_empty()||ui.button("Ebenen abgleichen").clicked(){
                        *anteile=self.ebenen.iter().map(|e|{
                            anteile.iter().find(|q|q.ebene==e.name&&(q.z-e.z).abs()<1e-8).cloned().unwrap_or_else(||Anteil{ebene:e.name.clone(),z:e.z,..Default::default()})
                        }).collect();
                    }
                    if anteile.is_empty(){ui.small("Zuerst die Massenebenen anlegen.");}
                    for (i,a) in anteile.iter_mut().enumerate(){
                        ui.push_id(i,|ui|{
                            ui.horizontal_wrapped(|ui|{
                                ui.label(format!("{} · z {:.3} m",a.ebene,a.z));
                                if let Some(x)=&mut a.phi{ui.add(egui::DragValue::new(x).prefix("φ ").speed(0.01));}
                                else if ui.button("φ eingeben").clicked(){a.phi=Some(-1.);}
                            });
                            ui.add(egui::TextEdit::singleline(&mut a.beleg).hint_text("Belegung, Korrelation und Fundstelle"));
                        });
                    }
                });
            }
        });
    }
}

#[cfg(test)]
#[test]
fn statische_schwere_und_anregung_je_geschoss() {
    let mut m = Netz::default();
    for z in [0., 3., 6.] {
        m.knoten([0., 0., z]);
    }
    let mut v = Eingabe::default();
    v.ebenen = vec![
        Ebene {
            name: "EG".into(),
            z: 3.,
            lx: 5.,
            ly: 4.,
        },
        Ebene {
            name: "OG".into(),
            z: 6.,
            lx: 5.,
            ly: 4.,
        },
    ];
    v.massen.insert(
        "Q".into(),
        Quelle {
            aktiv: Some(true),
            phi: Some(1.),
            grund: "Rechenprobe".into(),
        },
    );
    v.phi_je_ebene.insert(
        "Q".into(),
        v.ebenen
            .iter()
            .zip([0.5, 0.8])
            .map(|(e, phi)| Anteil {
                ebene: e.name.clone(),
                z: e.z,
                phi: Some(phi),
                beleg: "Rechenprobe".into(),
            })
            .collect(),
    );
    let mut gewichte = [0.; 3];
    let a = v
        .beitragen(&m, &mut gewichte, &[10., 100., 200.], "Q", 1., 0.3)
        .unwrap();
    assert_eq!(gewichte, [3., 15., 48.]);
    assert!((a.iter().map(|q| q.static_gravity_kn).sum::<f64>() - 93.).abs() < 1e-12);
    assert!((a.iter().map(|q| q.mass_t).sum::<f64>() - 66. / G).abs() < 1e-12);
    m.punkte[1][2] = 2.;
    assert!(v
        .beitragen(&m, &mut gewichte, &[10., 100., 200.], "Q", 1., 0.3)
        .is_err());
}
