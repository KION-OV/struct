//! Holzwerkplanung in KIONOV.struct. Projekt, 3D-Sicht und Verlauf gehören der gemeinsamen Anwendung.
#![allow(dead_code)]
mod anschluss;
mod anzeige;
mod assistenz;
mod ausgabe;
mod bericht;
#[path = "../../../src/design.rs"]
mod design;
mod detail;
mod dialog;
mod entwurf;
mod fach;
mod kontur;
mod kplan;
mod plan;
mod planauftrag;
mod profil;
mod werk;
mod werk_ui;
mod werkzeug;
mod zeichnung;
pub use entwurf::Stand;
pub use plan::{Bezug, Plan};

use eframe::egui;
pub use entwurf::{eigen, lesen, speichern};
pub use kontur::Abtrag;
pub use werk::{b_global, Achse, Bohrung, Gruppe, Projekt, Stift, Teil, Tragbezug, Werk, V};
/// Nur für den Sprung aus dem gerade dargestellten Modell. Diese Indizes
/// sind weder gespeicherte Kennungen noch eine Zuordnung zur Quelle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Auswahl {
    Teil(usize),
    Bohrung(usize, usize),
    Abtrag(usize, usize),
    Stift(usize),
}
pub struct Sicht {
    p: Plan,
    editor: werk_ui::Editor,
    beispiel: detail::Detail,
    zuletzt: Option<String>,
}
impl Stand {
    pub fn pruefen(&self, p: &Plan) -> Result<(), String> {
        entwurf::pruefen(p, self)
    }
    pub fn anzahl(&self) -> usize {
        self.werk
            .projekt
            .gruppen
            .iter()
            .map(|g| g.teile.len())
            .sum()
    }
    pub fn zugeordnet(&self, id: &str) -> Option<usize> {
        self.werk
            .projekt
            .gruppen
            .iter()
            .position(|g| g.teile.iter().any(|t| t.objekt() == Some(id)))
    }
    pub fn platzieren(&mut self, gruppe: usize, t: Teil, ersetzen: bool) -> Result<(), String> {
        let projekt = &mut self.werk.projekt;
        if gruppe > projekt.gruppen.len() || gruppe >= 256 {
            return Err("Baugruppe fehlt oder Anzahl überschritten.".into());
        }
        let mut g = projekt
            .gruppen
            .get(gruppe)
            .cloned()
            .unwrap_or_else(|| Gruppe {
                id: format!("Anschluss {}", gruppe + 1),
                revision: t.revision.clone(),
                ..Default::default()
            });
        let mut neu = t;
        if let Some(i) = g
            .teile
            .iter()
            .position(|x| x.id == neu.id || x.objekt().is_some() && x.objekt() == neu.objekt())
        {
            let alt = &g.teile[i];
            if !ersetzen || alt.objekt() != neu.objekt() || alt.objekt().is_none() {
                return Err("Diese Kennung ist bereits vergeben. Bei gleichem Bauteil Geometrie gezielt aktualisieren.".into());
            }
            if self.werk.verlauf.len() >= 40 {
                return Err("Zuerst einen Vergleichsstand archivieren.".into());
            }
            self.werk.verlauf.push(projekt.clone());
            neu.id = alt.id.clone();
            neu.bohrungen = alt.bohrungen.clone();
            neu.aufspannungen = alt.aufspannungen.clone();
            for a in &mut neu.aufspannungen {
                a.bestaetigt = false
            }
            if neu.ist_platte() {
                // Alte und neue Öffnungen nicht addieren. Nur ein unveränderter
                // Ausschnitt darf die frühere Werkzeugvorgabe weitertragen.
                for a in &mut neu.form.abtrag {
                    if let Some(b) = alt.form.abtrag.iter().find(|b| {
                        b.id == a.id
                            && b.mass == a.mass
                            && b.start == a.start
                            && b.schlitz == a.schlitz
                    }) {
                        a.werkzeug = b.werkzeug.clone();
                    }
                }
            } else if !alt.ist_platte() {
                // Querschnitt und Stirnschnitte sind eigenständige Werkangaben.
                neu.form = alt.form.clone();
            }
            neu.faser = alt.faser;
            neu.lage_bestaetigt = false;
            neu.bohrbild_vollstaendig = false;
            g.teile[i] = neu;
        } else {
            if ersetzen {
                return Err("Keine passende Zuordnung zum Aktualisieren.".into());
            }
            if g.teile.len() >= 100 {
                return Err("Höchstens 100 Teile je Baugruppe.".into());
            }
            g.teile.push(neu)
        }
        if gruppe == projekt.gruppen.len() {
            projekt.gruppen.push(g)
        } else {
            projekt.gruppen[gruppe] = g
        }
        projekt.pruefer.clear();
        projekt.nachweis.clear();
        self.werk.rueckgabe = None;
        self.vorschlag = None;
        Ok(())
    }
}
impl Teil {
    pub fn ist_platte(&self) -> bool {
        self.tragwerk.as_ref().is_some_and(|a| a.platte)
    }
    pub fn plattenkontur(
        &mut self,
        umriss: Vec<[f64; 2]>,
        abtrag: Vec<Abtrag>,
    ) -> Result<(), String> {
        let mut neu = self.clone();
        neu.form.yz = umriss;
        neu.form.abtrag = abtrag;
        neu.tragwerk.as_mut().ok_or("Plattenbezug fehlt.")?.platte = true;
        if !neu.form_ok() {
            return Err("Plattenrand oder Ausschnitte sind in dieser Form nicht als Werkstück darstellbar. Höchstens 128 Ecken und 128 Ausschnitte.".into());
        }
        *self = neu;
        Ok(())
    }
    pub fn objekt(&self) -> Option<&str> {
        self.tragwerk
            .as_ref()
            .map(|x| x.id.as_str())
            .or(self.plan_id.as_deref())
    }
    pub fn aus_tragwerk(
        p: &Plan,
        id: &str,
        stand: String,
        revision: String,
        material: String,
        mass: V,
        anfang: V,
        [x, y, z]: [V; 3],
    ) -> Result<Self, String> {
        if !mass.iter().all(|v| *v > 0. && v.is_finite() && *v <= 1e9) || !werk::v_ok(anfang) {
            return Err("Querschnitt, Anfangspunkt oder Länge prüfen.".into());
        }
        // Drehung Rz · Ry · Rx, auch bei lotrechten Stützen eindeutig.
        let h = x[0].hypot(x[1]);
        let drehung = if h > 1e-10 {
            [y[2].atan2(z[2]), (-x[2]).atan2(h), x[1].atan2(x[0])]
        } else {
            [0., (-x[2]).atan2(h), (-y[0]).atan2(y[1])]
        };
        let drehung = drehung.map(f64::to_degrees);
        let mut teil = Teil {
            id: id.into(),
            tragwerk: Some(Tragbezug {
                id: id.into(),
                platte: false,
                stand,
            }),
            revision,
            mass,
            material,
            holz: true,
            drehung,
            ..Default::default()
        };
        if let Some(i) = p.index(id) {
            teil.plan_id = Some(id.into());
            teil.planraum = Some(p.teile[i].raum.clone());
        }
        let start = werk::sub(
            werk::sub(anfang, werk::mul(y, mass[1] * 0.5)),
            werk::mul(z, mass[2] * 0.5),
        );
        if teil.basis().is_none() && teil.planraum.as_ref().is_some_and(|r| r.basis.is_none()) {
            teil.ersatz_z = Some(anfang[2])
        }
        teil.ursprung = werk::sub(start, teil.basis().ok_or("Höhenbezug fehlt.")?);
        for (i, u) in [x, y, z].into_iter().enumerate() {
            let mut a = [0.; 3];
            a[i] = 1.;
            if werk::norm(werk::sub(u, werk::rotate(a, drehung, false))) > 1e-8 {
                return Err("Achsenrahmen ist nicht eindeutig.".into());
            }
        }
        Ok(teil)
    }
}
impl Sicht {
    pub fn neu(p: Plan) -> Self {
        Self {
            p,
            editor: Default::default(),
            beispiel: Default::default(),
            zuletzt: None,
        }
    }
    pub fn plan(&self) -> &Plan {
        &self.p
    }
    pub fn gruppe(&self) -> usize {
        self.editor.gruppe
    }
    pub fn tab(&mut self, tab: usize) {
        self.editor.tab = tab.min(4)
    }
    pub fn waehlen(&mut self, g: usize) {
        self.editor.suchen(g)
    }
    pub fn detail(&mut self, g: usize, ziel: Auswahl, wahl: Option<&str>) {
        self.zuletzt = wahl.map(str::to_owned);
        self.editor.detail(g, ziel);
    }
    pub fn zeigen(
        &mut self,
        ui: &mut egui::Ui,
        s: &mut Stand,
        id: Option<&str>,
        aktuell: bool,
    ) -> Option<String> {
        if let Some(f) = &mut s.fach {
            self.beispiel.zeigen(ui, f, &self.p);
            return None;
        }
        if self.zuletzt.as_deref() != id {
            self.zuletzt = id.map(str::to_string);
            if let Some(g) = id.and_then(|id| s.zugeordnet(id)) {
                self.editor.gruppe = g;
            }
        }
        let vorher = self.gruppe();
        if !aktuell {
            ui.colored_label(design::WARNUNG,"Zuordnungen zum Tragwerk prüfen. Ausgabe und Auftragsrückgabe bleiben bis zum Abgleich gesperrt.");
        }
        self.editor.abgleich_offen = !aktuell;
        self.editor.ui(ui, &mut s.werk, &self.p, id);
        if self.p.eigen() {
            self.p.name = s.werk.projekt.name.clone()
        }
        ui.collapsing("Notiz zur Werkplanung", |ui| {
            ui.add(
                egui::TextEdit::multiline(&mut s.notiz)
                    .char_limit(12000)
                    .desired_width(f32::INFINITY),
            )
        });
        if vorher != self.gruppe() {
            return s
                .werk
                .projekt
                .gruppen
                .get(self.gruppe())
                .and_then(|g| g.teile.iter().find_map(|t| t.objekt().map(str::to_owned)));
        }
        None
    }
    pub fn agent(&mut self, ui: &mut egui::Ui, s: &mut Stand, wahl: Option<&str>) {
        let stift = self.editor.stiftauswahl();
        self.editor
            .assist
            .ui(ui, &mut s.werk, &self.p, self.editor.gruppe, wahl, stift)
    }
}

