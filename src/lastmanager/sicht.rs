use super::ableitung::{anwenden, flaechenansatz, katalog};
use super::*;
use crate::design::{primary, WARNUNG};
use eframe::egui::{self, ComboBox, DragValue, TextEdit, Ui};
pub(super) mod raum;

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Tab {
    #[default]
    Uebersicht,
    Eigen,
    Aufbau,
    Nutzung,
    Raum,
    Stellung,
    Zeilen,
    Wetter,
    Abgleich,
    Kombination,
    Erdbeben,
}
#[derive(Default)]
pub(crate) struct Sicht {
    serien: super::serien::Sicht,
    beben: crate::erdbeben::ersatz::Sicht,
    wetter: crate::lastmodelle::wetter::Sicht,
    stellung: super::stellung::Sicht,
    landwechsel: Option<String>,
    tab: Tab,
    aufbau: usize,
    klasse: usize,
    raum: usize,
    zusatz: usize,
    filter: String,
    geschoss: String,
    vielfach: BTreeSet<usize>,
    meldung: Option<R<String>>,
    lastbild: bool,
    vorschau: Option<(String, Bilanz)>,
    pub(crate) sprung: Option<(usize, String)>,
}
pub(super) fn text(ui: &mut Ui, name: &str, v: &mut String) {
    ui.label(name);
    ui.add(TextEdit::singleline(v).desired_width(f32::INFINITY));
}
fn kennung(ui: &mut Ui, label: &str, v: &mut String, benutzt: bool, andere: &BTreeSet<String>) {
    if !benutzt {
        text(ui, label, v);
        return;
    }
    let id = ui.make_persistent_id((label, &v));
    let mut neu = ui
        .data(|d| d.get_temp::<String>(id))
        .unwrap_or_else(|| v.clone());
    text(ui, label, &mut neu);
    if neu == *v {
        ui.data_mut(|d| d.remove::<String>(id));
        return;
    }
    let aktiv = name(&neu) && !andere.contains(&neu.to_lowercase());
    if !aktiv {
        warnung(
            ui,
            "Neue, eindeutige Bezeichnung ohne Randabstände eingeben.",
        )
    }
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(aktiv, egui::Button::new("Mit Raumzuweisungen umbenennen"))
            .clicked()
        {
            *v = neu.clone()
        }
        if ui.small_button("Verwerfen").clicked() {
            neu = v.clone()
        }
    });
    if *v != neu {
        ui.data_mut(|d| d.insert_temp(id, neu));
    } else {
        ui.data_mut(|d| d.remove::<String>(id));
    }
}
pub(super) fn belegfeld(ui: &mut Ui, name: &str, v: &mut String) {
    ui.label(name);
    ui.add(
        TextEdit::multiline(v)
            .desired_rows(2)
            .desired_width(f32::INFINITY),
    );
}
pub(super) fn zahl(ui: &mut Ui, label: &str, v: &mut f64, einheit: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.label(label);
        ui.add(
            DragValue::new(v)
                .speed(0.01)
                .max_decimals(6)
                .suffix(einheit),
        );
    });
}
fn optional(ui: &mut Ui, label: &str, v: &mut Option<f64>, einheit: &str) {
    ui.horizontal_wrapped(|ui| {
        let mut ein = v.is_some();
        if ui.checkbox(&mut ein, label).changed() {
            *v = ein.then_some(0.);
        }
        if let Some(q) = v {
            ui.add(
                DragValue::new(q)
                    .speed(0.01)
                    .max_decimals(6)
                    .suffix(einheit),
            );
        } else {
            ui.small("ohne Ansatz");
        }
    });
}
pub(super) fn aussuchen<'a>(
    ui: &mut Ui,
    name: &str,
    v: &mut String,
    werte: impl Iterator<Item = &'a str>,
    leer: &str,
) {
    ui.horizontal_wrapped(|ui| {
        ui.label(name);
        ComboBox::from_id_salt(name)
            .selected_text(if v.is_empty() { leer } else { v.as_str() })
            .width(ui.available_width().max(95.))
            .show_ui(ui, |ui| {
                ui.selectable_value(v, String::new(), leer);
                for w in werte.filter(|n| !n.is_empty()) {
                    ui.selectable_value(v, w.to_owned(), w);
                }
            });
    });
}
fn fall(ui: &mut Ui, name: &str, v: &mut String, s: &System) {
    ui.horizontal_wrapped(|ui| {
        ui.label(name);
        ui.add(
            TextEdit::singleline(v)
                .desired_width(102.)
                .hint_text("Basisfall"),
        );
        ui.menu_button("Vorhandene", |ui| {
            for w in s.faelle() {
                if ui.selectable_label(*v == w, &w).clicked() {
                    *v = w;
                    ui.close_menu()
                }
            }
        });
    });
}
fn auswahl(ui: &mut Ui, name: &str, i: &mut usize, werte: Vec<String>) {
    *i = (*i).min(werte.len().saturating_sub(1));
    if werte.is_empty() {
        return;
    }
    let fmt = |i: usize| format!("{} · {}", i + 1, werte[i]);
    ComboBox::from_id_salt(name)
        .selected_text(fmt(*i))
        .width(ui.available_width())
        .show_ui(ui, |ui| {
            for j in 0..werte.len() {
                ui.selectable_value(i, j, fmt(j));
            }
        });
}
pub(super) fn warnung(ui: &mut Ui, e: &str) {
    ui.colored_label(WARNUNG, e);
}
fn pruefwert(ui: &mut Ui, wert: R<f64>, einheit: &str) {
    match wert {
        Ok(x) => {
            ui.strong(format!("{x:.4} {einheit}"));
        }
        Err(e) => warnung(ui, &e),
    }
}
impl Sicht {
    pub(crate) fn gewicht(&mut self) {
        self.tab = Tab::Eigen;
        self.lastbild = false;
        self.filter.clear();
        self.meldung = None;
    }
    pub(crate) fn erdbeben(&mut self) {
        self.tab = Tab::Erdbeben;
    }
    pub(crate) fn anwaehlen(&mut self, i: usize) {
        self.tab = Tab::Raum;
        self.raum = i;
        self.zusatz = 0;
        self.meldung = None;
        self.filter.clear();
        self.geschoss.clear()
    }
    pub(crate) fn ansicht(
        &self,
        seite: usize,
        s: &System,
        p: &Plan,
        vorschlag: bool,
    ) -> Option<System> {
        if seite == 2 && self.tab == Tab::Wetter && !vorschlag {
            return self.wetter.ansicht(s, p);
        }
        if seite == 2 && self.tab == Tab::Stellung && !vorschlag {
            return self.stellung.ansicht(s, p);
        }
        if seite != 2 || self.tab != Tab::Abgleich || !self.lastbild || vorschlag {
            return None;
        }
        let (k, x) = self.vorschau.as_ref()?;
        if *k != s.stand(p) || !x.konflikt.is_empty() {
            return None;
        }
        let mut neu = s.clone();
        neu.lasten.retain(|l| l.raum.is_none());
        neu.lasten.extend(x.zeilen.iter().cloned());
        neu.raumlasten.as_mut()?.stand = x.stand.clone();
        if let Some(n) = &mut neu.norm {
            x.kombinieren(n)
        }
        neu.bestaetigt.clear();
        Some(neu)
    }
    pub(crate) fn zeigen(
        &mut self,
        ui: &mut Ui,
        s: &mut System,
        p: &Plan,
        wahl: &mut Option<String>,
        vorlage: Option<&crate::erdbeben::Eingabe>,
    ) -> bool {
        ui.heading("Lastmanager");
        let vorher = self.tab;
        ui.horizontal_wrapped(|ui| {
            for (tab, name) in [
                (Tab::Uebersicht, "Übersicht"),
                (Tab::Eigen, "Eigengewicht"),
                (Tab::Aufbau, "Aufbauten"),
                (Tab::Nutzung, "Nutzung"),
                (Tab::Raum, "Räume"),
                (Tab::Stellung, "Laststellungen"),
                (Tab::Zeilen, "Einzellasten"),
                (Tab::Wetter, "Wind und Schnee"),
                (Tab::Abgleich, "Lastbilanz"),
                (Tab::Kombination, "Kombinationen"),
                (Tab::Erdbeben, "Erdbeben"),
            ] {
                ui.selectable_value(&mut self.tab, tab, name);
            }
        });
        if vorher != self.tab {
            self.landwechsel = None;
            self.meldung = None;
            self.lastbild = false;
            self.filter.clear();
        }
        ui.separator();
        if self.tab == Tab::Wetter {
            if let Some(name) = self.wetter.zeigen(ui, s, p, wahl) {
                self.sprung = Some((usize::MAX, name));
            }
            return false;
        }
        if self.tab == Tab::Stellung {
            if let Some(name) = self.stellung.zeigen(ui, s, p, wahl) {
                self.sprung = Some((usize::MAX, name));
            }
            return false;
        }
        if self.tab == Tab::Erdbeben {
            self.beben.zeigen(ui, s, p, vorlage);
            return false;
        }
        if self.tab == Tab::Zeilen {
            ui.label("Einzel-, Linien- und Flächenlasten sowie einzelne Wetteransätze. Zusammengehörige Lastbilder unter Wind und Schnee ändern. Raumlasten und Eigengewichte in der jeweiligen Gruppe bearbeiten.");
            return true;
        }
        if self.tab == Tab::Kombination {
            self.serien.faktoren(ui, s, p);
            crate::norm::eingabe(ui, s);
            if let Some(b) = &s.raumlasten {
                if let Ok(x) = b.vorschau(s, p) {
                    if let Some(n) = &mut s.norm {
                        let mut v = n.clone();
                        x.kombinieren(&mut v);
                        if &v != n
                            && ui
                                .button("G/Q und Ausschlüsse des Lastmanagers ergänzen")
                                .clicked()
                        {
                            *n = v
                        }
                    }
                }
            }
            return false;
        }
        if self.tab == Tab::Uebersicht {
            self.uebersicht(ui, s, p, wahl);
            return false;
        }
        if s.raumlasten.is_none() {
            ui.label("Aufbauten, Raumlasten und Eigengewicht in diesem Entwurf verwalten. Vorhandene Lasten bleiben erhalten.");
            if primary(ui, "Lastbuch anlegen").clicked() {
                self.anlegen(s)
            }
            return false;
        }
        if self.tab == Tab::Abgleich {
            self.abgleich(ui, s, p);
        } else {
            let mut b = s.raumlasten.take().unwrap();
            match self.tab {
                Tab::Eigen => self.eigen(ui, &mut b, s, wahl),
                Tab::Aufbau => self.aufbau(ui, &mut b, s, p),
                Tab::Nutzung => self.klasse(ui, &mut b, s),
                Tab::Raum => self.raum(ui, &mut b, s, p, wahl),
                _ => {}
            }
            s.raumlasten = Some(b);
        }
        if let Some(r) = &self.meldung {
            match r {
                Ok(m) => {
                    ui.label(m);
                }
                Err(e) => warnung(ui, e),
            }
        }
        false
    }
    fn anlegen(&mut self, s: &mut System) {
        let mut b = Buch::default();
        if let Some(v) = &s.norm {
            b.land = v.country.clone()
        }
        s.raumlasten = Some(Box::new(b));
        if self.tab == Tab::Uebersicht {
            self.tab = Tab::Abgleich
        }
    }
    fn uebersicht(&mut self, ui: &mut Ui, s: &mut System, p: &Plan, wahl: &mut Option<String>) {
        self.serien.zeigen(ui, s, p);
        let eingang = s.lasten.iter().filter(|l| l.raum.is_none()).count();
        let anzahl = s.raumlasten.as_ref().map_or(0, |b| b.raeume.len());
        ui.strong(format!(
            "{} Basisfälle · {} Lastzeilen",
            s.faelle().len(),
            s.lasten.len()
        ));
        ui.label(format!(
            "{eingang} Einzelansätze · {} aus dem Lastbuch",
            s.lasten.len() - eingang
        ));
        ui.label(format!(
            "{} Räume aus PLAN · {anzahl} Raumzuweisungen im Entwurf",
            p.raeume.len()
        ));
        if s.raumlasten.is_none() {
            if primary(ui, "Lastbuch anlegen").clicked() {
                self.anlegen(s)
            }
        } else {
            if ui.button("Lastbilanz prüfen").clicked() {
                self.tab = Tab::Abgleich
            }
        }
        ui.small("Aufbauten und Eigengewicht gehören zu G. Nutzung, Wind und Schnee werden über die Basisfälle zugeordnet. Lege auch abweichende Laststellungen fest.");
        if let Some(n) = &s.norm {
            match n.bilden(s) {
                Ok(f) => {
                    ui.label(format!(
                        "{} klassifizierte Kombinationen · {} {}",
                        f.len(),
                        n.country,
                        n.region
                    ));
                }
                Err(e) => warnung(ui, &e),
            }
        } else {
            ui.label("Ohne EN-1990-Zuordnung bleiben die Fälle unklassifiziert.");
        }
        let mut auswahl = None;
        for f in s.faelle() {
            let norm = s.norm.as_ref().and_then(|n| n.aktionen.get(&f));
            let klasse = norm.map_or_else(
                || "offen".into(),
                |a| format!("{:?} · {}", a.art, a.kategorie),
            );
            let mut posten = Vec::new();
            for (i, l) in s.lasten.iter().enumerate().filter(|(_, l)| l.fall == f) {
                let form = if l.eigengewicht {
                    "Eigengewicht"
                } else if l.thermisch {
                    "Temperaturbrand"
                } else if l.punkt.is_some() {
                    "Punkt"
                } else if l.linie.is_some() || s.teile.iter().any(|t| t.id == l.id && !t.flaeche) {
                    "Linie"
                } else {
                    "Fläche"
                };
                let label = if let Some(v) = &l.raum {
                    v.anzeige(&f)
                } else if l.eigengewicht || l.thermisch || l.modell.is_some() {
                    format!("{} · {form}", l.id)
                } else {
                    format!("{} · {form} · {:.3?}", l.id, l.v)
                };
                posten.push((i, l, label));
            }
            ui.collapsing(format!("{f} · {klasse} · {}", posten.len()), |ui| {
                for (i, l, text) in posten {
                    if ui
                        .selectable_label(
                            wahl.as_deref() == Some(&l.id),
                            format!("{}  {text}", i + 1),
                        )
                        .clicked()
                    {
                        auswahl = Some((
                            l.id.clone(),
                            l.raum.as_ref().map(|q| q.index),
                            l.fall.clone(),
                        ));
                    }
                }
            });
        }
        if let Some((id, typ, f)) = auswahl {
            *wahl = Some(id);
            if let Some(Some(i)) = typ {
                self.anwaehlen(i);
                self.sprung = Some((i, f))
            } else {
                self.tab = if typ.is_none() {
                    Tab::Zeilen
                } else {
                    Tab::Eigen
                };
                self.sprung = Some((usize::MAX, f));
            }
        }
    }
    fn eigen(&mut self, ui: &mut Ui, b: &mut Buch, s: &System, wahl: &mut Option<String>) {
        ui.strong("G · Eigengewicht aus den tragenden Querschnitten");
        fall(ui, "Fall G", &mut b.eigenfall, s);
        belegfeld(
            ui,
            "Wichten und Ansatz der Rechengeometrie · Quelle",
            &mut b.eigenbeleg,
        );
        ui.small("Volle Rechenlänge bzw. Nettofläche × Querschnitt × Wichte. Überlappungen an Knoten, Achsverlängerungen, Aufbeton oder eine begrenzte Wandhöhe gesondert beurteilen.");
        let belegt = s
            .lasten
            .iter()
            .filter(|l| l.raum.is_none() && (l.eigengewicht || l.manuelles_gewicht))
            .map(|l| l.id.as_str())
            .collect::<BTreeSet<_>>();
        let tragend = s
            .teile
            .iter()
            .filter(|t| t.rolle == Rolle::Tragend)
            .collect::<Vec<_>>();
        ui.horizontal_wrapped(|ui| {
            if ui.button("Alle ohne Eigenlast markieren").clicked() {
                b.eigen.extend(
                    tragend
                        .iter()
                        .filter(|t| !belegt.contains(t.id.as_str()))
                        .map(|t| t.id.clone()),
                );
            }
            if ui.button("Markierung lösen").clicked() {
                b.eigen.clear()
            }
        });
        ui.label(format!(
            "{} übernommen · {} markiert · {} tragend",
            belegt.len(),
            b.eigen.len(),
            tragend.len()
        ));
        ui.add(TextEdit::singleline(&mut self.filter).hint_text("Bauteil, Material, Geschoss"));
        for t in tragend {
            let name = format!("{} · {} · {}", t.geschoss, t.id, t.material);
            if !name.to_lowercase().contains(&self.filter.to_lowercase()) {
                continue;
            }
            let mut v = b.eigen.contains(&t.id);
            let block = belegt.contains(t.id.as_str());
            ui.push_id(&t.id, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(!block || v, egui::Checkbox::new(&mut v, &name))
                        .changed()
                    {
                        if v {
                            b.eigen.insert(t.id.clone());
                        } else {
                            b.eigen.remove(&t.id);
                        }
                    }
                    if ui.small_button("Wählen").clicked() {
                        *wahl = Some(t.id.clone())
                    }
                });
                if block {
                    ui.small("Bereits angesetzt");
                } else if let Some(g) = t.wichte {
                    ui.small(format!("{g:.3} kN/m³"));
                } else {
                    ui.small("Wichte am Bauteil ergänzen");
                }
            });
        }
    }
}
impl Sicht {
    fn aufbau(&mut self, ui: &mut Ui, b: &mut Buch, s: &System, p: &Plan) {
        ui.strong("G · Aufbauten ohne tragende Platte");
        ui.small("Von oben nach unten erfassen. Das Eigengewicht der statischen Platte wird separat geführt.");
        ui.horizontal_wrapped(|ui| {
            if ui.button("+ Aufbau").clicked() {
                self.aufbau = b.aufbauten.len();
                b.aufbauten.push(Aufbau {
                    lagen: vec![Lage::default()],
                    ..Default::default()
                });
            }
            if let Some(q) = b.aufbauten.get(self.aufbau) {
                if ui.button("Kopieren").clicked() {
                    let mut q = q.clone();
                    q.name.clear();
                    self.aufbau = b.aufbauten.len();
                    b.aufbauten.push(q)
                }
            }
        });
        let (vorlagen, hinweise) = planbezug::vorlagen(p);
        if !vorlagen.is_empty() || !hinweise.is_empty() {
            ui.collapsing("Dicken aus PLAN übernehmen",|ui|{
                ui.small("Neuer Aufbau ohne Wichten. Bei BIM-12 bleiben die Tragschichten im Eigengewicht. Belastete Fläche und Lastabtrag prüfen.");
                for h in &hinweise {warnung(ui,h)}
                for (i,q) in vorlagen.iter().enumerate(){
                    ui.push_id(i,|ui|{
                        ui.strong(&q.titel);
                        ui.small(q.beschreibung());
                        if ui.button("Als neue Vorlage anlegen").clicked(){
                            let mut a=q.anlegen();
                            if b.aufbauten.iter().any(|g|g.name==a.name){a.name.clear()}
                            self.aufbau=b.aufbauten.len();
                            b.aufbauten.push(a);
                        }
                    });
                }
            });
        }
        auswahl(
            ui,
            "Aufbau",
            &mut self.aufbau,
            b.aufbauten.iter().map(|g| g.name.clone()).collect(),
        );
        let andere = b
            .aufbauten
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != self.aufbau)
            .map(|(_, q)| q.name.to_lowercase())
            .collect();
        let Some(g) = b.aufbauten.get_mut(self.aufbau) else {
            return;
        };
        let alt = g.name.clone();
        let anzahl = b
            .raeume
            .iter()
            .filter(|r| !alt.is_empty() && r.aufbau == alt)
            .count();
        let gesperrt = anzahl > 0;
        kennung(ui, "Aufbau", &mut g.name, gesperrt, &andere);
        if alt != g.name && !alt.is_empty() {
            for r in &mut b.raeume {
                if r.aufbau == alt {
                    r.aufbau = g.name.clone()
                }
            }
        }
        if let Some(q) = g.plan.clone() {
            ui.label(format!("{} · {}", q.titel, q.revision));
            ui.small(q.beschreibung());
            ui.collapsing("Herkunft der Schichten", |ui| {
                ui.small(format!("{} · {}\n{}", q.id, q.platte, q.digest));
            });
            if !vorlagen.contains(&q) {
                warnung(ui, "PLAN-Bezug veraltet. Eingabe und Quelle vergleichen.");
                if let Some(neu) = vorlagen.iter().find(|neu| neu.id == q.id) {
                    ui.label(format!("{} · {}", neu.revision, neu.beschreibung()));
                    if ui
                        .button("Quelle aktualisieren, Eingaben beibehalten")
                        .clicked()
                    {
                        g.plan = Some(neu.clone());
                        g.abweichung.clear();
                        g.beleg.clear();
                    }
                }
            }
            belegfeld(
                ui,
                "Andere Schichtdicke oder andere Tragplatte begründen",
                &mut g.abweichung,
            );
            if ui
                .add_enabled(
                    beleg(&g.abweichung),
                    egui::Button::new("Als eigenen Aufbau weiterführen"),
                )
                .clicked()
            {
                g.beleg = format!(
                    "{} · bisher {} · {} · {} · {}",
                    g.beleg, q.id, q.revision, q.digest, g.abweichung
                );
                g.plan = None;
            }
        }
        fall(ui, "Fall G", &mut g.fall, s);
        ui.checkbox(
            &mut g.geneigt,
            "Schichten flächenparallel zur geneigten Platte",
        );
        belegfeld(ui, "Quelle des Aufbaus und der Gewichte", &mut g.beleg);
        ui.label(format!(
            "{anzahl} Raumzuweisungen · {} Schichten",
            g.lagen.len()
        ));
        let mut verschieben = None;
        let mut weg = None;
        for (i, l) in g.lagen.iter_mut().enumerate() {
            ui.push_id(i, |ui| {
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    ui.strong(format!("Schicht {}", i + 1));
                    if i > 0 && ui.small_button("Nach oben").clicked() {
                        verschieben = Some(i)
                    }
                    if ui.small_button("Entfernen").clicked() {
                        weg = Some(i)
                    }
                });
                text(ui, "Material oder Belag", &mut l.material);
                let mut direkt = l.direkt.is_some();
                if ui
                    .checkbox(&mut direkt, "Flächengewicht direkt eingeben")
                    .changed()
                {
                    l.direkt = if direkt {
                        Some(l.dicke_mm * l.wichte / 1000.)
                    } else {
                        None
                    };
                }
                if let Some(q) = &mut l.direkt {
                    zahl(ui, "Gewicht", q, " kN/m²")
                } else {
                    zahl(ui, "Dicke", &mut l.dicke_mm, " mm");
                    zahl(ui, "Wichte", &mut l.wichte, " kN/m³");
                }
                text(ui, "Abweichende Fundstelle, falls nötig", &mut l.beleg);
                pruefwert(ui, l.g(), "kN/m²");
            });
        }
        if let Some(i) = weg {
            g.lagen.remove(i);
        } else if let Some(i) = verschieben {
            g.lagen.swap(i - 1, i)
        }
        if ui.button("+ Schicht").clicked() {
            g.lagen.push(Default::default())
        }
        ui.separator();
        ui.label("Summe gk");
        pruefwert(ui, g.berechnen(), "kN/m²");
        if ui
            .add_enabled(!gesperrt, egui::Button::new("Aufbau entfernen"))
            .on_disabled_hover_text("Zuerst Raumzuweisungen lösen.")
            .clicked()
        {
            b.aufbauten.remove(self.aufbau);
        }
    }
    fn klasse(&mut self, ui: &mut Ui, b: &mut Buch, s: &System) {
        ui.strong("Q · Nutzungen und Laststellungen");
        ui.small("Eine Nutzung lässt sich mehreren Räumen zuordnen. Eine andere Laststellung erhält einen eigenen Basisfall.");
        ui.horizontal_wrapped(|ui| {
            if ui.button("+ Nutzung").clicked() {
                self.klasse = b.klassen.len();
                b.klassen.push(Default::default())
            }
            if let Some(k) = b.klassen.get(self.klasse) {
                if ui.button("Kopieren").clicked() {
                    let mut k = k.clone();
                    k.name.clear();
                    k.fall.clear();
                    self.klasse = b.klassen.len();
                    b.klassen.push(k);
                }
            }
        });
        auswahl(
            ui,
            "Nutzung",
            &mut self.klasse,
            b.klassen.iter().map(|k| k.name.clone()).collect(),
        );
        let land = &b.land;
        let andere = b
            .klassen
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != self.klasse)
            .map(|(_, q)| q.name.to_lowercase())
            .collect();
        let Some(k) = b.klassen.get_mut(self.klasse) else {
            return;
        };
        let alt = k.name.clone();
        let verwendet = b.raeume.iter().any(|r| !alt.is_empty() && r.klasse == alt);
        if !matches!(land.as_str(), "AT" | "DE") {
            warnung(ui, "Land zuerst unter Lastbilanz wählen.")
        } else {
            if land == "AT" {
                ui.label("Österreich · Suchgruppen ohne nationale Tabellenwerte. Klasse und Lasten mit ÖNORM und Abschnitt selbst belegen.");
            } else {
                ui.label("Deutschland · Hochbau, erste Generation. Anwendungsgrenzen und maßgebende Ausgabe im Projekt prüfen.");
            }
            ComboBox::from_id_salt("katalog")
                .selected_text(if k.tabelle.is_empty() {
                    "Projektansatz".to_string()
                } else {
                    format!("{land} · {}", k.tabelle)
                })
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(k.tabelle.is_empty(), "Projektansatz")
                        .clicked()
                        && !k.tabelle.is_empty()
                    {
                        k.tabelle.clear();
                        k.herkunft.clear();
                        k.grenze = None;
                        k.beleg.clear();
                        k.bedingungen.clear();
                    }
                    for v in katalog(land) {
                        if ui
                            .selectable_label(
                                k.tabelle == v.code,
                                format!("{} · {}", v.code, v.name),
                            )
                            .on_hover_text(v.hinweis)
                            .clicked()
                        {
                            k.tabelle = v.code.into();
                            k.herkunft = v.quelle.into();
                            k.qk = v.q;
                            k.einzelkn = v.punkt;
                            k.grenze = None;
                            k.beleg.clear();
                            k.bedingungen.clear();
                            k.kategorie = if land == "DE" {
                                v.code.into()
                            } else {
                                String::new()
                            };
                            if k.name.trim().is_empty() {
                                k.name = v.name.into()
                            }
                        }
                    }
                });
            if let Some(z) = katalog(land).into_iter().find(|q| q.code == k.tabelle) {
                ui.label(format!("{} · {}", z.quelle, z.hinweis));
                if z.code == "D1" || z.code == "A1" {
                    let d = z.code == "D1";
                    zahl(
                        ui,
                        if d { "Verkaufsfläche" } else { "Lichte Höhe" },
                        k.grenze.get_or_insert(0.),
                        if d { " m²" } else { " m" },
                    )
                }
            }
        }
        kennung(
            ui,
            "Kurzname für die Zuordnung",
            &mut k.name,
            verwendet,
            &andere,
        );
        if alt != k.name && !alt.is_empty() {
            for r in &mut b.raeume {
                if r.klasse == alt {
                    r.klasse = k.name.clone()
                }
            }
        }
        text(ui, "Kategorie laut Projektgrundlage", &mut k.kategorie);
        fall(ui, "Flächenlastfall qk", &mut k.fall, s);
        zahl(
            ui,
            "Charakteristische Flächenlast",
            k.qk.get_or_insert(0.),
            " kN/m²",
        );
        optional(ui, "Örtliche Einzellast Qk", &mut k.einzelkn, " kN");
        ui.small("Qk als eigene Stellung im Raum platzieren. Die örtliche Tragfähigkeit ist gesondert zu prüfen.");
        belegfeld(ui, "Lastquelle · Ausgabe und Abschnitt", &mut k.beleg);
        belegfeld(
            ui,
            "Nutzung und belegte Anwendungsbedingungen",
            &mut k.bedingungen,
        );
        if ui
            .add_enabled(!verwendet, egui::Button::new("Nutzung entfernen"))
            .on_disabled_hover_text("Zuerst Raumzuweisungen lösen.")
            .clicked()
        {
            b.klassen.remove(self.klasse);
        }
    }
}
impl Sicht {
    fn abgleich(&mut self, ui: &mut Ui, s: &mut System, p: &Plan) {
        let Some(b) = s.raumlasten.as_deref_mut() else {
            return;
        };
        ui.strong("Geltung und Vollständigkeit");
        ui.horizontal_wrapped(|ui| {
            ui.label("Projektland");
            for (land, name) in [("AT", "Österreich"), ("DE", "Deutschland")] {
                if ui.selectable_label(b.land == land, name).clicked() && b.land != land {
                    if b.land.is_empty() && b.beleg.is_empty() && b.klassen.is_empty() {
                        b.land = land.into();
                        self.landwechsel = None;
                    } else {
                        self.landwechsel = Some(land.into());
                    }
                }
            }
        });
        if let Some(land) = self.landwechsel.clone() {
            ui.group(|ui|{
                warnung(ui,&format!("Wechsel zu {land} entfernt im Lastbuch bisherige Kategoriewerte, Geltung und Quellen. Raumzuordnungen bleiben erhalten. Die Kombinationsgrundlage separat aktualisieren."));
                if ui.button("Land wechseln und Werte zurücksetzen").clicked(){
                    b.land=land;b.beleg.clear();b.stand.clear();
                    for k in &mut b.klassen {
                        k.qk=None;k.einzelkn=None;k.herkunft.clear();k.tabelle.clear();
                        k.beleg.clear();k.bedingungen.clear();k.kategorie.clear();k.grenze=None;
                    }
                    self.landwechsel=None;
                }
                if ui.button("Bisherige Grundlage behalten").clicked(){self.landwechsel=None;}
            });
        }
        belegfeld(
            ui,
            "Projektgrundlage · Geltung, Normausgabe und Abschnitt",
            &mut b.beleg,
        );
        belegfeld(
            ui,
            "Ausnahmen, Öffnungen und Lasten außerhalb der Räume",
            &mut b.abgrenzung,
        );
        let ziel = b
            .raeume
            .iter()
            .filter(|r| !r.ausgenommen)
            .flat_map(|u| u.traeger.iter())
            .collect::<BTreeSet<_>>();
        let mut zurueck = None;
        let mut ersatz = None;
        let n = s
            .lasten
            .iter()
            .filter(|q| flaechenansatz(q) && ziel.contains(&q.id))
            .count();
        if n > 0 || !b.ersetzt.is_empty() {
            ui.separator();
            ui.strong("Vorhandene Flächenansätze");
            ui.small("Stelle pauschale Lasten einzeln zurück, wenn sie durch Raumlasten ersetzt werden. Zurückgestellte Zeilen bleiben im Entwurf und wirken im nächsten Lauf nicht mehr.");
            for (i, l) in s
                .lasten
                .iter()
                .enumerate()
                .filter(|(_, l)| flaechenansatz(l) && ziel.contains(&l.id))
            {
                ui.push_id(i, |ui| {
                    ui.label(format!(
                        "{} · {} · {:.3?} · Quelle {}",
                        l.id, l.fall, l.v, l.quelle
                    ));
                    if ui.add_enabled(super::ableitung::ersetzbar(l), egui::Button::new("In diesem Entwurf zurückstellen"))
                        .on_disabled_hover_text("Nur gleichmäßig verteilte, nach unten wirkende Lasten im globalen Bezug. Andere Komponenten separat unter Einzellasten prüfen.").clicked() {
                        ersatz = Some(i)
                    }
                });
            }
            belegfeld(
                ui,
                "Welche Ansätze ersetzen die Raumlasten und welche bleiben zusätzlich wirksam?",
                &mut b.abgleich,
            );
            for (i, l) in b.ersetzt.iter().enumerate() {
                ui.push_id(("zurueck", i), |ui| {
                    ui.label(format!(
                        "Zurückgestellt · {} · {} · {:.3?} · Quelle {}",
                        l.id, l.fall, l.v, l.quelle
                    ));
                    if ui.button("Wieder einsetzen").clicked() {
                        zurueck = Some(i)
                    }
                });
            }
        }
        if let Some(i) = ersatz {
            b.ersetzt.push(s.lasten.remove(i));
            b.abgleich.clear()
        }
        if let Some(i) = zurueck {
            s.lasten.push(b.ersetzt.remove(i));
            b.abgleich.clear()
        }
        let mut loesen = false;
        ui.menu_button("Lastbuch entfernen …",|ui|{
            ui.set_width(245.);
            ui.label("Raumlasten und zentral angelegtes Eigengewicht mit den Eingaben entfernen? Zurückgestellte Lasten werden wieder eingesetzt. Prüfe danach die Kombinationen.");
            if ui.button("Lastbuch und Zuordnungen entfernen").clicked(){loesen=true;ui.close_menu()}
        });
        if loesen {
            s.lasten.retain(|l| l.raum.is_none());
            s.lasten.append(&mut b.ersetzt);
            s.raumlasten = None;
            s.bestaetigt.clear();
            *self = Default::default();
            return;
        }
        ui.separator();
        let k = s.stand(p);
        if self.vorschau.as_ref().is_some_and(|(alt, _)| *alt != k) {
            self.vorschau = None;
            self.meldung = Some(Ok(
                "Der Stand hat sich geändert. Bilanz neu ermitteln.".into()
            ));
        }
        if primary(ui, "Lastbilanz berechnen").clicked() {
            self.meldung = None;
            self.vorschau = None;
            self.lastbild = false;
            match s.raumlasten.as_ref().unwrap().vorschau(s, p) {
                Ok(x) => self.vorschau = Some((k, x)),
                Err(e) => self.meldung = Some(Err(e)),
            }
        }
        let Some((_, x)) = &self.vorschau else { return };
        ui.label(format!(
            "{} Raumzuweisungen · {} Lastzeilen",
            x.raeume.len(),
            x.zeilen.len()
        ));
        for e in &x.konflikt {
            warnung(ui, e)
        }
        for e in &x.hinweise {
            ui.label(e);
        }
        ui.strong("Charakteristische Vertikallasten im Lastbuch");
        ui.small("Je Fall in kN nach unten. Freie Lastzeilen, Wind, Schnee und bereits vorhandenes Eigengewicht kommen in der Gesamtbilanz hinzu.");
        for (f, l) in &x.faelle {
            ui.collapsing(
                format!(
                    "{f} · {:?} · {:.3} kN · {} Ansätze",
                    l.art, l.summe_kn, l.positionen
                ),
                |ui| {
                    for t in x.zeilen.iter().filter(|q| &q.fall == f) {
                        let a = t.raum.as_ref().unwrap();
                        ui.label(a.anzeige(f));
                        ui.small(format!("{} · {} · {}", t.id, a.rechnung, a.quelle));
                    }
                },
            );
        }
        for (a, b) in &x.alternativ {
            ui.label(format!("{a} und {b} wirken alternativ."));
        }
        if !x.zurueckgestellt_kn.is_empty() {
            ui.collapsing("Vergleich mit zurückgestellten Flächenlasten",|ui|{
                ui.small("Rechnerischer Vergleich auf der heutigen Nettofläche. Die alten Ansätze wirken nicht mit. Die neuen Ansätze je Empfänger stehen unter Flächen und Aussparungen.");
                for (q,k) in s.raumlasten.as_ref().unwrap().ersetzt.iter().zip(&x.zurueckgestellt_kn){
                    let wert=k.map_or_else(||"offen".into(),|v|format!("{v:.3} kN"));
                    ui.label(format!("{} · {} · {wert} nach unten",q.id,q.fall));
                }
            });
        }
        ui.collapsing("Flächen und Aussparungen", |ui| {
            for r in &x.raeume {
                let t = if r.ausgeschlossen {
                    "ausgenommen".into()
                } else {
                    format!("{:.3} − {:.3} = {:.3} m²", r.brutto, r.abzug, r.netto)
                };
                ui.label(format!("{} · {} · {t}", r.geschoss, r.raum));
            }
            for (id, d) in &x.decken {
                ui.label(format!(
                    "{id} · {:.3} von {:.3} m² belegt · {:.3} m² Rest",
                    d.zugeordnet, d.platte, d.frei
                ));
                for (fall, f) in &d.raum_kn {
                    ui.small(format!("{fall} · {f:.3} kN aus Raumzuweisungen"));
                }
            }
        });
        let gleich = s.raumlasten.as_ref().is_some_and(|r| r.stand == x.stand)
            && s.lasten
                .iter()
                .filter(|l| l.raum.is_some())
                .eq(x.zeilen.iter());
        if !gleich
            && x.konflikt.is_empty()
            && ui
                .checkbox(&mut self.lastbild, "Vorschau der neuen Fälle in 3D")
                .changed()
            && self.lastbild
        {
            self.sprung = Some((
                usize::MAX,
                x.faelle.keys().next().cloned().unwrap_or_default(),
            ));
        }
        if gleich {
            ui.label("Lastzeilen entsprechen der Übernahme.");
        } else {
            ui.label("Übernahme ersetzt die bisherigen Lastbuchzeilen. Neue G/Q-Gruppen und Ausschlüsse werden bei aktiver Kombinationsrechnung ergänzt. Nationale Faktoren bleiben prüfpflichtig.");
        }
        if ui
            .add_enabled(
                x.konflikt.is_empty() && !gleich,
                egui::Button::new("Lasten und Zuordnungen übernehmen"),
            )
            .clicked()
        {
            self.meldung = Some(anwenden(s, p, &x.stand).map(|v| {
                format!(
                    "{} Lastzeilen übernommen. Kombinationen und Lastbild kontrollieren.",
                    v.zeilen.len()
                )
            }));
            self.vorschau = None;
            self.lastbild = false;
        }
    }
}
