//! Aus einer vollständig belegten Raumkategorie werden physische Teilfälle.
//! Für wechselnde Belegung bleibt die gesamte Gruppe dieselbe Einwirkung.
use super::*;
use crate::{
    design::{TEAL, WARNUNG},
    norm::Muster,
};
use eframe::egui::{self, Ui};
use serde_json::{json, Value};

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Stand {
    ursprung: String,
    beleg: String,
    gruppe: String,
    muster: Muster,
    /// Stabile Raumreferenz → neuer Basisfall.
    felder: BTreeMap<String, String>,
    parameter: BTreeMap<String, String>,
}
fn raumbezug(r: &Raum) -> String {
    hash(&(
        &r.geschoss,
        &r.nummer,
        r.plan.as_ref().map(|q| q.key.as_str()),
    ))
}
fn parameter(a: &crate::norm::Aktion) -> String {
    let mut q = a.clone();
    q.ausschluss.clear();
    hash(&q)
}
fn belegung(b: &Buch, k: &Nutzung) -> R<BTreeMap<String, String>> {
    let mut map = BTreeMap::new();
    for r in b
        .raeume
        .iter()
        .filter(|r| !r.ausgenommen && r.klasse == k.name)
    {
        let key = raumbezug(r);
        let fall = if r.stellung.is_empty() {
            k.fall.clone()
        } else {
            r.stellung.clone()
        };
        if map.insert(key, fall).is_some() {
            return Err(format!(
                "{} · Raumnummer innerhalb der Ebene nicht eindeutig.",
                r.titel()
            ));
        }
    }
    Ok(map)
}
impl Stand {
    fn aktuell(&self, b: &Buch, k: &Nutzung, n: &crate::norm::Ansatz) -> bool {
        self.ursprung == k.fall
            && belegung(b, k).is_ok_and(|v| v == self.felder)
            && self
                .parameter
                .iter()
                .all(|(id, h)| n.aktionen.get(id).is_some_and(|a| parameter(a) == *h))
    }
}
pub(super) fn bericht(s: &System) -> Vec<Value> {
    let Some(b) = &s.raumlasten else {
        return vec![];
    };
    b.belegungen.iter().map(|(name,v)|{
        let aktiv=b.klassen.iter().find(|k|k.name==*name).is_some_and(|k|s.norm.as_ref().is_some_and(|n|v.aktuell(b,k,n)));
        json!({"category":name,"input":v,"current":aktiv,"rooms":b.raeume.iter().filter_map(|r|{
            v.felder.get(&raumbezug(r)).map(|k|json!({"room":r.titel(),"case":k,"storey":r.geschoss}))
        }).collect::<Vec<_>>()})
    }).collect()
}
#[derive(Default)]
pub(super) struct Wahl {
    klasse: String,
    pub(super) quelle: String,
    regel: Muster,
    felder: BTreeMap<String, String>,
}
pub(super) struct Paket {
    pub(super) ergebnis: System,
    meldungen: Vec<String>,
    kraefte: BTreeMap<String, f64>,
}
impl Wahl {
    pub(super) fn neu(s: &System, klasse: String) -> Self {
        let h = s
            .raumlasten
            .as_ref()
            .and_then(|b| b.belegungen.get(&klasse));
        Self {
            quelle: h.map(|h| h.beleg.clone()).unwrap_or_default(),
            regel: h.map_or(Muster::Unabhaengig, |h| h.muster),
            felder: s
                .raumlasten
                .as_ref()
                .and_then(|b| {
                    b.klassen
                        .iter()
                        .find(|k| k.name == klasse)
                        .and_then(|k| belegung(b, k).ok())
                })
                .unwrap_or_default(),
            klasse,
        }
    }
    pub(super) fn teilen(&mut self, b: &Buch, art: usize) {
        let Some(k) = b.klassen.iter().find(|k| k.name == self.klasse) else {
            return;
        };
        self.felder.clear();
        let mut gruppen = BTreeMap::new();
        for r in b
            .raeume
            .iter()
            .filter(|r| r.klasse == self.klasse && !r.ausgenommen)
        {
            let id = raumbezug(r);
            let name = match art {
                0 => String::new(),
                1 => r.geschoss.clone(),
                _ => id.clone(),
            };
            let nr = gruppen.len();
            let index = *gruppen.entry(name).or_insert(nr);
            self.felder.insert(
                id,
                if index == 0 {
                    k.fall.clone()
                } else {
                    format!("{}.{:02}", k.fall, index + 1)
                },
            );
        }
    }
    pub(super) fn vorbereiten(&self, s: &System, p: &Plan) -> R<Paket> {
        p.aktuell()?;
        let b = s.raumlasten.as_ref().ok_or("Lastbuch fehlt.")?;
        let x = b.pruefen(s, p)?;
        let n = s
            .norm
            .as_ref()
            .ok_or("EN 1990 und qk-Faktoren zuerst anlegen.")?;
        let k = b
            .klassen
            .iter()
            .find(|k| k.name == self.klasse)
            .ok_or("Nutzung fehlt.")?;
        let qk = k.pruefen(&b.land)?;
        if !beleg(&self.quelle) {
            return Err("Laststellungen und gemeinsame Leitwirkung begründen.".into());
        }
        let alt = belegung(b, k)?;
        let faelle = alt.values().cloned().collect::<BTreeSet<_>>();
        let neu = self.felder.values().cloned().collect::<BTreeSet<_>>();
        if alt.keys().ne(self.felder.keys())
            || !neu.contains(&k.fall)
            || !faelle.contains(&k.fall)
            || neu.iter().any(|id| !name(id))
        {
            return Err(format!("Jedem Raum genau einen Fall zuweisen. Die Bezeichnung {} für mindestens ein Feld beibehalten.",k.fall));
        }
        let gruppe = format!("Flächenbelegung · {}", k.name);
        let z = n
            .aktionen
            .get(&k.fall)
            .ok_or("Ausgangsfall nicht klassifiziert.")?;
        if let Some(v) = b.belegungen.get(&k.name) {
            if !v.aktuell(b, k, n) {
                return Err("Nach Einzeländerungen ist die automatische Aufteilung veraltet. Die ausgewiesenen Fälle einzeln prüfen oder die ursprüngliche Zuordnung wiederherstellen.".into());
            }
        } else if faelle.len() != 1 || !z.gruppe.is_empty() || z.muster != Muster::Zusammen {
            return Err("Es bestehen manuelle Flächenstellungen oder Gruppen. Im Raum und unter Kombinationen einzeln bearbeiten.".into());
        }
        if n.aktionen
            .iter()
            .any(|(id, a)| !faelle.contains(id) && a.gruppe == gruppe)
        {
            return Err("Gleichnamige fremde Gruppe vorhanden.".into());
        }
        for id in &faelle {
            if s.lasten.iter().any(|l| {
                &l.fall == id
                    && l.raum.as_ref().is_none_or(|a| {
                        !a.nutzanteil
                            || a.einzelpruefung
                            || a.index
                                .and_then(|i| b.raeume.get(i))
                                .is_none_or(|r| r.klasse != k.name)
                    })
            }) || s.kombinationen.iter().any(|a| a.faktoren.contains_key(id))
                || s.stuetzwand
                    .iter()
                    .flat_map(|u| u.faelle())
                    .any(|q| q == *id)
            {
                return Err(format!("{id} · Gemeinsame Fremdlast oder freie Kombination. Vor einer Aufteilung den eigenen qk-Fall abgrenzen."));
            }
            for (f, a) in &n.aktionen {
                if f != id
                    && (a.ausschluss.contains(id) || n.aktionen[id].ausschluss.contains(f))
                    && !x.alternativ.contains(&if f < id {
                        (f.clone(), id.clone())
                    } else {
                        (id.clone(), f.clone())
                    })
                {
                    return Err(format!(
                        "{id} und {f} · manuellen Ausschluss vor der Aufteilung einzeln prüfen."
                    ));
                }
            }
        }
        for id in &neu {
            if !faelle.contains(id)
                && (n.aktionen.contains_key(id)
                    || s.faelle().contains(id)
                    || s.kombinationen.iter().any(|a| a.name == *id))
            {
                return Err(format!("{id} · Bezeichnung bereits vergeben."));
            }
        }
        let mut v = s.clone();
        let r = v.raumlasten.as_mut().unwrap();
        for u in r
            .raeume
            .iter_mut()
            .filter(|u| !u.ausgenommen && u.klasse == self.klasse)
        {
            let f = &self.felder[&raumbezug(u)];
            u.stellung = if f == &k.fall {
                String::new()
            } else {
                f.clone()
            };
        }
        let ziel = v.norm.as_mut().unwrap();
        for id in &faelle {
            ziel.aktionen.remove(id);
        }
        for a in ziel.aktionen.values_mut() {
            a.ausschluss.retain(|f| !faelle.contains(f));
        }
        let mut eintrag = Stand {
            ursprung: k.fall.clone(),
            beleg: self.quelle.clone(),
            gruppe: gruppe.clone(),
            muster: self.regel,
            felder: self.felder.clone(),
            parameter: BTreeMap::new(),
        };
        for id in &neu {
            let mut a = crate::einwirkung::flaechenstellung(
                n,
                &k.fall,
                id,
                qk,
                &k.kategorie,
                &self.quelle,
            )?;
            a.ausschluss.clear();
            a.muster = self.regel;
            a.gruppe = gruppe.clone();
            eintrag.parameter.insert(id.clone(), parameter(&a));
            ziel.aktionen.insert(id.clone(), a);
        }
        r.belegungen.insert(k.name.clone(), eintrag);
        let vorschau = v.raumlasten.as_ref().unwrap().vorschau(&v, p)?;
        let nachher = ableitung::anwenden(&mut v, p, &vorschau.stand)?;
        let mut ohne_beben = v.clone();
        ohne_beben.ersatzbeben = None;
        let f = ohne_beben.norm.as_ref().unwrap().bilden(&ohne_beben)?;
        nachher.fallbildung(&f)?;
        let vorher = faelle
            .iter()
            .map(|id| x.faelle.get(id).map_or(0., |q| q.summe_kn))
            .sum::<f64>();
        let kraefte = neu
            .iter()
            .map(|id| {
                (
                    id.clone(),
                    nachher.faelle.get(id).map_or(0., |q| q.summe_kn),
                )
            })
            .collect::<BTreeMap<_, _>>();
        if (vorher - kraefte.values().sum::<f64>()).abs() > 1e-8 * (1. + vorher.abs())
            || kraefte.values().any(|q| *q <= 0.)
        {
            return Err("Flächenkräfte vor und nach der Aufteilung widersprechen sich.".into());
        }
        let mut meldungen=vec![format!("{vorher:.4} kN bei gemeinsamer Belegung · {} Teilfälle · {} Kombinationen vor Erdbeben.",neu.len(),f.len())];
        let muster = f
            .iter()
            .filter(|c| c.kind == "ULS_STR")
            .map(|c| {
                neu.iter()
                    .filter(|q| c.factors.get(*q).is_some_and(|r| *r != 0.))
                    .cloned()
                    .collect::<Vec<_>>()
            })
            .collect::<BTreeSet<_>>();
        meldungen.push(format!(
            "{} unterschiedliche Belegungen in STR einschließlich Entfall, soweit zulässig.",
            muster.len()
        ));
        for g in muster {
            meldungen.push(if g.is_empty() {
                "Ohne diese Nutzung".into()
            } else {
                g.join(" + ")
            });
        }
        Ok(Paket {
            ergebnis: v,
            meldungen,
            kraefte,
        })
    }
}

