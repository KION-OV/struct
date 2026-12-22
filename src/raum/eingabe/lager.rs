//! Direkte Eingabe an den Achsen und Mittelflächen. Eingabe und Inspektor
//! verwenden dieselben Typen wie Netzaufbau, Fachformulare und Entwurf.
use super::*;
use crate::{
    anschluss::{Anschluss, Stelle},
    linienlager::Linie,
    polygon::{dot, ringe},
    system::R,
};

const EPS: f64 = 1e-7;
const ACHSEN: [&str; 6] = ["X", "Y", "Z", "φx", "φy", "φz"];
#[derive(Default)]
pub(super) struct Entwurf {
    punkt: Lager,
    linie: Linie,
    ziel: Option<String>,
    filter: String,
    ecken: Vec<Punkt>,
    kanten: Vec<[Punkt; 2]>,
}

fn segment([a, b]: [Punkt; 2], p: Punkt) -> bool {
    let v = minus(b, a);
    let len = norm(v);
    if len < EPS {
        return norm(minus(a, p)) < EPS;
    }
    let x = mal(v, 1. / len);
    let d = minus(p, a);
    (-EPS..=len + EPS).contains(&dot(d, x)) && norm(kreuz(x, d)) < EPS
}
fn randkanten(r: &[Vec<Punkt>]) -> impl Iterator<Item = [Punkt; 2]> + '_ {
    r.iter().flat_map(|ring| {
        ring.iter()
            .zip(ring.iter().cycle().skip(1))
            .map(|(&p, &q)| [p, q])
    })
}
/// Parametrische Überdeckung entlang A → B. Mehrere kollineare
/// Randsegmente sind zulässig, ein Sprung über eine Lücke ist es nicht.
fn intervall([a, b]: [Punkt; 2], [p, q]: [Punkt; 2]) -> Option<(f64, f64)> {
    let v = minus(b, a);
    let len = norm(v);
    if len < EPS {
        return None;
    }
    let n = mal(v, 1. / len);
    let [u, v] = [p, q].map(|p| minus(p, a));
    if norm(kreuz(n, u)) > EPS || norm(kreuz(n, v)) > EPS {
        return None;
    }
    let [x, y] = [u, v].map(|p| dot(p, n));
    let (lo, hi) = (x.min(y).max(0.), x.max(y).min(len));
    (hi - lo > EPS).then_some((lo, hi))
}
fn linie_pruefen(l: &Linie, s: &System, index: Option<usize>) -> R<()> {
    l.pruefen(s)?;
    let t = s
        .teile
        .iter()
        .find(|t| t.id == l.id)
        .ok_or("Schale fehlt")?;
    let r = ringe(t)?;
    let mut seg = randkanten(&r)
        .filter_map(|v| intervall([l.a, l.b], v))
        .collect::<Vec<_>>();
    seg.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut ende = 0.;
    for (x, y) in seg {
        if (x - ende).abs() > EPS {
            return Err("Unterbrochener oder doppelter Schalenrand.".into());
        }
        ende = y;
    }
    if (ende - norm(minus(l.a, l.b))).abs() > EPS {
        return Err("A bis B auf einen geraden Außen- oder Öffnungsrand legen.".into());
    }
    let belegt = |j: usize| l.belegt(j);
    if s.lager.iter().any(|a| {
        segment([l.a, l.b], a.ort) && (0..6).any(|j| belegt(j) && (a.fix[j] || a.feder[j] > 0.))
    }) {
        return Err("Punktlager und Linienlager belegen dieselbe Richtung.".into());
    }
    if t.bettung.is_some() && belegt(2) {
        return Err("Die Platte hat bereits eine vertikale Bettung.".into());
    }
    for (i, k) in s
        .linienlager
        .iter()
        .enumerate()
        .filter(|(i, _)| Some(*i) != index)
    {
        if l.name.trim() == k.name.trim() {
            return Err("Name des Linienlagers ist bereits vergeben.".into());
        }
        if intervall([l.a, l.b], [k.a, k.b]).is_some() && (0..6).any(|j| belegt(j) && k.belegt(j)) {
            return Err(format!(
                "Überlappung mit Linienlager {} · {}",
                i + 1,
                k.name
            ));
        }
    }
    Ok(())
}
fn punkt_pruefen(l: &Lager, s: &System, index: Option<usize>) -> R<()> {
    if l.ort.iter().any(|x| !x.is_finite() || x.abs() > 1e6)
        || l.feder
            .iter()
            .enumerate()
            .any(|(i, &k)| !k.is_finite() || k < 0. || k > 0. && l.fix[i])
    {
        return Err("Koordinaten und Federn prüfen. Je Richtung fest oder Feder.".into());
    }
    let belegt = |i: usize| l.fix[i] || l.feder[i] > 0.;
    if !(0..6).any(belegt) {
        return Err("Mindestens eine Bindung oder Feder wählen.".into());
    }
    if l.kontakt
        .unwrap_or_default()
        .into_iter()
        .enumerate()
        .any(|(j, d)| d != 0 && (!belegt(j) || d.abs_diff(0) > 1))
    {
        return Err("Einseitiger Kontakt braucht eine Bindung in derselben Richtung.".into());
    }
    if s.lager
        .iter()
        .enumerate()
        .any(|(i, a)| Some(i) != index && norm(minus(a.ort, l.ort)) < EPS)
    {
        return Err("Lager an diesem Punkt bereits vorhanden.".into());
    }
    if s.linienlager
        .iter()
        .any(|a| segment([a.a, a.b], l.ort) && (0..6).any(|j| belegt(j) && a.belegt(j)))
    {
        return Err("Am Punkt ist diese Richtung bereits über die Linie gelagert.".into());
    }
    if s.arme
        .iter()
        .filter_map(|v| v.punkte(&s.teile).ok())
        .any(|[_, p]| norm(minus(p, l.ort)) < EPS)
    {
        return Err("Kein Lager am abhängigen Armende. Bezug prüfen.".into());
    }
    Ok(())
}

