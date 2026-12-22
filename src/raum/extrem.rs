//! Explizite Suche in vorhandenen Fällen. Jeder Treffer bezeichnet genau
//! einen Datensatz im Gesamtmodell. Die Fallwahl bleibt auch im Fachformular aktiv.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

/// Die Z-Reaktion eines solchen Knotens ist ein Anteil der Druckfläche.
/// Die reine Drehfeder oder eine weitere horizontale Fessel bleibt erhalten.
pub(super) fn polsterknoten(m: &Netz, achse: usize) -> BTreeSet<usize> {
    m.polster
        .iter()
        .filter(|_| achse == 2)
        .flat_map(|p| p.knoten.iter().copied())
        .collect()
}

#[derive(Clone, Copy, PartialEq, Default)]
enum Umfang {
    #[default]
    Gewaehlt,
    Alle,
    Familie(&'static str),
}
impl Umfang {
    fn name(self) -> &'static str {
        match self {
            Self::Gewaehlt => "Aktueller Fall",
            Self::Alle => "Alle Fälle",
            Self::Familie(n) => n,
        }
    }
}
pub(super) const LAGER: [&str; 6] = [
    "Rx · kN",
    "Ry · kN",
    "Rz · kN",
    "Mx · kNm",
    "My · kNm",
    "Mz · kNm",
];
#[derive(Clone)]
pub(super) struct Ort {
    pub wert: f64,
    pub fall: usize,
    pub id: Option<String>,
    pub ort: Punkt,
    pub u: Punkt,
    pub(super) text: String,
    pub(super) info: String,
}
impl Ort {
    fn punkt(&self, faktor: f64) -> Punkt {
        plus(self.ort, mal(self.u, faktor * 0.001))
    }
}
#[derive(Default)]
pub(super) struct Paar {
    pub min: Option<Ort>,
    pub max: Option<Ort>,
    zahl: usize,
    enden: usize,
    fehlt: usize,
}
impl Paar {
    fn pruefe(&mut self, wert: f64, stelle: impl FnOnce() -> Ort) {
        if !wert.is_finite() {
            self.fehlt += 1;
            return;
        }
        self.zahl += 1;
        let kleiner = self.min.as_ref().is_none_or(|x| wert < x.wert);
        let groesser = self.max.as_ref().is_none_or(|x| wert > x.wert);
        if kleiner || groesser {
            let ort = stelle();
            if kleiner {
                self.min = Some(ort.clone())
            }
            if groesser {
                self.max = Some(ort)
            }
        }
    }
}
pub(super) struct Spitzen {
    umfang: Umfang,
    bauteil: bool,
    auflagerflaechen: bool,
    pub(super) reaktion: usize,
    cache: Option<(String, Paar)>,
    pub pin: Option<Ort>,
}
impl Default for Spitzen {
    fn default() -> Self {
        Self {
            umfang: Umfang::Gewaehlt,
            bauteil: false,
            auflagerflaechen: false,
            reaktion: 2,
            cache: None,
            pin: None,
        }
    }
}
impl Spitzen {
    pub(super) fn loeschen(&mut self) {
        self.cache = None;
        self.pin = None;
    }
    pub(super) fn einheit(&self, modus: Modus) -> &'static str {
        if modus == Modus::Reaktion {
            LAGER[self.reaktion]
        } else {
            modus.text()
        }
    }
    pub(super) fn suche(
        &self,
        d: &Daten,
        m: &Netz,
        l: &Lauf,
        modus: Modus,
        fall: usize,
        id: Option<&str>,
        enden: bool,
    ) -> Paar {
        let mut paar = Paar::default();
        let faelle: Vec<_> = m
            .faelle
            .iter()
            .enumerate()
            .filter(|(i, f)| match self.umfang {
                Umfang::Gewaehlt => *i == fall,
                Umfang::Alle => true,
                Umfang::Familie(g) => m.design.iter().any(|q| q.case == **f && q.kind == g),
            })
            .map(|(i, _)| i)
            .collect();
        if faelle.is_empty() || m.faelle.len() != l.faelle.len() {
            return paar;
        }
        let passt = |name: &str| id.is_none_or(|k| k == name);
        if modus == Modus::Reaktion && self.auflagerflaechen && !m.polster.is_empty() {
            if !(2..=4).contains(&self.reaktion) {
                return paar;
            }
            // Nur bei expliziter Suche. Dasselbe Integral wie der Bericht
            // berücksichtigt die Druckgrenze für jeden Fall einzeln.
            let Ok(daten) =
                crate::polster::bericht(d.system, m, l, &std::sync::atomic::AtomicBool::new(false))
            else {
                paar.fehlt = 1;
                return paar;
            };
            for p in daten.iter().filter(|p| passt(&p.pad.id)) {
                for &k in &faelle {
                    let v = &p.cases[k];
                    let wert = v.at_centre[self.reaktion];
                    paar.pruefe(wert, || Ort {
                        wert,
                        fall: k,
                        id: Some(p.pad.id.clone()),
                        ort: p.pad.mitte,
                        u: [0.;3],
                        text: format!("Auflagerfläche {} · {}", p.pad.name, p.pad.id),
                        info: format!("Ganze Auflagerfläche {} · {}\nRz {:+.6} kN · Mx/My {:+.6?} kNm um die Flächenmitte\nPressung {:+.5} bis {:+.5} kPa", p.pad.name, v.case, v.at_centre[2], &v.at_centre[3..5], v.min_pressure_kpa, v.max_pressure_kpa),
                    });
                }
            }
            return paar;
        }
        if modus.boden() {
            let Ok(knoten) = boden::netz(d.system, m) else {
                paar.fehlt = 1;
                return paar;
            };
            for k in faelle {
                let f = &l.faelle[k];
                let gruppe = m.familie(k);
                for n in knoten.values().filter(|n| passt(n.name)) {
                    let Some(v) = n.wert(f, modus, gruppe) else {
                        // Kein Extremum zeigen, wenn einzelne Knoten die
                        // Kontrolle der Federreaktion nicht bestehen.
                        return Paar {
                            fehlt: 1,
                            ..Default::default()
                        };
                    };
                    paar.pruefe(v.wert, || Ort {
                        wert: v.wert,
                        fall: k,
                        id: Some(n.name.into()),
                        ort: m.punkte[n.i],
                        u: f.u[n.i],
                        text: format!("{} · K{}", n.name, n.i),
                        info: n.info(&v, modus),
                    });
                }
            }
            return paar;
        }
        if let Modus::Stab(j) = modus {
            let mut gruppen = BTreeMap::<&str, Vec<usize>>::new();
            for (i, (_, _, _, _, name)) in m.staebe.iter().enumerate() {
                if passt(name) {
                    gruppen.entry(name).or_default().push(i)
                }
            }
            let teile: BTreeMap<_, _> = d.system.teile.iter().map(|t| (t.id.as_str(), t)).collect();
            for (name, ids) in gruppen {
                // Dieselben Stationen wie in der Fachrechnung, inklusive
                // innen liegender Nulldurchgänge der Querkräfte.
                let reihe = if enden {
                    None
                } else {
                    teile
                        .get(name)
                        .and_then(|t| crate::stabschnitt::auswerten(t, m, l, &ids).ok())
                };
                if reihe.is_none() {
                    paar.enden += 1
                }
                for &k in &faelle {
                    let f = &l.faelle[k];
                    let mut stab = |i: usize, t: f64, x: Option<f64>, seite: &str, v: [f64; 6]| {
                        let (a, b, ..) = m.staebe[i];
                        let interp = |q: &[Punkt]| plus(q[a], mal(minus(q[b], q[a]), t));
                        paar.pruefe(v[j],|| {
                            let [n,vy,vz,mt,my,mz]=v;
                            let text=if let Some(x)=x {format!("{name} · E{i} · x = {x:.5} m · {seite}")}else{format!("{name} · E{i} · {seite}")};
                            Ort{wert:v[j],fall:k,id:Some(name.into()),ort:interp(&m.punkte),u:interp(&f.u),text,
                            info:format!("N {n:.5} · Vy {vy:.5} · Vz {vz:.5} kN\nMt {mt:.5} · My {my:.5} · Mz {mz:.5} kNm")}
                        });
                    };
                    if let Some(q) = &reihe {
                        let mut start = 0.;
                        let mut zuletzt = None;
                        for p in &q.cases[k].samples {
                            let i = p.element_index;
                            let (a, b, ..) = m.staebe[i];
                            if zuletzt != Some(i) {
                                start = p.x_m;
                                zuletzt = Some(i)
                            }
                            let t = (p.x_m - start) / norm(minus(m.punkte[b], m.punkte[a]));
                            let seite = match p.side {
                                "right" => "von rechts",
                                "left" => "von links",
                                _ => "im Element",
                            };
                            stab(i, t, Some(p.x_m), seite, p.values);
                        }
                    } else {
                        for &i in &ids {
                            let v = f.enden[i];
                            stab(
                                i,
                                0.,
                                None,
                                "A · von rechts",
                                std::array::from_fn(|j| -v[j]),
                            );
                            stab(
                                i,
                                1.,
                                None,
                                "B · von links",
                                std::array::from_fn(|j| v[j + 6]),
                            );
                        }
                    }
                }
            }
            return paar;
        }
        let mut knoten = BTreeSet::<usize>::new();
        if id.is_some() {
            for (a, b, _, _, name) in &m.staebe {
                if passt(name) {
                    knoten.extend([*a, *b])
                }
            }
            for (q, _, name) in &m.schalen {
                if passt(name) {
                    knoten.extend(q.iter().copied())
                }
            }
            for arm in &m.arme {
                if passt(&arm.id) {
                    knoten.extend([arm.bezug, arm.ende])
                }
            }
        }
        let gilt = |i: &usize| id.is_none() || knoten.contains(i);
        let polster = polsterknoten(m, self.reaktion);
        let mut nur_enden = BTreeSet::new();
        for k in faelle {
            let f = &l.faelle[k];
            match modus {
                Modus::Schale(j) => {
                    for (i, (_, _, name)) in m.schalen.iter().enumerate() {
                        if !passt(name) {
                            continue;
                        }
                        if let Some(v) = schalen::lesen(m, f, i, j) {
                            paar.pruefe(v.wert, || v.ort(m, f, k, i, j));
                        } else {
                            paar.fehlt += 1;
                        }
                    }
                }
                Modus::Reaktion => {
                    for (n, &i) in m
                        .lager
                        .iter()
                        .enumerate()
                        .filter(|(_, i)| gilt(i) && !polster.contains(i))
                    {
                        let v = f.lager[n];
                        let wert = v[self.reaktion];
                        paar.pruefe(wert, || Ort {
                            wert,
                            fall: k,
                            id: id.map(str::to_owned),
                            ort: m.punkte[i],
                            u: f.u[i],
                            text: format!("Lagerknoten K{i}"),
                            info: format!("R XYZ {:.5?} kN\nM XYZ {:.5?} kNm", &v[..3], &v[3..]),
                        });
                    }
                }
                Modus::U(_) | Modus::Drehung(_) => {
                    if let Modus::U(j) = modus {
                        if !enden {
                            for (i, (a, b, _, _, name)) in
                                m.staebe.iter().enumerate().filter(|(_, r)| passt(&r.4))
                            {
                                let Some(linie) = biegelinie::Linie::neu(m, f, k, i) else {
                                    if nur_enden.insert(i) {
                                        paar.enden += 1
                                    }
                                    continue;
                                };
                                for t in linie.innen(j) {
                                    let u = linie.u(t);
                                    let wert = biegelinie::wert(u, j);
                                    paar.pruefe(wert,||Ort{
                                        wert,fall:k,id:Some(name.clone()),
                                        ort:plus(m.punkte[*a],mal(minus(m.punkte[*b],m.punkte[*a]),t)),
                                        u,text:format!("{name} · E{i} · {:.5} m ab K{a}",t*linie.laenge),
                                        info:format!("Feldweg aus Endkräften und Knotenwegen\nu XYZ {u:.6?} mm"),
                                    });
                                }
                            }
                        }
                    }
                    for i in (0..m.punkte.len()).filter(gilt) {
                        let wert = match modus {
                            Modus::U(0) => norm(f.u[i]),
                            Modus::U(j) => f.u[i][j - 1],
                            Modus::Drehung(j) => f.drehung[i][j],
                            _ => unreachable!(),
                        };
                        paar.pruefe(wert, || Ort {
                            wert,
                            fall: k,
                            id: id.map(str::to_owned),
                            ort: m.punkte[i],
                            u: f.u[i],
                            text: format!("Knoten K{i}"),
                            info: format!(
                                "u XYZ {:.6?} mm\nφ XYZ {:.7?} rad",
                                f.u[i], f.drehung[i]
                            ),
                        });
                    }
                }
                _ => {}
            }
        }
        paar
    }

    fn menue(
        &mut self,
        ui: &mut Ui,
        d: &Daten,
        m: &Netz,
        l: &Lauf,
        modus: Modus,
        fall: usize,
        id: Option<&str>,
        enden: bool,
    ) -> Option<Ort> {
        let mut ziel = None;
        ui.menu_button("Min / Max", |ui| {
            ui.set_max_width(360.);
            ui.strong("Extremstellen im Gesamtlauf");
            if modus == Modus::Reaktion {
                ComboBox::from_id_salt("lager-komponente")
                    .selected_text(LAGER[self.reaktion])
                    .show_ui(ui, |ui| {
                        for (j, label) in LAGER.iter().enumerate() {
                            if ui.selectable_value(&mut self.reaktion, j, *label).changed() {
                                self.pin = None;
                            }
                        }
                    });
                if m.polster.is_empty() || !(2..=4).contains(&self.reaktion) {
                    self.auflagerflaechen = false;
                } else {
                    ui.horizontal_wrapped(|ui| {
                        let k =
                            ui.selectable_value(&mut self.auflagerflaechen, false, "Lagerknoten");
                        let f = ui.selectable_value(
                            &mut self.auflagerflaechen,
                            true,
                            "Ganze Auflagerflächen",
                        );
                        if k.changed() || f.changed() {
                            self.pin = None;
                        }
                    });
                    ui.small(if self.auflagerflaechen {
                        "Resultierende je Fläche und Fall · Mx und My um die Flächenmitte"
                    } else if self.reaktion == 2 {
                        "Einzelne Knoten ohne Rz-Anteile der Auflagerflächen"
                    } else {
                        "Reine Knotenmomente, ohne Hebelarm der Flächenpressung"
                    });
                }
            }
            let gruppen: BTreeSet<_> = m.design.iter().map(|q| q.kind).collect();
            if matches!(self.umfang,Umfang::Familie(g) if !gruppen.contains(g)) {
                self.umfang = Umfang::Gewaehlt
            }
            ComboBox::from_id_salt("extrem-fall")
                .width(176.)
                .selected_text(self.umfang.name())
                .show_ui(ui, |ui| {
                    for n in [Umfang::Gewaehlt, Umfang::Alle]
                        .into_iter()
                        .chain(gruppen.into_iter().map(Umfang::Familie))
                    {
                        ui.selectable_value(&mut self.umfang, n, n.name());
                    }
                });
            if let Some(id) = id {
                ui.checkbox(&mut self.bauteil, format!("Nur {id}"));
            } else {
                self.bauteil = false;
            }
            if !self.bauteil {
                ui.small("Alle Geschosse einschließlich ausgeblendeter Bauteile");
            }
            if matches!(modus, Modus::U(_)) && !m.staebe.is_empty() {
                ui.small(if enden {
                    "Nur FE-Knoten, ohne Extremstellen in den Stabfeldern"
                } else {
                    "FE-Knoten und auswertbare innere Stabextrema"
                });
            }
            let teil = id.filter(|_| self.bauteil);
            let einheit = self.einheit(modus);
            let code = format!(
                "{modus:?}|{}|{}|{:?}|{}|{}|{}",
                einheit,
                self.umfang.name(),
                teil,
                enden,
                self.auflagerflaechen,
                if self.umfang == Umfang::Gewaehlt {
                    fall
                } else {
                    0
                }
            );
            if self.cache.as_ref().is_some_and(|(key, _)| *key != code) {
                self.cache = None;
            }
            if ui.button(format!("{einheit} auswerten")).clicked() {
                let p = self.suche(d, m, l, modus, fall, teil, enden);
                self.cache = Some((code, p));
            }
            if let Some((_, paar)) = &self.cache {
                ui.separator();
                if paar.zahl == 0 {
                    ui.label("Keine zugeordneten Werte für diese Auswahl");
                } else {
                    ui.small(format!(
                        "{} Einzelwerte · Klick zeigt den vollständigen Fall",
                        paar.zahl
                    ));
                }
                if paar.enden > 0 {
                    ui.colored_label(
                        RED,
                        format!(
                            "Nur Endwerte bei {} {}. Im Feld sind weitere Extremwerte möglich.",
                            paar.enden,
                            match (matches!(modus, Modus::U(_)), paar.enden) {
                                (true, 1) => "Stabelement",
                                (true, _) => "Stabelementen",
                                (false, 1) => "Stab",
                                (false, _) => "Stäben",
                            }
                        ),
                    );
                }
                if paar.fehlt > 0 {
                    ui.colored_label(
                        RED,
                        "Unvollständige Zahlenwerte. Extremstellen nicht verfügbar.",
                    );
                    return;
                }
                for (typ, q) in [("Min", &paar.min), ("Max", &paar.max)] {
                    if let Some(p) = q {
                        if ui
                            .button(format!("{typ}   {:.6}   ·   {}", p.wert, m.faelle[p.fall]))
                            .on_hover_text(&p.info)
                            .clicked()
                        {
                            ziel = Some(p.clone());
                            ui.close_menu();
                        }
                        ui.label(&p.text);
                    }
                }
            }
        })
        .response
        .on_hover_text("Knoten, Stabstation oder Schalenmitte im vollständigen Lastfall finden");
        ziel
    }
    pub(super) fn zeichnen(
        &self,
        p: &Painter,
        r: Rect,
        at: impl Fn(Punkt) -> Pos2,
        sz: &Szene,
        modus: Modus,
    ) {
        let Some(pin) = &self.pin else { return };
        let q = at(pin.punkt(sz.faktor));
        if !r.contains(q) {
            return;
        }
        let tag = format!("{}   {:.5}", self.einheit(modus), pin.wert);
        let text = p.layout_no_wrap(tag, sem(12.), WHITE);
        let delta = vec2(
            if q.x + text.size().x + 43. > r.right() {
                -text.size().x - 25.
            } else {
                25.
            },
            if q.y < r.top() + 54. { 23. } else { -39. },
        );
        let rand = vec2(6., 6.);
        let min = r.min + rand;
        let max = r.max - text.size() - rand;
        let pos = (q + delta).min(max).max(min);
        let rect = Rect::from_min_size(pos, text.size());
        p.circle_filled(q, 7., WHITE);
        p.circle_stroke(q, 6., Stroke::new(2_f32, TEAL));
        p.circle_filled(q, 2.4, INK);
        p.line_segment([q, rect.center()], Stroke::new(1.4_f32, INK));
        p.rect_filled(rect.expand(5.), 4, INK);
        p.galley(rect.min, text, WHITE);
    }
}
impl Raum {
    pub(super) fn extrem(
        &mut self,
        ui: &mut Ui,
        d: &Daten,
        wahl: &mut Option<String>,
        fall: &mut usize,
    ) {
        let (Some(m), Some(l)) = (d.netz, d.lauf) else {
            return;
        };
        if let Some(pin) = self.spitzen.menue(
            ui,
            d,
            m,
            l,
            self.modus,
            *fall,
            wahl.as_deref(),
            if matches!(self.modus, Modus::U(_)) {
                self.nur_knoten
            } else {
                self.enden
            },
        ) {
            self.filter.clear();
            self.sicht.reset();
            self.schnitt = None;
            self.solo = false;
            self.einpassen();
            if let Some(id) = &pin.id {
                *wahl = Some(id.clone());
                self.fokus = Some(id.clone());
            } else {
                *wahl = None;
            }
            *fall = pin.fall;
            self.auswahl = None;
            self.messung = Default::default();
            self.spitzen.pin = Some(pin);
            self.sprung = true;
        }
        if self.spitzen.pin.is_some() && ui.small_button("Marke lösen").clicked() {
            self.spitzen.pin = None;
            self.messung = Default::default();
            self.hinweis.clear();
        }
    }
    pub(super) fn sprungtext(&mut self, d: &Daten) {
        let Some(pin) = &self.spitzen.pin else { return };
        if matches!(self.modus, Modus::Qualitaet(_)) {
            self.hinweis = format!(
                "{} · {:.6}\n{} · {}\n{}",
                self.modus.text(),
                pin.wert,
                pin.text,
                ort(pin.ort),
                pin.info
            );
            return;
        }
        let Some(m) = d.netz else { return };
        let Some(name) = m.faelle.get(pin.fall) else {
            return;
        };
        let fall = m
            .design
            .iter()
            .find(|f| &f.case == name)
            .map_or_else(|| name.clone(), |f| format!("{} · {}", f.kind, f.text()));
        self.hinweis = format!(
            "{} · {:.6}\n{} · {}\n{}\n{}",
            self.spitzen.einheit(self.modus),
            pin.wert,
            pin.text,
            ort(pin.ort),
            pin.info,
            fall
        );
    }
}

