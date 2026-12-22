//! Durchgängiger 3D-Arbeitsplatz. Alle Weltkoordinaten sind Meter.
//! Die Kamera, Sichtfilter und Darstellungsfaktoren ändern keinen Rechenstand.
mod aenderung;
pub(crate) mod ansichten;
mod ausschnitt;
mod biegelinie;
mod bild;
mod boden;
mod diagramm;
pub(crate) mod fachwerte;
mod geschosse;
use ansicht3d::{gpu, treffer, welt};
mod eigen;
mod eingabe;
mod huelle;
mod inspektor;
#[cfg(test)]
pub(crate) use eigen::eulerausschlag;
pub(crate) use eigen::Satz;
mod erdreich;
mod extrem;
mod lastbild;
mod lastbuch;
mod messung;
pub(crate) mod metall;
mod modellbild;
mod module;
pub(crate) mod paket;
mod werk;
pub use module::Fach;
mod navigation;
mod profil;
mod qualitaet;
mod rebar;
mod referenz;
pub(crate) use referenz::bezeichnung;
use referenz::kurz;
mod schalen;
mod schnitt;
pub(crate) mod stahl;
mod szene;
mod vektoren;
mod wand;
mod werte;
use crate::{
    bilanz::Rolle,
    design::*,
    fem::{norm, Fall, Lauf, Netz, Punkt},
    plan::Plan,
    system::{einheit, kreuz, minus, plus, Körper, System},
};
use ansicht3d::{mix, Camera, Rgb, V};
use eframe::egui::*;
pub use rebar::Planbild;
use szene::Szene;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Modus {
    #[default]
    Koerper,
    Bewehrung,
    Detail(Fach),
    Karte,
    Eigen,
    Achsen,
    Last,
    Knoten,
    Netz,
    Qualitaet(usize),
    U(usize),
    Drehung(usize),
    Stab(usize),
    Schale(usize),
    Reaktion,
    Sohldruck,
    Setzung,
}
impl Modus {
    pub(crate) fn komponente(text: &str) -> Option<Self> {
        for (optionen, art) in [
            (&["u", "ux", "uy", "uz"][..], Self::U as fn(usize) -> Self),
            (&["rx", "ry", "rz"][..], Self::Drehung),
            (
                &[
                    "winkel",
                    "formzahl",
                    "kurzkante",
                    "langkante",
                    "dreieck",
                    "stablaenge",
                ][..],
                Self::Qualitaet,
            ),
            (&["n", "vy", "vz", "mt", "my", "mz"][..], Self::Stab),
            (
                &[
                    "nx", "ny", "nxy", "mxp", "myp", "mxy", "qx", "qy", "mhaupt", "qabs", "qeck",
                    "qdelta", "udelta", "qgleich", "qrest", "qrestmax", "mrand", "qgleichx",
                    "qgleichy",
                ][..],
                Self::Schale,
            ),
        ] {
            if let Some(index) = optionen.iter().position(|&n| n == text) {
                return Some(art(index));
            }
        }
        None
    }
    pub(crate) fn text(self) -> &'static str {
        match self {
            Self::Koerper => "Bauteile",
            Self::Detail(f) => f.titel(),
            Self::Eigen => "Eigenform",
            Self::Bewehrung => "Bewehrung",
            Self::Karte => "Prüfkarte",
            Self::Achsen => "Achsen & Flächen",
            Self::Last => "Lasten",
            Self::Knoten => "FE-Knotenlasten",
            Self::Netz => "FE-Netz",
            Self::Qualitaet(j) => qualitaet::NAMEN[j],
            Self::U(i) => ["|u| · mm", "ux · mm", "uy · mm", "uz · mm"][i],
            Self::Drehung(i) => ["φx · rad", "φy · rad", "φz · rad"][i],
            Self::Stab(i) => [
                "N · kN",
                "Vy · kN",
                "Vz · kN",
                "Mt · kNm",
                "My · kNm",
                "Mz · kNm",
            ][i],
            Self::Schale(i) => [
                "Nx · kN/m",
                "Ny · kN/m",
                "Nxy · kN/m",
                "Mx · kNm/m",
                "My · kNm/m",
                "Mxy · kNm/m",
                "Qx · kN/m",
                "Qy · kN/m",
                "|M₁,₂|max · kNm/m",
                "|Q| · kN/m",
                "|Q| Ecke · kN/m",
                "ΔQ RMS · kN/m",
                "|Δu|max · mm",
                "|Q*| Ecke · kN/m",
                "Q*−Q RMS · kN/m",
                "|Q*−Q|max · kN/m",
                "|M| Rand · kNm/m",
                "Q*x · kN/m",
                "Q*y · kN/m",
            ][i],
            Self::Reaktion => "Lagerreaktionen",
            Self::Sohldruck => "Sohldruck · kPa",
            Self::Setzung => "Setzung · mm",
        }
    }
    pub(crate) fn boden(self) -> bool {
        matches!(self, Self::Sohldruck | Self::Setzung)
    }
    pub(crate) fn betragsskala(self) -> bool {
        matches!(self, Self::Eigen | Self::U(0) | Self::Schale(8..=16))
    }
    pub(crate) fn result(self) -> bool {
        matches!(
            self,
            Self::U(_)
                | Self::Drehung(_)
                | Self::Stab(_)
                | Self::Schale(_)
                | Self::Reaktion
                | Self::Sohldruck
                | Self::Setzung
        )
    }
}
#[derive(Default)]
pub struct Raum {
    pub gross: bool,
    pub(crate) werkvorschau: bool,
    pub(crate) lastvorschau: bool,
    pub(crate) systemvorschau: bool,
    pub(crate) tragweg: Option<crate::tragweg::Markierung>,
    pub aus: bool,
    pub modus: Modus,
    pub entwurf: eingabe::Eingabe,
    blick: bild::Blick,
    blick_gesetzt: bool,
    szene: Szene,
    bild: Option<bild::Bild>,
    gpu: Option<std::sync::Arc<gpu::Model>>,
    sichtindex: std::cell::OnceCell<treffer::Index>,
    cpu: bool,
    korb: rebar::Anzeige,
    details: module::Details,
    karte: fachwerte::Karte,
    anzeige: String,
    key: String,
    filter: String,
    pub(crate) abstand: f64,
    fokus: Option<String>,
    sicht: ausschnitt::Ausschnitt,
    ansichten: ansichten::Verwaltung,
    ausgabe: modellbild::Ausgabe,
    referenzen: bool,
    nur_system: bool,
    last_kontext: bool,
    pub(crate) raumkarte: bool,
    ohne_lastwerte: bool,
    solo: bool,
    achsen: bool,
    namen: bool,
    ohne_lager: bool,
    vorn: bool,
    pfeilfaktor: f64,
    form: bool,
    faktor: f64,
    enden: bool,
    nur_knoten: bool,
    zahlen: werte::Umfang,
    knotennamen: bool,
    weg_lager: bool,
    spitzen: extrem::Spitzen,
    messung: messung::Messung,
    qual_wahl: bool,
    huelle: huelle::Vergleich,
    delta: aenderung::Vergleich,
    eigen: eigen::Auswahl,
    sprung: bool,
    diagramm: f64,
    schnitt: Option<(usize, f64, bool)>,
    schieben: bool,
    basisfall: usize,
    fallfilter: String,
    seite: Option<usize>,
    mit_netz: bool,
    pub fall: usize,
    stand: String,
    pub agent: bool,
    pub bearbeiten: bool,
    pub auftrag: Option<eingabe::Auftrag>,
    pub hoehe: f32,
    pub auswahl: Option<eingabe::Ziel>,
    pub(crate) kantenblick: Option<crate::bauwerkslauf::schnitte::raum::Kantenblick>,
    pub hinweis: String,
}
pub struct Daten<'a> {
    pub(crate) gesamt: Option<&'a crate::arbeit::Ergebnis>,
    pub(crate) formen: Vec<Satz<'a>>,
    pub stand: Option<&'a crate::entwurf::Stand>,
    pub system: &'a System,
    pub p: &'a Plan,
    pub netz: Option<&'a Netz>,
    pub lauf: Option<&'a Lauf>,
    pub probe: Option<&'a Fall>,
    pub fall: usize,
    pub vorschau: bool,
}
impl Daten<'_> {
    fn ergebnis(&self) -> Option<&Fall> {
        self.probe.or_else(|| self.lauf?.faelle.get(self.fall))
    }
}
pub use eingabe::{Auftrag, Ziel};