// Die vom Fachmodell verwendete Reihenfolge der Ecken kann von der
// sortierten Rechteckkontur abweichen. Den Bezug deshalb über Stelle lösen.
fn bauteilstelle(t: &Körper, p: Punkt) -> R<Stelle> {
    if t.rolle != Rolle::Tragend || t.bogen.is_some() || t.versatz.is_none() {
        return Err(format!(
            "{} · gerade Achse bzw. ebene Schale und geprüfter Versatz erforderlich.",
            t.id
        ));
    }
    let seite = std::slice::from_ref(t);
    if !t.flaeche {
        let [a, b] = t
            .punkte
            .ok_or("Stabachse fehlt")?
            .map(|q| plus(q, t.versatz.unwrap()));
        if norm(minus(a, p)) < EPS {
            return Ok(Stelle::Anfang);
        }
        if norm(minus(b, p)) < EPS {
            return Ok(Stelle::Ende);
        }
        if segment([a, b], p) {
            return Ok(Stelle::Global(p));
        }
        return Err(format!("Punkt auf die Achse von {} legen.", t.id));
    }
    for i in 0..if t.kontur.is_empty() {
        4
    } else {
        t.kontur.len()
    } {
        let e = Stelle::Ecke(i);
        if norm(minus(e.ort(seite, &t.id)?, p)) < EPS {
            return Ok(e);
        }
    }
    let r = ringe(t)?;
    let a = super::super::darstellungsrand(&r)?;
    let n = a.achsen[2];
    let innen = dot(minus(p, r[0][0]), n).abs() < EPS
        && a.dreiecke.iter().any(|tri| {
            let [x, y, z] = tri.map(|i| a.punkte[i]);
            let seiten =
                [(x, y), (y, z), (z, x)].map(|(x, y)| dot(kreuz(minus(y, x), minus(p, x)), n));
            seiten.iter().all(|v| *v >= -1e-9) || seiten.iter().all(|v| *v <= 1e-9)
        });
    if innen {
        Ok(Stelle::Global(p))
    } else {
        Err(format!(
            "Punkt liegt außerhalb der Nettofläche von {}.",
            t.id
        ))
    }
}
fn pruefe_arm(s: &System, a: &Anschluss, index: Option<usize>) -> R<()> {
    let [bezug, ende] = a.punkte(&s.teile)?;
    let teil = |id: &str| s.teile.iter().find(|t| t.id == id).ok_or("Bauteil fehlt");
    bauteilstelle(teil(&a.id)?, ende)?;
    if a.ziel.is_empty() {
        if !s.lager.iter().any(|l| norm(minus(l.ort, bezug)) < EPS) {
            return Err("Bestehendes Punktlager als Bezug wählen.".into());
        }
    } else {
        bauteilstelle(teil(&a.ziel)?, bezug)?;
    }
    if s.lager.iter().any(|l| norm(minus(l.ort, ende)) < EPS)
        || s.linienlager.iter().any(|l| segment([l.a, l.b], ende))
        || teil(&a.id)?.bettung.is_some()
    {
        return Err("Der abhängige Punkt ist gelagert. Bezug und Armende prüfen.".into());
    }
    let vorhanden = s
        .arme
        .iter()
        .enumerate()
        .filter(|(i, _)| Some(*i) != index)
        .map(|(_, a)| a.punkte(&s.teile))
        .collect::<R<Vec<_>>>()?;
    if vorhanden.iter().any(|[_, p]| norm(minus(*p, ende)) < EPS) {
        return Err("Der Punkt ist bereits an einen Starrarm gebunden.".into());
    }
    let mut ort = bezug;
    for _ in 0..=vorhanden.len() {
        if norm(minus(ort, ende)) < EPS {
            return Err("Starrarme würden einen Kreis bilden.".into());
        }
        let Some([q, _]) = vorhanden.iter().find(|[_, p]| norm(minus(*p, ort)) < EPS) else {
            return Ok(());
        };
        ort = *q;
    }
    Err("Kreis in vorhandenen Starrarmen prüfen.".into())
}
fn gelenk(s: &Stelle) -> String {
    match s {
        Stelle::Anfang => "Anfang A".into(),
        Stelle::Ende => "Ende B".into(),
        Stelle::Ecke(i) => format!("Ecke {}", i + 1),
        Stelle::Global(p) => format!("Ortsfest · {}", ort(*p)),
    }
}