impl Raum {
    pub(crate) fn erdbebenfall(&mut self, i: usize, modus: Modus) {
        self.startmodus(modus, 4);
        self.huelle = Default::default();
        self.sicht.reset();
        self.schnitt = None;
        self.solo = false;
        self.filter.clear();
        self.einpassen();
        self.fall = i;
        self.auswahl = None;
        self.messung = Default::default();
        self.spitzen.pin = None;
        self.sprung = true;
    }
    pub(crate) fn kennwert(&mut self, f: crate::bauwerkslauf::Sprung, s: &System) {
        let o = f.wert.ort;
        self.startmodus(f.modus, 4);
        self.huelle = Default::default();
        self.enden = false;
        self.nur_knoten = false;
        self.filter.clear();
        self.sicht.reset();
        self.schnitt = None;
        self.solo = false;
        self.einpassen();
        if !o.bauteil.is_empty() {
            self.finden(&o.bauteil, s, true);
        }
        self.fall = o.fall;
        self.auswahl = None;
        self.messung = Default::default();
        if f.modus == Modus::Reaktion {
            self.spitzen.reaktion = f.j;
        }
        self.spitzen.pin = Some(Ort {
            wert: f.wert.wert,
            fall: o.fall,
            id: (!o.bauteil.is_empty()).then_some(o.bauteil),
            ort: o.punkt_m,
            u: o.u_mm.unwrap_or_default(),
            text: f.text,
            info: f.info,
        });
        self.sprung = true;
    }
}

