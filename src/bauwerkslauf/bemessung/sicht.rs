use super::*;
use crate::{bilanz::Rolle, design::WARNUNG, raum::Modus};
use eframe::egui::{self, Ui};

#[derive(Default)]
pub(crate) struct Sicht {
    pos: usize,
    row: usize,
    cache: Option<(String, R<Zeilen>)>,
}
fn zahl(ui: &mut Ui, n: &str, v: &mut f64, einheit: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.label(n);
        ui.add(
            egui::DragValue::new(v)
                .speed(0.01)
                .max_decimals(7)
                .suffix(einheit),
        );
    });
}
fn text(ui: &mut Ui, n: &str, v: &mut String) {
    ui.label(n);
    ui.add(egui::TextEdit::singleline(v).desired_width(ui.available_width()));
}
fn beton(ui: &mut Ui, v: &mut beton::Beton, land: &str) {
    ui.strong("Streifen je 1 m · EC2 6.2.2");
    if v.land != land {
        ui.colored_label(WARNUNG, "Betonwerte für dieses Land noch nicht angelegt.");
        if matches!(land, "DE" | "AT")
            && ui
                .button(format!("Neuer Parametersatz für {land}"))
                .clicked()
        {
            *v = beton::Beton {
                land: land.into(),
                ..Default::default()
            };
        }
        return;
    }
    zahl(ui, "fck", &mut v.fck, " MPa");
    zahl(ui, "γc", &mut v.gamma_c, "");
    zahl(ui, "αcc", &mut v.alpha_cc, "");
    if land == "DE" {
        ui.checkbox(&mut v.de_622, "DIN NA 2013 + A1 · NDP 6.2.2 (1) anwenden");
    }
    if !v.de_622 {
        zahl(ui, "CRd,c inkl. γc", &mut v.crdc, "");
        zahl(ui, "k₁", &mut v.k1, "");
        zahl(ui, "Vorwert vmin inkl. γc", &mut v.vmin_faktor, "");
    } else {
        ui.small("CRd,c = 0,15/γc · k₁ = 0,12 · Vorwert vmin je statischer Höhe von 0,0525/γc bis 0,0375/γc");
    }
    text(
        ui,
        "Anhang, Abschnitt, Geltung und Verankerungsbeleg",
        &mut v.beleg,
    );
    ui.small("n steht quer zur Linie, t weist von B nach A. z ist die Flächennormale. Beide Seiten auf volle Weiterführung ab dem Schnitt prüfen.");
    for j in 0..2 {
        for i in 0..2 {
            ui.collapsing(
                format!("{} · Seite {}", ["n", "t"][j], ["−z", "+z"][i]),
                |ui| {
                    let r = &mut v.bewehrung[j][i];
                    zahl(ui, "Achsabstand ab Rand", &mut r.a_mm, " mm");
                    zahl(ui, "As längs", &mut r.as_mm2_m, " mm²/m");
                    zahl(ui, "lbd", &mut r.lbd_mm, " mm");
                    zahl(ui, "Weiterführung mind.", &mut r.vorhanden_mm, " mm");
                },
            );
        }
    }
    if ui
        .button("Lage n / −z auf die drei anderen Lagen kopieren")
        .clicked()
    {
        v.bewehrung = [[v.bewehrung[0][0]; 2]; 2];
    }
    ui.checkbox(
        &mut v.achsen,
        "Bewehrung, Deckung, Abstände und Orientierung in n und t geprüft",
    );
    ui.checkbox(
        &mut v.ungestoert,
        "Ungestörter Bereich außerhalb von Lasteinleitungen und Durchstanzen",
    );
}
impl Sicht {
    pub(crate) fn zeigen(
        &mut self,
        ui: &mut Ui,
        s: &System,
        v: &mut Vec<Feld>,
        wahl: &mut Option<String>,
        run: &str,
        e: Option<&Ergebnis>,
    ) -> Option<Sprung> {
        ui.strong("Feld- und Schnittprüfung");
        ui.label("Am Gesamtmodell messen. Jeder Treffer behält Fall, Station, Achsen und Begleitschnittgrößen.");
        let neu = wahl
            .as_ref()
            .and_then(|id| {
                s.teile
                    .iter()
                    .find(|t| t.id == *id && t.rolle == Rolle::Tragend)
            })
            .or_else(|| s.teile.iter().find(|t| t.rolle == Rolle::Tragend));
        let vorher = self.pos;
        if !v.is_empty() {
            self.pos = self.pos.min(v.len() - 1);
            egui::ComboBox::from_id_salt("feldliste")
                .selected_text(&v[self.pos].name)
                .show_ui(ui, |ui| {
                    for (i, u) in v.iter().enumerate() {
                        ui.selectable_value(
                            &mut self.pos,
                            i,
                            format!("{} · {} · {}", i + 1, u.name, u.id),
                        );
                    }
                });
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(neu.is_some(), egui::Button::new("+ Messfeld"))
                .clicked()
            {
                if let Some(t) = neu {
                    let mut a = Feld {
                        name: format!("Messfeld {}", v.len() + 1),
                        art: if t.flaeche { Art::Schale } else { Art::Stab },
                        ..Default::default()
                    };
                    a.wahl(t, s);
                    self.pos = v.len();
                    v.push(a);
                }
            }
            if !v.is_empty() && ui.button("Duplizieren").clicked() {
                let mut a = v[self.pos].clone();
                a.name.push_str(" · Kopie");
                a.bestaetigt.clear();
                self.pos = v.len();
                v.push(a);
            }
            if !v.is_empty() && ui.button("Entfernen").clicked() {
                v.remove(self.pos);
                self.pos = self.pos.saturating_sub(1);
            }
        });
        if v.is_empty() {
            ui.small("Tragendes Bauteil in 3D wählen. Für Platten und Wände unter Netz und Lauf zuerst eine Schalenlinie definieren.");
            return None;
        }
        let a = &mut v[self.pos];
        if vorher != self.pos && s.teile.iter().any(|t| t.id == a.id) {
            *wahl = Some(a.id.clone());
        }
        if wahl.as_deref() != Some(a.id.as_str()) && s.teile.iter().any(|t| t.id == a.id) {
            ui.horizontal_wrapped(|ui| {
                ui.small("3D-Auswahl und Messfeld beziehen sich auf verschiedene Bauteile.");
                if ui.button("Bauteil des Messfelds auswählen").clicked() {
                    *wahl = Some(a.id.clone());
                }
            });
        }
        let vor = a.clone();
        let land = s.norm.as_ref().map_or("", |n| n.country.as_str());
        ui.push_id(self.pos,|ui|{
            text(ui,"Bezeichnung",&mut a.name);
            let art=a.art;
            egui::ComboBox::from_id_salt("feldart").selected_text(a.art.titel()).show_ui(ui,|ui|{
                for typ in [Art::Stab,Art::Stahl,Art::Holz,Art::Schale,Art::Beton]{ui.selectable_value(&mut a.art,typ,typ.titel());}
            });
            if art.flaeche()!=a.art.flaeche(){a.id.clear();a.linie.clear();}
            let teile=||s.teile.iter().filter(|t|t.rolle==Rolle::Tragend&&!t.gesperrt);
            egui::ComboBox::from_id_salt("feldid").selected_text(if a.id.is_empty(){"Bauteil wählen"}else{&a.id}).show_ui(ui,|ui|{
                for t in teile().filter(|t|t.flaeche==a.art.flaeche()).collect::<Vec<_>>(){
                    if ui.selectable_label(a.id==t.id,format!("{} · {} · {}",t.geschoss,t.material,t.id)).clicked(){a.wahl(t,s);*wahl=Some(t.id.clone())}
                }
            });
            if let Some(t)=wahl.as_ref().and_then(|id|teile().find(|t|t.id==*id&&t.flaeche==a.art.flaeche()&&t.id!=a.id)){
                if ui.button("3D-Auswahl verwenden").clicked(){a.wahl(t,s);}
            }
            if let Some(t)=teile().find(|t|t.id==a.id){
                ui.label(format!("{} · {} · E {:.3} GPa",t.geschoss,t.material,t.e_gpa));
            }
            if a.art.flaeche(){
                egui::ComboBox::from_id_salt("feldlinie").selected_text(if a.linie.is_empty(){"Schalenlinie wählen"}else{&a.linie}).show_ui(ui,|ui|{
                    for l in s.schnitte.iter().flat_map(|x|&x.linien).filter(|x|x.id==a.id){
                        ui.selectable_value(&mut a.linie,l.name.clone(),&l.name);
                    }
                });
                if let Some(p)=e.and_then(|e|e.schnitte.lines.iter().find(|p|p.line.id==a.id&&p.line.name==a.linie)){
                    ui.small(format!("n / t / z {:+.3?} · {:.3} m Material in {} Abschnitten",p.axes,p.solid_m,p.spans_m.len()));
                }
                if a.art==Art::Beton{beton(ui,&mut a.beton,land);}
            }else{
                zahl(ui,"Von A",&mut a.von_m," m");
                zahl(ui,"Bis",&mut a.bis_m," m");
                zahl(ui,"Parabel in Messrichtung",&mut a.vorform_mm," mm");
                if matches!(a.art,Art::Stahl|Art::Holz){
                    ui.strong("Grenzen der elastischen Randspannung");
                    zahl(ui,"Druckbetrag",&mut a.spannung_mpa[0]," MPa");
                    zahl(ui,"Zug",&mut a.spannung_mpa[1]," MPa");
                    ui.small("Projektwerte für alle STR-Stellungen belegen. Interaktionen und Stabilität separat prüfen.");
                }
                if a.art==Art::Holz{
                    let mut k=a.kdef.unwrap_or(0.);
                    zahl(ui,"kdef",&mut k,"");
                    if k!=a.kdef.unwrap_or(0.){a.kdef=Some(k);}
                    if k==0.{
                        let mut null=a.kdef.is_some();
                        if ui.checkbox(&mut null,"kdef = 0 ausdrücklich belegt").changed(){a.kdef=null.then_some(0.);}
                    }
                    zahl(ui,"Endwert ohne Vorform · L/",&mut a.endwert_n,"");
                    ui.checkbox(&mut a.gleiches_kriechen,"Gleiches Kriechverhalten des Systems belegt");
                }
            }
            egui::ComboBox::from_id_salt("feldrichtung").selected_text(format!("Messung · {:?}",a.richtung)).show_ui(ui,|ui|{
                for (d,b) in [(Richtung::X,"Global X"),(Richtung::Y,"Global Y"),(Richtung::Z,"Global Z"),(Richtung::LokalY,if a.art.flaeche(){"t · B nach A"}else{"Lokal y"}),(Richtung::LokalZ,if a.art.flaeche(){"z · Flächennormale"}else{"Lokal z"})]{
                    ui.selectable_value(&mut a.richtung,d,b);
                }
            });
            ui.strong("Projektgrenzen im Gebrauch");
            ui.small("0 lässt die jeweilige Bewertung offen. Sehne relativ zu den bewegten Feldenden. Absolute Messung im Weltbezug.");
            for (j,t) in ["Charakteristisch","Häufig","Quasi-ständig"].iter().enumerate(){
                ui.label(*t);
                ui.horizontal_wrapped(|ui|{
                    ui.label("L /");
                    ui.add(egui::DragValue::new(&mut a.relativ_n[j]));
                    ui.label("Absolut");
                    ui.add(egui::DragValue::new(&mut a.absolut_mm[j]).speed(0.1).suffix(" mm"));
                });
            }
            text(ui,"Regel, Ausgabe und Abschnitt",&mut a.grundlage);
            text(ui,"Herkunft der Grenzwerte",&mut a.grenzbeleg);
            text(ui,"Modell, Steifigkeit und Messbasis",&mut a.ansatz);
        });
        if *a != vor {
            a.bestaetigt.clear();
        }
        let Some(e) = e else {
            ui.colored_label(WARNUNG, "Gesamtmodell bestätigen und berechnen.");
            return None;
        };
        let key = hash(&(a.key(run), &a.bestaetigt));
        if !self.cache.as_ref().is_some_and(|(k, _)| *k == key) {
            let rows = a.pruefen(s, run, e);
            self.row = rows
                .as_ref()
                .ok()
                .and_then(|x| x.governing_row)
                .unwrap_or(0);
            self.cache = Some((key, rows));
        }
        let z = match &self.cache.as_ref()?.1 {
            Ok(z) => z,
            Err(x) => {
                ui.colored_label(WARNUNG, x);
                return None;
            }
        };
        if z.review_current {
            if ui.button("Bestätigung zurücknehmen").clicked() {
                a.bestaetigt.clear();
            }
        } else if ui.button("Eingaben für diesen Lauf bestätigen").clicked() {
            a.bestaetigt = a.key(run);
        }
        for t in &z.open {
            ui.colored_label(WARNUNG, t);
        }
        ui.collapsing("Rechenansatz und Grenzen", |ui| {
            for t in &z.method {
                ui.label(t);
            }
        });
        ui.strong(format!(
            "{} Fälle · {} Überschreitungen",
            z.complete_cases, z.exceeded
        ));
        if z.rows.is_empty() {
            return None;
        }
        let mut sprung = None;
        self.row = self.row.min(z.rows.len() - 1);
        if ui.button("Höchste Ausnutzung im Grundnetz").clicked() {
            self.row = z.governing_row.unwrap_or(0);
        }
        let row = &z.rows[self.row];
        ui.label(row.lesbar());
        ui.label(format!(
            "x {:.4} m · XYZ {:.4?} · FEM {} · {} · gleichzeitig {:+.3?}",
            row.x_m, row.xyz_m, row.element, row.side, row.simultaneous
        ));
        if let Some(q) = &row.companion {
            ui.label(format!("Kriechanteil aus {q}"));
        }
        let mut paar = z.refined_rows.iter().filter(|v| {
            v.case == row.case
                && v.label == row.label
                && v.unit == row.unit
                && v.companion == row.companion
        });
        if let (Some(q), None) = (paar.next(), paar.next()) {
            ui.strong("Gleicher Fall im Kontrollnetz");
            ui.label(format!(
                "{:.5} {} bei x = {:.4} m · Δ {:+.5} {}",
                q.value,
                q.unit,
                q.x_m,
                q.value - row.value,
                q.unit
            ));
            if norm(minus(row.xyz_m, q.xyz_m)) > 1e-7 || q.side != row.side {
                ui.small("Die Extremstelle oder die Elementseite wechselt. Die Differenz vergleicht die beiden Feldextrema.");
            }
        }
        if ui.button("Stelle im Gesamtmodell anzeigen").clicked() {
            sprung = Some(row.ziel(run, a, z));
        }
        ui.collapsing("Zwischenwerte", |ui| {
            ui.monospace(serde_json::to_string_pretty(&row.details).unwrap_or_default());
        });
        egui::ScrollArea::vertical()
            .id_salt("messzeilen")
            .max_height(225.)
            .show(ui, |ui| {
                for (i, r) in z.rows.iter().enumerate() {
                    ui.selectable_value(&mut self.row, i, r.lesbar());
                }
            });
        if !z.refined_rows.is_empty() {
            ui.collapsing("Messfeld im Kontrollnetz", |ui| {
                ui.small(
                    "Eigenes Maximum oder Minimum je Fall. Die Extremstelle kann sich verschieben.",
                );
                for (i, r) in z.refined_rows.iter().enumerate() {
                    egui::CollapsingHeader::new(format!(
                        "{} · x {:.4} m · Element {}",
                        r.lesbar(),
                        r.x_m,
                        r.element
                    ))
                    .id_salt(("kontrolle", i))
                    .show(ui, |ui| {
                        ui.label(format!(
                            "Ort {:.4?} m · Weg {:.4?} mm",
                            r.xyz_m, r.displacement_mm
                        ));
                        ui.label(format!(
                            "Gleichzeitig {:.4?} · {}",
                            r.simultaneous,
                            if a.art.flaeche() {
                                "N, M, Q je m"
                            } else {
                                "N, Vy, Vz in kN und Mt, My, Mz in kNm"
                            }
                        ));
                        ui.monospace(serde_json::to_string_pretty(&r.details).unwrap_or_default());
                    });
                }
            });
        }
        sprung
    }
}
impl Feld {
    fn wahl(&mut self, t: &Körper, s: &System) {
        self.id = t.id.clone();
        self.linie = s
            .schnitte
            .iter()
            .flat_map(|x| &x.linien)
            .find(|x| x.id == self.id)
            .map(|p| p.name.clone())
            .unwrap_or_default();
        self.von_m = 0.;
        self.bis_m = t.punkte.map_or(0., |[a, b]| norm(minus(b, a)));
    }
}
impl Wert {
    fn lesbar(&self) -> String {
        let eta = self
            .utilization
            .map_or_else(|| "ohne Grenze".into(), |u| format!("η {u:.3}"));
        format!(
            "{} · {} {:+.4} {} · {eta}",
            self.case, self.label, self.value, self.unit
        )
    }
    fn ziel(&self, run: &str, f: &Feld, z: &Zeilen) -> Sprung {
        let modus = match self.unit {
            "mm" => Modus::U(0),
            "MPa" => Modus::Stab(4),
            _ => Modus::Schale(9),
        };
        let ort = Ort {
            bauteil: f.id.clone(),
            fall: self.case_index,
            name: self.case.clone(),
            art: self.kind,
            index: self.element,
            punkt_m: self.xyz_m,
            x_m: Some(self.x_m),
            seite: self.side,
            u_mm: Some(self.displacement_mm),
            gleichzeitig: self.simultaneous.to_vec(),
            achsen: Some(z.axes),
        };
        Sprung {
            key: run.into(),
            wert: Spitze {
                wert: self.value,
                ort,
            },
            modus,
            j: 0,
            bez: self.label.into(),
            text: self.lesbar(),
            info: format!(
                "{} · {} · x {:.4} m · FEM {}",
                f.name, self.kind, self.x_m, self.element
            ),
        }
    }
}
