//! Fachwerkzeuge für die gemeinsame Arbeitsfläche. Verlauf und Dateileiste liegen in STRUCT.
use crate::{design::*, entwurf, plan::Plan, Stand};
use eframe::egui::*;
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bereich {
    Traeger,
    Flaechen,
    Stuetzen,
    Fundamente,
    Pfahlkopf,
    Spannstahl,
    Zugband,
}
impl Bereich {
    pub const ALLE: [Self; 7] = [
        Self::Traeger,
        Self::Flaechen,
        Self::Stuetzen,
        Self::Fundamente,
        Self::Pfahlkopf,
        Self::Spannstahl,
        Self::Zugband,
    ];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Traeger => "Träger",
            Self::Flaechen => "Platten und Wände",
            Self::Stuetzen => "Stützen",
            Self::Fundamente => "Fundamente",
            Self::Pfahlkopf => "Pfahlköpfe",
            Self::Spannstahl => "Spannglieder",
            Self::Zugband => "Zugbänder",
        }
    }
}
#[derive(Clone, Copy)]
enum Datei {
    Liste(bool, bool),
    Protokoll,
    Register,
    Rueckgabe,
}
pub struct Sicht {
    plan: Plan,
    stand: Stand,
    wahl: Option<String>,
    verknuepft: Option<(Bereich, String)>,
    sprung: Option<(String, Option<usize>)>,
    hinweis: Option<(String, bool)>,
    ausgabe: Option<Datei>,
    pfad: String,
    ki: crate::agent::Agent,
    feldansicht: crate::verlegung::Ansicht,
    flaechenansicht: crate::flaechen::Sicht,
    fundamentansicht: crate::fundament::Sicht,
    pfahlkopfansicht: crate::pfahlkopf::Sicht,
    anschlussansicht: crate::flaechen::plattenanschluss::Sicht,
    spannstahlansicht: crate::spannstahl::Sicht,
    zugbandansicht: crate::zugband::Sicht,
    stuetzenansicht: crate::stuetzenkorb::Sicht,
}
impl Sicht {
    pub fn neu(plan: Plan) -> Self {
        Self {
            plan,
            stand: Stand::default(),
            wahl: None,
            verknuepft: None,
            sprung: None,
            hinweis: None,
            ausgabe: None,
            pfad: String::new(),
            ki: crate::agent::Agent::neu(),
            feldansicht: Default::default(),
            flaechenansicht: Default::default(),
            fundamentansicht: Default::default(),
            pfahlkopfansicht: Default::default(),
            anschlussansicht: Default::default(),
            spannstahlansicht: Default::default(),
            zugbandansicht: Default::default(),
            stuetzenansicht: Default::default(),
        }
    }
    pub fn plan(&self) -> &Plan {
        &self.plan
    }
    fn melden(&mut self, text: impl Into<String>, fehler: bool) {
        self.hinweis = Some((text.into(), fehler))
    }
    fn speichern(&self, art: Datei, pfad: &Path) -> Result<String, String> {
        self.plan.ausgabestand()?;
        match art {
            Datei::Liste(alle, csv) => {
                crate::ausgabe::speichern(pfad, &self.plan, &self.stand, alle, csv)?
            }
            Datei::Protokoll => crate::ausgabe::protokoll(pfad, &self.plan, &self.stand)?,
            Datei::Register | Datei::Rueckgabe => {
                return entwurf::rueckgabe(
                    pfad,
                    &self.plan,
                    &self.stand,
                    matches!(art, Datei::Register),
                )
                .map(|d| format!("Lokaler PLAN-Prüfentwurf · {}", d.display()))
            }
        }
        Ok(format!("Gespeichert · {}", pfad.display()))
    }
    fn datei(&mut self, ui: &mut Ui) {
        let Some(art) = self.ausgabe else { return };
        let ordner = matches!(art, Datei::Register | Datei::Rueckgabe);
        ui.horizontal_wrapped(|ui| {
            ui.label(if ordner {
                "Ordner für den Prüfentwurf"
            } else {
                "Neue Ausgabedatei"
            });
            ui.text_edit_singleline(&mut self.pfad);
            #[cfg(windows)]
            if ui.button("Durchsuchen …").clicked() {
                let d = rfd::FileDialog::new();
                if let Some(path) = if ordner {
                    d.pick_folder()
                } else {
                    let ext = if matches!(art, Datei::Liste(_, true)) {
                        "csv"
                    } else {
                        "html"
                    };
                    d.add_filter(ext, &[ext]).save_file()
                } {
                    self.pfad = path.display().to_string()
                }
            }
            if ui
                .add_enabled(!self.pfad.trim().is_empty(), Button::new("Speichern"))
                .clicked()
            {
                match self.speichern(art, Path::new(self.pfad.trim())) {
                    Ok(t) => {
                        self.melden(t, false);
                        self.ausgabe = None;
                        self.pfad.clear()
                    }
                    Err(e) => self.melden(e, true),
                }
            }
            if ui.button("Abbrechen").clicked() {
                self.ausgabe = None;
                self.pfad.clear()
            }
        });
    }
}
impl Sicht {
    fn traeger(&mut self, id: &str) {
        if self.stand.fach.formular.is_some() {
            self.melden("Trägereingabe erst abschließen.", true);
            return;
        }

        self.stand.fach.waehlen(id);
        self.wahl = Some(id.into());
        self.stand.markierung = self.wahl.clone();
        self.stand.vorschlag = None;
        self.ki = crate::agent::Agent::neu();
        self.feldansicht = Default::default();
    }
    fn neuer_traeger(&mut self) {
        if self.stand.fach.formular.is_some() {
            return;
        }

        let form = if self.plan.eigen() {
            Default::default()
        } else {
            match crate::projekt::Formular::aus_plan(
                &self.plan,
                self.wahl.as_deref().unwrap_or_default(),
            ) {
                Ok(f) => f,
                Err(e) => {
                    self.melden(e, true);
                    return;
                }
            }
        };
        self.stand.fach.formular = Some(form);
    }
    fn fertig(&mut self) -> Result<(), String> {
        let form = self.stand.fach.formular.as_ref().unwrap();
        let f = form.bauen(&self.plan)?;
        let id = f.quelle.plan.member_id.clone();
        if let Some(alt) = &form.ersetzt {
            let old = self.stand.fach.feld.as_mut().ok_or("Träger fehlt.")?;
            if !old.quelle.manuell() || alt != &id || old.quelle.plan.member_id != id {
                return Err("Quellträger kann nicht ersetzt werden.".into());
            }
            let mut neu = f;
            let basis = &old.quelle.structure.initial;
            if !old.quelle.structure.supports_mm.is_empty()
                && neu.quelle.structure.supports_mm == old.quelle.structure.supports_mm
                && neu.layout(basis).is_err()
            {
                return Err("Die neue Geometrie passt nicht zu den gesperrten Auflagern. Auflager und Ausgangsform prüfen.".into());
            }
            // Die Ausgangsform der gesperrten Auflager bleibt erhalten.
            if neu.quelle.structure.supports_mm == old.quelle.structure.supports_mm
                && neu.layout(basis).is_ok()
            {
                neu.quelle.structure.initial = basis.clone();
                if neu.layout(&neu.entwurf).is_err() {
                    return Err("Geänderte Abmessungen mit Auflagern nicht vereinbar.".into());
                }
            }
            // Unvollständige Stabzuordnungen bleiben lokal korrigierbar.
            if neu.lauf == old.lauf && neu.entwurf == old.entwurf {
                neu.wahl = old.wahl.clone();
            }
            neu.einbau = old.einbau.clone();
            neu.laengs = old.laengs.clone();
            if neu.lauf != old.lauf {
                if let Some(l) = &mut neu.laengs {
                    l.bestaetigung.clear()
                }
            }
            *old = neu;
        } else {
            self.stand.fach.hinzufuegen(f)?
        }
        self.stand.fach.formular = None;
        self.stand.markierung = Some(id.clone());
        self.wahl = Some(id);
        self.stand.vorschlag = None;
        self.feldansicht = Default::default();
        self.ki = crate::agent::Agent::neu();
        Ok(())
    }
    fn projektleiste(&mut self, ui: &mut Ui) -> bool {
        if self.plan.eigen() {
            ui.horizontal_wrapped(|ui| {
                ui.label("Projekt");
                ui.add(
                    TextEdit::singleline(&mut self.stand.name)
                        .hint_text("Projektname")
                        .char_limit(120),
                );
            });
        }
        ui.collapsing(
            "Planblatt · Deutschland / Österreich und Prüfvorgaben",
            |ui| {
                self.stand.blatt.ui(ui, self.stand.fach.feld.as_ref());
            },
        );
        if self.stand.fach.formular.is_none() && self.stand.fach.feld.is_some() {
            ui.collapsing("3D-Einbaulage und PLAN-Kollisionen", |ui| {
                crate::kollision::dialog(ui, &self.plan, self.stand.fach.feld.as_mut().unwrap());
            });
        }
        if self.stand.fach.formular.is_none() && self.stand.fach.feld.is_some() {
            crate::schnittkraft::ui(ui, self.stand.fach.feld.as_mut().unwrap());

            ui.collapsing(
                "EC2 · Querschnitt, Kombinationen und Gebrauchstauglichkeit",
                |ui| {
                    let bl = &mut self.stand.blatt;
                    let f = self.stand.fach.feld.as_ref().unwrap();
                    if !matches!(bl.land.as_str(), "AT" | "DE") {
                        ui.label("Im Planblatt Deutschland oder Österreich wählen.");
                        return;
                    }
                    let mut profil = bl.profil(f);
                    let mut e = profil.ec2.get(&bl.land).cloned().unwrap_or_default();
                    let vorher = e.clone();
                    e.ui(ui, bl, f);
                    if e != vorher {
                        profil.ec2.insert(bl.land.clone(), e);
                        bl.profile.insert(crate::norm::schluessel(f), profil);
                    }
                },
            );
            ui.collapsing(
                "Längsbewehrung · Bemessung, Verankerung und Stöße",
                |ui| {
                    crate::laengs::ui(self.stand.fach.feld.as_mut().unwrap(), ui);
                },
            );
        }
        if let Some(f) = &self.stand.fach.feld {
            if let Ok(z) = f.layout(&f.eingabe) {
                if let Some(e) = f.schlussfehler(&f.eingabe, &z) {
                    ui.colored_label(RED, e);
                }
                let mut bericht = self.stand.blatt.bericht(f, &f.eingabe, &z);
                if let Some(raum) = self.feldansicht.abstand(&self.plan, f, &z, false) {
                    raum.ergaenzen(&mut bericht);
                }
                if let Some(fehler) = bericht.fehler.first() {
                    ui.colored_label(RED, fehler);
                }
                ui.collapsing(
                    format!("Prüfprotokoll · Vorschau · {}", bericht.status()),
                    |ui| {
                        ui.label(self.stand.blatt.bezug());
                        for zeile in bericht.zeilen() {
                            ui.label(zeile);
                        }
                    },
                );
            }
        }
        if self.stand.fach.formular.is_some() {
            let aktion = self
                .stand
                .fach
                .formular
                .as_mut()
                .unwrap()
                .zeigen(ui, &self.plan);
            match aktion {
                Some(true) => match self.fertig() {
                    Ok(()) => self.melden("Lokaler Träger übernommen. Keine Freigabe.", false),
                    Err(e) => self.melden(e, true),
                },
                Some(false) => {
                    self.stand.fach.formular = None;
                    self.hinweis = None
                }
                None => {}
            }
            return true;
        }
        let mut wechsel = None;
        let mut ausgabe = None;
        let mut bearbeiten = false;
        let mut entfernen = false;
        let mut binden = false;
        ui.horizontal_wrapped(|ui| {
            if !self.plan.bezug.beispiel
                && ui
                    .button(if self.plan.eigen() {
                        "+ Träger"
                    } else {
                        "PLAN-Linie ergänzen"
                    })
                    .clicked()
            {
                self.neuer_traeger()
            }
            if let Some(f) = &self.stand.fach.feld {
                let id = &f.quelle.plan.member_id;
                if !self.stand.fach.weitere.is_empty() {
                    ComboBox::from_id_salt("Träger")
                        .selected_text(id)
                        .show_ui(ui, |ui| {
                            for x in self.stand.fach.alle() {
                                let k = &x.quelle.plan.member_id;
                                if ui.selectable_label(k == id, k).clicked() {
                                    wechsel = Some(k.clone())
                                }
                            }
                        });
                }
                if f.quelle.manuell() {
                    bearbeiten = ui.button("Träger bearbeiten").clicked();
                    ui.menu_button("Entfernen", |ui| {
                        if ui.button(format!("{id} aus Entwurf entfernen")).clicked() {
                            entfernen = true;
                            ui.close_menu()
                        }
                    });
                }
                if self.plan.pfad.is_some() {
                    binden = ui.button("PLAN-Auftrag verknüpfen").clicked();
                }
                ui.menu_button("Ausgabe", |ui| {
                    for (label, art) in [
                        (
                            "Verlegeplan und Biegeliste · Auswahl",
                            Datei::Liste(false, false),
                        ),
                        ("Positionen als CSV · Auswahl", Datei::Liste(false, true)),
                        (
                            "Verlegeplan und Biegeliste · alle",
                            Datei::Liste(true, false),
                        ),
                        ("Positionen als CSV · alle", Datei::Liste(true, true)),
                        ("Prüfprotokoll · alle Vorschauen", Datei::Protokoll),
                    ] {
                        if ui.button(label).clicked() {
                            ui.close_menu();
                            ausgabe = Some(art)
                        }
                    }
                });
            }
        });
        if let Some(art) = ausgabe {
            self.ausgabe = Some(art)
        }
        if let Some(id) = wechsel {
            self.traeger(&id)
        }
        if bearbeiten || entfernen || binden {
            let f = self.stand.fach.feld.as_ref().unwrap();
            let id = f.quelle.plan.member_id.clone();
            if bearbeiten {
                self.stand.fach.formular = Some(crate::projekt::Formular::von(f))
            } else if entfernen {
                self.stand.fach.feld = self.stand.fach.weitere.pop();
                self.stand.markierung = self
                    .stand
                    .fach
                    .feld
                    .as_ref()
                    .map(|f| f.quelle.plan.member_id.clone());
                self.wahl = self.stand.markierung.clone();
                self.stand.vorschlag = None;
                self.feldansicht = Default::default();
                self.ki = crate::agent::Agent::neu();
                if self.stand.bindung.as_ref().is_some_and(|(k, _)| k == &id) {
                    self.stand.bindung = None
                }
            } else {
                match self
                    .stand
                    .fach
                    .aktuell(&self.plan)
                    .and_then(|_| entwurf::auftrag(&self.plan, &id))
                {
                    Ok(r) => self.stand.bindung = Some((id, r)),
                    Err(e) => self.melden(e, true),
                }
            }
        }
        if let Some((id, r)) = &self.stand.bindung {
            let aktiv = self
                .stand
                .fach
                .feld
                .as_ref()
                .is_some_and(|x| &x.quelle.plan.member_id == id);
            ui.label(txt(format!(
                "PLAN · {} · {} · {} · Fokus {}",
                id, r["operationId"], r["revisionId"], r["focus"]
            )));
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(aktiv, Button::new("Entwurf für PLAN speichern …"))
                    .clicked()
                {
                    self.ausgabe = Some(Datei::Register)
                }
                if ui.button("Verknüpfung lösen").clicked() {
                    self.stand.bindung = None;
                }
            });
        }
        self.stand.fach.formular.is_some()
    }
}

