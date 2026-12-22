//! Längsstahl. Länge, Verankerungsstrecke und Anrechnungsbereich sind getrennt.
use crate::{
    fach::{Feld, Quelle, Vorgabe},
    norm::Bericht,
};
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Detail {
    pub ueberstand: [String; 2],
    pub quelle: String,
    pub person: String,
    pub stahl: String,
    pub schluss: String,
    pub verbund: crate::verbund::Verbund,
    pub staebe: BTreeMap<String, Stab>,
    pub stoesse: Vec<Stoss>,
    pub felder: Vec<Bedarf>,
    pub bestaetigung: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Stab {
    pub von: String,
    pub bis: String,
    // Gerade Anker, links und rechts jeweils tatsächlich zugewiesene Länge und Soll.
    pub lokal: Option<[String; 2]>,
    pub winkel: [Option<crate::verbund::Winkel>; 2],
    pub links: [String; 2],
    pub rechts: [String; 2],
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Stoss {
    pub links: String,
    pub rechts: String,
    pub soll: String,
    pub uebergang: String,
    pub licht_max: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Bedarf {
    pub bezug: String,
    pub von: String,
    pub bis: String,
    pub soll: String,
    pub ids: BTreeSet<String>,
}
#[derive(Default, Serialize, Debug)]
pub struct Bilanz {
    pub stab: Vec<Position>,
    pub stoesse: Vec<Verbindung>,
    pub abschnitte: Vec<Vergleich>,
    pub fehler: BTreeSet<String>,
}
#[derive(Serialize, Debug)]
pub struct Position {
    pub id: String,
    pub x: i32,
    pub y: i32,
    pub d: i32,
    pub von: i32,
    pub bis: i32,
    pub ab: i32,
    pub ende: i32,
    pub links: String,
    pub rechts: String,
    pub winkel: Vec<crate::verbund::Ende>,
    pub grund: f64,
    pub zuschnitt_mm: f64,
    pub gerade_mm: f64,
    pub bogen_mm: f64,
    pub nachweis: String,
    pub flaeche: f64,
}
#[derive(Serialize, Debug)]
pub struct Verbindung {
    pub links: String,
    pub rechts: String,
    pub von: i32,
    pub bis: i32,
    pub uebergang: i32,
    pub soll: i32,
    pub nachweis: String,
    pub anteil_prozent: Option<f64>,
    pub erforderlich_mm: Option<f64>,
    pub licht: f64,
    pub max: i32,
}
#[derive(Serialize, Debug)]
pub struct Vergleich {
    pub bezug: String,
    pub von: i32,
    pub bis: i32,
    pub soll: f64,
    pub ist: f64,
    pub ids: Vec<String>,
}
fn mm(s: &str) -> Option<i32> {
    s.trim()
        .parse::<i32>()
        .ok()
        .filter(|n| (0..=100000).contains(n))
}
impl Stab {
    fn lage(&self) -> Option<(i32, i32)> {
        let station = |s: &str| {
            s.trim()
                .parse::<i32>()
                .ok()
                .filter(|n| (-10000..=110000).contains(n))
        };
        let (a, b) = (station(&self.von)?, station(&self.bis)?);
        (a < b).then_some((a, b))
    }
}
impl Feld {
    pub fn ueberstand(&self) -> [i32; 2] {
        self.laengs
            .as_ref()
            .and_then(Detail::rand)
            .unwrap_or_default()
    }
    pub fn grenzen(&self, id: &str) -> (i32, i32) {
        match &self.laengs {
            None => (0, self.quelle.laenge()),
            Some(l) => l.staebe.get(id).and_then(Stab::lage).unwrap_or_default(),
        }
    }
    pub fn vorhanden(&self, id: &str, x: i32) -> bool {
        let (a, b) = self.grenzen(id);
        a < b && a <= x && x <= b
    }
    pub fn parallel(&self, id: &str, k: &str) -> bool {
        let (a, b) = self.grenzen(id);
        let (c, d) = self.grenzen(k);
        a < d
            && c < b
            && !self.laengs.as_ref().is_some_and(|l| {
                l.stoesse
                    .iter()
                    .any(|s| (s.links == id && s.rechts == k) || (s.links == k && s.rechts == id))
            })
    }
    pub fn schlussfehler(&self, v: &Vorgabe, z: &crate::fach::Layout) -> Option<String> {
        for i in z.stellen.values().map(|(i, _)| *i).collect::<BTreeSet<_>>() {
            let (name, _, a) = self.bereich(v, i);
            if a.haken.is_none() || a.radius.is_none() {
                return Some(format!("{name} · Hakenführung oder Eckradius fehlt. Unbekannter Bügelschluss sperrt die Ausgabe."));
            }
            let h = a.haken.as_ref().unwrap();
            for typ in a
                .hook
                .iter()
                .filter(|s| !s.trim().is_empty())
                .chain(self.laengs.iter().map(|l| &l.schluss))
            {
                if !typ.trim().eq_ignore_ascii_case("Doppelhaken")
                    && !typ.trim().eq_ignore_ascii_case(h.typ())
                {
                    return Some(format!("{name} · Schließform „{typ}“ unbekannt oder unpassend zu {}° / {}°. Geometrie ergibt {}.",h.links[0],h.rechts[0],h.typ()));
                }
            }
        }
        None
    }
    pub fn laengspruefung(&self, b: &mut Bericht) {
        if let Some(detail) = &self.laengs {
            let a = detail.bilanz(&self.quelle);
            b.fehler.extend(a.fehler);
            b.notiz(format!(
                "Verbund {} · {}",
                detail.verbund.land, detail.verbund.beleg
            ));
            for t in a
                .stab
                .iter()
                .map(|s| &s.nachweis)
                .chain(a.stoesse.iter().map(|s| &s.nachweis))
            {
                if !t.is_empty() {
                    b.notiz(t.clone())
                }
            }
            let mut intervalle = a
                .abschnitte
                .iter()
                .map(|c| (c.von, c.bis))
                .collect::<Vec<_>>();
            intervalle.sort_unstable();
            let mut bis = 0;
            for (x, y) in intervalle
                .into_iter()
                .chain([(self.quelle.laenge(), self.quelle.laenge())])
            {
                if x > bis {
                    b.fehlt(&format!("Keine As-Vorgabe zwischen {bis} und {x} mm"))
                }
                bis = bis.max(y);
            }
            for c in a.abschnitte {
                b.notiz(format!(
                    "{} · {}–{} mm · As erforderlich {:.3}, vorhanden {:.3} cm² · {}",
                    c.bezug,
                    c.von,
                    c.bis,
                    c.soll,
                    c.ist,
                    c.ids.join(", ")
                ))
            }
            for s in a.stoesse {
                b.notiz(format!(
                    "Stoß {} → {} · {}–{} mm · Übergreifung {} / gefordert {} mm · licht {:.2} mm",
                    s.links,
                    s.rechts,
                    s.von,
                    s.bis,
                    s.bis - s.von,
                    s.soll,
                    s.licht
                ))
            }
            for s in a.stab {
                b.notiz(format!(
                    "{} · {}–{} mm · anrechenbar {}–{} · links {} · rechts {}",
                    s.id, s.von, s.bis, s.ab, s.ende, s.links, s.rechts
                ))
            }
        } else {
            b.fehlt("Längsstäbe nur als Querschnittsbezug · Enden, Zuschnitt und Längsverankerung separat prüfen")
        }
    }
}
impl Detail {
    pub fn neu(q: &Quelle) -> Self {
        Self {
            staebe: q
                .structure
                .longitudinal_mm
                .iter()
                .map(|(id, ..)| (id.clone(), Stab::default()))
                .collect(),
            ..Default::default()
        }
    }
    pub fn rand(&self) -> Option<[i32; 2]> {
        if self.ueberstand.iter().all(|x| x.trim().is_empty()) {
            return Some([0, 0]);
        }
        Some([
            mm(&self.ueberstand[0]).filter(|x| *x <= 10000)?,
            mm(&self.ueberstand[1]).filter(|x| *x <= 10000)?,
        ])
    }
    pub(crate) fn hash(&self, q: &Quelle) -> String {
        let bytes = serde_json::to_vec(&(
            q,
            &self.quelle,
            &self.person,
            &self.stahl,
            &self.schluss,
            &self.verbund,
            &self.staebe,
            &self.stoesse,
            &self.felder,
        ))
        .unwrap();
        let mut hash = Sha256::new();
        hash.update(bytes);
        if self.ueberstand.iter().any(|x| !x.is_empty()) {
            hash.update(serde_json::to_vec(&self.ueberstand).unwrap())
        }
        format!("{:x}", hash.finalize())
    }
    pub fn bilanz(&self, q: &Quelle) -> Bilanz {
        let mut out = Bilanz::default();
        let fehler = &mut out.fehler;
        let Some([ua, ub]) = self.rand() else {
            fehler.insert("Beide Betonüberstände in mm von 0 bis 10000 angeben.".into());
            return out;
        };
        if ua + ub > 0 && !q.plan.sections_mm.is_empty() {
            fehler.insert("Betonüberstand nur für konstanten Querschnitt".into());
            return out;
        }
        if self.quelle.trim().is_empty()
            || self.person.trim().is_empty()
            || self.stahl.trim().is_empty()
        {
            fehler.insert(
                "Längsbewehrung · Quelle mit Stand, verantwortliche Person und Stahl fehlen."
                    .into(),
            );
        }
        if !matches!(
            self.schluss.as_str(),
            "Doppelhaken" | "Winkelpaar" | "Hakenpaar" | "Schlaufenpaar" | "Mischschluss"
        ) {
            fehler.insert("Längsbewehrung · Schließform offen oder nicht unterstützt. Nur geometrisch definierte Doppelhaken.".into());
        }
        if self.bestaetigung != self.hash(q) {
            fehler
                .insert("Zuordnung der Bemessungsvorgaben zum aktuellen Träger bestätigen.".into());
        }
        if self.stoesse.len() > 64 || self.felder.len() > 128 || self.staebe.len() > 64 {
            fehler.insert("Maximal 64 Stäbe, 64 Stöße und 128 Nachweisabschnitte.".into());
            return out;
        }
        let ids = q
            .structure
            .longitudinal_mm
            .iter()
            .map(|s| s.0.clone())
            .collect::<BTreeSet<_>>();
        if self.staebe.keys().cloned().collect::<BTreeSet<_>>() != ids {
            fehler.insert("Stabliste und Vorgabestand abgleichen.".into());
        }
        let len = q.laenge();
        let [l, r, o, u, anf, end] = q.plan.cover_mm;
        let mut anfang = BTreeMap::new();
        let mut ende = BTreeMap::new();
        for s in &self.stoesse {
            let label = format!("Stoß {} → {}", s.links, s.rechts);
            let find = |id: &str| q.structure.longitudinal_mm.iter().find(|t| t.0 == id);
            let (
                Some((_, x, y, d)),
                Some((_, a, b, e)),
                Some((v1, b1)),
                Some((v2, b2)),
                Some(m),
                Some(soll),
                Some(max),
            ) = (
                find(&s.links),
                find(&s.rechts),
                self.staebe.get(&s.links).and_then(Stab::lage),
                self.staebe.get(&s.rechts).and_then(Stab::lage),
                mm(&s.uebergang),
                mm(&s.soll),
                mm(&s.licht_max),
            )
            else {
                fehler.insert(format!(
                    "{label} · Stäbe, Übergang, Mindestlänge und lichter Höchstabstand angeben."
                ));
                continue;
            };
            if !(v1 < v2 && v2 < m && m < b1 && b1 < b2) || soll == 0 {
                fehler.insert(format!("{label} · Übergabe muss innerhalb einer gerichteten Übergreifung liegen. Positive Soll-Länge angeben."));
                continue;
            }
            if ende.insert(s.links.clone(), m).is_some()
                || anfang.insert(s.rechts.clone(), m).is_some()
            {
                fehler.insert(format!("{label} · Stabende mehrfach belegt."));
            }
            let licht = ((x - a) as f64).hypot((y - b) as f64) - (d + e) as f64 / 2.;
            if licht < 0. || licht > max as f64 {
                fehler.insert(format!(
                    "{label} · lichter Abstand {licht:.2} außerhalb 0–{max} mm."
                ));
            }
            if b1 - v2 < soll {
                fehler.insert(format!("{label} · Übergreifung {} < {soll} mm.", b1 - v2));
            }
            out.stoesse.push(Verbindung {
                anteil_prozent: None,
                erforderlich_mm: None,
                nachweis: String::new(),
                links: s.links.clone(),
                rechts: s.rechts.clone(),
                von: v2,
                bis: b1,
                uebergang: m,
                soll,
                licht,
                max,
            })
        }
        for s in &out.stoesse {
            if out
                .stoesse
                .iter()
                .any(|t| s.rechts == t.links && s.bis > t.von)
            {
                fehler.insert(format!(
                    "{} · Übergreifungsbereiche am selben Stab überlappen.",
                    s.rechts
                ));
            }
        }
        for (id, x, y, d) in &q.structure.longitudinal_mm {
            let Some(stab) = self.staebe.get(id) else {
                continue;
            };
            let Some((von, bis)) = stab.lage() else {
                fehler.insert(format!(
                    "{id} · Anfang und Ende als aufsteigende Stationen in mm angeben."
                ));
                continue;
            };
            if von < anf - ua || bis > len + ub - end {
                fehler.insert(format!("{id} · Stirndeckung oder Trägergrenze verletzt."));
            }
            for station in [von, bis].into_iter().chain(
                q.plan
                    .sections_mm
                    .iter()
                    .map(|s| s[0])
                    .filter(|x| *x > von && *x < bis),
            ) {
                let [w, h] = q.schnitt(station);
                if [x - l, w - r - x, y - o, h - u - y]
                    .iter()
                    .any(|a| 2 * a < *d)
                {
                    fehler.insert(format!("{id} · Seitendeckung bei {station} mm verletzt."));
                }
            }
            for (k, a, b) in &q.plan.exclusions_mm {
                if von < *b && bis > *a {
                    fehler.insert(format!("{id} ↔ {k} · Sperrbereich {a}–{b} mm."));
                }
            }
            let mut anker = |seite: &str,
                             werte: &[String; 2],
                             stoss: Option<&i32>,
                             basis: i32,
                             richtung: i32| {
                if let Some(m) = stoss {
                    if werte.iter().any(|s| !s.trim().is_empty()) {
                        fehler.insert(format!("{id} · {seite} gleichzeitig Stoß und Verankerung. Zuordnung bereinigen."));
                    }
                    return (*m, format!("Stoß bei {m}"));
                }
                match (mm(&werte[0]), mm(&werte[1])) {
                    (Some(ist), Some(soll)) if soll > 0 => (
                        basis + richtung * ist,
                        format!("gerade {ist} / Soll {soll} mm"),
                    ),
                    _ => {
                        fehler.insert(format!(
                            "{id} · Verankerung {seite} mit Ist und positivem Soll angeben."
                        ));
                        (basis, "offen".into())
                    }
                }
            };
            let (ab, links) = anker("links", &stab.links, anfang.get(id), von, 1);
            let (wirksam, rechts) = anker("rechts", &stab.rechts, ende.get(id), bis, -1);
            if ab >= wirksam {
                fehler.insert(format!(
                    "{id} · kein anrechenbarer Abschnitt zwischen den Verankerungen."
                ));
            }
            out.stab.push(Position {
                winkel: vec![],
                grund: 0.,
                zuschnitt_mm: 0.,
                gerade_mm: 0.,
                bogen_mm: 0.,
                nachweis: String::new(),
                id: id.clone(),
                x: *x,
                y: *y,
                d: *d,
                von,
                bis,
                ab,
                ende: wirksam,
                links,
                rechts,
                flaeche: std::f64::consts::PI * (*d as f64).powi(2) / 400.,
            })
        }
        for (i, s) in out.stab.iter().enumerate() {
            for t in &out.stab[..i] {
                if s.von <= t.bis
                    && t.von <= s.bis
                    && ((s.x - t.x) as f64).hypot((s.y - t.y) as f64) < (s.d + t.d) as f64 / 2.
                {
                    fehler.insert(format!("{} ↔ {} · Längsstäbe kollidieren.", s.id, t.id));
                }
            }
        }
        if self.felder.is_empty() {
            fehler.insert("Längsbewehrung · mindestens einen Nachweisabschnitt zuordnen.".into());
        }
        let mut verwendet = BTreeSet::new();
        for (i, feld) in self.felder.iter().enumerate() {
            let bezug = format!("As {} · {}", i + 1, feld.bezug.trim());
            let (Some(a), Some(b), Some(soll)) = (
                mm(&feld.von),
                mm(&feld.bis),
                feld.soll
                    .trim()
                    .replace(',', ".")
                    .parse::<f64>()
                    .ok()
                    .filter(|x| x.is_finite() && *x > 0.),
            ) else {
                fehler.insert(format!(
                    "{bezug} · Stationen und As erforderlich in cm² angeben."
                ));
                continue;
            };
            if a >= b
                || b > len
                || feld.bezug.trim().is_empty()
                || feld.ids.is_empty()
                || !feld.ids.is_subset(&ids)
            {
                fehler.insert(format!(
                    "{bezug} · Grenzen, Nachweis und Stabzuordnung prüfen."
                ));
                continue;
            }
            for other in &self.felder[..i] {
                if let (Some(c), Some(d)) = (mm(&other.von), mm(&other.bis)) {
                    if a < d && c < b && !other.ids.is_disjoint(&feld.ids) {
                        fehler.insert(format!("{bezug} · Stab in überlappenden Nachweisbereichen doppelt angerechnet."));
                    }
                }
            }
            let mut grenzen = BTreeSet::from([a, b]);
            for s in &out.stab {
                if feld.ids.contains(&s.id) {
                    if s.ab >= b || s.ende <= a {
                        fehler.insert(format!("{bezug} · {} nicht anrechenbar.", s.id));
                    }
                    grenzen.extend([s.ab, s.ende].into_iter().filter(|x| *x > a && *x < b))
                }
            }
            for pair in grenzen.into_iter().collect::<Vec<_>>().windows(2) {
                let [von, bis] = [pair[0], pair[1]];
                let mut ist = 0.;
                let mut gruppe = vec![];
                for s in &out.stab {
                    if feld.ids.contains(&s.id) && s.ab <= von && s.ende >= bis {
                        ist += s.flaeche;
                        gruppe.push(s.id.clone());
                        verwendet.insert(s.id.clone());
                    }
                }
                if ist + 1e-10 < soll {
                    fehler.insert(format!(
                        "{bezug} · {von}–{bis} mm · As {ist:.3} < {soll} cm²."
                    ));
                }
                out.abschnitte.push(Vergleich {
                    bezug: bezug.clone(),
                    von,
                    bis,
                    soll,
                    ist,
                    ids: gruppe,
                })
            }
        }
        for id in ids.difference(&verwendet) {
            fehler.insert(format!(
                "{id} · kein wirksamer Nachweisabschnitt zugeordnet."
            ));
        }
        self.rechnen(q, &mut out);
        out
    }
}

pub(crate) fn zeile(ui: &mut Ui, label: &str, val: &mut String) {
    ui.horizontal_wrapped(|ui| {
        ui.add_sized([210., 22.], Label::new(label).halign(Align::Min));
        ui.add(
            TextEdit::singleline(val)
                .desired_width(200.)
                .char_limit(180)
                .hint_text("offen"),
        );
    });
}
fn auswahl(ui: &mut Ui, id: (usize, bool), val: &mut String, q: &Quelle) {
    ComboBox::from_id_salt(("stoss", id))
        .selected_text(if val.is_empty() {
            "Stab wählen"
        } else {
            val.as_str()
        })
        .show_ui(ui, |ui| {
            for (k, ..) in &q.structure.longitudinal_mm {
                ui.selectable_value(val, k.clone(), k);
            }
        });
}
pub fn ui(f: &mut Feld, ui: &mut Ui) {
    let q = &f.quelle;
    ui.label("Stäbe · Stationen ab Achsanfang in mm. X, Y und Ø stammen aus der Trägervorgabe. Zuordnung und Bestätigung sind lokal und erteilen keine Freigabe.");
    if f.laengs.is_none() {
        if ui.button("Längsbewehrung zuordnen").clicked() {
            f.laengs = Some(Detail::neu(q))
        } else {
            return;
        }
    }
    let l = f.laengs.as_mut().unwrap();
    zeile(ui, "Bemessung / Stand", &mut l.quelle);
    zeile(ui, "Bestätigt durch", &mut l.person);
    ui.label("Lokaler Betonüberstand über die Rechenachse hinaus. Beide leer bei bündigem Ende. Negative Stabstationen vor A sind innerhalb des Überstands möglich.");
    zeile(ui, "Überstand vor A [mm]", &mut l.ueberstand[0]);
    zeile(ui, "Überstand nach B [mm]", &mut l.ueberstand[1]);
    zeile(ui, "Stahlsorte Längsstäbe", &mut l.stahl);
    ui.horizontal_wrapped(|ui| {
        ui.label("Bügelschluss");
        ui.selectable_value(&mut l.schluss, String::new(), "Offen");
        for k in [
            "Doppelhaken",
            "Winkelpaar",
            "Hakenpaar",
            "Schlaufenpaar",
            "Mischschluss",
        ] {
            ui.selectable_value(&mut l.schluss, k.into(), k);
        }
    });
    crate::verbund::eingabe(ui, &mut l.verbund, !l.stoesse.is_empty());
    ui.label("Bei einem Bogen bezeichnet Anfang bzw. Ende den Tangentenpunkt. Der Bogen und der Endschenkel zählen zusätzlich zur eingegebenen geraden Strecke.");
    ui.label("Je freiem Ende die vorhandene gerade Verankerungsstrecke und die erforderliche Länge eintragen. An Stoßenden beide Felder leer lassen.");
    let keys = q
        .structure
        .longitudinal_mm
        .iter()
        .map(|t| t.0.clone())
        .collect::<BTreeSet<_>>();
    if keys != l.staebe.keys().cloned().collect() {
        ui.label("Die Stabliste hat sich geändert. Entfernte Kennungen in Nachweisen und Stößen kontrollieren.");
        if ui.button("Stabzuordnung mit Quelle abgleichen").clicked() {
            l.staebe.retain(|id, _| keys.contains(id));
            for k in &keys {
                l.staebe.entry(k.clone()).or_default();
            }
            for a in &mut l.felder {
                a.ids.retain(|id| keys.contains(id))
            }
        }
    }
    for (id, x, y, d) in &q.structure.longitudinal_mm {
        if let Some(s) = l.staebe.get_mut(id) {
            CollapsingHeader::new(format!(
                "{id} · Ø {d} · X {x} / Y {y} · {}–{} mm",
                s.von, s.bis
            ))
            .id_salt(("stab", id))
            .show(ui, |ui| {
                let mut lokal = s.lokal.is_some();
                if ui
                    .checkbox(
                        &mut lokal,
                        "Abweichende Stahlspannung und Verbundfestigkeit",
                    )
                    .changed()
                {
                    s.lokal = lokal.then(Default::default)
                }
                if let Some([sigma, fbd]) = &mut s.lokal {
                    zeile(ui, "σsd [N/mm²]", sigma);
                    zeile(ui, "fbd [N/mm²]", fbd);
                }
                zeile(ui, "Stabanfang", &mut s.von);
                zeile(ui, "Stabende", &mut s.bis);
                for (i, (seite, werte)) in [("Anfang", &mut s.links), ("Ende", &mut s.rechts)]
                    .into_iter()
                    .enumerate()
                {
                    crate::verbund::ende(ui, &mut s.winkel[i]);
                    zeile(ui, &format!("{seite} · vorhanden"), &mut werte[0]);
                    zeile(ui, &format!("{seite} · erforderlich"), &mut werte[1]);
                }
            });
        }
    }
    let mut weg = None;
    for (i, s) in l.stoesse.iter_mut().enumerate() {
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("Stoß {}", i + 1));
            auswahl(ui, (i, false), &mut s.links, q);
            ui.label("→");
            auswahl(ui, (i, true), &mut s.rechts, q);
            if ui.button("Entfernen").clicked() {
                weg = Some(i)
            }
        });
        zeile(ui, "Übergreifung ≥ mm", &mut s.soll);
        zeile(ui, "Übergabestation", &mut s.uebergang);
        zeile(ui, "Lichter Abstand ≤ mm", &mut s.licht_max);
    }
    if let Some(i) = weg {
        l.stoesse.remove(i);
    }
    if ui
        .add_enabled(l.stoesse.len() < 64, Button::new("+ Übergreifungsstoß"))
        .clicked()
    {
        l.stoesse.push(Stoss::default())
    }
    let mut weg = None;
    for (i, a) in l.felder.iter_mut().enumerate() {
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("Nachweis {}", i + 1));
            if ui.button("Entfernen").clicked() {
                weg = Some(i)
            }
        });
        zeile(ui, "Lage / Nachweis", &mut a.bezug);
        zeile(ui, "Ab Station", &mut a.von);
        zeile(ui, "Bis Station", &mut a.bis);
        zeile(ui, "As erforderlich [cm²]", &mut a.soll);
        ui.horizontal_wrapped(|ui| {
            for k in &keys {
                if ui.selectable_label(a.ids.contains(k), k).clicked() && !a.ids.remove(k) {
                    a.ids.insert(k.clone());
                }
            }
        });
    }
    if let Some(i) = weg {
        l.felder.remove(i);
    }
    if ui
        .add_enabled(l.felder.len() < 128, Button::new("+ Nachweisabschnitt"))
        .clicked()
    {
        l.felder.push(Bedarf::default())
    }
    let hash = l.hash(q);
    if l.bestaetigung == hash {
        if ui.button("Lokale Bestätigung zurückziehen").clicked() {
            l.bestaetigung.clear()
        }
    } else if ui
        .button("Übereinstimmung mit Bemessung bestätigen")
        .clicked()
    {
        l.bestaetigung = hash
    }
    let a = l.bilanz(q);
    for n in a
        .stab
        .iter()
        .map(|s| &s.nachweis)
        .chain(a.stoesse.iter().map(|s| &s.nachweis))
    {
        ui.label(n);
    }
    for e in a.fehler.iter().take(6) {
        ui.colored_label(crate::design::RED, e);
    }
    for c in a.abschnitte {
        ui.label(format!(
            "{} · {}–{} mm · As {:.3} / gefordert {:.3} cm² · {}",
            c.bezug,
            c.von,
            c.bis,
            c.ist,
            c.soll,
            c.ids.join(", ")
        ));
    }
    for s in a.stoesse {
        ui.label(format!(
            "{} → {} · {} mm Übergreifung · licht {:.2} mm",
            s.links,
            s.rechts,
            s.bis - s.von,
            s.licht
        ));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn stoss_und_abschnitte() {
        use crate::{ausgabe, entwurf};
        let (p, mut stand) = entwurf::lokal(std::path::Path::new("beispiele/Laengsbewehrung.json"))
            .unwrap()
            .unwrap();
        let f = stand.fach.feld.as_mut().unwrap();
        assert!(f.payload().is_err());
        let l = f.laengs.as_mut().unwrap();
        l.bestaetigung = l.hash(&f.quelle);
        let datei = std::env::temp_dir().join(format!("REBAR-Stoss-{}.json", std::process::id()));
        entwurf::speichern(&datei, &p, &stand).unwrap();
        let (p, s) = entwurf::lokal(&datei).unwrap().unwrap();
        std::fs::remove_file(datei).unwrap();
        assert_eq!(s, stand);
        let f = s.fach.feld.as_ref().unwrap();
        assert!(f.vorhanden("L3", 2500) && f.vorhanden("L5", 2500) && !f.vorhanden("L3", 2900));
        let result = f.payload().unwrap();
        let a = &result["longitudinalSchedule"];
        assert_eq!(a["stab"].as_array().unwrap().len(), 5);
        assert_eq!(a["stoesse"][0]["licht"], 26.);
        assert_eq!(a["stab"][0]["grund"], 210.);
        assert_eq!(a["stoesse"][0]["anteil_prozent"], 50.);
        assert!((a["stab"][0]["zuschnitt_mm"].as_f64().unwrap() - 5014.97787).abs() < 0.00001);
        assert!(a["stoesse"][0]["nachweis"]
            .as_str()
            .unwrap()
            .contains("50.00 %"));
        let rechnung = f.laengs.as_ref().unwrap().bilanz(&f.quelle);
        assert!(
            (rechnung.stab[0].laenge() - (4880. + 35. * std::f64::consts::FRAC_PI_2 + 80.)).abs()
                < 1e-8
        );
        assert!(rechnung.stab[0].winkel[0].schnitt(45).len() >= 2);
        let mut schlecht = f.clone();
        let l = schlecht.laengs.as_mut().unwrap();
        l.verbund.anteil = "49".into();
        l.staebe.get_mut("L1").unwrap().winkel[0]
            .as_mut()
            .unwrap()
            .richtung = "links".into();
        let bilanz = l.bilanz(&schlecht.quelle);
        assert!(bilanz.fehler.iter().any(|s| s.contains("Anteil 50")));
        assert!(bilanz.fehler.iter().any(|s| s.contains("Deckung")));
        assert!(schlecht.payload().is_err());
        let seg = a["abschnitte"].as_array().unwrap();
        assert_eq!(seg.len(), 3);
        assert_eq!(seg[1]["bis"], 2500);
        assert_eq!(seg[2]["von"], 2500);
        for row in seg {
            assert!((row["ist"].as_f64().unwrap() - 3.0787608).abs() < 0.000001);
        }
        let html = ausgabe::dokument(&p, &s, false, false).unwrap();
        assert!(
            html.contains("Längsstahl · Station")
                && html.contains("600 / 550")
                && html.contains("3.079")
        );
        let csv = ausgabe::dokument(&p, &s, false, true).unwrap();
        assert_eq!(
            csv.lines().count(),
            result["bars"].as_array().unwrap().len() + 10
        );
        assert!(csv.lines().all(|l| l.split(';').count() == 54));
        if let Some(dir) = std::env::var_os("REBAR_TESTAUSGABE") {
            let dir = std::path::PathBuf::from(dir);
            std::fs::write(dir.join("Laengsprobe.html"), html).unwrap();
            std::fs::write(dir.join("Laengsprobe.csv"), csv).unwrap();
        }
        let mut l = f.laengs.clone().unwrap();
        l.stoesse[0].soll = "601".into();
        l.felder[1].soll = "3,1".into();
        l.staebe.get_mut("L2").unwrap().links[0] = "200".into();
        l.schluss = "unbekannt".into();
        let mut q = f.quelle.clone();
        q.structure.longitudinal_mm[4].1 = 60;
        let fehler = l.bilanz(&q).fehler;
        for wort in [
            "bestätigen",
            "Übergreifung",
            "3.079 <",
            "kollidieren",
            "Verankerung",
            "Schließform",
        ] {
            assert!(
                fehler.iter().any(|e| e.contains(wort)),
                "{wort} · {fehler:?}"
            );
        }
    }
}
