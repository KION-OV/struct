//! STRUCT-Arbeitsplatz nach PLAN UX-03 und UX-06.
use super::*;
use crate::{bilanz::Rolle, system::Körper};
// Die Suche erstellt und verwendet die Kennungen im selben Bild.
const MESSLINIEN: usize = 1_000_000;
const AUFLAGERFLAECHEN: usize = 2_000_000;
const ANSCHLUSSRÄUME: usize = 3_000_000;
#[derive(Default)]
pub(super) struct Rahmen {
    pub agent: bool,
    pub zu: bool,
    pub ganz: bool,
    pub fokus: bool,
    pub vorschau: bool,
    pub system: bool,
    pub filter: String,
    pub letzter: Option<Id>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Werkzeug {
    Grundriss,
    Liste,
    Raumansicht,
    Stab,
    Flaeche,
    Bauteil,
    Lager,
    Last,
    Netz,
    Ergebnis,
    Agent,
    Eigenschaften,
    Einpassen,
    Nachweis,
}
use Werkzeug::*;
impl Werkzeug {
    pub fn name(self) -> &'static str {
        match self {
            Raumansicht => "3D · Raumansicht",
            Grundriss => "Grundriss",
            Liste => "Objektliste",
            Stab => "Stab anlegen",
            Flaeche => "Fläche anlegen",
            Bauteil => "Bauteile",
            Lager => "Anschlüsse und Lager",
            Last => "Lastmanager",
            Netz => "Netz und Lauf",
            Ergebnis => "Ergebnis",
            Agent => "KI-Agent",
            Eigenschaften => "Eigenschaften",
            Einpassen => "Einpassen",
            Nachweis => "Bemessung",
        }
    }
    fn taste(self) -> Option<Key> {
        match self {
            Raumansicht => Some(Key::D),
            Grundriss => Some(Key::G),
            Liste => Some(Key::O),
            Stab => Some(Key::S),
            Flaeche => Some(Key::F),
            Bauteil => Some(Key::B),
            Lager => Some(Key::L),
            Last => Some(Key::Q),
            Netz => Some(Key::N),
            Ergebnis => Some(Key::E),
            Einpassen => Some(Key::Z),
            _ => None,
        }
    }
    fn seite(self) -> Option<usize> {
        [Bauteil, Lager, Last, Netz, Ergebnis]
            .iter()
            .position(|x| *x == self)
    }
    fn icon(self, p: &Painter, c: Pos2, color: Color32) {
        let stroke = Stroke::new(1.7_f32, color);
        let at = |x, y| c + vec2(x, y);
        let line = |x, y, u, v| {
            p.line_segment([at(x, y), at(u, v)], stroke);
        };
        match self {
            Grundriss => {
                p.rect_stroke(
                    Rect::from_center_size(c, vec2(16., 16.)),
                    1,
                    stroke,
                    StrokeKind::Inside,
                );
                line(-1., -7., -1., 2.);
                line(-1., 2., 7., 2.);
            }
            Stab => {
                line(-6., 6., 6., -6.);
                for k in [-6., 6.] {
                    p.circle_filled(at(k, -k), 2.7, color);
                }
            }
            Flaeche => {
                p.add(Shape::closed_line(
                    vec![at(-8., 3.), at(-4., -7.), at(8., -3.), at(4., 7.)],
                    stroke,
                ));
                line(-8., 3., 8., -3.);
            }
            Bauteil => {
                for y in [-7., 7.] {
                    line(-6., y, 6., y)
                }
                line(0., -7., 0., 7.);
            }
            Lager => {
                line(-7., 5., 0., -6.);
                line(7., 5., 0., -6.);
                line(-9., 5., 9., 5.);
                for x in [-6., 0., 6.] {
                    line(x, 5., x - 2., 8.)
                }
            }
            Last => {
                line(-9., 7., 9., 7.);
                for x in [-6., 0., 6.] {
                    line(x, -7., x, 3.);
                    line(x, 3., x - 2., 0.);
                    line(x, 3., x + 2., 0.)
                }
            }
            Netz => {
                for x in [-7., 0., 7.] {
                    line(x, -7., x, 7.);
                    line(-7., x, 7., x)
                }
                line(-7., 7., 7., -7.);
            }
            Ergebnis => {
                line(-9., -5., 9., -5.);
                p.add(Shape::line(
                    (-8..=8)
                        .map(|x| at(x as f32, 6. - (x * x) as f32 / 6.))
                        .collect(),
                    stroke,
                ));
            }
            Nachweis => {
                p.circle_stroke(c, 8., stroke);
                line(-4., 0., -1., 3.);
                line(-1., 3., 4., -3.);
            }
            Einpassen => {
                for a in [-8., 8.] {
                    for b in [-8., 8.] {
                        line(a, b, a / 2., b);
                        line(a, b, a, b / 2.);
                    }
                }
            }
            _ => {
                for y in [-6., 0., 6.] {
                    line(-8., y, -6., y);
                    line(-3., y, 8., y)
                }
            }
        }
    }
}
const TOOLS: [Werkzeug; 14] = [
    Grundriss,
    Liste,
    Einpassen,
    Stab,
    Flaeche,
    Bauteil,
    Lager,
    Last,
    Netz,
    Ergebnis,
    Nachweis,
    Eigenschaften,
    Agent,
    Raumansicht,
];
impl App {
    pub(super) fn arbeitsplatz(&self) -> bool {
        matches!(self.seite, Seite::Arbeit | Seite::Modell)
    }
    pub(super) fn modus(&self, c: &Context) -> Menu {
        let w = c.screen_rect().width();
        if self.arbeitsplatz() && self.menu == Menu::Auto && w >= 960. {
            Menu::Symbole
        } else {
            self.menu.actual(w, false)
        }
    }
    fn spalte(&self, c: &Context) -> f32 {
        let w = c.screen_rect().width();
        let nav = self.modus(c).width();
        let rechts = if self.rahmen.zu || self.schmal {
            0.
        } else {
            340.
        };
        if w - nav < 860. {
            0.
        } else if w - nav - 184. - rechts < w * 0.5 {
            54.
        } else {
            184.
        }
    }
    fn erlaubt(&self, w: Werkzeug) -> bool {
        !self.plan.bezug.beispiel
            || matches!(
                w,
                Grundriss | Liste | Einpassen | Bauteil | Agent | Eigenschaften
            )
    }
    fn aktiv(&self, w: Werkzeug) -> bool {
        if self.raum.gross {
            return w == Raumansicht;
        }
        if self.seite == Seite::Modell {
            if self.ansicht.raum {
                w == Raumansicht
            } else if self.ansicht.liste {
                w == Liste
            } else {
                w == Grundriss
            }
        } else if self.plan.bezug.beispiel {
            w == Bauteil
        } else {
            w.seite() == Some(self.platz.seite()) || w == Nachweis && self.platz.seite() >= 5
        }
    }
    pub(super) fn einpassen(&mut self) {
        self.ansicht.zoom = 1.;
        self.ansicht.verschiebung = Vec2::ZERO;
    }
    pub(super) fn werkzeug(&mut self, w: Werkzeug) {
        if !self.erlaubt(w) {
            return;
        }
        match w {
            Raumansicht => {
                if !self.arbeitsplatz() {
                    self.weg(Seite::Arbeit);
                }
                self.raum.gross = true;
                self.details = false;
            }
            Einpassen
                if self.raum.gross
                    || self.seite == Seite::Arbeit
                        && !self.plan.bezug.beispiel
                        && !self.raum.aus =>
            {
                self.raum.einpassen()
            }
            Eigenschaften | Agent => {
                self.rahmen.zu = false;
                self.rahmen.agent = w == Agent;
                self.rahmen.fokus = w == Agent;
                self.details = self.schmal;
                if w == Eigenschaften {
                    self.rahmen.vorschau = false;
                }
            }
            Grundriss | Liste | Einpassen => {
                self.weg(Seite::Modell);
                self.ansicht.raum = false;
                self.ansicht.liste = w == Liste;
                if w == Einpassen {
                    self.einpassen()
                }
            }
            Stab | Flaeche if self.raum.gross => {
                let g = self.raum_ebene();
                self.rahmen.vorschau = false;
                self.raum.zeichnen_starten(w == Flaeche, &g)
            }
            Stab | Flaeche => {
                let alt = self.stand.clone();
                let s = &mut self.stand.system;
                let id = (1..)
                    .map(|i| format!("L-{i}"))
                    .find(|id| !s.teile.iter().any(|a| &a.id == id))
                    .unwrap();
                let geschoss = if self.plan.lokal() {
                    s.teile
                        .iter()
                        .find(|t| Some(&t.id) == self.wahl.as_ref())
                        .map(|t| t.geschoss.clone())
                        .unwrap_or_default()
                } else {
                    self.plan.ebenen[self.plan.aktiv].clone()
                };
                self.wahl = Some(id.clone());
                s.teile.push(Körper {
                    id,
                    geschoss,
                    rolle: Rolle::Tragend,
                    gesperrt: true,
                    flaeche: w == Flaeche,
                    punkte: Some([[0.; 3]; 2]),
                    versatz: Some([0.; 3]),
                    ..Default::default()
                });
                self.platz.geaendert(&mut self.stand);
                self.merke(alt, w.name());
                self.rahmen.zu = false;
                self.rahmen.agent = false;
                self.platz.bauteile();
                self.weg(Seite::Arbeit);
            }
            Nachweis => {
                self.platz.fachseite(usize::MAX);
                self.weg(Seite::Arbeit);
            }
            _ => {
                self.platz.fachseite(w.seite().unwrap());
                self.weg(Seite::Arbeit);
            }
        }
    }
    pub(super) fn befehle(&self, q: &str) -> Vec<(String, Seite, Option<usize>, Option<usize>)> {
        let mut v = TOOLS
            .iter()
            .enumerate()
            .filter(|(_, w)| {
                self.erlaubt(**w) && !q.is_empty() && w.name().to_lowercase().contains(q)
            })
            .map(|(i, w)| (w.name().into(), self.seite, None, Some(1000 + i)))
            .collect::<Vec<_>>();
        if !self.plan.bezug.beispiel {
            if !q.trim().is_empty() {
                let norm = |s: &str| {
                    s.to_lowercase()
                        .replace('ä', "ae")
                        .replace('ö', "oe")
                        .replace('ü', "ue")
                        .replace('ß', "ss")
                };
                let wort = norm(q);
                let mut ziele = vec![];
                let mut add = |name: &str, art: &str, id: &str, code: usize| {
                    let titel = format!("{art} · {name} · {id}");
                    let n = norm(&titel);
                    if wort.split_whitespace().all(|w| n.contains(w)) {
                        ziele.push((norm(name) != wort, (titel, self.seite, None, Some(code))));
                    }
                };
                let s = &self.stand.system;
                if let Some(p) = &s.schnitte {
                    for (i, l) in p.linien.iter().enumerate() {
                        add(&l.name, "3D · Messlinie", &l.id, MESSLINIEN + i);
                    }
                    for (i, a) in p
                        .ebenen
                        .iter()
                        .enumerate()
                        .filter(|(_, a)| a.kasten.is_some())
                    {
                        add(
                            &a.name,
                            "3D · Anschlussraum",
                            "Kontrollschnitt",
                            ANSCHLUSSRÄUME + i,
                        );
                    }
                }
                for (i, l) in s.auflagerflaechen.iter().enumerate() {
                    add(&l.name, "3D · Auflagerfläche", &l.id, AUFLAGERFLAECHEN + i);
                }
                ziele.sort_by_key(|x| x.0);
                v.extend(ziele.into_iter().take(12).map(|x| x.1));
            }
            v.extend(
                crate::raum::Raum::befehle(q)
                    .map(|(i, n)| (n.to_owned(), self.seite, None, Some(2000 + i))),
            );
        }
        v
    }
    pub(super) fn freitext(&self) -> usize {
        1000 + TOOLS.len()
    }
    fn raum_ebene(&self) -> String {
        if !self.raum.geschoss().is_empty() {
            return self.raum.geschoss().to_owned();
        }
        self.stand
            .system
            .teile
            .iter()
            .find(|t| Some(&t.id) == self.wahl.as_ref())
            .map(|t| t.geschoss.clone())
            .or_else(|| {
                (!self.plan.lokal())
                    .then(|| self.plan.ebenen.get(self.plan.aktiv).cloned())
                    .flatten()
            })
            .unwrap_or_default()
    }
    pub(super) fn mit_raum(&self) -> bool {
        !self.plan.bezug.beispiel
            && self.arbeitsplatz()
            && (self.raum.gross || self.seite == Seite::Arbeit && !self.raum.aus)
    }
    pub(super) fn suchwerkzeug(&mut self, i: usize) {
        if i >= 2000 && !self.plan.bezug.beispiel {
            if self.raum.entwurf.aktiv() {
                self.melden(
                    "Die laufende 3D-Eingabe zuerst übernehmen oder mit Esc abbrechen.",
                    true,
                );
                return;
            }
            if i >= MESSLINIEN {
                use crate::raum::{Modus, Ziel};
                let s = &self.stand.system;
                let (id, ziel, modus) = if i >= ANSCHLUSSRÄUME {
                    let j = i - ANSCHLUSSRÄUME;
                    let Some(a) = s
                        .schnitte
                        .as_ref()
                        .and_then(|p| p.ebenen.get(j))
                        .filter(|p| p.kasten.is_some())
                    else {
                        return;
                    };
                    let abstand = |t: &Körper| {
                        t.eckpunkte()
                            .into_iter()
                            .map(|x| crate::fem::norm(crate::system::minus(x, a.punkt)))
                            .fold(f64::INFINITY, f64::min)
                    };
                    let Some(t) = s
                        .teile
                        .iter()
                        .filter(|t| t.rolle == Rolle::Tragend)
                        .min_by(|x, y| abstand(x).total_cmp(&abstand(y)))
                    else {
                        return;
                    };
                    (
                        t.id.clone(),
                        Ziel::Anschlussraum(j),
                        if s.schubkontrolle || s.innenrotation {
                            Modus::Schale(13)
                        } else {
                            Modus::Netz
                        },
                    )
                } else if i >= AUFLAGERFLAECHEN {
                    let j = i - AUFLAGERFLAECHEN;
                    let Some(a) = s.auflagerflaechen.get(j) else {
                        return;
                    };
                    (a.id.clone(), Ziel::Polster(j), Modus::Reaktion)
                } else {
                    let j = i - MESSLINIEN;
                    let Some(l) = s.schnitte.as_ref().and_then(|v| v.linien.get(j)) else {
                        return;
                    };
                    (
                        l.id.clone(),
                        Ziel::Schnitt(j, 0),
                        if s.schubkontrolle || s.innenrotation {
                            Modus::Schale(13)
                        } else {
                            Modus::Schale(9)
                        },
                    )
                };
                let bereit = self.platz.bild_voraussetzung(modus, s, &self.plan);
                if let Err(e) = self.plan.aktuell() {
                    self.melden(e, true);
                    return;
                }
                let anzeige = if bereit.is_ok() { modus } else { Modus::Achsen };
                self.werkzeug(Raumansicht);
                self.rahmen.vorschau = false;
                self.werkzeug(Eigenschaften);
                self.wahl = Some(id.clone());
                self.raum.startmodus(anzeige, self.platz.seite());
                self.raum.finden(&id, &self.stand.system, true);
                self.raum.auswahl = Some(ziel);
                self.raum.auswahl_binden(&self.stand.system, &self.plan);
                self.hinweis = bereit.err().map(|e| (e, true));
                return;
            }
            if i >= 4000 {
                let key = self.stand.system.stand(&self.plan);
                let j = i - 4000;
                if self.stand.system.bestaetigt != key {
                    self.melden(
                        "Der Modellstand wurde geändert. Bitte neu prüfen und rechnen.",
                        true,
                    );
                    return;
                }
                if let Err(e) = self
                    .plan
                    .aktuell()
                    .and_then(|_| self.platz.fall_anzeigen(&key, j))
                {
                    self.melden(e, true);
                    return;
                }
                self.werkzeug(Raumansicht);
                self.rahmen.vorschau = false;
                self.raum.ergebnisfall(j, self.platz.seite());
                self.hinweis = None;
                return;
            }
            if i >= 3000 {
                self.werkzeug(Raumansicht);
                self.rahmen.vorschau = false;
                if let Some(a) = self.stand.raumansichten.get(i - 3000) {
                    self.raum.ansicht_finden(a.name());
                    self.hinweis = None;
                }
                return;
            }
            if let Some(m) = crate::raum::Raum::ansichtsmodus(i - 2000) {
                if let Err(e) = self
                    .platz
                    .bild_voraussetzung(m, &self.stand.system, &self.plan)
                {
                    self.werkzeug(Netz);
                    self.melden(e, true);
                    return;
                }
            }
            self.werkzeug(Raumansicht);
            self.hinweis = None;
            self.rahmen.vorschau = false;
            self.raum.befehl(
                i - 2000,
                self.wahl.as_deref(),
                &self.raum_ebene(),
                self.platz.seite(),
            );
            return;
        }
        if i == self.freitext() {
            self.platz.auftrag_einsetzen(self.suche.wort.trim());
            self.werkzeug(Agent);
            return;
        }
        if let Some(&w) = TOOLS.get(i - 1000) {
            self.werkzeug(w)
        }
    }
    pub(super) fn tasten(&mut self, c: &Context) {
        if !self.arbeitsplatz() {
            return;
        }
        if self.details {
            return;
        }
        for w in TOOLS {
            if self.erlaubt(w)
                && w.taste()
                    .is_some_and(|k| c.input_mut(|i| i.consume_key(Modifiers::NONE, k)))
            {
                self.werkzeug(w);
                return;
            }
        }
        if self.seite == Seite::Modell || self.mit_raum() {
            for (k, d) in [(Key::PageUp, 1), (Key::PageDown, -1)] {
                if c.input_mut(|i| i.consume_key(Modifiers::NONE, k)) {
                    let (namen, aktiv) = self.ebenen();
                    self.ebene(
                        aktiv
                            .saturating_add_signed(d)
                            .min(namen.len().saturating_sub(1)),
                    );
                }
            }
        }
    }
    pub(super) fn fachmodell(&self) -> bool {
        self.plan.lokal() || self.rahmen.system || self.rahmen.vorschau
    }
    fn ebenen(&self) -> (Vec<String>, usize) {
        if self.mit_raum() {
            let mut ebenen = self
                .plan
                .ebenen
                .iter()
                .filter(|n| {
                    !n.is_empty() && self.stand.system.teile.iter().any(|t| &t.geschoss == *n)
                })
                .cloned()
                .collect::<Vec<_>>();
            for t in &self.stand.system.teile {
                if !t.geschoss.is_empty() && !ebenen.contains(&t.geschoss) {
                    ebenen.push(t.geschoss.clone())
                }
            }
            let aktiv = ebenen
                .iter()
                .position(|v| v == self.raum.geschoss())
                .unwrap_or(ebenen.len());
            ebenen.push("Alle Geschosse".to_string());
            return (ebenen, aktiv);
        }
        if self.fachmodell() {
            let a = self.stand.system.grundriss(&self.plan, self.platz.ebene);
            (a.ebenen, a.aktiv)
        } else {
            (self.plan.ebenen.clone(), self.plan.aktiv)
        }
    }
    fn ebene(&mut self, i: usize) {
        if self.mit_raum() {
            let (namen, _) = self.ebenen();
            let name = if i + 1 >= namen.len() { "" } else { &namen[i] };
            self.raum.ebene_zeigen(name);
            if let Some(j) = self.plan.ebenen.iter().position(|n| n == name) {
                self.plan.aktiv = j
            }
            if !name.is_empty()
                && self
                    .stand
                    .system
                    .teile
                    .iter()
                    .any(|t| Some(&t.id) == self.wahl.as_ref() && t.geschoss != name)
            {
                self.wahl = None
            }
            return;
        }
        if self.fachmodell() {
            self.platz.ebene = i;
        } else {
            self.plan.aktiv = i;
        }
        self.wahl = None;
        self.einpassen();
        self.weg(Seite::Modell);
    }

