//! Bewehrungsplanung in KIONOV.struct. Projekt, 3D-Sicht und Verlauf gehören der gemeinsamen Anwendung.
#![allow(dead_code)]
mod abschnitt;
mod agent;
mod anzeige;
mod auftrag;
mod ausgabe;
mod bemessung;
mod betondeckung;
mod bogen;
mod deckung;
#[path = "../../../src/design.rs"]
mod design;
mod druck;
mod durchstanzen;
mod entwurf;
mod ermuedung;
mod fach;
mod flaechen;
mod flaechenstahl;
mod fundament;
mod kollision;
mod kplan;
mod laengs;
mod laengsliste;
mod norm;
mod pfahlkopf;
mod plan;
mod planauftrag;
mod planblatt;
mod plattenverformung;
mod profil;
mod projekt;
mod rechenlauf;
mod schnittkraft;
mod schubfuge;
mod spannstahl;
mod stossbereich;
mod stuetzenkorb;
mod verbund;
mod verlegung;
mod vermassung;
mod wandabgleich;
mod wandanschluss;
mod zugband;
pub use entwurf::Stand;
pub use plan::{Bezug, Plan};

mod editor;
pub use editor::{Bereich, Sicht};
pub use entwurf::{lesen, lokal, speichern};

/// Local STRUCT members remain distinct from PLAN tokens and never grant PLAN permissions.
pub fn tragwerk(
    bezug: Bezug,
    name: String,
    teile: Vec<(String, String, usize, [[f64; 3]; 2], f64, f64)>,
) -> Result<Plan, String> {
    if !bezug.projekt_id.starts_with("struct-local-") || bezug.beispiel || bezug.revision != "Lokal"
    {
        return Err("Für eine interne Achse ist ein lokales Tragwerk erforderlich.".into());
    }
    let mut p = Plan::lokal(bezug.projekt_id.clone());
    p.modell = Some(bezug.projekt_id.clone());
    p.revision_id = bezug.revision.clone();
    p.bezug = bezug;
    p.name = name;
    p.ebenen = vec!["Tragwerk".into()];
    for (token, art, geschoss, [a, b], dicke, hoehe) in teile {
        p.teile.push(plan::Bauteil {
            token,
            art,
            geschoss,
            a: plan::Pt { x: a[0], y: a[1] },
            b: plan::Pt { x: b[0], y: b[1] },
            dicke,
            hoehe,
            bezug: None,
        })
    }
    Ok(p)
}
impl Plan {
    fn intern(&self) -> bool {
        self.pfad.is_none()
            && self.bezug.projekt_id.starts_with("struct-local-")
            && self.bezug.revision == "Lokal"
            && !self.bezug.beispiel
    }
}
impl Stand {
    pub fn neu(p: &Plan) -> Self {
        let mut s = Self::default();
        if p.bezug.beispiel {
            s.fach = fach::Fach::beispiel()
        }
        s
    }
    pub fn pruefen(&self, p: &Plan) -> Result<(), String> {
        entwurf::pruefen(p, self)
    }
    pub fn anzahl(&self) -> usize {
        self.fach.alle().count()
            + self.flaechen.len()
            + self.plattenanschluesse.len()
            + [
                self.fundament.is_some(),
                self.stuetzenkorb.is_some(),
                self.pfahlkopf.is_some(),
                self.spannstahl.is_some(),
                self.zugband.is_some(),
            ]
            .into_iter()
            .filter(|x| *x)
            .count()
    }
    pub fn aktiv(&self) -> Option<&str> {
        self.fach
            .feld
            .as_ref()
            .map(|f| f.quelle.plan.member_id.as_str())
    }
    pub fn einstieg(&self, wahl: Option<&str>) -> Option<Bereich> {
        if let Some((_, b)) = self
            .bauteile()
            .into_iter()
            .find(|(k, _)| Some(k.as_str()) == wahl)
        {
            return Some(b);
        }
        Bereich::ALLE.into_iter().find(|b| match b {
            Bereich::Traeger => self.fach.feld.is_some() || self.fach.formular.is_some(),
            Bereich::Flaechen => !self.flaechen.is_empty() || !self.plattenanschluesse.is_empty(),
            Bereich::Stuetzen => self.stuetzenkorb.is_some(),
            Bereich::Fundamente => self.fundament.is_some(),
            Bereich::Pfahlkopf => self.pfahlkopf.is_some(),
            Bereich::Spannstahl => self.spannstahl.is_some(),
            Bereich::Zugband => self.zugband.is_some(),
        })
    }
    pub fn bauteile(&self) -> Vec<(String, Bereich)> {
        self.fach
            .alle()
            .map(|f| (f.quelle.plan.member_id.clone(), Bereich::Traeger))
            .chain(
                self.flaechen
                    .iter()
                    .map(|f| (f.kennung().to_owned(), Bereich::Flaechen)),
            )
            .chain(
                self.fundament
                    .iter()
                    .flat_map(|f| f.kennungen())
                    .map(|id| (id.to_owned(), Bereich::Fundamente)),
            )
            .chain(
                self.stuetzenkorb
                    .iter()
                    .flat_map(|f| f.kennungen())
                    .map(|id| (id.to_owned(), Bereich::Stuetzen)),
            )
            .chain(
                self.pfahlkopf
                    .iter()
                    .flat_map(|f| f.kennungen())
                    .map(|id| (id.to_owned(), Bereich::Pfahlkopf)),
            )
            .chain(
                self.spannstahl
                    .iter()
                    .flat_map(|f| f.kennungen())
                    .map(|id| (id.to_owned(), Bereich::Spannstahl)),
            )
            .collect()
    }