impl Sicht {
    /// Prepare a verifiable suggestion. Each specialist tool owns its confirmation and
    /// keeps its original comparison of source, region, assumptions and edited details.
    pub fn vorschau(
        &mut self,
        bereich: Bereich,
        daten: &[u8],
        modell: &str,
        wahl: Option<&str>,
        s: &mut Stand,
    ) -> Result<(), String> {
        let p = &self.plan;
        if p.bezug.beispiel || p.eigen() {
            return Err(
                "Eigenständiger Altbestand oder Rechenprobe. Zuordnung zum Tragwerk fehlt.".into(),
            );
        }
        match bereich {
            Bereich::Flaechen => self.flaechenansicht.gesamtlauf(p, daten, wahl),
            Bereich::Fundamente => self.fundamentansicht.gesamtlauf(p, daten, wahl),
            Bereich::Stuetzen => self.stuetzenansicht.gesamtlauf(p, daten, wahl),
            Bereich::Pfahlkopf => self.pfahlkopfansicht.gesamtlauf(p, daten, wahl),
            Bereich::Spannstahl => self.spannstahlansicht.gesamtlauf(p, daten, wahl),
            Bereich::Zugband => self.zugbandansicht.gesamtlauf(p, daten, wahl),
            Bereich::Traeger => {
                let id = wahl
                    .or(s.aktiv())
                    .ok_or("Bitte zuerst eine Trägerachse im Modell auswählen.")?
                    .to_owned();
                let l = crate::rechenlauf::Lauf::lesen(daten, p, &id, modell)?;
                if s.fach.formular.as_ref().is_some_and(|f| f.id != id) {
                    return Err("Offene Trägereingabe erst abschließen oder abbrechen.".into());
                }
                let mut form = if let Some(v) = &s.fach.formular {
                    v.clone()
                } else if let Some(f) = s.fach.alle().find(|f| f.quelle.plan.member_id == id) {
                    if !f.quelle.manuell() {
                        return Err(
                            "Der bestehende Träger ist an eine externe Vorgabe gebunden.".into(),
                        );
                    }
                    crate::projekt::Formular::von(f)
                } else {
                    crate::projekt::Formular::aus_plan(p, &id)?
                };
                if form.ersetzt.is_some() {
                    s.fach.waehlen(&id);
                }
                form.vorschau = Some(l);
                form.modell = modell.into();
                form.datei.clear();
                form.meldung.clear();
                s.fach.formular = Some(form);
                Ok(())
            }
        }
    }
    pub fn detail(&mut self, teil: String, liste: Option<usize>) {
        self.sprung = Some((teil, liste));
    }
    pub fn zeigen(
        &mut self,
        ui: &mut Ui,
        bereich: Bereich,
        s: &mut Stand,
        wahl: Option<&str>,
    ) -> Option<String> {
        self.stand = std::mem::take(s);
        self.plan.aktualisiere(&self.stand);
        let verbindung = wahl.map(|w| (bereich, w.to_owned()));
        if self.sprung.is_some() || self.verknuepft != verbindung {
            self.verknuepft = verbindung;
            self.wahl = wahl.map(str::to_owned);
            let sprung = self.sprung.take();
            let liste = sprung.as_ref().and_then(|v| v.1);
            if let Some(k) = sprung.as_ref().map(|q| q.0.as_str()).or(wahl) {
                match bereich {
                    Bereich::Traeger => {
                        if self.stand.fach.formular.is_none()
                            && self.stand.aktiv() != Some(k)
                            && self.stand.fach.alle().any(|f| f.quelle.plan.member_id == k)
                        {
                            self.traeger(k)
                        }
                    }
                    Bereich::Flaechen => {
                        self.flaechenansicht.wahl(&self.stand.flaechen, k);
                        if let Some(i) = liste.filter(|i| *i < self.stand.plattenanschluesse.len())
                        {
                            self.anschlussansicht.oeffnen(i)
                        }
                    }
                    Bereich::Fundamente => {
                        self.fundamentansicht
                            .wahl(&self.plan, self.stand.fundament.as_ref(), k)
                    }
                    Bereich::Stuetzen => {
                        self.stuetzenansicht
                            .wahl(&self.plan, self.stand.stuetzenkorb.as_ref(), k)
                    }
                    Bereich::Pfahlkopf => {
                        self.pfahlkopfansicht
                            .wahl(&self.plan, self.stand.pfahlkopf.as_ref(), k)
                    }
                    Bereich::Spannstahl => {
                        self.spannstahlansicht
                            .wahl(&self.plan, self.stand.spannstahl.as_ref(), k)
                    }
                    Bereich::Zugband => {
                        self.zugbandansicht
                            .wahl(&self.plan, self.stand.zugband.as_ref(), k, liste)
                    }
                }
            }
        }
        let zugband = self.zugbandansicht.index();
        let vorher = self.auswahl(bereich).map(str::to_owned);
        if let Some((info, fehler)) = self.hinweis.clone() {
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("×").clicked() {
                    self.hinweis = None
                }
                ui.colored_label(if fehler { RED } else { TEAL }, info);
            });
        }
        self.datei(ui);
        ui.push_id(("bewehrung",bereich.titel()),|ui| match bereich{
            Bereich::Flaechen=>{
                self.anschlussansicht.zeigen(ui,&self.plan,&self.stand.flaechen,&mut self.stand.plattenanschluesse);
                self.flaechenansicht.zeigen(ui,&self.plan,&mut self.stand.flaechen)
            }
            Bereich::Fundamente=>self.fundamentansicht.zeigen(ui,&self.plan,&mut self.stand.fundament),
            Bereich::Stuetzen=>self.stuetzenansicht.zeigen(ui,&self.plan,&mut self.stand.stuetzenkorb),
            Bereich::Pfahlkopf=>self.pfahlkopfansicht.zeigen(ui,&self.plan,&mut self.stand.pfahlkopf),
            Bereich::Spannstahl=>self.spannstahlansicht.zeigen(ui,&self.plan,&mut self.stand.spannstahl),
            Bereich::Zugband=>self.zugbandansicht.zeigen(ui,&self.plan,&mut self.stand.zugband),
            Bereich::Traeger=>{
                if !self.projektleiste(ui) {
                    if let Some(f)=self.stand.fach.feld.as_mut(){
                        if self.feldansicht.zeigen(ui,f,&self.plan) { self.ausgabe=Some(Datei::Rueckgabe); }
                    }else{
                        ui.label("Trägerachse im Modell wählen und Querschnitt sowie Schnittgrößen aus der Gesamtberechnung prüfen. Alternativ die Bewehrungsvorgaben von Hand eingeben.");
                    }
                }
            }
        });
        ui.collapsing("Notiz zur Bewehrung", |ui| {
            ui.add(
                TextEdit::multiline(&mut self.stand.notiz)
                    .char_limit(12000)
                    .desired_width(f32::INFINITY),
            )
        });
        let neu = if bereich == Bereich::Zugband && self.zugbandansicht.index() != zugband {
            self.zugbandansicht
                .bauteil(&self.plan, self.stand.zugband.as_ref())
        } else {
            self.auswahl(bereich)
                .map(str::to_owned)
                .filter(|id| Some(id) != vorher.as_ref())
        };
        *s = std::mem::take(&mut self.stand);
        neu
    }
    fn auswahl(&self, b: Bereich) -> Option<&str> {
        match b {
            Bereich::Traeger => self.stand.aktiv(),
            Bereich::Flaechen => self.flaechenansicht.aktiv(&self.stand.flaechen),
            Bereich::Fundamente => self.fundamentansicht.aktiv(self.stand.fundament.as_ref()),
            Bereich::Stuetzen => self.stuetzenansicht.aktiv(self.stand.stuetzenkorb.as_ref()),
            Bereich::Pfahlkopf => self.pfahlkopfansicht.aktiv(self.stand.pfahlkopf.as_ref()),
            Bereich::Spannstahl => self.spannstahlansicht.aktiv(self.stand.spannstahl.as_ref()),
            Bereich::Zugband => None,
        }
    }
    pub fn agent(&mut self, ui: &mut Ui, s: &mut Stand) {
        let Some(f) = s.fach.feld.as_mut() else {
            ui.label("Für Bewehrungsvorschläge einen Träger wählen.");
            return;
        };
        if let Some(v) = self.ki.zeigen(ui, f, self.feldansicht.fokus(f), &s.blatt) {
            f.eingabe = v;
            self.feldansicht = Default::default();
            s.vorschlag = None;
        }
    }
}
impl Sicht {
    pub(crate) fn setze_sperre(&mut self, aktiv: bool) {
        self.plan.ausgabesperre = aktiv;
    }
}
