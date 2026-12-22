//! Fachbereiche im selben Arbeitsfenster. Eine Auswahl, eine Kamera und ein Verlauf.
use super::*;
use crate::{
    module::{Archiv, Eisen, Holz, AUSFUEHRUNG, BEWEHRUNG, DOKU, WERK},
    nachweise::{gruppe, BEREICHE},
    system::R,
};
use bewehrung::Bereich;
struct Werkvorschau {
    alt: Arc<Holz>,
    neu: Arc<Holz>,
    index: usize,
    teil: usize,
    ersetzen: bool,
    id: String,
}
impl Werkvorschau {
    fn neu(
        alt: &Arc<Holz>,
        system: &crate::system::System,
        id: &str,
        p: &holzwerk::Plan,
        gruppe: usize,
        ersetzen: bool,
    ) -> R<Self> {
        let t = crate::module::holzteil(system, id, p)?;
        let mut neu = (**alt).clone();
        neu.daten.platzieren(gruppe, t, ersetzen)?;
        let teil = neu.daten.werk.projekt.gruppen[gruppe]
            .teile
            .iter()
            .position(|t| t.objekt() == Some(id))
            .ok_or("Das neue Werkstück ist nicht zugeordnet.")?;
        Ok(Self {
            alt: alt.clone(),
            neu: Arc::new(neu),
            index: gruppe,
            teil,
            ersetzen,
            id: id.to_owned(),
        })
    }
    fn aktuell(&self, h: &Arc<Holz>, s: &crate::system::System) -> bool {
        let t = self.teil();
        (Arc::ptr_eq(h, &self.alt) || h == &self.alt) && crate::module::werkbezug_ok(t, s)
    }
    fn teil(&self) -> &holzwerk::Teil {
        &self.neu.daten.werk.projekt.gruppen[self.index].teile[self.teil]
    }
}
#[derive(Default)]
pub(super) struct Module {
    letzte: std::collections::BTreeMap<&'static str, usize>,
    eisen: Option<Box<bewehrung::Sicht>>,
    holz: Option<Box<holzwerk::Sicht>>,
    teil: usize,
    tab: Option<usize>,
    sprung: Option<usize>,
    pub(super) werkziel: Option<holzwerk::Auswahl>,
    pub(super) stabziel: Option<(String, Option<usize>)>,
    alt_eisen: Option<Arc<Eisen>>,
    alt_holz: Option<Arc<Holz>>,
    datei: String,
    ausgabe: String,
    ziel: usize,
    status: Option<(String, bool)>,
    vergleich: String,
    begruendung: String,
    abgleich: Option<(Bereich, String)>,
    werkvorschau: Option<Werkvorschau>,
    bildpaket: Option<Box<crate::raum::paket::Vorschau>>,
    bilddatei: String,
    stand: String,
}
impl Module {
    pub(super) fn werk_abbrechen(&mut self) -> bool {
        self.werkvorschau.take().is_some()
    }
    /// Eigener Anzeigestand bis zur ausdrücklichen Übernahme. Änderungen
    /// am Werk oder an der Quelle ziehen die Vorschau sofort zurück.
    pub(super) fn werk_entwurf(&mut self, s: &Stand) -> Option<Stand> {
        let v = self.werkvorschau.as_ref()?;
        if !s.holzwerk.as_ref().is_some_and(|h| v.aktuell(h, &s.system)) {
            self.werkvorschau = None;
            self.status = Some((
                "Projekt geändert. Den Rohteilvergleich bitte neu vorbereiten.".into(),
                true,
            ));
            return None;
        }
        let mut probe = s.clone();
        probe.holzwerk = Some(v.neu.clone());
        Some(probe)
    }
    pub(super) fn neuladen(&mut self) {
        self.eisen = None;
        self.holz = None;
        self.bildpaket = None;
        self.sprung = None;
        self.werkziel = None;
        self.stabziel = None;
        self.tab = None;
        self.status = None;
        self.werkvorschau = None;
        self.alt_eisen = None;
        self.alt_holz = None;
        self.vergleich.clear();
        self.begruendung.clear();
        self.abgleich = None;
    }
    fn abgleichen(&mut self, k: String) {
        if k != self.stand {
            self.neuladen();
            self.stand = k;
        }
    }
    pub(super) fn einstieg(&mut self, s: &Stand, wahl: Option<&str>) {
        if let Some(b) = s.bewehrung.as_ref().and_then(|b| b.daten.einstieg(wahl)) {
            self.teil = Bereich::ALLE
                .iter()
                .position(|v| *v == b)
                .unwrap_or_default();
        }
    }
    pub(super) fn flaechenziel(&mut self) {
        if let Some(i) = Bereich::ALLE.iter().position(|v| *v == Bereich::Flaechen) {
            self.teil = i;
            self.stabziel = None;
        }
    }
    fn bereich(&self) -> Bereich {
        Bereich::ALLE[self.teil.min(Bereich::ALLE.len() - 1)]
    }
    fn melden(&mut self, r: R<String>) {
        self.status = Some(match r {
            Ok(t) => (t, false),
            Err(e) => (e, true),
        })
    }
}
fn pfad(ui: &mut Ui, w: &mut String, lesen: bool, ext: &[&str]) {
    ui.horizontal_wrapped(|ui| {
        ui.add(
            TextEdit::singleline(w)
                .desired_width((ui.available_width() - 133.).clamp(130., 540.))
                .hint_text(if lesen {
                    "Vorhandener Entwurf"
                } else {
                    "Neue Datei"
                }),
        );
        #[cfg(windows)]
        if ui
            .button(if lesen {
                "Datei wählen …"
            } else {
                "Speicherort …"
            })
            .clicked()
        {
            let picker = rfd::FileDialog::new().add_filter("Fachdatei", ext);
            if let Some(file) = if lesen {
                picker.pick_file()
            } else {
                picker.save_file()
            } {
                *w = file.display().to_string()
            }
        }
        #[cfg(not(windows))]
        let _ = ext;
    });
}
fn auswahl(ui: &mut Ui, i: &mut usize) {
    ui.horizontal_wrapped(|ui| {
        for (j, b) in Bereich::ALLE.into_iter().enumerate() {
            ui.selectable_value(i, j, b.titel());
        }
    });
}
impl App {
    pub(super) fn fach_oeffnen(&mut self, id: usize) {
        if self.raum.entwurf.aktiv() {
            self.melden("3D-Eingabe zuerst übernehmen oder mit Esc abbrechen.", true);
            return;
        }
        if self.plan.bezug.beispiel && id > 0 {
            self.melden("P27 ist eine getrennte Rechenprobe. Für die Fachplanung ein eigenes Projekt öffnen.",true);
            return;
        }
        self.module.abgleichen(self.stand.system.stand(&self.plan));
        if id != WERK {
            self.module.werk_abbrechen();
        }
        self.module.letzte.insert(gruppe(id), id);
        self.weg(Seite::Arbeit);
        self.platz.fachseite(id);
        self.rahmen.vorschau = false;
        self.rahmen.agent = false;
        self.raum.aus = false;
        self.module.status = None;
    }
    pub(super) fn detailsprung(&mut self, id: usize, index: usize) {
        if self.raum.entwurf.aktiv() || self.plan.bezug.beispiel {
            return;
        }
        self.fach_oeffnen(id);
        match id {
            BEWEHRUNG => {
                self.module.teil = index;
                self.module.stabziel = self.raum.stabziel();
            }
            WERK => {
                self.module.sprung = Some(index);
                self.module.werkziel = self.raum.werkziel();
                self.module.tab = Some(1);
            }
            _ => self
                .platz
                .anschlussziel(id, index, &self.stand, self.wahl.as_deref()),
        }
    }
    fn zone(&mut self, start: usize) {
        let seite = self
            .module
            .letzte
            .get(gruppe(start))
            .copied()
            .unwrap_or_else(|| {
                let v = crate::nachweise::liste(&self.stand);
                if start != 0 {
                    v.iter()
                        .find(|f| f.gruppe == gruppe(start) && f.aktiv)
                        .map(|f| f.id)
                        .unwrap_or(start)
                } else {
                    0
                }
            });
        self.fach_oeffnen(seite)
    }
    pub(super) fn modulmenue(&mut self, ui: &mut Ui) {
        let titel = if self.seite == Seite::Modell {
            "Modell"
        } else {
            gruppe(self.platz.seite())
        };
        ui.menu_button(bold(format!("{titel}  ⌄"), 13.).color(TEAL), |ui| {
            for &(name, id, _, _) in BEREICHE {
                if ui.selectable_label(titel == name, name).clicked() {
                    self.zone(id);
                    ui.close_menu()
                }
            }
        });
    }
    pub(super) fn kompaktmenue(&mut self, ui: &mut Ui) {
        for (titel, z) in [
            ("Projektstand", Seite::Projekt),
            ("PLAN-Modell", Seite::Modell),
        ] {
            if ui.selectable_label(z == self.seite, titel).clicked() {
                self.weg(z);
                ui.close_menu();
            }
        }
        ui.separator();
        if self.plan.bezug.beispiel {
            if ui
                .selectable_label(self.seite == Seite::Arbeit, "Rechenprobe P27")
                .clicked()
            {
                self.weg(Seite::Arbeit);
                ui.close_menu();
            }
        } else {
            for &(name, id, _, _) in BEREICHE {
                if id == AUSFUEHRUNG {
                    ui.separator();
                }
                let aktiv = self.seite == Seite::Arbeit && gruppe(self.platz.seite()) == name;
                if ui.selectable_label(aktiv, name).clicked() {
                    self.zone(id);
                    ui.close_menu();
                }
            }
        }
        ui.separator();
        for (titel, z) in [("Verlauf", Seite::Verlauf), ("Hilfe", Seite::Hilfe)] {
            if ui.selectable_label(z == self.seite, titel).clicked() {
                self.weg(z);
                ui.close_menu();
            }
        }
    }
    pub(super) fn fachnavigation(&mut self, ui: &mut Ui, text: bool) {
        let titel = |ui: &mut Ui, t: &str| {
            if text {
                ui.horizontal(|ui| {
                    ui.add_space(10.);
                    ui.label(RichText::new(t).font(sem(11.5)).color(QUIET));
                });
            }
        };
        let aktiv = if self.seite == Seite::Arbeit {
            gruppe(self.platz.seite())
        } else {
            ""
        };
        titel(ui, "PROJEKT");
        for (z, id, title, icon) in [
            (Seite::Projekt, "projekt", "Projektstand", 2),
            (Seite::Modell, "modell", "PLAN-Modell", 3),
        ] {
            if self
                .ui
                .destination(
                    ui,
                    crate::design::Link { id, title, icon },
                    z == self.seite,
                    text,
                )
                .clicked()
            {
                self.weg(z)
            }
        }
        ui.add_space(12.);
        titel(ui, "PLANUNG");
        if self.plan.bezug.beispiel {
            if self
                .ui
                .destination(
                    ui,
                    crate::design::Link {
                        id: ID,
                        title: "Rechenprobe P27",
                        icon: SYMBOL,
                    },
                    self.seite == Seite::Arbeit,
                    text,
                )
                .clicked()
            {
                self.weg(Seite::Arbeit)
            }
        } else {
            for &(title, n, id, icon) in BEREICHE {
                if n == AUSFUEHRUNG {
                    ui.add_space(12.);
                    titel(ui, "ERGEBNISSE")
                }
                if self
                    .ui
                    .destination_mit(
                        ui,
                        crate::design::Link { id, title, icon },
                        aktiv == title,
                        text,
                        |p, c, f| super::fachzeichen::zeichnen(id, p, c, f),
                    )
                    .clicked()
                {
                    self.zone(n)
                }
            }
        }
        ui.add_space(12.);
        for (z, id, title, icon) in [
            (Seite::Verlauf, "verlauf", "Verlauf", 13),
            (Seite::Hilfe, "hilfe", "Hilfe", 16),
        ] {
            if self
                .ui
                .destination(
                    ui,
                    crate::design::Link { id, title, icon },
                    z == self.seite,
                    text,
                )
                .clicked()
            {
                self.weg(z)
            }
        }
    }
    pub(super) fn fachmodul(&mut self, ui: &mut Ui) {
        let seite = self.platz.seite();
        self.module.abgleichen(self.stand.system.stand(&self.plan));
        if let Some((t, e)) = &self.module.status {
            ui.colored_label(if *e { RED } else { TEAL }, t);
        }
        if matches!(seite, BEWEHRUNG | WERK) {
            let eisen = seite == BEWEHRUNG;
            if eisen {
                auswahl(ui, &mut self.module.teil);
            }
            self.fachdatei(ui, eisen);
            let r = if eisen {
                self.eisen_ui(ui)
            } else {
                self.holz_ui(ui)
            };
            if let Err(e) = r {
                ui.colored_label(RED, e);
            }
        } else if seite == AUSFUEHRUNG {
            self.plaene_ui(ui)
        } else if seite == DOKU {
            self.doku_ui(ui)
        }
    }
    fn fachdatei(&mut self, ui: &mut Ui, eisen: bool) {
        let leer = if eisen {
            self.stand.bewehrung.is_none()
        } else {
            self.stand.holzwerk.is_none()
        };
        let fach = if eisen {
            "Bewehrung"
        } else {
            "Holzwerkplanung"
        };
        if leer {
            ui.horizontal_wrapped(|ui| {
                if ui.button(format!("{fach} im Projekt anlegen")).clicked() {
                    let r = self.einbinden(eisen, None);
                    self.module.melden(r)
                }
                ui.label(txt("Alle Eingaben werden im Tragwerksentwurf gespeichert."));
            });
        }
        ui.push_id(fach,|ui|{
            ui.collapsing("Bisherige Entwürfe und Datenaustausch",|ui|{
                ui.label(txt("Ein vorhandener Entwurf muss zur geöffneten Revision passen. Eigenständige Altprojekte lassen sich in ein lokales Tragwerk einbetten."));
                pfad(ui,&mut self.module.datei,true,&["json"]);
                ui.horizontal_wrapped(|ui|{
                    if ui.button("Entwurf prüfen").clicked(){
                        let pfad=PathBuf::from(self.module.datei.trim().trim_matches('"'));
                        let r=self.einbinden(eisen,Some(&pfad));
                        self.module.melden(r);
                    }
                    if !leer{ui.menu_button("Ablösen …",|ui|{
                        if ui.button("Im Archiv behalten und Arbeitsbereich leeren").clicked(){
                            self.archivieren(eisen);
                            ui.close_menu()
                        }
                    });}
                });
                if !leer{
                    ui.label(txt("Kopie im bisherigen Austauschformat"));
                    if !eisen{ui.small("Die Kopie enthält keine STRUCT-Achsbindung. Betroffene Einbaulagen und Bearbeitungen müssen dort neu bestätigt werden. Der gemeinsame Entwurf behält seine Bezüge.");}
                    pfad(ui,&mut self.module.ausgabe,false,&["json"]);
                    if ui.button("Kopie als Entwurf speichern").clicked(){
                        let r=self.kopie(eisen);
                        self.module.melden(r);
                    }
                }
            });
        });
        let info = if eisen {
            self.module
                .alt_eisen
                .as_ref()
                .map(|x| format!("{} Bewehrungszuordnungen", x.daten.anzahl()))
        } else {
            self.module.alt_holz.as_ref().map(|x| {
                format!(
                    "{} Teile in {} Baugruppen",
                    x.daten.anzahl(),
                    x.daten.werk.projekt.gruppen.len()
                )
            })
        };
        if let Some(info) = info {
            ui.horizontal_wrapped(|ui| {
                ui.label(bold(&info, 14.));
                ui.label(txt(if leer {
                    "Als lokalen Entwurf übernehmen?"
                } else {
                    "Der bisherige Entwurf bleibt im Archiv."
                }));
                if ui.button("Übernehmen").clicked() {
                    self.uebernehmen(eisen)
                }
                if ui.button("Abbrechen").clicked() {
                    self.module.alt_eisen = None;
                    self.module.alt_holz = None;
                }
            });
        }
    }
    fn archivieren(&mut self, eisen: bool) {
        if eisen {
            if let Some(b) = self.stand.bewehrung.take() {
                self.stand.facharchiv.push(Archiv::Bewehrung(b))
            }
            self.module.eisen = None;
        } else {
            if let Some(h) = self.stand.holzwerk.take() {
                self.stand.facharchiv.push(Archiv::Holzwerk(h))
            }
            self.module.holz = None;
            self.module.werkvorschau = None;
        }
    }
    fn uebernehmen(&mut self, eisen: bool) {
        self.archivieren(eisen);
        if eisen {
            self.stand.bewehrung = self.module.alt_eisen.take();
            self.module.einstieg(&self.stand, self.wahl.as_deref());
        } else {
            self.stand.holzwerk = self.module.alt_holz.take()
        }
        self.module.status = None;
        self.module.datei.clear();
        self.raum.einpassen();
    }
    fn einbinden(&mut self, eisen: bool, path: Option<&Path>) -> R<String> {
        self.module.alt_eisen = None;
        self.module.alt_holz = None;
        if eisen {
            self.module.alt_eisen = Some(Arc::new(Eisen::anlegen(&self.plan, &self.stand, path)?));
        } else {
            self.module.alt_holz = Some(Arc::new(Holz::anlegen(
                &self.plan,
                &self.stand.system,
                path,
            )?));
        }
        if path.is_none() {
            self.uebernehmen(eisen);
            Ok("Der Fachentwurf gehört jetzt zum Projekt.".into())
        } else {
            Ok("Quelle gelesen. Vorschau vor Übernahme prüfen.".into())
        }
    }
    fn kopie(&self, eisen: bool) -> R<String> {
        self.plan.aktuell()?;
        let path = Path::new(self.module.ausgabe.trim());
        if eisen {
            let b = self
                .stand
                .bewehrung
                .as_ref()
                .ok_or("Kein Bewehrungsentwurf.")?;
            if self.plan.lokal() && b.eigen.is_none() {
                return Err("Lokale Tragwerksachsen sind im gemeinsamen Entwurf gebunden. Mit Strg+S sichern.".into());
            }
            bewehrung::speichern(path, &b.plan(&self.plan)?, &b.daten)?;
        } else {
            let h = self.stand.holzwerk.as_ref().ok_or("Keine Werkplanung.")?;
            let (kopie, abgeloest) = h.daten.austausch();
            holzwerk::speichern(path, &h.plan(&self.plan)?, &kopie)?;
            if abgeloest {
                return Ok(
                    "Werkentwurf ohne STRUCT-Bindung gespeichert. Lage in der Kopie erneut prüfen."
                        .into(),
                );
            }
        }
        Ok(format!(
            "Kopie gespeichert und wieder eingelesen · {}",
            path.display()
        ))
    }