    pub fn flaechenstand(&self) -> Vec<(String, &str)> {
        self.flaechen.iter().map(|f| f.bezugsstand()).collect()
    }
    pub fn flaechenbericht(&self, run: &str, aktuell: bool) -> serde_json::Value {
        let members = self
            .flaechen
            .iter()
            .map(|f| f.kurzbericht(run, aktuell))
            .collect::<Vec<_>>();
        serde_json::json!({"schema":"kionov.reinforced-surfaces/1","run":run,"members":members,"designApproved":false,
            "scope":"Örtliche Rechenwerte in den Verlegeachsen. N und Q in kN/m, M in kNm/m, As in mm²/m. Öffnungen, Singularitäten und konstruktive Einzelheiten getrennt beurteilen."})
    }
}

impl Stand {
    pub fn laeufe(&self, b: Bereich) -> Vec<&str> {
        match b {
            Bereich::Traeger => self
                .fach
                .alle()
                .filter_map(|f| f.lauf.as_ref().map(|l| l.run.as_str()))
                .chain(
                    self.fach
                        .formular
                        .iter()
                        .filter_map(|f| f.lauf.as_ref().map(|l| l.run.as_str())),
                )
                .collect(),
            Bereich::Flaechen => self
                .flaechen
                .iter()
                .filter_map(|f| f.laufkennung())
                .collect(),
            Bereich::Fundamente => self.fundament.iter().flat_map(|f| f.laeufe()).collect(),
            Bereich::Stuetzen => self.stuetzenkorb.iter().flat_map(|f| f.laeufe()).collect(),
            Bereich::Pfahlkopf => self.pfahlkopf.iter().flat_map(|f| f.laeufe()).collect(),
            Bereich::Spannstahl => self.spannstahl.iter().flat_map(|f| f.laeufe()).collect(),
            Bereich::Zugband => self.zugband.iter().flat_map(|f| f.laeufe()).collect(),
        }
    }
}

impl Plan {
    pub fn ausgabestand(&self) -> Result<(), String> {
        if self.ausgabesperre {
            return Err("Die Bewehrung bezieht sich auf einen veralteten Lauf. Neu rechnen und Bewehrung abgleichen.".into());
        }
        if let Some(datei) = &self.pfad {
            let jetzt = Self::oeffnen(datei, &std::sync::atomic::AtomicBool::new(false))?;
            if self.bezug != jetzt.bezug || self.modell != jetzt.modell {
                return Err("PLAN-Revision wurde zwischenzeitlich geändert.".into());
            }
        }
        Ok(())
    }
}
impl Sicht {
    pub fn sperre(&mut self, aktiv: bool) {
        self.setze_sperre(aktiv)
    }
}
impl Stand {
    pub fn korbplan(&self, p: &Plan) -> Result<serde_json::Value, String> {
        stuetzenkorb::intern(
            p,
            self.stuetzenkorb
                .as_ref()
                .ok_or("Bitte den Stützenkorb zuerst im Bereich Bewehrung anlegen.")?,
        )
    }
    pub fn plan_ausgeben(
        &self,
        p: &Plan,
        b: Bereich,
        path: &std::path::Path,
    ) -> Result<(), String> {
        self.pruefen(p)?;
        p.ausgabestand()?;
        let offen = "Für diesen Bereich liegt noch kein Entwurf vor.";
        match b {
            Bereich::Traeger => ausgabe::speichern(
                path,
                p,
                self,
                true,
                path.extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case("csv")),
            ),
            Bereich::Flaechen => flaechen::export(path, p, &self.flaechen),
            Bereich::Stuetzen => {
                stuetzenkorb::ausgeben(path, p, self.stuetzenkorb.as_ref().ok_or(offen)?)
            }
            Bereich::Fundamente => {
                fundament::ausgeben(path, p, self.fundament.as_ref().ok_or(offen)?)
            }
            Bereich::Pfahlkopf => {
                pfahlkopf::ausgeben(path, p, self.pfahlkopf.as_ref().ok_or(offen)?)
            }
            Bereich::Spannstahl => {
                spannstahl::ausgeben(path, p, self.spannstahl.as_ref().ok_or(offen)?)
            }
            Bereich::Zugband => zugband::ausgeben(path, p, self.zugband.as_ref().ok_or(offen)?),
        }
    }
}

