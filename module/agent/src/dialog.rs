use super::*;
use egui::{Context, Modal, RichText, ScrollArea, Ui};
use std::path::PathBuf;
struct Login {
    rx: mpsc::Receiver<R<Option<Vec<String>>>>,
    aktiv: Arc<AtomicBool>,
}
impl Drop for Login {
    fn drop(&mut self) {
        self.aktiv.store(false, Ordering::Release)
    }
}

pub struct Einrichtung {
    datei: Option<PathBuf>,
    aktiv: Client,
    empfang: mpsc::Receiver<Nachfrage>,
    frage: Option<Nachfrage>,
    offen: bool,
    start: bool,
    neu: Profil,
    login: Option<Login>,
    modelle: Option<Vec<String>>,
    status: String,
}
impl Drop for Einrichtung {
    fn drop(&mut self) {
        self.verwerfen()
    }
}
impl Einrichtung {
    /// Ohne persönlichen Pfad bleiben automatisierte Bilder und Tests offline.
    pub fn laden(datei: Option<PathBuf>) -> Self {
        let (tx, empfang) = mpsc::channel();
        let mut offen = datei.is_some();
        let mut status = String::new();
        let mut profil = Profil::default();
        if let Some(p) = datei.as_ref().filter(|p| p.exists()) {
            if let Some(v) = std::fs::read(p)
                .ok()
                .filter(|b| b.len() < 16 * 1024)
                .and_then(|b| serde_json::from_slice::<Profil>(&b).ok())
                .filter(|p| p.pruefen().is_ok())
            {
                profil = v;
                offen = false;
            } else {
                status =
                    "Gespeicherte Einstellungen sind unvollständig. Es ist kein Anbieter aktiv."
                        .into()
            }
        }
        let aktiv = Client {
            profil: profil.clone(),
            aktiv: Arc::new(AtomicBool::new(true)),
            eingang: tx,
        };
        Self {
            datei,
            aktiv,
            empfang,
            frage: None,
            offen,
            start: offen,
            neu: profil,
            login: None,
            modelle: None,
            status,
        }
    }
    pub fn vorbereiten(&mut self, c: &Context) {
        if self.frage.is_none() {
            if let Ok(f) = self.empfang.try_recv() {
                if f.aktiv.load(Ordering::Acquire) {
                    self.frage = Some(f)
                }
            }
        }
        c.data_mut(|d| d.insert_temp(id(), self.aktiv.clone()));
    }
    pub fn titel(&self) -> String {
        self.aktiv.profil.titel()
    }
    pub fn offen(&self) -> bool {
        self.offen || self.frage.is_some()
    }
    pub fn oeffnen(&mut self) {
        self.neu = self.aktiv.profil.clone();
        self.offen = true;
        self.status.clear();
    }
    fn verwerfen(&mut self) {
        self.aktiv.aktiv.store(false, Ordering::Release);
        self.frage = None;
        while self.empfang.try_recv().is_ok() {}
    }
    pub fn wechsel(&mut self) {
        self.verwerfen();
        self.aktiv.aktiv = Arc::new(AtomicBool::new(true));
    }
    fn sichern(&mut self) -> R<()> {
        for x in [&mut self.neu.lokal, &mut self.neu.server] {
            x.modell = x.modell.trim().into();
            x.basis = x.basis.trim().into();
        }
        self.neu.chatgpt = self.neu.chatgpt.trim().into();
        self.neu.pruefen()?;
        if let Some(datei) = &self.datei {
            if let Some(dir) = datei.parent() {
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
            let tmp = datei.with_extension(format!("json.{}.neu", std::process::id()));
            let bytes = serde_json::to_vec_pretty(&self.neu).map_err(|e| e.to_string())?;
            std::fs::write(&tmp, bytes)
                .and_then(|_| std::fs::rename(tmp, datei))
                .map_err(|_| "Persönliche Einstellungen konnten nicht gespeichert werden.")?;
        }
        self.wechsel();
        self.aktiv.profil = self.neu.clone();
        self.schliessen();
        Ok(())
    }
    fn schliessen(&mut self) {
        self.offen = false;
        self.start = false;
        self.login = None;
        self.status.clear();
    }
    fn anmelden(&mut self, ctx: &Context, login: bool) {
        if self.login.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        let aktiv = Arc::new(AtomicBool::new(true));
        self.login = Some(Login {
            rx,
            aktiv: aktiv.clone(),
        });
        self.status = if login {
            "Anmeldung prüfen und bei Bedarf im Browser abschließen …"
        } else {
            "Vorhandene ChatGPT-Anmeldung prüfen …"
        }
        .into();
        std::thread::spawn(move || {
            let _ = tx.send(chatgpt::modelle(login, aktiv));
            ctx.request_repaint();
        });
    }
    fn konto(&mut self, ui: &mut Ui) {
        ui.label("Die Codex CLI verwaltet die Anmeldung. STRUCT speichert keine Zugangsdaten.");
        if let Some(r) = self.login.as_ref().map(|l| l.rx.try_recv()) {
            match r {
                Err(mpsc::TryRecvError::Empty) => {
                    ui.spinner();
                    ui.ctx().request_repaint_after(Duration::from_millis(250));
                }
                v => {
                    self.login = None;
                    self.modelle = None;
                    self.status = match v {
                        Ok(Ok(Some(m))) => {
                            self.modelle = Some(m);
                            "ChatGPT ist angemeldet. Gewünschtes Modell wählen.".into()
                        }
                        Ok(Ok(None)) => "Noch keine ChatGPT-Anmeldung vorhanden.".into(),
                        Ok(Err(e)) => e,
                        Err(_) => "Verbindung beendet.".into(),
                    }
                }
            }
        }
        ui.horizontal_wrapped(|ui| {
            if self.login.is_some() {
                if ui.button("Vorgang abbrechen").clicked() {
                    self.login = None;
                    self.status.clear()
                }
            } else {
                if self.modelle.is_none() && ui.button("Bei ChatGPT anmelden").clicked() {
                    self.anmelden(ui.ctx(), true)
                }
                if ui.button("Anmeldung und Modelle prüfen").clicked() {
                    self.anmelden(ui.ctx(), false)
                }
            }
        });
        if let Some(m) = &self.modelle {
            egui::ComboBox::from_id_salt("chatmodell")
                .selected_text(if self.neu.chatgpt.is_empty() {
                    "Modell wählen"
                } else {
                    &self.neu.chatgpt
                })
                .show_ui(ui, |ui| {
                    for t in m {
                        ui.selectable_value(&mut self.neu.chatgpt, t.clone(), t);
                    }
                });
        }
        feld(
            ui,
            "Modellkennung",
            &mut self.neu.chatgpt,
            "Kennung aus der Modellauswahl",
        );
    }
    fn profil(&mut self, ui: &mut Ui) {
        ui.label(RichText::new("KI-Agent einrichten").strong().size(21.));
        ui.label("Deine Wahl gilt für Tragwerk, Bewehrung und Holzbau. Alle Eingaben und Berechnungen funktionieren auch ohne KI.");
        ui.add_space(6.);
        let alt = self.neu.anbieter;
        ui.horizontal_wrapped(|ui| {
            for (typ, name) in [
                (Wahl::Aus, "Ohne KI"),
                (Wahl::ChatGPT, "ChatGPT"),
                (Wahl::Lokal, "Lokales Modell"),
                (Wahl::Server, "Modellserver"),
            ] {
                ui.selectable_value(&mut self.neu.anbieter, typ, name);
            }
        });
        ui.separator();
        if self.neu.anbieter != alt {
            self.status.clear();
            self.login = None;
            self.modelle = None;
            if self.neu.anbieter == Wahl::ChatGPT {
                self.anmelden(ui.ctx(), false)
            }
        }
        match self.neu.anbieter {
            Wahl::Aus => {
                ui.label("Du kannst den KI-Agenten jederzeit über Einstellungen einrichten. Lokale Regeln stehen unabhängig davon bereit.");
            }
            Wahl::ChatGPT => self.konto(ui),
            w => {
                let lokal = w == Wahl::Lokal;
                let x = if lokal {
                    &mut self.neu.lokal
                } else {
                    &mut self.neu.server
                };
                feld(
                    ui,
                    "Basis-URL",
                    &mut x.basis,
                    if lokal {
                        "http://127.0.0.1:18473/v1"
                    } else {
                        "https://modell.example/v1"
                    },
                );
                feld(ui, "Modell", &mut x.modell, "Kennung auf dem Server");
                match modell::ziel(&x.basis, lokal) {
                    Ok(url) => {
                        if !lokal && url.starts_with("http:") {
                            ui.colored_label(ui.visuals().warn_fg_color,"Privates Netz ohne Transportverschlüsselung. Nur geeignete Testdaten senden.");
                        }
                        ui.label(format!("Ziel · {url}"));
                    }
                    Err(e) => {
                        ui.label(e);
                    }
                }
                ui.label(if lokal{"Nur auf diesem Rechner. Verwende einen Dienst, der lokal arbeitet und keine Daten weiterleitet."}
                    else{"OpenAI-kompatibler Server. Zugangsdaten gehören nicht in die Adresse. Für HTTPS ist eine getrennte Konfiguration per Umgebung möglich."});
            }
        }
        if matches!(self.neu.anbieter, Wahl::ChatGPT | Wahl::Server) {
            ui.label("Vor jeder Übermittlung zeigt STRUCT die Daten. Senden erfordert deine Bestätigung.");
        }
        if !self.status.is_empty() {
            ui.label(&self.status);
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(self.login.is_none(), egui::Button::new("Auswahl speichern"))
                .clicked()
            {
                if let Err(e) = self.sichern() {
                    self.status = e;
                }
            }
            if self.start && ui.button("Später einrichten").clicked() {
                self.neu = self.aktiv.profil.clone();
                self.neu.anbieter = Wahl::Aus;
                if let Err(e) = self.sichern() {
                    self.status = e;
                }
            }
            if ui.button("Abbrechen").clicked() {
                self.schliessen()
            }
        });
    }
    pub fn zeigen(&mut self, c: &Context) {
        let max = (c.screen_rect().width() - 55.).clamp(210., 480.);
        let hoehe = (c.screen_rect().height() - 76.).max(180.);
        if let Some(f) = &self.frage {
            let mut ende = None;
            let response=Modal::new(Id::new("struct-auftrag")).show(c,|ui|{
                ui.set_width(max);
                ui.heading("Diese Anfrage senden?");
                ui.label(format!("{} · {}",f.ziel,f.modell));
                ui.label("Prüfe, ob du diesen Inhalt übermitteln darfst. Er kann Angaben aus dem Projekt und frühere Nachrichten enthalten.");
                ScrollArea::vertical().max_height((hoehe-190.).max(96.)).show(ui,|ui|{
                    ui.add(egui::Label::new(RichText::new(&f.inhalt).monospace().size(12.)).wrap().selectable(true));
                });
                ui.separator();
                ui.horizontal_wrapped(|ui|{
                    if ui.button("Abbrechen").clicked(){ende=Some(false)}
                    if ui.button("Einmal senden").clicked(){ende=Some(true)}
                });
            });
            if response.should_close()
                || !f.aktiv.load(Ordering::Acquire)
                || f.erstellt.elapsed().as_secs() >= 300
            {
                ende = Some(false)
            }
            if let Some(ok) = ende {
                let _ = f.antwort.send(ok);
                self.frage = None;
            } else {
                c.request_repaint_after(Duration::from_secs(2))
            }
        } else if self.offen {
            if Modal::new(Id::new("struct-auswahl"))
                .show(c, |ui| {
                    ui.set_width(max);
                    ScrollArea::vertical()
                        .max_height(hoehe)
                        .show(ui, |ui| self.profil(ui));
                })
                .should_close()
            {
                self.schliessen()
            }
        }
    }
}
fn feld(ui: &mut Ui, label: &str, x: &mut String, hint: &str) {
    ui.label(label);
    ui.add(
        egui::TextEdit::singleline(x)
            .hint_text(hint)
            .desired_width(f32::INFINITY)
            .char_limit(1024),
    );
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn persoenliche_wahl_und_abbruch_vor_dem_senden() {
        let pfad = std::env::temp_dir().join(format!(
            "struct-einstellungen-{}-{}.json",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut d = Einrichtung::laden(Some(pfad.clone()));
        let c = Context::default();
        assert!(d.offen());
        let _ = c.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(720., 620.),
                )),
                ..Default::default()
            },
            |ctx| {
                d.vorbereiten(ctx);
                d.zeigen(ctx);
            },
        );
        assert!(Client::fuer(&c).is_err());
        d.neu.anbieter = Wahl::Server;
        d.neu.server = Adresse {
            basis: "https://modell.invalid/v1".into(),
            modell: "Test".into(),
        };
        d.sichern().unwrap();
        let mut d = Einrichtung::laden(Some(pfad));
        assert!(!d.offen());
        d.vorbereiten(&c);
        let client = Client::fuer(&c).unwrap();
        let ctx = c.clone();
        let auftrag = std::thread::spawn(move || {
            client.senden(
                &ctx,
                serde_json::json!({"messages":[{"role":"user","content":"Synthetische Auswahl"}]}),
            )
        });
        let f = d.empfang.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(f.inhalt.contains("Synthetische Auswahl"));
        assert_eq!(f.ziel, "https://modell.invalid/v1/chat/completions");
        d.wechsel();
        assert!(!f.aktiv.load(Ordering::Acquire));
        f.antwort.send(true).unwrap();
        assert_eq!(auftrag.join().unwrap().unwrap_err(), ABBRUCH);
    }
}