impl Entwurf {
    pub(super) fn anbieten(&self, p: &Painter, r: Rect, at: &impl Fn(Punkt) -> Pos2) {
        for &[a, b] in &self.kanten {
            p.line_segment(
                [at(a), at(b)],
                Stroke::new(1.7_f32, TEAL.gamma_multiply(0.7)),
            );
        }
        for &q in &self.ecken {
            let u = at(q);
            if r.contains(u) {
                p.circle_filled(u, 3.8, WHITE);
                p.circle_stroke(u, 3.8, Stroke::new(1.3_f32, TEAL));
            }
        }
    }
    pub(super) fn fang(&self, at: &impl Fn(Punkt) -> Pos2, m: Pos2, raster: f64) -> Option<Punkt> {
        let nahe = |&p: &Punkt| (at(p).distance_sq(m), p);
        let e = self
            .ecken
            .iter()
            .map(nahe)
            .filter(|(d, _)| *d < 100.)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, p)) = e {
            return Some(p);
        }
        self.kanten
            .iter()
            .filter_map(|&[a, b]| {
                let u = at(a);
                let d = at(b) - u;
                let len = norm(minus(b, a));
                if len < EPS || d.length_sq() < 1. {
                    return None;
                }
                let t = (((m - u).dot(d) / d.length_sq()).clamp(0., 1.)) as f64;
                let abstand = (u + d * t as f32).distance_sq(m);
                if abstand > 64. {
                    return None;
                }
                let t = ((t * len / raster).round() * raster / len).clamp(0., 1.);
                Some((abstand, plus(a, mal(minus(b, a), t))))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, x)| x)
    }
}
impl Eingabe {
    pub(super) fn lagerbezug(&mut self, s: &System, t: Option<&Körper>) -> Option<Bezug> {
        let ent = &mut self.lager;
        ent.ecken.clear();
        ent.kanten.clear();
        let t = if self.art == Art::Arm && !self.punkte.is_empty() {
            let ziel = ent.ziel.as_deref()?;
            if ziel.is_empty() {
                ent.ecken.extend(s.lager.iter().map(|l| l.ort));
                return None;
            }
            s.teile.iter().find(|q| q.id == ziel)?
        } else {
            t?
        };
        if t.bogen.is_some() || t.rolle != Rolle::Tragend {
            return None;
        }
        if t.flaeche {
            let r = ringe(t).ok()?;
            ent.kanten.extend(randkanten(&r));
            ent.ecken.extend(r.into_iter().flatten());
        } else if self.art == Art::Arm {
            let achse = t.punkte?.map(|v| plus(v, t.versatz.unwrap_or_default()));
            ent.ecken.extend(achse);
            ent.kanten.push(achse);
        }
        Bezug::neu(t)
    }
    pub(super) fn lagerauftrag(&self, s: &System, wahl: Option<&str>, p: Punkt) -> R<Auftrag> {
        let t = || {
            s.teile
                .iter()
                .find(|q| Some(q.id.as_str()) == wahl)
                .ok_or("Zuerst das Bauteil auswählen.")
        };
        match self.art {
            Art::Lager => {
                let mut l = self.lager.punkt.clone();
                l.ort = p;
                l.fix = self.fix;
                punkt_pruefen(&l, s, None)?;
                Ok(Auftrag::Lager(l))
            }
            Art::Linie => {
                let t = t()?;
                let mut l = self.lager.linie.clone();
                l.id = t.id.clone();
                l.name = l.name.trim().to_owned();
                l.a = p;
                l.b = *self
                    .punkte
                    .get(1)
                    .ok_or("Zweiten Punkt auf demselben geraden Rand wählen.")?;
                linie_pruefen(&l, s, None)?;
                Ok(Auftrag::Linie(l))
            }
            Art::Arm => {
                let t = t()?;
                let stelle = bauteilstelle(t, p)?;
                let ziel = self
                    .lager
                    .ziel
                    .as_deref()
                    .ok_or("Bauteil oder Punktlager als Bezug auswählen.")?;
                let b = *self.punkte.get(1).ok_or("Bezugspunkt wählen.")?;
                let bezug = if ziel.is_empty() {
                    let l = s
                        .lager
                        .iter()
                        .find(|l| norm(minus(l.ort, b)) < EPS)
                        .ok_or("Punktlager als Bezug treffen.")?;
                    Stelle::Global(l.ort)
                } else {
                    let z = s
                        .teile
                        .iter()
                        .find(|t| t.id == ziel)
                        .ok_or("Bezugsbauteil fehlt.")?;
                    bauteilstelle(z, b)?
                };
                let arm = Anschluss {
                    id: t.id.clone(),
                    stelle,
                    ziel: ziel.to_owned(),
                    bezug,
                };
                pruefe_arm(s, &arm, None)?;
                Ok(Auftrag::Arm(arm))
            }
            _ => Err("Kein Anschlusswerkzeug".into()),
        }
    }
    pub(super) fn lagerleiste(&mut self, ui: &mut Ui, s: &System, wahl: Option<&str>) {
        let e = &mut self.lager;
        let benennung = wahl.map(kurz).unwrap_or_else(|| "Keine Auswahl".into());
        match self.art {
            Art::Lager => {
                for (i, n) in ACHSEN.into_iter().enumerate() {
                    if ui.checkbox(&mut self.fix[i], n).changed() && self.fix[i] {
                        e.punkt.feder[i] = 0.;
                    }
                }
                ui.menu_button("Federn / Kontakt", |ui| {
                    ui.set_max_width(315.);
                    punktfedern(
                        ui,
                        &mut self.fix,
                        &mut e.punkt.feder,
                        &mut e.punkt.kontakt,
                        s.iteration.is_some(),
                    );
                });
                if e.punkt.feder.iter().any(|&v| v > 0.) {
                    ui.strong("Feder");
                }
                if e.punkt.kontakt.is_some() {
                    ui.strong("Einseitig");
                }
            }
            Art::Linie => {
                let l = &mut e.linie;
                ui.label(benennung);
                ui.add(
                    TextEdit::singleline(&mut l.name)
                        .desired_width(100.)
                        .hint_text("Name"),
                );
                for j in 0..3 {
                    if ui.checkbox(&mut l.fix[j], ACHSEN[j]).changed() && l.fix[j] {
                        l.feder[j] = 0.;
                    }
                }
                ui.menu_button("Federn und Drehungen", |ui| {
                    ui.set_max_width(290.);
                    linienfedern(ui, l)
                });
                ui.add(
                    TextEdit::singleline(&mut l.beleg)
                        .desired_width(186.)
                        .hint_text("Grundlage der Lagerung"),
                );
                if l.feder.iter().chain(&l.drehung.feder).any(|&x| x > 0.) {
                    ui.strong("Elastisch");
                }
                if l.drehung.fix.iter().any(|v| *v) {
                    ui.strong("Drehung gehalten");
                }
                if let [a, b] = self.punkte.as_slice() {
                    ui.label(format!("{:.3} m", norm(minus(*b, *a))));
                }
            }
            Art::Arm => {
                ui.label(format!("Armende · {benennung}"));
                let alt = e.ziel.clone();
                let titel = match alt.as_deref() {
                    None => "Bezug wählen".to_owned(),
                    Some("") => "Punktlager".to_owned(),
                    Some(id) => kurz(id),
                };
                if ui.available_width() < 180. {
                    ui.end_row();
                }
                ComboBox::from_id_salt("3d-arm")
                    .width(173.)
                    .truncate()
                    .height(288.)
                    .selected_text(titel)
                    .show_ui(ui, |ui| {
                        ui.set_max_width(322.);
                        ui.add(
                            TextEdit::singleline(&mut e.filter).hint_text("Bauteil oder Geschoss"),
                        );
                        if !s.lager.is_empty() {
                            ui.selectable_value(&mut e.ziel, Some(String::new()), "Punktlager");
                        }
                        let suche = e.filter.trim().to_lowercase();
                        for t in s.teile.iter().filter(|t| {
                            t.rolle == Rolle::Tragend
                                && Some(t.id.as_str()) != wahl
                                && t.bogen.is_none()
                        }) {
                            let label = format!("{} · {}", t.geschoss, t.id);
                            if !label.to_lowercase().contains(&suche) {
                                continue;
                            }
                            ui.selectable_value(&mut e.ziel, Some(t.id.clone()), label);
                        }
                    });
                if e.ziel != alt {
                    self.punkte.truncate(1);
                    e.filter.clear();
                    e.kanten.clear();
                    e.ecken.clear();
                    self.bezug = None;
                }
                if !self.punkte.is_empty() && e.ziel.as_deref() == Some("") {
                    let mut ort = None;
                    ui.menu_button("Lager wählen", |ui| {
                        ScrollArea::vertical().max_height(240.).show(ui, |ui| {
                            for (i, l) in s.lager.iter().enumerate() {
                                if ui
                                    .button(format!("{} · {}", i + 1, super::ort(l.ort)))
                                    .clicked()
                                {
                                    ort = Some(l.ort);
                                    ui.close_menu();
                                }
                            }
                        });
                    });
                    if let Some(q) = ort {
                        self.punkte.truncate(1);
                        self.punkte.push(q);
                    }
                }
                if let [a, b] = self.punkte.as_slice() {
                    ui.strong(format!(
                        "Länge {:.4} m · r {}",
                        norm(minus(*a, *b)),
                        ort(minus(*a, *b))
                    ));
                } else if self.punkte.is_empty() {
                    ui.small("Zuerst das abhängige Ende setzen");
                }
            }
            _ => {}
        }
    }
}

