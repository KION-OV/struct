//! Persönliche Auswahl für Tragwerk, Bewehrung und Holzbau.
//! Der Anschluss liegt im aktuellen egui-Kontext, nie im Fachentwurf.
mod chatgpt;
mod dialog;
mod modell;
pub use dialog::Einrichtung;
use egui::{Context, Id};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc, Arc,
};
use std::time::Duration;

type R<T> = Result<T, String>;
const GRENZE: usize = 512 * 1024;
const ABBRUCH: &str = "Anfrage abgebrochen oder Stand geändert.";
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
enum Wahl {
    #[default]
    Aus,
    Lokal,
    Server,
    ChatGPT,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Adresse {
    basis: String,
    modell: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Profil {
    anbieter: Wahl,
    lokal: Adresse,
    server: Adresse,
    chatgpt: String,
}
impl Default for Profil {
    fn default() -> Self {
        let vorgabe = |name: &str| {
            ["KIONOV_AI_", "KIONOV_ASTRA_"].iter().find_map(|praefix| {
                std::env::var(format!("{praefix}{name}"))
                    .ok()
                    .map(|s| s.trim().to_owned())
                    .filter(|s| !s.is_empty())
            })
        };
        let port = vorgabe("PORT")
            .and_then(|v| v.parse::<u16>().ok())
            .filter(|p| *p > 0)
            .unwrap_or(18473);
        let modell = vorgabe("MODEL")
            .filter(|s| modellname(s))
            .unwrap_or_else(|| "grat".to_owned());
        Self {
            anbieter: Wahl::Aus,
            lokal: Adresse {
                basis: format!("http://127.0.0.1:{port}/v1"),
                modell,
            },
            server: Adresse::default(),
            chatgpt: String::new(),
        }
    }
}
fn modellname(m: &str) -> bool {
    !m.is_empty()
        && m.len() <= 200
        && m.is_ascii()
        && !m.starts_with("sk-")
        && m.chars()
            .all(|c| c.is_ascii_alphanumeric() || ".:/_-@+".contains(c))
        && !m.contains("://")
}
impl Profil {
    fn pruefen(&self) -> R<()> {
        for (x, lokal) in [(&self.lokal, true), (&self.server, false)] {
            if !x.basis.is_empty() {
                modell::ziel(&x.basis, lokal)?;
            }
            if !x.modell.is_empty() && !modellname(&x.modell) {
                return Err("Modellkennung ohne Leerzeichen und Zugangsdaten angeben.".into());
            }
        }
        if !self.chatgpt.is_empty() && !modellname(&self.chatgpt) {
            return Err("Ungültige ChatGPT-Modellkennung.".into());
        }
        if self.anbieter != Wahl::Aus && !modellname(self.modell()) {
            return Err("Bitte ein Modell auswählen oder die Kennung eintragen.".into());
        }
        self.ziel().map(|_| ())
    }
    fn modell(&self) -> &str {
        match self.anbieter {
            Wahl::Aus => "",
            Wahl::Lokal => &self.lokal.modell,
            Wahl::Server => &self.server.modell,
            Wahl::ChatGPT => &self.chatgpt,
        }
    }
    fn ziel(&self) -> R<String> {
        match self.anbieter {
            Wahl::Aus => Ok("Ohne KI".into()),
            Wahl::Lokal => modell::ziel(&self.lokal.basis, true),
            Wahl::Server => modell::ziel(&self.server.basis, false),
            Wahl::ChatGPT => Ok("ChatGPT · OpenAI über Codex".into()),
        }
    }
    fn titel(&self) -> String {
        let name = match self.anbieter {
            Wahl::Aus => return "Ohne KI".into(),
            Wahl::Lokal => "Lokal",
            Wahl::Server => "Modellserver",
            Wahl::ChatGPT => "ChatGPT",
        };
        format!("{name} · {}", self.modell())
    }
}

struct Nachfrage {
    ziel: String,
    modell: String,
    inhalt: String,
    antwort: mpsc::Sender<bool>,
    aktiv: Arc<AtomicBool>,
    erstellt: std::time::Instant,
}
#[derive(Clone)]
pub struct Client {
    profil: Profil,
    aktiv: Arc<AtomicBool>,
    eingang: mpsc::Sender<Nachfrage>,
}
fn id() -> Id {
    Id::new("KIONOV.struct/ki-verbindung")
}
impl Client {
    pub fn fuer(ctx: &Context) -> R<Self> {
        let c = ctx
            .data(|d| d.get_temp::<Client>(id()))
            .ok_or("Bitte den KI-Agenten in den Einstellungen einrichten.")?;
        if c.profil.anbieter == Wahl::Aus {
            return Err("Der KI-Agent ist ausgeschaltet. Über Einstellungen kannst du ein Modell auswählen.".into());
        }
        c.pruefen()?;
        Ok(c)
    }
    pub fn lokal(modell: String, port: u16) -> R<Self> {
        if port == 0 {
            return Err("Port fehlt.".into());
        }
        let mut profil = Profil {
            anbieter: Wahl::Lokal,
            ..Default::default()
        };
        profil.lokal = Adresse {
            basis: format!("http://127.0.0.1:{port}/v1"),
            modell,
        };
        profil.pruefen()?;
        Ok(Self {
            profil,
            aktiv: Arc::new(AtomicBool::new(true)),
            eingang: mpsc::channel().0,
        })
    }
    pub fn modell(&self) -> &str {
        self.profil.modell()
    }
    pub fn titel(&self) -> String {
        self.profil.titel()
    }
    pub fn chatgpt(&self) -> bool {
        self.profil.anbieter == Wahl::ChatGPT
    }
    pub fn grat(&self) -> bool {
        !self.chatgpt() && self.modell().eq_ignore_ascii_case("grat")
    }
    fn pruefen(&self) -> R<()> {
        if !self.aktiv.load(Ordering::Acquire) {
            return Err(ABBRUCH.into());
        }
        self.profil.pruefen()
    }
    /// Aufruf im Fachthread. Nur das lokale Modell darf ohne zusätzlichen
    /// Sendedialog direkt auf den dort ausdrücklich erteilten Auftrag antworten.
    pub fn senden(&self, ctx: &Context, mut body: Value) -> R<Value> {
        self.pruefen()?;
        if !body.is_object() || !body["messages"].is_array() {
            return Err("Ungültiger Nachrichtenaufbau.".into());
        }
        body["model"] = Value::String(self.modell().into());
        if !self.grat() {
            body.as_object_mut().unwrap().remove("chat_template_kwargs");
        }
        let ziel = self.profil.ziel()?;
        if body.to_string().len() > GRENZE {
            return Err("Anfrage zu groß. Auswahl verkleinern.".into());
        }
        if matches!(self.profil.anbieter, Wahl::ChatGPT | Wahl::Server) {
            let (tx, rx) = mpsc::channel();
            let inhalt = if self.chatgpt() {
                chatgpt::auftrag(&body)?
            } else {
                serde_json::to_string_pretty(&body).map_err(|e| e.to_string())?
            };
            self.eingang
                .send(Nachfrage {
                    ziel: ziel.clone(),
                    modell: self.modell().into(),
                    inhalt,
                    antwort: tx,
                    aktiv: self.aktiv.clone(),
                    erstellt: std::time::Instant::now(),
                })
                .map_err(|_| ABBRUCH)?;
            ctx.request_repaint();
            if rx.recv_timeout(Duration::from_secs(300)) != Ok(true) {
                return Err(ABBRUCH.into());
            }
        }
        self.pruefen()?;
        let antwort = match self.profil.anbieter {
            Wahl::Aus => return Err("KI ausgeschaltet.".into()),
            Wahl::Lokal | Wahl::Server => {
                modell::anfrage(&ziel, body, self.profil.anbieter == Wahl::Server)
            }
            Wahl::ChatGPT => chatgpt::anfrage(self.modell(), &body, self.aktiv.clone()),
        }?;
        self.pruefen()?;
        Ok(antwort)
    }
}
impl Client {
    #[doc(hidden)]
    pub fn lokaltest(ctx: &Context, modell: String, port: u16) -> R<()> {
        let c = Self::lokal(modell, port)?;
        ctx.data_mut(|d| d.insert_temp(id(), c));
        Ok(())
    }
}
