//! Arbeitsoberfläche der Fachanwendung. Quelle, Entwurf und Navigation leben getrennt.
mod aufnahme;
mod fachsuche;
mod fachzeichen;
mod module;
mod rahmen;
mod raum;
use crate::{
    ansicht::Ansicht,
    anzeige::*,
    design::*,
    entwurf::{self, Stand},
    fach,
    plan::Plan,
    profil::*,
};
use eframe::egui::*;
use rahmen::{Rahmen, Werkzeug};
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
        Arc,
    },
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seite {
    Arbeit,
    Modell,
    Projekt,
    Verlauf,
    Hilfe,
}
impl Seite {
    fn titel(self) -> &'static str {
        match self {
            Self::Arbeit => TITEL,
            Self::Modell => "Modell aus KIONOV.plan",
            Self::Projekt => "Projektstand",
            Self::Verlauf => "Bearbeitungsverlauf",
            Self::Hilfe => "Hilfe und Grenzen",
        }
    }
}
#[derive(Clone, Copy)]
enum Datei {
    Plan,
    Entwurf,
    Speichern,
}
#[derive(Clone)]
enum Aktion {
    Oeffnen(Datei),
    Pfad(PathBuf),
    Neu,
    Beispiel,
    Schliessen,
}
struct Arbeit {
    stop: Arc<AtomicBool>,
    result: Receiver<Result<Plan, String>>,
}
struct Schritt {
    vorher: Stand,
    titel: String,
}
#[derive(Default)]
struct Suche {
    offen: bool,
    neu: bool,
    wort: String,
    treffer: usize,
    focus: Option<Id>,
}
pub struct App {
    ui: Workspace,
    rahmen: Rahmen,
    module: module::Module,
    agenten: agenten::Einrichtung,
    agentenfach: bool,
    raum: crate::raum::Raum,
    menu: Menu,
    grat: bool,
    schmal: bool,
    details: bool,
    seite: Seite,
    letzte: Seite,
    platz: crate::arbeit::Platz,
    vergleich: String,
    plan: Plan,
    stand: Stand,
    gesichert: Stand,
    datei_bestaetigt: bool,
    wahl: Option<String>,
    historie: Vec<Schritt>,
    wieder: Vec<Schritt>,
    ansicht: Ansicht,
    suche: Suche,
    hinweis: Option<(String, bool)>,
    auftrag: Option<Arbeit>,
    bestaetigung: Option<Aktion>,
    exit_ok: bool,
    pfad: Option<(Datei, String)>,
    pub capture: Option<PathBuf>,
    aufnahme: aufnahme::Aufnahme,
    frame: u32,
}
fn einstellung() -> Option<PathBuf> {
    let dir = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".config")))
    };
    dir.map(|x| x.join("KIONOV").join(ID).join("navigation.json"))
}
fn startziel(p: &Plan) -> Option<String> {
    if p.bezug.beispiel && p.index(FOKUS).is_some() {
        Some(FOKUS.into())
    } else {
        p.teile
            .iter()
            .find(|v| v.geschoss == p.aktiv)
            .map(|v| v.token.clone())
    }
}
impl App {
    pub fn neu(c: &Context, p: Plan, grat: bool, capture: Option<PathBuf>) -> Self {
        style(c);
        let mut menu = Menu::Auto;
        if capture.is_none() && !cfg!(test) {
            if let Some(b) = einstellung().and_then(|path| std::fs::read(path).ok()) {
                menu = serde_json::from_slice(&b).unwrap_or_default()
            }
        }
        let seite = if p.bezug.beispiel || p.lokal() {
            Seite::Arbeit
        } else {
            Seite::Modell
        };
        let wahl = startziel(&p);
        Self {
            ui: Workspace::new(c),
            rahmen: Rahmen::default(),
            module: Default::default(),
            agenten: agenten::Einrichtung::laden(if capture.is_none() && !cfg!(test) {
                einstellung().map(|p| p.with_file_name("ki.json"))
            } else {
                None
            }),
            agentenfach: true,
            raum: crate::raum::Raum::start(seite == Seite::Modell),
            menu,
            grat,
            seite,
            letzte: seite,
            details: false,
            schmal: false,
            vergleich: String::new(),
            platz: crate::arbeit::Platz::start(),
            stand: Stand::neu(&p),
            gesichert: Stand::neu(&p),
            datei_bestaetigt: false,
            plan: p,
            wahl,
            historie: Vec::new(),
            wieder: Vec::new(),
            ansicht: Ansicht::neu(),
            suche: Suche::default(),
            hinweis: None,
            auftrag: None,
            bestaetigung: None,
            exit_ok: false,
            pfad: None,
            capture,
            aufnahme: Default::default(),
            frame: 0,
        }
    }
    fn projekttext(&self) -> String {
        let s = &self.stand.system;
        if !self.plan.lokal() {
            return format!("{} · {}", self.plan.name, self.plan.bezug.revision);
        }
        let name = if s.name.trim().is_empty() {
            "Eigenes Tragwerk"
        } else {
            s.name.trim()
        };
        if s.revision.trim().is_empty() {
            name.into()
        } else {
            format!("{name} · {}", s.revision)
        }
    }
    fn offen(&self) -> bool {
        self.stand != self.gesichert
    }
    fn melden(&mut self, text: impl Into<String>, fehler: bool) {
        self.hinweis = Some((text.into(), fehler))
    }
    pub fn plan_3d(&mut self) {
        if self.plan.raummodell.vorhanden() {
            self.weg(Seite::Modell);
            self.ansicht.liste = false;
            self.rahmen.system = false;
            self.rahmen.vorschau = false;
            self.ansicht.raum = true;
        }
    }
    fn weg(&mut self, z: Seite) {
        self.raum.gross = false;
        self.raum.auswahl = None;
        if z != self.seite {
            self.letzte = self.seite;
            self.seite = z
        }
        self.details = false;
        self.hinweis = None;
    }
    fn merke(&mut self, vorher: Stand, titel: &str) {
        if self.stand == vorher {
            return;
        }
        if vorher.system != self.stand.system
            || vorher.bewehrung != self.stand.bewehrung
            || vorher.holzwerk != self.stand.holzwerk
        {
            self.agenten.wechsel();
        }
        if self.historie.len() == 80 {
            self.historie.remove(0);
        }
        self.historie.push(Schritt {
            vorher,
            titel: titel.into(),
        });
        self.wieder.clear();
    }
    fn rueck(&mut self, redo: bool) {
        let s = if redo {
            self.wieder.pop()
        } else {
            self.historie.pop()
        };
        if let Some(s) = s {
            self.agenten.wechsel();
            let vorher = std::mem::replace(&mut self.stand, s.vorher);
            if vorher.bewehrung != self.stand.bewehrung
                || vorher.holzwerk != self.stand.holzwerk
                || vorher.system != self.stand.system
            {
                self.module.neuladen()
            }
            if self.wahl.as_ref().is_some_and(|id| {
                self.plan.index(id).is_none()
                    && !self.stand.system.teile.iter().any(|t| t.id == *id)
            }) {
                self.wahl = None;
            }
            self.rahmen.letzter = None;
            if vorher.gespraech != self.stand.gespraech {
                self.platz.verlauf_laden(&self.stand);
            }
            let name = s.titel;
            self.melden(
                format!(
                    "{} · {name}",
                    if redo {
                        "Wiederhergestellt"
                    } else {
                        "Zurückgenommen"
                    }
                ),
                false,
            );
            let neu = Schritt {
                vorher,
                titel: name,
            };
            if redo {
                self.historie.push(neu)
            } else {
                self.wieder.push(neu)
            }
        }
    }
    fn empfehlung(&self) -> String {
        if self.plan.bezug.beispiel {
            self.stand.fach.empfehlung()
        } else {
            fach::pruefe(&self.plan)
        }
    }
    fn agent(&mut self) {
        let alt = self.stand.clone();
        if let Err(e) = self.plan.aktuell() {
            self.melden(e, true);
            return;
        }
        let text = self.empfehlung();
        if self.plan.bezug.beispiel {
            self.stand.fach = alt.fach.vorschlag();
        }
        if self.plan.bezug.beispiel {
            self.stand.fach.bilanz.agent(&self.plan);
        }
        self.stand.vorschlag = Some(text);
        self.stand.markierung = self.wahl.clone();
        self.merke(alt, "KI-Agent · Prüfvorschlag");
        self.melden(
            "Lokaler Vorschlag im Entwurf. Keine Freigabe oder Übertragung.",
            false,
        );
    }
    pub fn wiederherstellen(&mut self, s: Stand) {
        self.agenten.wechsel();
        self.platz.wechsel(None);
        self.platz.verlauf_laden(&s);
        self.rahmen = Rahmen::default();
        self.module = Default::default();
        self.raum = crate::raum::Raum::default();
        self.ansicht = Ansicht::neu();
        if let Some(id) = crate::nachweise::einstieg(&s) {
            self.platz.fachseite(id);
        }
        self.stand = s.clone();
        self.gesichert = s;
        self.datei_bestaetigt = true;
        self.historie.clear();
        self.wieder.clear();
        self.wahl = self
            .stand
            .markierung
            .clone()
            .or_else(|| startziel(&self.plan));
        self.module.einstieg(&self.stand, self.wahl.as_deref());
        if let Some(v) = self.auswahl() {
            self.plan.aktiv = v.geschoss;
        }
        self.weg(Seite::Arbeit);
        if self.plan.lokal() {
            self.melden("Lokalen Tragwerksentwurf geöffnet.", false)
        } else {
            self.melden("Entwurf zum aktuellen PLAN-Stand geöffnet.", false)
        }
    }
    fn neuer_stand(&mut self, p: Plan) {
        let seite = if p.bezug.beispiel || p.lokal() {
            Seite::Arbeit
        } else {
            Seite::Modell
        };
        self.wahl = startziel(&p);
        self.vergleich = crate::bilanz::vergleich(&self.plan, &p);
        let migration = if p.pfad.is_some()
            && self.plan.pfad.is_some()
            && !self.vergleich.is_empty()
            && p.bezug != self.plan.bezug
        {
            Some(self.stand.system.fortschreiben(&self.plan, &p))
        } else {
            None
        };
        let mut raum = crate::raum::Raum::start(seite == Seite::Modell);
        if migration.is_some() {
            raum.vor_revision(&self.plan, &self.stand.system, &p);
        }
        self.agenten.wechsel();
        self.platz
            .wechsel(migration.as_ref().map(|_| self.plan.bezug.revision.clone()));
        self.rahmen = Rahmen::default();
        self.module = Default::default();
        self.plan = p;
        let mut neu = Stand::neu(&self.plan);
        if migration.is_some() {
            crate::module::bei_revision(&self.stand, &mut neu, &self.plan)
        }
        if let Some(s) = migration {
            self.rahmen.agent = true;
            self.platz
                .migration(&neu.system, &self.plan, s, &self.stand);
        }
        self.stand = neu;
        self.gesichert = self.stand.clone();
        self.gesichert.facharchiv.clear();
        self.datei_bestaetigt = false;
        self.historie.clear();
        self.wieder.clear();
        self.ansicht = Ansicht::neu();
        self.suche = Suche::default();
        self.weg(seite);
        self.raum = raum;
        self.letzte = seite;
    }
    fn anfordern(&mut self, aktion: Aktion, c: &Context) {
        if self.auftrag.is_some() {
            self.melden("Bitte den laufenden Import beenden oder abbrechen.", true);
            return;
        }
        if self.offen() && !matches!(aktion, Aktion::Oeffnen(Datei::Speichern)) {
            self.bestaetigung = Some(aktion);
            return;
        }
        self.start(aktion, c)
    }
    fn start(&mut self, aktion: Aktion, c: &Context) {
        match aktion {
            Aktion::Neu => self.neuer_stand(Plan::neu()),
            Aktion::Beispiel => self.neuer_stand(Plan::beispiel()),
            Aktion::Schliessen => {
                self.exit_ok = true;
                c.send_viewport_cmd(ViewportCommand::Close)
            }
            Aktion::Pfad(p) => self.datei(
                if p.extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case("json"))
                {
                    Datei::Entwurf
                } else {
                    Datei::Plan
                },
                &p,
                c,
            ),
            Aktion::Oeffnen(art) => {
                #[cfg(windows)]
                {
                    let picker = rfd::FileDialog::new();
                    let pfad = match art {
                        Datei::Plan => picker.add_filter("KIONOV.plan", &["kplan"]).pick_file(),
                        Datei::Entwurf => picker.add_filter("Fachentwurf", &["json"]).pick_file(),
                        Datei::Speichern => picker
                            .add_filter("Fachentwurf", &["json"])
                            .set_file_name(format!("KIONOV-{ID}-Entwurf.json"))
                            .save_file(),
                    };
                    if let Some(path) = pfad {
                        self.datei(art, &path, c)
                    }
                }
                #[cfg(not(windows))]
                {
                    self.pfad = Some((art, String::new()));
                }
            }
        }
    }
    fn datei(&mut self, art: Datei, path: &Path, c: &Context) {
        match art {
            Datei::Speichern => match entwurf::speichern(path, &self.plan, &self.stand) {
                Ok(_) => {
                    self.gesichert = self.stand.clone();
                    self.datei_bestaetigt = true;
                    self.melden("Entwurf lokal gespeichert und wieder eingelesen.", false)
                }
                Err(e) => self.melden(e, true),
            },
            Datei::Entwurf => {
                match crate::module::fremd(path) {
                    Ok(Some(id)) => {
                        let r = self.fach_laden(id, path);
                        if let Err(e) = r {
                            self.melden(e, true)
                        }
                        return;
                    }
                    Err(e) => {
                        self.melden(e, true);
                        return;
                    }
                    Ok(None) => {}
                }
                let lokal = entwurf::lokal(path);
                match entwurf::lesen(path, lokal.as_ref().unwrap_or(&self.plan)) {
                    Ok(s) => {
                        if let Some(p) = lokal {
                            self.neuer_stand(p)
                        }
                        self.wiederherstellen(s);
                    }
                    Err(e) => self.melden(e, true),
                }
            }
            Datei::Plan => {
                let (tx, result) = mpsc::channel();
                let stop = Arc::new(AtomicBool::new(false));
                let flag = stop.clone();
                let path = path.to_owned();
                let ctx = c.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(Plan::oeffnen(&path, &flag));
                    ctx.request_repaint();
                });
                self.auftrag = Some(Arbeit { result, stop });
                self.hinweis = None;
            }
        }
    }
    fn import(&mut self) {
        if let Some(arbeit) = &self.auftrag {
            let stop = arbeit.stop.load(Ordering::Relaxed);
            let r = match arbeit.result.try_recv() {
                Ok(r) => r,
                Err(mpsc::TryRecvError::Empty) => return,
                Err(_) => Err("Import beendet.".to_owned()),
            };
            self.auftrag = None;
            if stop {
                self.melden(
                    "Import abgebrochen. Der vorherige Stand bleibt geöffnet.",
                    false,
                );
                return;
            }
            match r {
                Ok(p) => {
                    self.neuer_stand(p);
                    self.melden("PLAN-Stand gelesen und Prüfsumme bestätigt.", false)
                }
                Err(e) => self.melden(e, true),
            }
        }
    }
    fn auswahl(&self) -> Option<&crate::plan::Bauteil> {
        self.wahl
            .as_ref()
            .and_then(|key| self.plan.index(key))
            .map(|i| &self.plan.teile[i])
    }
    fn suchstart(&mut self, c: &Context) {
        self.suche.focus = c.memory(|m| m.focused());
        self.suche.offen = true;
        self.suche.neu = true;
        self.suche.treffer = 0;
    }
    fn suchende(&mut self, c: &Context) {
        self.suche.offen = false;
        if let Some(id) = self.suche.focus.take() {
            c.memory_mut(|m| m.request_focus(id));
        }
    }
    fn treffer(&self) -> Vec<(String, Seite, Option<usize>, Option<usize>)> {
        let q = self.suche.wort.trim().to_lowercase();
        let mut v = Vec::new();
        let direkt = if q.is_empty() {
            None
        } else {
            self.plan
                .teile
                .iter()
                .position(|t| t.token.eq_ignore_ascii_case(&q))
        };
        if let Some(i) = direkt {
            let e = &self.plan.teile[i];
            v.push((
                format!("{} · {}", e.label(), self.plan.ebenen[e.geschoss]),
                Seite::Modell,
                Some(i),
                None,
            ));
        }
        let mut direkt_lokal = None;
        if !q.is_empty() && !self.plan.bezug.beispiel {
            if direkt.is_none() {
                for (i, t) in self.stand.system.teile.iter().enumerate() {
                    if t.id.to_lowercase() == q && self.plan.index(&t.id).is_none() {
                        direkt_lokal = Some(i);
                        v.push((
                            format!("{} · {}", t.id, t.geschoss),
                            Seite::Arbeit,
                            Some(i + self.plan.teile.len()),
                            None,
                        ));
                        break;
                    }
                }
            }
            let mut teilweise = Vec::new();
            for (i, a) in self.stand.raumansichten.iter().enumerate() {
                let name = a.name().to_lowercase();
                if name.contains(&q) {
                    let eintrag = (
                        format!("3D-Ansicht · {}", a.name()),
                        self.seite,
                        None,
                        Some(3000 + i),
                    );
                    if name == q {
                        v.push(eintrag)
                    } else {
                        teilweise.push(eintrag)
                    }
                }
            }
            if let Some(m) = self.platz.bildnetz(&self.stand.system.bestaetigt) {
                for (i, fall) in m.faelle.iter().enumerate() {
                    let name = fall.to_lowercase();
                    if name == q || teilweise.len() < 10 && name.contains(&q) {
                        let eintrag = (
                            format!("3D · Fall {fall} · {}", m.familie(i)),
                            self.seite,
                            None,
                            Some(4000 + i),
                        );
                        if name == q {
                            v.push(eintrag);
                        } else {
                            teilweise.push(eintrag);
                        }
                    }
                }
            }
            v.extend(teilweise.into_iter().take(10));
        }
        v.extend(self.befehle(&q));
        for (titel, z) in [
            (BEREICH, Seite::Arbeit),
            ("Projektstand", Seite::Projekt),
            ("PLAN-Modell", Seite::Modell),
            ("Verlauf", Seite::Verlauf),
            ("Hilfe", Seite::Hilfe),
        ] {
            if format!("{titel} {}", z.titel()).to_lowercase().contains(&q) {
                v.push((titel.into(), z, None, None))
            }
        }
        if !self.plan.bezug.beispiel && !q.is_empty() {
            for f in crate::nachweise::liste(&self.stand)
                .into_iter()
                .filter(|a| a.passt(&q))
            {
                if v.len() >= 10 {
                    break;
                }
                v.push((
                    format!("{} · {}", f.gruppe, f.name),
                    Seite::Arbeit,
                    None,
                    Some(f.id),
                ));
            }
        }
        for (i, e) in self.plan.teile.iter().enumerate() {
            if v.len() >= 10 {
                break;
            }
            if direkt == Some(i) {
                continue;
            }
            let name = format!("{} · {}", e.label(), self.plan.ebenen[e.geschoss]);
            if q.is_empty() || name.to_lowercase().contains(&q) {
                v.push((name, Seite::Modell, Some(i), None));
            }
        }
        if !self.plan.bezug.beispiel {
            for (i, t) in self.stand.system.teile.iter().enumerate() {
                if v.len() >= 10 {
                    break;
                }
                if Some(i) != direkt_lokal
                    && self.plan.index(&t.id).is_none()
                    && t.id.to_lowercase().contains(&q)
                {
                    v.push((
                        format!("{} · {}", t.id, t.geschoss),
                        Seite::Arbeit,
                        Some(i + self.plan.teile.len()),
                        None,
                    ));
                }
            }
        }
        if !q.is_empty() && !self.plan.bezug.beispiel {
            v.push((
                "KI-Agent fragen … · Text als Entwurf einsetzen".into(),
                self.seite,
                None,
                Some(self.freitext()),
            ));
        }
        v
    }
    fn suche(&mut self, c: &Context) {
        let response = Modal::new(Id::new("Suchdialog")).show(c, |ui| {
            ui.set_width((c.screen_rect().width() - 70.).clamp(240., 500.));
            ui.label(title("Im Projekt suchen", 20.));
            ui.label(txt(
                "Bauteil, Ansicht, Werkzeug oder Fall · ↑↓ wählen · Eingabe öffnen · Esc zurück",
            ));
            let edit = ui.add_sized(
                [ui.available_width(), 40.],
                TextEdit::singleline(&mut self.suche.wort)
                    .hint_text("z. B. Wand, Biegemoment My oder UZ-04"),
            );
            if self.suche.neu {
                edit.request_focus();
                self.suche.neu = false;
            }
            if edit.changed() {
                self.suche.treffer = 0;
            }
            let zusatz = self.fachsuchen(&self.suche.wort);
            let mut hit = self.treffer();
            let start = hit
                .iter()
                .take_while(|(_, _, i, _)| i.is_some())
                .count()
                .min(1);
            hit.splice(
                start..start,
                zusatz
                    .iter()
                    .map(|z| (z.name.clone(), Seite::Arbeit, None, None)),
            );
            let n = hit.len().max(1);
            if c.input(|i| i.key_pressed(Key::ArrowDown)) {
                self.suche.treffer = (self.suche.treffer + 1) % n
            }
            if c.input(|i| i.key_pressed(Key::ArrowUp)) {
                self.suche.treffer = (self.suche.treffer + n - 1) % n
            }
            if hit.is_empty() {
                ui.label("Keine Treffer. Verkürze die Eingabe oder suche nach einer Objektart.");
            }
            let mut action = None;
            ScrollArea::vertical()
                .max_height(c.screen_rect().height() - 230.)
                .show(ui, |ui| {
                    for (i, (s, z, idx, fach)) in hit.iter().enumerate() {
                        let sel = i == self.suche.treffer;
                        let a =
                            ui.add_sized([ui.available_width(), 38.], SelectableLabel::new(sel, s));
                        if sel {
                            a.scroll_to_me(None);
                        }
                        if a.clicked() || sel && c.input(|q| q.key_pressed(Key::Enter)) {
                            action = Some((i, *z, *idx, *fach));
                        }
                    }
                });
            if let Some((i, z, index, fach)) = action {
                if let Some(f) = i.checked_sub(start).and_then(|j| zusatz.get(j)) {
                    self.suchende(c);
                    self.fund_oeffnen(f);
                    return;
                }
                if let Some(id) = fach {
                    if id >= 1000 {
                        self.suchende(c);
                        self.suchwerkzeug(id);
                        return;
                    }
                    self.suchende(c);
                    self.fach_oeffnen(id);
                    return;
                }
                let im_raum = index.is_some() && self.mit_raum();
                if let Some(i) = index {
                    self.rahmen.agent = false;
                    self.rahmen.zu = false;
                    self.rahmen.vorschau = false;
                    if i >= self.plan.teile.len() {
                        self.wahl = Some(
                            self.stand.system.teile[i - self.plan.teile.len()]
                                .id
                                .clone(),
                        );
                        if !im_raum {
                            self.platz.bauteile();
                        }
                    } else {
                        let e = &self.plan.teile[i];
                        self.rahmen.vorschau = false;
                        self.rahmen.system = false;
                        self.wahl = Some(e.token.clone());
                        self.plan.aktiv = e.geschoss;
                        self.ansicht.zoom = 1.;
                        self.ansicht.verschiebung = Vec2::ZERO;
                        self.ansicht.liste = false
                    }
                }
                if im_raum {
                    if let Some(ref id) = self.wahl {
                        self.raum.finden(id, &self.stand.system, true);
                    }
                } else {
                    self.weg(z);
                }
                self.suchende(c)
            }
        });
        if response.should_close() {
            self.suchende(c)
        }
    }
    fn kopf(&mut self, c: &Context) {
        let breite = c.screen_rect().width();
        TopBottomPanel::top("kopf")
            .exact_height(60.)
            .frame(
                Frame::new()
                    .fill(WHITE)
                    .inner_margin(Margin::symmetric(12, 0)),
            )
            .show(c, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.set_height(59.);
                    if self
                        .ui
                        .control(ui, 0, "Navigation wechseln", false)
                        .clicked()
                    {
                        self.menu =
                            if self.menu == Menu::Auto && self.arbeitsplatz() && breite >= 980. {
                                Menu::Text
                            } else {
                                self.modus(c).next(breite, false)
                            };
                        if !cfg!(test) && self.capture.is_none() {
                            if let Some(p) = einstellung() {
                                let saved =
                                    std::fs::create_dir_all(p.parent().unwrap()).and_then(|_| {
                                        std::fs::write(&p, serde_json::to_vec(&self.menu)?)
                                    });
                                if saved.is_err() {
                                    self.melden("Menü nur für dieses Fenster geändert.", true)
                                }
                            }
                        }
                    }
                    self.ui
                        .brand(ui, if self.grat { ID } else { ZUSATZ }, self.grat);
                    ui.add_space(if breite > 1050. { 24. } else { 4. });
                    if self
                        .ui
                        .search(ui, ((breite - 850.) * 0.72).clamp(40., 382.))
                        .clicked()
                    {
                        self.suchstart(c)
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .button(if breite < 860. {
                                "Sichern"
                            } else {
                                "Entwurf sichern"
                            })
                            .on_hover_text("Neue Fachdatei schreiben · Strg+S")
                            .clicked()
                        {
                            self.anfordern(Aktion::Oeffnen(Datei::Speichern), c)
                        }
                        ui.menu_button("Öffnen", |ui| {
                            for (s, a) in [
                                ("Neues Tragwerk", Aktion::Neu),
                                ("PLAN-Datei …", Aktion::Oeffnen(Datei::Plan)),
                                ("Fachentwurf …", Aktion::Oeffnen(Datei::Entwurf)),
                                ("Campus Lindenhof · Beispiel", Aktion::Beispiel),
                            ] {
                                if ui.button(s).clicked() {
                                    ui.close_menu();
                                    self.anfordern(a, c)
                                }
                            }
                        });
                        if self.schmal
                            && ui
                                .button(if self.details { "Zurück" } else { "Details" })
                                .clicked()
                        {
                            self.details = !self.details
                        }
                        if breite >= 1060. {
                            let text = if self.plan.lokal() {
                                self.projekttext()
                            } else {
                                format!("KIONOV.plan  ·  {}", self.plan.bezug.revision)
                            };
                            if ui
                                .add(
                                    Label::new(RichText::new(text).font(sem(13.)).color(TEAL))
                                        .truncate()
                                        .sense(Sense::click()),
                                )
                                .on_hover_text("Projektstand anzeigen")
                                .clicked()
                            {
                                self.weg(Seite::Projekt)
                            }
                        }
                    });
                });
            });
    }
    fn fuss(&mut self, c: &Context) {
        TopBottomPanel::bottom("status")
            .exact_height(34.)
            .frame(
                Frame::new()
                    .fill(WHITE)
                    .inner_margin(Margin::symmetric(16, 0)),
            )
            .show(c, |ui| {
                ui.horizontal_centered(|ui| {
                    let p = &self.plan;
                    let status = if self.offen() {
                        "Ungesicherter Entwurf"
                    } else if self.datei_bestaetigt {
                        "Lokal gesichert"
                    } else {
                        if p.lokal() {
                            "Neu"
                        } else {
                            "Unverändert"
                        }
                    };
                    let quelle = if p.bezug.beispiel {
                        "Beispieldaten"
                    } else {
                        if p.lokal() {
                            "Lokales Tragwerk"
                        } else {
                            "KPLAN · nur lesen"
                        }
                    };
                    ui.label(RichText::new(quelle).font(sem(12.)).color(TEAL));
                    ui.separator();
                    ui.label(if self.offen() {
                        txt(status).color(WARNUNG)
                    } else {
                        txt(status)
                    });
                    ui.separator();
                    ui.add(
                        Label::new(txt(if p.lokal() {
                            self.projekttext()
                        } else {
                            format!("{} / {}", self.projekttext(), p.ebenen[p.aktiv])
                        }))
                        .truncate(),
                    );
                    if !self.schmal {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.add(
                                Label::new(txt(format!(
                                    "Lokaler Entwurf  ·  {}",
                                    self.agenten.titel()
                                )))
                                .truncate(),
                            );
                        });
                    }
                });
            });
    }
    fn nav(&mut self, c: &Context) {
        let mode = self.modus(c);
        if mode == Menu::Aus {
            if c.screen_rect().width() < 980. {
                TopBottomPanel::top("einklappen")
                    .exact_height(46.)
                    .frame(
                        Frame::new()
                            .fill(NAVY)
                            .inner_margin(Margin::symmetric(12, 0)),
                    )
                    .show(c, |ui| {
                        ui.horizontal_centered(|ui| {
                            ui.menu_button(RichText::new("Bereiche").color(INK), |ui| {
                                ui.set_min_width(210.);
                                ui.spacing_mut().item_spacing.y = 3.;
                                ScrollArea::vertical()
                                    .id_salt("Bereichswahl")
                                    .max_height((c.screen_rect().height() - 138.).max(200.))
                                    .show(ui, |ui| self.kompaktmenue(ui));
                            });
                            ui.label(
                                RichText::new(if self.details {
                                    if self.rahmen.agent {
                                        "KI-Agent"
                                    } else {
                                        "Eigenschaften"
                                    }
                                } else if self.seite == Seite::Arbeit {
                                    if self.plan.bezug.beispiel {
                                        "Rechenprobe P27"
                                    } else {
                                        crate::nachweise::gruppe(self.platz.seite())
                                    }
                                } else {
                                    self.seite.titel()
                                })
                                .font(sem(13.))
                                .color(WHITE),
                            );
                        });
                    });
            }
            return;
        }
        let text = mode == Menu::Text;
        SidePanel::left("bereiche")
            .resizable(false)
            .exact_width(mode.width())
            .frame(
                Frame::new()
                    .fill(NAVY)
                    .inner_margin(Margin::symmetric(12, 18)),
            )
            .show(c, |ui| {
                ScrollArea::vertical().id_salt("nav").show(ui, |ui| {
                    self.fachnavigation(ui, text);
                });
            });
    }
    fn seitenleiste(&mut self, ui: &mut Ui) {
        ui.set_width(ui.available_width());
        if !self.arbeitsplatz() {
            ui.horizontal(|ui| {
                if ui
                    .selectable_label(!self.rahmen.agent, "Eigenschaften")
                    .clicked()
                {
                    self.rahmen.agent = false;
                    self.rahmen.vorschau = false;
                }
                if ui.selectable_label(self.rahmen.agent, "KI-Agent").clicked() {
                    self.rahmen.agent = true;
                    self.rahmen.fokus = true;
                }
            });
            ui.separator();
        }
        let demo = self.plan.bezug.beispiel && self.seite == Seite::Arbeit;
        if !self.rahmen.agent {
            ui.label(RichText::new("AUSWAHL").font(sem(11.5)).color(SUB));
            if demo {
                ui.label(title(OBJEKT, 19.));
                ui.label(txt(QUELLE));
                if let Some(id) = &self.wahl {
                    ui.label(bold(id, 14.));
                }
                ui.add_space(6.);
                for (name, value) in self.stand.fach.fakten() {
                    textzeile(ui, name, &value);
                }
            } else if self.plan.lokal() {
                if let Some(t) = self
                    .stand
                    .system
                    .teile
                    .iter()
                    .find(|t| Some(&t.id) == self.wahl.as_ref())
                {
                    ui.label(title(&t.id, 18.));
                } else {
                    ui.label("Eigenes Tragwerk");
                }
            } else if let Some(v) = self.auswahl() {
                ui.label(title(&v.art, 20.));
                ui.label(txt(&v.token));
                textzeile(ui, "Ebene", &self.plan.ebenen[v.geschoss]);
                if v.laenge() > 0. && v.art != "Decke" {
                    textzeile(ui, "Länge", &format!("{} m", zahl(v.laenge(), 3)));
                }
                if v.dicke > 0. {
                    textzeile(
                        ui,
                        "Breite / Dicke",
                        &format!("{} mm", zahl(1000. * v.dicke, 0)),
                    );
                }
                if v.hoehe > 0. {
                    textzeile(ui, "Höhe", &format!("{} m", zahl(v.hoehe, 2)));
                }
                if let Some(host) = &v.bezug {
                    textzeile(ui, "Wand", host)
                }
            } else {
                ui.label(title("Projekt", 19.));
                ui.label(&self.plan.name);
            }
            textzeile(
                ui,
                "Quelle",
                &if self.plan.lokal() {
                    "Lokales Tragwerk".into()
                } else {
                    format!("PLAN · {}", self.plan.bezug.revision)
                },
            );
            if !self.plan.bezug.beispiel {
                let befund = self.mit_raum() && self.raum.fachinfo(ui, self.wahl.as_deref());
                let (auszug, sprung) =
                    if self.mit_raum() && !self.rahmen.vorschau && self.raum.modus.result() {
                        self.platz.ergebnisleiste(
                            ui,
                            &mut self.raum,
                            &self.stand.system.bestaetigt,
                            &mut self.wahl,
                        )
                    } else {
                        (false, false)
                    };
                if sprung {
                    self.details = false;
                    if let Some(v) = self.auswahl() {
                        self.plan.aktiv = v.geschoss;
                    }
                    return;
                }
                self.raumdaten(ui);
                self.tabelle(ui);
                if self.wahl.is_none() && !befund && !auszug {
                    ui.label(txt("Wähle ein Bauteil im Modell oder Projektbrowser."));
                }
            }
            if ui
                .button("KI-Agent fragen …")
                .on_hover_text("Strg+J")
                .clicked()
            {
                self.werkzeug(Werkzeug::Agent)
            }
        } else {
            ui.add_space(6.);
            ui.separator();
            ui.add_space(7.);
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(21., 21.), Sense::hover());
                for (at, radius) in [
                    (r.center() + vec2(-2., 2.), 8.),
                    (r.right_top() + vec2(-4., 4.), 3.8),
                ] {
                    for i in 0..4 {
                        let a = Vec2::angled(std::f32::consts::FRAC_PI_2 * i as f32);
                        let b = a.rot90();
                        ui.painter().add(Shape::convex_polygon(
                            vec![
                                at,
                                at + radius * a,
                                at + (a + b) * radius * 0.26,
                                at + radius * b,
                            ],
                            TEAL,
                            Stroke::NONE,
                        ));
                    }
                }
                ui.label(title("KI-Agent", 19.));
                ui.label(txt(self.platz.status()));
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(txt(self.agenten.titel()));
                if ui.link("Einstellungen").clicked() {
                    self.agenten.oeffnen()
                }
            });
            if !self.plan.bezug.beispiel {
                if self.fachagent(ui) {
                    return;
                }

                let alt = self.stand.clone();
                if let Some(id) = &self.wahl {
                    let bezug = self
                        .auswahl()
                        .map(|t| format!("{} · {}", t.label(), self.plan.ebenen[t.geschoss]))
                        .or_else(|| {
                            self.stand
                                .system
                                .teile
                                .iter()
                                .find(|t| t.id == *id)
                                .map(|t| format!("{} · {}", id, t.geschoss))
                        })
                        .unwrap_or_else(|| id.clone());
                    ui.horizontal_wrapped(|ui| {
                        ui.selectable_value(&mut self.rahmen.ganz, false, "Auswahl");
                        ui.selectable_value(&mut self.rahmen.ganz, true, "Gesamtmodell");
                    });
                    if !self.rahmen.ganz {
                        ui.label(txt(bezug));
                    }
                }
                let fokus = if self.rahmen.ganz {
                    None
                } else {
                    self.wahl.as_deref()
                };
                if self.rahmen.fokus {
                    self.platz.fokus();
                    self.rahmen.fokus = false;
                }
                self.platz.agent(ui, &self.plan, &mut self.stand, fokus);
                if self.platz.vorschau(&self.plan, &self.stand).is_some() {
                    if ui
                        .button(if self.rahmen.vorschau {
                            "Vorher anzeigen"
                        } else {
                            "Nachher anzeigen"
                        })
                        .clicked()
                    {
                        self.rahmen.vorschau = !self.rahmen.vorschau;
                        self.rahmen.system = true;
                        if self.seite == Seite::Modell && !self.raum.gross {
                            self.werkzeug(Werkzeug::Einpassen)
                        } else {
                            self.werkzeug(Werkzeug::Raumansicht);
                            self.raum.einpassen();
                        }
                    }
                } else {
                    self.rahmen.vorschau = false;
                }
                if alt != self.stand {
                    let uebernahme =
                        alt.system != self.stand.system || alt.vorschlag != self.stand.vorschlag;
                    self.merke(
                        alt,
                        if uebernahme {
                            "KI-Agent · Systemvorschlag"
                        } else {
                            "KI-Agent · Gespräch"
                        },
                    );
                    if uebernahme {
                        self.weg(Seite::Arbeit);
                    }
                }
            } else {
                let frage = if demo {
                    AUFTRAG
                } else {
                    "Welche Daten aus PLAN kann ich hier verwenden?"
                };
                Frame::new()
                    .fill(PAPER)
                    .corner_radius(10)
                    .inner_margin(12)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(bold(frage, 13.));
                    });
                let hint = if demo {
                    self.empfehlung()
                } else {
                    fach::pruefe(&self.plan)
                };
                ui.add_space(3.);
                ui.label(&hint);
                ui.add_space(4.);
                if primary(
                    ui,
                    if demo {
                        AKTION
                    } else {
                        if self.plan.bezug.beispiel {
                            "Prüfhinweis vormerken"
                        } else {
                            "Zuordnung übernehmen"
                        }
                    },
                )
                .clicked()
                {
                    if demo || !self.plan.bezug.beispiel {
                        self.agent()
                    } else {
                        let alt = self.stand.clone();
                        self.stand.vorschlag = Some(hint);
                        self.stand.markierung = self.wahl.clone();
                        self.merke(alt, "KI-Agent · Modellhinweis");
                    }
                }
            }
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(!self.historie.is_empty(), Button::new("Rückgängig"))
                .on_hover_text("Letzten Schritt rückgängig machen")
                .clicked()
            {
                self.rueck(false)
            }
            if ui
                .add_enabled(!self.wieder.is_empty(), Button::new("Wiederholen"))
                .clicked()
            {
                self.rueck(true)
            }
        });
        if let Some(t) = &self.stand.vorschlag {
            ui.label(RichText::new("Im Entwurf").font(sem(13.)).color(GUT));
            ui.label(txt(t));
        }
        if demo {
            ui.label(txt("Lokale Regeln · P27"));
        }
        ui.separator();
        ui.add_space(3.);
        ui.label(bold("Eigene Notiz", 14.));
        let alt = self.stand.clone();
        let resp = ui.add(
            TextEdit::multiline(&mut self.stand.notiz)
                .desired_width(f32::INFINITY)
                .desired_rows(3)
                .char_limit(12000)
                .hint_text("Was soll als Nächstes geprüft werden?"),
        );
        if resp.changed() {
            if !self
                .historie
                .last()
                .is_some_and(|s| s.titel == "Notiz" && self.gesichert != alt)
            {
                self.merke(alt, "Notiz");
            } else {
                self.wieder.clear()
            }
        }
        if self.schmal && ui.button("Zur Arbeitsfläche").clicked() {
            self.details = false;
        }
    }
    fn auswertung(&mut self, ui: &mut Ui) {
        if let Some(i) = crate::auswertung::zeigen(ui, &self.plan) {
            self.plan.aktiv = i;
            self.ansicht = Ansicht::neu();
            self.wahl = self
                .plan
                .teile
                .iter()
                .find(|t| t.geschoss == i)
                .map(|t| t.token.clone());
            self.weg(Seite::Modell);
        }
    }
    fn fachbereich(&mut self, ui: &mut Ui) {
        if !self.vergleich.is_empty() {
            ui.colored_label(WARNUNG, &self.vergleich);
        }
        let alt = self.stand.clone();
        if (34..=37).contains(&self.platz.seite()) {
            self.fachmodul(ui)
        } else {
            let aus_plan = self.platz.seite() == 39;
            self.platz
                .zeigen(ui, &self.plan, &mut self.stand, &mut self.wahl);
            if aus_plan && self.platz.seite() == 34 {
                self.module.flaechenziel();
            }
        }
        let titel = match self.platz.seite() {
            34 => "Bewehrung",
            35 => "Holzwerkplanung",
            36 => "Ausführung",
            37 => "Dokumentation",
            38 => "Feld- und Schnittprüfung",
            39 => "Nachweisplan",
            40 => "Setzungslinien",
            _ => "Fachmodell",
        };
        if self.stand != alt {
            if !(ui.input(|i| i.pointer.any_down())
                && self.historie.last().is_some_and(|s| s.titel == titel)
                && self.gesichert != alt)
            {
                self.merke(alt, titel)
            } else {
                self.wieder.clear()
            }
        } else {
            if self
                .stand
                .bewehrung
                .as_ref()
                .zip(alt.bewehrung.as_ref())
                .is_none_or(|(a, b)| a.daten.gleicher_dialog(&b.daten))
            {
                self.stand.bewehrung = alt.bewehrung;
            }
            self.stand.holzwerk = alt.holzwerk;
        }

        if self.platz.seite() == 0 && self.stand.system.teile.is_empty() {
            ui.horizontal_wrapped(|ui| {
                for w in [Werkzeug::Stab, Werkzeug::Flaeche] {
                    if ui.button(w.name()).clicked() {
                        self.werkzeug(w);
                    }
                }
                if self.plan.lokal() && ui.button("PLAN-Datei öffnen …").clicked() {
                    self.anfordern(Aktion::Oeffnen(Datei::Plan), ui.ctx());
                }
            });
        }
    }
    fn modellansicht(&mut self, ui: &mut Ui) {
        if self.fachmodell() {
            let system = &self.stand.system;
            let neu = self
                .platz
                .vorschau(&self.plan, &self.stand)
                .filter(|_| self.rahmen.vorschau);
            let mut ansicht = neu
                .unwrap_or(system)
                .grundriss(&self.plan, self.platz.ebene);
            let alt = neu.map(|_| system.grundriss(&self.plan, self.platz.ebene));
            self.ansicht.geaendert.clear();
            if let Some(neu) = neu {
                let vorher: std::collections::HashMap<_, _> =
                    system.teile.iter().map(|t| (&t.id, t)).collect();
                for t in &neu.teile {
                    if vorher.get(&t.id).copied() != Some(t) {
                        self.ansicht.geaendert.insert(t.id.clone());
                    }
                }
                ui.label(
                    bold(
                        "KI-Agent · Vorschau · Änderungen in Türkis, bisherige Lage gestrichelt",
                        13.,
                    )
                    .color(TEAL),
                );
            }
            self.ansicht
                .zeichnen(ui, &mut ansicht, &mut self.wahl, alt.as_ref());
            self.platz.ebene = ansicht.aktiv;
        } else {
            self.ansicht
                .zeichnen(ui, &mut self.plan, &mut self.wahl, None)
        }
        if self.ansicht.fragen {
            self.ansicht.fragen = false;
            self.rahmen.ganz = false;
            self.werkzeug(Werkzeug::Agent)
        }
    }
    fn inhalt(&mut self, ui: &mut Ui, c: &Context) {
        let seite = self.seite;
        if !self.arbeitsplatz() {
            ui.label(txt(format!(
                "{}    /    {}",
                self.projekttext(),
                if self.plan.bezug.beispiel {
                    "Beispielprojekt"
                } else {
                    if self.plan.lokal() {
                        "Lokal"
                    } else {
                        "KIONOV.plan"
                    }
                }
            )));
            let headline = seite.titel();
            ui.label(title(headline, if self.schmal { 24. } else { 29. }));
            ui.add_space(10.);
        }
        let rahmen = if self.arbeitsplatz() {
            Frame::new().fill(WHITE).inner_margin(10)
        } else {
            card()
        };
        rahmen.show(ui,|ui|{
            ui.set_width(ui.available_width());
            match seite{
                Seite::Arbeit if self.plan.bezug.beispiel=>{
                    let alt=self.stand.clone();
                    self.stand.fach.zeigen(ui,&self.plan,&mut self.wahl,&mut self.raum);
                    if self.stand!=alt{
                        self.stand.vorschlag=None;
                        if !(ui.input(|i|i.pointer.any_down())&&self.historie.last().is_some_and(|s|s.titel=="Fachwerte")&&self.gesichert!=alt){
                           self.merke(alt,"Fachwerte")
                        }else{self.wieder.clear()}
                    }
                    ui.add_space(6.);ui.label(txt(GRENZE));
                }
                Seite::Arbeit=>self.fachbereich(ui),
                Seite::Modell=>self.modellansicht(ui),
                Seite::Projekt=>{
                    ui.label(title(&self.projekttext(),21.));
                    let p=&self.plan;
                    for (n,v) in [("Quelle",if p.bezug.beispiel{"Katalogbeispiel"}else if p.lokal(){"Lokales Tragwerk"}else{"KIONOV.plan · Format 2"}),("Projektkennung",p.bezug.projekt_id.as_str()),("Revision",p.bezug.revision.as_str())]{textzeile(ui,n,v);}
                    ui.label(txt("Prüfwert des Stands"));ui.add(Label::new(RichText::new(&p.bezug.digest).monospace().size(12.)).wrap());
                    ui.add_space(8.);
                    ui.horizontal_wrapped(|ui|{
                       if ui.button("PLAN-Datei öffnen").clicked(){self.anfordern(Aktion::Oeffnen(Datei::Plan),c)}
                       if ui.button("Entwurf laden").clicked(){self.anfordern(Aktion::Oeffnen(Datei::Entwurf),c)}
                       if ui.button("Beispiel öffnen").clicked(){self.anfordern(Aktion::Beispiel,c)}
                    });
                    if self.plan.pfad.is_some(){self.auswertung(ui);}
                    band(ui,"Übernahme und Rückgabe");ui.label(DATEN);
                    ui.label(RUECKGABE);
                    ui.label(txt("Die erste Version liest die Zeichenobjekte der Geschosse. Sie ändert keine PLAN-Datei. Übergaben an andere Systeme bleiben Entwürfe."));
                }
                Seite::Verlauf=>{
                    ui.label("Die letzten 80 lokalen Änderungen bleiben bis zum Projektwechsel oder Schließen verfügbar.");
                    if self.historie.is_empty(){ui.label(txt("Bisher gibt es keine Änderungen im Verlauf."));}
                    for (i,s) in self.historie.iter().enumerate().rev(){ui.separator();ui.label(format!("{:02}    {}",i+1,s.titel));}
                    if ui.button("Zurück zur Arbeit").clicked(){self.weg(Seite::Arbeit)}
                }
                Seite::Hilfe=>{
                    ui.label(title(NAME,20.));ui.label(KURZ);band(ui,"Bedienung");
                    for a in ["Strg+K öffnet die Suche. Wähle mit den Pfeiltasten und bestätige mit Eingabe. Esc führt zurück.","Strg+O öffnet eine .kplan-Datei. Du kannst sie auch auf das Fenster ziehen. Zum Laden eines Fachentwurfs zuerst denselben PLAN-Stand öffnen.","Strg+S sichert eine neue .json-Datei. Vorhandene Dateien bleiben unverändert. Strg+Z nimmt einen Arbeitsschritt zurück, Strg+Y wiederholt ihn.","D öffnet 3D. Ziehen dreht, Mausrad zoomt, Umschalt+Ziehen verschiebt. G Grundriss, O Objekte, Z Einpassen. Bild auf und ab wechseln das sichtbare Geschoss. S und F legen Stab oder Fläche an. B Bauteile, L Lager, Q Lasten, N Netz, E Ergebnis. Strg+J öffnet den KI-Agenten. Im kleinen Fenster öffnet Werkzeuge die Palette. F1 öffnet die Hilfe."]{ui.label(a);}
                    if ui.button("Einstellungen · KI-Agent").clicked(){self.agenten.oeffnen()}band(ui,"Rechenbereich");ui.label(GRENZE);ui.label("Lokale Regeln und der gewählte KI-Agent bereiten Vorschläge vor. Vor einem externen Modellaufruf prüfst du den Auftrag. Fachliche Freigaben bleiben getrennt.");
                    if ui.button("Zurück").clicked(){self.weg(self.letzte)}
                }
            }
        });
        if self.schmal && !self.arbeitsplatz() {
            ui.add_space(10.);
            if primary(ui, "Auswahl und KI-Agent anzeigen").clicked() {
                self.details = true
            }
        }
    }
    #[cfg(test)]
    pub(crate) fn bedienprobe(&mut self, c: &Context) -> (&Stand, &crate::arbeit::Platz) {
        self.zeichnen(c);
        (&self.stand, &self.platz)
    }
    fn zeichnen(&mut self, c: &Context) {
        self.import();
        self.agenten.vorbereiten(c);
        self.schmal = c.screen_rect().width() < 1090.;
        if c.input(|i| i.viewport().close_requested()) && !self.exit_ok && self.offen() {
            c.send_viewport_cmd(ViewportCommand::CancelClose);
            self.bestaetigung = Some(Aktion::Schliessen);
        }
        let block = self.agenten.offen()
            || self.suche.offen
            || self.pfad.is_some()
            || self.bestaetigung.is_some()
            || self.auftrag.is_some();
        if !block {
            let command = |k| c.input_mut(|i| i.consume_key(Modifiers::COMMAND, k));
            if command(Key::K) {
                self.suchstart(c)
            }
            if command(Key::O) {
                self.anfordern(Aktion::Oeffnen(Datei::Plan), c)
            }
            if command(Key::S) {
                self.anfordern(Aktion::Oeffnen(Datei::Speichern), c)
            }
            if command(Key::J) {
                self.werkzeug(Werkzeug::Agent);
            }
            if !c.wants_keyboard_input() && !c.memory(|m| m.any_popup_open()) && !self.suche.offen {
                self.tasten(c);
                if command(Key::Z) {
                    self.rueck(false)
                }
                if command(Key::Y) {
                    self.rueck(true)
                }
            }
            if c.input(|i| i.key_pressed(Key::F1)) {
                self.weg(Seite::Hilfe)
            }
            if !c.wants_keyboard_input()
                && !c.memory(|m| m.any_popup_open())
                && c.input(|i| i.key_pressed(Key::Escape))
            {
                if self.raum.ansicht_schliessen() {
                    c.request_repaint();
                } else if self.raum.entwurf.aktiv() {
                    self.raum.entwurf.abbrechen();
                } else if self.module.werk_abbrechen() {
                    c.request_repaint();
                } else if self.details {
                    self.details = false
                } else if self.hinweis.is_some() {
                    self.hinweis = None
                } else {
                    self.weg(self.letzte)
                }
            }
            if let Some(p) = c.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone())) {
                self.anfordern(Aktion::Pfad(p), c)
            }
        }
        self.kopf(c);
        self.fuss(c);
        self.nav(c);
        self.palette(c);
        if !self.schmal {
            self.details = false;
        }
        if !self.schmal && (!self.arbeitsplatz() || !self.rahmen.zu) {
            SidePanel::right("auswahl")
                .resizable(false)
                .exact_width(340.)
                .frame(
                    Frame::new()
                        .fill(WHITE)
                        .inner_margin(Margin::symmetric(14, 12)),
                )
                .show(c, |ui| {
                    ScrollArea::vertical()
                        .id_salt(("details", self.seite as u8, self.rahmen.agent))
                        .auto_shrink([false, false])
                        .show(ui, |ui| self.seitenleiste(ui));
                });
        }
        CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(PAPER)
                    .inner_margin(if self.arbeitsplatz() {
                        6
                    } else if self.schmal {
                        12
                    } else {
                        22
                    }),
            )
            .show(c, |ui| {
                self.leiste(ui);
                if let Some((text, err)) = self.hinweis.clone() {
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .small_button("×")
                            .on_hover_text("Hinweis schließen")
                            .clicked()
                        {
                            self.hinweis = None;
                        }
                        ui.label(
                            RichText::new(text)
                                .size(13.)
                                .color(if err { RED } else { GUT }),
                        );
                    });
                }
                if !self.details
                    && self.arbeitsplatz()
                    && !self.plan.bezug.beispiel
                    && (self.raum.gross || self.seite == Seite::Arbeit && !self.raum.aus)
                {
                    let voll = self.raum.gross;
                    self.raumansicht(ui);
                    if voll {
                        return;
                    }
                }
                ScrollArea::vertical()
                    .id_salt((
                        "arbeitsflaeche",
                        self.seite as u8,
                        self.details,
                        self.platz.seite(),
                        self.ansicht.liste,
                        self.ansicht.raum,
                    ))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if self.details {
                            self.seitenleiste(ui)
                        } else {
                            self.inhalt(ui, c)
                        }
                    });
            });
        self.agenten.zeigen(c);
        if self.suche.offen {
            self.suche(c)
        }
        if let Some(a) = self.bestaetigung.clone() {
            let ask=Modal::new(Id::new("schutz")).show(c,|ui|{
                ui.set_width(380.);ui.label(title("Ungesicherte Änderungen",20.));ui.label("Der aktuelle Entwurf enthält Änderungen. Wenn du fortfährst, gehen sie verloren.");
                ui.horizontal(|ui|{
                    if ui.button("Zurück").clicked(){self.bestaetigung=None;}
                    if ui.button("Änderungen verwerfen").clicked(){self.bestaetigung=None;self.start(a,c)}
                });
            });
            if ask.should_close() {
                self.bestaetigung = None;
            }
        }
        if let Some(job) = &self.auftrag {
            Modal::new(Id::new("laden")).show(c, |ui| {
                ui.label("PLAN-Stand wird gelesen und geprüft …");
                if ui.button("Abbrechen").clicked() || c.input(|i| i.key_pressed(Key::Escape)) {
                    job.stop.store(true, Ordering::Relaxed)
                }
            });
        }
        if let Some((art, pfad)) = &mut self.pfad {
            let art = *art;
            let response = Modal::new(Id::new("pfad")).show(c, |ui| {
                ui.set_width(460.);
                ui.label(match art {
                    Datei::Plan => "Pfad zur .kplan-Datei",
                    Datei::Entwurf => "Pfad zur Entwurfsdatei",
                    Datei::Speichern => "Neuer Dateiname (.json)",
                });
                ui.text_edit_singleline(pfad);
                if ui.button("Bestätigen").clicked() {
                    Some(Some(PathBuf::from(pfad.trim())))
                } else if ui.button("Abbrechen").clicked() {
                    Some(None)
                } else {
                    None
                }
            });
            if response.should_close() {
                self.pfad = None
            } else if let Some(path) = response.inner {
                self.pfad = None;
                if let Some(p) = path {
                    self.datei(art, &p, c)
                }
            }
        }
    }
}
impl eframe::App for App {
    fn update(&mut self, c: &Context, _: &mut eframe::Frame) {
        if !self.bild_zeigen(c) {
            self.zeichnen(c);
        }
        self.capture(c)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn test_frame(ctx: &Context, app: &mut App, w: f32, h: f32, events: Vec<Event>) -> usize {
        let frame = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, h))),
                events,
                ..Default::default()
            },
            |c| {
                app.zeichnen(c);
                let r = c.used_rect();
                assert!(
                    r.is_finite() && r.left() >= -2. && r.right() <= w + 2.,
                    "Ungültiges Layout bei {w} auf {} bei {:?}",
                    app.seite.titel(),
                    r
                );
            },
        );
        frame.shapes.len()
    }
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/module/ansicht3d/tests/hilfen/auswahl.rs"
    ));

    #[test]
    fn plan_3d_bauteil_ins_richtige_geschoss_und_zurueck() {
        let c = Context::default();
        let mut app = App::neu(&c, Plan::beispiel(), false, None);
        let offen = app.offen();
        app.plan_3d();
        assert!(app.ansicht.raum && !app.ansicht.liste);
        for (w, h) in [(1440., 900.), (1280., 720.), (720., 620.)] {
            for _ in 0..2 {
                test_frame(&c, &mut app, w, h, vec![]);
            }
            let a = app
                .ansicht
                .fenster
                .ansicht()
                .expect("3D-Ansicht im Modellbereich");
            let (pos, token) = sichtbares_bauteil(a, app.wahl.as_deref());
            let ziel = app
                .plan
                .teile
                .iter()
                .find(|t| t.token == token)
                .unwrap()
                .geschoss;
            for pressed in [true, false] {
                let events = vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ];
                test_frame(&c, &mut app, w, h, events);
            }
            assert_eq!(app.wahl.as_ref(), Some(&token));
            assert_eq!(app.plan.aktiv, ziel);
            app.ansicht.raum = false;
            test_frame(&c, &mut app, w, h, vec![]);
            assert_eq!(app.wahl.as_ref(), Some(&token));
            app.plan_3d();
            test_frame(&c, &mut app, w, h, vec![]);
            let a = app.ansicht.fenster.ansicht().unwrap();
            assert_eq!(a.viewer.gruppe.as_ref(), Some(&token));
        }
        assert_eq!(app.offen(), offen);
        app.plan.bezug.digest.push('0');
        test_frame(&c, &mut app, 1280., 720., vec![]);
        assert!(app.ansicht.fenster.ansicht().is_none());
    }

    #[test]
    fn fachwechsel_3d_und_gemeinsamer_verlauf() {
        let (p, s) = crate::module::tests::werk();
        let c = Context::default();
        let mut app = App::neu(&c, p, false, None);
        app.wiederherstellen(s);
        app.wahl = Some("H-01".into());
        let eingang = app.stand.clone();
        let key = app.stand.system.stand(&app.plan);
        for (seite, w, h) in [
            (35, 1440., 900.),
            (34, 1280., 720.),
            (16, 720., 620.),
            (9, 1280., 720.),
            (36, 1440., 900.),
            (37, 720., 620.),
            (38, 720., 620.),
            (39, 1440., 900.),
            (40, 1280., 720.),
            (39, 720., 620.),
            (40, 720., 620.),
        ] {
            app.fach_oeffnen(seite);
            assert!(test_frame(&c, &mut app, w, h, vec![]) > 10);
            assert_eq!(app.wahl.as_deref(), Some("H-01"));
            assert_eq!(app.stand.system.stand(&app.plan), key);
        }
        assert_eq!(eingang.holzwerk, app.stand.holzwerk);
        let fund = app.fachsuchen("Bohrung B-510");
        assert_eq!(fund.len(), 1);
        app.fund_oeffnen(&fund[0]);
        assert_eq!(app.platz.seite(), 35);
        assert_eq!(app.module.werkziel, Some(holzwerk::Auswahl::Bohrung(0, 1)));
        assert!(test_frame(&c, &mut app, 1280., 720., vec![]) > 10);
        assert_eq!(app.wahl.as_deref(), Some("H-01"));
        assert_eq!(eingang.holzwerk, app.stand.holzwerk);
        app.fach_oeffnen(35);
        let vorher = app.stand.clone();
        Arc::make_mut(app.stand.holzwerk.as_mut().unwrap())
            .daten
            .notiz = "Nachtrag".into();
        app.merke(vorher, "Werkplanung");
        assert!(app.offen());
        app.rueck(false);
        assert_eq!(app.stand.holzwerk, eingang.holzwerk);
        app.rueck(true);
        assert_eq!(app.stand.holzwerk.as_ref().unwrap().daten.notiz, "Nachtrag");
        app.agenten.oeffnen();
        assert!(test_frame(&c, &mut app, 720., 620., vec![]) > 10);
        assert!(app.agenten.offen());
    }
    #[test]
    fn fenster_und_navigation() {
        for (w, h) in [(1440., 900.), (1280., 720.), (980., 680.), (720., 620.)] {
            let c = Context::default();
            let mut app = App::neu(&c, Plan::beispiel(), false, None);
            for z in [
                Seite::Arbeit,
                Seite::Projekt,
                Seite::Modell,
                Seite::Verlauf,
                Seite::Hilfe,
            ] {
                app.weg(z);
                assert!(test_frame(&c, &mut app, w, h, vec![]) > 10);
                test_frame(&c, &mut app, w, h, vec![]);
            }
            app.menu = Menu::Symbole;
            app.details = true;
            test_frame(&c, &mut app, w, h, vec![]);
        }
    }
    #[test]
    fn messlinie_und_auflager_auch_vor_dem_lauf_auffindbar() {
        use crate::raum::Ziel;
        let c = Context::default();
        let mut a = App::neu(&c, Plan::neu(), false, None);
        let alt = a.stand.clone();
        let s = &mut a.stand.system;
        s.teile.push(crate::system::Körper {
            id: "P".into(),
            flaeche: true,
            rolle: crate::bilanz::Rolle::Tragend,
            kontur: vec![[0.; 3], [3., 0., 0.], [3., 2., 0.], [0., 2., 0.]],
            ..Default::default()
        });
        s.auflagerflaechen.push(crate::polster::Auflager {
            id: "P".into(),
            name: "Nordost".into(),
            mitte: [1., 1., 0.],
            ..Default::default()
        });
        s.schnitte = Some(crate::bauwerkslauf::schnitte::Plan {
            ebenen: vec![crate::bauwerkslauf::schnitte::raum::Kasten::vorschlag(
                "Nordkante".into(),
                [0.; 3],
            )],
            linien: vec![crate::bauwerkslauf::schnitte::Linie {
                id: "P".into(),
                name: "Brüstung West".into(),
                a: [0.; 3],
                b: [3., 0., 0.],
                positive_seite: true,
                netzkante: false,
                anschluss: true,
                band: [0., 0.22],
                stationen_m: vec![0.22, 2.78],
            }],
            ..Default::default()
        });
        a.merke(alt, "Messlinie");
        let eingabe = a.stand.clone();
        for (wort, z) in [
            ("Auflagerflaeche Nordost", Ziel::Polster(0)),
            ("Bruestung West", Ziel::Schnitt(0, 0)),
            ("Anschlussraum Nordkante", Ziel::Anschlussraum(0)),
        ] {
            a.suche.wort = wort.into();
            a.suchwerkzeug(a.treffer()[0].3.unwrap());
            assert_eq!(a.raum.auswahl, Some(z));
            assert_eq!(a.wahl.as_deref(), Some("P"));
            assert!(a.hinweis.as_ref().is_some_and(|x| x.1));
            for (w, h) in [(720., 620.), (1280., 720.), (1440., 900.)] {
                test_frame(&c, &mut a, w, h, vec![]);
            }
            assert!(eingabe == a.stand);
        }
        assert!(a.anschlussraum_start("Südkante").is_err());
        assert!(a.anschlussraum_start("Nordkante").is_err());
        let k = a.stand.system.schnitte.as_mut().unwrap().ebenen[0]
            .kasten
            .as_mut()
            .unwrap();
        k.halb_m = [0.6, 0.3, 0.2];
        k.grundlage = "Probe an der Plattenecke".into();
        let lage = a.stand.clone();
        a.anschlussraum_start("Nordkante").unwrap();
        assert_eq!(a.raum.auswahl, Some(Ziel::Anschlussraum(0)));
        for (w, h) in [(720., 620.), (1280., 720.), (1440., 900.)] {
            test_frame(&c, &mut a, w, h, vec![]);
        }
        a.raum.anschlussbox(None);
        assert!(a.stand == lage);
        a.stand = eingabe.clone();
        a.anfordern(Aktion::Neu, &c);
        assert!(a.bestaetigung.take().is_some());
        assert!(a.offen());
        a.rueck(false);
        assert!(!a.offen());
        a.rueck(true);
        assert!(eingabe == a.stand);
    }
    #[test]
    fn suche_verwendet_denselben_gesamtlauf_und_schuetzt_die_skizze() {
        use crate::{
            bilanz::Rolle,
            raum::Modus,
            system::{Körper, Lager, Last},
        };
        let c = Context::default();
        let mut a = App::neu(&c, Plan::neu(), false, None);
        let s = &mut a.stand.system;
        s.name = "Suchprobe".into();
        s.revision = "A".into();
        s.teile.push(Körper {
            id: "B".into(),
            rolle: Rolle::Tragend,
            gesperrt: true,
            punkte: Some([[0.; 3], [4., 0., 0.]]),
            versatz: Some([0.; 3]),
            gelenke: Some([false; 2]),
            nu: Some(0.2),
            e_gpa: 31.,
            b: 0.26,
            h: 0.45,
            material: "Synthetisch".into(),
            ..Default::default()
        });
        s.lager.push(Lager {
            ort: [0.; 3],
            fix: [true; 6],
            ..Default::default()
        });
        for (fall, z) in [("Eigen", -5.), ("Nutz", -8.)] {
            s.lasten.push(Last {
                fall: fall.into(),
                id: "B".into(),
                v: [0., 0., z],
                punkt: Some([4., 0., 0.]),
                ..Default::default()
            });
        }
        let suche = |a: &mut App, wort: &str| {
            a.suche.wort = wort.into();
            let id = a.treffer()[0].3.unwrap();
            a.suchwerkzeug(id);
        };
        a.suche.wort = "B".into();
        assert_eq!(a.treffer()[0].2, Some(0));
        suche(&mut a, "My Stab");
        assert!(a
            .hinweis
            .as_ref()
            .is_some_and(|(t, e)| *e && t.contains("gesamte Gebäude")));
        a.stand.system.pruefer = "Synthetischer Vergleich".into();
        let key = a.stand.system.stand(&a.plan);
        a.stand.system.bestaetigt = key.clone();
        a.ansicht_3d(Modus::U(0), None).unwrap();
        let beobachtung = a.platz.bildnetz(&key).unwrap().punkte.as_ptr();
        suche(&mut a, "Stab Biegemoment My");
        test_frame(&c, &mut a, 1280., 720., vec![]);
        assert_eq!(a.raum.modus, Modus::Stab(4));
        suche(&mut a, "Nutz");
        test_frame(&c, &mut a, 1280., 720., vec![]);
        test_frame(&c, &mut a, 1280., 720., vec![]);
        assert_eq!(a.raum.modus, Modus::Stab(4));
        let m = a.platz.bildnetz(&key).unwrap();
        assert_eq!(m.faelle[a.raum.fall], "Nutz");
        assert_eq!(m.punkte.as_ptr(), beobachtung);
        assert_eq!(key, a.stand.system.stand(&a.plan));
        suche(&mut a, "Netzqualitaet Stablaenge");
        test_frame(&c, &mut a, 1280., 720., vec![]);
        assert_eq!(a.raum.modus, Modus::Qualitaet(5));
        suche(&mut a, "3d stab zeichnen");
        suche(&mut a, "Nutz");
        assert!(a.raum.entwurf.aktiv());
        a.raum.entwurf.abbrechen();
        a.stand.system.teile[0].b += 0.1;
        suche(&mut a, "Nutz");
        assert!(a
            .hinweis
            .as_ref()
            .is_some_and(|(t, e)| *e && t.contains("geändert")));
    }
    #[test]
    fn werkzeuge_und_inspektor() {
        let c = Context::default();
        let mut a = App::neu(&c, Plan::neu(), false, None);
        a.weg(Seite::Arbeit);
        let taste = |key, modifiers| Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers,
        };
        test_frame(&c, &mut a, 1440., 900., vec![]);
        test_frame(
            &c,
            &mut a,
            1440.,
            900.,
            vec![taste(Key::S, Modifiers::NONE)],
        );
        assert_eq!(a.wahl.as_deref(), Some("L-1"));
        assert!(a.offen());
        assert_eq!(a.historie.len(), 1);
        a.rueck(false);
        assert!(a.stand.system.teile.is_empty());
        a.rueck(true);
        assert_eq!(a.stand.system.teile.len(), 1);
        a.werkzeug(Werkzeug::Grundriss);
        test_frame(
            &c,
            &mut a,
            720.,
            620.,
            vec![taste(Key::J, Modifiers::COMMAND)],
        );
        assert!(a.details && a.rahmen.agent);
        assert!(c.wants_keyboard_input());
        test_frame(&c, &mut a, 720., 620., vec![taste(Key::F, Modifiers::NONE)]);
        assert_eq!(a.stand.system.teile.len(), 1);
        a.suche.wort = "Agent".into();
        assert_eq!(a.treffer()[0].0, "KI-Agent");
        a.werkzeug(Werkzeug::Nachweis);
        test_frame(&c, &mut a, 1280., 720., vec![]);
        assert_eq!(a.platz.seite(), usize::MAX);
    }
    #[test]
    fn orte_in_der_raumansicht_setzen_und_zuruecknehmen() {
        let c = Context::default();
        let mut a = App::neu(&c, Plan::neu(), false, None);
        let taste = |key| Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        let frame = |app: &mut App, events| {
            c.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440., 900.))),
                    events,
                    ..Default::default()
                },
                |ctx| app.zeichnen(ctx),
            )
        };
        let klick = |app: &mut App, pos: Pos2| {
            let _ = frame(app, vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                let _ = frame(
                    app,
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                );
            }
        };
        let _ = frame(&mut a, vec![]);
        let start = frame(&mut a, vec![])
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.text() == "Fläche zeichnen" => {
                    Some(t.pos + t.galley.size() * 0.5)
                }
                _ => None,
            })
            .expect("Einstieg über die 3D-Arbeitsfläche");
        klick(&mut a, start);
        assert!(a.raum.gross && a.raum.entwurf.aktiv());
        let _ = frame(&mut a, vec![taste(Key::Escape)]);
        assert!(!a.raum.entwurf.aktiv() && !a.offen());
        let _ = frame(&mut a, vec![taste(Key::D)]);
        assert!(a.raum.gross);
        let _ = frame(&mut a, vec![taste(Key::F)]);
        assert!(a.raum.entwurf.aktiv());
        klick(&mut a, pos2(520., 465.));
        let _ = frame(&mut a, vec![taste(Key::Escape)]);
        assert!(!a.raum.entwurf.aktiv() && !a.offen());
        let _ = frame(&mut a, vec![taste(Key::S)]);
        klick(&mut a, pos2(500., 492.));
        klick(&mut a, pos2(748., 450.));
        let out = frame(&mut a, vec![]);
        let anlegen = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.text() == "Stab übernehmen" => {
                    Some(t.pos + t.galley.size() * 0.5)
                }
                _ => None,
            })
            .expect("Stab muss nach zwei Rasterpunkten anlegbar sein");
        klick(&mut a, anlegen);
        assert!(
            a.raum.gross && a.offen() && !a.raum.entwurf.aktiv(),
            "Klick bei {anlegen:?}, 3D {}, offen {}, Werkzeug aktiv {}, Hinweis {:?}",
            a.raum.gross,
            a.offen(),
            a.raum.entwurf.aktiv(),
            a.hinweis
        );
        assert_eq!(a.wahl.as_deref(), Some("L-1"));
        assert_ne!(
            a.stand.system.teile[0].punkte.unwrap()[0],
            a.stand.system.teile[0].punkte.unwrap()[1]
        );
        test_frame(&c, &mut a, 720., 620., vec![]);
        a.anfordern(Aktion::Beispiel, &c);
        assert!(a.bestaetigung.take().is_some());
        a.rueck(false);
        assert!(!a.offen());
        a.rueck(true);
        assert_eq!(a.stand.system.teile.len(), 1);
        a.suchstart(&c);
        a.suche.wort = "3d · lastbild".into();
        test_frame(&c, &mut a, 1280., 720., vec![]);
        test_frame(&c, &mut a, 1280., 720., vec![taste(Key::Enter)]);
        assert!(a.raum.gross && a.raum.modus == crate::raum::Modus::Last);
    }
    #[test]
    fn suche_und_rueckweg() {
        let c = Context::default();
        let mut app = App::neu(&c, Plan::beispiel(), false, None);
        app.suchstart(&c);
        app.suche.wort = "fehlt-vollstaendig".into();
        assert!(app.treffer().is_empty());
        app.suche.wort = " UZ-04 ".into();
        assert_eq!(app.treffer()[0].2, app.plan.index("UZ-04"));
        let key = |key| Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        test_frame(&c, &mut app, 1280., 720., vec![]);
        test_frame(&c, &mut app, 1280., 720., vec![key(Key::Enter)]);
        assert_eq!(app.seite, Seite::Modell);
        assert_eq!(app.wahl.as_deref(), Some("UZ-04"));
        app.suchstart(&c);
        test_frame(&c, &mut app, 1280., 720., vec![]);
        test_frame(&c, &mut app, 1280., 720., vec![key(Key::Escape)]);
        assert!(!app.suche.offen);
        let c = Context::default();
        let mut app = App::neu(&c, Plan::neu(), false, None);
        app.suchstart(&c);
        app.suche.wort = "kritischer lastfaktor".into();
        assert_eq!(app.treffer()[0].3, Some(18));
        test_frame(&c, &mut app, 720., 620., vec![]);
        test_frame(&c, &mut app, 720., 620., vec![key(Key::Enter)]);
        assert_eq!(app.platz.seite(), 18);
        assert!(!app.suche.offen);
        test_frame(&c, &mut app, 720., 620., vec![]);
    }
    #[test]
    fn projektansicht_ohne_beispieldaten() {
        let c = Context::default();
        let mut p = Plan::beispiel();
        p.bezug.beispiel = false;
        p.name = "Neuer Stand".into();
        p.bezug.revision = "Revision 42".into();
        p.teile.clear();
        let mut app = App::neu(&c, p, false, None);
        assert_eq!(app.seite, Seite::Modell);
        for z in [Seite::Projekt, Seite::Arbeit, Seite::Modell] {
            app.weg(z);
            test_frame(&c, &mut app, 1280., 720., vec![]);
        }
        app.agent();
        assert!(app.stand.markierung.is_none());
        assert_eq!(
            app.stand.vorschlag.as_deref(),
            Some(fach::pruefe(&app.plan).as_str())
        );
    }
    #[test]
    fn agent_und_aufgabenschutz() {
        let c = Context::default();
        let mut app = App::neu(&c, Plan::beispiel(), true, None);
        app.stand.notiz = "Eigene Notiz".into();
        let alt = app.stand.clone();
        app.agent();
        let neu = app.stand.clone();
        assert_ne!(alt, neu);
        assert!(app.offen());
        app.anfordern(Aktion::Beispiel, &c);
        assert!(app.bestaetigung.is_some());
        app.rueck(false);
        assert_eq!(app.stand, alt);
        app.rueck(true);
        assert_eq!(app.stand, neu);
    }
}