fn punktfedern(
    ui: &mut Ui,
    fix: &mut [bool; 6],
    feder: &mut [f64; 6],
    kontakt: &mut Option<[i8; 3]>,
    iteration: bool,
) {
    ui.small("Global · fest oder Feder · 0 bedeutet frei");
    for (i, (fest, k)) in fix.iter_mut().zip(feder).enumerate() {
        ui.horizontal_wrapped(|ui| {
            if ui.checkbox(fest, format!("{} fest", ACHSEN[i])).changed() && *fest {
                *k = 0.;
            }
            let einheit = if i < 3 { " kN/m" } else { " kNm/rad" };
            ui.add_enabled(
                !*fest,
                DragValue::new(k).max_decimals(6).speed(5.).suffix(einheit),
            );
        });
    }
    let mut richtung = kontakt.unwrap_or_default();
    ui.small("Zulässige Richtung der Lagerreaktion");
    for (j, d) in richtung.iter_mut().enumerate() {
        ui.horizontal_wrapped(|ui| {
            ui.strong(ACHSEN[j]);
            ui.selectable_value(d, 0, "beide");
            ui.selectable_value(d, 1, "nur +");
            ui.selectable_value(d, -1, "nur −");
        });
    }
    *kontakt = (richtung != [0; 3]).then_some(richtung);
    if kontakt.is_some() && !iteration {
        ui.colored_label(
            WARNUNG,
            "Einseitiger Kontakt braucht Lastschritte. In Netz und Lauf einstellen.",
        );
    }
}
fn linienfedern(ui: &mut Ui, l: &mut Linie) {
    ui.small("Globale Translationen je m Randlänge");
    for j in 0..3 {
        ui.horizontal_wrapped(|ui| {
            if ui
                .checkbox(&mut l.fix[j], format!("{} fest", ACHSEN[j]))
                .changed()
                && l.fix[j]
            {
                l.feder[j] = 0.;
            }
            ui.add_enabled(
                !l.fix[j],
                DragValue::new(&mut l.feder[j])
                    .max_decimals(5)
                    .speed(5.)
                    .suffix(" kN/m²"),
            );
        });
    }
    l.drehung.eingabe(ui);
}
pub(crate) fn lagereditor(ui: &mut Ui, z: Ziel, s: &mut System) -> bool {
    let (titel, pruefung) = match z {
        Ziel::Lager(i) => {
            let Some(l) = s.lager.get_mut(i) else {
                return true;
            };
            ui.strong(format!("Punktlager {} · m", i + 1));
            koordinaten(ui, &mut l.ort);
            punktfedern(
                ui,
                &mut l.fix,
                &mut l.feder,
                &mut l.kontakt,
                s.iteration.is_some(),
            );
            ("Punktlager", punkt_pruefen(&s.lager[i], s, Some(i)))
        }
        Ziel::Polster(i) => {
            let Some(mut lager) = s.auflagerflaechen.get(i).cloned() else {
                return true;
            };
            ui.strong("Vertikale Auflagerfläche");
            crate::polster::editor(ui, s, &mut lager);
            s.auflagerflaechen[i] = lager;
            ("Auflagerfläche", Ok(()))
        }
        Ziel::Linie(i) => {
            let Some(l) = s.linienlager.get_mut(i) else {
                return true;
            };
            ui.strong(format!("Linienlager {} · {}", i + 1, kurz(&l.id)));
            ui.label("Name");
            ui.text_edit_singleline(&mut l.name);
            ui.label("Beginn · m");
            koordinaten(ui, &mut l.a);
            ui.label("Ende · m");
            koordinaten(ui, &mut l.b);
            ui.small(format!("Länge {:.4} m", norm(minus(l.a, l.b))));
            linienfedern(ui, l);
            ui.label("Grundlage der Lagerung");
            ui.text_edit_singleline(&mut l.beleg);
            ("Linienlager", linie_pruefen(&s.linienlager[i], s, Some(i)))
        }
        Ziel::Arm(i) => {
            let Some(a) = s.arme.get_mut(i) else {
                return true;
            };
            ui.strong(format!("Starrarm {}", i + 1));
            crate::arbeit::ankerwahl(ui, &s.teile, &s.lager, &mut a.id, &mut a.stelle, false);
            crate::arbeit::ankerwahl(ui, &s.teile, &s.lager, &mut a.ziel, &mut a.bezug, true);
            if let Ok([p, q]) = a.punkte(&s.teile) {
                ui.label(format!(
                    "{} → {}\nr {} · {:.4} m",
                    gelenk(&a.bezug),
                    gelenk(&a.stelle),
                    ort(minus(q, p)),
                    norm(minus(q, p))
                ));
            }
            ("Starrarm", pruefe_arm(s, &s.arme[i], Some(i)))
        }
        Ziel::Last(_) | Ziel::Schnitt(..) | Ziel::Anschlussraum(_) => return false,
    };
    if let Err(e) = pruefung {
        ui.colored_label(WARNUNG, e);
    }
    let mut entfernen = false;
    ui.menu_button(format!("{titel} entfernen …"), |ui| {
        ui.set_max_width(230.);
        ui.label("Die Änderung betrifft den Entwurf und verwirft den bisherigen Rechenstand.");
        if ui.button("Entfernen").clicked() {
            entfernen = true;
            ui.close_menu();
        }
    });
    if entfernen {
        match z {
            Ziel::Lager(i) => {
                s.lager.remove(i);
            }
            Ziel::Linie(i) => {
                s.linienlager.remove(i);
            }
            Ziel::Polster(i) => {
                s.auflagerflaechen.remove(i);
            }
            Ziel::Arm(i) => {
                s.arme.remove(i);
            }
            Ziel::Last(_) | Ziel::Schnitt(..) | Ziel::Anschlussraum(_) => {}
        }
    }
    entfernen
}