impl Stand {
    pub fn revision(&self, p: &Plan) -> Result<Self, String> {
        let (vorher, projekt) = entwurf::abgleichen(self.werk.projekt.clone(), p)?;
        let mut s = Self::neu(p);
        s.werk.verlauf.push(vorher);
        s.werk.projekt = projekt;
        s.notiz = self.notiz.clone();
        Ok(s)
    }
}

impl Stand {
    /// Eine Kopie für ältere Holzprojekte kann keine Abhängigkeit vom
    /// Tragwerksmodell fortschreiben. Die Herkunft bleibt im STRUCT-Original.
    pub fn austausch(&self) -> (Self, bool) {
        let mut neu = self.clone();
        let mut geaendert = false;
        for g in std::iter::once(&mut neu.werk.projekt).chain(neu.werk.verlauf.iter_mut()) {
            let mut eigen = false;
            for x in g.gruppen.iter_mut().flat_map(|g| &mut g.teile) {
                if x.tragwerk.take().is_some() {
                    x.lage_bestaetigt = false;
                    x.bohrbild_vollstaendig = false;
                    for p in &mut x.aufspannungen {
                        p.bestaetigt = false;
                    }
                    eigen = true;
                }
            }
            if eigen {
                geaendert = true;
                g.pruefer.clear();
                g.nachweis.clear();
            }
        }
        if geaendert {
            neu.werk.auftrag = None;
            neu.werk.rueckgabe = None;
            neu.werk.ausgaben.clear();
        }
        (neu, geaendert)
    }
}
