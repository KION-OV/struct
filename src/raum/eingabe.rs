mod griff;
mod lager;
mod last;
use super::*;
use crate::system::{Lager, Last};
pub(crate) use lager::lagereditor;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ziel {
    Lager(usize),
    Schnitt(usize, usize),
    Anschlussraum(usize),
    Polster(usize),
    Linie(usize),
    Arm(usize),
    Last(usize),
}
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Art {
    #[default]
    Wahl,
    Stab,
    Feld,
    Lager,
    Linie,
    Arm,
    Kraft,
    Verteilt,
    Strecke,
    Oeffnung,
    Messen,
    Versetzen,
}
impl Art {
    fn name(self) -> &'static str {
        match self {
            Self::Wahl => "Auswahl",
            Self::Stab => "Stab",
            Self::Feld => "Polygon",
            Self::Lager => "Punktlager",
            Self::Linie => "Linienlager",
            Self::Arm => "Starrarm",
            Self::Kraft => "Einzellast / Moment",
            Self::Verteilt => "Gleichlast",
            Self::Strecke => "Streckenlast auf Schale",
            Self::Oeffnung => "Öffnung",
            Self::Messen => "Messen",
            Self::Versetzen => "Verschieben",
        }
    }
}
pub struct Eingabe {
    art: Art,
    griff: griff::Griff,
    lager: lager::Entwurf,
    korrektur: Option<last::Aenderung>,
    pub(super) vorschau: Option<Last>,
    pub ebene: usize,
    pub h: f64,
    pub raster: f64,
    punkte: Vec<Punkt>,
    p: Punkt,
    fix: [bool; 6],
    v: Punkt,
    fall: String,
    geschoss: String,
    lokal: bool,
    moment: Punkt,
    mit_moment: bool,
    faktor_b: f64,
    pub(super) bezug: Option<Bezug>,
    pub(super) am_teil: bool,
    ziel: Option<String>,
    breite: f64,
    hoehe: f64,
}
impl Default for Eingabe {
    fn default() -> Self {
        Self {
            art: Art::Wahl,
            griff: Default::default(),
            lager: Default::default(),
            korrektur: None,
            vorschau: None,
            ebene: 2,
            h: 0.,
            raster: 0.25,
            punkte: vec![],
            p: [0.; 3],
            fix: [false; 6],
            v: [0.; 3],
            fall: String::new(),
            geschoss: String::new(),
            lokal: false,
            moment: [0.; 3],
            mit_moment: false,
            faktor_b: 1.,
            bezug: None,
            am_teil: true,
            ziel: None,
            breite: 0.,
            hoehe: 0.,
        }
    }
}
pub enum Auftrag {
    Teil(Körper),
    Oeffnung(Körper),
    Versetzen(Körper),
    Lager(Lager),
    Linie(crate::linienlager::Linie),
    Arm(crate::anschluss::Anschluss),
    Kraft(Last),
    Korrektur(usize, Last),
}
impl Auftrag {
    pub fn anwenden(self, s: &mut System, wahl: &mut Option<String>) -> Option<Ziel> {
        match self {
            Self::Teil(mut t) => {
                t.id = (1..)
                    .map(|i| format!("L-{i}"))
                    .find(|id| !s.teile.iter().any(|a| &a.id == id))
                    .unwrap();
                *wahl = Some(t.id.clone());
                s.teile.push(t);
                None
            }
            Self::Oeffnung(t) | Self::Versetzen(t) => {
                if let Some(teil) = s.teile.iter_mut().find(|q| q.id == t.id) {
                    *wahl = Some(t.id.clone());
                    *teil = t;
                }
                None
            }
            Self::Lager(l) => {
                s.lager.push(l);
                Some(Ziel::Lager(s.lager.len() - 1))
            }
            Self::Linie(l) => {
                *wahl = Some(l.id.clone());
                s.linienlager.push(l);
                Some(Ziel::Linie(s.linienlager.len() - 1))
            }
            Self::Arm(v) => {
                *wahl = Some(v.id.clone());
                s.arme.push(v);
                Some(Ziel::Arm(s.arme.len() - 1))
            }
            Self::Korrektur(i, l) => {
                let q = s.lasten.get_mut(i)?;
                *wahl = Some(l.id.clone());
                *q = l;
                Some(Ziel::Last(i))
            }
            Self::Kraft(l) => {
                s.lasten.push(l);
                Some(Ziel::Last(s.lasten.len() - 1))
            }
        }
    }
}
impl Eingabe {
    pub(super) fn beginnen(&mut self, art: Art, geschoss: &str) {
        self.abbrechen();
        self.art = art;
        self.geschoss = geschoss.into();
        self.am_teil = true;
    }
    pub fn aktiv(&self) -> bool {
        self.art != Art::Wahl
    }
    pub fn abbrechen(&mut self) {
        self.vorschau = None;
        if self.korrektur.take().is_some() {
            self.fall.clear();
            self.v = [0.; 3];
            self.moment = [0.; 3];
            self.lokal = false;
            self.mit_moment = false;
            self.faktor_b = 1.;
        }
        self.art = Art::Wahl;
        self.lager = Default::default();
        self.fix = [false; 6];
        self.griff = Default::default();
        self.bezug = None;
        self.ziel = None;
        self.punkte.clear();
    }
    fn aufnehmen(&mut self, p: Punkt) {
        if self.art == Art::Strecke
            && self.punkte.len() == 2
            && self.korrektur.as_ref().is_some_and(|q| q.anfang)
        {
            self.punkte[0] = p;
            self.p = p;
            return;
        }
        if self.punkte.len() >= self.anzahl() {
            self.punkte.pop();
        }
        self.punkte.push(p);
        self.p = p;
    }
    fn anzahl(&self) -> usize {
        match self.art {
            Art::Stab | Art::Messen | Art::Strecke | Art::Linie | Art::Arm => 2,
            Art::Feld | Art::Oeffnung => 1500,
            _ => 1,
        }
    }
    fn auftrag(&self, s: &System, wahl: Option<&str>) -> Result<Auftrag, String> {
        if self
            .punkte
            .iter()
            .flatten()
            .any(|x| !x.is_finite() || x.abs() > 1e6)
        {
            return Err("Koordinaten in Metern prüfen.".into());
        }
        if self.art == Art::Versetzen {
            return self
                .griff
                .neu(self.punkte.last().copied())
                .map(Auftrag::Versetzen);
        }
        let p = if self.art == Art::Verteilt {
            [0.; 3]
        } else {
            *self.punkte.first().ok_or("Ersten Punkt setzen")?
        };
        match self.art {
            Art::Feld | Art::Stab => {
                let mut t = Körper {
                    rolle: Rolle::Tragend,
                    b: self.breite,
                    h: if self.art == Art::Stab {
                        self.hoehe
                    } else {
                        0.
                    },
                    geschoss: self.geschoss.trim().into(),
                    gesperrt: true,
                    versatz: Some([0.; 3]),
                    ..Default::default()
                };
                if self.art == Art::Stab {
                    let b = *self.punkte.get(1).ok_or("Endpunkt setzen")?;
                    if norm(minus(p, b)) < 1e-6 {
                        return Err("Stab braucht zwei verschiedene Punkte".into());
                    }
                    t.punkte = Some([p, b]);
                } else {
                    t.flaeche = true;
                    t.kontur = self.punkte.clone();
                    super::darstellungsrand(&crate::polygon::ringe(&t)?)?;
                }
                Ok(Auftrag::Teil(t))
            }
            Art::Lager | Art::Linie | Art::Arm => self.lagerauftrag(s, wahl, p),
            Art::Oeffnung => {
                let mut t = s
                    .teile
                    .iter()
                    .find(|t| {
                        Some(t.id.as_str()) == wahl
                            && t.flaeche
                            && t.rolle == Rolle::Tragend
                            && t.bogen.is_none()
                    })
                    .ok_or("Ebene tragende Schale auswählen")?
                    .clone();
                if self.punkte.len() < 3 {
                    return Err("Mindestens drei Punkte des Innenrands setzen".into());
                }
                let versatz = t.versatz.unwrap_or_default();
                t.aussparungen
                    .push(self.punkte.iter().map(|&q| minus(q, versatz)).collect());
                super::darstellungsrand(&crate::polygon::ringe(&t)?)?;
                t.gesperrt = true;
                Ok(Auftrag::Oeffnung(t))
            }
            Art::Kraft | Art::Verteilt | Art::Strecke => {
                let t = s
                    .teile
                    .iter()
                    .find(|t| Some(t.id.as_str()) == wahl && t.rolle == Rolle::Tragend)
                    .ok_or("Zuerst ein tragendes Bauteil auswählen")?;
                let moment = (self.art == Art::Kraft && self.mit_moment).then_some(self.moment);
                if self.fall.trim().is_empty()
                    || norm(self.v) <= 1e-12 && moment.is_none_or(|m| norm(m) <= 1e-12)
                    || self
                        .v
                        .iter()
                        .chain(moment.iter().flatten())
                        .any(|x| !x.is_finite())
                {
                    return Err("Lastfall und Lastbetrag angeben".into());
                }
                if s.kombinationen.iter().any(|k| k.name == self.fall.trim()) {
                    return Err("Eine Kombination ist kein Basisfall".into());
                }
                let mut last = Last {
                    id: t.id.clone(),
                    fall: self.fall.trim().into(),
                    v: self.v,
                    lokal: self.lokal,
                    moment,
                    ..Default::default()
                };
                if self.art == Art::Verteilt {
                    if t.bogen.is_some() && self.lokal {
                        return Err("Globale Richtung für gekrümmtes Bauteil wählen".into());
                    }
                    return self.zuordnen(last, s);
                }
                if self.art == Art::Strecke {
                    let b = *self
                        .punkte
                        .get(1)
                        .ok_or("Endpunkt der Streckenlast setzen")?;
                    if t.bogen.is_some() || !t.flaeche {
                        return Err("Ebene Schale auswählen".into());
                    }
                    let linie = crate::streckenlast::Linie {
                        a: p,
                        b,
                        faktor_b: self.faktor_b,
                    };
                    linie.pruefen(&last, t)?;
                    let r = crate::polygon::ringe(t)?;
                    linie.auf_flaeche(&super::darstellungsrand(&r)?)?;
                    last.linie = Some(linie);
                    return self.zuordnen(last, s);
                }
                if t.bogen.is_none() {
                    if t.flaeche {
                        let r = crate::polygon::ringe(t)?;
                        let a = super::darstellungsrand(&r)?;
                        let normal = a.achsen[2];
                        if crate::polygon::dot(minus(p, r[0][0]), normal).abs() > 1e-6
                            || !a.dreiecke.iter().any(|tri| {
                                let [x, y, z] = tri.map(|i| a.punkte[i]);
                                let q = [(x, y), (y, z), (z, x)].map(|(x, y)| {
                                    crate::polygon::dot(kreuz(minus(y, x), minus(p, x)), normal)
                                });
                                q.iter().all(|v| *v >= -1e-9) || q.iter().all(|v| *v <= 1e-9)
                            })
                        {
                            return Err(
                                "Punkt außerhalb der Mittelfläche oder in einer Öffnung".into()
                            );
                        }
                    } else {
                        let [a, b] = t
                            .punkte
                            .ok_or("Stabachse fehlt")?
                            .map(|v| plus(v, t.versatz.unwrap_or_default()));
                        if norm(minus(p, a)) > 1e-7
                            && norm(minus(p, b)) > 1e-7
                            && crate::polygon::parameter(a, b, p).is_none()
                        {
                            return Err("Lastpunkt auf die gewählte Achse setzen".into());
                        }
                    }
                } else {
                    return Err("Last auf Kurve über die Lasteneingabe zuordnen".into());
                }
                last.punkt = Some(p);
                self.zuordnen(last, s)
            }
            _ => Err("Kein Bauauftrag".into()),
        }
    }
    pub fn menue(&mut self, ui: &mut Ui) {
        ui.menu_button(
            if self.aktiv() {
                self.art.name()
            } else {
                "Eingabe"
            },
            |ui| {
                for art in [
                    Art::Wahl,
                    Art::Stab,
                    Art::Feld,
                    Art::Oeffnung,
                    Art::Versetzen,
                    Art::Lager,
                    Art::Linie,
                    Art::Arm,
                    Art::Verteilt,
                    Art::Strecke,
                    Art::Kraft,
                    Art::Messen,
                ] {
                    if ui
                        .selectable_value(&mut self.art, art, art.name())
                        .clicked()
                    {
                        let geschoss = self.geschoss.clone();
                        self.beginnen(art, &geschoss);
                        ui.close_menu()
                    }
                }
            },
        );
    }
    pub fn leiste(&mut self, ui: &mut Ui, s: &System, wahl: Option<&str>) -> Option<Auftrag> {
        let teil = s.teile.iter().find(|q| Some(q.id.as_str()) == wahl);
        let ziel = matches!(
            self.art,
            Art::Kraft
                | Art::Strecke
                | Art::Oeffnung
                | Art::Verteilt
                | Art::Versetzen
                | Art::Linie
                | Art::Arm
        );
        if ziel && self.ziel.as_deref() != wahl {
            self.punkte.clear();
            self.ziel = wahl.map(str::to_owned);
        }
        if self.art == Art::Versetzen && self.griff.binden(teil, s) {
            self.punkte.clear();
        }
        let mut auftrag = None;
        self.vorschau = None;
        ui.horizontal_wrapped(|ui| {
            if self.art != Art::Verteilt {
                self.bezug = if matches!(self.art, Art::Linie | Art::Arm) {
                    self.lagerbezug(s, teil)
                } else if ziel {
                    teil.filter(|t| self.art != Art::Versetzen || t.flaeche)
                        .and_then(Bezug::neu)
                } else {
                    None
                };
                if self.bezug.is_some() {
                    ui.checkbox(&mut self.am_teil, "Am Bauteil").on_hover_text(
                        "Raster entlang der gewählten Achse oder in der lokalen Bauteilebene",
                    );
                }
                if !self.am_teil || self.bezug.is_none() {
                    for (i, label) in ["YZ", "XZ", "XY"].iter().enumerate() {
                        ui.selectable_value(&mut self.ebene, i, *label);
                    }
                    ui.add(
                        DragValue::new(&mut self.h)
                            .speed(0.01)
                            .prefix(["X ", "Y ", "Z "][self.ebene])
                            .suffix(" m"),
                    );
                }
                ui.add(
                    DragValue::new(&mut self.raster)
                        .range(0.001..=1000.)
                        .prefix("Raster ")
                        .suffix(" m")
                        .speed(0.01),
                );
                ui.menu_button("XYZ …", |ui| {
                    koordinaten(ui, &mut self.p);
                    if ui.button("Punkt hinzufügen").clicked() {
                        self.aufnehmen(self.p);
                        ui.close_menu()
                    }
                });
                if ui
                    .add_enabled(!self.punkte.is_empty(), Button::new("Punkt zurück"))
                    .clicked()
                {
                    self.punkte.pop();
                }
            }
            if ui.button("Abbrechen").clicked() {
                self.abbrechen();
            }
        });
        ui.horizontal_wrapped(|ui| {
            match self.art {
                Art::Stab | Art::Feld => {
                    ui.add(
                        TextEdit::singleline(&mut self.geschoss)
                            .hint_text("Geschoss")
                            .desired_width(90.),
                    );
                    ui.label(if self.art == Art::Feld { "Dicke" } else { "b" });
                    ui.add(
                        DragValue::new(&mut self.breite)
                            .range(0. ..=30.)
                            .speed(0.005)
                            .suffix(" m"),
                    );
                    if self.art == Art::Stab {
                        ui.label("h");
                        ui.add(
                            DragValue::new(&mut self.hoehe)
                                .range(0. ..=30.)
                                .speed(0.005)
                                .suffix(" m"),
                        );
                    }
                    if self.breite == 0. || self.art == Art::Stab && self.hoehe == 0. {
                        ui.weak("Maße offen");
                    }
                }
                Art::Versetzen => {
                    self.griff
                        .leiste(ui, &mut self.punkte, &mut self.p, &mut self.h, self.ebene);
                }
                Art::Oeffnung => {
                    ui.label(format!(
                        "{} · Innenrand · {} Punkte",
                        wahl.unwrap_or("Keine Schale"),
                        self.punkte.len()
                    ));
                }
                Art::Lager | Art::Linie | Art::Arm => {
                    self.lagerleiste(ui, s, wahl);
                }
                Art::Kraft | Art::Verteilt | Art::Strecke => {
                    if self.korrektur.is_some() {
                        self.korrekturleiste(ui);
                    } else {
                        ui.label(wahl.map(kurz).unwrap_or_else(|| "Keine Auswahl".into()));
                    }
                    let faelle = s.faelle();
                    if !faelle.is_empty() {
                        ui.menu_button("Basisfall", |ui| {
                            ScrollArea::vertical().max_height(240.).show(ui, |ui| {
                                for name in faelle {
                                    if ui
                                        .selectable_value(&mut self.fall, name.clone(), &name)
                                        .clicked()
                                    {
                                        ui.close_menu();
                                    }
                                }
                            });
                        });
                    }
                    ui.add(
                        TextEdit::singleline(&mut self.fall)
                            .hint_text("Lastfall")
                            .desired_width(85.),
                    );
                    ui.checkbox(&mut self.lokal, "Lokal");
                    ui.label(match self.art {
                        Art::Kraft => "kN",
                        Art::Verteilt if teil.is_some_and(|t| t.flaeche) => "kN/m²",
                        _ => "kN/m",
                    });
                    koordinaten(ui, &mut self.v);
                    if self.art == Art::Strecke {
                        ui.add(
                            DragValue::new(&mut self.faktor_b)
                                .speed(0.01)
                                .prefix("Faktor B "),
                        );
                    }
                    if self.art == Art::Kraft {
                        ui.checkbox(&mut self.mit_moment, "M · kNm");
                        if self.mit_moment {
                            koordinaten(ui, &mut self.moment)
                        }
                    }
                }
                Art::Messen => {
                    if let [a, b] = self.punkte.as_slice() {
                        let v = minus(*b, *a);
                        ui.strong(format!("Länge {:.4} m · Δ {}", norm(v), ort(v)));
                    } else {
                        ui.label("Zwei Punkte wählen");
                    }
                    return;
                }
                Art::Wahl => return,
            }
            match self.auftrag(s, wahl) {
                Ok(a) => {
                    if let Auftrag::Kraft(l) | Auftrag::Korrektur(_, l) = &a {
                        self.vorschau = Some(l.clone());
                        ui.colored_label(TEAL, "Lastvorschau");
                    }
                    let text = if matches!(a, Auftrag::Korrektur(..)) {
                        "Änderung übernehmen".into()
                    } else if self.korrektur.is_some() {
                        "Kopie übernehmen".into()
                    } else if self.art == Art::Versetzen {
                        "Verschiebung übernehmen".into()
                    } else {
                        format!("{} übernehmen", self.art.name())
                    };
                    if ui.button(text).clicked() {
                        auftrag = Some(a);
                        self.abbrechen();
                    }
                }
                Err(e) => {
                    ui.label(txt(e));
                }
            }
        });
        auftrag
    }
    pub(super) fn zeichnen(
        &mut self,
        p: &Painter,
        r: Rect,
        b: &bild::Bild,
        mouse: Option<Pos2>,
        z: &Szene,
        click: bool,
        msg: &mut String,
    ) {
        let at = |q| r.min + b.cam.screen(welt(q, z.mitte)).to_vec2() / b.ss as f32;
        self.bisher(p, &at);
        let mut punkte = self.punkte.clone();
        if self.art == Art::Verteilt {
            return;
        }
        if self.art == Art::Versetzen
            && self
                .griff
                .marken(p, at, mouse, click, self.ebene, &mut self.h, &mut self.p)
        {
            self.punkte.clear();
            return;
        }
        if self.art == Art::Versetzen {
            if let Some(&v) = self.punkte.last() {
                self.griff.vorschau(p, at, v);
            }
        }
        let bezug = self.bezug.filter(|_| self.am_teil);
        if matches!(self.art, Art::Linie | Art::Arm) {
            self.lager.anbieten(p, r, &at);
        }
        if let Some(m) = mouse {
            let nahe = if matches!(self.art, Art::Linie | Art::Arm) && self.am_teil {
                self.lager.fang(&at, m, self.raster)
            } else {
                z.fang
                    .iter()
                    .filter(|&&q| bezug.is_none_or(|v| v.passend(q)))
                    .map(|q| (at(*q).distance_sq(m), *q))
                    .filter(|q| q.0 < 95.)
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .map(|(_, q)| q)
            };
            let q = nahe.or_else(|| {
                if let Some(v) = bezug {
                    return v.treffen(
                        b.cam.strahl(((m - r.min) * b.ss as f32).to_pos2(), z.mitte),
                        self.raster,
                    );
                }
                b.cam
                    .schnitt(
                        ((m - r.min) * b.ss as f32).to_pos2(),
                        self.ebene,
                        self.h,
                        z.mitte,
                    )
                    .map(|mut q| {
                        for (i, x) in q.iter_mut().enumerate() {
                            *x = if i == self.ebene {
                                self.h
                            } else {
                                (*x / self.raster).round() * self.raster
                            }
                        }
                        q
                    })
            });
            if let Some(q) = q {
                if click {
                    self.aufnehmen(q);
                    msg.clear();
                }
                let b = at(q);
                p.circle_stroke(b, 6., Stroke::new(2_f32, TEAL));
                p.text(
                    r.right_bottom() - vec2(12., 9.),
                    Align2::RIGHT_BOTTOM,
                    format!(
                        "{} · {}",
                        if nahe.is_some() { "Fang" } else { "Raster" },
                        ort(q)
                    ),
                    sem(12.),
                    INK,
                );
                if self.art == Art::Versetzen && self.punkte.is_empty() {
                    self.griff.vorschau(p, at, q);
                }
                if punkte.len() < self.anzahl() {
                    punkte.push(q)
                }
            } else if click {
                *msg = "Blick parallel zur Ebene. Ansicht drehen oder Ebene wechseln.".into()
            }
        }
        for q in &punkte {
            p.circle_filled(at(*q), 3.7, TEAL);
        }
        for q in punkte.windows(2) {
            p.line_segment([at(q[0]), at(q[1])], Stroke::new(2_f32, TEAL));
        }
        if matches!(self.art, Art::Feld | Art::Oeffnung) && punkte.len() > 2 {
            p.line_segment(
                [at(punkte[0]), at(*punkte.last().unwrap())],
                Stroke::new(1.5_f32, TEAL),
            );
        }
    }
}
pub fn koordinaten(ui: &mut Ui, v: &mut Punkt) {
    ui.horizontal_wrapped(|ui| {
        for (x, n) in v.iter_mut().zip(["X ", "Y ", "Z "]) {
            ui.add(DragValue::new(x).prefix(n).speed(0.01).max_decimals(6));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn polygon_mit_loch_last_und_auswahl() {
        let p = Plan::neu();
        let mut s = System::quelle(&p);
        let mut e = Eingabe {
            art: Art::Feld,
            ..Default::default()
        };
        for q in [[0., 0., 0.], [6., 0., 0.], [6., 4., 0.], [0., 4., 0.]] {
            e.aufnehmen(q);
        }
        let mut wahl = None;
        e.auftrag(&s, None).unwrap().anwenden(&mut s, &mut wahl);
        let t = &mut s.teile[0];
        t.b = 0.25;
        t.loecher.push([[2., 1., 0.], [4., 3., 0.]]);
        e.abbrechen();
        e.art = Art::Kraft;
        e.fall = "G".into();
        e.v = [0., 0., -12.];
        e.aufnehmen([3., 2., 0.]);
        assert!(e.auftrag(&s, wahl.as_deref()).is_err());
        e.aufnehmen([5., 2., 0.]);
        e.auftrag(&s, wahl.as_deref())
            .unwrap()
            .anwenden(&mut s, &mut wahl);
        assert_eq!(s.lasten[0].id, "L-1");
        let ctx = Context::default();
        crate::design::style(&ctx);
        let mut k = Raum::default();
        k.blick.pitch = std::f32::consts::FRAC_PI_2;
        k.blick.yaw = 0.;
        let key = s.stand(&p);
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(920., 680.))),
                ..Default::default()
            },
            |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    k.zeigen(
                        ui,
                        Daten {
                            gesamt: None,
                            formen: vec![],
                            stand: None,
                            system: &s,
                            p: &p,
                            netz: None,
                            lauf: None,
                            probe: None,
                            fall: 0,
                            vorschau: false,
                        },
                        &mut wahl,
                        &key,
                        0,
                    );
                });
            },
        );
        assert!(k.szene.offen.is_empty(), "{:?}", k.szene.offen);
        let b = k.bild.as_ref().unwrap();
        let id = |q| {
            let v = b.cam.screen(welt(q, k.szene.mitte));
            b.ids[v.y as usize * b.ss * b.size[0] + v.x as usize]
        };
        assert_eq!(id([3., 2., 0.]), 0);
        assert_eq!(id([5., 2., 0.]), 1);
        let index = treffer::Index::neu(&k.szene.bildfeld());
        let hit = |q, clip| {
            index.hit(
                &k.szene.bildfeld(),
                b,
                b.cam.screen(welt(q, k.szene.mitte)).to_vec2(),
                clip,
            )
        };
        assert_eq!(hit([3., 2., 0.], None), 0);
        assert_eq!(hit([5., 2., 0.], None), 1);
        assert_eq!(hit([5., 2., 0.], Some((0, 4., false))), 0);
        let b = k.bild.as_mut().unwrap();
        b.glas = Some(k.szene.objekt(1).unwrap().id.clone());
        assert_eq!(
            index.hit(
                &k.szene.bildfeld(),
                b,
                b.cam.screen(welt([5., 2., 0.], k.szene.mitte)).to_vec2(),
                None
            ),
            0
        );
        assert_eq!(s.stand(&p), key);
        e.abbrechen();
        e.art = Art::Strecke;
        e.aufnehmen([1., 2., 0.]);
        e.aufnehmen([5., 2., 0.]);
        assert!(e.auftrag(&s, wahl.as_deref()).is_err());
        e.aufnehmen([1., 3., 0.]);
        e.auftrag(&s, wahl.as_deref())
            .unwrap()
            .anwenden(&mut s, &mut wahl);
        assert!(s.lasten[1].linie.is_some());
        e.abbrechen();
        e.art = Art::Oeffnung;
        for q in [
            [0.25, 0.25, 0.],
            [1., 0.25, 0.],
            [1., 0.75, 0.],
            [0.25, 0.75, 0.],
        ] {
            e.aufnehmen(q)
        }
        e.auftrag(&s, wahl.as_deref())
            .unwrap()
            .anwenden(&mut s, &mut wahl);
        assert_eq!(s.teile[0].aussparungen.len(), 1);
        assert_ne!(s.stand(&p), key);
    }
    #[test]
    fn rechenfall_und_raumwerte() {
        let p = Plan::neu();
        let mut s = System::quelle(&p);
        s.name = "Probe".into();
        s.revision = "A".into();
        let mut e = Eingabe {
            art: Art::Stab,
            ..Default::default()
        };
        e.aufnehmen([0.; 3]);
        e.aufnehmen([4., 0., 0.]);
        let mut w = None;
        e.auftrag(&s, None).unwrap().anwenden(&mut s, &mut w);
        let t = &mut s.teile[0];
        t.b = 0.25;
        t.h = 0.4;
        t.e_gpa = 30.;
        t.nu = Some(0.2);
        t.material = "Test".into();
        t.gelenke = Some([false; 2]);
        e.abbrechen();
        e.art = Art::Lager;
        e.fix = [true; 6];
        e.aufnehmen([0.; 3]);
        e.auftrag(&s, None).unwrap().anwenden(&mut s, &mut w);
        e.abbrechen();
        e.art = Art::Kraft;
        e.fall = "Q".into();
        e.v = [0., 0., -5.];
        e.aufnehmen([4., 0., 0.]);
        e.auftrag(&s, w.as_deref())
            .unwrap()
            .anwenden(&mut s, &mut w);
        let m = s.netz(&p).unwrap();
        let l = crate::fem::rechnen(&m, false).unwrap();
        let d = Daten {
            gesamt: None,
            formen: vec![],
            stand: None,
            system: &s,
            p: &p,
            netz: Some(&m),
            lauf: Some(&l),
            probe: None,
            fall: 0,
            vorschau: false,
        };
        let mut k = Raum::default();
        k.modus = Modus::Stab(4);
        let z = Szene::neu(&k, &d, None, "Q");
        let [a, b] = z.bereich.unwrap();
        assert!(z.stationen >= 13, "{:?}", z.offen);
        assert!((a.abs().max(b.abs()) - 20.).abs() < 1e-6);
        k.modus = Modus::U(3);
        let z = Szene::neu(&k, &d, None, "Q");
        assert!((z.bereich.unwrap()[0] + 2.666666666667).abs() < 1e-5);
        k.modus = Modus::Reaktion;
        let z = Szene::neu(&k, &d, None, "Q");
        assert!(z
            .marken
            .iter()
            .any(|a| a.symbol == "R" && (a.v.unwrap()[2] - 5.).abs() < 1e-7));
        // Gleichlast auf frei drehbarem Einfeldträger. Das innere Maximum
        // qL²/8 muss trotz verschwindender Endmomente in der Farbskala liegen.
        s.lasten.clear();
        s.lager[0].fix = [true, true, true, true, false, false];
        s.lager.push(Lager {
            ort: [4., 0., 0.],
            fix: [false, true, true, false, false, false],
            ..Default::default()
        });
        e.abbrechen();
        e.art = Art::Verteilt;
        e.auftrag(&s, w.as_deref())
            .unwrap()
            .anwenden(&mut s, &mut w);
        let m = s.netz(&p).unwrap();
        let l = crate::fem::rechnen(&m, false).unwrap();
        let d = Daten {
            gesamt: None,
            formen: vec![],
            stand: None,
            system: &s,
            p: &p,
            netz: Some(&m),
            lauf: Some(&l),
            probe: None,
            fall: 0,
            vorschau: false,
        };
        k.modus = Modus::Stab(4);
        let z = Szene::neu(&k, &d, None, "Q");
        let [lo, hi] = z.bereich.unwrap();
        assert!((lo.abs().max(hi.abs()) - 10.).abs() < 1e-6);
        assert!(z.obj.iter().any(|a| a.info.contains("x = 2.00000 m")));
        let extrem = k.spitzen.suche(&d, &m, &l, k.modus, 0, w.as_deref(), false);
        let x = [extrem.min.unwrap(), extrem.max.unwrap()]
            .into_iter()
            .max_by(|a, b| a.wert.abs().total_cmp(&b.wert.abs()))
            .unwrap();
        assert!((x.wert.abs() - 10.).abs() < 1e-6 && (x.ort[0] - 2.).abs() < 1e-6 && x.fall == 0);
        let leer = k
            .spitzen
            .suche(&d, &m, &l, k.modus, 0, Some("fehlt"), false);
        assert!(leer.min.is_none() && leer.max.is_none());
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Bezug {
    Flaeche { start: Punkt, basis: [Punkt; 3] },
    Achse { start: Punkt, x: Punkt, len: f64 },
}
impl Bezug {
    fn neu(t: &Körper) -> Option<Self> {
        if t.bogen.is_some() {
            return None;
        }
        if t.flaeche {
            let r = crate::polygon::ringe(t).ok()?;
            let a = super::darstellungsrand(&r).ok()?;
            Some(Self::Flaeche {
                start: r[0][0],
                basis: a.achsen,
            })
        } else {
            let [a, b] = t.punkte?;
            let len = norm(minus(b, a));
            if len < 1e-8 {
                return None;
            }
            Some(Self::Achse {
                start: plus(a, t.versatz.unwrap_or_default()),
                x: einheit(minus(b, a)),
                len,
            })
        }
    }
    fn passend(self, q: Punkt) -> bool {
        use stahl::dot;
        match self {
            Self::Flaeche { start, basis } => dot(minus(q, start), basis[2]).abs() < 1e-7,
            Self::Achse { start, x, len } => {
                let d = minus(q, start);
                norm(kreuz(d, x)) < 1e-7 && (-1e-7..=len + 1e-7).contains(&dot(d, x))
            }
        }
    }
    fn treffen(self, (o, v): (Punkt, Punkt), r: f64) -> Option<Punkt> {
        use stahl::dot;
        match self {
            Self::Flaeche {
                start,
                basis: [x, y, n],
            } => {
                let k = dot(v, n);
                if k.abs() < 0.015 {
                    return None;
                }
                let delta = minus(o, start);
                let punkt = minus(delta, mal(v, dot(delta, n) / k));
                let snap = |a| mal(a, (dot(a, punkt) / r).round() * r);
                Some(plus(start, plus(snap(x), snap(y))))
            }
            Self::Achse { start, x, len } => {
                let v = einheit(v);
                let d = minus(x, mal(v, dot(x, v)));
                let k = dot(d, d);
                if k < 1e-5 {
                    return None;
                }
                let a = dot(d, minus(o, start)) / k;
                if !(-r..=len + r).contains(&a) {
                    return None;
                }
                Some(plus(start, mal(x, ((a / r).round() * r).clamp(0., len))))
            }
        }
    }
}
