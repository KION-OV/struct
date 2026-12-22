//! Benannte Ansichten sind Teil des lokalen Entwurfs. Sie speichern keine
//! Ergebnisse, keine Bestätigungen und ändern den Schlüssel der FEM nicht.
use super::*;
use crate::{
    entwurf::Stand,
    system::{hash, R},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

const MAX: usize = 96;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ansicht {
    name: String,
    notiz: String,
    stand: String,
    modus: Modus,
    fall: Option<String>,
    wahl: Option<String>,
    kamera: [f32; 5],
    ziel: Option<(Punkt, f32)>,
    schnitt: Option<(usize, f64, bool)>,
    rahmen: Option<[Punkt; 2]>,
    geschoss: String,
    #[serde(default)]
    abstand: f64,
    einzeln: bool,
    ausgeblendet: BTreeSet<String>,
    glas: Option<String>,
    tragwerk: bool,
    referenzen: bool,
    achsen: bool,
    namen: bool,
    ohne_lager: bool,
    last_kontext: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    raumkarte: bool,
    ohne_lastwerte: bool,
    pfeile_vorn: bool,
    pfeilfaktor: f64,
    form: bool,
    faktor: f64,
    enden: bool,
    nur_knoten: bool,
    zahlen: werte::Umfang,
    weg_lager: bool,
    knotennamen: bool,
    diagramm: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stahl: Option<Stahl>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fach: Option<(usize, String, Option<String>)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    eigen: Option<eigen::Merker>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    wandwahl: Option<(usize, usize)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    messstelle: Option<messung::Merker>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    huelle: Option<huelle::Auswahl>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lagerachse: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    detail: Option<(module::Optionen, String)>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stahl {
    grundlage: String,
    nur_struct: bool,
    aus: [bool; 5],
    ohne_rand: bool,
    achsen: bool,
}

fn beleg(s: &Stand) -> String {
    let basis = hash(&(
        rebar::eingabestand(s),
        s.ansichtsplaene
            .iter()
            .map(|b| b.kennung())
            .collect::<Vec<_>>(),
        &s.system.bestaetigt,
        s.auftrag.as_ref().map(|a| &a["modelId"]),
    ));
    if let Some(b) = &s.bewehrung {
        let staende = bewehrung::Bereich::ALLE.map(|k| crate::module::Eisen::basis(s, k));
        hash(&(basis, b, staende))
    } else {
        basis
    }
}
fn detailbeleg(s: &Stand) -> String {
    hash(&(module::bauteilstand(s), &s.holzwerk, beleg(s)))
}
fn pruefe_punkt(p: Punkt) -> bool {
    p.into_iter().all(|v| v.is_finite() && v.abs() <= 1e9)
}
pub(crate) fn pruefen(liste: &[Ansicht]) -> R<()> {
    if liste.len() > MAX {
        return Err(format!(
            "Höchstens {MAX} 3D-Ansichten pro Entwurf speichern."
        ));
    }
    let mut namen = BTreeSet::new();
    for a in liste {
        if a.name.trim().is_empty()
            || a.name.chars().count() > 80
            || a.name.chars().any(char::is_control)
            || a.notiz.chars().count() > 800
            || !namen.insert(a.name.trim().to_lowercase())
        {
            return Err("3D-Ansichten brauchen eindeutige Namen bis 80 Zeichen und höchstens 800 Zeichen je Notiz.".into());
        }
        let [yaw, pitch, zoom, x, y] = a.kamera;
        if !yaw.is_finite()
            || pitch.abs() > 1.571
            || !pitch.is_finite()
            || !(0.06..=80.).contains(&zoom)
            || !x.is_finite()
            || !y.is_finite()
            || x.abs() > 1e5
            || y.abs() > 1e5
            || a.ziel
                .is_some_and(|(z, l)| !pruefe_punkt(z) || !(1e-5..=1e10).contains(&l))
            || a.schnitt
                .is_some_and(|(j, h, _)| j >= 3 || !h.is_finite() || h.abs() > 1e9)
            || a.rahmen.is_some_and(|[lo, hi]| {
                !pruefe_punkt(lo) || !pruefe_punkt(hi) || (0..3).any(|i| hi[i] - lo[i] < 1e-9)
            })
            || a.lagerachse.is_some_and(|j| {
                j >= 6 || a.modus != Modus::Reaktion || a.huelle.is_some() || a.messstelle.is_some()
            })
            || a.huelle
                .as_ref()
                .is_some_and(|h| !h.gueltig(a.modus) || a.messstelle.is_some())
            || a.messstelle
                .as_ref()
                .is_some_and(|p| !p.passt(a.modus, a.nur_knoten, a.enden))
            || !(0.0..=10.).contains(&a.abstand)
            || !(0.0..=1e6).contains(&a.faktor)
            || !(0.0..=4.).contains(&a.pfeilfaktor)
            || !(0.0..=10.).contains(&a.diagramm)
            || a.ausgeblendet.len() > 65536
            || a.einzeln && a.wahl.is_none()
            || matches!(
                a.modus,
                Modus::Stab(6..)
                    | Modus::Schale(13..)
                    | Modus::U(4..)
                    | Modus::Drehung(3..)
                    | Modus::Qualitaet(6..)
            )
            || a.detail.is_some() != matches!(a.modus, Modus::Detail(_))
            || a.detail.as_ref().is_some_and(|(o, q)| {
                q.is_empty() || o.erddruck.as_ref().is_some_and(|n| n.len() > 4096)
            })
            || a.fach.is_some() != (a.modus == Modus::Karte)
            || a.eigen.is_some() != (a.modus == Modus::Eigen)
            || a.stahl.is_some() != (a.modus == Modus::Bewehrung)
            || a.eigen.as_ref().is_some_and(|v| !v.gueltig())
        {
            return Err(format!(
                "Ungültiger Ausschnitt oder Darstellungswert in 3D-Ansicht „{}“.",
                a.name
            ));
        }
    }
    Ok(())
}

#[derive(Default)]
pub(super) struct Verwaltung {
    pub offen: bool,
    pub aufruf: Option<String>,
    pub name: String,
    pub notiz: String,
    filter: String,
    bearbeitung: Option<String>,
    aktion: Option<Aktion>,
    fehler: String,
}
enum Aktion {
    Merken(Option<String>, Box<Ansicht>),
    Entfernen(String),
}
impl Ansicht {
    pub(super) fn aus(k: &Raum, d: &Daten, key: &str, wahl: Option<&str>) -> R<Self> {
        if k.werkvorschau {
            return Err("Rohteilvorschau zuerst übernehmen oder verwerfen.".into());
        }
        let s = d.stand.ok_or("Vorschauen werden nicht gespeichert.")?;
        if k.vergleicht() {
            return Err("Für eine gespeicherte Ansicht den temporären Vergleich beenden. Den Vergleich kannst du als Modellbild sichern.".into());
        }
        if k.entwurf.aktiv() {
            return Err("3D-Eingabe zuerst abschließen oder mit Esc abbrechen.".into());
        }
        let mut stahl = None;
        let mut fach = None;
        let mut eigen = None;
        let fall = match k.modus {
            Modus::Last => d.system.faelle().get(k.basisfall).cloned(),
            Modus::Knoten
            | Modus::U(_)
            | Modus::Drehung(_)
            | Modus::Stab(_)
            | Modus::Schale(_)
            | Modus::Reaktion
            | Modus::Sohldruck
            | Modus::Setzung => {
                let m = d.netz.ok_or("Das Netz fehlt.")?;
                Some(m.faelle.get(d.fall).ok_or("Der Lastfall fehlt.")?.clone())
            }
            Modus::Bewehrung => {
                if k.korb.probe.is_some() && !k.korb.nur_struct {
                    return Err("Planvorschau zuerst im Entwurf merken oder schließen.".into());
                }
                stahl = Some(Stahl {
                    grundlage: beleg(s),
                    nur_struct: k.korb.nur_struct,
                    aus: k.korb.aus,
                    ohne_rand: k.korb.ohne_rand,
                    achsen: k.korb.achsen,
                });
                None
            }
            Modus::Karte => {
                fach = Some((
                    k.karte.fach,
                    k.karte
                        .bindung()
                        .ok_or("Prüfwerte vor dem Merken abrufen.")?
                        .into(),
                    k.karte.ausserhalb.clone(),
                ));
                None
            }
            Modus::Eigen => {
                eigen = Some(k.eigen.merken(d)?);
                None
            }
            _ => None,
        };
        let b = k.blick;
        let messstelle = k.messung.merken(d);
        let lagerachse =
            (k.modus == Modus::Reaktion && k.huelle.aktiv.is_none() && messstelle.is_none())
                .then_some(k.spitzen.reaktion);
        Ok(Self {
            name: k.ansichten.name.trim().into(),
            notiz: k.ansichten.notiz.trim().into(),
            stand: key.into(),
            modus: k.modus,
            fall,
            wahl: wahl.map(str::to_owned),
            kamera: [b.yaw, b.pitch, b.zoom, b.pan.x, b.pan.y],
            ziel: b.ziel,
            schnitt: k.schnitt,
            rahmen: k.sicht.box3d,
            geschoss: k.filter.clone(),
            abstand: k.abstand,
            einzeln: k.solo,
            ausgeblendet: k.sicht.aus.clone(),
            glas: k.sicht.glas.clone(),
            tragwerk: k.nur_system,
            referenzen: k.referenzen,
            achsen: k.achsen,
            namen: k.namen,
            ohne_lager: k.ohne_lager,
            last_kontext: k.last_kontext,
            raumkarte: k.raumkarte,
            ohne_lastwerte: k.ohne_lastwerte,
            pfeile_vorn: k.vorn,
            pfeilfaktor: k.pfeilfaktor,
            form: k.form,
            faktor: k.faktor,
            enden: k.enden,
            nur_knoten: k.nur_knoten,
            zahlen: k.zahlen,
            weg_lager: k.weg_lager,
            knotennamen: k.knotennamen,
            diagramm: k.diagramm,
            stahl,
            fach,
            eigen,
            messstelle,
            huelle: k.huelle.aktiv.clone(),
            lagerachse,
            detail: matches!(k.modus, Modus::Detail(_))
                .then(|| (k.details.optionen.clone(), detailbeleg(s))),
            wandwahl: if k.modus == Modus::Karte {
                k.karte.wandwahl()
            } else {
                None
            },
        })
    }

    fn kamera_setzen(&self, k: &mut Raum) {
        let [yaw, pitch, zoom, x, y] = self.kamera;
        k.fokus = None;
        k.blick_gesetzt = true;
        k.blick = bild::Blick {
            yaw,
            pitch,
            zoom,
            pan: vec2(x, y),
            ziel: self.ziel,
        };
        k.bild = None;
    }
    fn bereit(&self, d: &Daten, key: &str) -> R<Option<usize>> {
        let s = d.stand.ok_or("Zuerst die Vorschau schließen.")?;
        if self.stand != key {
            return Err("Geänderter Modellstand. Nur der Blickwinkel ist übertragbar.".into());
        }
        if self.wahl.as_ref().is_some_and(|id| {
            !s.system.teile.iter().any(|t| t.id == *id) && d.p.index(id).is_none()
        }) {
            return Err("Das Bezugsobjekt fehlt im aktuellen Entwurf.".into());
        }
        let index = |namen: &[String]| -> R<Option<usize>> {
            let Some(name) = &self.fall else {
                return Ok(None);
            };
            let mut ids = namen.iter().enumerate().filter(|(_, n)| *n == name);
            let Some((i, _)) = ids.next() else {
                return Err(format!("Fall „{name}“ fehlt."));
            };
            if ids.next().is_some() {
                return Err(format!("Fall „{name}“ ist nicht eindeutig."));
            }
            Ok(Some(i))
        };
        if self.modus == Modus::Last {
            return index(&d.system.faelle());
        }
        if self.modus.result() || matches!(self.modus, Modus::Karte | Modus::Eigen) {
            if s.system.bestaetigt != key || d.lauf.is_none() {
                return Err("Den zugehörigen Gesamtlauf unter „Netz und Lauf“ berechnen.".into());
            }
        }
        if self.modus.result() || self.modus.netzbild() || self.modus == Modus::Knoten {
            let m = d
                .netz
                .ok_or("Zuerst das Netz für diesen Entwurf aufbauen.")?;
            if let Some(a) = &self.huelle {
                a.pruefen(m, self.modus)?;
            }
            if self.modus.netzbild() {
                return Ok(None);
            }
            if self.modus == Modus::Knoten && m.iteration.is_some() {
                return Err("FE-Knotenlasten brauchen ein lineares Netz.".into());
            }
            return index(&m.faelle)?
                .map(Some)
                .ok_or_else(|| "Lastfall fehlt.".into());
        }
        if let Some((fach, bezug, _)) = &self.fach {
            if &fachwerte::kartenschluessel(s, *fach) != bezug {
                return Err("Facheingaben geändert. Prüfkarte erneut abrufen.".into());
            }
        }
        if self
            .detail
            .as_ref()
            .is_some_and(|(_, h)| *h != detailbeleg(s))
        {
            return Err("Fachdetails geändert. Ansicht erneut einstellen.".into());
        }
        if let Some(stahl) = &self.stahl {
            if stahl.grundlage != beleg(s) {
                return Err("Bewehrungsdaten oder Bestätigung geändert.".into());
            }
        }
        if let Some(v) = &self.eigen {
            v.position(d)?;
        }
        Ok(None)
    }

    fn anwenden(
        &self,
        k: &mut Raum,
        d: &Daten,
        key: &str,
        wahl: &mut Option<String>,
        index: &mut usize,
    ) -> R<()> {
        pruefen(std::slice::from_ref(self))?;
        let i = self.bereit(d, key)?;
        d.p.aktuell()?;
        let ablesung = self
            .messstelle
            .as_ref()
            .map(|q| q.laden(d, self.modus))
            .transpose()?
            .unwrap_or_default();
        if self.modus == Modus::Bewehrung
            && k.korb.probe.is_some()
            && self.stahl.as_ref().is_some_and(|s| !s.nur_struct)
        {
            return Err("Zuerst die aktuelle Planvorschau abschließen.".into());
        }
        if let Some((fach, _, zusatz)) = &self.fach {
            let mut karte = fachwerte::Karte::default();
            karte.fach = *fach;
            karte.laden(d, key)?;
            karte.waehlen(self.wandwahl)?;
            if let Some(id) = zusatz {
                if !karte.zusatz(id) {
                    return Err("Die verknüpfte Gründung ist nicht mehr verfügbar.".into());
                }
                karte.ausserhalb = Some(id.clone());
            }
            k.karte = karte;
        }
        if let Some(v) = &self.eigen {
            k.eigen.wiederherstellen(v, d)?;
        }
        if let Some((opt, _)) = &self.detail {
            k.details.optionen = opt.clone();
        }
        if let Some(v) = &self.stahl {
            k.korb.nur_struct = v.nur_struct;
            k.korb.aus = v.aus;
            k.korb.ohne_rand = v.ohne_rand;
            k.korb.achsen = v.achsen;
        }
        self.kamera_setzen(k);
        k.vergleich_aus();
        k.modus = self.modus;
        if let Some(i) = i {
            if k.modus == Modus::Last {
                k.basisfall = i;
            } else {
                *index = i;
            }
        }
        *wahl = self.wahl.clone();
        k.schnitt = self.schnitt;
        k.sicht.reset();
        k.sicht.box3d = self.rahmen;
        k.sicht.entwurf = self.rahmen;
        k.sicht.aus = self.ausgeblendet.clone();
        k.sicht.glas = self.glas.clone();
        k.filter = self.geschoss.clone();
        k.abstand = self.abstand;
        k.solo = self.einzeln;
        k.nur_system = self.tragwerk;
        k.referenzen = self.referenzen;
        k.achsen = self.achsen;
        k.namen = self.namen;
        k.ohne_lager = self.ohne_lager;
        k.last_kontext = self.last_kontext;
        k.raumkarte = self.raumkarte;
        k.ohne_lastwerte = self.ohne_lastwerte;
        k.vorn = self.pfeile_vorn;
        k.pfeilfaktor = self.pfeilfaktor;
        k.form = self.form;
        k.faktor = self.faktor;
        k.enden = self.enden;
        k.nur_knoten = self.nur_knoten;
        k.zahlen = self.zahlen;
        k.weg_lager = self.weg_lager;
        k.knotennamen = self.knotennamen;
        k.diagramm = self.diagramm;
        k.spitzen.loeschen();
        k.messung = ablesung;
        k.huelle = Default::default();
        k.huelle.wechsel(self.modus, self.huelle.clone());
        if self.modus == Modus::Reaktion {
            k.spitzen.reaktion = self.lagerachse.unwrap_or(2);
        }
        if let Some(q) = &self.huelle {
            k.spitzen.reaktion = q.achse;
        }
        if let Some(q) = &self.messstelle {
            k.spitzen.reaktion = q.achse();
        }
        k.auswahl = None;
        k.fallfilter.clear();
        k.hinweis.clear();
        k.key.clear();
        Ok(())
    }
}
impl Raum {
    pub(crate) fn ansicht_finden(&mut self, name: &str) {
        self.ansichten.fehler.clear();
        self.ansichten.aufruf = Some(name.to_owned());
        self.ansichten.offen = false;
    }
    pub(crate) fn ansicht_geaendert(&self) -> bool {
        self.ansichten.aktion.is_some()
    }
    pub(crate) fn ansicht_schliessen(&mut self) -> bool {
        std::mem::take(&mut self.ansichten.offen)
    }
    pub(super) fn lesezeichen(
        &mut self,
        ui: &mut Ui,
        d: &Daten,
        key: &str,
        wahl: &mut Option<String>,
        index: &mut usize,
    ) {
        let Some(s) = d.stand else {
            return;
        };
        if let Some(name) = self.ansichten.aufruf.take() {
            let antwort = s
                .raumansichten
                .iter()
                .find(|q| q.name == name)
                .ok_or_else(|| "Die gewählte Ansicht ist nicht mehr vorhanden.".to_owned())
                .and_then(|a| a.anwenden(self, d, key, wahl, index));
            if let Err(e) = antwort {
                self.ansichten.filter = name;
                self.ansichten.offen = true;
                self.ansichten.fehler = e;
            }
            ui.ctx().request_repaint();
        }
        if !self.ansichten.offen {
            return;
        }
        let mut offen = true;
        let mut schliessen = false;
        let mut ziel = None;
        Window::new("3D-Ansichten")
            .id(Id::new("struct-3d-ansichten"))
            .open(&mut offen)
            .collapsible(false)
            .default_width(430.)
            .max_width(560.)
            .max_height((ui.ctx().screen_rect().height() - 110.).max(230.))
            .vscroll(true)
            .show(ui.ctx(), |ui| {
                let a = &mut self.ansichten;
                ui.label("Kamera, Auswahl, Schnitt, Filter und Fall im Entwurf merken.");
                ui.small("Ergebnisse bleiben an den gerechneten Stand gebunden.");
                ui.add(
                    TextEdit::singleline(&mut a.name)
                        .hint_text("Name der Ansicht")
                        .char_limit(80)
                        .desired_width(f32::INFINITY),
                );
                ui.add(
                    TextEdit::multiline(&mut a.notiz)
                        .hint_text("Eigene Prüfnotiz")
                        .char_limit(800)
                        .desired_width(f32::INFINITY)
                        .desired_rows(2),
                );
                let darf = !self.entwurf.aktiv();
                if !darf {
                    ui.colored_label(RED, "Die laufende 3D-Eingabe zuerst abschließen.");
                }
                let alt = a
                    .bearbeitung
                    .clone()
                    .filter(|n| s.raumansichten.iter().any(|q| q.name == *n));
                let doppelt = s.raumansichten.iter().any(|q| {
                    q.name.to_lowercase() == a.name.trim().to_lowercase()
                        && Some(&q.name) != alt.as_ref()
                });
                if doppelt {
                    ui.colored_label(RED, "Diesen Namen gibt es schon.");
                }
                let erlaubt = !a.name.trim().is_empty() && !doppelt;
                let neu = ui
                    .horizontal_wrapped(|ui| {
                        if let Some(n) = &alt {
                            if ui
                                .add_enabled(erlaubt, Button::new("Nur Text ändern"))
                                .clicked()
                            {
                                if let Some(mut z) =
                                    s.raumansichten.iter().find(|q| &q.name == n).cloned()
                                {
                                    z.name = a.name.trim().to_owned();
                                    z.notiz = a.notiz.trim().to_owned();
                                    a.aktion = Some(Aktion::Merken(alt.clone(), Box::new(z)));
                                }
                            }
                            let merken = ui
                                .add_enabled(
                                    darf && erlaubt,
                                    Button::new("Durch aktuelle Ansicht ersetzen"),
                                )
                                .clicked();
                            if ui.button("Abbrechen").clicked() {
                                a.name.clear();
                                a.notiz.clear();
                                a.fehler.clear();
                                a.bearbeitung = None;
                            }
                            merken
                        } else {
                            ui.add_enabled(darf && erlaubt, Button::new("Ansicht merken"))
                                .clicked()
                        }
                    })
                    .inner;
                if neu {
                    match Ansicht::aus(self, d, key, wahl.as_deref()) {
                        Ok(z) => self.ansichten.aktion = Some(Aktion::Merken(alt, Box::new(z))),
                        Err(e) => self.ansichten.fehler = e,
                    }
                }
                let a = &mut self.ansichten;
                if !a.fehler.is_empty() {
                    ui.colored_label(RED, &a.fehler);
                }
                if s.raumansichten.is_empty() {
                    return;
                }
                ui.separator();
                ui.strong(format!("Im Entwurf · {}", s.raumansichten.len()));
                if s.raumansichten.len() > 3 || !a.filter.is_empty() {
                    ui.add(
                        TextEdit::singleline(&mut a.filter)
                            .hint_text("Name, Notiz, Bauteil oder Fall suchen")
                            .desired_width(f32::INFINITY),
                    );
                }
                let suche = a.filter.trim().to_lowercase();
                let mut count = 0;
                for (i, z) in s.raumansichten.iter().enumerate() {
                    let fall = z.fall.as_deref().unwrap_or_default();
                    let id = z.wahl.as_deref().unwrap_or_default();
                    let details = [z.modus.text(), fall, id, &z.geschoss]
                        .into_iter()
                        .filter(|v| !v.is_empty())
                        .collect::<Vec<_>>()
                        .join(" · ");
                    if !suche.is_empty()
                        && !format!("{} {} {details}", z.name, z.notiz)
                            .to_lowercase()
                            .contains(&suche)
                    {
                        continue;
                    }
                    count += 1;
                    ui.push_id(i, |ui| {
                        ui.separator();
                        ui.label(bold(&z.name, 15.));
                        ui.label(details);
                        if !z.notiz.is_empty() {
                            ui.label(&z.notiz);
                        }
                        let bereit = z.bereit(d, key);
                        if let Err(e) = &bereit {
                            ui.colored_label(RED, e);
                        }
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .add_enabled(darf && bereit.is_ok(), Button::new("Öffnen"))
                                .on_hover_text("Kamera und zugehörige Ansicht wiederherstellen")
                                .clicked()
                            {
                                ziel = Some((z, false));
                            }
                            if ui
                                .add_enabled(darf, Button::new("Nur Kamera"))
                                .on_hover_text("Aktuelle Inhalte, Auswahl und Filter behalten")
                                .clicked()
                            {
                                ziel = Some((z, true));
                            }
                            if ui.button("Ändern").clicked() {
                                a.name = z.name.clone();
                                a.notiz = z.notiz.clone();
                                a.bearbeitung = Some(z.name.clone());
                                a.fehler.clear();
                                ui.scroll_to_rect(ui.min_rect(), Some(Align::TOP));
                            }
                            if ui
                                .button("Entfernen")
                                .on_hover_text("Aus dem Entwurf entfernen · rückgängig mit Strg+Z")
                                .clicked()
                            {
                                a.aktion = Some(Aktion::Entfernen(z.name.clone()));
                            }
                        });
                    });
                }
                if count == 0 {
                    ui.small("Keine passenden Ansichten");
                }
            });
        if let Some((z, nur_kamera)) = ziel {
            let res = if nur_kamera {
                z.kamera_setzen(self);
                Ok(())
            } else {
                z.anwenden(self, d, key, wahl, index)
            };
            match res {
                Ok(()) => {
                    schliessen = true;
                    self.ansichten.fehler.clear();
                    ui.ctx().request_repaint();
                }
                Err(e) => self.ansichten.fehler = e,
            }
        }
        self.ansichten.offen = offen && !schliessen;
    }
    pub(crate) fn ansichtsaktion(&mut self, p: &Plan, s: &mut Stand) -> Option<R<&'static str>> {
        let a = &mut self.ansichten;
        let aktion = a.aktion.take()?;
        let res = (|| {
            let mut neu = s.clone();
            let v = &mut neu.raumansichten;
            let titel = match aktion {
                Aktion::Entfernen(n) => {
                    let i = v.iter().position(|q| q.name == n).ok_or("Ansicht fehlt")?;
                    v.remove(i);
                    "3D-Ansicht entfernt"
                }
                Aktion::Merken(alt, z) => {
                    if let Some(n) = alt {
                        let vor = v.iter_mut().find(|q| q.name == n).ok_or("Ansicht fehlt")?;
                        *vor = *z;
                        "3D-Ansicht geändert"
                    } else {
                        v.push(*z);
                        "3D-Ansicht gemerkt"
                    }
                }
            };
            crate::entwurf::speicherbar(p, &neu)?;
            *s = neu;
            Ok(titel)
        })();
        if res.is_ok() {
            *a = Verwaltung::default();
        } else if let Err(e) = &res {
            a.fehler = String::clone(e);
        }
        Some(res)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ansicht_bleibt_im_entwurf_und_verliert_den_alten_fall() {
        let p = Plan::neu();
        let mut s = Stand::neu(&p);
        let stand = s.system.stand(&p);
        let mut k = Raum::default();
        k.blick.pan = vec2(0.12, -0.202);
        k.blick.ziel = Some(([2., 3., 5.], 1.2));
        k.blick.zoom = 2.3;
        k.ansichten.name = "Rand Nord".into();
        k.ansichten.notiz = "Auflager im Schnitt prüfen".into();
        k.schnitt = Some((1, 1.3, true));
        k.sicht.box3d = Some([[-1.; 3], [3.; 3]]);
        let d = Daten {
            gesamt: None,
            stand: Some(&s),
            p: &p,
            system: &s.system,
            netz: None,
            lauf: None,
            probe: None,
            formen: vec![],
            fall: 0,
            vorschau: false,
        };
        let z = Ansicht::aus(&k, &d, &stand, None).unwrap();
        k.ansichten.aktion = Some(Aktion::Merken(None, Box::new(z)));
        k.ansichtsaktion(&p, &mut s).unwrap().unwrap();
        assert_eq!(s.system.stand(&p), stand);
        let f = std::env::temp_dir().join(format!("{}-ansicht.json", p.bezug.projekt_id));
        crate::entwurf::speichern(&f, &p, &s).unwrap();
        let neu = crate::entwurf::lesen(&f, &p).unwrap();
        std::fs::remove_file(f).unwrap();
        assert_eq!(neu, s);
        let d = Daten {
            gesamt: None,
            stand: Some(&neu),
            p: &p,
            system: &neu.system,
            netz: None,
            lauf: None,
            probe: None,
            formen: vec![],
            fall: 0,
            vorschau: false,
        };
        let mut frisch = Raum::default();
        let z = &neu.raumansichten[0];
        let mut n = 0;
        frisch.ansicht_finden("Rand Nord");
        let ctx = Context::default();
        crate::design::style(&ctx);
        let _ = ctx.run(RawInput::default(), |ctx| {
            CentralPanel::default().show(ctx, |ui| {
                frisch.lesezeichen(ui, &d, &stand, &mut None, &mut n)
            });
        });
        assert!(!frisch.ansichten.offen && frisch.ansichten.aufruf.is_none());
        assert!(frisch.blick == k.blick);
        assert_eq!(frisch.sicht.box3d, k.sicht.box3d);
        assert_eq!(frisch.schnitt, k.schnitt);
        assert!(z.bereit(&d, "anderer Lauf").is_err());
        let mut falsch = z.clone();
        falsch.modus = Modus::Stab(6);
        assert!(pruefen(&[falsch]).is_err());
        let mut fem = z.clone();
        fem.modus = Modus::U(0);
        fem.fall = Some("G".into());
        assert!(fem.bereit(&d, &stand).is_err());
    }
}

impl Ansicht {
    pub(crate) fn suchen<'a>(s: &'a Stand, key: &str, name: &str) -> R<&'a Ansicht> {
        let a = s
            .raumansichten
            .iter()
            .find(|q| q.name == name)
            .ok_or("Die benannte 3D-Ansicht fehlt im Entwurf.")?;
        if a.stand != key {
            return Err("Anderer Modellstand. Die 3D-Ansicht kann nur im Entwurf als Kamera übernommen werden.".into());
        }
        if a.modus == Modus::Eigen {
            return Err("Die Eigenform muss zuerst im Fachbereich ermittelt werden.".into());
        }
        Ok(a)
    }
    pub(crate) fn name(&self) -> &str {
        &self.name
    }
    pub(crate) fn modus(&self) -> Modus {
        self.modus
    }
    pub(crate) fn oeffnen(
        &self,
        k: &mut Raum,
        d: &Daten,
        key: &str,
        wahl: &mut Option<String>,
        index: &mut usize,
    ) -> R<()> {
        self.anwenden(k, d, key, wahl, index)?;
        k.stand = key.to_owned();
        k.karte.start = false;
        k.gross = true;
        k.aus = false;
        Ok(())
    }
}
