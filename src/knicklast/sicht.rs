use super::*;
use eframe::egui::{vec2, Align2, Color32, ComboBox, DragValue, FontId, Sense, Stroke, Ui};
use std::sync::{mpsc, Arc};
use std::time::Duration;

#[derive(Default)]
pub struct Sicht {
    schluessel: String,
    lauf: Option<(mpsc::Receiver<R<Ergebnis>>, Arc<AtomicBool>)>,
    fertig: Option<R<Ergebnis>>,
    blick: Blick,
    stelle: usize,
    schale: usize,
}
impl Drop for Sicht {
    fn drop(&mut self) {
        self.stoppen();
    }
}
fn formstand(e: &Eingabe, run: &str, m: &Netz, l: &Lauf) -> String {
    hash(&(
        "Eigenformen/1",
        run,
        &e.fall,
        e.formen,
        e.innen,
        l.anzahl,
        m.punkte.len(),
        m.staebe.len(),
        m.schalen.len(),
    ))
}
impl Sicht {
    pub(crate) fn formen<'a>(
        &'a self,
        e: &'a Eingabe,
        run: &str,
        m: &Netz,
        l: &Lauf,
    ) -> Option<crate::raum::Satz<'a>> {
        let r = self.fertig.as_ref()?.as_ref().ok()?;
        if self.schluessel != formstand(e, run, m, l)
            || r.positiv.is_empty() && r.negativ.is_empty()
        {
            return None;
        }
        Some(crate::raum::Satz::Knick {
            key: &self.schluessel,
            fall: &e.fall,
            aktiv: self.blick.form,
            positiv: &r.positiv,
            negativ: &r.negativ,
        })
    }
}
impl Sicht {
    fn stoppen(&mut self) {
        if let Some((_, flag)) = self.lauf.take() {
            flag.store(true, Ordering::Relaxed);
        }
    }
    fn leeren(&mut self) {
        self.stoppen();
        self.fertig = None;
        self.blick.form = 0;
        self.blick.knoten = None;
        self.schluessel.clear();
    }
    fn starten(&mut self, ui: &Ui, e: &Eingabe, m: &Netz, l: &Lauf, i: usize) {
        self.stoppen();
        self.fertig = None;
        let (tx, rx) = mpsc::channel();
        let flag = Arc::new(AtomicBool::new(false));
        let stop = flag.clone();
        let m = m.clone();
        let n = l.anzahl;
        let f = l.faelle[i].clone();
        let eingabe = e.clone();
        let ctx = ui.ctx().clone();
        let job = std::thread::Builder::new()
            .name("Knicklast".into())
            .spawn(move || {
                let r = rechnen(&eingabe, &m, i, &f, n, &stop);
                let _ = tx.send(r);
                ctx.request_repaint();
            });
        match job {
            Ok(_) => self.lauf = Some((rx, flag)),
            Err(x) => {
                self.fertig = Some(Err(format!(
                    "Eigenwertanalyse konnte nicht gestartet werden. {x}"
                )))
            }
        }
    }
    pub fn zeigen(
        &mut self,
        ui: &mut Ui,
        s: &System,
        v: &mut Option<Eingabe>,
        run: &str,
        fem: Option<(&Netz, &Lauf)>,
    ) {
        ui.heading("Kritischer Lastfaktor");
        ui.label("Globale Eigenformen des Gebäudes aus dem linearen FEM-Lauf");
        ui.small("α skaliert alle Kräfte des ausgewählten Lastbilds gemeinsam. Negative Werte gelten nur bei Lastumkehr.");
        if v.is_none() {
            self.leeren();
            if ui.button("Verzweigungsanalyse einrichten").clicked() {
                let fall = fem
                    .and_then(|(m, _)| {
                        m.design
                            .iter()
                            .find(|f| f.kind == "ULS_STR")
                            .map(|x| x.case.clone())
                            .or_else(|| m.faelle.first().cloned())
                    })
                    .unwrap_or_default();
                *v = Some(Eingabe {
                    fall,
                    ..Eingabe::default()
                });
            } else {
                return;
            }
        }
        if ui.small_button("Analyse entfernen").clicked() {
            self.leeren();
            *v = None;
            return;
        }
        let Some(e) = v.as_mut() else {
            return;
        };
        let Some((m, l)) = fem else {
            self.leeren();
            ui.label("Zuerst das lineare Gebäudemodell rechnen.");
            if !e.fall.is_empty() {
                ui.small(format!("Gespeicherter Bezugsfall · {}", e.fall));
            }
            return;
        };
        let vorher = (e.fall.clone(), e.formen, e.innen);
        ComboBox::from_id_salt("knicklast_bezug")
            .selected_text(if e.fall.is_empty() {
                "Bezugsfall wählen"
            } else {
                &e.fall
            })
            .width(ui.available_width().clamp(120., 480.))
            .show_ui(ui, |ui| {
                for (i, name) in m.faelle.iter().enumerate() {
                    ui.selectable_value(
                        &mut e.fall,
                        name.clone(),
                        format!("{} · {name}", m.familie(i)),
                    );
                }
            });
        if let Some(c) = m.design.iter().find(|c| c.case == e.fall) {
            ui.small(c.text());
        }
        ui.horizontal_wrapped(|ui| {
            ui.add(DragValue::new(&mut e.formen).range(1..=8).speed(0.1));
            ui.label("Formen je Richtung");
            ui.add(DragValue::new(&mut e.innen).range(0..=6).speed(0.1));
            ui.label("innere Formen je Stabebene");
        });
        ui.small("0 übernimmt das kubische Stabfeld. Zusätzliche Formen erfassen das Ausbiegen zwischen den Knoten. Zur Kontrolle Netz und Ansatz verfeinern.");
        if vorher != (e.fall.clone(), e.formen, e.innen) {
            e.bestaetigung.clear();
        }
        let key = formstand(e, run, m, l);
        if self.schluessel != key {
            self.leeren();
            self.schluessel = key;
        }
        let i = match e.index(m, l) {
            Ok(i) => i,
            Err(x) => {
                ui.colored_label(ui.visuals().warn_fg_color, x);
                return;
            }
        };
        if let Err(x) = validieren(m, &l.faelle[i]) {
            self.leeren();
            ui.colored_label(ui.visuals().warn_fg_color, x);
            return;
        }
        if let Some((rx, _)) = &self.lauf {
            match rx.try_recv() {
                Ok(r) => {
                    self.fertig = Some(r);
                    self.lauf = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.fertig = Some(Err("Eigenwertanalyse wurde unterbrochen.".into()));
                    self.lauf = None;
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Eigenformen berechnen");
                        if ui.button("Abbrechen").clicked() {
                            self.stoppen();
                        }
                    });
                    ui.ctx().request_repaint_after(Duration::from_millis(250));
                }
            }
        } else if ui.button("Eigenformen berechnen").clicked() {
            self.starten(ui, e, m, l, i);
        }
        if let Some(Err(x)) = &self.fertig {
            ui.colored_label(ui.visuals().error_fg_color, x);
        }
        if let Some(Ok(r)) = &self.fertig {
            ui.separator();
            if let Some(a) = r.vorwaerts.faktor {
                ui.strong(format!("Erster positiver Faktor   αcr = {}", zahl(a)));
            } else {
                ui.strong("Positiver kritischer Faktor offen");
            }
            ui.label(&r.vorwaerts.hinweis);
            if let Some(a) = r.rueckwaerts.faktor {
                ui.label(format!("Lastumkehr   α = {}", zahl(a)));
            }
            ui.small(&r.rueckwaerts.hinweis);
            for t in &r.hinweise {
                ui.colored_label(ui.visuals().warn_fg_color, t);
            }
            self.blick.zeigen(ui, m, r);
            ui.collapsing("Rechenweg und numerische Kontrolle", |ui| weg(ui, r));
            ui.collapsing("Kräfte des Bezugsfalls", |ui| {
                kraefte(ui, m, &l.faelle[i], r, &mut self.stelle, &mut self.schale)
            });
        }
        ui.separator();
        vergleich(
            ui,
            e,
            s,
            run,
            m,
            self.fertig.as_ref().and_then(|r| r.as_ref().ok()),
        );
        ui.small(GRENZEN);
        ui.strong("Prüfung offen");
    }
}
fn zahl(a: f64) -> String {
    if (0.001..1e5).contains(&a.abs()) {
        format!("{a:.6}")
    } else {
        format!("{a:.5e}")
    }
}
fn weg(ui: &mut Ui, r: &Ergebnis) {
    ui.label(METHODE);
    ui.label(format!(
        "{} Gleichungen aus dem FEM-Lauf + {} freie Biegewinkel + {} innere Biegeformen = {}",
        r.gleichungen,
        r.bezugszustand.freie_biegewinkel,
        r.bezugszustand.innere_biegeformen,
        r.dimension
    ));
    ui.small("Stäbe ∫ −N(x) · B′ᵀB′ dx in beiden Ebenen. Schalen ∫ −∇wᵀ N ∇w dA. Versatzarme mit der zweiten Variation der starren Bindung.");
    ui.label(format!(
        "{} · {} Beiträge · {} Suchrichtungen · {} Matrixanwendungen",
        r.verfahren, r.rangbeitraege, r.teilraum, r.anwendungen
    ));
    ui.small(format!("K = LLᵀ · A = L⁻¹G L⁻ᵀ · μ = 1/α · relativer Rest ‖Aq − μq‖ / |μ| ≤ 10⁻⁷ · kleinster relativer Pivot {:.3e}",r.pivot));
    for q in [&r.vorwaerts, &r.rueckwaerts] {
        if let (Some(a), Some(b), Some(p)) = (q.faktor, q.innen, q.pivot) {
            ui.label(format!(
                "α = {} · β = {} · kleinster relativer Pivot der Kontrolle {p:.3e}",
                zahl(a),
                zahl(b)
            ));
        }
    }
    ui.small("Die Kontrolle über K − β G begrenzt nur den ersten Betrag im diskreten Modell. Die räumliche Diskretisierung benötigt eine eigene Konvergenzprüfung.");
    ui.small(NORMIERUNG);
    ui.small(STAB);
}
fn kraefte(ui: &mut Ui, m: &Netz, f: &Fall, r: &Ergebnis, stab: &mut usize, schale: &mut usize) {
    ui.label(format!(
        "Rest des FEM-Laufs {:.2e} · Kräfte in kN · Momente in kNm",
        f.fehler
    ));
    ui.small(format!(
        "Summe der Lasten {:.4?} · Auflager {:.4?}",
        f.last, f.reaktion
    ));
    let d = &r.bezugszustand;
    if !d.stab_n_kn.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.label("Stabelement");
            ui.add(DragValue::new(stab).range(0..=d.stab_n_kn.len() - 1));
        });
        *stab = (*stab).min(d.stab_n_kn.len() - 1);
        let (a, b, _, _, id) = &m.staebe[*stab];
        let [na, nb] = d.stab_n_kn[*stab];
        ui.label(format!(
            "{id} · Knoten {a} → {b} · Nₐ = {na:.4} kN · Nᵦ = {nb:.4} kN"
        ));
    }
    if !d.membran_kn_m.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.label("Schalenelement");
            ui.add(DragValue::new(schale).range(0..=d.membran_kn_m.len() - 1));
        });
        *schale = (*schale).min(d.membran_kn_m.len() - 1);
        ui.label(format!("{} · Nx, Ny, Nxy in kN/m", m.schalen[*schale].2));
        for n in &d.membran_kn_m[*schale] {
            ui.monospace(format!("{n:.4?}"));
        }
    }
    if !d.arm_ende_kn.is_empty() {
        ui.collapsing(format!("{} Versatzarme", m.arme.len()), |ui| {
            for (a, v) in m.arme.iter().zip(&d.arm_ende_kn) {
                ui.small(format!("{} · Ende {} · {v:.4?} kN", a.id, a.ende));
            }
        });
    }
    ui.small(SCHALEN);
}

