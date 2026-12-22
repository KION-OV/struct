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
fn quelle(ui: &mut Ui, r: &Referenz, _: &mut usize) {
    ui.label(format!(
        "{} · {} · {} · {}",
        r.quelle.projekt_id, r.quelle.revision, r.revision, r.run
    ));
    if r.probe {
        ui.colored_label(WARNUNG, "Synthetischer Vergleich ohne Projektgeltung");
    }
    ui.label(format!(
        "{} Pfähle · {} Kombinationen · {}",
        r.gruppe.pfaehle.len(),
        r.ursprung.faelle.len(),
        r.ursprung.beleg
    ));
    for s in &r.offen {
        ui.label(s);
    }
}
fn kern(ui: &mut Ui, k: &mut Kern) {
    text(ui, "Platten-ID", &mut k.id);
    ui.horizontal_wrapped(|ui| {
        for l in ["DE", "AT"] {
            if ui.selectable_value(&mut k.land, l.into(), l).changed() {
                k.region.clear();
                k.beleg.clear()
            }
        }
    });
    text(ui, "Bundesland", &mut k.region);
    text(ui, "Herkunft", &mut k.beleg);
    for (s, v) in [
        ("Mitte UK global XYZ mm", &mut k.xyz),
        ("Abmessungen X / Y / H", &mut k.masse),
    ] {
        ui.horizontal_wrapped(|ui| {
            ui.label(s);
            for a in v {
                zahl(ui, "", a)
            }
        });
    }
    liste(ui, &mut k.punkte, "Punkt", 48, |ui, o| {
        text(ui, "Kennung", &mut o.id);
        ui.checkbox(&mut o.pfahl, "Pfahl an UK, sonst Stütze an OK");
        paar(ui, "x / y", &mut o.xy);
        if o.pfahl {
            zahlen!(ui,o,d:"Pfahl Ø");
        }
    })
}
fn lasten(ui: &mut Ui, k: &mut Kern) {
    ui.label("Auf die Platte wirkend · global XYZ kN und Mxyz kNm · Z positiv nach oben. Eigengewicht und zentrische Zusatzlast positiv nach unten.");
    liste(ui, &mut k.faelle, "Kombination", 128, |ui, f| {
        text(ui, "Fall", &mut f.name);
        text(ui, "Quellbeleg", &mut f.beleg);
        ui.horizontal_wrapped(|ui| {
            for a in ["ULS_STR", "SLS_CHAR", "SLS_FREQ", "SLS_QP"] {
                ui.selectable_value(&mut f.art, a.into(), a);
            }
        });
        zahlen!(ui,f,gewicht:"Eigengewicht kN",zusatz:"Zusatz kN");
        if ui.button("Lastzeilen an Punktliste angleichen").clicked() {
            f.last.retain(|id, _| k.punkte.iter().any(|o| o.id == *id));
            for o in &k.punkte {
                f.last.entry(o.id.clone()).or_default();
            }
        }
        for (id, l) in &mut f.last {
            ui.horizontal_wrapped(|ui| {
                ui.strong(id);
                for (j, x) in l.iter_mut().enumerate() {
                    zahl(ui, ["X", "Y", "Z", "Mx", "My", "Mz"][j], x)
                }
            });
        }
    })
}
fn plan(ui: &mut Ui, d: &mut Detail, k: &Kern) {
    text(ui, "Plannummer", &mut d.nummer);
    text(ui, "Index", &mut d.index);
    text(ui, "Güten", &mut d.guete);
    if da(norm(&k.land))
        && ui
            .button(format!("Ausgabe wählen · {}", norm(&k.land)))
            .clicked()
    {
        d.norm = norm(&k.land).into();
        d.quelle.clear();
        if k.land == "DE" {
            d.nu = 1.;
            d.phi = 8.;
            d.knoten = 0.75;
            d.strebe = 0.6
        } else {
            d.nu = 0.;
            d.phi = 0.;
            d.knoten = 0.;
            d.strebe = 0.
        }
    }
    ui.label(&d.norm);
    text(
        ui,
        "Geltung, nationale Abschnitte und Parameter",
        &mut d.quelle,
    );
    zahlen!(ui,d,fck:"fck",fyk:"fyk",gc:"γc",gs:"γs",acc:"αcc",fbd:"fbd",deckung:"Deckung",korn:"Korn",licht:"Licht min",phi:"Ø min",asmin:"As min mm²/m je Seite und Richtung",lb:"lb min",rho:"kg/m³");
    text(ui, "Lastpfad und Nachweis der Druckfelder", &mut d.beleg);
    paar(ui, "Rechenebenen ab UK / OK", &mut d.ebenen);
    zahlen!(ui,d,nu:"ν′",knoten:"Knotenfaktor",strebe:"Strebenfaktor",spalt:"Spaltzuganteil",grenze:"σs GZG max",band:"Bandbreite",strebenbreite:"Druckfeld b",strebenhoehe:"Druckfeld h",winkel:"Neigung min °");
}
fn anschluss(ui: &mut Ui, d: &mut Detail, k: &Kern) {
    if ui.button("Anschlüsse an Punktliste angleichen").clicked() {
        d.anschluss
            .retain(|id, _| k.punkte.iter().any(|o| o.id == *id));
        for o in &k.punkte {
            d.anschluss.entry(o.id.clone()).or_default();
        }
    }
    for o in &k.punkte {
        ui.push_id(&o.id,|ui|{
ui.strong(format!("{} · x {} / y {}",o.id,o.xy[0],o.xy[1]));
if let Some(c)=d.anschluss.get_mut(&o.id){
if o.pfahl{ui.label(format!("Ø {}",o.d));}else{paar(ui,"Stütze X / Y",&mut c.profil)}
text(ui,"Anschluss, Lastinteraktion, Durchstanzbeleg und Abschnitt",&mut c.beleg);
anzahl(ui,&mut c.n);zahlen!(ui,c,d:"Ø",r:"Kreisradius",grad:"ab °",einstand:"Einstand",toleranz:"Lagetoleranz",in_platte:"Länge in Platte",aussen:"im Anschluss",lb:"lb min",schub:"VRd je Stab kN",beta:"β Hüllwert",vrand:"vRd am Anschnitt MPa");
liste(ui,&mut c.rund,"Rundschnitt",16,|ui,a|{zahlen!(ui,a,a:"a ab Rand",vrd:"vRd MPa");});
}
if ui.button("Auf alle gleichartigen Punkte kopieren").clicked(){if let Some(c)=d.anschluss.get(&o.id).cloned(){for a in &k.punkte{if a.pfahl==o.pfahl{d.anschluss.insert(a.id.clone(),c.clone());}}}}
ui.separator();});
    }
}
fn stahl(ui: &mut Ui, d: &mut Detail) {
    liste(ui, &mut d.lagen, "Lage", 64, |ui, l| {
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut l.oben, "Ab OK");
            ui.checkbox(&mut l.y, "Y statt X");
            ui.checkbox(&mut l.zusatz, "Nur Spaltzug");
        });
        anzahl(ui, &mut l.n);
        zahlen!(ui,l,d:"Ø",rand:"Achsrand",start:"Querachse von",ende:"bis");
        paar(ui, "Endabstand − / +", &mut l.einzug)
    })
}
impl Sicht {
    fn bild(&mut self, ui: &mut Ui, b: &Platte, e: &Ergebnis) {
        let k = &b.kern;
        let [x, y, h] = k.masse;
        self.pos = self.pos.min(e.pos.len() - 1);
        self.station = self.station.min(e.faelle.len() - 1);
        ui.horizontal_wrapped(|ui| {
            for (i, l) in ["Grundriss", "Schnitt", "Raum", "Stabwerk"]
                .iter()
                .enumerate()
            {
                ui.selectable_value(&mut self.view, i, *l);
            }
            ui.add(egui::Slider::new(&mut self.dreh, -3.14..=3.14).text("Winkel"));
            ui.add(egui::Slider::new(&mut self.zoom, 0.5..=6.).text("Zoom"));
            ui.label("Pos.");
            let mut j = self.pos + 1;
            ui.add(egui::DragValue::new(&mut j).range(1..=e.pos.len()));
            self.pos = j - 1;
            egui::ComboBox::from_id_salt("Fall")
                .selected_text(&e.faelle[self.station].name)
                .show_ui(ui, |ui| {
                    for (i, f) in e.faelle.iter().enumerate() {
                        ui.selectable_value(&mut self.station, i, &f.name);
                    }
                });
        });
        let t = &e.faelle[self.station];
        let a = &e.pos[self.pos];
        ui.label(format!(
            "{} · {} Ø{} · L {:.1} · {:.3} kg · {} η {:.3}",
            a.nr, a.art, a.d, a.laenge, a.kg, t.name, t.eta
        ));
        let (r, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 300.), egui::Sense::hover());
        let w = ui.painter_at(r);
        let (s, c) = (self.dreh as f64 + 0.5).sin_cos();
        let factor = (r.width() / x as f32)
            .min(270. / (if self.view == 0 { y } else { y.max(h * 2.) }) as f32)
            * self.zoom;
        let project = |[i, j, z]: Punkt| {
            let (u, v) = match self.view {
                0 => (i, -j),
                1 => (i, h / 2. - z),
                _ => (i * c - j * s, (h / 2. - z) * 0.82 - (i * s + j * c) * 0.48),
            };
            r.center() + egui::vec2(u as f32, v as f32) * factor
        };
        let line = |u, v, color, d: f32| {
            let a = project(u);
            let b = project(v);
            if a == b {
                w.circle_filled(a, d / 2., color);
            } else {
                w.line_segment([a, b], (d, color));
            }
        };
        for (u, v) in ausgabe::rahmen(b) {
            line(u, v, INK, 1.)
        }
        if self.view == 3 {
            for q in &t.staebe {
                line(q.a, q.b, if q.n > 0. { RED } else { TEAL }, 1.3)
            }
        } else {
            for q in e.pos.iter().filter(|q| q.nr != a.nr).chain([a]) {
                if self.view != 1 || ausgabe::trifft(q, b.detail.schnitt) {
                    line(
                        q.a,
                        q.b,
                        if q.nr == a.nr {
                            RED
                        } else if q.lage.is_none() {
                            WARNUNG
                        } else {
                            TEAL.gamma_multiply(0.5)
                        },
                        (q.d as f32 * factor).max(0.7),
                    )
                }
            }
        }
        if self.view == 0 {
            line(
                [-x / 2., b.detail.schnitt, 0.],
                [x / 2., b.detail.schnitt, 0.],
                RED,
                1.,
            )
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
        ui.heading("Pfahlkopfplatten");
        if v.as_ref().is_some_and(|x| !x.passt(p)) {
            ui.colored_label(RED, "Entwurf gehört zu anderer Revision");
            return;
        }
        if v.is_some() {
            ui.horizontal_wrapped(|ui| {
                for (i, l) in [
                    "Quelle",
                    "Geometrie",
                    "Plan",
                    "Lasten",
                    "Anschlüsse",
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
                if self.isoliert && ui.button("Manuelle Platte ergänzen").clicked() {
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
                ui.label("Ersetzt alle Pfahlgruppen. Details bleiben nur bei identischem Gruppe und gleicher Quelle erhalten. Prüfung wird zurückgesetzt.");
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
                    "Gruppe entfernen"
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
        ui.label("Entwurf · Maße mm · Spannungen MPa · x/y ab Mitte, z aufwärts ab UK");
        if let Some(r) = &b.quelle {
            if r.probe {
                ui.colored_label(WARNUNG, "Synthetische Prüfannahmen");
            }
            if self.seite == 0 {
                quelle(ui, r, &mut self.station)
            }
        }
        let d = &mut b.detail;
        match self.seite {
            1 => {
                ui.add_enabled_ui(b.quelle.is_none(), |ui| kern(ui, &mut b.kern))
                    .inner
            }
            2 => plan(ui, d, &b.kern),
            3 => {
                ui.add_enabled_ui(b.quelle.is_none(), |ui| lasten(ui, &mut b.kern))
                    .inner
            }
            4 => anschluss(ui, d, &b.kern),
            5 => stahl(ui, d),
            _ => (),
        }
        ui.horizontal_wrapped(|ui| {
            zahl(ui, "Schnitt y", &mut b.detail.schnitt);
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
                    ui.strong(format!("{} Einzelstäbe · {:.3} kg", e.pos.len(), e.kg));
                    for (i, f) in e.faelle.iter().enumerate() {
                        if ui
                            .selectable_label(
                                i == self.station,
                                format!("{} · η {:.3} · {}", f.name, f.eta, f.leitend),
                            )
                            .clicked()
                        {
                            self.station = i
                        }
                    }
                    ui.collapsing("Lastfall und Nachweise", |ui| {
                        let f = &e.faelle[self.station];
                        for zeile in &f.zeilen {
                            ui.label(zeile);
                        }
                        for q in &f.staebe {
                            ui.label(format!(
                                "{} → {} · {:.3} kN",
                                ausgabe::ort(q.a),
                                ausgabe::ort(q.b),
                                q.n
                            ));
                        }
                    });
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
                                    t.nr, t.art, t.laenge, t.kg
                                ),
                            );
                        }
                    });
                }
            }
        }
        if self.seite == 7 {
            text(
                ui,
                "Alle Gruppen · html, json, csv oder dxf",
                &mut self.ziel,
            );
            #[cfg(windows)]
            if ui.button("Ziel wählen").clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("Pfahlplan.html")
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