#[cfg(test)]
pub(crate) fn pfeilerprobe(p: &Plan, s: &crate::entwurf::Stand, m: &Netz, l: &Lauf) {
    let mut r = Raum {
        modus: Modus::Karte,
        ..Default::default()
    };
    r.karte.fach = 13;
    let d = Daten {
        gesamt: None,
        formen: Vec::new(),
        stand: Some(s),
        system: &s.system,
        p,
        netz: Some(m),
        lauf: Some(l),
        probe: None,
        fall: 0,
        vorschau: false,
    };
    r.karte.laden(&d, &s.system.bestaetigt).unwrap();
    let i = m
        .design
        .iter()
        .position(|fall| {
            fall.kind == "ULS_STR"
                && fall.factors.get("G") == Some(&1.35)
                && fall.factors.get("Q") == Some(&1.5)
        })
        .unwrap();
    for (abschnitt, druck) in [(0, "111.38"), (1, "110.62")] {
        r.karte.waehlen(Some((abschnitt, i))).unwrap();
        let sz = Szene::neu(&r, &d, None, "");
        assert_eq!(sz.flaechen.len(), 2);
        assert_eq!(sz.beschriftung.len(), 5);
        let (p, label, nr) = sz
            .beschriftung
            .iter()
            .find(|(p, _, _)| (p[2] - 1.5).abs() < 1e-8)
            .unwrap();
        assert!(
            label.contains(druck) && label.contains("oben") && label.contains("unten"),
            "{label}"
        );
        assert_eq!(sz.objekt(*nr).unwrap().fach, Some((13, abschnitt)));
        assert!(sz.objekt(*nr).unwrap().info.contains("Bilanz"));
        let mitte = 0.5 + 2. * abschnitt as f64;
        assert!(norm(minus(*p, [0.6 * mitte, 0.8 * mitte, 1.5])) < 1e-8);
    }
    assert!(r.karte.waehlen(Some((2, 0))).is_err());
}

#[cfg(test)]
pub(crate) fn kantenprobe(
    p: &Plan,
    s: &System,
    m: &Netz,
    l: &Lauf,
    kante: crate::bauwerkslauf::schnitte::raum::Kantenblick,
) {
    let mut r = Raum {
        modus: Modus::Netz,
        auswahl: Some(Ziel::Anschlussraum(2)),
        kantenblick: Some(kante.clone()),
        ..Default::default()
    };
    let kasten = s.schnitte.as_ref().unwrap().ebenen[2].raum().unwrap();
    r.anschlussbox(Some(kasten));
    let [a, b] = r.sicht.box3d.unwrap();
    for ort in kante.ort {
        assert!((0..3).all(|j| ort[j] >= a[j] && ort[j] <= b[j]));
    }
    let d = Daten {
        gesamt: None,
        formen: vec![],
        stand: None,
        system: s,
        p,
        netz: Some(m),
        lauf: Some(l),
        probe: None,
        fall: 0,
        vorschau: false,
    };
    let z = Szene::neu(&r, &d, Some(&kante.id), &m.faelle[0]);
    let l = z
        .linien
        .iter()
        .find(|t| t.0 == kante.ort && t.3 == 5.)
        .unwrap();
    let o = z.objekt(l.2).unwrap();
    assert_eq!(o.id, kante.id);
    assert_eq!(o.ziel, r.auswahl);
    assert_eq!(o.info, kante.beschreibung());
    let anderer = Daten { fall: 1, ..d };
    let z = Szene::neu(&r, &anderer, Some(&kante.id), &m.faelle[1]);
    assert!(!z.obj.iter().any(|o| o.info == kante.beschreibung()));
}

