use super::*;
fn zahl(ui: &mut Ui, name: &str, v: &mut f64, einheit: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.label(name);
        ui.add(
            egui::DragValue::new(v)
                .speed(0.005)
                .max_decimals(6)
                .suffix(einheit),
        );
    });
}
fn feld(ui: &mut Ui, name: &str, v: &mut Option<f64>, einheit: &str) {
    let mut an = v.is_some();
    if ui.checkbox(&mut an, name).changed() {
        *v = an.then_some(0.);
    }
    if let Some(q) = v {
        zahl(ui, "Wert", q, einheit)
    }
}
impl Vorlage {
    pub(in crate::gebaeude::serien) fn eingabe(
        &mut self,
        ui: &mut Ui,
        p: &Plan,
        s: &System,
        cache: &mut Vorrat,
    ) -> bool {
        let mut anwenden = false;
        let Some(k) = self.konzept.as_mut() else {
            return false;
        };
        ui.separator();
        ui.strong("Ableitung für das gesamte Gebäude");
        ui.small("Alle Ebenen werden gemeinsam untersucht. Materialkennwerte aus PLAN bleiben erhalten. Abweichende Baustoffe und Sonderformen in den Gruppen oder am Einzelteil bearbeiten.");
        ui.label("Grundlage für Tragwirkung, Kennwerte, Lager und Anschlüsse");
        ui.add(
            egui::TextEdit::multiline(&mut k.beleg)
                .hint_text("Dokument, Stand und Annahmen")
                .desired_rows(2)
                .char_limit(2048),
        );
        ui.horizontal_wrapped(|ui| {
            ui.label("Baustoff");
            ui.add(
                egui::TextEdit::singleline(&mut k.material)
                    .hint_text("Tragende Teile")
                    .desired_width(140.),
            );
            ui.label("Ständige Last");
            ui.add(
                egui::TextEdit::singleline(&mut k.fall)
                    .hint_text("G")
                    .desired_width(80.),
            );
        });
        zahl(ui, "E-Modul", &mut k.e_gpa, " GPa");
        feld(ui, "Querdehnzahl ν festlegen", &mut k.nu, "");
        zahl(ui, "Wichte der Tragglieder", &mut k.wichte, " kN/m³");
        zahl(ui, "Zweites Maß rechteckiger Stützen", &mut k.stuetze, " m");
        ui.collapsing("Weitere Lastquellen",|ui|{
            ui.small("Nur bei unbekannter Tragfunktion und positiver Grenze werden dünne Wände als Lasten vorgeschlagen. Eingetragene PLAN-Rollen haben Vorrang. Für alle Lasten gilt der angegebene Beleg.");
            zahl(ui,"Leichte Wände bis",&mut k.leicht_bis," m");
            zahl(ui,"Wichte der Trennwände",&mut k.trennwand," kN/m³");
            zahl(ui,"Treppenlauf",&mut k.treppe," kN/m²");
            zahl(ui,"Fenster",&mut k.fenster," kN/m²");
            zahl(ui,"Türen",&mut k.tuer," kN/m²");
            zahl(ui,"Bodenaufbau pauschal",&mut k.aufbau," kN/m²");
            ui.small("Bei schichtweiser Ermittlung im Lastmanager den pauschalen Aufbau offen lassen. Die Zuordnung von Treppen zu den Auflagern einzeln prüfen.");
        });
        if !k.aktuell() {
            ui.colored_label(
                crate::design::WARNUNG,
                "Vorgaben geändert. Gruppen vor dem gemeinsamen Entwurf aktualisieren.",
            );
        }
        if ui
            .button("Offene Gruppen und Regelvorschläge aktualisieren")
            .clicked()
        {
            anwenden = true
        }
        let mut an = k.sohle.is_some();
        if ui
            .checkbox(&mut an, "Gründungsplatte elastisch betten")
            .changed()
        {
            k.sohle = an.then(Sohle::default)
        }
        let mut arme = k.abstand.is_some();
        if ui
            .checkbox(&mut arme, "Kurze Versatzarme zu Schalen ermitteln")
            .changed()
        {
            k.abstand = arme.then_some(0.)
        }
        if k.sohle.is_none() && k.abstand.is_none() {
            return anwenden;
        }
        let lauf = hash(&(&p.bezug, &self.gruppen, k.abstand, systemstand(s)));
        let d = k.abstand;
        if cache.lauf != lauf {
            let skizze = self.koerper(p, s, true);
            cache.sohlen = kann_sohle(p, &skizze);
            cache.verbindung = d.map(|d| kopplung::suchen(&skizze, d));
            cache.lauf = lauf;
        }
        let k = self.konzept.as_mut().unwrap();
        if let Some(b) = &mut k.sohle {
            ui.group(|ui|{
                let ids=cache.sohlen.clone();
                let beschreibung=|id:&str|p.index(id).and_then(|j|p.teile.get(j)).map_or_else(||"Platte wählen".into(),|t|format!("{} · {} · {}",p.ebenen.get(t.geschoss).map(String::as_str).unwrap_or("?"),t.art,id));
                if b.id.is_empty() && ids.iter().filter(|id|p.index(id).is_some_and(|j|p.teile[j].art=="Gründung")).count()==1{
                    b.id=ids.iter().find(|id|p.index(id).is_some_and(|j|p.teile[j].art=="Gründung")).cloned().unwrap_or_default();
                }
                egui::ComboBox::from_id_salt("Sohle").selected_text(beschreibung(&b.id)).width(ui.available_width().min(280.)).show_ui(ui,|ui|{
                    for id in ids{ui.selectable_value(&mut b.id,id.clone(),beschreibung(&id));}
                });
                let q=&mut b.wert;
                zahl(ui,"Bettungsmodul kₛ",&mut q.ks," MN/m³");
                ui.checkbox(&mut q.nur_druck,"Nur Druck · Lastschritte erforderlich");
                feld(ui,"Vergleichsdruck",&mut q.grenze_kpa," kPa");
                feld(ui,"Setzungsgrenze",&mut q.setzung_mm," mm");
                ui.label("Gutachten und Abschnitt für die Bettung");
                ui.text_edit_multiline(&mut q.quelle);
                ui.checkbox(&mut b.fuehrung,"Horizontalkräfte über zwei Randpunkte abtragen");
                if b.fuehrung{
                    ui.small("Ein Eckpunkt hält X und Y, der entfernte Eckpunkt hält eine Translation gegen Verdrehung. Örtliche Reaktionsspitzen und die reale Einleitung gesondert beurteilen.");
                    ui.add(egui::TextEdit::multiline(&mut b.grund).hint_text("Nachvollziehbare Seitenhalterung und Quelle"));
                }else{ui.small("Die Bettung wirkt nur vertikal. Die Stabilisierung in der Ebene im Einzelmodell ergänzen.");}
            });
        }
        if let Some(d) = &mut k.abstand {
            ui.group(|ui|{
                zahl(ui,"Maximaler starrer Abstand",d," m");
                ui.small("Lot auf eine benachbarte Mittelfläche. Öffnungen bleiben ausgespart. Ein Arm bindet auch Drehungen. Tragwirkung, Freigaben, Hebelarm und lokale Einleitung einzeln prüfen.");
                let Some(v)=&cache.verbindung else{return};
                match v{
                    Err(m)=>{ui.label(m);}
                    Ok(v)=>{
                        if v.is_empty(){ui.small("Keine eindeutigen Vorschläge. Netzverbindungen gesondert prüfen.");}
                        for a in v{
                            let nr=a.key();
                            if a.arm.is_some(){
                                let mut ja=!k.auslassen.contains(&nr);
                                if ui.checkbox(&mut ja,&a.info).changed(){
                                    if ja{k.auslassen.remove(&nr);}else{k.auslassen.insert(nr);}
                                }
                            }else{ui.colored_label(crate::design::WARNUNG,&a.info);}
                        }
                    }
                }
            });
        }
        anwenden
    }
}
