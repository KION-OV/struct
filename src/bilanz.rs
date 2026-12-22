//! Fachliche Zuordnung bleibt vom sichtbaren Geschoss unabhängig.
use crate::{
    anzeige::*,
    design::*,
    fem::{Netz, Punkt},
    plan::{Bauteil, Plan},
};
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Rolle {
    Tragend,
    Nichttragend,
    #[default]
    Offen,
    Ersetzt,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Quelle {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bim: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bezugsdach: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bim_faktor: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub oeffnungs_id: Option<u32>,
    pub linie: Option<[Punkt; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bogen: Option<crate::kurve::Bogen>,
    pub bereich: Option<[f64; 2]>,
    pub kontur: Vec<Punkt>,
    pub aussparungen: Vec<Vec<Punkt>>,
    pub material: Option<String>,
    pub e_gpa: Option<f64>,
    pub nu: Option<f64>,
    pub wichte: Option<f64>,
    pub bruestung_m: Option<f64>,
    pub exzentrizitaet_m: Option<Punkt>,
    pub anschluss: Option<String>,
    pub rolle: Rolle,
    pub annahmen: Vec<String>,
    pub lasten: Vec<Einwirkung>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Einwirkung {
    pub fall: String,
    pub richtung: Punkt,
    pub achsen: Achsen,
    pub betrag: Lastwert,
    pub eigengewicht: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Achsen {
    Global,
    Lokal,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Lastwert {
    PunktKn(f64),
    LinieKnM(f64),
    FlaecheKnM2(f64),
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Gewicht {
    automatisch: bool,
    manuell: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Eintrag {
    rolle: Rolle,
    ersatz: String,
    material: String,
    anschluss: String,
    versatz: Option<Punkt>,
    offen: String,
    lastquelle: bool,
    gewicht: Gewicht,
    gesperrt: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Bilanz {
    korrektur: BTreeMap<String, Eintrag>,
    pub waende: [bool; 2],
    pub lager: bool,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Auftrag {
    schema_version: String,
    source: String,
    app_id: String,
    project_id: String,
    model_id: String,
    revision_id: String,
    snapshot_hash: String,
    scope: String,
    focus: Vec<String>,
    tool: String,
    operation_id: String,
}
impl Quelle {
    pub fn meter(mut self, f: f64) -> Self {
        if let Some(b) = &mut self.bogen {
            b.kontrolle = b.kontrolle.map(|x| x * f);
        }
        for v in self
            .linie
            .iter_mut()
            .flatten()
            .chain(&mut self.kontur)
            .chain(self.aussparungen.iter_mut().flatten())
            .flatten()
            .chain(self.bereich.iter_mut().flatten())
        {
            *v *= f;
        }
        self
    }
}
impl Auftrag {
    fn passt(&self, p: &Plan) -> bool {
        p.bezug.beispiel
            && self.schema_version == "kionov.plan-handoff/1"
            && self.source == "KIONOV.plan"
            && self.app_id == "struct"
            && self.scope == "wholeBuilding"
            && self.tool == "deriveSystem"
            && self.project_id == p.bezug.projekt_id
            && Some(&self.model_id) == p.modell.as_ref()
            && self.revision_id == p.bezug.revision
            && self.snapshot_hash == p.bezug.digest
            && !self.operation_id.trim().is_empty()
            && self.focus.iter().all(|id| p.index(id).is_some())
            && self.focus.iter().collect::<BTreeSet<_>>().len() == self.focus.len()
    }
}
impl Bilanz {
    pub fn start(ok: bool) -> Self {
        Self {
            waende: [ok; 2],
            lager: ok,
            ..Default::default()
        }
    }
    fn basis(t: &Bauteil, demo: bool) -> Eintrag {
        if demo {
            return Eintrag {
                rolle: Rolle::Tragend,
                material: "P27 · E = 30 GPa, ν = 0,2".into(),
                anschluss: "Gemeinsame Knoten · starre Kopplung der aktiven Freiheitsgrade".into(),
                versatz: Some([0.; 3]),
                ..Default::default()
            };
        }
        let q = &t.fach;
        Eintrag {
            rolle: q.rolle,
            material: q.material.clone().unwrap_or_default(),
            anschluss: q.anschluss.clone().unwrap_or_default(),
            versatz: q.exzentrizitaet_m,
            offen: q.annahmen.join(" · "),
            ..Default::default()
        }
    }
    fn wert(&self, p: &Plan, t: &Bauteil) -> Eintrag {
        self.korrektur
            .get(&t.token)
            .cloned()
            .unwrap_or_else(|| Self::basis(t, p.bezug.beispiel))
    }
    pub fn agent(&mut self, p: &Plan) {
        self.korrektur.retain(|_, e| e.gesperrt);
        if !p.bezug.beispiel {
            for t in &p.teile {
                if matches!(t.art.as_str(), "Linie" | "Maß" | "Kreis")
                    && t.fach.rolle == Rolle::Offen
                {
                    self.korrektur
                        .entry(t.token.clone())
                        .or_insert_with(|| Eintrag {
                            rolle: Rolle::Nichttragend,
                            ..Self::basis(t, false)
                        });
                }
            }
        }
    }
    pub fn valide(&self, p: &Plan) -> bool {
        self.korrektur.keys().all(|k| p.index(k).is_some())
    }
    pub fn freigabe_offen(&self) -> bool {
        !self.lager || self.waende != [true, true]
    }
    pub fn bereit(&self, p: &Plan, m: &Netz) -> bool {
        let ids: BTreeSet<_> = m
            .staebe
            .iter()
            .map(|s| &s.4)
            .chain(m.schalen.iter().map(|s| &s.2))
            .collect();
        p.bezug.beispiel
            && !self.freigabe_offen()
            && self.valide(p)
            && ids.len() == p.teile.len()
            && p.teile.iter().map(|t| &t.token).collect::<BTreeSet<_>>() == ids
            && p.teile.iter().all(|t| {
                let mut e = self.wert(p, t);
                e.gesperrt = false;
                e == Self::basis(t, true)
            })
    }
    fn befund(&self, p: &Plan, t: &Bauteil, e: &Eintrag) -> Vec<String> {
        let mut f = vec![];
        match e.rolle {
            Rolle::Offen => f.push("Tragfunktion offen".into()),
            Rolle::Ersetzt => {
                if !p
                    .index(&e.ersatz)
                    .is_some_and(|i| self.wert(p, &p.teile[i]).rolle == Rolle::Tragend)
                {
                    f.push("Tragendes Ersatzobjekt fehlt".into())
                }
            }
            Rolle::Tragend => {
                if e.material.trim().is_empty() {
                    f.push("Werkstoff fehlt".into())
                }
                if e.anschluss.trim().is_empty() {
                    f.push("Anschluss ungeklärt".into())
                }
                if e.versatz.is_none() {
                    f.push("Exzentrizität fehlt".into())
                }
                if !t.fach.aussparungen.is_empty() {
                    f.push("Öffnungsränder im Fachnetz prüfen".into())
                }
                if !p.bezug.beispiel && t.fach.linie.is_none() && t.fach.kontur.is_empty() {
                    f.push("Räumliche Lage offen".into())
                }
            }
            _ => {}
        }
        let quellen = t.fach.lasten.iter().filter(|l| l.eigengewicht).count()
            + usize::from(e.gewicht.automatisch)
            + usize::from(e.gewicht.manuell);
        if quellen > 1 {
            f.push("Doppeltes Eigengewicht · Lastquellen bereinigen".into());
        }
        if e.gewicht.automatisch {
            f.push("Eigengewicht angefordert · Wichte und Volumen prüfen".into())
        }
        if e.gewicht.manuell {
            f.push("Manuelles Eigengewicht · Lastwert und Bezug prüfen".into())
        }
        if !e.offen.trim().is_empty() {
            f.push(e.offen.clone())
        }
        if p.bezug.beispiel {
            for i in 0..2 {
                if t.token == format!("Wand-{}", i + 1) && !self.waende[i] {
                    f.push("Wandscheibe prüfen".into())
                }
            }
            if !self.lager && (t.art == "Wand" || t.fach.linie.is_some_and(|a| a[0][2] == 0.)) {
                f.push("Fußlager prüfen".into())
            }
            let mut v = e.clone();
            v.gesperrt = false;
            if v != Self::basis(t, true) {
                f.push("Abweichung vom Rechenversuch P27".into())
            }
        }
        f
    }
    pub fn daten(&self, p: &Plan) -> Value {
        let teile:Vec<_>=p.teile.iter().map(|t|{let e=self.wert(p,t);json!({"source":t,"level":p.ebenen[t.geschoss],"assignment":e,"issues":self.befund(p,t,&e)})}).collect();
        json!({"units":"m","storeys":p.geschosse,"fixtureOnly":p.bezug.beispiel,"source":p.bezug,"modelId":p.modell,"objects":teile,"wallsReviewed":self.waende,"supportsReviewed":self.lager})
    }
    pub fn entwurf(&self, p: &Plan, request: Value) -> Result<Value, String> {
        let a: Auftrag = serde_json::from_value(request).map_err(|e| e.to_string())?;
        if !a.passt(p) {
            return Err("Auftrag oder PLAN-Stand weicht ab.".into());
        }
        Ok(
            json!({"request":a,"result":{"type":"structure.proposal","baseRevision":a.revision_id,"automaticApproval":false,"automaticPublication":false,"undoRef":a.operation_id,"payload":self.daten(p)}}),
        )
    }
    pub fn zeigen(&mut self, ui: &mut Ui, p: &Plan, wahl: &mut Option<String>) {
        let mut n = [0usize; 4];
        for t in &p.teile {
            n[self.wert(p, t).rolle as usize] += 1
        }
        band(ui, "Objektbilanz · alle Geschosse");
        werte(
            ui,
            &[
                ("Tragend", n[0].to_string()),
                ("Nichttragend", n[1].to_string()),
                ("Offen", n[2].to_string()),
                ("Ersetzt", n[3].to_string()),
            ],
        );
        if p.teile.is_empty() {
            return;
        }
        let mut i = wahl.as_deref().and_then(|k| p.index(k)).unwrap_or(0);
        ui.horizontal_wrapped(|ui| {
            ComboBox::from_id_salt("bilanz-id")
                .selected_text(p.teile[i].label())
                .show_ui(ui, |ui| {
                    for (j, t) in p.teile.iter().enumerate() {
                        ui.selectable_value(&mut i, j, t.label());
                    }
                });
            if ui.button("Nächster Befund").clicked() {
                if let Some(j) = (1..=p.teile.len())
                    .map(|j| (j + i) % p.teile.len())
                    .find(|&j| {
                        let t = &p.teile[j];
                        !self.befund(p, t, &self.wert(p, t)).is_empty()
                    })
                {
                    i = j
                }
            }
        });
        let t = &p.teile[i];
        *wahl = Some(t.token.clone());
        let mut e = self.wert(p, t);
        let vorher = e.clone();
        ui.label(txt(format!(
            "{} · {} · {} · {} · m",
            p.name,
            p.bezug.revision,
            p.ebenen[t.geschoss],
            if p.bezug.beispiel {
                "P27 · Testannahmen"
            } else {
                "PLAN · lokale Ergänzungen"
            }
        )));
        ui.label(format!(
            "({:.3}, {:.3}) bis ({:.3}, {:.3}) · Breite/Dicke {:.3} · Höhe {:.3}",
            t.a.x, t.a.y, t.b.x, t.b.y, t.dicke, t.hoehe
        ));
        if let Some(l) = t.fach.linie {
            ui.label(format!("Achse {:?} → {:?}", l[0], l[1]));
            if !p.bezug.beispiel {
                for other in p.teile.iter().filter(|b| b.token != t.token) {
                    if let Some(q) = other.fach.linie {
                        let d = l
                            .iter()
                            .flat_map(|x| {
                                q.map(|y| crate::fem::norm(std::array::from_fn(|j| x[j] - y[j])))
                            })
                            .fold(f64::INFINITY, f64::min);
                        if d > 1e-8 && d <= 0.01200001 {
                            ui.colored_label(
                                WARNUNG,
                                format!(
                                    "Spalt zu {} · {:.2} mm · keine automatische Verbindung",
                                    other.token,
                                    d * 1000.
                                ),
                            );
                        }
                    }
                }
            }
        }
        if let Some(z) = t.fach.bereich {
            ui.label(format!("Unterkante {:.3} · Oberkante {:.3}", z[0], z[1]));
        }
        if !t.fach.kontur.is_empty() {
            ui.label(format!(
                "Kontur {:?} · Öffnungen {:?}",
                t.fach.kontur, t.fach.aussparungen
            ));
        }
        ui.horizontal_wrapped(|ui| {
            for r in [
                Rolle::Tragend,
                Rolle::Nichttragend,
                Rolle::Offen,
                Rolle::Ersetzt,
            ] {
                ui.selectable_value(&mut e.rolle, r, format!("{r:?}"));
            }
        });
        if e.rolle == Rolle::Ersetzt {
            ui.label("Ersatz-ID");
            ui.text_edit_singleline(&mut e.ersatz);
        } else {
            e.ersatz.clear()
        }
        if e.rolle == Rolle::Nichttragend {
            ui.checkbox(&mut e.lastquelle, "Als Lastquelle vormerken");
        } else {
            e.lastquelle = false
        }
        ui.collapsing("Lastquellen und Eigengewicht", |ui| {
            for l in &t.fach.lasten {
                ui.label(format!(
                    "{} · {:?} · {:?} {:?}{}",
                    l.fall,
                    l.betrag,
                    l.achsen,
                    l.richtung,
                    if l.eigengewicht {
                        " · Eigengewicht"
                    } else {
                        ""
                    }
                ));
            }
            ui.label(txt(
                "Vormerkungen für die Fachprüfung. P27 rechnet ohne Eigengewicht.",
            ));
            ui.checkbox(
                &mut e.gewicht.automatisch,
                "Automatisches Eigengewicht vorsehen",
            );
            ui.checkbox(&mut e.gewicht.manuell, "Manuelle Eigenlast vorgesehen");
        });
        for (name, z) in [
            ("Material", &mut e.material),
            ("Verbindung", &mut e.anschluss),
            ("Offene Annahmen", &mut e.offen),
        ] {
            ui.label(txt(name));
            ui.add(
                TextEdit::singleline(z)
                    .desired_width(f32::INFINITY)
                    .hint_text("Keine Angabe"),
            );
        }
        ui.horizontal_wrapped(|ui| {
            let mut bekannt = e.versatz.is_some();
            if ui
                .checkbox(&mut bekannt, "Exzentrizität festlegen · m")
                .changed()
            {
                e.versatz = bekannt.then_some([0.; 3])
            }
            if let Some(v) = &mut e.versatz {
                for (k, x) in ["X", "Y", "Z"].into_iter().zip(v) {
                    ui.add(DragValue::new(x).prefix(k).speed(0.001));
                }
            }
        });
        ui.checkbox(&mut e.gesperrt, "Für Vorschläge des KI-Agenten sperren");
        ui.add_enabled_ui(!e.gesperrt, |ui| {
            if ui.button("Quellwerte wiederherstellen").clicked() {
                e = Self::basis(t, p.bezug.beispiel)
            }
        });
        if e != vorher {
            if e == Self::basis(t, p.bezug.beispiel) {
                self.korrektur.remove(&t.token);
            } else {
                if e.gesperrt == vorher.gesperrt {
                    e.gesperrt = true;
                }
                self.korrektur.insert(t.token.clone(), e.clone());
            }
        }
        for b in self.befund(p, t, &e) {
            ui.colored_label(WARNUNG, b);
        }
    }
}
pub fn vergleich(a: &Plan, b: &Plan) -> String {
    if a.bezug.projekt_id != b.bezug.projekt_id
        || a.modell != b.modell
        || a.bezug.beispiel != b.bezug.beispiel
    {
        return String::new();
    }
    let alt: BTreeMap<_, _> = a.teile.iter().map(|t| (&t.token, t)).collect();
    let mut ids: Vec<_> = b
        .teile
        .iter()
        .filter(|t| alt.get(&t.token).copied() != Some(*t))
        .map(|t| t.token.as_str())
        .collect();
    let neu: BTreeSet<_> = b.teile.iter().map(|t| &t.token).collect();
    ids.extend(
        a.teile
            .iter()
            .filter(|t| !neu.contains(&t.token))
            .map(|t| t.token.as_str()),
    );
    if a.geschosse != b.geschosse {
        ids.push("Geschossbezüge und Plattenhöhen");
    }
    if ids.is_empty() {
        return "Erfasste Geometrie und Fachwerte unverändert. Metadaten und Quellstand prüfen."
            .into();
    }
    format!("{} Objekte geändert, hinzugefügt oder entfernt · {}. Bisherige Ergebnisse überholt. Lastpfade, Anschlüsse und Lasten neu prüfen.",ids.len(),ids.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vollstaendig_und_gebunden() {
        let mut p = Plan::beispiel();
        let mut b = Bilanz::default();
        let e = Eintrag {
            gewicht: Gewicht {
                automatisch: true,
                manuell: true,
            },
            ..Default::default()
        };
        assert!(b
            .befund(&p, &p.teile[0], &e)
            .iter()
            .any(|x| x.contains("Doppeltes")));

        let m = crate::fem::aufbauen(2, false).unwrap();
        assert!(!b.bereit(&p, &m));
        b = Bilanz::start(true);
        p.aktiv = 1;
        assert!(b.bereit(&p, &m));
        let a: Value = serde_json::from_str(include_str!("../beispiele/uebergabe.json")).unwrap();
        let r = b.entwurf(&p, a["request"].clone()).unwrap();
        assert_eq!(
            r["result"]["payload"]["objects"].as_array().unwrap().len(),
            111
        );
        b.korrektur.insert(
            "Wand-1".into(),
            Eintrag {
                gesperrt: true,
                ..Default::default()
            },
        );
        b.agent(&p);
        assert!(!b.bereit(&p, &m));
        b.korrektur.clear();
        p.teile.pop();
        assert!(!b.bereit(&p, &m));
        p.bezug.revision = "P28".into();
        assert!(b.entwurf(&p, a["request"].clone()).is_err());
    }
}