    fn eisen_ui(&mut self, ui: &mut Ui) -> R<()> {
        let Some(b) = &self.stand.bewehrung else {
            return Ok(());
        };
        let bereich = self.module.bereich();
        if self.module.eisen.is_none() {
            self.module.eisen = Some(Box::new(bewehrung::Sicht::neu(b.plan(&self.plan)?)))
        }
        let bemessung = Eisen::basis(&self.stand, bereich);
        let neu = b.verschieden(&self.stand, bereich);
        let lauf_ok = b.aktuell(&self.stand.system, &self.plan, bereich);
        let aktuell = lauf_ok && !neu;
        let mut abgleichen = false;
        let anzahl = b.daten.laeufe(bereich).len();
        let gerechnet = self.platz.aktueller_lauf(&self.stand, &self.plan);
        let mut vorschau = false;
        if b.eigen.is_none() {
            if neu {
                ui.colored_label(RED,"Bemessung seit der Detailzuordnung geändert. Ausgabe gesperrt. Aktuellen Gesamtbericht zum Vergleichen heranziehen.");
                if let Some(a) = b.abgleich.get(bereich.titel()) {
                    ui.label(txt(format!("Bisher · {} · {}", a.anlass, a.fachstand)));
                }
                ui.label(txt(format!("Jetzt · {bemessung}")));
                if lauf_ok
                    && gerechnet
                    && self.module.abgleich.as_ref() == Some(&(bereich, bemessung.clone()))
                {
                    ui.label("Die Detaildaten und den aktuellen Bericht vergleichen. Geänderte Werte im Werkzeug neu zuordnen. Begründung für die weitere Verwendung eingeben.");
                    ui.add(
                        TextEdit::singleline(&mut self.module.begruendung)
                            .char_limit(950)
                            .desired_width(f32::INFINITY)
                            .hint_text("Geprüfte Angaben, Abweichungen und Bearbeiter"),
                    );
                    abgleichen = ui
                        .add_enabled(
                            self.module.begruendung.trim().chars().count() >= 10,
                            Button::new("Fachvergleich dokumentieren"),
                        )
                        .clicked();
                }
            }
            if bereich == Bereich::Flaechen {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Fläche im Gesamtmodell");
                    ComboBox::from_id_salt("detail_flaeche")
                        .width(ui.available_width().clamp(112., 350.))
                        .selected_text(self.wahl.as_deref().unwrap_or("Alle berechneten Flächen"))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.wahl, None, "Alle berechneten Flächen");
                            for t in
                                self.stand.system.teile.iter().filter(|t| {
                                    t.flaeche && t.rolle == crate::bilanz::Rolle::Tragend
                                })
                            {
                                ui.selectable_value(
                                    &mut self.wahl,
                                    Some(t.id.clone()),
                                    format!("{} · {} · {}", t.geschoss, t.id, t.material),
                                );
                            }
                        });
                });
                ui.small("Der Auszug enthält alle STR- und GZG-Kombinationen der gewählten Fläche aus dem gekoppelten Gebäudelauf.");
            }
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(gerechnet, Button::new("Gesamtberechnung zuordnen …"))
                    .on_hover_text("Vorschau der gleichzeitigen Schnittgrößen und Lastfälle")
                    .clicked()
                {
                    vorschau = true
                }
                if !gerechnet && ui.button("Zum FEM-Lauf").clicked() {
                    self.fach_oeffnen(3)
                }
                if anzahl > 0 && (!neu || !lauf_ok) {
                    ui.colored_label(
                        if aktuell { TEAL } else { RED },
                        if aktuell {
                            if anzahl == 1 {
                                "1 Bezug zum bestätigten Modell".into()
                            } else {
                                format!("{anzahl} Bezüge zum bestätigten Modell")
                            }
                        } else {
                            "Veraltete Schnittgrößen · Ausgabe gesperrt".into()
                        },
                    );
                }
            });
        } else {
            ui.label(txt("Eigenständige Altvorgabe · ohne Kopplung an die FEM."));
        }
        let daten = if vorschau {
            Some(if bereich == bewehrung::Bereich::Flaechen {
                self.platz
                    .schalenlauf(&self.stand, &self.plan, self.wahl.as_deref())?
            } else {
                self.platz.fachlauf(&self.stand, &self.plan)?
            })
        } else {
            None
        };
        let x = Arc::make_mut(self.stand.bewehrung.as_mut().unwrap());
        if let Some((modell, daten)) = daten {
            let mut probe = x.clone();
            probe.neuere_achsen(&self.stand.system);
            let mut ansicht = Box::new(bewehrung::Sicht::neu(probe.plan(&self.plan)?));
            ansicht.vorschau(
                bereich,
                &daten,
                &modell,
                self.wahl.as_deref(),
                &mut probe.daten,
            )?;
            *x = probe;
            self.module.abgleich = Some((bereich, bemessung.clone()));
            self.module.begruendung.clear();
            self.module.eisen = Some(ansicht);
            self.module.status = Some((
                "FEM-Vorschau · Zuordnungen prüfen und im jeweiligen Werkzeug übernehmen.".into(),
                false,
            ));
        }
        let sicht = self.module.eisen.as_mut().unwrap();
        if let Some((id, i)) = self.module.stabziel.take() {
            sicht.detail(id, i)
        }
        sicht.sperre(!aktuell);
        let neu = sicht.zeigen(ui, bereich, &mut x.daten, self.wahl.as_deref());
        if x.daten.laeufe(bereich).is_empty() {
            x.abgleich.remove(bereich.titel());
        } else if anzahl == 0 || abgleichen {
            let anlass = if abgleichen {
                self.module.abgleich = None;
                std::mem::take(&mut self.module.begruendung)
            } else {
                "Stand bei der ersten Laufzuordnung".to_owned()
            };
            x.abgleich.insert(
                bereich.titel().to_owned(),
                crate::module::Abgleich {
                    fachstand: bemessung,
                    anlass,
                },
            );
        }
        if let Some(id) = neu {
            self.zu_bauteil(id)
        }
        Ok(())
    }
    fn zu_bauteil(&mut self, id: String) {
        if self.plan.index(&id).is_some() || self.stand.system.teile.iter().any(|t| t.id == id) {
            self.wahl = Some(id.clone());
            self.raum.finden(&id, &self.stand.system, false);
        }
    }
    fn holz_ui(&mut self, ui: &mut Ui) -> R<()> {
        let Some(h) = &mut self.stand.holzwerk else {
            return Ok(());
        };
        if self.module.holz.is_none() {
            self.module.holz = Some(Box::new(holzwerk::Sicht::neu(h.plan(&self.plan)?)))
        }
        let sicht = self.module.holz.as_mut().unwrap();
        if let Some(i) = self.module.sprung.take() {
            if let Some(ziel) = self.module.werkziel.take() {
                sicht.detail(i, ziel, self.wahl.as_deref())
            } else {
                sicht.waehlen(i)
            }
        }
        if let Some(i) = self.module.tab.take() {
            sicht.tab(i)
        }
        let alt = h.konflikte(&self.stand.system);
        for e in &alt {
            ui.colored_label(RED, e);
        }
        let g = sicht
            .gruppe()
            .min(h.daten.werk.projekt.gruppen.len().saturating_sub(1));
        if self.module.werkvorschau.is_none() {
            if let Some(id) = self.wahl.as_deref() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(bold(id, 13.));
                    let vorhanden = h
                        .daten
                        .werk
                        .projekt
                        .gruppen
                        .get(g)
                        .is_some_and(|g| g.teile.iter().any(|t| t.objekt() == Some(id)));
                    let platte = self
                        .stand
                        .system
                        .teile
                        .iter()
                        .any(|t| t.id == id && t.flaeche);
                    if ui
                        .button(if vorhanden {
                            "Rohteil abgleichen …"
                        } else if platte {
                            "Fläche als Holztafel …"
                        } else {
                            "Stab als Holzrohteil …"
                        })
                        .clicked()
                    {
                        self.plan
                            .aktuell()
                            .and_then(|_| {
                                Werkvorschau::neu(
                                    h,
                                    &self.stand.system,
                                    id,
                                    sicht.plan(),
                                    g,
                                    vorhanden,
                                )
                            })
                            .map(|w| {
                                self.module.status = None;
                                self.module.werkvorschau = Some(w);
                                self.raum.werk_fokussieren(g, id, &self.stand.system);
                                ui.ctx().request_repaint();
                            })
                            .unwrap_or_else(|e| self.module.status = Some((e, true)));
                    }
                });
            }
        }
        if let Some(probe) = self.module.werkvorschau.as_ref() {
            let t = probe.teil();
            ui.label(bold(
                format!("3D-Vorschau · {} · Baugruppe {}", probe.id, probe.index + 1),
                14.,
            ));
            ui.label(format!(
                "{:.1} × {:.1} × {:.1} mm · {} · {} Bohrungen · {} Abträge",
                t.mass[0],
                t.mass[1],
                t.mass[2],
                if t.material.is_empty() {
                    "Material offen"
                } else {
                    t.material.as_str()
                },
                t.bohrungen.len(),
                t.form.abtrag.len()
            ));
            if t.ist_platte() {
                ui.label(txt(format!("{} Ecken. X durch die Dicke, Y und Z in der Plattenebene. Die Tragwerksfläche liegt mittig. Das Rohteil umfasst die gesamte Dicke. Aufbau, Faser und Zuschnitt prüfen.",t.form.yz.len())));
                if probe.ersetzen {
                    ui.colored_label(WARNUNG,"Die neue Plattenkontur ersetzt das Profil, die Stirnschnitte und die Ausschnitte. Der bisherige Zuschnitt bleibt im Vergleichsstand. Unveränderte Öffnungen behalten ihre Werkzeugvorgaben.");
                }
            } else {
                ui.label(txt("Die Stabachse verläuft mittig. Faser, Einbaulage, Endzuschnitt und Bearbeitungen prüfen."));
            }
            if probe.ersetzen {
                ui.label(txt("Lokale Bohrungen und Aufspannungen bleiben erhalten. Nach der Änderung erneut prüfen. Die Lagebestätigung wird zurückgenommen."));
            }
            let passt = probe.aktuell(h, &self.stand.system);
            if !passt {
                ui.colored_label(RED,"Werkplanung oder Bezugsgeometrie geändert. Vorschau verwerfen und neu vergleichen.");
            }
            if !t.form_ok() {
                ui.colored_label(RED,"Die bisherigen Bearbeitungen passen nicht zu den Rohmaßen. Zuerst den Zuschnitt korrigieren.");
            }
            let einsetzen = ui
                .add_enabled(
                    passt && t.form_ok(),
                    Button::new(if probe.ersetzen {
                        "Vergleichsstand sichern und Rohteil aktualisieren"
                    } else {
                        "Rohteil einfügen"
                    }),
                )
                .clicked();
            if einsetzen {
                self.plan.aktuell()?;
                *h = probe.neu.clone();
                sicht.detail(
                    probe.index,
                    holzwerk::Auswahl::Teil(probe.teil),
                    Some(&probe.id),
                );
                sicht.tab(1);
                self.wahl = Some(probe.id.clone());
                self.module.werkvorschau = None;
                ui.ctx().request_repaint();
            } else if ui.button("Vorschau verwerfen").clicked() {
                self.module.werkvorschau = None;
                ui.ctx().request_repaint();
            }
            return Ok(());
        }
        let werk = &mut Arc::make_mut(h).daten;
        let neu = sicht.zeigen(ui, werk, self.wahl.as_deref(), alt.is_empty());
        if let Some(id) = neu {
            self.zu_bauteil(id)
        }
        Ok(())
    }
    fn plaene_ui(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            for (i, t) in ["Bewehrung", "Holz und Abbund", "Tragwerksliste"]
                .iter()
                .enumerate()
            {
                ui.selectable_value(&mut self.module.ziel, i, *t);
            }
        });
        match self.module.ziel {
            0 => {
                auswahl(ui, &mut self.module.teil);
                let b = self.module.bereich();
                if ui.button("Bewehrung bearbeiten").clicked() {
                    self.fach_oeffnen(BEWEHRUNG)
                }
                if let Some(akte) = self.stand.bewehrung.as_ref() {
                    let ext: &[&str] = if b == Bereich::Traeger {
                        &["html", "csv"]
                    } else {
                        &["html", "csv", "json", "dxf"]
                    };
                    ui.label(txt(
                        "Ausgabe mit den Prüfungen und Dateiformaten des gewählten Fachbereichs.",
                    ));
                    pfad(ui, &mut self.module.ausgabe, false, ext);
                    let ok = akte.passt_zu(&self.stand, &self.plan, b);
                    if !ok {
                        ui.colored_label(RED, "Bezug zum FEM-Lauf erneuern.");
                    }
                    if b == Bereich::Flaechen
                        && akte.daten.anschluesse() > 0
                        && ui
                            .add_enabled(ok, Button::new("Plattenanschlüsse ausgeben"))
                            .clicked()
                    {
                        let path = Path::new(self.module.ausgabe.trim());
                        let r = akte
                            .plan(&self.plan)
                            .and_then(|p| akte.daten.anschlussplan(&p, path));
                        self.module.melden(
                            r.map(|_| format!("Anschlüsse gespeichert · {}", path.display())),
                        );
                    }
                    if ui
                        .add_enabled(ok, Button::new("Plan oder Liste erstellen"))
                        .clicked()
                    {
                        let path = Path::new(self.module.ausgabe.trim());
                        let r = akte
                            .plan(&self.plan)
                            .and_then(|p| akte.daten.plan_ausgeben(&p, b, path));
                        self.module
                            .melden(r.map(|_| format!("Ausgabe erstellt · {}", path.display())));
                    }
                } else {
                    ui.label("Bewehrungsentwurf fehlt.");
                }
            }
            1 => {
                if let Some(h) = self.stand.holzwerk.as_ref() {
                    ui.label(format!(
                        "{} Baugruppen · {} Teile",
                        h.daten.werk.projekt.gruppen.len(),
                        h.daten.anzahl()
                    ));
                    for g in &h.daten.werk.projekt.gruppen {
                        ui.label(format!(
                            "{} · {} Stifte · {} Bohrungen",
                            g.id,
                            g.stifte.len(),
                            g.teile.iter().map(|t| t.bohrungen.len()).sum::<usize>()
                        ));
                    }
                }
                if ui
                    .button("Werkplanung und Maschinenprüfung öffnen")
                    .clicked()
                {
                    self.module.tab = Some(4);
                    self.fach_oeffnen(WERK)
                }
            }
            _ => {
                ui.label(txt("Stabachsen, Querschnitte, Materialien und Flächen aus allen Geschossen. Kein Fertigungszuschnitt."));
                pfad(ui, &mut self.module.ausgabe, false, &["csv"]);
                if ui.button("Bauteilliste als CSV schreiben").clicked() {
                    let r = crate::module::bauteilliste(
                        &self.plan,
                        &self.stand,
                        Path::new(self.module.ausgabe.trim()),
                    );
                    self.module.melden(
                        r.map(|_| "Bauteilliste geschrieben und wieder eingelesen.".into()),
                    );
                }
                let mut w = None;
                for t in &self.stand.system.teile {
                    if ui
                        .selectable_label(
                            Some(&t.id) == self.wahl.as_ref(),
                            format!("{} · {} · {} · {:?}", t.id, t.geschoss, t.material, t.rolle),
                        )
                        .clicked()
                    {
                        w = Some(t.id.clone())
                    }
                }
                if let Some(id) = w {
                    self.zu_bauteil(id)
                }
            }
        }
    }
    fn doku_ui(&mut self, ui: &mut Ui) {
        let key = self.stand.system.stand(&self.plan);
        ui.label(bold(self.projekttext(), 16.));
        ui.label(txt(format!("Berechnungsstand · {key}")));
        let ok = self.platz.aktueller_lauf(&self.stand, &self.plan);
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(if ok {
                    "Ergebnisse und Prüfung"
                } else {
                    "Netz und Gesamtberechnung"
                })
                .clicked()
            {
                self.fach_oeffnen(if ok { 4 } else { 3 })
            }
            if ui.button("Pläne und Stücklisten").clicked() {
                self.fach_oeffnen(AUSFUEHRUNG)
            }
        });
        if ok {
            pfad(ui, &mut self.module.ausgabe, false, &["html", "json"]);
            if ui.button("Berechnungsbericht erstellen").clicked() {
                let r = self
                    .platz
                    .lokaler_bericht(&self.plan, &self.stand, &self.module.ausgabe);
                self.module
                    .melden(r.map(|_| "Prüfbericht gespeichert.".into()))
            }
        }
        ui.separator();
        ui.label(bold("3D-Modell für weitere Fachbereiche", 15.));
        ui.label(txt("Alle darstellbaren Bauteile der Montageansicht in Metern. Die Auswahl der Ebenen gilt für die Vorschau. Die lokale Datei enthält alle Ebenen, Objektkennungen und Bezüge. Keine Freigabe."));
        if ui
            .button(if self.module.bildpaket.is_some() {
                "3D-Vorschau aktualisieren"
            } else {
                "3D-Vorschau erstellen"
            })
            .clicked()
        {
            self.module.bildpaket = None;
            match crate::raum::paket::Vorschau::neu(&self.plan, &self.stand) {
                Ok(x) => self.module.bildpaket = Some(Box::new(x)),
                Err(e) => self.module.melden(Err(e)),
            }
        }
        let mut ende = false;
        if let Some(b) = self.module.bildpaket.as_mut() {
            let sprung = b.zeigen(ui, &self.plan, &self.stand, self.wahl.as_deref());
            for e in &b.offen {
                ui.colored_label(RED, e);
            }
            if let Err(e) = &sprung {
                ui.colored_label(RED, e);
            }
            pfad(ui, &mut self.module.bilddatei, false, &["json"]);
            let mut r = None;
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        sprung.is_ok() && b.offen.is_empty(),
                        Button::new("3D-Paket speichern"),
                    )
                    .clicked()
                {
                    r = Some(b.schreiben(
                        Path::new(self.module.bilddatei.trim()),
                        &self.plan,
                        &self.stand,
                    ))
                }
                ende = ui.button("Vorschau schließen").clicked()
            });
            if let Some(r) = r {
                self.module
                    .melden(r.map(|_| "3D-Paket geschrieben und wieder eingelesen.".into()))
            }
            if let Ok(Some(id)) = sprung {
                self.zu_bauteil(id)
            }
        }
        if ende {
            self.module.bildpaket = None;
        }
        ui.separator();
        ui.label(bold("Bearbeitete Fachgebiete", 15.));
        for z in crate::nachweise::liste(&self.stand)
            .into_iter()
            .filter(|z| z.aktiv)
        {
            if ui.link(format!("{} · {}", z.gruppe, z.name)).clicked() {
                self.fach_oeffnen(z.id)
            }
        }
        if self.stand.facharchiv.is_empty() {
            return;
        }
        ui.separator();
        ui.label(bold("Archivierte Fachentwürfe", 15.));
        ui.label(txt("Nur Entwürfe derselben Projektquelle lassen sich unmittelbar wiederherstellen. Bei einer neuen Revision zuerst die Zuordnung prüfen."));
        let mut aktion = None;
        for (i, a) in self.stand.facharchiv.iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{} · {}", a.quelle().revision, a.titel()));
                if a.quelle() == &self.plan.bezug {
                    if ui.button("Als Vorschau öffnen").clicked() {
                        aktion = Some(i)
                    }
                } else if ui.button("Abgleich vorbereiten").clicked() {
                    aktion = Some(i)
                }
            });
        }
        if let Some(i) = aktion {
            if let Err(e) = self.archiv_pruefen(i) {
                self.module.melden(Err(e))
            }
        }
    }

    fn archiv_pruefen(&mut self, i: usize) -> R<()> {
        let a = self
            .stand
            .facharchiv
            .get(i)
            .ok_or("Archivstand fehlt.")?
            .clone();
        let aktuell = a.quelle() == &self.plan.bezug;
        if a.quelle().projekt_id != self.plan.bezug.projekt_id {
            return Err("Projektkennung weicht ab.".into());
        }
        let mut offen = Vec::new();
        let zeige = match a {
            Archiv::Holzwerk(h) => {
                let mut neu = (*h).clone();
                if !aktuell {
                    neu.quelle = self.plan.bezug.clone();
                    neu.daten = h.daten.revision(&neu.plan(&self.plan)?)?;
                    offen.push(
                        "PLAN-Bezug erneuert. Lage, Bohrungen und Aufspannungen prüfen."
                            .to_string(),
                    );
                }
                neu.daten.pruefen(&neu.plan(&self.plan)?)?;
                self.module.alt_holz = Some(Arc::new(neu));
                WERK
            }
            Archiv::Bewehrung(b) => {
                let mut neu = (*b).clone();
                if !aktuell {
                    let (modell, daten) = self.platz.fachlauf(&self.stand, &self.plan)?;
                    neu.quelle = self.plan.bezug.clone();
                    (neu.daten, offen) = b.daten.revision_mit_feldern(
                        &neu.plan(&self.plan)?,
                        &modell,
                        &daten,
                        |id| {
                            self.platz
                                .schalenlauf(&self.stand, &self.plan, Some(id))
                                .map(|(_, b)| b)
                        },
                    )?;
                    neu.abgleich.clear();
                    neu.zuordnen(&self.stand, "Abgleich auf neuer PLAN-Revision");
                    if neu.daten.anzahl() == 0 {
                        return Err(format!(
                            "Keine aktualisierbare Zuordnung. {}",
                            offen.join(" · ")
                        ));
                    }
                }
                neu.daten.pruefen(&neu.plan(&self.plan)?)?;
                self.module.alt_eisen = Some(Arc::new(neu));
                BEWEHRUNG
            }
        };
        self.fach_oeffnen(zeige);
        if !offen.is_empty() {
            self.module.status = Some((offen.join(" · "), true))
        }
        Ok(())
    }
}