#[cfg(test)]
mod tests {
    use super::*;
    fn teil(p: &Plan, art: Art, punkte: &[Punkt]) -> System {
        let mut s = System::quelle(p);
        s.name = "3D · synthetischer Kontrollfall".into();
        s.revision = "A".into();
        let mut e = Eingabe {
            art,
            breite: 0.25,
            hoehe: 0.45,
            ..Default::default()
        };
        for &u in punkte {
            e.aufnehmen(u);
        }
        e.auftrag(&s, None).unwrap().anwenden(&mut s, &mut None);
        let t = &mut s.teile[0];
        t.e_gpa = 30.;
        t.material = "Test".into();
        t.nu = Some(0.2);
        // Durchgehende Kopplung der Platte bzw. des Balkens ausdrücklich festlegen.
        t.gelenke = Some([false; 2]);
        s
    }
    fn einfuegen(e: &mut Eingabe, s: &mut System) -> Ziel {
        let mut w = Some(s.teile[0].id.clone());
        let z = e
            .auftrag(s, w.as_deref())
            .unwrap()
            .anwenden(s, &mut w)
            .unwrap();
        e.abbrechen();
        z
    }
    #[test]
    fn linienlager_und_bettung_aus_der_raumansicht() {
        let p = Plan::neu();
        let r = [[0., 0., 0.], [4., 0., 0.], [4., 2., 0.], [0., 2., 0.]];
        let mut s = teil(&p, Art::Feld, &r);
        assert!(s.teile[0].gesperrt);
        let mut e = Eingabe::default();
        for j in 0..2 {
            e.beginnen(Art::Lager, "");
            e.fix[0] = j == 0;
            e.fix[1] = true;
            e.aufnehmen(r[j]);
            assert_eq!(einfuegen(&mut e, &mut s), Ziel::Lager(j));
        }
        e.beginnen(Art::Verteilt, "");
        e.fall = "G".into();
        e.v = [0., 0., -5.];
        einfuegen(&mut e, &mut s);
        let mut lin = s.clone();
        for j in 0..4 {
            e.beginnen(Art::Linie, "");
            e.lager.linie.name = format!("R{}", j + 1);
            e.lager.linie.fix[2] = true;
            e.lager.linie.beleg = "Prüffall · gerade gelagert".into();
            e.aufnehmen(r[j]);
            e.aufnehmen(r[(j + 1) % 4]);
            assert_eq!(einfuegen(&mut e, &mut lin), Ziel::Linie(j));
        }
        let mut schraeg = lin.linienlager[0].clone();
        schraeg.b = r[2];
        assert!(linie_pruefen(&schraeg, &lin, Some(0)).is_err());
        let m = lin.netz(&p).unwrap();
        let l = crate::fem::rechnen(&m, false).unwrap();
        assert_eq!(m.verteilt.len() + lin.lager.len(), m.lager.len());
        let (linien, ecken) = crate::linienlager::bild(&lin, &m, &l.faelle[0]).unwrap();
        assert_eq!(ecken.len(), 4);
        let summe =
            linien.iter().map(|q| q.r[2]).sum::<f64>() + ecken.iter().map(|q| q.2).sum::<f64>();
        assert!((summe - 40.).abs() < 1e-6);
        s.teile[0].bettung = Some(crate::bettung::Bettung {
            ks: 10.,
            quelle: "Synthetische konstante Bettung".into(),
            ..Default::default()
        });
        let m = s.netz(&p).unwrap();
        let l = crate::fem::rechnen(&m, false).unwrap();
        let d = Daten {
            gesamt: None,
            stand: None,
            system: &s,
            p: &p,
            netz: Some(&m),
            lauf: Some(&l),
            probe: None,
            fall: 0,
            formen: vec![],
            vorschau: false,
        };
        // Die zwei direkt gelagerten Knoten tragen zusätzlich Bodenfedern.
        // In der Reaktionsliste zählt jeder Knoten genau einmal.
        for modus in [Modus::U(3), Modus::Reaktion] {
            let k = Raum {
                modus,
                ..Default::default()
            };
            let z = Szene::neu(&k, &d, None, "G");
            assert_eq!(z.marken.iter().filter(|a| a.symbol == "△").count(), 2);
            let verteilt: Vec<_> = z
                .marken
                .iter()
                .filter(|a| a.symbol == crate::raum::szene::VERTEILT)
                .collect();
            assert_eq!(verteilt.len(), m.lager.len() - 2);
            assert!(!verteilt.is_empty());
            if modus == Modus::Reaktion {
                assert_eq!(z.auszug.as_ref().unwrap().anzahl, m.lager.len());
            }
        }
        let qual = serde_json::to_value(crate::netzpruefung::qualitaet(&m)).unwrap();
        for (j, key, seite) in [
            (0, "minAngleDeg", 0),
            (1, "maxAspect", 1),
            (2, "minEdgeM", 0),
            (3, "maxEdgeM", 1),
        ] {
            let k = Raum {
                modus: Modus::Qualitaet(j),
                ..Default::default()
            };
            let z = Szene::neu(&k, &d, None, "");
            assert_eq!(z.zahlen.len(), m.schalen.len());
            assert!((z.bereich.unwrap()[seite] - qual[key].as_f64().unwrap()).abs() < 1e-9);
        }
        for (modus, soll) in [(Modus::Sohldruck, 5.), (Modus::Setzung, 0.5)] {
            let k = Raum {
                modus,
                ..Default::default()
            };
            let z = Szene::neu(&k, &d, None, "G");
            assert!(z.offen.is_empty(), "{:?}", z.offen);
            assert_eq!(z.zahlen.len(), m.punkte.len());
            assert!(
                z.zahlen.iter().all(|(_, v, _)| (v - soll).abs() < 1e-6),
                "{:?}",
                z.bereich
            );
            let max = k
                .spitzen
                .suche(&d, &m, &l, modus, 0, Some(&s.teile[0].id), false)
                .max
                .unwrap();
            assert!((max.wert - soll).abs() < 1e-6);
            assert_eq!(max.fall, 0);
        }
    }
    #[test]
    fn starrarm_am_punktlager_behaelt_bauteilbezug() {
        let p = Plan::neu();
        let mut s = teil(&p, Art::Stab, &[[0.; 3], [4., 0., 0.]]);
        let mut e = Eingabe::default();
        e.beginnen(Art::Lager, "");
        e.fix = [true; 6];
        let b = [0., 0., -0.5];
        e.aufnehmen(b);
        einfuegen(&mut e, &mut s);
        e.beginnen(Art::Arm, "");
        e.lager.ziel = Some(String::new());
        e.aufnehmen([0.; 3]);
        e.aufnehmen(b);
        assert_eq!(einfuegen(&mut e, &mut s), Ziel::Arm(0));
        assert_eq!(s.arme[0].stelle, Stelle::Anfang);
        assert!(pruefe_arm(&s, &s.arme[0], None).is_err());
        e.beginnen(Art::Kraft, "");
        e.aufnehmen([4., 0., 0.]);
        e.v = [1., 0., -5.];
        e.fall = "Q".into();
        einfuegen(&mut e, &mut s);
        let m = s.netz(&p).unwrap();
        let l = crate::fem::rechnen(&m, false).unwrap();
        let f = &l.faelle[0];
        assert!((f.lager[0][4] + 20.5).abs() < 1e-6);
        let d = Daten {
            gesamt: None,
            stand: None,
            system: &s,
            p: &p,
            netz: Some(&m),
            lauf: Some(&l),
            probe: None,
            fall: 0,
            formen: vec![],
            vorschau: false,
        };
        let k = Raum {
            modus: Modus::Reaktion,
            ..Default::default()
        };
        let z = Szene::neu(&k, &d, None, "Q");
        assert!(z
            .obj
            .iter()
            .any(|a| a.info.contains("Bezug F") && a.info.contains("20.50000")));
        s.teile[0].versatz = Some([0., 0., 0.25]);
        let [q, r] = s.arme[0].punkte(&s.teile).unwrap();
        assert_eq!(q, b);
        assert_eq!(r, [0., 0., 0.25]);
    }
}
