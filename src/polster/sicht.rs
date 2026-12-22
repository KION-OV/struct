use super::*;
use crate::{arbeit::punkt, design::WARNUNG};
use eframe::egui::{self, Ui};

fn zahl(ui: &mut Ui, name: &str, v: &mut f64, speed: f64, einheit: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.label(name);
        ui.add(
            egui::DragValue::new(v)
                .speed(speed)
                .max_decimals(7)
                .suffix(einheit),
        );
    });
}
fn lot(t: &crate::system::Körper) -> bool {
    let p = t.eckpunkte();
    p.len() >= 3 && p.iter().all(|q| (q[2] - p[0][2]).abs() <= EPS)
}
fn benennen(s: &System) -> String {
    for i in 1..=129 {
        let name = format!("Auflagerfläche {i}");
        if !s.auflagerflaechen.iter().any(|f| f.name == name) {
            return name;
        }
    }
    String::new()
}

/// Übernimmt genau die ausgewählte Lage als Bezug für eine neu anzugebende
/// Fläche. Haltungen in anderen Freiheitsgraden bleiben erhalten.
fn von_punkt(s: &mut System, i: usize) -> R<()> {
    let name = benennen(s);
    let p = s.lager.get_mut(i).ok_or("Das Punktlager fehlt.")?;
    if !p.fix[2] && p.feder[2] <= 0. {
        return Err("Keine Vertikallagerung vorhanden.".into());
    }
    s.auflagerflaechen.push(Auflager {
        name,
        mitte: p.ort,
        ..Default::default()
    });
    p.fix[2] = false;
    p.feder[2] = 0.;
    if let Some(c) = &mut p.kontakt {
        c[2] = 0;
        if *c == [0; 3] {
            p.kontakt = None;
        }
    }
    if !p.fix.iter().any(|x| *x) && p.feder.iter().all(|x| *x == 0.) {
        s.lager.remove(i);
    }
    Ok(())
}