fn mal(a: Punkt, f: f64) -> Punkt {
    a.map(|x| x * f)
}
fn mitte(a: Punkt, b: Punkt) -> Punkt {
    mal(plus(a, b), 0.5)
}
fn ort(a: Punkt) -> String {
    format!("{:.3} / {:.3} / {:.3} m", a[0], a[1], a[2])
}
/// Bei einem schmalen Randstück kann erst die Unterteilung eine zulässige
/// Triangulation ergeben. Die zusätzlichen Punkte gehören nur ins Ansichtsbild.
/// Für den Rechenlauf vernetzt STRUCT weiterhin alle Bauteile gemeinsam.
fn darstellungsrand(ringe: &[Vec<Punkt>]) -> Result<crate::polygon::Rand, String> {
    if ringe.is_empty() || ringe.iter().any(|r| r.len() < 3) {
        return Err("Mindestens drei Punkte je geschlossenem Rand setzen".into());
    }
    crate::polygon::Rand::neu(ringe, &[], &[]).or_else(|e| {
        let id = "3D".to_owned();
        let ringe = std::collections::BTreeMap::from([(&id, ringe.to_vec())]);
        let mut geteilt = crate::polygon::gemeinsam(&ringe, &mut vec![], &[], None)?;
        geteilt.remove(&id).ok_or(e)
    })
}
impl Raum {
    pub(crate) fn teilstart(&mut self, id: &str) {
        self.solo = true;
        self.sicht.reset();
        self.filter.clear();
        self.einpassen();
        self.fokus = Some(id.into());
    }
    pub fn einpassen(&mut self) {
        self.fokus = None;
        self.blick.ziel = None;
        self.blick.zoom = 1.;
        self.blick.pan = Vec2::ZERO;
    }
    fn ohne_kontext(&self) -> bool {
        match self.modus {
            Modus::Last => !self.last_kontext,
            Modus::Karte => true,
            Modus::Koerper | Modus::Achsen => self.nur_system,
            _ => false,
        }
    }
    fn sichtbar(&self, t: &Körper, wahl: Option<&str>) -> bool {
        !(self.ohne_kontext() && matches!(t.rolle, Rolle::Nichttragend | Rolle::Ersetzt))
            && self.vergleichssicht(&t.id)
            && !self.sicht.aus.contains(&t.id)
            && (!self.solo || wahl == Some(t.id.as_str()))
            && (self.filter.is_empty() || t.geschoss == self.filter)
    }
    fn am_punkt(&self, p: Punkt, punkte: &[Punkt]) -> bool {
        (!self.solo && self.filter.is_empty() && self.sicht.aus.is_empty())
            || punkte.iter().any(|q| norm(minus(*q, p)) < 1e-6)
    }
    fn menue(&mut self, ui: &mut Ui, d: &Daten, wahl: Option<&str>) {
        let probe = d.p.bezug.beispiel;
        let r = d.ergebnis().is_some();
        let n = d.netz.is_some();
        ComboBox::from_id_salt("darstellung")
            .width(112.)
            .selected_text(self.modus.text())
            .height(425.)
            .show_ui(ui, |ui| {
                if !probe {
                    for m in [
                        Modus::Koerper,
                        Modus::Achsen,
                        Modus::Last,
                        Modus::Bewehrung,
                        Modus::Detail(Fach::Holz),
                        Modus::Detail(Fach::Stahl),
                        Modus::Detail(Fach::Grund),
                        Modus::Detail(Fach::Montage),
                    ] {
                        ui.selectable_value(&mut self.modus, m, m.text());
                    }
                    if !d.vorschau {
                        ui.selectable_value(&mut self.modus, Modus::Karte, "Prüfkarte");
                    }
                }
                ui.add_enabled_ui(n, |ui| {
                    ui.selectable_value(&mut self.modus, Modus::Netz, "FE-Netz");
                    if !probe && d.system.iteration.is_none() {
                        ui.selectable_value(&mut self.modus, Modus::Knoten, "FE-Knotenlasten");
                    }
                });
                if !d.formen.is_empty() {
                    ui.selectable_value(&mut self.modus, Modus::Eigen, "Eigenform");
                }
                if !r {
                    ui.weak("Ergebnisse nach Gesamtlauf");
                } else {
                    for (name, anz, f) in [
                        ("Verschiebung", 4, Modus::U as fn(usize) -> Modus),
                        ("Drehung", 3, Modus::Drehung),
                        ("Stab · lokal", 6, Modus::Stab),
                        ("Schale · lokal", 10, Modus::Schale),
                    ] {
                        ui.separator();
                        ui.strong(name);
                        for i in 0..anz {
                            let m = f(i);
                            ui.selectable_value(&mut self.modus, m, m.text());
                        }
                    }
                    if d.netz.is_some_and(|m|!m.schalen.is_empty()&&m.schalen.iter().all(|q|q.0.len()==3)){
                        let modus=Modus::Schale(10);
                        ui.selectable_value(&mut self.modus, modus, modus.text()).on_hover_text("Je Dreieck der höchste Betrag der drei Eckwerte, ohne Glättung am Anschluss.");
                        if d.ergebnis().is_some_and(|f| f.netzvergleich.is_some()){
                            ui.separator();
                            ui.strong("Netzvergleich");
                            for j in [11,12]{
                                let modus=Modus::Schale(j);
                                ui.selectable_value(&mut self.modus,modus,modus.text()).on_hover_text(schalen::quelle(j));
                            }
                        }
                        if d.ergebnis().is_some_and(|f| f.schubfeld.is_some()){
                            ui.separator();
                            ui.strong("Gleichgewicht · Schubkontrolle");
                            for j in [17,18,13,14,15,16]{
                                if j==16 && !d.system.innenrotation{continue}
                                let modus=Modus::Schale(j);
                                ui.selectable_value(&mut self.modus,modus,modus.text()).on_hover_text(schalen::quelle(j));
                            }
                        }
                    }
                    ui.selectable_value(&mut self.modus, Modus::Reaktion, "Lagerreaktionen");
                    if !probe && d.system.teile.iter().any(|t| t.bettung.is_some()) {
                        ui.separator();
                        ui.strong("Flächenbettung");
                        for m in [Modus::Sohldruck, Modus::Setzung] {
                            ui.selectable_value(&mut self.modus, m, m.text());
                        }
                    }
                }
            });
        ui.menu_button("Sicht", |ui| {
            ui.set_max_width(315.);
            ui.horizontal(|ui| {
                for (text, y, p) in [
                    ("Iso", -0.68, 0.54),
                    ("XY", 0., std::f32::consts::FRAC_PI_2),
                    ("XZ", 0., 0.),
                    ("YZ", -std::f32::consts::FRAC_PI_2, 0.),
                ] {
                    if ui.button(text).clicked() {
                        self.blick_gesetzt = true;
                        self.blick.yaw = y;
                        self.blick.pitch = p;
                        if let Some(id) = wahl.filter(|_| self.blick.ziel.is_some()) {
                            self.fokus = Some(id.to_owned());
                        } else {
                            self.einpassen();
                        }
                        ui.close_menu();
                    }
                }
            });
            if ui
                .button("Breitseite")
                .on_hover_text("Blick senkrecht zur Längsrichtung der Auswahl")
                .clicked()
            {
                if self.blick.breitseite(&self.szene.bildfeld(), wahl) {
                    self.blick_gesetzt = true;
                    self.einpassen();
                    self.fokus = wahl.map(str::to_owned);
                } else {
                    self.hinweis =
                        "Keine eindeutige Längsrichtung. Wähle eine Wand oder einen Träger.".into();
                }
                ui.close_menu();
            }
            if let Some(s) = d.stand.filter(|_| !probe && !d.vorschau) {
                let n = s.raumansichten.len();
                let text = if n == 0 {
                    "Ansicht merken …".into()
                } else {
                    format!("3D-Ansichten · {n} …")
                };
                if ui
                    .button(text)
                    .on_hover_text("Kamera, Schnitt und Fall im Entwurf speichern und aufrufen")
                    .clicked()
                {
                    self.ansichten.offen = true;
                    ui.close_menu();
                }
                if ui
                    .add_enabled(!self.entwurf.aktiv(), Button::new("Modellbild als PNG …"))
                    .on_hover_text("Lokales Bild mit Projekt, Stand und Fall sichern")
                    .clicked()
                {
                    self.ausgabe.wunsch = true;
                    ui.close_menu();
                }
            }
            if wahl.is_some() || !self.sicht.aus.is_empty() || self.sicht.glas.is_some() {
                ui.menu_button("Bauteile", |ui| {
                    if let Some(id) = wahl {
                        if ui.button("Auf Auswahl zoomen").clicked() {
                            self.fokus = Some(id.to_owned());
                            ui.close_menu()
                        }
                    }
                    self.sicht.objekt(ui, wahl);
                });
            }
            self.abstand_menue(ui, d);
            if self.szene.original_z.is_some() || self.abstand > 0. {
                if ui.button("Originalhöhen für Schnittbox").clicked() {
                    self.abstand = 0.;
                    self.einpassen();
                }
            } else if self.sicht.menue(ui, &self.szene, wahl) {
                self.einpassen()
            }
            ui.menu_button("Darstellung", |ui| {
                ui.set_max_width(305.);
                ui.checkbox(&mut self.namen, "Kennungen");
                if !probe && matches!(self.modus, Modus::Koerper | Modus::Achsen) {
                    ui.checkbox(&mut self.nur_system, "Nur Tragwerk und offene Teile");
                }
                if !probe
                    && !d.p.lokal()
                    && matches!(self.modus, Modus::Koerper | Modus::Achsen | Modus::Last)
                    && !self.ohne_kontext()
                {
                    ui.checkbox(&mut self.referenzen, "PLAN-Referenzen")
                        .on_hover_text(
                            "Maße, Licht, Luftauslässe, Bodenaufbau und Treppen als Orientierung",
                        );
                }
                if let Some(renderer) = gpu::config(ui.ctx()) {
                    if ui.checkbox(&mut self.cpu, "CPU-Rasterung").changed() {
                        self.bild = None;
                        self.gpu = None;
                    }
                    ui.weak(&renderer.name);
                } else {
                    ui.weak("CPU · PLAN-Rasterung");
                }
                ui.checkbox(&mut self.achsen, "Lokale Achsen");
                ui.checkbox(&mut self.ohne_lager, "Lager ausblenden").on_hover_text("Dreiecke kennzeichnen Punktlager. Kleine Punkte zeigen Knoten aus Linienlagern und Flächenbettung. In der Reaktionsansicht bleiben die Lager sichtbar.");
                ui.separator();
                ui.label(
                    "Ziehen dreht · Rad zoomt\nUmschalt + Ziehen verschiebt\nDoppelklick passt ein",
                );
            });
            if matches!(self.modus, Modus::Last | Modus::Knoten | Modus::Reaktion) {
                ui.menu_button("Pfeile", |ui| {
                    let mut werte = !self.ohne_lastwerte;
                    ui.checkbox(&mut werte, "Beträge an Pfeilen").on_hover_text(
                        "Beträge der Vektoren · Richtung am Pfeil, Komponenten im Detail",
                    );
                    self.ohne_lastwerte = !werte;
                    ui.checkbox(&mut self.vorn, "Pfeile im Vordergrund");
                    if !self.vorn {
                        if self.pfeilfaktor <= 0. {
                            self.pfeilfaktor = 1.
                        }
                        ui.add(
                            DragValue::new(&mut self.pfeilfaktor)
                                .prefix("Pfeillänge × ")
                                .range(0.1..=4.)
                                .speed(0.02),
                        );
                    }
                });
            }
            if !probe {
                let mut levels: Vec<_> = d
                    .system
                    .teile
                    .iter()
                    .map(|t| t.geschoss.as_str())
                    .filter(|v| !v.is_empty())
                    .collect();
                levels.sort();
                levels.dedup();
                ComboBox::from_id_salt("3d-ebene")
                    .selected_text(if self.filter.is_empty() {
                        "Alle Geschosse"
                    } else {
                        &self.filter
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.filter, String::new(), "Alle Geschosse");
                        for level in levels {
                            ui.selectable_value(&mut self.filter, level.to_owned(), level);
                        }
                    });
            }
            let mut aktiv = self.schnitt.is_some();
            if ui.checkbox(&mut aktiv, "Schnittebene").changed() {
                self.schnitt = aktiv.then_some((
                    2,
                    self.szene.original_z.unwrap_or(self.szene.mitte[2]),
                    false,
                ));
            }
            if r && self.modus.result() {
                ui.menu_button("Ergebnisbild", |ui| {
                    if matches!(self.modus, Modus::Stab(_)) {
                        if !probe {
                            ui.checkbox(&mut self.enden, "Nur Endordinaten");
                        }
                        ui.horizontal(|ui| {
                            ui.label("Diagrammhöhe");
                            if self.diagramm <= 0. {
                                self.diagramm = 1.;
                            }
                            ui.add(
                                DragValue::new(&mut self.diagramm)
                                    .speed(0.02)
                                    .range(0.05..=10.)
                                    .suffix(" ×"),
                            );
                        });
                    }
                    if self.huelle.aktiv.is_some() {
                        ui.small("Hüllen zeigen einzelne Werte auf dem unverformten Netz.");
                        return;
                    }
                    if !probe
                        && matches!(self.modus, Modus::U(_))
                        && d.netz
                            .is_some_and(|m| !m.staebe.is_empty() && m.iteration.is_none())
                    {
                        ui.checkbox(&mut self.nur_knoten, "Nur FE-Knoten")
                            .on_hover_text(
                                "Feldwege zwischen den Knoten bei linearen Stäben ausblenden",
                            );
                    }
                    if !matches!(self.modus, Modus::U(_)) {
                        ui.checkbox(&mut self.form, "Verformt");
                    }
                    ui.horizontal(|ui| {
                        ui.label("Überhöhung");
                        ui.add(DragValue::new(&mut self.faktor).range(0.0..=1e6).speed(0.1));
                        if ui.button("Auto").clicked() {
                            self.faktor = 0.;
                        }
                    });
                });
            }
            if ui.button("Alle zeigen").clicked() {
                self.abstand = 0.;
                self.sicht.reset();
                self.nur_system = false;
                if self.modus == Modus::Last {
                    self.last_kontext = true;
                }
                self.filter.clear();
                self.schnitt = None;
                self.solo = false;
                self.einpassen();
                ui.close_menu();
            }
        });
        if ui
            .add_enabled(
                wahl.is_some() || self.solo,
                SelectableLabel::new(self.solo, "Isolieren"),
            )
            .clicked()
        {
            self.solo = !self.solo;
            if self.solo {
                self.sicht.reset();
            }
            self.einpassen();
        }
        if ui.button("Einpassen").clicked() {
            self.einpassen();
        }
        if !probe && !d.vorschau {
            self.entwurf.menue(ui);
        }
    }
    pub fn zeigen(
        &mut self,
        ui: &mut Ui,
        mut d: Daten,
        wahl: &mut Option<String>,
        key: &str,
        seite: usize,
    ) {
        let probe = d.p.bezug.beispiel;
        let r = d.ergebnis().is_some();
        if self.stand != key {
            self.sicht.reset();
            self.huelle = Default::default();
            self.fallfilter.clear();
            self.spitzen.loeschen();
            self.messung = Default::default();
            self.karte.verwerfen();
            self.sprung = false;
            self.hinweis.clear();
            self.auswahl = None;
            self.kantenblick = None;
            self.stand = key.into();
        }
        if self.seite != Some(seite) || seite == 3 && d.netz.is_some() && !self.mit_netz {
            self.seite = Some(seite);
            self.modus = match seite {
                5 if d.stand.is_some_and(|s| !s.stuetzen.is_empty()) => Modus::Bewehrung,
                33 if d.stand.is_some_and(|s| s.betontraeger.is_some()) => Modus::Bewehrung,
                19 if d.stand.is_some_and(|s| s.betonwand.is_some()) => Modus::Bewehrung,
                34 => Modus::Bewehrung,
                40 if r => Modus::Setzung,
                39 if r => {
                    self.karte.verwerfen();
                    self.karte.fach = 39;
                    Modus::Karte
                }
                7 | 11 | 15 | 20 | 23 | 27 | 31 | 35 => Modus::Detail(Fach::Holz),
                6 | 12 | 14 | 16 | 17 | 22 | 26 | 29 | 30 => Modus::Detail(Fach::Stahl),
                9 | 24 | 28 | 32 => Modus::Detail(Fach::Grund),
                36 => Modus::Detail(Fach::Montage),
                2 => {
                    self.raumkarte = d.system.raumlasten.as_ref().is_some_and(|b| {
                        b.raeume
                            .iter()
                            .any(|r| !r.ausgenommen && !r.traeger.is_empty())
                    }) && !self.lastvorschau;
                    Modus::Last
                }
                3 if d.netz.is_some() => Modus::Netz,
                4 if r => Modus::U(0),
                _ if probe => Modus::Netz,
                _ => Modus::Koerper,
            };
        }
        if self.eigen.aktualisieren(&d, seite) {
            self.modus = Modus::Eigen
        }
        let mut fehlend = None;
        if self.modus == Modus::Eigen && (d.formen.is_empty() || d.netz.is_none()) {
            fehlend =
                Some("Zuerst Eigenformen unter Netz und Lauf, Knicken oder Erdbeben berechnen.");
            self.modus = if d.netz.is_some() {
                Modus::Netz
            } else {
                Modus::Koerper
            };
        }
        self.mit_netz = d.netz.is_some();
        if self.modus == Modus::Knoten && d.system.iteration.is_some()
            || self.modus.result() && !r
            || matches!(
                self.modus,
                Modus::Netz | Modus::Knoten | Modus::Qualitaet(_)
            ) && d.netz.is_none()
        {
            self.modus = if d.netz.is_some() {
                Modus::Netz
            } else {
                Modus::Koerper
            };
            fehlend = Some("Kein aktueller Lauf für diese Ansicht.");
        }
        if wahl.is_none() {
            self.solo = false;
        }
        if !self.filter.is_empty() && !d.system.teile.iter().any(|t| t.geschoss == self.filter) {
            self.filter.clear();
        }
        if d.vorschau {
            self.entwurf.abbrechen();
            self.modus = if self.lastvorschau && seite == 2 {
                Modus::Last
            } else if self.systemvorschau && seite == 0 {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(TEAL, "Tragwerksvorschlag");
                    ui.selectable_value(&mut self.modus, Modus::Koerper, "Bauteile");
                    ui.selectable_value(&mut self.modus, Modus::Achsen, "Achsen");
                    if d.netz.is_some() {
                        ui.selectable_value(&mut self.modus, Modus::Netz, "Netz");
                        ui.selectable_value(&mut self.modus, Modus::Knoten, "Lager");
                        ui.selectable_value(&mut self.modus, Modus::Last, "Lasten");
                    }
                });
                match self.modus {
                    Modus::Achsen => Modus::Achsen,
                    Modus::Netz | Modus::Knoten | Modus::Last if d.netz.is_some() => self.modus,
                    _ => Modus::Koerper,
                }
            } else {
                Modus::Koerper
            };
        }
        if self.werkvorschau {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(WARNUNG, "Rohteilvorschau · noch nicht im Entwurf");
                ui.label(txt("Esc verwirft die Vorschau"));
                if self.gross && ui.button("Zur Übernahme").clicked() {
                    self.gross = false;
                }
            });
        }
        let alt = self.modus;
        let mut fall = String::new();
        let mut index = d.fall;
        if !d.vorschau && !probe {
            self.lesezeichen(ui, &d, key, wahl, &mut index);
        }
        ui.horizontal_wrapped(|ui| {
            self.menue(ui, &d, wahl.as_deref());
            if let Modus::Detail(f) = self.modus {
                self.details.menue(ui, &d, f)
            }
            if self.entwurf.aktiv() {
                self.modus = Modus::Achsen;
                self.schnitt = None;
                self.sicht.glas = None;
                self.sicht.box3d = None;
            }
            if self.modus == Modus::Karte && !d.vorschau && !probe {
                self.karte.aktualisieren(&d, key, seite);
                if std::mem::take(&mut self.karte.start) {
                    if let Err(e) = self.karte.laden(&d, key) {
                        self.karte.fehler(e)
                    }
                }
                if wahl.is_some() {
                    self.karte.ausserhalb = None;
                }
                if self.karte.wandwahl().is_none() {
                    self.karte.menue(ui, &d, key, wahl.as_deref());
                }
                self.karte.wandwerte(ui);
                if let Some((i, _)) = self.karte.wandwahl() {
                    if ui
                        .button("Zum Abschnitt")
                        .on_hover_text("Wandabschnitt in der Bemessung öffnen")
                        .clicked()
                    {
                        self.karte.sprung = Some((self.karte.fach, Some(i)));
                    }
                }
                if let Some(id) = self.karte.auswahl.take() {
                    self.filter.clear();
                    self.sicht.reset();
                    self.schnitt = None;
                    self.solo = false;
                    self.fokus = Some(id.clone());
                    self.hinweis = self.karte.info(&id).1;
                    if self.karte.zusatz(&id) {
                        self.karte.ausserhalb = Some(id);
                        *wahl = None;
                    } else {
                        *wahl = Some(id);
                        self.karte.ausserhalb = None;
                    }
                }
                if let Some(i) = self.karte.fall.take() {
                    index = i;
                    self.modus = Modus::U(0);
                    self.sicht.reset();
                    self.solo = false;
                    self.filter.clear();
                    self.schnitt = None;
                    self.fokus = wahl.clone();
                }
            }
            if self.modus == Modus::Eigen {
                self.eigen.menue(ui, &d);
            }
            if self.modus == Modus::Bewehrung && !d.vorschau && !probe {
                self.korb.menue(ui, &d, key);
            }
            self.unterschiede(ui, &d, wahl);
            self.huellmenue(ui, &d);
            if self.modus == Modus::Last {
                if self.raumkarte
                    || d.system
                        .teile
                        .iter()
                        .any(|t| matches!(t.rolle, Rolle::Nichttragend | Rolle::Ersetzt))
                {
                    if ui
                        .selectable_label(self.last_kontext, "Kontext")
                        .on_hover_text(if self.raumkarte {
                            "Die übrige Konstruktion rund um die belegten Platten zeigen"
                        } else {
                            "Nichttragende und ersetzte Bauteile im Lastbild zeigen"
                        })
                        .clicked()
                    {
                        self.last_kontext = !self.last_kontext;
                    }
                }
                if d.system
                    .raumlasten
                    .as_ref()
                    .is_some_and(|b| !b.raeume.is_empty())
                {
                    ui.toggle_value(&mut self.raumkarte, "Räume").on_hover_text(
                        "Zuordnung zu den tragenden Platten statt eines Lastfalls zeigen",
                    );
                } else {
                    self.raumkarte = false;
                }
                let faelle = d.system.faelle();
                if !self.raumkarte && faelle.is_empty() {
                    ui.small("Keine Lastfälle");
                } else if !self.raumkarte {
                    self.basisfall = self.basisfall.min(faelle.len() - 1);
                    fall = fallwahl(ui, &faelle, &mut self.basisfall, &mut self.fallfilter, &[]);
                }
            } else if (self.modus.result() || self.modus == Modus::Knoten)
                && !probe
                && self.huelle.aktiv.is_none()
            {
                if let Some(m) = d.netz {
                    if !m.faelle.is_empty() {
                        fall = fallwahl(ui, &m.faelle, &mut index, &mut self.fallfilter, &m.design);
                    }
                }
            }
            if !probe {
                self.netzmenue(ui, &d, wahl);
            }
            self.originalhoehe(&d);
            if self.abstand > 0. {
                if ui
                    .button(format!("+ {:.2} m · Zusammen", self.abstand))
                    .on_hover_text(
                        "Grafischer Geschossabstand · für tatsächliche Höhen hier klicken",
                    )
                    .clicked()
                {
                    self.abstand = 0.;
                    self.einpassen();
                }
            }
            if !probe {
                self.wertewahl(ui, wahl.as_deref());
            }
            if self.modus.result() && !probe && d.lauf.is_some() && self.huelle.aktiv.is_none() {
                self.extrem(ui, &d, wahl, &mut index);
                self.messmenue(ui, &d, &mut index);
                if let Some(name) = d.netz.and_then(|m| m.faelle.get(index)) {
                    fall = name.clone();
                }
            }
            if d.vorschau {
                ui.colored_label(TEAL, "Vorschau · nicht übernommen");
            }
        });
        self.schieben = false;
        if let Some((j, v, rev)) = &mut self.schnitt {
            let z = &self.szene;
            ui.horizontal_wrapped(|ui| {
                ui.label("Schnitt");
                for (i, n) in ["X", "Y", "Z"].iter().enumerate() {
                    if ui.selectable_value(j, i, *n).changed() {
                        *v = z.mitte[i]
                    }
                }
                let radius = z.mass.max(0.5) * 0.51;
                let mittel = z.mitte[*j];
                let slider = ui.add(
                    Slider::new(v, mittel - radius..=mittel + radius)
                        .suffix(" m")
                        .clamping(SliderClamping::Edits)
                        .max_decimals(4),
                );
                self.schieben = slider.dragged();
                if slider.changed() {
                    self.bild = None;
                }
                ui.checkbox(rev, "Gegenseite");
            });
        }
        self.fall = index;
        d.fall = index;
        if self.entwurf.aktiv() {
            self.auftrag = self.entwurf.leiste(ui, d.system, wahl.as_deref());
        }
        let mark = if self.solo { wahl.as_deref() } else { None };
        let mut code = format!(
            "{key}|{:?}|{}|{}|{}|{:?}|{:?}|{:?}|{:?}|{}|{}|{}|{}|{}|{}",
            self.modus,
            d.netz.is_some(),
            r,
            d.vorschau,
            mark,
            self.filter,
            (self.schieben, self.schnitt.filter(|_| !self.schieben)),
            fall,
            index,
            self.achsen,
            self.ohne_lager,
            self.faktor,
            self.form,
            self.entwurf.aktiv()
        );
        if self.entwurf.aktiv() {
            code.push_str(&format!(
                "|{}|{}|{}|{}|{:?}",
                self.entwurf.ebene,
                self.entwurf.h,
                self.entwurf.raster,
                self.entwurf.am_teil,
                self.entwurf.bezug
            ));
            if let Some(l) = &self.entwurf.vorschau {
                code.push_str(&format!("|{l:?}"));
            }
        }
        if matches!(self.modus, Modus::Bewehrung | Modus::Detail(_)) {
            code.push_str(&self.details.aenderung(&d, key));
        }
        if let Some(s) = d.stand.filter(|_| self.modus == Modus::Bewehrung) {
            code.push_str(&self.korb.code(s));
        }
        if matches!(self.modus, Modus::Sohldruck | Modus::Setzung) {
            if let Some(s) = d.stand {
                code.push_str(&crate::system::hash(&s.sohllinien));
            }
        }
        if self.modus == Modus::Karte {
            code.push_str(&format!(
                "|{}:{}:{:?}",
                self.karte.fach,
                self.karte.version,
                self.karte.wandwahl()
            ));
        }
        if self.modus == Modus::Eigen {
            code.push_str(&self.eigen.code(&d));
        }
        if self.modus == Modus::Netz {
            code.push_str(&format!(
                "|{}|{}|{:?}",
                self.knotennamen,
                self.weg_lager,
                wahl.as_ref().filter(|_| self.weg_lager)
            ));
        }
        if matches!(self.modus, Modus::U(_)) {
            code.push_str(&format!("|{}", self.nur_knoten));
        }
        if matches!(self.modus, Modus::Stab(_)) {
            code.push_str(&format!("|{}|{}", self.enden, self.diagramm));
        }
        if self.modus == Modus::Reaktion {
            code.push_str(&format!("|{}", self.spitzen.reaktion));
        }
        if matches!(self.modus, Modus::Last | Modus::Knoten | Modus::Reaktion) {
            code.push_str(&format!(
                "|{}|{}|{}",
                self.vorn, self.pfeilfaktor, self.raumkarte
            ));
        }
        code.push_str(&format!(
            "|{:?}|{:?}|{}|{}",
            self.sicht.aus,
            self.sicht.box3d,
            self.referenzen,
            self.ohne_kontext()
        ));
        code.push_str(&format!("|{}|{:?}", self.abstand, self.huelle.aktiv));
        if let Some(Ziel::Anschlussraum(i)) = self.auswahl {
            if self.kantenblick.as_ref().is_some_and(|e| {
                !r || d.vorschau
                    || d.netz.and_then(|m| m.faelle.get(index)) != Some(&e.fall)
                    || d.system
                        .schnitte
                        .as_ref()
                        .and_then(|p| p.ebenen.get(i))
                        .is_none_or(|z| z.name != e.raum)
            }) {
                self.kantenblick = None;
            }
            code.push_str(&format!(
                "|Anschlussraum {i} {wahl:?} {:?}",
                self.kantenblick
            ));
        } else {
            self.kantenblick = None;
        }
        code.push_str(&self.vergleichscode());
        if self.tragweg.as_ref().is_some_and(|q| {
            d.vorschau
                || q.fall.is_some_and(|f| f != index)
                || q.key != key
                || q.page != seite
                || Some(q.teil.as_str()) != wahl.as_deref()
                || self.modus != Modus::Netz
        }) {
            self.tragweg = None;
        }
        if let Some(a) = &self.tragweg {
            code.push_str(&format!("|Tragweg {} {:?}", a.titel, a.fall));
            let weg = ui
                .horizontal_wrapped(|ui| {
                    ui.label(&a.titel);
                    ui.button("Markierung lösen").clicked()
                })
                .inner;
            if weg {
                self.tragweg = None;
            }
        }
        if self.key != code {
            if !self.sprung {
                self.spitzen.pin = None;
            }
            if !self.key.is_empty() {
                self.hinweis.clear();
            }
            if self.modus != alt {
                self.auswahl = None;
                self.kantenblick = None;
            }
            self.szene = Szene::neu(self, &d, wahl.as_deref(), &fall);
            if !self.blick_gesetzt
                && !self.szene.obj.is_empty()
                && !d.vorschau
                && !probe
                && !self.entwurf.aktiv()
            {
                self.blick.startwinkel(&self.szene.bildfeld());
                self.blick_gesetzt = true;
            }
            if self.modus.result() {
                ui.ctx().request_repaint();
            }
            self.sichtindex.take();
            self.key = code;
            self.gpu = None;
            self.bild = None;
        }
        if let Some(meldung) = fehlend {
            self.hinweis = meldung.into();
        }
        if std::mem::take(&mut self.sprung) {
            self.sprungtext(&d);
            ui.ctx().request_repaint();
        }
        if self.huelle.aktiv.is_none() {
            self.messwert(&d, wahl.as_deref());
        }
        let h = ui.available_height();
        let height = if self.gross && !probe {
            (h - 48.).max(95.)
        } else if probe {
            {
                let r = ui.ctx().screen_rect();
                (r.height() - if r.width() < 960. { 450. } else { 405. })
                    .clamp(128., (r.height() * 0.43).max(190.))
            }
        } else {
            let max = (h - 142.).max(110.);
            if self.hoehe == 0. {
                (h * 0.43).clamp(110., max.min(440.))
            } else {
                self.hoehe.clamp(110., max)
            }
        };
        let erster_start = !probe
            && d.p.lokal()
            && d.system.teile.is_empty()
            && !d.vorschau
            && matches!(self.modus, Modus::Koerper | Modus::Achsen);
        self.zeichnen(ui, wahl, height, d.vorschau || probe, erster_start);
        self.bilddaten(&d, key, &fall, wahl.as_deref());
        let (rect, handle) = ui.allocate_exact_size(vec2(ui.available_width(), 6.), Sense::drag());
        if !self.gross && !probe {
            let handle = handle.on_hover_cursor(CursorIcon::ResizeVertical);
            if handle.dragged() {
                self.hoehe = (height + handle.drag_delta().y).max(110.);
            }
            ui.painter().line_segment(
                [rect.center() - vec2(23., 0.), rect.center() + vec2(23., 0.)],
                Stroke::new(2_f32, SUB),
            );
        }
        ui.horizontal(|ui| {
            if !self.anzeige.is_empty() {
                ui.small(&self.anzeige)
                    .on_hover_text("Aktiver 3D-Renderer · Wechsel unter Sicht");
            }
            if !self.szene.offen.is_empty() {
                ui.menu_button(format!("{} offen", self.szene.offen.len()), |ui| {
                    ScrollArea::vertical().max_height(280.).show(ui, |ui| {
                        for n in &self.szene.offen {
                            ui.label(n);
                        }
                    });
                });
            }
            if self.szene.referenzen > 0 {
                let t = format!("{} Referenzen", self.szene.referenzen);
                if ui
                    .selectable_label(self.referenzen, t)
                    .on_hover_text("PLAN-Referenzen zur Orientierung ein- oder ausblenden")
                    .clicked()
                {
                    self.referenzen = !self.referenzen;
                }
            }
            if self.sicht.aktiv()
                || self.schnitt.is_some()
                || self.solo
                || !self.filter.is_empty()
                || self.nur_system
            {
                if self.schnitt.is_some() && ui.button("Schnitt aus").clicked() {
                    self.schnitt = None;
                }
                if (self.sicht.aktiv() || self.solo || !self.filter.is_empty() || self.nur_system)
                    && ui.button("Filter lösen").clicked()
                {
                    self.sicht.reset();
                    self.nur_system = false;
                    self.schnitt = None;
                    self.filter.clear();
                    self.solo = false;
                    self.einpassen();
                }
            }
            let art = match self.modus {
                Modus::Bewehrung => "Bewehrung · Detail mit Klick",
                Modus::Detail(_) => "Bauteil oder Detail anklicken · Entwurfsstand",
                Modus::Karte => "Bemessung am Bauteil",
                Modus::Eigen => "Eigenform · relativ · Grau zeigt die Ausgangslage",
                Modus::Stab(_) if self.szene.stationen > 0 => "Stationen · positives x-Ufer",
                Modus::Stab(_) => "Endwerte A/B · positives x-Ufer",
                Modus::Schale(j) => schalen::quelle(j),
                Modus::Knoten => "FE-Lastvektoren vor Kondensation",
                Modus::U(_) if self.szene.biegelinien > 0 => {
                    "Knoten und Stabfelder · Grau zeigt die Ausgangslage"
                }
                Modus::U(_) | Modus::Drehung(_) => "Knotenwerte",
                Modus::Last => "Richtung und Angriff · F rot, M orange",
                Modus::Reaktion => "R grün · M orange",
                Modus::Sohldruck => "Druck positiv · Knotenreaktion / Nettofläche",
                Modus::Setzung => "Nach unten positiv · Knoten der Bettung",
                Modus::Netz => "FE-Knoten · Starrarme orange",
                Modus::Qualitaet(_) => "Netzqualität · Elementgeometrie",
                Modus::Koerper | Modus::Achsen => "Ziehen dreht · Rad zoomt · Umschalt verschiebt",
            };
            let mut text = self
                .szene
                .lastinfo
                .clone()
                .unwrap_or_else(|| art.to_string());
            if self.modus == Modus::Karte {
                text = self.karte.text();
            }
            if self.modus == Modus::Bewehrung {
                text = self.szene.bewehrungstext();
            }
            if let Some([a, b]) = self.szene.bereich {
                text.push_str(&format!(" · Gesamt {:.4} … {:.4}", a, b));
            }
            if self.szene.faktor > 0. {
                text.push_str(&format!(" · u × {:.2}", self.szene.faktor));
            }
            if !self.hinweis.is_empty() {
                text = self.hinweis.clone();
            }
            ui.add(Label::new(txt(text.replace('\n', " · "))).truncate())
                .on_hover_text(text);
        });
    }
}
fn fallwahl(
    ui: &mut Ui,
    namen: &[String],
    index: &mut usize,
    filter: &mut String,
    gruppen: &[crate::norm::Fall],
) -> String {
    *index = (*index).min(namen.len() - 1);
    let beschreibung = |n: &str| {
        gruppen
            .iter()
            .find(|f| f.case == n)
            .map_or_else(|| n.to_owned(), |f| format!("{} · {}", f.kind, f.text()))
    };
    if ui.available_width() < 92. {
        ui.end_row();
    }
    let response = ComboBox::from_id_salt("3d-fall")
        .width((ui.available_width() - 12.).clamp(72., 144.))
        .truncate()
        .height(360.)
        .selected_text(&namen[*index])
        .show_ui(ui, |ui| {
            ui.set_max_width(360.);
            if namen.len() > 5 || !filter.is_empty() {
                ui.horizontal(|ui| {
                    ui.add(
                        TextEdit::singleline(filter)
                            .desired_width(168.)
                            .hint_text("Fall oder Gruppe"),
                    );
                    if ui
                        .small_button("×")
                        .on_hover_text("Filter löschen")
                        .clicked()
                    {
                        filter.clear()
                    }
                });
            }
            let q = filter.trim().to_lowercase();
            let art = gruppen
                .iter()
                .map(|f| (f.case.as_str(), f))
                .collect::<std::collections::BTreeMap<_, _>>();
            let mut anzahl = 0;
            for (i, n) in namen.iter().enumerate() {
                let zusatz = art.get(n.as_str());
                let name = zusatz.map_or_else(|| n.clone(), |f| format!("{n} · {}", f.kind));
                if !q.is_empty() && !name.to_lowercase().contains(&q) {
                    continue;
                }
                anzahl += 1;
                let r = ui.selectable_value(index, i, name);
                if r.clicked() {
                    filter.clear();
                    ui.close_menu()
                }
                if let Some(f) = zusatz {
                    r.on_hover_text(f.text());
                }
            }
            if anzahl == 0 {
                ui.weak("Kein passender Fall");
            }
        });
    response
        .response
        .on_hover_text(beschreibung(&namen[*index]));
    namen[*index].clone()
}