impl App {
    pub(crate) fn bereich_starten(&mut self, seite: usize) {
        if BEREICHE.iter().any(|b| b.1 == seite) {
            self.zone(seite)
        } else {
            self.fach_oeffnen(seite);
        }
    }
    /// Direktes Öffnen auf ausdrückliche Dateiauswahl. Ein vorhandener
    /// Bereich wird nie ersetzt. Dafür ist der Vergleich in der UI vorgesehen.
    pub(crate) fn fach_laden(&mut self, id: usize, path: &Path) -> R<()> {
        if self.plan.bezug.beispiel {
            return Err("Beispiel und Fachprojekt getrennt öffnen.".into());
        }
        let alt = self.stand.clone();
        let name=match id{
            BEWEHRUNG if self.stand.bewehrung.is_none()=>{
                let b=Eisen::anlegen(&self.plan,&self.stand,Some(path))?;
                if let Some(k)=b.daten.aktiv(){self.wahl=Some(k.into());}
                self.stand.bewehrung=Some(Arc::new(b));
                "Bewehrung"
            }
            WERK if self.stand.holzwerk.is_none()=>{
                let h=Holz::anlegen(&self.plan,&self.stand.system,Some(path))?;
                self.stand.holzwerk=Some(Arc::new(h));
                "Holzwerkplanung"
            }
            _=>return Err("Dieser Bereich hat bereits einen Entwurf. Bitte im Fachbereich zuerst den Vergleich öffnen.".into())
        };
        self.module.neuladen();
        if id == BEWEHRUNG {
            self.module.einstieg(&self.stand, self.wahl.as_deref());
        }
        self.raum.einpassen();
        self.merke(alt, &format!("{name} geöffnet"));
        self.bereich_starten(id);
        self.melden(format!("{name} als bearbeitbaren Entwurf geöffnet. Mit Strg+S im gemeinsamen Projekt sichern."),false);
        Ok(())
    }
}
impl App {
    pub(super) fn fachagent(&mut self, ui: &mut Ui) -> bool {
        if self.seite != Seite::Arbeit || !matches!(self.platz.seite(), BEWEHRUNG | WERK) {
            return false;
        }
        let eisen = self.platz.seite() == BEWEHRUNG;
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(
                &mut self.agentenfach,
                true,
                if eisen {
                    "Bewehrung"
                } else {
                    "Holzwerkplanung"
                },
            );
            ui.selectable_value(&mut self.agentenfach, false, "Tragwerk");
        });
        if !self.agentenfach {
            return false;
        }
        self.rahmen.vorschau = false;
        if let Err(e) = self.plan.aktuell() {
            ui.colored_label(RED, e);
            return true;
        }
        let alt = self.stand.clone();
        self.module.abgleichen(self.stand.system.stand(&self.plan));
        let dialog = || -> R<()> {
            if eisen {
                let b = self
                    .stand
                    .bewehrung
                    .as_ref()
                    .ok_or("Bitte zuerst die Bewehrung anlegen oder laden.")?;
                if !matches!(self.module.bereich(), Bereich::Traeger) {
                    return Err("Bügelvorschläge gibt es im Werkzeug für Träger. Für Systemfragen oben Tragwerk wählen.".into());
                }
                if !b.passt_zu(&self.stand, &self.plan, Bereich::Traeger) {
                    return Err("Die Zuordnung zum FEM-Stand zuerst aktualisieren.".into());
                }
                if self.module.eisen.is_none() {
                    self.module.eisen = Some(Box::new(bewehrung::Sicht::neu(b.plan(&self.plan)?)))
                }
                self.module.eisen.as_mut().unwrap().agent(
                    ui,
                    &mut Arc::make_mut(self.stand.bewehrung.as_mut().unwrap()).daten,
                );
            } else {
                let h = self
                    .stand
                    .holzwerk
                    .as_mut()
                    .ok_or("Bitte zuerst die Holzwerkplanung anlegen oder laden.")?;
                if !h.konflikte(&self.stand.system).is_empty() {
                    return Err("Die Bauteile zuerst mit dem Tragwerk abgleichen.".into());
                }
                if self.module.holz.is_none() {
                    self.module.holz = Some(Box::new(holzwerk::Sicht::neu(h.plan(&self.plan)?)))
                }
                self.module.holz.as_mut().unwrap().agent(
                    ui,
                    &mut Arc::make_mut(h).daten,
                    self.wahl.as_deref(),
                )
            }
            Ok(())
        };
        let mut dialog = dialog;
        if let Err(e) = dialog() {
            ui.label(txt(e));
        }
        if self.stand != alt {
            self.merke(alt, "KI-Agent · Fachvorschlag")
        } else {
            self.stand.bewehrung = alt.bewehrung;
            self.stand.holzwerk = alt.holzwerk;
        }
        true
    }
}