pub(crate) fn editor(ui: &mut Ui, s: &System, p: &mut Auflager) {
    let teile = s
        .teile
        .iter()
        .filter(|t| t.flaeche && t.rolle == Rolle::Tragend && t.bogen.is_none() && lot(t))
        .collect::<Vec<_>>();
    ui.label("Name");
    ui.text_edit_singleline(&mut p.name);
    ui.label("Empfangende Platte");
    egui::ComboBox::from_id_salt("empfaenger")
        .selected_text(if p.id.is_empty() {
            "Platte wählen"
        } else {
            &p.id
        })
        .width((ui.available_width() - 5.).clamp(60., 460.))
        .show_ui(ui, |ui| {
            for t in &teile {
                ui.selectable_value(
                    &mut p.id,
                    t.id.clone(),
                    format!("{} · {}", t.geschoss, t.id),
                );
            }
        });
    punkt(ui, "Mitte XYZ · m", &mut p.mitte);
    zahl(ui, "Länge", &mut p.laenge_m, 0.005, " m");
    zahl(ui, "Breite", &mut p.breite_m, 0.005, " m");
    zahl(
        ui,
        "Längsachse von +X nach +Y",
        &mut p.winkel_grad,
        0.5,
        "°",
    );
    if let Some(t) = teile.iter().find(|t| t.id == p.id) {
        let punkte = t.eckpunkte();
        let z = punkte[0][2];
        if ui
            .small_button(format!("Z aus Tragfläche übernehmen · {z:.5} m"))
            .clicked()
        {
            p.mitte[2] = z;
        }
        ui.collapsing("Auflagerecke an Konturpunkt ausrichten",|ui|{
                        ui.small("Wähle die Ecke des Rechtecks und einen Konturpunkt. Die Mitte wird um die halben Seitenlängen entlang der gedrehten Achsen verschoben.");
                        if let Some(e)=p.ecken(){
                            for (j,a) in e.into_iter().enumerate(){
                                ui.horizontal_wrapped(|ui|{
                                    ui.label(format!("Ecke {} auf Punkt",j+1));
                                    for (ix,b) in punkte.iter().enumerate(){
                                        if ui.small_button(format!("{}",ix+1)).on_hover_text(format!("{b:.4?}")).clicked(){p.mitte=plus(p.mitte,minus(*b,a));}
                                    }
                                });
                            }
                        }else{ui.small("Zuerst Länge und Breite festlegen.");}
                    });
    }
    if let Some(e) = p.ecken() {
        ui.small(format!(
            "Fläche {:.6} m² · Gesamtsteifigkeit bei Parallelverschiebung {:.3} kN/m",
            p.laenge_m * p.breite_m,
            p.ks_mn_m3 * 1000. * p.laenge_m * p.breite_m
        ));
        for (j, a) in e.iter().enumerate() {
            ui.small(format!("Ecke {} · {a:.4?} m", j + 1));
        }
    }
    zahl(ui, "Flächenmodul", &mut p.ks_mn_m3, 0.2, " MN/m³");
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut p.wirkung, Some(Wirkung::NurDruck), "Nur Druck");
        ui.selectable_value(&mut p.wirkung, Some(Wirkung::ZugUndDruck), "Zug und Druck");
    });
    ui.small(match p.wirkung{
                    Some(Wirkung::NurDruck)=>"Die unbelastete Fläche liegt in der Plattenebene. Lastschritte aktivieren. Keine Zugwirkung, keine Reibung.",
                    Some(Wirkung::ZugUndDruck)=>"Lineare Feder. Eine negative Pressung setzt eine belegte Zugrückhaltung voraus.",
                    None=>"Wähle die Kontaktart."
                });
    ui.label("Lagerdetail, Geometrie, Modul und Kontakt belegen");
    ui.text_edit_multiline(&mut p.beleg);
    if let Err(e) = p.pruefen(s) {
        ui.colored_label(WARNUNG, e);
    }
}
pub(crate) fn eingabe(ui: &mut Ui, s: &mut System) {
    egui::CollapsingHeader::new(format!("Auflagerflächen · {}",s.auflagerflaechen.len())).id_salt("flaechenlager").show(ui,|ui|{
        ui.small("Rechteck auf einer waagrechten Platte. Die elastische Reaktion wirkt in Z. Modul, Zugübertragung und wirksame Fläche am Projekt belegen. Auflager, Stütze und Boden sind getrennt nachzuweisen.");
        if s.auflagerflaechen.len()<128{
            if ui.button("+ Auflagerfläche").clicked(){
                s.auflagerflaechen.push(Auflager{name:benennen(s),..Default::default()});
            }
            ui.collapsing("Vertikales Punktlager ausdrücklich ersetzen",|ui|{
                ui.small("Ersetzt ausschließlich die Z-Lagerung. Die Position wird als vorläufige Mitte eingesetzt. Bei Randlagern die Fläche in die Platte rücken. Die alte Feder und Kontaktart gelten nicht für das neue Flächenmodell.");
                let mut umwandeln=None;
                for (i,p) in s.lager.iter().enumerate(){
                    if (p.fix[2] || p.feder[2]>0.) && ui.button(format!("Z an Punkt {} ersetzen · {:.3?} m",i+1,p.ort)).clicked(){umwandeln=Some(i);}
                }
                if let Some(i)=umwandeln{
                    if let Err(e)=von_punkt(s,i){ui.colored_label(WARNUNG,e);}
                }
            });
        }
        let mut kopie=None;
        let mut loeschen=None;
        for i in 0..s.auflagerflaechen.len(){
            let mut p=s.auflagerflaechen[i].clone();
            egui::CollapsingHeader::new(format!("{} · {} · {}",p.name,p.id,p.text())).id_salt(("polster",i)).default_open(p.beleg.is_empty()).show(ui,|ui|{
                editor(ui,s,&mut p);
                ui.horizontal_wrapped(|ui|{
                    if ui.add_enabled(s.auflagerflaechen.len()<128,egui::Button::new("Duplizieren")).clicked(){kopie=Some(i);}
                    if ui.button("Auflagerfläche entfernen").clicked(){loeschen=Some(i);}
                });
            });
            s.auflagerflaechen[i]=p;
        }
        if let Some(i)=kopie{
            let mut q=s.auflagerflaechen[i].clone();q.beleg.clear();q.name=benennen(s);
            s.auflagerflaechen.push(q);
        }
        if let Some(i)=loeschen{s.auflagerflaechen.remove(i);}
    });
}
pub(crate) fn zeigen(ui: &mut Ui, v: &[Daten], k: usize) {
    if v.is_empty() {
        return;
    }
    ui.strong("Auflagerflächen · Druck positiv");
    for d in v {
        let Some(w) = d.cases.get(k) else { continue };
        ui.push_id(&d.pad.name, |ui| {
            ui.label(format!(
                "{} · {} · Rz {:+.4} kN",
                d.pad.name, w.case, w.at_centre[2]
            ));
            ui.label(format!(
                "Pressung {:+.4} bis {:+.4} kPa",
                w.min_pressure_kpa, w.max_pressure_kpa
            ));
            if w.min_pressure_kpa < -1e-6 {
                ui.colored_label(
                    WARNUNG,
                    "Zuganteil. Rückhaltung prüfen oder mit Abheben rechnen.",
                );
            }
            if w.separation_m2 > 1e-10 {
                ui.colored_label(
                    WARNUNG,
                    format!(
                        "Abgehoben {:.6} m² · max. {:.5} mm",
                        w.separation_m2, w.peak_lift_mm
                    ),
                );
            }
            ui.collapsing("Flächenanteile und Druckmittelpunkt", |ui| {
                ui.label(format!(
                    "{} · {:.6} m² · {} Einflussknoten",
                    d.pad.id, d.area_m2, d.influence_nodes
                ));
                ui.label(format!(
                    "Größter Anteil eines Dreiecks {:.1} % · lokale Netzauflösung prüfen",
                    100. * d.max_face_ratio
                ));
                ui.label(format!(
                    "Druck {:.4} kN auf {:.6} m² · Zug {:.4} kN auf {:.6} m²",
                    w.compression_kn, w.compression_m2, w.tension_kn, w.tension_m2
                ));
                ui.label(format!(
                    "Mx, My um die Auflagermitte {:+.4?} kNm",
                    &w.at_centre[3..5]
                ));
                if let Some(p) = w.centroid_m {
                    ui.label(format!("Angriff der Resultierenden {p:.5?} m"));
                } else {
                    ui.label("Keine eindeutige Wirkungslinie.");
                }
                ui.label(format!(
                    "Min. bei {:.5?} m · max. bei {:.5?} m",
                    w.min_at_m, w.max_at_m
                ));
                ui.small(format!(
                    "Größter Knotenrest {:.3e} kN · {}",
                    w.max_node_residual_kn, d.pad.beleg
                ));
            });
        });
    }
}
