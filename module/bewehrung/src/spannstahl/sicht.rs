use super::*;
use crate::design::{INK, RED, TEAL, WARNUNG};
use eframe::egui::{self, Ui};
#[derive(Default)]
pub struct Sicht {
    cache: Option<(String, std::sync::Arc<R<Ergebnis>>)>,
    projekt: Option<Bezug>,
    seite: usize,
    index: usize,
    pos: usize,
    station: usize,
    view: usize,
    dreh: f32,
    zoom: f32,
    loeschen: bool,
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
macro_rules! zahlen{($ui:expr,$v:ident,$($k:ident:$l:expr),+)=>{ $ui.horizontal_wrapped(|ui|{$(zahl(ui,$l,&mut $v.$k);)+}); }}
fn anzahl(ui: &mut Ui, n: &mut usize) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Anzahl");
        ui.add(egui::DragValue::new(n));
    });
}
fn liste<T: Default + Clone>(
    ui: &mut Ui,
    a: &mut Vec<T>,
    l: &str,
    limit: usize,
    mut edit: impl FnMut(&mut Ui, &mut T),
) {
    let mut remove = None;
    let mut copy = None;
    let mut mov = None;
    let count = a.len();
    for (i, v) in a.iter_mut().enumerate() {
        ui.push_id((l, i), |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.strong(format!("{l} {}", i + 1));
                if i > 0 && ui.button("Nach vorn").clicked() {
                    mov = Some(i)
                }
                if count < limit && ui.button("Kopieren").clicked() {
                    copy = Some(i)
                }
                if ui.button("Entfernen").clicked() {
                    remove = Some(i)
                }
            });
            edit(ui, v);
            ui.separator();
        });
    }
    if let Some(i) = remove {
        a.remove(i);
    } else if let Some(i) = copy {
        a.insert(i + 1, a[i].clone())
    } else if let Some(i) = mov {
        a.swap(i, i - 1)
    }
    if count < limit && ui.button(format!("+ {l}")).clicked() {
        a.push(T::default())
    }
}
fn kern(ui: &mut Ui, b: &mut Balken) {
    let k = &mut b.kern;
    if b.quelle.is_none() {
        text(ui, "Träger-ID", &mut k.id)
    }
    ui.horizontal_wrapped(|ui| {
        for (land, norm) in [("DE", DE), ("AT", AT)] {
            if ui
                .selectable_value(&mut k.land, land.to_string(), land)
                .changed()
            {
                k.norm = norm.into();
                k.press = if land == "DE" {
                    Regeln::de().press
                } else {
                    [0.; 2]
                };
                b.detail.gamma = 0.;
                k.gs = 0.;
                k.beleg.clear();
                k.region.clear();
                b.detail.quelle.clear()
            }
        }
    });
    ui.label(&k.norm);
    text(ui, "Bundesland", &mut k.region);
    text(ui, "Geltung und Quellen", &mut k.beleg);
    text(ui, "Spannsystem und Zulassung", &mut k.system);
    text(ui, "Beton, Spannzeit und Übertragung", &mut k.beton);
    zahlen!(ui,k,b:"Breite",h:"Höhe",l:"Länge",fck:"fck",fck0:"fck(t₀)",fyk:"fyk",gs:"γs");
    if k.land == "AT" {
        paar(ui, "Pressenfaktoren fpk / fp0,1", &mut k.press)
    }
    paar(ui, "Passiver Modellstahl oben / unten mm²", &mut k.stahl);
    paar(ui, "Achsrand oben / unten", &mut k.abstand);
    zahlen!(ui,k,fpk:"fpk",fp01:"fp0,1",ap:"Ap je Kabel mm²",rohr:"Hüllrohr außen Ø",rand:"Rohrdeckung",licht:"Rohrlicht min",radius:"R min in m",anker:"Ankergrenze kN",achse:"Ankerachse min",anker_rand:"Ankerrand min");
    ui.horizontal_wrapped(|ui| {
        for (i, z) in k.profil.iter_mut().enumerate() {
            zahl(ui, ["Tiefe A", "Mitte", "B"][i], z)
        }
    });
    liste(ui, &mut k.gruppen, "Spannschritt", 16, |ui, g| {
        text(ui, "Gruppe", &mut g.name);
        ui.horizontal_wrapped(|ui| {
            if ui.checkbox(&mut g.paar, "Symmetrisches Paar").changed() {
                g.seite = 0.
            }
            if g.paar {
                zahl(ui, "Seitenversatz", &mut g.seite)
            }
            ui.checkbox(&mut g.von_b, "Von B spannen");
            zahl(ui, "kN je Kabel", &mut g.kraft);
            let mut slip = g.schlupf.is_some();
            if ui.checkbox(&mut slip, "Schlupf bekannt").changed() {
                g.schlupf = slip.then_some(0.)
            }
            if let Some(x) = &mut g.schlupf {
                zahl(ui, "mm", x)
            }
        });
    })
}
fn plan(ui: &mut Ui, d: &mut Detail, k: &Kern) {
    text(ui, "Plannummer", &mut d.nummer);
    text(ui, "Index", &mut d.index);
    text(ui, "Güten Beton- und Spannstahl", &mut d.guete);
    text(ui, "Nationale Abschnitte und Eingabebeleg", &mut d.quelle);
    zahlen!(ui,d,korn:"Größtkorn",deckung:"Deckung",frei:"Licht zu Rohr und Anker",rohrlicht:"Licht Rohr/Rohr",rho:"Betonstahl kg/m³");
    ui.label("Litzen je Kabel");
    anzahl(ui, &mut d.litzen);
    zahlen!(ui,d,litze:"Einzelfläche mm²",kg_m:"Gesamtes Kabel kg/m",spannung:"σs Spaltzug max MPa",rolle_min:"Dmin / Ø",naht:"Nahtwiderstand kN",umlenkung:"Umlenkwiderstand kN/m");
    if k.land == "DE" {
        ui.label("DE · 2.4.2.2 (3) · γP = 1,35 für Spaltzug");
    } else {
        zahlen!(ui,d,gamma:"γP Spaltzug");
    }
    text(
        ui,
        "Sonderringe · Naht, Zulässigkeit und Beleg",
        &mut d.nahtbeleg,
    );
    text(ui, "Umlenkung und Halterung", &mut d.umlenkbeleg);
    paar(ui, "Innere Auflagerkanten ab A / B", &mut d.auflager)
}
fn ende(ui: &mut Ui, a: &mut Ende) {
    text(
        ui,
        "Ankersystem, Zulassung, Modell und Lastpfad",
        &mut a.beleg,
    );
    paar(ui, "Ankerraum Breite / Höhe", &mut a.platte);
    zahlen!(ui,a,netto:"Nettofläche mm²",tiefe:"Tiefe",sigma:"Pressung max MPa",beta:"Ausbreitung β °",zone:"Endzone ab Stirnseite",max_s:"Raster max",anker_kg:"kg je Anker");
    paar(ui, "Zuschnittzugaben Festanker / Spannanker", &mut a.zugabe);
    paar(ui, "Verteilung Einzelanker y / z", &mut a.breite);
    paar(ui, "Verteilung Block y / z", &mut a.hoehe);
    paar(ui, "Einzelanker TEd min y / z kN", &mut a.teilkraft);
    paar(ui, "Block TEd min y / z kN", &mut a.gesamt);
    paar(ui, "Zulassung As min Einzelanker y / z mm²", &mut a.min_as);
    for (i, r) in [&mut a.ringe, &mut a.block].into_iter().enumerate() {
        ui.push_id(i,|ui|{
ui.strong(["Je Kabel, der Tiefe folgend","Gesamtblock, zentrisch"][i]);anzahl(ui,&mut r.n);
zahlen!(ui,r,erste:"Erste Achse ab Stirnseite",s:"s",b:"Achsbreite",h:"Achshöhe",d:"Ø",rolle:"Rolle");});
    }
}
fn passiv(ui: &mut Ui, d: &mut Detail) {
    liste(ui, &mut d.lagen, "Längslage", 64, |ui, a| {
        ui.checkbox(&mut a.unten, "Unten");
        anzahl(ui, &mut a.n);
        zahlen!(ui,a,d:"Ø",z:"Achsrand z",y:"Achsrand y",von:"x Start",bis:"x Ende",sigma:"σsd MPa",fbd:"fbd MPa");
        paar(ui, "Verankerung min A / B", &mut a.lb);
        text(ui, "Quelle und Verankerung", &mut a.beleg)
    });
    liste(ui, &mut d.buegel, "Bügelbereich", 64, |ui, a| {
        zahlen!(ui,a,von:"x Start",bis:"x Ende",s:"s max",d:"Ø",rolle:"Rolle");
        paar(ui, "Achsrand y / z", &mut a.rand);
        text(ui, "Vorgabe und Beleg", &mut a.beleg)
    })
}
fn quelle(ui: &mut Ui, r: &Referenz, j: &mut usize) {
    ui.label(format!(
        "{} · {} · {} · {}",
        r.quelle.projekt_id, r.quelle.revision, r.systemrevision, r.run
    ));
    ui.label(format!(
        "Reibung μ {} · Welligkeit {} /m · φ {} · {} h · {}",
        r.eingabe.mu,
        r.eingabe.k.unwrap_or_default(),
        r.eingabe.phi,
        r.eingabe.stunden,
        r.eingabe.verlust
    ));
    if r.annahme {
        ui.colored_label(WARNUNG, "Synthetische Annahmen ohne Projektgeltung");
    }
    for a in &r.offen {
        ui.colored_label(WARNUNG, a);
    }
    for f in &r.faelle {
        ui.label(format!(
            "{} · {} · η {:.4} bei {:.1} mm {} · {} Verletzungen der Dekompression",
            f.name, f.art, f.eta, f.x, f.seite, f.anzahl
        ));
    }
    if !r.stationen.is_empty() {
        *j = (*j).min(r.stationen.len() - 1);
        ui.horizontal_wrapped(|ui| {
            ui.label("Station ab 0");
            ui.add(egui::DragValue::new(j).range(0..=r.stationen.len() - 1));
        });
        let s = &r.stationen[*j];
        ui.strong(format!(
            "x {:.2} · {} · z {:.2} · P₀ {:.2} / Pmt {:.2} kN",
            s.x, s.seite, s.z, s.p0, s.pmt
        ));
        for (g, v) in s.gruppen.iter().enumerate() {
            ui.label(format!("{} · vor/nach Setzen {:.2}/{:.2} kN · Reibung {:.2}, Setzen {:.2}, elastisch {:.2} kN · Kriechen {:.2}, Schwinden {:.2}, Relaxation {:.2} MPa · wirksam {:.2} kN",r.ursprung.gruppen[g].name,v.vor,v.nach,v.reibung,v.setzen,v.elastisch,v.kriechen,v.schwinden,v.relaxation,v.wirksam));
        }
    }
}
impl Sicht {
    fn bild(&mut self, ui: &mut Ui, b: &Balken, e: &Ergebnis) {
        let k = &b.kern;
        ui.horizontal_wrapped(|ui| {
            for (i, l) in ["Ansicht", "Schnitt", "Raum", "Draufsicht"]
                .iter()
                .enumerate()
            {
                ui.selectable_value(&mut self.view, i, *l);
            }
            if self.view == 2 {
                ui.add(egui::Slider::new(&mut self.dreh, -3.14..=3.14).text("Drehung"));
            }
            ui.add(egui::Slider::new(&mut self.zoom, 1. ..=10.).text("Zoom"));
            self.pos = self.pos.min(e.pos.len() - 1);
            ui.label("Position ab 1");
            let mut j = self.pos + 1;
            ui.add(egui::DragValue::new(&mut j).range(1..=e.pos.len()));
            self.pos = j - 1;
        });
        let a = &e.pos[self.pos];
        ui.label(format!(
            "{} · {} · {} · Zuschnitt {:.1} mm · {:.3} kg",
            a.nr, a.art, a.text, a.laenge, a.kg
        ));
        let x = b.detail.schnitt;
        let (rc, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 245.), egui::Sense::hover());
        let w = ui.painter_at(rc);
        let (s, c) = (self.dreh as f64 + 0.6).sin_cos();
        let proj = |[x, y, z]: Punkt| match self.view {
            1 => [y, z],
            2 => [x * c - y * s, z * 0.9 - (x * s + y * c) * 0.43],
            3 => [x, y],
            _ => [x, z],
        };
        let ext = proj([k.l, k.b, k.h].map(f64::abs));
        let [dx, dy] = match self.view {
            2 => [
                k.l * c.abs() + k.b * s.abs(),
                k.h + 0.43 * (k.l * s.abs() + k.b * c.abs()),
            ],
            _ => ext,
        };
        let f = ((rc.width() - 16.) / dx as f32).min(225. / dy as f32);
        let center = proj([
            if self.view == 1 {
                k.l / 2.
            } else {
                k.l / 2. + (x - k.l / 2.) * (1. - 1. / self.zoom.max(1.) as f64)
            },
            k.b / 2.,
            k.h / 2.,
        ]);
        let pt = |p: P| {
            rc.center()
                + egui::vec2((p[0] - center[0]) as f32, (p[1] - center[1]) as f32)
                    * f
                    * self.zoom.max(1.)
        };
        let draw = |a: P, b: P, d: f64, color| {
            let width = (d as f32 * f * self.zoom.max(1.)).max(0.8);
            if a == b {
                w.circle_filled(pt(a), width / 2., color);
            } else {
                w.line_segment([pt(a), pt(b)], (width, color));
            }
        };
        for (a, b, col) in std::iter::once(([0.; 3], [k.l, k.b, k.h], INK))
            .chain(e.anker.iter().map(|t| (t.von, t.bis, WARNUNG)))
        {
            if self.view != 1 || (x >= a[0] && x <= b[0]) {
                for [u, v] in ausgabe::kanten(a, b) {
                    draw(proj(u), proj(v), 0., col)
                }
            }
        }
        for q in e.pos.iter().filter(|q| q.nr != a.nr).chain([a]) {
            let col = if q.nr == a.nr {
                RED
            } else if q.art == "Spannstahl" {
                TEAL
            } else {
                INK.gamma_multiply(0.53)
            };
            if self.view == 1 {
                for [u, v] in ausgabe::schnitt(q, x) {
                    draw(u, v, q.d, col)
                }
            } else {
                for pair in q.achse.windows(2) {
                    draw(proj(pair[0]), proj(pair[1]), q.d, col)
                }
            }
        }
        if self.view != 1 {
            draw(proj([x, 0., 0.]), proj([x, k.b, k.h]), 0., RED)
        }
    }
    #[cfg(test)]
    pub(super) fn seite(&mut self, i: usize) {
        self.seite = i;
    }
    pub(crate) fn wahl(&mut self, p: &Plan, v: Option<&Eingabe>, id: &str) {
        if let Some(i) = v.and_then(|e| e.liste.iter().position(|f| f.kern.id == id)) {
            self.projekt = Some(p.bezug.clone());
            if self.zoom == 0. {
                self.zoom = 1.;
            }
            self.index = i;
            self.pos = 0;
            self.station = 0;
            self.loeschen = false;
            if self.seite == 0 {
                self.seite = 1;
            }
        }
    }
    pub(crate) fn aktiv<'a>(&self, v: Option<&'a Eingabe>) -> Option<&'a str> {
        Some(v?.liste.get(self.index)?.kern.id.as_str())
    }
    pub fn zeigen(&mut self, ui: &mut Ui, p: &Plan, v: &mut Option<Eingabe>) {
        if self.projekt.as_ref() != Some(&p.bezug) {
            *self = Self {
                projekt: Some(p.bezug.clone()),
                zoom: 1.,
                ..Default::default()
            }
        }
        ui.heading("Spannstahl und Ankerzonen");
        if v.as_ref().is_some_and(|x| !x.passt(p)) {
            ui.colored_label(RED, "Entwurf gehört zu anderer Revision");
            return;
        }
        if v.is_some() {
            ui.horizontal_wrapped(|ui| {
                for (i, l) in [
                    "Quelle",
                    "Träger und Kabel",
                    "Plan",
                    "Anker A",
                    "Anker B",
                    "Betonstahl",
                    "Prüfung",
                    "Ausgabe",
                ]
                .iter()
                .enumerate()
                {
                    ui.selectable_value(&mut self.seite, i, *l);
                }
            });
        }
        if self.seite == 0 || v.is_none() {
            if p.eigen() {
                ui.checkbox(&mut self.isoliert, "Isolierter Entwurf ohne PLAN-Zuordnung");
                if self.isoliert && ui.button("Manuellen Träger ergänzen").clicked() {
                    let z = v.get_or_insert_with(|| Eingabe::neu(p));
                    if z.liste.len() < 16 {
                        self.index = z.liste.len();
                        z.liste.push(Default::default());
                        self.seite = 1;
                        self.vorschau = None;
                    }
                }
            }
            let old = self.datei.clone();
            text(ui, "STRUCT-Bericht", &mut self.datei);
            #[cfg(windows)]
            if ui.button("Bericht wählen").clicked() {
                if let Some(f) = rfd::FileDialog::new()
                    .add_filter("STRUCT", &["json"])
                    .pick_file()
                {
                    self.datei = f.display().to_string()
                }
            }
            if old != self.datei {
                self.vorschau = None
            }
            if ui
                .add_enabled(
                    !p.eigen() || self.isoliert,
                    egui::Button::new("Bericht prüfen"),
                )
                .clicked()
            {
                self.vorschau = None;
                self.info.clear();
                match std::fs::metadata(&self.datei)
                    .map_err(|e| e.to_string())
                    .and_then(|a| check(a.len() <= 96 * 1024 * 1024, "Bericht zu groß"))
                    .and_then(|_| std::fs::read(&self.datei).map_err(|e| e.to_string()))
                    .and_then(|a| import::lesen(p, &a))
                {
                    Ok(z) => self.vorschau = Some(z),
                    Err(e) => self.info = e,
                }
            }
            if let Some(z) = &self.vorschau {
                for b in &z.liste {
                    ui.strong(format!(
                        "{} · {} · {}",
                        b.kern.id, b.kern.land, b.kern.region
                    ));
                    quelle(ui, b.quelle.as_ref().unwrap(), &mut self.station)
                }
                ui.label("Ersetzt alle Spannträger. Details bleiben nur bei identischem Träger und gleicher Quelle erhalten. Prüfung wird zurückgesetzt.");
                if ui
                    .add_enabled(
                        !p.eigen() || self.isoliert,
                        egui::Button::new("Vorschau übernehmen"),
                    )
                    .clicked()
                {
                    let mut z = z.clone();
                    for b in &mut z.liste {
                        if let Some(old) = v.as_ref().and_then(|a| {
                            a.liste.iter().find(|h| {
                                h.kern == b.kern
                                    && h.quelle.as_ref().zip(b.quelle.as_ref()).is_some_and(
                                        |(x, y)| x.quelle == y.quelle && x.modell == y.modell,
                                    )
                            })
                        }) {
                            b.detail = old.detail.clone()
                        }
                    }
                    *v = Some(z);
                    self.index = 0;
                    self.vorschau = None;
                    self.loeschen = false;
                } else if ui.button("Abbrechen").clicked() {
                    self.vorschau = None
                }
            }
        }
        if !self.info.is_empty() {
            ui.label(&self.info);
        }
        let Some(z) = v else { return };
        ui.horizontal_wrapped(|ui| {
            for (i, b) in z.liste.iter().enumerate() {
                if ui
                    .selectable_value(&mut self.index, i, format!("{} · {}", i + 1, b.kern.id))
                    .changed()
                {
                    self.loeschen = false;
                    self.pos = 0;
                    self.info.clear()
                }
            }
        });
        if self.seite == 0
            && ui
                .button(if self.loeschen {
                    "Löschen bestätigen"
                } else {
                    "Träger entfernen"
                })
                .clicked()
        {
            if self.loeschen {
                if self.index < z.liste.len() {
                    z.liste.remove(self.index);
                }
                self.index = 0;
                if z.liste.is_empty() {
                    *v = None;
                }
                self.loeschen = false;
                return;
            }
            self.loeschen = true
        }
        let Some(b) = z.liste.get_mut(self.index) else {
            return;
        };
        ui.label("Entwurf · Maße mm · Spannungen MPa · x ab A, y ab links, z ab OK");
        if let Some(r) = &b.quelle {
            if r.faelle.iter().any(|a| a.deko.is_some()) {
                ui.colored_label(RED, "STRUCT · Dekompression nicht eingehalten");
            }
            if b.kern != r.ursprung {
                ui.colored_label(RED, "Abweichung vom Rechenstand");
                if ui.button("STRUCT-Vorgaben wiederherstellen").clicked() {
                    b.kern = r.ursprung.clone()
                }
            }
            if self.seite == 0 {
                quelle(ui, r, &mut self.station)
            }
        }
        let d = &mut b.detail;
        match self.seite {
            1 => kern(ui, b),
            2 => plan(ui, d, &b.kern),
            3 | 4 => ende(ui, &mut d.enden[self.seite - 3]),
            5 => passiv(ui, d),
            _ => (),
        }
        ui.horizontal_wrapped(|ui| {
            zahl(ui, "Schnitt x", &mut b.detail.schnitt);
            zahl(ui, "Maßstab 1 /", &mut b.detail.massstab);
        });
        let key = hash(b);
        if self.cache.as_ref().is_none_or(|(a, _)| a != &key) {
            self.cache = Some((key, std::sync::Arc::new(b.rechnen(p))))
        }
        let ergebnis = self.cache.as_ref().unwrap().1.clone();
        match ergebnis.as_ref() {
            Err(t) => {
                ui.colored_label(WARNUNG, t);
                return;
            }
            Ok(e) => {
                self.bild(ui, b, &e);
                for t in &e.fehler {
                    ui.colored_label(RED, t);
                }
                for t in &e.offen {
                    ui.colored_label(WARNUNG, t);
                }
                if self.seite >= 6 {
                    for (art, kg) in &e.massen {
                        ui.label(format!("{art} · {kg:.3} kg"));
                    }
                    if ui
                        .add_enabled(
                            e.fehler.is_empty(),
                            egui::Button::new("Detailstand für Entwurf bestätigen"),
                        )
                        .clicked()
                    {
                        b.stand = b.key(p);
                    }
                    ui.collapsing("Rechenweg", |ui| {
                        for t in &e.bericht {
                            ui.label(t);
                        }
                    });
                    ui.collapsing("Positionen", |ui| {
                        for (i, t) in e.pos.iter().enumerate() {
                            ui.selectable_value(
                                &mut self.pos,
                                i,
                                format!(
                                    "{} · {} · {:.1} mm · {:.3} kg",
                                    t.nr, t.text, t.laenge, t.kg
                                ),
                            );
                        }
                    });
                }
            }
        }
        if self.seite == 7 {
            text(ui, "Alle Träger · html, json, csv oder dxf", &mut self.ziel);
            #[cfg(windows)]
            if ui.button("Ziel wählen").clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("Spannplan.html")
                    .save_file()
                {
                    self.ziel = path.display().to_string()
                }
            }
            if ui.button("Entwurf ausgeben").clicked() {
                self.info = ausgeben(Path::new(&self.ziel), p, z)
                    .map_or_else(|e| e, |_| "Entwurf gespeichert".to_string())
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
        let neu = import::lesen(p, bytes)?;
        self.info.clear();
        self.projekt = Some(p.bezug.clone());
        self.zoom = 1.;
        self.vorschau = Some(neu);
        Ok(())
    }
}
