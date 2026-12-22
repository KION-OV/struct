//! Fachvorschläge der Holzwerkplanung im gemeinsamen Agentendialog.
use crate::{anschluss::hash, design::*, plan::Plan, werk::*};
use eframe::egui::*;
use serde_json::{json, Value};
use std::sync::mpsc::{self, Receiver};
#[derive(Default)]
pub struct Assistent {
    dienst: String,
    frage: String,
    dialog: Vec<String>,
    auswahl: String,
    auftrag: Option<(String, Receiver<Result<Value, String>>)>,
    vorschlag: Option<Vorschlag>,
    meldung: String,
}
struct Vorschlag {
    stand: String,
    text: String,
    gruppe: Option<(usize, Gruppe, String)>,
    bohren: Option<(usize, usize, Bohrung)>,
    quelle: String,
}
fn anfrage(
    ctx: &Context,
    client: agenten::Client,
    frage: String,
    status: Vec<String>,
) -> Result<Value, String> {
    let modell = client.modell();
    let mut schema = crate::dialog::schema();
    let mut bestand = String::new();
    if let Some(k) = status
        .first()
        .and_then(|s| serde_json::from_str::<Value>(s).ok())
    {
        let mut ids = std::collections::BTreeSet::from([""]);
        let mut n = 0;
        for t in k["teile"].as_array().into_iter().flatten() {
            if let Some(id) = t["teil"].as_str() {
                ids.insert(id);
                let anzahl = t["lokaleBohrungen"].as_array().map_or(0, Vec::len);
                bestand.push_str(&format!(
                    "Teil {id:?} hat {anzahl} vorhandene Bohrung(en). "
                ));
                for b in t["lokaleBohrungen"].as_array().into_iter().flatten() {
                    bestand.push_str(&format!(
                        "Loch {} ist vorhanden, ziel={id:?}, bohrungen=[{}], Start XYZ {} mm. ",
                        b["kennung"], b["bohrindex"], b["start"]
                    ));
                }
            }
            n = n.max(t["lokaleBohrungen"].as_array().map_or(0, Vec::len));
        }
        for s in k["stifte"].as_array().into_iter().flatten() {
            if let Some(id) = s[0].as_str() {
                ids.insert(id);
            }
        }
        schema["properties"]["ziel"]["enum"] = json!(ids);
        if n > 0 {
            schema["properties"]["bohrungen"]["items"]["enum"] = json!((0..n).collect::<Vec<_>>());
        }
    }
    let mut body = json!({"model":modell,"messages":[{"role":"system","content":crate::dialog::REGEL},{"role":"user","content":format!("Kontext und Gespräch: {}\nBestand unabhängig von Stiftbefunden: {bestand}\nAktuelle Nachricht: {frage}",status.join("\n"))}],"temperature":0,"max_tokens":400,"stream":false});
    if client.grat() || client.chatgpt() {
        body["chat_template_kwargs"] = json!({"enable_thinking":false});
        body["response_format"] = json!({"type":"json_schema","json_schema":{"name":"werkzeug","strict":true,"schema":schema}});
    } else {
        body["tools"] = json!([{"type":"function","function":{"name":"werkplanung","description":"Prüfbare lokale Aktion oder Rückfrage","parameters":schema}}]);
        body["tool_choice"] = json!("required");
    }
    let v = client.senden(ctx, body)?;
    if client.grat() || client.chatgpt() {
        let text = v["choices"][0]["message"]["content"]
            .as_str()
            .ok_or("Leere Modellantwort.")?
            .trim();
        let text = text
            .rsplit("</think>")
            .next()
            .unwrap_or("")
            .trim()
            .trim_start_matches("```json")
            .trim_matches('`')
            .trim();
        return serde_json::from_str(text)
            .map_err(|_| "Das Modell hat keinen gültigen Werkzeugauftrag geliefert.".into());
    }
    let tools = v["choices"][0]["message"]["tool_calls"]
        .as_array()
        .filter(|x| x.len() == 1)
        .ok_or("Das Modell muss genau ein Werkzeug wählen.")?;
    let f = &tools[0]["function"];
    let a: Value =
        serde_json::from_str(f["arguments"].as_str().ok_or("Werkzeugargumente fehlen.")?)
            .map_err(|e| e.to_string())?;
    if f["name"] != "werkplanung" {
        return Err("Unbekanntes Werkzeug.".into());
    }
    Ok(a)
}
fn stand(w: &Werk, p: &Plan) -> String {
    hash(&(&p.bezug, &w.projekt, &w.auftrag, &w.text))
}
fn werkzeug(w: &Werk, p: &Plan, wert: &Value, quelle: &str) -> Result<Vorschlag, String> {
    let m = &w.projekt;
    let grund = wert["begruendung"]
        .as_str()
        .filter(|s| !s.trim().is_empty() && s.len() < 4000)
        .ok_or("Begründung fehlt.")?;
    let mut v = Vorschlag {
        stand: stand(w, p),
        text: format!("{grund}\n{}", m.bericht(p)),
        gruppe: None,
        bohren: None,
        quelle: quelle.into(),
    };
    match wert["name"].as_str() {
        Some("rueckfrage") => {}
        Some("bohrung_vorschlagen") => {
            let n = wert["index"].as_u64().ok_or("Ungültige Position.")? as usize;
            let funde = m.funde();
            let f = funde.get(n).ok_or("Position fehlt.")?;
            if !matches!(
                f.status.as_str(),
                "Bohrdaten offen" | "Versatz" | "Achse falsch" | "Keine passende Gegenbohrung"
            ) {
                return Err("Diese Position braucht eine manuelle Prüfung.".into());
            }
            let i = m
                .gruppen
                .iter()
                .position(|g| g.id == f.gruppe)
                .ok_or("Gruppe fehlt")?;
            let g = &m.gruppen[i];
            let j = g
                .teile
                .iter()
                .position(|t| t.id == f.teil)
                .ok_or("Teil fehlt")?;
            let s = g
                .stifte
                .iter()
                .find(|s| s.id == f.stift)
                .ok_or("Stift fehlt")?;
            let t = &g.teile[j];
            let (a, sack) = t
                .vorschlag(&s.achse)
                .ok_or("Kein eindeutiger Bohrweg vom Rand bis zum Stiftende.")?;
            let art = if sack {
                "Sackbohrung"
            } else {
                "Durchgangsbohrung"
            };
            v.text=format!("{grund}\n{} / {} / {} · Neue {art} entlang der Stiftachse. Annahme gleicher Nenndurchmesser. Bestehende Bearbeitungen, Abstände und Tragfähigkeit separat prüfen.",f.gruppe,f.teil,f.stift);
            v.bohren = Some((
                i,
                j,
                Bohrung {
                    werkzeug: None,
                    sack,
                    id: format!("B-{}", s.id),
                    quelle: quelle.into(),
                    achse: a,
                },
            ));
        }
        _ => return Err("Nicht unterstütztes Werkzeug.".into()),
    }
    Ok(v)
}
impl Assistent {
    pub fn ohne_kontext(&self) -> Self {
        Self::default()
    }
    pub fn ui(
        &mut self,
        ui: &mut Ui,
        w: &mut Werk,
        p: &Plan,
        i: usize,
        wahl: Option<&str>,
        stift: usize,
    ) {
        let m = &w.projekt;
        let e = m.fehler(p);
        ui.label(txt(format!(
            "{} Baugruppen · {} offene Punkte",
            m.gruppen.len(),
            e.len()
        )));
        ui.label(txt("Lokale Regeln · Achsen, Tiefen und Durchmesser"));
        if ui.button("Prüftext vorbereiten").clicked() {
            self.vorschlag = werkzeug(
                w,
                p,
                &json!({"name":"rueckfrage","begruendung":"Prüfstand für die Werkplanung"}),
                "Lokale Regel",
            )
            .ok();
        }
        let funde = m.funde();
        for (i, f) in funde.iter().enumerate().filter(|(_, f)| {
            matches!(
                f.status.as_str(),
                "Bohrdaten offen" | "Keine passende Gegenbohrung"
            )
        }) {
            if ui
                .button(format!(
                    "{} / {} / {} · Bohrung vorschlagen",
                    f.gruppe, f.stift, f.teil
                ))
                .clicked()
            {
                match werkzeug(
                    w,
                    p,
                    &json!({"name":"bohrung_vorschlagen","index":i,"begruendung":"Keine Bohrdaten hinterlegt."}),
                    "Lokale Regel",
                ) {
                    Ok(v) => self.vorschlag = Some(v),
                    Err(e) => self.meldung = e,
                }
            }
        }
        let kontext = crate::dialog::kontext(w, i, wahl, stift);
        let key = hash(&(i, wahl, stift));
        if self.auswahl != key {
            self.auftrag = None;
            self.dialog.clear();
            self.vorschlag = None;
            self.auswahl = key.clone();
        }
        ui.separator();
        ui.label(bold("Mit dem KI-Agenten sprechen", 14.));
        for s in &self.dialog {
            ui.label(txt(s));
        }
        let edit = ui.add(
            TextEdit::singleline(&mut self.frage)
                .hint_text("Was möchtest du ändern oder prüfen?")
                .desired_width(f32::INFINITY),
        );
        if self.auftrag.is_none()
            && (ui.button("KI-Agent fragen").clicked()
                || edit.lost_focus() && ui.input(|a| a.key_pressed(Key::Enter)))
        {
            let client = agenten::Client::fuer(ui.ctx());
            if let Err(e) = &client {
                self.meldung = e.clone()
            } else if !self.frage.trim().is_empty() {
                let client = client.unwrap();
                self.dienst = client.titel();
                if kontext.len() > 24000
                    || w.projekt.gruppen.get(i).is_some_and(|g| {
                        g.teile.len() > 40
                            || g.stifte.len() > 60
                            || g.teile.iter().any(|t| t.bohrungen.len() > 60)
                    })
                {
                    self.meldung = "Gruppe zu umfangreich. Bitte kleinere Baugruppe wählen.".into();
                } else {
                    let (tx, rx) = mpsc::channel();
                    self.auftrag = Some((hash(&(stand(w, p), &key)), rx));
                    self.meldung.clear();
                    let (q, ctx) = (std::mem::take(&mut self.frage), ui.ctx().clone());
                    let mut info = vec![kontext];
                    info.extend(
                        self.dialog
                            .iter()
                            .skip(self.dialog.len().saturating_sub(8))
                            .cloned(),
                    );
                    self.dialog.push(format!("Du · {q}"));
                    self.vorschlag = None;
                    std::thread::spawn(move || {
                        let _ = tx.send(anfrage(&ctx, client, q, info));
                        ctx.request_repaint();
                    });
                }
            } else {
                self.meldung =
                    "Bitte eine Nachricht eingeben. Manuelle Bearbeitung bleibt verfügbar.".into()
            }
        }
        if let Some((id, rx)) = &self.auftrag {
            ui.label(txt("Der KI-Agent prüft die Anfrage …"));
            if let Ok(result) = rx.try_recv() {
                let v = result.and_then(|v| {
                    if *id != hash(&(stand(w, p), &key)) {
                        return Err("Auswahl oder Projekt geändert. Antwort verworfen.".into());
                    }
                    let op = v["name"].as_str().unwrap_or("");
                    let grund = v["begruendung"].as_str().unwrap_or("").to_string();
                    match op {
                        "fragen" => Err(if grund.is_empty() {
                            "Welches Teil und welches Maß meinst du?".into()
                        } else {
                            grund
                        }),
                        "pruefen" => Err(crate::dialog::bericht(w, p)),
                        "rueckfrage" | "bohrung_vorschlagen" => {
                            let a = werkzeug(w, p, &v, &self.dienst)?;
                            if a.bohren.as_ref().is_some_and(|(k, _, _)| *k != i) {
                                return Err(
                                    "Welche Position der aktuellen Gruppe meinst du?".into()
                                );
                            }
                            Ok(a)
                        }
                        _ => {
                            let g = m
                                .gruppen
                                .get(i)
                                .ok_or("Bitte zuerst eine Baugruppe auswählen.")?;
                            let (neu, delta) = crate::dialog::aendern(g, &v)?;
                            Ok(Vorschlag {
                                stand: stand(w, p),
                                text: grund,
                                gruppe: Some((i, neu, delta)),
                                bohren: None,
                                quelle: self.dienst.clone(),
                            })
                        }
                    }
                });
                match v {
                    Ok(a) => {
                        self.dialog.push(format!(
                            "KI-Agent · {} {}",
                            a.text,
                            a.gruppe.as_ref().map(|x| x.2.as_str()).unwrap_or("")
                        ));
                        self.vorschlag = Some(a)
                    }
                    Err(e) => self.dialog.push(format!("KI-Agent · {e}")),
                }
                self.auftrag = None;
            } else if ui.button("Antwort verwerfen").clicked() {
                self.auftrag = None;
                self.meldung = "Antwort verworfen.".into()
            }
        }
        if !self.dialog.is_empty() && ui.button("Gespräch löschen").clicked() {
            self.dialog.clear();
            self.auftrag = None;
            self.vorschlag = None;
        }
        if let Some(v) = &mut self.vorschlag {
            ui.label(bold(format!("Vorschau · {}", v.quelle), 14.));
            ui.add(
                TextEdit::multiline(&mut v.text)
                    .desired_rows(5)
                    .desired_width(f32::INFINITY),
            );
            let mut ok = !v.text.trim().is_empty() && v.stand == stand(w, p);
            if let Some((i, g, delta)) = &v.gruppe {
                ui.label(delta.as_str());
                if let Some(old) = m.gruppen.get(*i) {
                    let alt = old.funde();
                    for (vor, nach) in alt.iter().zip(g.funde()) {
                        ui.label(txt(format!(
                            "{} / {} · {} → {}",
                            nach.stift, nach.teil, vor.status, nach.status
                        )));
                    }
                }
                ui.label(txt(
                    "Korrekturen als Antwort eingeben. Die Vorschau ist noch nicht übernommen.",
                ));
            }
            if let Some((i, j, b)) = &mut v.bohren {
                crate::werk_ui::bohrung(ui, b);
                if let Some(g) = m.gruppen.get(*i) {
                    if *j < g.teile.len() {
                        let mut probe = g.clone();
                        probe.teile[*j].bohrungen.push(b.clone());
                        for f in probe.funde().iter().filter(|x| x.teil == g.teile[*j].id) {
                            ui.label(txt(format!(
                                "Vorschau · {} / {} · {}",
                                f.teil, f.stift, f.status
                            )));
                        }
                    }
                }
                ok &= b.achse.ok()
                    && !b.id.trim().is_empty()
                    && m.gruppen
                        .get(*i)
                        .and_then(|g| g.teile.get(*j))
                        .is_some_and(|t| t.bohrbar(b) && !t.bohrungen.iter().any(|a| a.id == b.id));
            }
            if !ok {
                ui.colored_label(WARNUNG, "Stand geändert oder Eingaben prüfen.");
            }
            if ui
                .add_enabled(ok, Button::new("In den Entwurf übernehmen"))
                .clicked()
            {
                match p.aktuell() {
                    Ok(()) => {
                        if let Some((i, g, _)) = &v.gruppe {
                            w.projekt.gruppen[*i] = g.clone();
                            w.projekt.pruefer.clear();
                            w.projekt.nachweis.clear();
                        }
                        if let Some((i, j, b)) = &v.bohren {
                            w.projekt.gruppen[*i].teile[*j].bohrungen.push(b.clone());
                            w.projekt.gruppen[*i].teile[*j].bohrbild_vollstaendig = false;
                            w.projekt.pruefer.clear();
                            w.projekt.nachweis.clear();
                        }
                        w.text = v.text.clone();
                        w.rueckgabe = None;
                        self.dialog
                            .push("KI-Agent · Änderung lokal übernommen.".into());
                        self.vorschlag = None;
                        self.meldung = "Lokal übernommen. Keine Freigabe.".into()
                    }
                    Err(e) => self.meldung = e,
                }
            } else if ui.button("Vorschlag verwerfen").clicked() {
                self.vorschlag = None;
            }
        }
        if !self.meldung.is_empty() {
            ui.label(txt(&self.meldung));
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grat_auf_anforderung() {
        if std::env::var("TIMBER_GRAT_PRUEFEN").as_deref() != Ok("1") {
            return;
        }
        let mut w = Werk::default();
        let mut g = Gruppe {
            id: "Nord".into(),
            ..Default::default()
        };
        g.teile.push(Teil {
            id: "Riegel".into(),
            mass: [200., 60., 80.],
            lage_bestaetigt: true,
            bohrungen: vec![Bohrung {
                id: "B".into(),
                achse: Achse {
                    start: [30., 0., 40.],
                    richtung: [0., 1., 0.],
                    durchmesser: 10.,
                    laenge: 60.,
                },
                ..Default::default()
            }],
            ..Default::default()
        });
        w.projekt.gruppen.push(g);
        let frage="Das Loch sitzt zu nah am Anfang. Kannst du es bitte einen halben Zentimeter weiter in positiver lokaler X-Richtung setzen?";
        let mut info = vec![crate::dialog::kontext(&w, 0, None, 0)];
        let mut v = anfrage(
            &Context::default(),
            agenten::Client::lokal("grat".into(), 18473).unwrap(),
            frage.into(),
            info.clone(),
        )
        .unwrap();
        if v["name"] == "fragen" {
            let antwort = v["begruendung"].as_str().unwrap();
            assert!(!antwort.trim().is_empty());
            println!("Rückfrage von Grat · {antwort}");
            info.push(format!("Du · {frage}"));
            info.push(format!("KI-Agent · {antwort}"));
            v=anfrage(&Context::default(),agenten::Client::lokal("grat".into(),18473).unwrap(),"Ja, bitte zeig mir die Verschiebung des einzigen Lochs am Riegel wie beschrieben als Vorschau.".into(),info).unwrap();
        }
        assert_eq!(v["name"], "verschieben", "{v}");
        let (g, _) = crate::dialog::aendern(&w.projekt.gruppen[0], &v)
            .unwrap_or_else(|e| panic!("{e} · {v}"));
        assert_eq!(g.teile[0].bohrungen[0].achse.start, [35., 0., 40.]);
    }
    #[test]
    fn lokale_werkzeugantwort() {
        use std::{
            io::{BufRead, BufReader, Read, Write},
            net::TcpListener,
        };
        let srv = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = srv.local_addr().unwrap().port();
        let job = std::thread::spawn(move || {
            let (mut client, _) = srv.accept().unwrap();
            let mut stream = BufReader::new(&client);
            let mut len = 0;
            loop {
                let mut line = String::new();
                if stream.read_line(&mut line).unwrap() == 0 || line.trim().is_empty() {
                    break;
                }
                if let Some(v) = line.to_lowercase().strip_prefix("content-length:") {
                    len = v.trim().parse().unwrap();
                }
            }
            let mut buf = vec![0; len];
            stream.read_exact(&mut buf).unwrap();
            let body: Value = serde_json::from_slice(&buf).unwrap();
            assert_eq!(body["tools"][0]["function"]["name"], "werkplanung");
            let r=json!({"choices":[{"message":{"tool_calls":[{"function":{"name":"werkplanung","arguments":json!({"name":"rueckfrage","index":0,"begruendung":"Test"}).to_string()}}]}}]}).to_string();
            write!(
                client,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                r.len(),
                r
            )
            .unwrap();
        });
        let v = anfrage(
            &Context::default(),
            agenten::Client::lokal("test".into(), port).unwrap(),
            "Prüfung".into(),
            vec!["offen".into()],
        )
        .unwrap();
        job.join().unwrap();
        let p = Plan::neu();
        let w = Werk::default();
        assert!(werkzeug(&w, &p, &v, "Test").is_ok());
        assert!(werkzeug(
            &w,
            &p,
            &json!({"name":"freigabe","begruendung":"Test"}),
            "Test"
        )
        .is_err());
    }
}
