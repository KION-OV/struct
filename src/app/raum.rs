//! Gemeinsame Auswahl und Rücknahme für 3D und Fachformulare.
use super::*;
use crate::raum::{koordinaten, Auftrag, Modus, Ziel};
use eframe::egui;

impl App {
    pub(crate) fn anschlussraum_start(&mut self, name: &str) -> Result<(), String> {
        let s = &self.stand.system;
        let (i, a) = s
            .schnitte
            .as_ref()
            .and_then(|plan| {
                plan.ebenen
                    .iter()
                    .enumerate()
                    .find(|(_, a)| a.kasten.is_some() && a.name == name)
            })
            .ok_or_else(|| format!("Anschlussraum „{name}“ fehlt im Entwurf."))?;
        let r = a.raum()?;
        let dist = |t: &crate::system::Körper| {
            t.eckpunkte()
                .into_iter()
                .map(|x| crate::fem::norm(crate::system::minus(x, r.mitte)))
                .fold(f64::INFINITY, f64::min)
        };
        let t = s
            .teile
            .iter()
            .filter(|t| t.rolle == crate::bilanz::Rolle::Tragend)
            .min_by(|x, y| dist(x).total_cmp(&dist(y)))
            .ok_or("Kein tragendes Bauteil im System.")?;
        self.wahl = Some(t.id.clone());
        self.raum.finden(&t.id, s, false);
        if let Some(ix) = self.plan.index(&t.id) {
            self.plan.aktiv = self.plan.teile[ix].geschoss;
        }
        self.raum.auswahl = Some(Ziel::Anschlussraum(i));
        self.raum.auswahl_binden(s, &self.plan);
        self.raum.anschlussbox(Some(r));
        Ok(())
    }
    pub(crate) fn allein_zeigen(&mut self, id: &str) -> Result<(), String> {
        let m = self
            .platz
            .bildnetz(&self.stand.system.stand(&self.plan))
            .ok_or("Zum Isolieren einen aktuellen Gesamtlauf öffnen.")?;
        let sichtbar = match self.raum.modus {
            Modus::Schale(_) => m.schalen.iter().any(|q| q.2 == id),
            Modus::Stab(_) => m.staebe.iter().any(|q| q.4 == id),
            _ => m.schalen.iter().any(|q| q.2 == id) || m.staebe.iter().any(|q| q.4 == id),
        };
        if !sichtbar {
            return Err(format!(
                "Für {id} liegen keine passenden Elemente in diesem Gesamtlauf vor."
            ));
        }
        self.wahl = Some(id.to_owned());
        if let Some(i) = self.plan.index(id) {
            self.plan.aktiv = self.plan.teile[i].geschoss
        }
        self.raum.teilstart(id);
        Ok(())
    }
    pub fn gemerkte_ansicht(&mut self, name: &str) -> Result<(), String> {
        self.platz.gemerkte_ansicht(
            &self.plan,
            &self.stand,
            &mut self.raum,
            &mut self.wahl,
            name,
        )?;
        if let Some(v) = self.auswahl() {
            self.plan.aktiv = v.geschoss;
        }
        Ok(())
    }
    pub fn huellenstart(&mut self, art: &str, gruppe: Option<String>) -> Result<(), String> {
        let key = self.stand.system.stand(&self.plan);
        let m = self
            .platz
            .bildnetz(&key)
            .ok_or("Zuerst den Gesamtlauf öffnen")?;
        self.raum.huellenstart(m, &key, art, gruppe)
    }
    pub fn geschossabstand(&mut self, gap: f64) -> Result<(), String> {
        if self
            .stand
            .system
            .teile
            .iter()
            .map(|t| t.geschoss.as_str())
            .filter(|g| !g.is_empty())
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            < 2
        {
            return Err("Für den Abstand müssen mehrere Geschosse zugeordnet sein.".into());
        }
        self.raum.abstand = gap;
        Ok(())
    }
    pub fn schnitt_3d(&mut self, angabe: &str) -> Result<(), String> {
        self.raum.schnitt_setzen(angabe)
    }
    pub fn rebarplan(&mut self, path: &std::path::Path) -> Result<(), String> {
        self.raum.rebar(path, &self.plan, &self.stand)?;
        self.ansicht_3d(Modus::Bewehrung, None)?;
        Ok(())
    }
    pub fn raeume_3d(&mut self, geteilt: bool) -> Result<(), String> {
        if self
            .stand
            .system
            .raumlasten
            .as_ref()
            .is_none_or(|b| !b.raeume.iter().any(|r| !r.ausgenommen))
        {
            return Err("Für die Raumkarte zuerst Räume mit Empfänger zuweisen.".into());
        }
        self.fach_oeffnen(2);
        self.ansicht_3d(Modus::Last, None)?;
        self.raum.raumkarte = true;
        self.raum.gross = !geteilt;
        Ok(())
    }
    pub(crate) fn nachweisstart(&mut self, seite: usize, geteilt: bool) {
        self.fach_oeffnen(seite);
        if seite == 40 {
            if let Some(l) = self.stand.sohllinien.first() {
                if self.stand.system.teile.iter().any(|t| t.id == l.id()) {
                    self.wahl = Some(l.id().to_owned());
                    if let Some(i) = self.plan.index(l.id()) {
                        self.plan.aktiv = self.plan.teile[i].geschoss;
                    }
                }
            }
        }
        self.raum.startmodus(self.raum.modus, seite);
        self.raum.gross = !geteilt;
    }
    pub(crate) fn feldstart(&mut self) {
        self.fach_oeffnen(38);
        if let Some(id) = self.stand.felder.first().map(|feld| feld.bauteil()) {
            if self.stand.system.teile.iter().any(|t| t.id == id) {
                self.wahl = Some(id.to_owned());
                if let Some(i) = self.plan.index(id) {
                    self.plan.aktiv = self.plan.teile[i].geschoss;
                }
            }
        }
        self.raum.startmodus(self.raum.modus, self.platz.seite());
        self.raum.gross = false;
    }
    pub fn ansicht_3d(&mut self, modus: Modus, fall: Option<&str>) -> Result<(), String> {
        if modus == Modus::Last {
            if let Some(name) = fall {
                let i = self
                    .stand
                    .system
                    .faelle()
                    .iter()
                    .position(|f| f == name)
                    .ok_or("Basisfall fehlt")?;
                self.raum.basisfall(i);
            }
        } else if fall.is_some() && !modus.result() && modus != Modus::Knoten {
            return Err("--fall benötigt Lasten, Knotenlasten oder ein Ergebnis".into());
        }
        self.platz.bildlauf(&self.plan, &self.stand, modus, fall)?;
        self.raum.aus = false;
        self.raum.gross = true;
        self.raum.startmodus(modus, self.platz.seite());
        Ok(())
    }
    pub(super) fn raumansicht(&mut self, ui: &mut Ui) {
        let vorher = self.wahl.clone();
        let vorschlag = self
            .rahmen
            .vorschau
            .then(|| self.platz.vorschau(&self.plan, &self.stand).cloned())
            .flatten();
        self.raum.abgleich(
            &self.plan,
            &self.stand.system,
            self.datei_bestaetigt.then_some(&self.gesichert.system),
            self.historie.last().map(|q| &q.vorher.system),
            vorschlag.as_ref(),
        );
        let holz = if self.seite == Seite::Arbeit
            && self.platz.seite() == crate::module::WERK
            && vorschlag.is_none()
        {
            self.module.werk_entwurf(&self.stand)
        } else {
            None
        };
        self.raum.werkvorschau = holz.is_some();
        self.platz.raum(
            ui,
            &self.plan,
            vorschlag.as_ref().unwrap_or(&self.stand.system),
            holz.as_ref().unwrap_or(&self.stand),
            vorschlag.is_some(),
            &mut self.wahl,
            &mut self.raum,
        );
        if self.raum.ansicht_geaendert() {
            let alt = self.stand.clone();
            if let Some(aktion) = self.raum.ansichtsaktion(&self.plan, &mut self.stand) {
                match aktion {
                    Ok(titel) => {
                        self.merke(alt, titel);
                        self.melden(format!("{titel} · Entwurf sichern"), false)
                    }
                    Err(e) => self.melden(e, true),
                }
            }
        }
        if self.raum.modus == Modus::Bewehrung && self.raum.plan_geaendert() {
            let alt = self.stand.clone();
            if let Some(aktion) = self.raum.planaktion(&self.plan, &mut self.stand) {
                match aktion {
                    Ok(titel) => {
                        self.merke(alt, titel);
                        self.melden(titel, false)
                    }
                    Err(e) => self.melden(e, true),
                }
            }
        }
        if let Some((id, i)) = self.raum.detailwahl() {
            self.detailsprung(id, i)
        }
        if vorher != self.wahl {
            self.rahmen.zu = false;
            if let Some(i) = self.wahl.as_ref().and_then(|id| self.plan.index(id)) {
                self.plan.aktiv = self.plan.teile[i].geschoss;
            }
        }
        if let Some(a) = self.raum.auftrag.take() {
            let alt = self.stand.clone();
            let (modus, seite, titel) = match &a {
                Auftrag::Versetzen(_) => (Modus::Koerper, 0, "3D · Geometrie verschieben"),
                Auftrag::Oeffnung(_) => (Modus::Koerper, 0, "3D · Öffnung"),
                Auftrag::Teil(_) => (Modus::Koerper, 0, "3D · Bauteil"),
                Auftrag::Lager(_) => (Modus::Achsen, 1, "3D · Punktlager"),
                Auftrag::Linie(_) => (Modus::Achsen, 1, "3D · Linienlager"),
                Auftrag::Arm(_) => (Modus::Achsen, 1, "3D · Starrarm"),
                Auftrag::Kraft(_) => (Modus::Last, 2, "3D · Last"),
                Auftrag::Korrektur(..) => (Modus::Last, 2, "3D · Last geändert"),
            };
            let ziel = a.anwenden(&mut self.stand.system, &mut self.wahl);
            self.platz.geaendert(&mut self.stand);
            self.merke(alt, titel);
            self.platz.fachseite(seite);
            let gross = self.raum.gross;
            self.weg(Seite::Arbeit);
            self.raum.gross = gross;
            self.raum.geaendert(modus, seite, &self.stand.system);
            self.rahmen.agent = false;
            self.rahmen.zu = false;
            if let Some(Ziel::Last(i)) = ziel {
                if let Some(l) = self.stand.system.lasten.get(i) {
                    if let Some(j) = self.stand.system.faelle().iter().position(|q| q == &l.fall) {
                        self.raum.basisfall(j);
                    }
                }
            }
            self.raum.auswahl = ziel;
            self.raum.auswahl_binden(&self.stand.system, &self.plan);
            self.melden(
                "Im Entwurf angelegt. Eingaben vervollständigen und das Gesamtnetz prüfen.",
                false,
            );
        }
        if let Some((seite, index)) = self.raum.fachziel() {
            self.fach_oeffnen(seite);
            if self.platz.seite() == seite {
                self.platz
                    .nachweisziel(seite, index, &self.stand, self.wahl.as_deref());
                if seite == 34 {
                    self.module.flaechenziel();
                }
                self.raum.gross = false;
            }
        }
        if std::mem::take(&mut self.raum.agent) {
            self.rahmen.ganz = false;
            self.werkzeug(Werkzeug::Agent);
        }
        if std::mem::take(&mut self.raum.bearbeiten) {
            self.werkzeug(Werkzeug::Bauteil);
        }
    }
    pub(super) fn raumdaten(&mut self, ui: &mut Ui) {
        if !self.arbeitsplatz() {
            return;
        }
        let alt = self.stand.clone();
        let s = &mut self.stand.system;
        self.raum.auswahl_pruefen(s, &self.plan);
        if !self.raum.hinweis.is_empty() && (self.raum.gross || !self.raum.aus) {
            ui.strong("3D · Messwert und Bezug");
            ui.label(&self.raum.hinweis);
            ui.separator();
        }
        let mut lastbezug = None;
        if let Some(z) = self.raum.auswahl {
            match z {
                Ziel::Anschlussraum(i) => {
                    let vorher = self.raum.kantenblick.clone();
                    let gerechnet = self.platz.raum_im_bild(
                        ui,
                        &s.stand(&self.plan),
                        i,
                        &mut self.raum.kantenblick,
                    );
                    if !gerechnet {
                        self.raum.kantenblick = None;
                    }
                    if let Some(plan) = &mut s.schnitte {
                        if let Some(p) = plan.ebenen.get_mut(i).filter(|p| p.kasten.is_some()) {
                            if vorher != self.raum.kantenblick {
                                if self.raum.kantenblick.is_some() {
                                    if let Ok(r) = p.raum() {
                                        self.raum.anschlussbox(Some(r));
                                    }
                                }
                                self.raum.hinweis.clear();
                                ui.ctx().request_repaint();
                            }
                            ui.horizontal_wrapped(|ui|{
                                if let Ok(r)=p.raum(){
                                    if ui.button("Ausschnitt einpassen").on_hover_text("Zeigt alle angrenzenden Teile. Geschossfilter und andere Ausblendungen im 3D-Bild werden aufgehoben.").clicked(){
                                        self.raum.anschlussbox(Some(r));
                                    }
                                }
                                if ui.button("Ganzes Modell").clicked(){self.raum.anschlussbox(None);}
                            });
                            eframe::egui::CollapsingHeader::new("Kontrollraum ändern").id_salt(("Anschlussraum",i))
                            .default_open(!gerechnet).show(ui,|ui|{
                                ui.small("Neue Lage und Abmessungen vor der nächsten Rechnung bestätigen.");
                                let vorher=p.name.clone();
                                ui.text_edit_singleline(&mut p.name);
                                if vorher!=p.name{
                                    for v in &mut s.verdichtung{
                                        if v.raumzugabe_m.is_some() && v.id==vorher {v.id=p.name.clone();}
                                    }
                                }
                                crate::bauwerkslauf::schnitte::raum::raum_eingabe(ui,p,&plan.linien);
                                if let Some(v)=s.verdichtung.iter_mut().find(|v|v.raumzugabe_m.is_some()&&v.id==p.name){
                                    ui.strong("Gesamten Anschlussraum verdichten");
                                    ui.horizontal_wrapped(|ui|{
                                        ui.label("Halbierungen");
                                        ui.add(egui::DragValue::new(&mut v.stufen).range(0..=4));
                                        ui.label("Zusätzlich im Kontrollnetz");
                                        ui.add(egui::DragValue::new(&mut v.zusaetzlich).range(0..=4u8.saturating_sub(v.stufen)));
                                        ui.label("Zugabe je Seite");
                                        ui.add(egui::DragValue::new(v.raumzugabe_m.as_mut().unwrap()).range(0.0..=500.).speed(0.01).suffix(" m"));
                                    });
                                    ui.small("Die Verdichtung folgt dem Raum. Im Netz zeigt Türkis die Zugabe und Orange den unveränderten Freischnitt. Überlappungen zählen einmal pro Stufe.");
                                    if s.kontrollnetz.is_none(){ui.small("Kontrollnetz unter Netz und Lauf einschalten.");}
                                    if ui.button("Raumverdichtung entfernen").clicked(){s.verdichtung.retain(|v| v.raumzugabe_m.is_none() || v.id!=p.name);}
                                }else if ui.add_enabled(s.verdichtung.len()<256&&p.raum().is_ok(),egui::Button::new("Alle Schalen im Raum verdichten")).on_hover_text("Eine Halbierung im Raum, bei aktivem Kontrollnetz eine weitere dort. Stufen und Zugabe vor dem Lauf prüfen.").clicked(){
                                    s.verdichtung.push(crate::netzpruefung::lokal::Bereich::fuer_raum(&p.name,s.kontrollnetz.is_some()));
                                }
                            });
                        }
                    }
                }
                Ziel::Schnitt(i, j) => {
                    let mut abschnitt = j;
                    if let Some(l) = s.schnitte.as_ref().and_then(|p| p.linien.get(i)) {
                        let anzahl = l.stationen_m.len() + 1;
                        abschnitt = abschnitt.min(anzahl - 1);
                        if anzahl > 1 {
                            ui.horizontal_wrapped(|ui| {
                                if ui
                                    .add_enabled(abschnitt > 0, Button::new("◀"))
                                    .on_hover_text("Vorheriger Messabschnitt")
                                    .clicked()
                                {
                                    abschnitt -= 1;
                                }
                                ComboBox::from_id_salt(("Abschnitt", i))
                                    .selected_text(format!(
                                        "Abschnitt {} / {}",
                                        abschnitt + 1,
                                        anzahl
                                    ))
                                    .width(144.)
                                    .show_ui(ui, |ui| {
                                        let l_m = crate::fem::norm(crate::system::minus(l.b, l.a));
                                        let x = |k: usize| {
                                            if k == 0 {
                                                0.
                                            } else {
                                                l.stationen_m.get(k - 1).copied().unwrap_or(l_m)
                                            }
                                        };
                                        for v in 0..anzahl {
                                            ui.selectable_value(
                                                &mut abschnitt,
                                                v,
                                                format!(
                                                    "{} · {:.3} bis {:.3} m",
                                                    v + 1,
                                                    x(v),
                                                    x(v + 1)
                                                ),
                                            );
                                        }
                                    });
                                if ui
                                    .add_enabled(abschnitt + 1 < anzahl, Button::new("▶"))
                                    .on_hover_text("Nächster Messabschnitt")
                                    .clicked()
                                {
                                    abschnitt += 1;
                                }
                            });
                        }
                        if abschnitt != j {
                            self.raum.auswahl = Some(Ziel::Schnitt(i, abschnitt));
                        }
                    }
                    self.platz
                        .schnitt_im_bild(ui, &s.stand(&self.plan), i, abschnitt);
                    if let Some(l) = s.schnitte.as_mut().and_then(|p| p.linien.get_mut(i)) {
                        ui.push_id(("Messabschnitt",i),|ui|{
                            ui.collapsing("Schnittlinie und Streifen ändern",|ui|{
                                ui.small("Änderungen verwerfen den bisherigen Rechenstand und erfordern eine neue Bestätigung.");
                                ui.text_edit_singleline(&mut l.name);
                                ui.label("A · m");koordinaten(ui,&mut l.a);
                                ui.label("B · m");koordinaten(ui,&mut l.b);
                                ui.horizontal_wrapped(|ui|{
                                    ui.selectable_value(&mut l.positive_seite,true,"Feldseite +");
                                    ui.selectable_value(&mut l.positive_seite,false,"Feldseite −");
                                });
                                for (wert,text) in l.band.iter_mut().zip(["−n","+n"]){
                                    ui.horizontal_wrapped(|ui|{ui.label(format!("Streifen {text}"));ui.add(DragValue::new(wert).speed(0.005).suffix(" m"));});
                                }
                                if s.schubkontrolle || s.innenrotation || !l.stationen_m.is_empty(){l.stationen_eingabe(ui);}
                                ui.checkbox(&mut l.netzkante,"Netzkante erzeugen");
                                ui.checkbox(&mut l.anschluss,"Anschluss am Außenrand auswerten");
                            });
                        });
                    }
                }
                Ziel::Lager(_) | Ziel::Linie(_) | Ziel::Polster(_) | Ziel::Arm(_) => {
                    if crate::raum::lagereditor(ui, z, s) {
                        self.raum.auswahl = None;
                        self.raum.hinweis.clear();
                    }
                }
                Ziel::Last(j) => {
                    if let Some(l) = s.lasten.get_mut(j) {
                        ui.strong(format!("{} · {}", l.fall, l.id));
                        if let Some(q) = &l.raum {
                            ui.label(q.anzeige(&l.fall));
                            ui.label(&q.rechnung);
                            ui.small(&q.quelle);
                            if ui.button("Im Lastmanager bearbeiten").clicked() {
                                lastbezug = Some(q.index);
                            }
                        } else if l.modell.is_none() && !l.eigengewicht && !l.thermisch {
                            ui.label(format!(
                                "{} · {}",
                                if l.lokal { "Lokal" } else { "Global" },
                                if l.punkt.is_some() {
                                    "kN"
                                } else if l.linie.is_some()
                                    || s.teile.iter().any(|t| t.id == l.id && !t.flaeche)
                                {
                                    "kN/m"
                                } else {
                                    "kN/m²"
                                }
                            ));
                            ui.horizontal_wrapped(|ui| {
                                ui.label("Fall");
                                ui.add(TextEdit::singleline(&mut l.fall).desired_width(91.));
                                ui.checkbox(&mut l.lokal, "Lokal");
                            });
                            koordinaten(ui, &mut l.v);
                            if l.punkt.is_some() && !l.manuelles_gewicht {
                                let mut m = l.moment.is_some();
                                if ui.checkbox(&mut m, "Einzelmoment").changed() {
                                    l.moment = m.then_some([0.; 3]);
                                }
                            }
                            if let Some(m) = &mut l.moment {
                                ui.label("Moment · kNm");
                                koordinaten(ui, m)
                            }
                            if let Some(v) = &mut l.linie {
                                ui.label("Beginn · m");
                                koordinaten(ui, &mut v.a);
                                ui.label("Ende · m");
                                koordinaten(ui, &mut v.b);
                                ui.add(
                                    DragValue::new(&mut v.faktor_b)
                                        .speed(0.01)
                                        .prefix("Faktor B "),
                                );
                            }
                            if let Some(q) = &mut l.punkt {
                                ui.label("Angriff · m");
                                koordinaten(ui, q);
                            }
                        } else {
                            ui.label("Über die Lasteneingabe ändern.");
                        }
                    }
                    self.raum.lastwerkzeuge(ui, s, j, &mut self.wahl);
                }
            }
            if ui.small_button("Markierung lösen").clicked() {
                self.raum.auswahl = None;
            }
            ui.separator();
        }
        if let Some(t) = s
            .teile
            .iter_mut()
            .find(|t| self.wahl.as_ref() == Some(&t.id))
        {
            if !t.gesperrt && t.planpunkt.is_some() {
                ui.small("An PLAN-Punkt gebunden");
            }
            if t.planpunkt.is_none()
                && t.bogen.is_none()
                && (t.punkte.is_some() || !t.kontur.is_empty())
            {
                ui.push_id(("3d-ort", &t.id), |ui| {
                    ui.collapsing("Geometrie · XYZ in m", |ui| {
                        if let Some([a, b]) = &mut t.punkte {
                            ui.label("A");
                            koordinaten(ui, a);
                            ui.label("B");
                            koordinaten(ui, b);
                        }
                        for (i, p) in t.kontur.iter_mut().enumerate() {
                            ui.label(format!("Ecke {}", i + 1));
                            koordinaten(ui, p);
                        }
                        for (i, loch) in t.loecher.iter_mut().enumerate() {
                            ui.push_id(("rechteck", i), |ui| {
                                ui.label(format!("Rechtecköffnung {}", i + 1));
                                for p in loch {
                                    koordinaten(ui, p)
                                }
                            });
                        }
                        for (i, ring) in t.aussparungen.iter_mut().enumerate() {
                            ui.push_id(("öffnung", i), |ui| {
                                ui.collapsing(
                                    format!("Öffnung {} · {} Ecken", i + 1, ring.len()),
                                    |ui| {
                                        for p in ring {
                                            koordinaten(ui, p)
                                        }
                                    },
                                );
                            });
                        }
                        if let Some(p) = &mut t.versatz {
                            ui.label("Versatz");
                            koordinaten(ui, p);
                        }
                    });
                });
            }
            if t.flaeche
                && t.rolle == crate::bilanz::Rolle::Tragend
                && (t.bettung.is_some()
                    || t.bogen.is_none()
                        && crate::polygon::ringe(t).is_ok_and(|r| {
                            let z = r[0][0][2];
                            r.iter().flatten().all(|q| (q[2] - z).abs() < 1e-7)
                        }))
            {
                ui.push_id(("3d-bettung", t.id.clone()), |ui| {
                    ui.collapsing("Flächenbettung", |ui| crate::bettung::eingabe(ui, t));
                });
            }
            if let Some(t0) = alt.system.teile.iter().find(|a| a.id == t.id) {
                if t0 != t {
                    t.gesperrt = true;
                }
            }
        }
        if let Some(index) = lastbezug {
            self.raum.auswahl = None;
            self.raum.hinweis.clear();
            if let Some(i) = index {
                self.detailsprung(2, i);
            } else {
                self.fach_oeffnen(2);
                self.platz.gewicht();
            }
        }
        if self.stand != alt {
            self.platz.geaendert(&mut self.stand);
            self.raum.auswahl_binden(&self.stand.system, &self.plan);
            if ui.input(|i| i.pointer.any_down())
                && self
                    .historie
                    .last()
                    .is_some_and(|s| s.titel == "3D · Eigenschaften")
                && self.gesichert != alt
            {
                self.wieder.clear()
            } else {
                self.merke(alt, "3D · Eigenschaften");
            }
        }
    }
}