fn vergleich(ui: &mut Ui, e: &mut Eingabe, s: &System, run: &str, m: &Netz, r: Option<&Ergebnis>) {
    if ui
        .checkbox(
            &mut e.vergleich,
            "Elastischen EC3-Vergleich für diese Kombination ergänzen",
        )
        .changed()
    {
        e.bestaetigung.clear();
    }
    if !e.vergleich {
        return;
    }
    ui.small(BEZUG);
    if let Some(n) = &s.norm {
        ui.label(format!("{} · {} · {}", n.country, n.region, n.basis));
    }
    let alt = e.stand(run);
    ComboBox::from_id_salt("eigen_norm")
        .selected_text(e.norm.text())
        .show_ui(ui, |ui| {
            for a in [
                Ausgabe::Offen,
                Ausgabe::DE2015,
                Ausgabe::DE2018,
                Ausgabe::DE2022,
                Ausgabe::AT2017,
            ] {
                ui.selectable_value(&mut e.norm, a, a.text());
            }
        });
    ui.small("Projektbezogene Einführung der Ausgabe und Geltung im Bundesland");
    ui.text_edit_singleline(&mut e.geltung);
    ui.horizontal_wrapped(|ui| {
        ui.label("Vergleichswert αcr");
        ui.add(DragValue::new(&mut e.grenze).speed(0.1));
    });
    ui.small("Der Wert 10 stammt aus der elastischen Grundregel. Nationale Festlegung, Abschnitt und eventuelle Verschärfung belegen.");
    ui.text_edit_singleline(&mut e.fundstelle);
    ui.small("Vergleich mit feinerem Netz und Prüfung der maßgebenden Eigenform");
    ui.text_edit_multiline(&mut e.netzpruefung);
    let stand = e.stand(run);
    if alt != stand {
        e.bestaetigung.clear();
    }
    if let Err(x) = e.bezugsdaten(s, run, m) {
        ui.colored_label(ui.visuals().warn_fg_color, x);
        return;
    }
    let Some(r) = r else {
        ui.label("Für den Vergleich zuerst die Eigenformen berechnen.");
        return;
    };
    if r.vorwaerts.faktor.is_none() || r.pivot < 1e-7 {
        ui.label("Erster positiver Faktor oder Kondition noch offen.");
        return;
    }
    let mut bestaetigt = e.bestaetigung == stand;
    if ui.checkbox(&mut bestaetigt,"Geltung, elastisches Modell, proportionalen Lastpfad und Konvergenz für diesen Stand geprüft").changed() {
        e.bestaetigung=if bestaetigt {stand}else{String::new()};
    }
    match e.einordnung(s, run, m, r) {
        Ok(t) => {
            ui.label(t);
        }
        Err(x) => {
            ui.colored_label(ui.visuals().warn_fg_color, x);
        }
    }
    ui.small("Der Vergleich gilt ausschließlich für die angezeigte Kombination. Bauteile und weitere maßgebende Kombinationen einzeln untersuchen.");
}

