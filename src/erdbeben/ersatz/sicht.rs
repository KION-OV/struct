use super::super::sicht::{eingaben, feld, wahl, zahl};
use super::*;
use eframe::egui::Ui;

#[derive(Default)]
pub(crate) struct Sicht {
    weg: bool,
    rueck: Option<(String, Box<Ansatz>)>,
    meldung: String,
}
fn decken(s: &System, basis: f64) -> Vec<Ebene> {
    let mut vorhanden = vec![];
    for t in s
        .teile
        .iter()
        .filter(|t| t.rolle == crate::bilanz::Rolle::Tragend && t.flaeche && t.versatz.is_some())
    {
        let Ok(pl) = crate::lastmanager::feld::Platte::neu(t) else {
            continue;
        };
        if pl.neigung() < 1. - 1e-10 {
            continue;
        }
        let punkte = pl
            .grundriss()
            .into_iter()
            .map(|q| pl.heben(q))
            .collect::<Vec<_>>();
        let z = punkte[0][2];
        if z <= basis + 1e-6 || punkte.iter().any(|q| (q[2] - z).abs() > 1e-6) {
            continue;
        }
        vorhanden.push((z, t.geschoss.clone(), punkte));
    }
    vorhanden.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut ebenen = vec![];
    while !vorhanden.is_empty() {
        let z = vorhanden[0].0;
        let zahl = vorhanden.iter().take_while(|q| q.0 - z < 1e-6).count();
        let mut min = [f64::INFINITY; 2];
        let mut max = [f64::NEG_INFINITY; 2];
        let name = format!("{} · z {:.4}", vorhanden[0].1, z);
        for (_, _, punkte) in vorhanden.drain(..zahl) {
            for q in punkte {
                for d in 0..2 {
                    min[d] = min[d].min(q[d]);
                    max[d] = max[d].max(q[d]);
                }
            }
        }
        ebenen.push(Ebene {
            name,
            z,
            lx: max[0] - min[0],
            ly: max[1] - min[1],
        });
    }
    ebenen
}
impl Sicht {
    pub(crate) fn zeigen(
        &mut self,
        ui: &mut Ui,
        s: &mut System,
        p: &Plan,
        vorlage: Option<&Eingabe>,
    ) {
        ui.strong("Erdbeben als Last · horizontales Ersatzkraftverfahren");
        ui.label("Erzeugt vier Basislasten und 32 gerichtete Kombinationen für das gesamte Tragwerk. Für vertikale Anregung, unregelmäßige Gebäude oder maßgebende höhere Eigenformen unter Nachweise das räumliche Spektrum bearbeiten.");
        if s.ersatzbeben.is_none() {
            if ui.button("Erdbebenlast anlegen").clicked() {
                let mut a = Ansatz::default();
                if let Some(n) = &s.norm {
                    a.eingabe.land = n.country.clone();
                    a.eingabe.region = n.region.clone();
                }
                s.ersatzbeben = Some(Box::new(a));
                self.weg = false;
                self.meldung.clear();
            }
            if let Some(b) = vorlage {
                if ui
                    .button("Grundlagen aus Spektraleingabe kopieren")
                    .clicked()
                {
                    let mut e = b.clone();
                    e.stand.clear();
                    s.ersatzbeben = Some(Box::new(Ansatz {
                        eingabe: e,
                        ..Default::default()
                    }));
                    self.meldung =
                        "Unabhängige Kopie. T₁ und Verfahrenswahl sind noch offen.".into();
                    self.weg = false;
                }
            }
            if self.rueck.as_ref().is_some_and(|(k, _)| *k == s.stand(p))
                && ui.button("Letzten Ansatz wiederherstellen").clicked()
            {
                s.ersatzbeben = self.rueck.take().map(|q| q.1);
                self.weg = false;
            }
            return;
        }
        let mut a = s.ersatzbeben.take().unwrap();
        if ui.small_button("Erdbebenlast entfernen …").clicked() {
            self.weg = true;
        }
        if self.weg {
            ui.label("Die Ersatzkräfte und alle darauf beruhenden Kombinationen entfallen. Die getrennte Spektraleingabe bleibt erhalten.");
            if ui.button("Ersatzkraftansatz entfernen").clicked() {
                self.rueck = Some((s.stand(p), a));
                self.weg = false;
                s.bestaetigt.clear();
                return;
            }
            if ui.small_button("Abbrechen").clicked() {
                self.weg = false;
            }
        }
        if let Some(n) = &s.norm {
            ui.label(format!("{} · {} · {}", n.country, n.region, n.basis));
        } else {
            ui.colored_label(
                crate::design::WARNUNG,
                "Zuerst G/Q-Einwirkungen und EN 1990 unter Kombinationen einrichten.",
            );
        }
        let b = &mut a.eingabe;
        eingaben(ui, s, b, false);
        if b.erforderlich == Some(true) {
            if b.ebenen.is_empty() {
                let neu = decken(s, b.basis);
                if !neu.is_empty() {
                    ui.collapsing("Deckenlagen aus den Mittelflächen vorbereiten",|ui|{
                        ui.label("Nur horizontale Tragflächen über der gewählten Basis. Maße, Zwischenebenen und Verteilung der Massen prüfen.");
                        for q in &neu{ui.label(format!("{} · {:.3} × {:.3} m",q.name,q.lx,q.ly));}
                        if ui.button("Lagen zur Bearbeitung übernehmen").clicked(){b.ebenen=neu;}
                    });
                }
            }
            ui.separator();
            ui.strong("Anwendbarkeit und Grundperioden");
            wahl(
                ui,
                "Regelmäßigkeit im Aufriss nachgewiesen",
                &mut a.regelmaessig,
            );
            wahl(
                ui,
                "Grundschwingung in beiden Richtungen maßgebend, lineare Höhenverteilung zulässig",
                &mut a.grundform,
            );
            wahl(
                ui,
                "Geschossweise Umlagerung auf die Decken und steife Scheiben belegt",
                &mut a.scheiben,
            );
            wahl(
                ui,
                "100/30-Regel, λ und Zusatzmomente für dieses Projekt anwendbar",
                &mut a.richtungen,
            );
            feld(
                ui,
                "Anwendungsbeleg mit nationaler Grundlage und Abschnitt",
                &mut a.nachweis,
            );
            if let Some(q) = &a.eigen {
                ui.strong(format!("T₁ X/Y {:.4} / {:.4} s", q.t1[0], q.t1[1]));
                ui.small(format!(
                    "Formen {:?} · Massenanteile {:.2} / {:.2} % · Restfehler {:.2e} / {:.2e}",
                    q.form,
                    100. * q.anteil[0],
                    100. * q.anteil[1],
                    q.rest[0],
                    q.rest[1]
                ));
                if ui.button("Perioden lösen und manuell belegen").clicked() {
                    a.eigen = None;
                    a.periode.clear();
                    a.pruefung.clear();
                }
            } else {
                zahl(ui, "Grundperiode T₁ X [s]", &mut a.t1[0]);
                zahl(ui, "Grundperiode T₁ Y [s]", &mut a.t1[1]);
            }
            if !a.eingabe.spektrum.tabelle.is_empty() {
                zahl(ui, "Eckperiode TC [s] für Projektkurve", &mut a.tc_tabelle);
            }
            feld(
                ui,
                "Ermittlung, Modellstand und Fundstelle der Grundperioden",
                &mut a.periode,
            );
            ui.label(format!(
                "T₁ höchstens {:.4} s · λ X/Y {:.2} / {:.2}",
                (4. * a.tc()).min(2.),
                a.lambda(0),
                a.lambda(1)
            ));
        }
        let key = a.zustand(s, p);
        let mut speichern = false;
        match s
            .norm
            .as_ref()
            .ok_or_else(|| "Kombinationsgrundlage fehlt.".to_string())
            .and_then(|n| {
                a.ursprung(s, p)?;
                a.faelle(s, n)
            }) {
            Err(e) => {
                ui.colored_label(crate::design::WARNUNG, e);
            }
            Ok(v) => {
                ui.collapsing("Vorschau der gleichzeitigen Faktoren", |ui| {
                    for f in &v {
                        ui.label(f.text());
                    }
                });
                if a.pruefung != key {
                    ui.small("Massen und Verteilung werden im Gesamtnetz kontrolliert. Anlage dieser Lasten ersetzt keine fachliche Bestätigung des Gesamtmodells.");
                    speichern = ui
                        .button("Lastansatz für diesen Modellstand übernehmen")
                        .clicked();
                } else {
                    ui.label("Lastansatz gebunden. Unter Netz und Lauf das gesamte Gebäude prüfen und berechnen.");
                }
            }
        }
        if speichern {
            match p.aktuell() {
                Ok(()) => {
                    a.pruefung = key;
                    self.meldung.clear();
                    s.bestaetigt.clear();
                }
                Err(e) => self.meldung = e,
            }
        }
        if !self.meldung.is_empty() {
            ui.small(&self.meldung);
        }
        s.ersatzbeben = Some(a);
    }
}
