use super::*;
use crate::design::{INK, RED, TEAL, WARNUNG};
use eframe::egui::{self, Ui};
#[derive(Default)]
pub struct Sicht {
    projekt: Option<Bezug>,
    seite: usize,
    index: usize,
    pos: usize,
    datei: String,
    ziel: String,
    info: String,
    vorschau: Option<Eingabe>,
    isoliert: bool,
}
fn text(ui: &mut Ui, l: &str, t: &mut String) {
    ui.horizontal_wrapped(|ui| {
        ui.label(l);
        ui.add(
            egui::TextEdit::singleline(t)
                .desired_width(270.)
                .char_limit(2048)
                .hint_text("offen"),
        );
    });
}
fn zahl(ui: &mut Ui, l: &str, x: &mut f64) {
    ui.label(l);
    ui.add(egui::DragValue::new(x).speed(0.1).max_decimals(6));
}
fn paar(ui: &mut Ui, l: &str, p: &mut P) {
    ui.horizontal_wrapped(|ui| {
        zahl(ui, l, &mut p[0]);
        zahl(ui, "/", &mut p[1]);
    });
}
fn optional<T: Default>(ui: &mut Ui, l: &str, a: &mut Option<T>) {
    let mut b = a.is_some();
    if ui.checkbox(&mut b, l).changed() {
        *a = b.then(T::default)
    }
}
fn grund(ui: &mut Ui, d: &mut Detail, m: &Modell) {
    text(ui, "Plannummer", &mut d.nummer);
    text(ui, "Index", &mut d.index);
    text(ui, "Stahlgüte", &mut d.stahl);
    text(
        ui,
        "Nationale Regeln · Ausgabe und Abschnitte",
        &mut d.regel,
    );
    text(
        ui,
        "Kontur, Knoten, Deckung und Verbund · Beleg",
        &mut d.beleg,
    );
    ui.horizontal_wrapped(|ui| {
        zahl(ui, "kg/m³", &mut d.dichte);
        zahl(ui, "Licht min mm", &mut d.licht);
        zahl(ui, "Rolle min D/Ø", &mut d.form_min)
    });
    ui.label("Lokale Koordinaten in mm · w ab Vorderseite, Lagen relativ zur Mittelebene");
    ui.horizontal_wrapped(|ui| {
        for (j, k) in d.rand.iter_mut().enumerate() {
            zahl(ui, ["u min", "u max", "v min", "v max"][j], k)
        }
    });
    for h in eisen::loecher(m) {
        ui.label(format!(
            "Öffnung u {} … {}, v {} … {}",
            h[0], h[1], h[2], h[3]
        ));
    }
    for (i, k) in m.knoten.iter().enumerate() {
        let [x, y, _] = ort(m, i);
        paar(
            ui,
            &format!("K{} {} ({x:.1}, {y:.1}) · b / h", i + 1, k.name),
            &mut d.knoten[i],
        );
        if let Some(a) = &k.pressung {
            ui.label(format!(
                "Druckplatte {:?} · Verteilung {:?} · Tiefe {}",
                a.breite, a.verteilung, a.tiefe
            ));
        }
    }
    for (i, s) in m.staebe.iter().enumerate() {
        ui.label(format!(
            "S{} · K{} → K{} · {}",
            i + 1,
            s.a + 1,
            s.b + 1,
            if s.zug {
                format!("{} Ø{} · Anker {:?} mm", s.anzahl, s.d, s.laenge)
            } else {
                format!("Druck · Breiten {:?} mm", s.breite)
            }
        ));
    }
}
fn gruppe(ui: &mut Ui, m: &Modell, d: &mut Detail, j: &mut usize) {
    ui.horizontal_wrapped(|ui| {
        if d.positionen.len() < 256 && ui.button("+ Position").clicked() {
            *j = d.positionen.len();
            d.positionen.push(Gruppe::default())
        }
        for (i, g) in d.positionen.iter().enumerate() {
            ui.selectable_value(j, i, format!("P{} {}", i + 1, g.zweck.name()));
        }
    });
    if d.positionen.is_empty() {
        return;
    }
    *j = (*j).min(d.positionen.len() - 1);
    if d.positionen.len() < 256 && ui.button("Als weitere Lage kopieren").clicked() {
        d.positionen.push(d.positionen[*j].clone());
        *j = d.positionen.len() - 1
    }
    if ui.button("Position entfernen").clicked() {
        d.positionen.remove(*j);
        return;
    }
    let g = &mut d.positionen[*j];
    ui.push_id(*j, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label("Zuordnung");
            for z in zwecke(m) {
                let name = z.name();
                if ui.selectable_value(&mut g.zweck, z, name).changed() {
                    *g = Gruppe {
                        zweck: g.zweck.clone(),
                        ..Default::default()
                    }
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            zahl(ui, "Ø", &mut g.d);
            ui.label("Anzahl");
            ui.add(egui::DragValue::new(&mut g.n).range(0..=128));
            zahl(ui, "Achsabstand", &mut g.teilung)
        });
        let ring = matches!(g.zweck, Zweck::Schlaufe(_));
        ui.horizontal_wrapped(|ui| {
            zahl(
                ui,
                if ring {
                    "Rand zur Ringachse"
                } else if matches!(g.zweck, Zweck::Knoten(_, 1)) {
                    "Gruppenmitte quer zur Last"
                } else {
                    "Gruppenmitte w − t/2"
                },
                &mut g.lage,
            )
        });
        match g.zweck {
            Zweck::Zug(_) => {
                ui.horizontal_wrapped(|ui| zahl(ui, "Versatz links von A → B", &mut g.versatz));
                paar(ui, "Überstand ab Knotenmitte A / B", &mut g.ende);
                optional(
                    ui,
                    "Übergreifungsstoß · alle Stäbe dieser Lage",
                    &mut g.ueber,
                );
                if let Some(s) = &mut g.ueber {
                    ui.horizontal_wrapped(|ui| {
                        zahl(ui, "Mitte ab Stabanfang", &mut s.mitte);
                        zahl(ui, "Länge", &mut s.laenge);
                        zahl(ui, "Sprung w", &mut s.sprung);
                        zahl(ui, "Minimum", &mut s.min);
                        zahl(ui, "α6", &mut s.alpha6)
                    });
                    text(ui, "Anteil, Versatz und Querhalt", &mut s.beleg)
                }
            }
            Zweck::Frei => {
                paar(ui, "Start u / v", &mut g.anfang);
                paar(ui, "Ende u / v", &mut g.ende)
            }
            Zweck::Schlaufe(v) => {
                paar(
                    ui,
                    if v {
                        "Ringmitte u / v · Folge nach −u"
                    } else {
                        "Ringmitte u / v · Folge nach +v"
                    },
                    &mut g.anfang,
                );
                ui.horizontal_wrapped(|ui| {
                    zahl(ui, "Halbe Achsweite", &mut g.halb);
                    zahl(ui, "Rolle", &mut g.haken[0].rolle)
                });
                ui.label("Geschlossener geschweißter Ring · Nahtnachweis separat");
            }
            _ => {
                ui.horizontal_wrapped(|ui| {
                    zahl(ui, "Ab Knoten in Druckrichtung", &mut g.abstand);
                    zahl(ui, "Halbe Gerade", &mut g.halb)
                });
            }
        }
        if !ring {
            for (i, h) in g.haken.iter_mut().enumerate() {
                ui.push_id(i, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(if i == 0 { "Ende A" } else { "Ende B" });
                        for a in [0, 90, -90, 135, -135, 180, -180] {
                            if ui
                                .selectable_value(&mut h.winkel, a, format!("{a}°"))
                                .changed()
                                && a == 0
                            {
                                *h = Haken::default()
                            }
                        }
                    });
                    if h.winkel != 0 {
                        ui.horizontal_wrapped(|ui| {
                            zahl(ui, "Rolle", &mut h.rolle);
                            zahl(ui, "Schenkel", &mut h.schenkel);
                            zahl(ui, "a_b", &mut h.ab);
                            zahl(ui, "anrechenbare Zugabe", &mut h.wirksam)
                        });
                    }
                });
            }
        }
        text(ui, "Beleg für Verlegung, Verbund und Enden", &mut g.beleg);
    });
}
fn zusatz(ui: &mut Ui, m: &Modell, d: &mut Detail) {
    optional(ui, "Netz auf beiden Seiten", &mut d.netz);
    if let Some(a) = &mut d.netz {
        ui.horizontal_wrapped(|ui| {
            zahl(ui, "Ø", &mut a.d);
            zahl(ui, "s max", &mut a.s);
            zahl(ui, "Achsrand", &mut a.rand);
            zahl(ui, "Lagenversatz", &mut a.lage);
            zahl(ui, "min mm²/m", &mut a.min)
        });
        text(ui, "9.7 · Wanddicke und Netz", &mut a.beleg)
    }
    if m.konsole {
        optional(
            ui,
            "Konsolenbügel nach belegter Projektregel",
            &mut d.konsole,
        );
        if let Some(a) = &mut d.konsole {
            ui.label("DE · J.3 gestrichen. AT · nationale Anwendung belegen. Hier nur lokales v als Vertikale.");
            ui.horizontal_wrapped(|ui| {
                for (j, k) in m.knoten.iter().enumerate() {
                    ui.selectable_value(&mut a.knoten, j, format!("Last K{} {}", j + 1, k.name));
                }
            });
            ui.horizontal_wrapped(|ui| {
                for (j, s) in m.staebe.iter().enumerate() {
                    if s.zug {
                        ui.selectable_value(&mut a.zug, j, format!("Hauptzug Z{}", j + 1));
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                zahl(ui, "ac", &mut a.ac);
                zahl(ui, "hc", &mut a.hc);
                zahl(ui, "z", &mut a.z);
                zahl(ui, "k1", &mut a.k1);
                zahl(ui, "k2", &mut a.k2);
                zahl(ui, "VRd,c kN", &mut a.vrd)
            });
            text(ui, "Ansatz und Anwendungsgrenzen", &mut a.beleg)
        }
    }
}
fn zeichnen(ui: &mut Ui, m: &Modell, d: &Detail, e: &Ergebnis, cut: bool) {
    let [l, r, b, t] = d.rand;
    let (l, r) = if cut { (0., m.dicke) } else { (l, r) };
    ui.strong(if cut {
        "Schnitt A–A · w/v"
    } else {
        "Ansicht u/v"
    });
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width().max(40.), 265.),
        egui::Sense::hover(),
    );
    let p = ui.painter_at(rect);
    let scale = ((rect.width() - 30.) as f64 / (r - l)).min(235. / (t - b));
    let map = |[x, y]: P| {
        rect.center()
            + egui::vec2(
                ((x - (l + r) / 2.) * scale) as f32,
                (((t + b) / 2. - y) * scale) as f32,
            )
    };
    let mut labels = BTreeSet::new();
    for (path, pos, dia) in ausgabe::bild(m, d, e, cut) {
        let col = if dia == 0. { INK } else { TEAL };
        let w = (dia * scale).max(1.) as f32;
        let a = map(path[0]);
        if path.len() == 1 {
            p.circle_filled(a, w / 2., col);
        } else {
            for s in path.windows(2) {
                p.line_segment([map(s[0]), map(s[1])], egui::Stroke::new(w, col));
            }
        }
        if !pos.starts_with('N') && labels.insert(pos.clone()) {
            p.text(
                a,
                egui::Align2::LEFT_BOTTOM,
                pos,
                egui::FontId::proportional(11.),
                INK,
            );
        }
    }
}
impl Sicht {
    #[cfg(test)]
    pub(super) fn test_seite(&mut self, n: usize) {
        self.seite = n
    }
    pub(crate) fn wahl(&mut self, p: &Plan, v: Option<&Eingabe>, id: &str, modell: Option<usize>) {
        let Some(b) = v.and_then(|v| v.daten(p).ok()) else {
            return;
        };
        if let Some(i) = modell
            .filter(|i| b.modelle.get(*i).is_some_and(|m| m.bauteil == id))
            .or_else(|| b.modelle.iter().position(|m| m.bauteil == id))
        {
            self.projekt = Some(p.bezug.clone());
            self.index = i;
            self.pos = 0;
        }
    }
    pub(crate) fn index(&self) -> usize {
        self.index
    }
    pub(crate) fn bauteil(&self, p: &Plan, v: Option<&Eingabe>) -> Option<String> {
        Some(v?.daten(p).ok()?.modelle.get(self.index)?.bauteil.clone())
    }
    pub fn zeigen(&mut self, ui: &mut Ui, p: &Plan, v: &mut Option<Eingabe>) {
        if self.projekt.as_ref() != Some(&p.bezug) {
            *self = Self {
                projekt: Some(p.bezug.clone()),
                ..Default::default()
            }
        }
        ui.heading("Zugbänder und Knoten");
        if p.eigen() {
            ui.checkbox(
                &mut self.isoliert,
                "Nur als isoliertes Rechenbeispiel ohne PLAN verwenden",
            );
        }
        if v.is_none() || self.seite == 0 {
            text(ui, "STRUCT-Bericht", &mut self.datei);
            ui.horizontal_wrapped(|ui| {
                #[cfg(windows)]
                if ui.button("Datei wählen").clicked() {
                    if let Some(f) = rfd::FileDialog::new()
                        .add_filter("STRUCT", &["json"])
                        .pick_file()
                    {
                        self.datei = f.display().to_string();
                        self.vorschau = None
                    }
                }
                if ui
                    .add_enabled(
                        !p.eigen() || self.isoliert,
                        egui::Button::new("Bericht prüfen"),
                    )
                    .clicked()
                {
                    self.vorschau = None;
                    let path = Path::new(self.datei.trim());
                    let res = std::fs::metadata(path)
                        .map_err(|e| e.to_string())
                        .and_then(|f| check(f.len() <= 64 * 1024 * 1024, "Bericht zu groß"))
                        .and_then(|_| std::fs::read(path).map_err(|e| e.to_string()))
                        .and_then(|x| import::neu(&x, p));
                    match res {
                        Ok(x) => {
                            self.vorschau = Some(x);
                            self.info.clear()
                        }
                        Err(e) => self.info = e,
                    }
                }
            });
            if let Some(x) = &self.vorschau {
                let t = &x.quelle["strutTieDesign"];
                ui.label(format!(
                    "{} · {} · {} · {} Modelle · {}",
                    x.quelle["source"]["projekt_id"],
                    t["input"]["land"],
                    t["input"]["region"],
                    x.details.len(),
                    t["run"]
                ));
                for a in t["models"].as_array().unwrap() {
                    ui.label(format!(
                        "{} · {} · {} STR-Fälle",
                        a["name"],
                        a["memberId"],
                        a["cases"].as_array().unwrap().len()
                    ));
                }
                if t["input"]["probe"] == true {
                    ui.colored_label(WARNUNG, "Synthetische Prüfannahmen");
                }
                let mut neu = x.clone();
                let mut erhalten = 0;
                if let Some(alt) = v.as_ref() {
                    if let (Ok(a), Ok(b)) = (alt.daten(p), x.daten(p)) {
                        for (i, m) in b.modelle.iter().enumerate() {
                            if let Some(j) = a.modelle.iter().position(|k| k.stand == m.stand) {
                                neu.details[i] = alt.details[j].clone();
                                erhalten += 1
                            }
                        }
                    }
                }
                ui.label(format!("Unveränderte Modelle mit Details · {erhalten}. Übrige bisherige Details werden ersetzt."));
                if ui
                    .add_enabled(
                        !p.eigen() || self.isoliert,
                        egui::Button::new("Diesen Stand übernehmen"),
                    )
                    .clicked()
                {
                    *v = Some(neu);
                    self.vorschau = None;
                    self.index = 0;
                    self.seite = 1
                } else if ui.button("Abbrechen").clicked() {
                    self.vorschau = None
                }
            }
        }
        if !self.info.is_empty() {
            ui.label(&self.info);
        }
        let Some(v) = v else { return };
        let b = match v.daten(p) {
            Ok(b) => b,
            Err(s) => {
                ui.colored_label(RED, s);
                return;
            }
        };
        ui.horizontal_wrapped(|ui| {
            for (i, m) in b.modelle.iter().enumerate() {
                if ui
                    .selectable_value(&mut self.index, i, format!("{} · {}", m.bauteil, m.name))
                    .changed()
                {
                    self.pos = 0
                }
            }
        });
        self.index = self.index.min(b.modelle.len() - 1);
        let i = self.index;
        let m = &b.modelle[i];
        ui.label(format!(
            "{} · {} · {} · t {} mm · c {} mm · fck {} / fyk {} MPa",
            if b.probe {
                "TEST"
            } else if p.eigen() {
                "Isoliert"
            } else {
                "PLAN"
            },
            b.land,
            b.region,
            m.dicke,
            m.deckung,
            m.fck,
            m.fyk
        ));
        ui.horizontal_wrapped(|ui| {
            for (j, title) in [
                "Quelle",
                "Geometrie",
                "Positionen",
                "Netz und Bügel",
                "Prüfung",
                "Plan und Liste",
            ]
            .iter()
            .enumerate()
            {
                ui.selectable_value(&mut self.seite, j, *title);
            }
        });
        let d = &mut v.details[i];
        let alt = d.clone();
        match self.seite {
            0 => {
                for s in [
                    &b.norm,
                    &b.geltung,
                    &b.beleg,
                    &m.geometrie,
                    &m.bewehrung,
                    &m.details,
                    &m.stand,
                ] {
                    ui.label(s);
                }
                ui.label(format!(
                    "STRUCT · {} · {}",
                    v.quelle["source"]["projekt_id"], v.quelle["run"]
                ));
            }
            1 => grund(ui, d, m),
            2 => gruppe(ui, m, d, &mut self.pos),
            3 => zusatz(ui, m, d),
            5 => {
                ui.horizontal_wrapped(|ui| {
                    zahl(ui, "Schnitt u", &mut d.schnitt);
                    zahl(ui, "Maßstab 1 /", &mut d.massstab)
                });
            }
            _ => (),
        }
        if *d != alt {
            d.stand.clear();
            self.info.clear()
        }
        match rechnen::rechnen(v, &b, i) {
            Err(s) => {
                ui.colored_label(WARNUNG, s);
            }
            Ok(e) => {
                let d = &mut v.details[i];
                ui.label(format!(
                    "{} Stäbe · {:.3} kg · {} Konflikte · {} offen",
                    e.staebe.len(),
                    e.kg,
                    e.fehler.len(),
                    e.offen.len()
                ));
                if self.seite > 0 {
                    zeichnen(ui, m, d, &e, false)
                }
                for s in e.fehler.iter().take(if self.seite == 4 { 200 } else { 4 }) {
                    ui.colored_label(RED, s);
                }
                if self.seite >= 4 {
                    for s in &e.offen {
                        ui.colored_label(WARNUNG, s);
                    }
                }
                if self.seite == 4 {
                    if ui
                        .button("Detailstand als geprüft markieren · keine Freigabe")
                        .clicked()
                    {
                        d.stand = d.schluessel(&v.pruefwert)
                    }
                    if !d.stand.is_empty() && ui.button("Markierung entfernen").clicked() {
                        d.stand.clear()
                    }
                    for s in &e.nachweis {
                        ui.label(s);
                    }
                }
                if self.seite == 5 {
                    zeichnen(ui, m, d, &e, true);
                    ui.collapsing("Stahlliste", |ui| {
                        for (j, s) in e.staebe.iter().enumerate() {
                            ui.label(format!(
                                "{} · {} {} Ø{} · {} · {:.2} mm · {:.3} kg",
                                j + 1,
                                s.pos,
                                s.zuordnung,
                                s.d,
                                s.form,
                                s.mm,
                                s.kg
                            ));
                        }
                    });
                    text(ui, "Neue Datei", &mut self.ziel);
                    ui.horizontal_wrapped(|ui| {
                        #[cfg(windows)]
                        for ext in ["html", "json", "dxf", "csv"] {
                            if ui.button(ext).clicked() {
                                if let Some(path) = rfd::FileDialog::new()
                                    .add_filter(ext, &[ext])
                                    .set_file_name(format!("Zugbandplan.{ext}"))
                                    .save_file()
                                {
                                    self.ziel = path.display().to_string()
                                }
                            }
                        }
                        if ui.button("Alle Modelle als Entwurf ausgeben").clicked() {
                            self.info = match ausgeben(Path::new(self.ziel.trim()), p, v) {
                                Ok(()) => format!("Gespeichert · {}", self.ziel),
                                Err(s) => s,
                            }
                        }
                    });
                }
            }
        }
    }
}

impl Sicht {
    pub(crate) fn gesamtlauf(
        &mut self,
        p: &Plan,
        bytes: &[u8],
        _wahl: Option<&str>,
    ) -> Result<(), String> {
        self.vorschau = None;
        let neu = import::neu(bytes, p)?;
        self.info.clear();
        self.projekt = Some(p.bezug.clone());
        self.vorschau = Some(neu);
        Ok(())
    }
}