struct Blick {
    form: usize,
    horizontal: f64,
    hoch: f64,
    amplitude: f64,
    umkehren: bool,
    knoten: Option<usize>,
}
impl Default for Blick {
    fn default() -> Self {
        Self {
            form: 0,
            horizontal: 35.,
            hoch: 25.,
            amplitude: 8.,
            umkehren: false,
            knoten: None,
        }
    }
}
impl Blick {
    fn zeigen(&mut self, ui: &mut Ui, m: &Netz, r: &Ergebnis) {
        let n = r.positiv.len() + r.negativ.len();
        if n == 0 {
            return;
        }
        self.form = self.form.min(n - 1);
        ui.horizontal_wrapped(|ui| {
            for (i, q) in r.positiv.iter().chain(&r.negativ).enumerate() {
                let name = if i < r.positiv.len() {
                    format!("+{}", i + 1)
                } else {
                    format!("−{}", i - r.positiv.len() + 1)
                };
                if ui
                    .selectable_label(self.form == i, format!("{name}    {}", zahl(q.faktor)))
                    .clicked()
                {
                    self.form = i;
                }
            }
        });
        let Some(form) = r.positiv.iter().chain(&r.negativ).nth(self.form) else {
            return;
        };
        let [stab, schale, arm] = form.arbeit;
        ui.label(format!(
            "α = {} · relativer Rest {:.2e}",
            zahl(form.faktor),
            form.rest
        ));
        ui.small(format!(
            "Geometrische Arbeit · Stäbe {:.1} % · Schalen {:.1} % · Arme {:.1} %",
            100. * stab,
            100. * schale,
            100. * arm
        ));
        if form.faktor < 0. {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                "Vollständige Lastumkehr · nur Diagnose",
            );
        }
        ui.horizontal_wrapped(|ui| {
            for (name, h, b) in [
                ("3D", 35., 25.),
                ("XZ", 0., 0.),
                ("YZ", 90., 0.),
                ("XY", 0., 90.),
            ] {
                if ui.small_button(name).clicked() {
                    self.horizontal = h;
                    self.hoch = b;
                }
            }
            ui.add(
                DragValue::new(&mut self.amplitude)
                    .speed(0.1)
                    .range(0.1..=35.)
                    .suffix(" %"),
            );
            ui.checkbox(&mut self.umkehren, "Vorzeichen wechseln");
        });
        self.bild(ui, m, form);
        ui.small("Ziehen zum Drehen, Knoten anklicken für Werte. Grau zeigt das Modell, Farbe die frei überhöhte Eigenform.");
        match &form.spitze {
            Spitze::Knoten(i) => {
                ui.label(format!("Maximum am Knoten {i} · {}", m.bezug(*i)));
            }
            Spitze::Stab { element, t } => {
                let (a, b, _, _, id) = &m.staebe[*element];
                ui.label(format!(
                    "Maximum im Stab {id} · Knoten {a} → {b} · x/L = {t:.4}"
                ));
            }
        }
        if let Some(i) = self.knoten.filter(|&i| i < m.punkte.len()) {
            ui.label(format!(
                "Knoten {i} · {} · Lage {:.3?} m",
                m.bezug(i),
                m.punkte[i]
            ));
            ui.small(format!(
                "Normierter Weg {:.5?} · Drehung {:.5?} je m",
                form.u[i], form.drehung[i]
            ));
        }
    }
    fn bild(&mut self, ui: &mut Ui, m: &Netz, form: &Form) {
        let breite = ui.available_width().clamp(110., 1100.);
        let hoehe = (breite * 0.78).clamp(225., 520.);
        let (r, p) = ui.allocate_painter(vec2(breite, hoehe), Sense::click_and_drag());
        if r.dragged() {
            let d = r.drag_delta();
            self.horizontal = (self.horizontal + 0.4 * d.x as f64).rem_euclid(360.);
            self.hoch = (self.hoch + 0.4 * d.y as f64).clamp(-90., 90.);
        }
        let (s, c) = self.horizontal.to_radians().sin_cos();
        let (t, b) = self.hoch.to_radians().sin_cos();
        let ebene = |[x, y, z]: Punkt| [x * c + y * s, (x * s - y * c) * t - z * b];
        let mut min = [f64::INFINITY; 3];
        let mut max = [f64::NEG_INFINITY; 3];
        for &v in &m.punkte {
            for j in 0..3 {
                min[j] = min[j].min(v[j]);
                max[j] = max[j].max(v[j]);
            }
        }
        let span = norm(minus(max, min)).max(1e-10);
        let mut lo = [f64::INFINITY; 2];
        let mut hi = [f64::NEG_INFINITY; 2];
        for &v in &m.punkte {
            let xy = ebene(v);
            for j in 0..2 {
                lo[j] = lo[j].min(xy[j]);
                hi[j] = hi[j].max(xy[j]);
            }
        }
        let amp = span * self.amplitude / 100. * if self.umkehren { -1. } else { 1. };
        let scale = ((breite - 24.) as f64 / (hi[0] - lo[0] + 2. * amp.abs()))
            .min((hoehe - 40.) as f64 / (hi[1] - lo[1] + 2. * amp.abs()));
        let ort = |v: Punkt, u: Punkt| {
            let xy = ebene(std::array::from_fn(|j| v[j] + amp * u[j]));
            r.rect.center()
                + vec2(
                    ((xy[0] - (lo[0] + hi[0]) / 2.) * scale) as f32,
                    ((xy[1] - (lo[1] + hi[1]) / 2.) * scale) as f32,
                )
        };
        let grau = ui.visuals().text_color().gamma_multiply(0.32);
        let akzent = ui.visuals().hyperlink_color;
        let art = |u: Punkt| {
            let w = norm(u).clamp(0., 1.);
            let warm = Color32::from_rgb(227, 128, 47);
            let f = |a: u8, b: u8| (a as f64 * (1. - w) + b as f64 * w) as u8;
            Color32::from_rgb(
                f(akzent.r(), warm.r()),
                f(akzent.g(), warm.g()),
                f(akzent.b(), warm.b()),
            )
        };
        let null = |i: usize| ort(m.punkte[i], [0.; 3]);
        let punkt = |i: usize| ort(m.punkte[i], form.u[i]);
        for (q, _, _) in &m.schalen {
            for (&a, &b) in q.iter().zip(q.iter().cycle().skip(1)) {
                p.line_segment([null(a), null(b)], Stroke::new(0.8_f32, grau));
                p.line_segment([punkt(a), punkt(b)], Stroke::new(1.1_f32, art(form.u[a])));
            }
        }
        for a in &m.arme {
            p.line_segment([null(a.bezug), null(a.ende)], Stroke::new(1_f32, grau));
            p.line_segment(
                [punkt(a.bezug), punkt(a.ende)],
                Stroke::new(1.8_f32, ui.visuals().text_color()),
            );
        }
        for (i, &(a, b, ..)) in m.staebe.iter().enumerate() {
            p.line_segment([null(a), null(b)], Stroke::new(1.25_f32, grau));
            let mut vorher = punkt(a);
            let d = minus(m.punkte[b], m.punkte[a]);
            let segmente = if m.staebe.len() < 1000 { 32 } else { 12 };
            for j in 1..=segmente {
                let t = j as f64 / segmente as f64;
                let v = std::array::from_fn(|k| m.punkte[a][k] + t * d[k]);
                let u = geometrie::stabweg(m, form, i, t);
                let hier = ort(v, u);
                p.line_segment([vorher, hier], Stroke::new(2_f32, art(u)));
                vorher = hier;
            }
        }
        for &i in &m.lager {
            p.circle_stroke(null(i), 3., Stroke::new(1.2_f32, ui.visuals().text_color()));
        }
        if let Some(klick) = r.interact_pointer_pos().filter(|_| r.clicked()) {
            self.knoten = (0..m.punkte.len())
                .map(|i| (i, punkt(i).distance(klick).min(null(i).distance(klick))))
                .filter(|t| t.1 < 15.)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|t| t.0);
        }
        if let Some(i) = self.knoten.filter(|&i| i < m.punkte.len()) {
            p.circle_filled(punkt(i), 4., akzent);
        }
        let o = r.rect.left_bottom() + vec2(32., -34.);
        for (v, t) in [
            ([1., 0., 0.], "X"),
            ([0., 1., 0.], "Y"),
            ([0., 0., 1.], "Z"),
        ] {
            let [x, y] = ebene(v);
            let d = vec2(x as f32, y as f32);
            if d.length() < 0.1 {
                continue;
            }
            p.line_segment([o, o + 18. * d], Stroke::new(1_f32, akzent));
            p.text(
                o + 25. * d,
                Align2::CENTER_CENTER,
                t,
                FontId::proportional(11.),
                akzent,
            );
        }
    }
}
