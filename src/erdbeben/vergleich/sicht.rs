use super::*;
use crate::design::WARNUNG;
use eframe::egui::{ComboBox, DragValue, TextEdit, Ui};

fn text(ui: &mut Ui, name: &str, v: &mut String) {
    ui.label(name);
    ui.add(TextEdit::singleline(v).desired_width(ui.available_width()));
}
fn ort(ui: &mut Ui, p: &mut Punkt, ecken: &[Punkt]) {
    ui.horizontal_wrapped(|ui| {
        for (i, x) in p.iter_mut().enumerate() {
            ui.add(
                DragValue::new(x)
                    .prefix(["X ", "Y ", "Z "][i])
                    .suffix(" m")
                    .speed(0.005)
                    .max_decimals(8),
            );
        }
        if !ecken.is_empty() {
            ComboBox::from_id_salt("massenpunkte")
                .selected_text("An Auswahl")
                .show_ui(ui, |ui| {
                    for &e in ecken {
                        ui.selectable_value(p, e, format!("{e:.5?} m"));
                    }
                });
        }
    });
}
fn messung(ui: &mut Ui, q: &mut Messung, bezug: &[String], ecken: &[Punkt]) {
    text(ui, "Kanal oder Auswertung", &mut q.kanal);
    text(ui, "Versuch, Fundstelle und Zuordnung", &mut q.beleg);
    ui.checkbox(&mut q.aus_rechnung, "Vergleich mit externer Rechnung");
    ui.horizontal_wrapped(|ui| {
        ui.label("Bezug");
        ui.add(
            DragValue::new(&mut q.hz)
                .suffix(" Hz")
                .speed(0.01)
                .max_decimals(7),
        );
        ui.label("Form");
        ui.add(DragValue::new(&mut q.rang).range(1..=64));
        for (j, a) in [
            (None, "global"),
            (Some(0), "X"),
            (Some(1), "Y"),
            (Some(2), "Z"),
        ] {
            ui.selectable_value(&mut q.richtung, j, a);
        }
    });
    let mut anteil = q.referenz_prozent_xy.is_some();
    if ui
        .checkbox(&mut anteil, "Effektive Massenanteile vergleichen")
        .changed()
    {
        q.referenz_prozent_xy = anteil.then_some([0.; 2]);
    }
    if let Some(pair) = &mut q.referenz_prozent_xy {
        ui.horizontal_wrapped(|ui| {
            for (txt, w) in ["X ", "Y "].into_iter().zip(pair) {
                ui.add(
                    DragValue::new(w)
                        .prefix(txt)
                        .suffix(" %")
                        .max_decimals(7)
                        .speed(0.01),
                );
            }
        });
    }
    ui.small("Global zählt nach aufsteigender Frequenz. X, Y und Z zählen nur Formen mit mehr als der Hälfte der massengewichteten Formnorm in dieser Richtung.");
    ComboBox::from_label("Frequenzbezug")
        .selected_text(q.bezug.as_deref().unwrap_or("Einzelwert"))
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut q.bezug, None, "Einzelwert oder Bezugsfrequenz");
            for a in bezug
                .iter()
                .filter(|x| **x != q.kanal && !x.trim().is_empty())
            {
                ui.selectable_value(&mut q.bezug, Some(a.clone()), format!("geteilt durch {a}"));
            }
        });
    ui.collapsing(format!("Formvergleich · {} Messpunkte",q.anteile.len()),|ui|{
        ui.small("Für den MAC mindestens zwei reelle, vorzeichenrichtige Ordinaten derselben Form mit gleicher Skalierung eintragen. Gemeinsamer Vorzeichenwechsel ist zulässig.");
        let mut entf=None;
        for (i,a) in q.anteile.iter_mut().enumerate(){
            ui.push_id(i,|ui|{
                ort(ui,&mut a.ort,ecken);
                ui.horizontal_wrapped(|ui|{
                    for j in 0..3{ui.selectable_value(&mut a.richtung,j,["X","Y","Z"][j]);}
                    ui.add(DragValue::new(&mut a.wert).speed(0.001).prefix("Ordinate ").max_decimals(9));
                    if ui.button("Entfernen").clicked(){entf=Some(i);}
                });
            });
        }
        if let Some(i)=entf{q.anteile.remove(i);}
        if ui.button("Messpunkt hinzufügen").clicked(){q.anteile.push(Default::default());}
    });
}
pub(crate) fn eingabe(ui: &mut Ui, s: &mut System, wahl: Option<&str>) {
    ui.collapsing("Schwingungen mit Bauwerksmessung vergleichen",|ui|{
        ui.small("Optionaler Vergleich am bestätigten, linear gelagerten Gesamtnetz mit eigenen Messmassen. Die Lasten im Erdbebennachweis bleiben unverändert.");
        if s.eigenprobe.is_none()&&ui.button("Schwingungsvergleich einrichten").clicked(){
            s.eigenprobe=Some(Box::new(Eingabe{anzahl:3,..Default::default()}));
        }
        let Some(v)=s.eigenprobe.as_mut() else{return};
        let ecken=s.teile.iter().find(|t|Some(t.id.as_str())==wahl).map(|t|t.eckpunkte()).unwrap_or_default();
        text(ui,"Quelle und Stand der Massen",&mut v.quelle);
        text(ui,"System, Steifigkeit, Lagerung und Vereinfachungen",&mut v.vereinfachung);
        ui.horizontal_wrapped(|ui|{
            ui.label("Anzahl der Eigenformen");
            ui.add(DragValue::new(&mut v.anzahl).range(1..=64));
        });
        ui.checkbox(&mut v.relativ,"Nur Verhältnisse bei unbekannter Gesamtmasse");
        ui.checkbox(&mut v.horizontal,"Nur horizontale Trägheit X und Y");
        if v.horizontal{ui.small("Vertikale Freiheitsgrade wirken in der räumlichen Steifigkeit, ohne Z-Massen und ohne Vergleich mit vertikalen Eigenfrequenzen.");}
        ui.small(if v.relativ{"Die Zahlen gelten als relative Gewichte. Absolute Frequenzen bleiben offen. Für jedes Verhältnis einen eigenen Bezugskanal wählen."}else{"Masse in t je FE-Knoten. Sie wirkt in allen beweglichen translatorischen Richtungen. Keine zusätzliche Eigenmasse."});
        ui.collapsing(format!("{} Massenpunkte",v.massen.len()),|ui|{
            ui.small("Koordinaten in m eintragen oder eine Ecke des im Modell gewählten Bauteils übernehmen.");
            let mut entf=None;
            for (i,m) in v.massen.iter_mut().enumerate(){
                ui.push_id(i,|ui|{
                    ui.horizontal_wrapped(|ui|{
                        ui.add(TextEdit::singleline(&mut m.name).hint_text("Massenpunkt").desired_width(120.));
                        ui.add(DragValue::new(&mut m.wert).speed(0.01).max_decimals(8).suffix(if v.relativ{" Anteile"}else{" t"}));
                        if ui.button("Entfernen").clicked(){entf=Some(i);}
                    });
                    ort(ui,&mut m.ort,&ecken);
                });
            }
            if let Some(i)=entf{v.massen.remove(i);}
            if ui.button("Massenpunkt hinzufügen").clicked(){v.massen.push(Default::default());}
        });
        let mut entf=None;
        let namen=v.formen.iter().map(|q|q.kanal.clone()).collect::<Vec<_>>();
        for (i,q) in v.formen.iter_mut().enumerate(){
            ui.push_id(("messung",i),|ui|{
                ui.collapsing(format!("{} · {} · {:.4} Hz",i+1,q.kanal,q.hz),|ui|{
                    messung(ui,q,&namen,&ecken);
                    if ui.button("Messung entfernen").clicked(){entf=Some(i);}
                });
            });
        }
        if let Some(i)=entf{v.formen.remove(i);}
        if ui.button("Messung hinzufügen").clicked(){v.formen.push(Messung{rang:1,..Default::default()});}
        ui.collapsing("Schwingungsvergleich entfernen",|ui|{
            if ui.button("Massen und Messungen aus dem Entwurf entfernen").clicked(){s.eigenprobe=None;}
        });
    });
}