    pub(super) fn palette(&mut self, c: &Context) {
        if !self.arbeitsplatz() {
            return;
        }
        let w = self.spalte(c);
        if w == 0. {
            return;
        }
        let breit = w > 100.;
        SidePanel::left("werkzeuge")
            .resizable(false)
            .exact_width(w)
            .frame(
                Frame::new()
                    .fill(WHITE)
                    .inner_margin(Margin::symmetric(if breit { 8 } else { 5 }, 10)),
            )
            .show(c, |ui| {
                ScrollArea::vertical().id_salt("palette").show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.;
                    for (heading, gruppe) in [
                        ("ANSICHT", &TOOLS[0..3]),
                        ("TRAGWERK", &TOOLS[3..8]),
                        ("BERECHNUNG", &TOOLS[8..11]),
                    ] {
                        if !gruppe.iter().any(|w| self.erlaubt(*w)) {
                            continue;
                        }
                        if breit {
                            ui.label(RichText::new(heading).font(sem(11.)).color(SUB));
                        }
                        for &w in gruppe {
                            if !self.erlaubt(w) {
                                continue;
                            }
                            let selected = self.aktiv(w);
                            let (r, a) = ui.allocate_exact_size(
                                vec2(ui.available_width(), if breit { 29. } else { 35. }),
                                Sense::click(),
                            );
                            let p = ui.painter();
                            if selected || a.hovered() {
                                p.rect_filled(r, 6, if selected { SOFT } else { PAPER });
                            }
                            let color = if selected { TEAL } else { INK };
                            w.icon(
                                p,
                                if breit {
                                    r.left_center() + vec2(16., 0.)
                                } else {
                                    r.center()
                                },
                                color,
                            );
                            let name = if self.plan.bezug.beispiel && w == Bauteil {
                                "Rechenprobe P27"
                            } else if w == Lager {
                                "Anschlüsse"
                            } else {
                                w.name()
                            };
                            let taste = w.taste().map(|k| k.name()).unwrap_or("");
                            if breit {
                                p.text(
                                    r.left_center() + vec2(33., 0.),
                                    Align2::LEFT_CENTER,
                                    name,
                                    if selected {
                                        sem(13.)
                                    } else {
                                        FontId::proportional(13.)
                                    },
                                    color,
                                );
                                p.text(
                                    r.right_center() - vec2(7., 0.),
                                    Align2::RIGHT_CENTER,
                                    taste,
                                    sem(11.),
                                    SUB,
                                );
                            }
                            if access(a, name, Some(selected))
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text(format!("{}    {taste}", w.name()))
                                .clicked()
                            {
                                self.werkzeug(w)
                            }
                        }
                        ui.separator();
                    }
                    if breit {
                        ui.add_space(6.);
                        ui.label(RichText::new("PROJEKTBROWSER").font(sem(11.)).color(SUB));
                        if self.plan.lokal() && self.stand.system.teile.is_empty() {
                            ui.label(txt("Noch keine Bauteile"));
                            return;
                        }
                        let (namen, aktiv) = self.ebenen();
                        CollapsingHeader::new("Geschosse")
                            .default_open(true)
                            .show(ui, |ui| {
                                for (i, name) in namen.iter().enumerate().rev() {
                                    if ui.selectable_label(i == aktiv, name).clicked() {
                                        self.ebene(i)
                                    }
                                }
                            });
                        if !self.plan.bezug.beispiel {
                            CollapsingHeader::new(format!(
                                "Bauteile · {}",
                                self.stand.system.teile.len()
                            ))
                            .default_open(true)
                            .show(ui, |ui| {
                                if self.stand.system.teile.len() > 6 {
                                    ui.add(
                                        TextEdit::singleline(&mut self.rahmen.filter)
                                            .hint_text("Filtern")
                                            .desired_width(125.),
                                    );
                                } else {
                                    self.rahmen.filter.clear();
                                }
                                let q = self.rahmen.filter.trim().to_lowercase();
                                let arten = self
                                    .plan
                                    .teile
                                    .iter()
                                    .map(|t| (t.token.as_str(), t.art.as_str()))
                                    .collect::<std::collections::BTreeMap<_, _>>();
                                let mut next = None;
                                let mut treffer = self.stand.system.teile.iter().filter(|t| {
                                    q.is_empty()
                                        || t.id.to_lowercase().contains(&q)
                                        || t.geschoss.to_lowercase().contains(&q)
                                        || arten
                                            .get(t.id.as_str())
                                            .is_some_and(|a| a.to_lowercase().contains(&q))
                                });
                                for t in treffer.by_ref().take(80) {
                                    let art = arten.get(t.id.as_str()).copied().unwrap_or("");
                                    let name = crate::raum::bezeichnung(&t.id, art);
                                    let label = if t.rolle == Rolle::Offen {
                                        format!("• {name}")
                                    } else {
                                        name
                                    };
                                    if ui
                                        .add(SelectableLabel::new(
                                            self.wahl.as_ref() == Some(&t.id),
                                            label,
                                        ))
                                        .on_hover_text(format!(
                                            "{} {}\n{} · {:?}",
                                            art, t.id, t.geschoss, t.rolle
                                        ))
                                        .clicked()
                                    {
                                        next = Some(t.id.clone())
                                    }
                                }
                                if treffer.next().is_some() {
                                    ui.small("Weitere Bauteile über den Filter finden.");
                                }
                                if let Some(id) = next {
                                    self.wahl = Some(id.clone());
                                    if self.mit_raum() {
                                        self.raum.finden(&id, &self.stand.system, false);
                                    }
                                    if self.seite == Seite::Modell && !self.raum.gross {
                                        if self.fachmodell() || self.plan.index(&id).is_none() {
                                            self.rahmen.system = true;
                                            let a = self
                                                .stand
                                                .system
                                                .grundriss(&self.plan, self.platz.ebene);
                                            if let Some(i) = a.index(&id) {
                                                self.platz.ebene = a.teile[i].geschoss;
                                            } else {
                                                self.werkzeug(Bauteil)
                                            }
                                        } else if let Some(i) = self.plan.index(&id) {
                                            self.plan.aktiv = self.plan.teile[i].geschoss;
                                        }
                                        self.einpassen();
                                    }
                                    self.rahmen.zu = false;
                                    self.rahmen.agent = false;
                                    self.rahmen.vorschau = false;
                                }
                            });
                        }
                    }
                });
            });
    }
    pub(super) fn leiste(&mut self, ui: &mut Ui) {
        if !self.arbeitsplatz() {
            return;
        }
        let klein = self.spalte(ui.ctx()) == 0.;
        let aktuell = TOOLS
            .iter()
            .copied()
            .find(|&w| self.aktiv(w))
            .unwrap_or(Bauteil);
        Frame::new()
            .fill(WHITE)
            .inner_margin(Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    let plan = self.plan.raummodell.vorhanden();
                    let quelle = plan
                        && !self.raum.gross
                        && self.seite == Seite::Modell
                        && !self.fachmodell()
                        && self.ansicht.raum;
                    if plan
                        && ui
                            .selectable_label(quelle, "PLAN 3D")
                            .on_hover_text("Gebäudemodell aus KIONOV.plan · schreibgeschützt")
                            .clicked()
                    {
                        self.plan_3d();
                    }
                    if !self.plan.bezug.beispiel
                        && ui
                            .selectable_label(
                                self.raum.gross,
                                if plan { "Tragwerk 3D" } else { "3D" },
                            )
                            .on_hover_text("Tragwerk, Eingaben und Ergebnisse · D")
                            .clicked()
                    {
                        self.werkzeug(Raumansicht);
                    }
                    for (w, n) in [
                        (Grundriss, "Grundriss"),
                        (Liste, "Objekte"),
                        (
                            Bauteil,
                            if self.plan.bezug.beispiel {
                                "P27"
                            } else {
                                "System"
                            },
                        ),
                    ] {
                        let on = if w == Bauteil {
                            self.seite == Seite::Arbeit && !self.raum.gross
                        } else {
                            self.aktiv(w)
                        };
                        if ui.selectable_label(on, n).clicked() {
                            if w == Bauteil {
                                self.fach_oeffnen(0)
                            } else {
                                self.werkzeug(w)
                            }
                        }
                    }
                    if self.seite == Seite::Arbeit
                        && !self.raum.gross
                        && !self.plan.bezug.beispiel
                        && ui
                            .selectable_label(!self.raum.aus, "+ 3D")
                            .on_hover_text("3D neben der Eingabe ein- oder ausblenden")
                            .clicked()
                    {
                        self.raum.aus = !self.raum.aus;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        for (w, n) in [(Agent, "KI-Agent"), (Eigenschaften, "Eigenschaften")] {
                            let on = (if self.schmal {
                                self.details
                            } else {
                                !self.rahmen.zu
                            }) && self.rahmen.agent == (w == Agent);
                            if ui.selectable_label(on, n).clicked() {
                                if on {
                                    self.rahmen.zu = !self.schmal;
                                    self.details = false
                                } else {
                                    self.werkzeug(w)
                                }
                            }
                        }
                    });
                });
                ui.separator();
                ui.horizontal(|ui| {
                    if klein {
                        ui.menu_button(format!("Werkzeuge · {}", aktuell.name()), |ui| {
                            for w in TOOLS {
                                if self.erlaubt(w)
                                    && ui
                                        .selectable_label(
                                            self.aktiv(w),
                                            match w.taste() {
                                                Some(k) => format!("{}    {}", w.name(), k.name()),
                                                None => w.name().to_owned(),
                                            },
                                        )
                                        .clicked()
                                {
                                    self.werkzeug(w);
                                    ui.close_menu()
                                }
                            }
                        });
                        if !self.plan.bezug.beispiel {
                            self.modulmenue(ui)
                        }
                    } else {
                        if self.plan.bezug.beispiel {
                            ui.label(bold(aktuell.name(), 13.).color(TEAL));
                        } else {
                            self.modulmenue(ui)
                        }
                    }
                    if !self.raum.gross
                        && self.seite == Seite::Modell
                        && !self.plan.lokal()
                        && !self.plan.bezug.beispiel
                        && !self.ansicht.raum
                    {
                        if ui.selectable_label(!self.fachmodell(), "PLAN").clicked() {
                            self.rahmen.system = false;
                            self.rahmen.vorschau = false;
                            self.einpassen();
                        }
                        if ui.selectable_label(self.fachmodell(), "Tragwerk").clicked() {
                            self.rahmen.system = true;
                            self.einpassen();
                        }
                    }
                    if !self.plan.bezug.beispiel {
                        let b = crate::nachweise::liste(&self.stand);
                        let aktuell = b
                            .iter()
                            .find(|z| self.seite == Seite::Arbeit && z.id == self.platz.seite());
                        ui.menu_button(
                            aktuell.map_or("Fachgebiete", |z| {
                                if ui.available_width() < 245. {
                                    "Fachgebiet"
                                } else {
                                    z.name
                                }
                            }),
                            |ui| {
                                let mut group = "";
                                ScrollArea::vertical().max_height(380.).show(ui, |ui| {
                                    for f in &b {
                                        if f.gruppe != group {
                                            group = f.gruppe;
                                            ui.label(bold(group, 12.).color(TEAL));
                                        }
                                        if ui
                                            .selectable_label(
                                                self.platz.seite() == f.id,
                                                if f.aktiv {
                                                    format!("{} · angelegt", f.name)
                                                } else {
                                                    f.name.into()
                                                },
                                            )
                                            .clicked()
                                        {
                                            self.fach_oeffnen(f.id);
                                            ui.close_menu();
                                        }
                                    }
                                });
                            },
                        );
                    }
                    ui.menu_button("…", |ui| {
                        if ui
                            .add_enabled(
                                !self.historie.is_empty(),
                                Button::new("Rückgängig    Strg+Z"),
                            )
                            .clicked()
                        {
                            self.rueck(false);
                            ui.close_menu()
                        }
                        if ui
                            .add_enabled(
                                !self.wieder.is_empty(),
                                Button::new("Wiederholen    Strg+Y"),
                            )
                            .clicked()
                        {
                            self.rueck(true);
                            ui.close_menu()
                        }
                        if ui.button("Einstellungen · KI-Agent").clicked() {
                            self.agenten.oeffnen();
                            ui.close_menu()
                        }
                        if ui.button("KI-Agent fragen    Strg+J").clicked() {
                            self.werkzeug(Agent);
                            ui.close_menu()
                        }
                    });
                    if let Some(id) = self.wahl.as_deref() {
                        let art = self
                            .plan
                            .index(id)
                            .map(|i| self.plan.teile[i].art.as_str())
                            .unwrap_or("");
                        ui.add(Label::new(txt(crate::raum::bezeichnung(id, art))).truncate())
                            .on_hover_text(id);
                    } else {
                        ui.add(Label::new(txt("Gesamtmodell")).truncate());
                    }
                });
            });
        ui.add_space(4.);
    }
    pub(super) fn tabelle(&mut self, ui: &mut Ui) {
        let Some(id) = self.wahl.clone() else { return };
        let Some(i) = self.stand.system.teile.iter().position(|a| a.id == id) else {
            return;
        };
        let alt = self.stand.clone();
        let t = &mut self.stand.system.teile[i];
        ui.label(bold("Lokales Tragwerk", 14.));
        let mut field = None;
        ui.scope(|ui| {
            ui.spacing_mut().text_edit_width = (ui.available_width() - 118.).clamp(92., 200.);
            Grid::new(("eigenschaften", &self.plan.bezug.projekt_id, &id))
                .num_columns(2)
                .striped(true)
                .spacing([12., 8.])
                .show(ui, |ui| {
                    ui.label("Zuordnung");
                    ComboBox::from_id_salt("rolle")
                        .selected_text(format!("{:?}", t.rolle))
                        .show_ui(ui, |ui| {
                            for r in [
                                Rolle::Offen,
                                Rolle::Tragend,
                                Rolle::Nichttragend,
                                Rolle::Ersetzt,
                            ] {
                                ui.selectable_value(&mut t.rolle, r, format!("{r:?}"));
                            }
                        });
                    ui.end_row();
                    for (n, v) in [("Geschoss", &mut t.geschoss), ("Material", &mut t.material)] {
                        ui.label(n);
                        let a = ui.text_edit_singleline(v);
                        if a.changed() {
                            field = Some(a.id)
                        }
                        ui.end_row();
                    }
                    if t.rolle == Rolle::Tragend {
                        for (n, v) in [
                            (
                                if t.flaeche {
                                    "Dicke · m"
                                } else {
                                    "Breite · m"
                                },
                                &mut t.b,
                            ),
                            ("Höhe · m", &mut t.h),
                            ("E · GPa", &mut t.e_gpa),
                        ] {
                            if t.flaeche && n == "Höhe · m" {
                                continue;
                            }
                            ui.label(n);
                            let a = ui.add(
                                DragValue::new(v)
                                    .speed(0.001)
                                    .range(0.0..=f64::MAX)
                                    .clamp_existing_to_range(false)
                                    .max_decimals(6),
                            );
                            if a.changed() {
                                field = Some(a.id)
                            }
                            ui.end_row();
                        }
                    }
                    if t.rolle==Rolle::Tragend{
                        optionaler_wert(ui,"ν",&mut t.nu,|v|(-0.99..0.5).contains(&v),"Querdehnzahl von −0,99 bis unter 0,5",&mut field);
                        optionaler_wert(ui,"Wichte · kN/m³",&mut t.wichte,|v|v>0.,"Positive Wichte für Eigengewicht",&mut field);
                        if !t.flaeche && t.stahlprofil.is_none() && t.kaltprofil.is_none(){
                            optionaler_wert(ui,"G · GPa",&mut t.g_gpa,|v|v>0.,"Schubmodul für Torsion, sonst aus E und ν",&mut field);
                        }
                        ui.label("Kopplung");
                        let mut v=t.gelenke.is_some();
                        if ui.checkbox(&mut v,"Gemeinsame Knoten").changed(){ t.gelenke=v.then_some([false;2]); }
                        ui.end_row();
                        if let Some([a,b])=&mut t.gelenke{
                            if !t.flaeche{
                                ui.label("Biegegelenk");
                                ui.horizontal(|ui|{
                                    ui.checkbox(a,"A");
                                    ui.checkbox(b,"B");
                                });
                                ui.end_row();
                            }else if *a||*b{
                                ui.label("Schale");
                                if ui.button("Durchgehend koppeln").clicked(){*a=false;*b=false;}
                                ui.end_row();
                            }
                        }
                        if t.versatz.is_none() && t.planpunkt.is_none() {
                            ui.label("Versatz");
                            if ui.button("Ohne Versatz").on_hover_text("Systemgeometrie unverändert verwenden. Für einen Versatz anschließend XYZ bearbeiten.").clicked(){t.versatz=Some([0.;3]);}
                            ui.end_row();
                        }
                    }
                    ui.label("Schutz");
                    ui.checkbox(&mut t.gesperrt, "Für den KI-Agenten sperren");
                    ui.end_row();
                });
        });
        if t.rolle == Rolle::Tragend {
            let mut fehlen = Vec::new();
            if t.material.trim().is_empty() {
                fehlen.push("Material");
            }
            if t.e_gpa <= 0. {
                fehlen.push("E");
            }
            if !t.nu.is_some_and(|x| (-0.99..0.5).contains(&x)) {
                fehlen.push("ν");
            }
            if t.versatz.is_none() {
                fehlen.push("Versatz");
            }
            if t.gelenke.is_none() || t.flaeche && t.gelenke != Some([false; 2]) {
                fehlen.push("Kopplung");
            }
            if t.b <= 0. || !t.flaeche && t.h <= 0. {
                fehlen.push("Abmessungen");
            }
            if !fehlen.is_empty() {
                ui.colored_label(
                    crate::design::WARNUNG,
                    format!("Noch klären · {}", fehlen.join(", ")),
                );
            }
        }
        if t != &alt.system.teile[i] {
            if t.gesperrt == alt.system.teile[i].gesperrt {
                t.gesperrt = true;
            }
            self.platz.geaendert(&mut self.stand);
            if field.is_none()
                || self.rahmen.letzter != field
                || self.gesichert == alt
                || self
                    .historie
                    .last()
                    .is_none_or(|z| z.titel != format!("Eigenschaften · {id}"))
            {
                self.merke(alt, &format!("Eigenschaften · {id}"));
            } else {
                self.wieder.clear()
            }
            self.rahmen.letzter = field;
        } else if !ui.ctx().wants_keyboard_input() && !ui.input(|s| s.pointer.any_down()) {
            self.rahmen.letzter = None;
        }
        ui.add_space(8.);
        if ui.button("Alle Bauteildaten öffnen").clicked() {
            self.werkzeug(Bauteil)
        }
    }
}