#[test]
fn komplette_auflagerflaeche_und_knoten_trennen() {
    use crate::polster::{einsetzen, tests::platte, Wirkung};
    let (mut s, mut m) = platte(Wirkung::NurDruck);
    s.teile[0].kontur = m.punkte.clone();
    m.faelle.push("Q".into());
    m.basisanzahl = 2;
    einsetzen(&s, &mut m).unwrap();
    // Halbe Auflagerfläche mit dreieckiger Pressung. Die Knoten 0 und 1
    // halten zugleich horizontale Bewegungen. Rz darf dort nicht zweimal
    // auftauchen. Der zweite Basisfall hat die 1,5-fache Einwirkung.
    for (i, p) in [115., 5., 35., 85.].into_iter().enumerate() {
        m.lasten.push((i, 2, -p / 48., 0));
        m.lasten.push((i, 2, -p / 32., 1));
    }
    m.iteration = Some(crate::system::Iteration {
        schritte: 2,
        limit: 30,
        toleranz: 1e-9,
    });
    let l = crate::fem::rechnen(&m, false).unwrap();
    let plan = Plan::neu();
    let d = Daten {
        gesamt: None,
        stand: None,
        system: &s,
        p: &plan,
        netz: Some(&m),
        lauf: Some(&l),
        probe: None,
        fall: 0,
        formen: vec![],
        vorschau: false,
    };
    let mut k = Raum {
        modus: Modus::Reaktion,
        ..Default::default()
    };
    k.szene = Szene::neu(&k, &d, None, "");
    assert_eq!(k.szene.auflager.len(), 1);
    let feld = &k.szene.auflager[0];
    assert!((feld.wert[2] - 5.).abs() < 1e-7);
    assert!((feld.wert[4] - 10. / 3.).abs() < 1e-7);
    assert!(k.szene.auszug.is_none());
    let mut w = None;
    k.bildwahl(feld.id, &mut w, true);
    assert!(matches!(k.auswahl, Some(Ziel::Polster(0))));
    assert_eq!(w.as_deref(), Some("P"));
    let sp = &mut k.spitzen;
    sp.umfang = Umfang::Alle;
    assert_eq!(sp.suche(&d, &m, &l, k.modus, 0, None, false).zahl, 0);
    sp.auflagerflaechen = true;
    let q = sp.suche(&d, &m, &l, k.modus, 0, Some("P"), false);
    assert_eq!(q.zahl, 2);
    assert!((q.min.unwrap().wert - 5.).abs() < 1e-7);
    let max = q.max.unwrap();
    assert_eq!(max.fall, 1);
    assert!((max.wert - 7.5).abs() < 1e-7);
    sp.reaktion = 4;
    assert!(
        (sp.suche(&d, &m, &l, k.modus, 0, None, false)
            .max
            .unwrap()
            .wert
            - 5.)
            .abs()
            < 1e-7
    );
    assert_eq!(
        sp.suche(&d, &m, &l, k.modus, 0, Some("Andere"), false).zahl,
        0
    );
    assert_eq!(werte::faktor(1.5 * 0.7), "1.05");
    assert_eq!(werte::faktor(1e-16).parse::<f64>().unwrap(), 1e-16);
}