impl Raum {
    pub fn basisfall(&mut self, index: usize) {
        self.basisfall = index
    }
    pub fn fachziel(&mut self) -> Option<(usize, Option<usize>)> {
        self.karte.sprung.take()
    }
    pub fn startmodus(&mut self, modus: Modus, seite: usize) {
        self.karte.start = modus == Modus::Karte;
        self.modus = modus;
        self.mit_netz = matches!(modus, Modus::Netz | Modus::Knoten | Modus::Qualitaet(_));
        self.seite = Some(seite);
    }
    pub fn start(gross: bool) -> Self {
        Self {
            gross,
            ..Self::default()
        }
    }
    pub fn auswahl_binden(&mut self, s: &System, p: &Plan) {
        self.stand = s.stand(p);
        self.hinweis.clear();
    }
    pub fn auswahl_pruefen(&mut self, s: &System, p: &Plan) {
        if self.auswahl.is_some() && s.stand(p) != self.stand {
            self.auswahl = None;
        }
    }
    pub fn geaendert(&mut self, modus: Modus, seite: usize, s: &System) {
        if modus == Modus::Last {
            self.basisfall = s
                .faelle()
                .iter()
                .position(|q| s.lasten.last().is_some_and(|l| &l.fall == q))
                .unwrap_or_default();
        }
        self.modus = modus;
        self.seite = Some(seite);
        self.aus = false;
        self.filter.clear();
        self.solo = false;
        self.schnitt = None;
        self.einpassen();
    }
}
pub use eingabe::koordinaten;
pub(crate) use eingabe::lagereditor;