impl Stand {
    pub fn revision(
        &self,
        p: &Plan,
        modell: &str,
        bytes: &[u8],
    ) -> Result<(Self, Vec<String>), String> {
        self.revision_mit_feldern(p, modell, bytes, |_id| Ok(bytes.to_vec()))
    }
    /// Für große Projekte je Fläche einen eigenen konsistenten Auszug
    /// aus demselben Lauf laden. Eingaben aus dem Archiv bleiben erhalten.
    pub fn revision_mit_feldern(
        &self,
        p: &Plan,
        modell: &str,
        bytes: &[u8],
        mut feld: impl FnMut(&str) -> Result<Vec<u8>, String>,
    ) -> Result<(Self, Vec<String>), String> {
        let mut neu = Self::neu(p);
        neu.notiz = self.notiz.clone();
        let mut offen = vec![];
        for f in self.fach.alle() {
            let id = &f.quelle.plan.member_id;
            let make = || -> Result<fach::Feld, String> {
                if !f.quelle.manuell() {
                    return Err("Extern gebunden. Aktuelle Vorgabe lesen.".into());
                }
                let mut form = projekt::Formular::von(f);
                let l = rechenlauf::Lauf::lesen(bytes, p, id, modell)?;
                if l.schnitt != f.quelle.plan.section_mm
                    || l.achse.map(|a| a[2] + l.versatz[2]) != f.quelle.plan.axis_mm.map(|a| a[2])
                {
                    return Err("Querschnitt oder Höhenlage abweichend.".into());
                }
                form.lauf = Some(l);
                let mut z = form.bauen(p)?;
                z.laengs = f.laengs.clone();
                if let Some(q) = &mut z.laengs {
                    q.bestaetigung.clear()
                }
                z.einbau = f.einbau.clone();
                Ok(z)
            };
            match make() {
                Ok(z) => neu.fach.hinzufuegen(z)?,
                Err(e) => offen.push(format!("{id} · {e}")),
            }
        }
        for a in &self.flaechen {
            match feld(a.kennung())
                .and_then(|b| flaechen::uebertrag(std::slice::from_ref(a), p, &b))
            {
                Ok(f) => neu.flaechen.extend(f),
                Err(e) => offen.push(format!("{} · {e}", a.kennung())),
            }
            if !neu.flaechen.iter().any(|f| f.kennung() == a.kennung()) {
                offen.push(format!("{} · Fläche neu zuordnen", a.kennung()))
            }
        }
        if let Some(x) = &self.stuetzenkorb {
            match x.uebertrag(p, bytes) {
                Ok(st) => neu.stuetzenkorb = Some(st),
                Err(e) => offen.push(e),
            }
        }
        if self.fundament.is_some()
            || self.spannstahl.is_some()
            || self.zugband.is_some()
            || self.pfahlkopf.is_some()
            || !self.plattenanschluesse.is_empty()
        {
            offen.push("Weitere Sonderdetails und Plattenanschlüsse im Archiv. Über den aktuellen Lauf neu zuordnen.".into())
        }
        neu.pruefen(p)?;
        Ok((neu, offen))
    }
}
pub mod bild;

impl Stand {
    /// Pfad und Vorschau gehören nur zum Dialog. Sie verändern weder den
    /// Speicherstand noch den Prüfwert des Projekts.
    pub fn gleicher_dialog(&self, z: &Self) -> bool {
        match (&self.fach.formular, &z.fach.formular) {
            (Some(a), Some(b)) => {
                a.datei == b.datei
                    && a.modell == b.modell
                    && a.meldung == b.meldung
                    && a.vorschau == b.vorschau
            }
            (None, None) => true,
            _ => false,
        }
    }
}
impl Stand {
    pub fn anschluesse(&self) -> usize {
        self.plattenanschluesse.len()
    }
    pub fn anschlussplan(&self, p: &Plan, path: &std::path::Path) -> Result<(), String> {
        self.pruefen(p)?;
        flaechen::plattenanschluss::export(path, p, &self.flaechen, &self.plattenanschluesse)
    }
}