fn zahl(v: &Value) -> String {
    v.as_f64()
        .map(|a| format!("{a:.5}"))
        .unwrap_or_else(|| "–".into())
}
pub(crate) fn anzeigen(ui: &mut Ui, d: &Value, aktiv: &mut usize) {
    if let Some(x) = d["block"].as_str() {
        ui.colored_label(WARNUNG, format!("Schwingungsvergleich offen · {x}"));
        return;
    }
    ui.collapsing("Frequenzen und gemessene Eigenformen", |ui| {
        ui.small(d["method"].as_str().unwrap_or_default());
        ui.small(d["inertia"].as_str().unwrap_or_default());
        ui.collapsing("Massenschwerpunkte und polare Trägheit", |ui| {
            for a in d["levels"].as_array().into_iter().flatten() {
                ui.label(format!(
                    "XYZ {} / {} / {} m · Anteil {} · Jz {} t·m² · i² {} m²",
                    zahl(&a["centerM"][0]),
                    zahl(&a["centerM"][1]),
                    zahl(&a["centerM"][2]),
                    zahl(&a["fraction"]),
                    zahl(&a["polarTm2"]),
                    zahl(&a["meanSquareRadiusM2"])
                ));
            }
        });
        for x in d["open"].as_array().into_iter().flatten() {
            ui.colored_label(WARNUNG, x.as_str().unwrap_or_default());
        }
        if let Some(w) = d["totalMassT"].as_f64() {
            ui.label(format!("Masse {w:.4} t"));
        } else {
            ui.label("Relative Gewichte · nur Verhältnisse der Frequenzen");
        }
        ui.label(format!(
            "Effektive Massenanteile X / Y / Z · {} / {} / {}",
            zahl(&d["coverage"][0]),
            zahl(&d["coverage"][1]),
            zahl(&d["coverage"][2])
        ));
        ui.small("Form wählen und unter 3D → Eigenformen den Messvergleich aufrufen.");
        for (i, q) in d["modes"].as_array().into_iter().flatten().enumerate() {
            let freq = if q["frequencyHz"].is_number() {
                format!("{} Hz", zahl(&q["frequencyHz"]))
            } else {
                format!("{} × f₁", zahl(&q["relativeToFirst"]))
            };
            ui.selectable_value(
                aktiv,
                i,
                format!(
                    "{} · {freq} · Rest {:.2e}",
                    i + 1,
                    q["residual"].as_f64().unwrap_or_default()
                ),
            );
            let a = &q["participationFraction"];
            ui.small(format!(
                "Beteiligung X / Y / Z · {} / {} / {} · Drehung um Z {}",
                zahl(&a[0]),
                zahl(&a[1]),
                zahl(&a[2]),
                zahl(&q["polarParticipationZ"])
            ));
        }
        for r in d["rows"].as_array().into_iter().flatten() {
            ui.separator();
            let herkunft = if r["externalCalculation"] == true {
                "Fremdrechnung"
            } else {
                "Messung"
            };
            ui.strong(format!(
                "{} · {herkunft} {} Hz · Form {}",
                r["channel"].as_str().unwrap_or_default(),
                zahl(&r["observedHz"]),
                r["mode"]
            ));
            if let Some(k) = r["relativeToMode"].as_u64() {
                ui.label(format!("Verhältnis zu Form {k}"));
            }
            if r["value"].is_number() {
                ui.label(format!(
                    "Modell {} · Bezug {} · Abweichung {} %",
                    zahl(&r["value"]),
                    zahl(&r["expected"]),
                    zahl(&r["deviationPercent"])
                ));
            } else {
                ui.small("Nur als Bezug verwendet. Die absolute Frequenz ist offen.");
            }
            if let Some(x) = r["mac"].as_f64() {
                ui.label(format!("MAC {x:.5}"));
            }
            let z = &r["differencePercentagePointsXY"];
            if z.is_array() {
                ui.label(format!(
                    "Massenabweichung X / Y · {} / {} Prozentpunkte",
                    zahl(&z[0]),
                    zahl(&z[1])
                ));
            }
        }
    });
}