#[derive(Default)]
pub(super) struct Sicht {
    wahl: Wahl,
    stand: String,
    paket: Option<Paket>,
    meldung: String,
    fehler: String,
    zurueck: Option<(String, Box<System>)>,
}
impl Sicht {
    pub(super) fn ansicht(&self, s: &System, p: &Plan) -> Option<System> {
        self.paket
            .as_ref()
            .filter(|_| self.stand == s.stand(p))
            .map(|q| q.ergebnis.clone())
    }
    pub(super) fn zeigen(
        &mut self,
        ui: &mut Ui,
        s: &mut System,
        p: &Plan,
        id: &mut Option<String>,
    ) -> Option<String> {
        ui.strong("Räumliche Belegung der Nutzflächen");
        ui.small("Hier ordnest du jeder Raumfläche einen Basisfall zu. Für eine Einzellast Qk mit Aufstandsfläche die örtlichen Stellungen im Bereich Räume verwenden.");
        let key = s.stand(p);
        if key != self.stand {
            self.stand = key.clone();
            self.paket = None;
            self.wahl = Default::default();
            self.fehler.clear();
        }
        if self.zurueck.as_ref().is_some_and(|(k, _)| *k == key)
            && ui.button("Letzte Belegung zurücknehmen").clicked()
        {
            *s = *self.zurueck.take().unwrap().1;
            s.bestaetigt.clear();
            self.meldung = "Zurückgenommen. Fallzuordnung neu prüfen.".into();
            return None;
        }
        let Some(b) = &s.raumlasten else {
            ui.label("Lastbuch anlegen und Räume erfassen.");
            return None;
        };
        if s.norm.is_none() {
            ui.label("Zunächst die Kombinationen für die ursprüngliche Nutzung einrichten.");
            return None;
        }
        let mut quelle = self.wahl.klasse.clone();
        let k = b
            .klassen
            .iter()
            .filter(|k| {
                b.raeume
                    .iter()
                    .any(|r| !r.ausgenommen && r.klasse == k.name)
            })
            .collect::<Vec<_>>();
        let Some(erste) = k.first() else {
            ui.label("Zuerst Raumkategorien zuweisen und die Lastbilanz übernehmen.");
            return None;
        };
        if !k.iter().any(|k| k.name == quelle) {
            quelle = erste.name.clone();
        }
        egui::ComboBox::from_id_salt("Aufteilung")
            .selected_text(&quelle)
            .width(ui.available_width().min(280.))
            .show_ui(ui, |ui| {
                for n in &k {
                    ui.selectable_value(
                        &mut quelle,
                        n.name.clone(),
                        format!("{} · {}", n.name, n.fall),
                    );
                }
            });
        if self.wahl.klasse != quelle {
            self.wahl = Wahl::neu(s, quelle.clone());
            self.paket = None;
        }
        let Some(k) = k.into_iter().find(|k| k.name == quelle) else {
            return None;
        };
        let basis = |w: &Wahl| hash(&(&w.klasse, &w.quelle, &w.felder, w.regel));
        let a = basis(&self.wahl);
        ui.small(format!("Eine Fläche behält {} als Basisfall. Gleichnamige Felder wirken gemeinsam. Bezeichnungen kannst du unten direkt ändern.",k.fall));
        ui.horizontal_wrapped(|ui| {
            for (j, name) in ["Ein Fall", "Je Geschoss", "Je Raum"].iter().enumerate() {
                if ui.button(*name).clicked() {
                    self.wahl.teilen(b, j);
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (m, t) in [
                (Muster::Unabhaengig, "Alle Teilmengen"),
                (Muster::Zusammen, "Immer zusammen"),
                (Muster::Alternativ, "Nur eine Stellung"),
            ] {
                ui.selectable_value(&mut self.wahl.regel, m, t);
            }
        });
        ui.small(match self.wahl.regel{
            Muster::Unabhaengig=>"Die Felder derselben Nutzung können einzeln oder zusammen belastet sein. Die Kombination führt oder begleitet mit der gesamten aktiven Gruppe.",
            Muster::Alternativ=>"Höchstens eine der benannten Belegungen wirkt. Nur bei tatsächlich gegenseitigem Ausschluss verwenden.",
            Muster::Zusammen=>"Getrennte Basisfälle mit demselben Faktor in allen erzeugten Kombinationen.",
        });
        egui::ScrollArea::vertical()
            .id_salt("Stellungen")
            .max_height(310.)
            .show(ui, |ui| {
                for r in b
                    .raeume
                    .iter()
                    .filter(|r| !r.ausgenommen && r.klasse == quelle)
                {
                    let nr = raumbezug(r);
                    ui.push_id(&nr, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(
                                    self.wahl.felder.entry(nr.clone()).or_default(),
                                )
                                .desired_width(135.)
                                .char_limit(128),
                            );
                            if ui.link(r.titel()).clicked() {
                                *id = r.traeger.first().cloned();
                            }
                        });
                    });
                }
            });
        ui.label("Grundlage der möglichen Teilbelegung");
        ui.add(egui::TextEdit::multiline(&mut self.wahl.quelle).desired_rows(2));
        if a != basis(&self.wahl) {
            self.paket = None;
            self.fehler.clear();
            self.meldung.clear();
        }
        let mut anzeige = None;
        if ui
            .button("Belegungen und Kombinationen berechnen")
            .clicked()
        {
            self.fehler.clear();
            self.paket = None;
            match self.wahl.vorbereiten(s, p) {
                Ok(q) => {
                    anzeige = q.kraefte.keys().next().cloned();
                    self.paket = Some(q);
                }
                Err(e) => self.fehler = e,
            }
        }
        let mut ok = false;
        if let Some(q) = &self.paket {
            ui.strong("Vorschau der qk-Fälle");
            for (fall, f) in &q.kraefte {
                if ui.link(format!("{fall} · {f:.4} kN ↓ · in 3D")).clicked() {
                    anzeige = Some(fall.clone());
                }
            }
            ui.collapsing("Gebildete Stellungen", |ui| {
                for t in &q.meldungen {
                    ui.label(t);
                }
            });
            ui.small("Örtliche Einzellastprüfungen, seismische Massen und gegenseitige Ausschlüsse nach der Übernahme im neuen Kontext prüfen.");
            ok = ui
                .button("Geprüfte Aufteilung ins Lastbuch übernehmen")
                .clicked();
            if ui.button("Vorschau schließen").clicked()
                || ui.input(|i| i.key_pressed(egui::Key::Escape))
            {
                self.paket = None;
            }
        }
        if ok {
            if let Some(q) = self.paket.take() {
                match p.aktuell() {
                    Err(e) => self.fehler = e,
                    Ok(()) => {
                        let alt = std::mem::replace(s, q.ergebnis);
                        self.zurueck = Some((s.stand(p), Box::new(alt)));
                        self.meldung="Aufteilung übernommen. Geänderte Einwirkungen und Massen kontrollieren.".into();
                    }
                }
            }
        }
        if !self.fehler.is_empty() {
            ui.colored_label(WARNUNG, &self.fehler);
        }
        if !self.meldung.is_empty() {
            ui.colored_label(TEAL, &self.meldung);
        }
        anzeige
    }
}