/// "Keine Angabe" und ein bewusst eingetragener Wert 0 bleiben verschieden.
/// Ein abgebrochener oder ungültiger Eintrag verändert den Entwurf nicht.
fn optionaler_wert(
    ui: &mut Ui,
    name: &str,
    x: &mut Option<f64>,
    zulaessig: impl Fn(f64) -> bool,
    hinweis: &str,
    feld: &mut Option<Id>,
) {
    ui.label(name).on_hover_text(hinweis);
    ui.push_id(name, |ui| {
        if let Some(v) = x {
            let mut entfernen = false;
            ui.horizontal(|ui| {
                let a = ui.add(DragValue::new(v).speed(0.005).max_decimals(6));
                if a.changed() {
                    *feld = Some(a.id);
                }
                entfernen = ui
                    .small_button("×")
                    .on_hover_text("Angabe entfernen")
                    .clicked();
            });
            if entfernen {
                *x = None;
            } else if !zulaessig(*v) {
                ui.colored_label(crate::design::WARNUNG, hinweis);
            }
        } else {
            let id = ui.id().with("neu");
            ui.menu_button(
                if name == "ν" {
                    "Eintragen …"
                } else {
                    "Optional …"
                },
                |ui| {
                    ui.set_max_width(235.);
                    ui.label(hinweis);
                    let mut text = ui.data_mut(|d| d.get_temp::<String>(id).unwrap_or_default());
                    let a = ui.add(
                        TextEdit::singleline(&mut text)
                            .hint_text("Wert")
                            .desired_width(140.),
                    );
                    let wert = text
                        .trim()
                        .replace(',', ".")
                        .parse::<f64>()
                        .ok()
                        .filter(|v| v.is_finite() && zulaessig(*v));
                    if ui
                        .add_enabled(wert.is_some(), Button::new("Eintragen"))
                        .clicked()
                        || a.lost_focus()
                            && ui.input(|i| i.key_pressed(Key::Enter))
                            && wert.is_some()
                    {
                        *x = wert;
                        text.clear();
                        ui.close_menu();
                    }
                    ui.data_mut(|d| d.insert_temp(id, text));
                },
            );
        }
    });
    ui.end_row();
}
