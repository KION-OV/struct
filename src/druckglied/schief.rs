//! Zweiachsige Querschnittstragfähigkeit bei konstantem Bemessungsdruck.
//! EC2 3.1.7, 3.2.7(2)b, 5.8.9 und 6.1. Längeneinheit mm, Kraft N.
//! y und z werden von der gedrückten Ecke nach innen positiv gemessen.
//! Die Spiegelung ist nur für den doppelt symmetrischen Korb zulässig.
use super::*;
use std::f64::consts::FRAC_PI_2;

#[derive(Clone, Copy, Default, Debug)]
struct Faser {
    y: f64,
    z: f64,
    eps: f64,
}
impl Faser {
    fn uebergang(self, b: Self, eps: f64) -> Self {
        let t = ((eps - self.eps) / (b.eps - self.eps)).clamp(0., 1.);
        Self {
            y: self.y + t * (b.y - self.y),
            z: self.z + t * (b.z - self.z),
            eps,
        }
    }
}
#[derive(Clone, Copy, Debug, Default)]
struct Kraft {
    n: f64,
    my: f64,
    mz: f64,
}
impl Kraft {
    fn dazu(&mut self, g: &Geometrie, y: f64, z: f64, n: f64) {
        self.n += n;
        self.my += n * (g.h_mm * 0.5 - z);
        self.mz += n * (g.b_mm * 0.5 - y);
    }
    fn addieren(&self, k: &Self) -> Self {
        Self {
            n: self.n + k.n,
            my: self.my + k.my,
            mz: self.mz + k.mz,
        }
    }
}
#[derive(Clone, Copy)]
struct Vieleck {
    punkte: [Faser; 8],
    anz: usize,
}
impl Vieleck {
    fn leer() -> Self {
        Self {
            punkte: [Faser::default(); 8],
            anz: 0,
        }
    }
    fn add(&mut self, q: Faser) {
        self.punkte[self.anz] = q;
        self.anz += 1;
    }
    fn schneiden(&self, eps: f64, oberhalb: bool) -> Self {
        let mut neu = Self::leer();
        if self.anz == 0 {
            return neu;
        }
        let innen = |a: Faser| if oberhalb { a.eps >= eps } else { a.eps <= eps };
        let mut a = self.punkte[self.anz - 1];
        for &b in &self.punkte[..self.anz] {
            if innen(a) != innen(b) && a.eps != eps && b.eps != eps {
                neu.add(a.uebergang(b, eps))
            }
            if innen(b) {
                neu.add(b)
            }
            a = b;
        }
        neu
    }
    /// Integral von (1-u²) · (1,y,z), u = 1 - ε/2. Für den konstanten
    /// Bereich ist u null. Schwerpunkt und Kraft folgen aus den exakten
    /// Integralen der kubischen Polynome über baryzentrische Koordinaten.
    fn beton(&self, g: &Geometrie, k: &mut Kraft) {
        for j in 2..self.anz {
            let [a, b, c] = [self.punkte[0], self.punkte[j - 1], self.punkte[j]];
            let flaeche = ((b.y - a.y) * (c.z - a.z) - (c.y - a.y) * (b.z - a.z)).abs() * 0.5;
            if flaeche == 0. {
                continue;
            }
            let ecken = [a, b, c];
            let u = ecken.map(|p| (1. - p.eps * 0.5).clamp(0., 1.));
            let sum = u.iter().sum::<f64>();
            let s = 0.5 * (sum * sum + u.iter().map(|x| x * x).sum::<f64>());
            for (p, w) in ecken.into_iter().zip(u) {
                let anteil = (10. - s - w * (sum + w)) / 30.;
                k.dazu(g, p.y, p.z, flaeche * g.fcd_mpa * anteil);
            }
        }
    }
}
#[derive(Clone, Copy, Debug)]
struct Ebene {
    sin: f64,
    cos: f64,
    hoehe: f64,
    x: f64,
    rand: f64,
}
impl Ebene {
    fn neu(g: &Geometrie, w: f64, r: f64) -> Self {
        let (sin, cos) = if w == FRAC_PI_2 {
            (1., 0.)
        } else {
            w.sin_cos()
        };
        let hoehe = g.b_mm * sin + g.h_mm * cos;
        let x = hoehe * r / (1. - r);
        let rand = if x <= hoehe {
            3.5
        } else {
            2. * x / (x - 3. * hoehe / 7.)
        };
        Self {
            sin,
            cos,
            hoehe,
            x,
            rand,
        }
    }
    fn faser(&self, y: f64, z: f64) -> Faser {
        Faser {
            y,
            z,
            eps: self.rand * (1. - (y * self.sin + z * self.cos) / self.x),
        }
    }
    fn rechteck(&self, g: &Geometrie) -> Vieleck {
        let mut v = Vieleck::leer();
        for [y, z] in [[0., 0.], [g.b_mm, 0.], [g.b_mm, g.h_mm], [0., g.h_mm]] {
            v.add(self.faser(y, z));
        }
        v
    }
    fn resultierende(self, g: &Geometrie) -> ZustandSchief {
        let druck = self.rechteck(g).schneiden(0., true);
        let mut beton = Kraft::default();
        druck.schneiden(2., false).beton(g, &mut beton);
        druck.schneiden(2., true).beton(g, &mut beton);
        let a = g.stahl_mm2 / g.staebe_ab_ecke_mm.len() as f64;
        let mut stahl = Kraft::default();
        let mut dehnung = [f64::INFINITY, f64::NEG_INFINITY];
        for s in &g.staebe_ab_ecke_mm {
            let q = self.faser(s.y, s.z);
            let sigma = (q.eps * 200.).clamp(-g.fyd_mpa, g.fyd_mpa);
            let verdraengt = (1. - (1. - 0.5 * q.eps.clamp(0., 2.)).powi(2)) * g.fcd_mpa;
            stahl.dazu(g, s.y, s.z, sigma * a);
            beton.dazu(g, s.y, s.z, -verdraengt * a);
            dehnung[0] = dehnung[0].min(q.eps);
            dehnung[1] = dehnung[1].max(q.eps);
        }
        ZustandSchief {
            gesamt: beton.addieren(&stahl),
            beton,
            stahl,
            ebene: self,
            dehnung,
        }
    }
}
#[derive(Clone, Copy)]
struct ZustandSchief {
    gesamt: Kraft,
    beton: Kraft,
    stahl: Kraft,
    ebene: Ebene,
    dehnung: [f64; 2],
}

/// Für die gegebene Richtung der Dehnungsänderung ergibt sich die
/// Neutralachstiefe aus dem Normalkraftgleichgewicht.
fn axial(g: &Geometrie, w: f64, n: f64) -> R<ZustandSchief> {
    let (mut a, mut b) = (1e-10, 1. - 1e-10);
    let kraft = |r| Ebene::neu(g, w, r).resultierende(g);
    if kraft(b).gesamt.n <= n {
        return Err("Druckkraft außerhalb des Dehnungsbereichs.".into());
    }
    for _ in 0..55 {
        let r = (a + b) * 0.5;
        let k = kraft(r);
        let rest = k.gesamt.n - n;
        if rest.abs() < 1e-9 * n.max(1000.) {
            return Ok(k);
        }
        if rest > 0. {
            b = r
        } else {
            a = r
        }
    }
    Err("Normalkraftgleichgewicht der geneigten Druckzone nicht erreicht.".into())
}
/// Die Momentenrichtung muss mit der Bemessung übereinstimmen.
/// Der Winkel der Druckzone ist bei schiefer Biegung vorab unbekannt.
fn radial(g: &Geometrie, n: f64, my: f64, mz: f64) -> R<ZustandSchief> {
    let betrag = my.hypot(mz);
    if !betrag.is_finite() || betrag <= 0. || my < 0. || mz < 0. {
        return Err("Momentenrichtung fehlt oder ist unzulässig.".into());
    }
    let (mut a, mut b) = (0., FRAC_PI_2);
    for _ in 0..52 {
        let w = if my == 0. {
            FRAC_PI_2
        } else if mz == 0. {
            0.
        } else {
            (a + b) * 0.5
        };
        let z = axial(g, w, n)?;
        let k = z.gesamt;
        let rest = (k.mz * my - k.my * mz) / betrag;
        if rest.abs() <= 1e-8 * k.my.hypot(k.mz).max(1000.) && k.my * my + k.mz * mz > 0. {
            return Ok(z);
        }
        if rest > 0. {
            b = w
        } else {
            a = w
        }
    }
    Err("Gleichgewicht um beide Achsen nicht erreicht. Schnitt gesondert untersuchen.".into())
}

#[derive(Clone, Debug, Serialize)]
pub(super) struct Nachrechnung {
    pub fall: String,
    pub stationen: usize,
    pub richtungen: usize,
    pub massgebend: Ort,
    pub n_ed_kn: f64,
    pub my_rd_knm: f64,
    pub mz_rd_knm: f64,
    pub eta_radial: f64,
    pub druckrichtung_grad: f64,
    pub drucktiefe_mm: f64,
    pub projektion_mm: f64,
    pub rand_promille: [f64; 2],
    pub stahl_promille: [f64; 2],
    pub beton_kn: f64,
    pub stahl_kn: f64,
    pub rest_kn: f64,
    pub querrest_knm: f64,
    pub exceeded: bool,
    pub hinweise: Vec<String>,
}
#[derive(Clone, Debug, Serialize)]
#[serde(untagged)]
pub(super) enum Pruefung {
    Berechnet(Box<Nachrechnung>),
    Offen { fall: String, blocked: String },
}

fn prueforte(z: &Zeile, f: Option<&stabschnitt::Fall>) -> Vec<Ort> {
    // Wir berücksichtigen beide Seiten jedes Sprungs. Der Suchpunkt des
    // Interaktionsnachweises kann zusätzlich zwischen den Stationen liegen.
    let mut orte = vec![z.massgebend.clone()];
    let Some(f) = f else { return orte };
    for s in &f.samples {
        let side = match s.side {
            "left" => "links",
            "right" => "rechts",
            _ => "innen",
        };
        orte.push(z.ort(Some(s.x_m), side, s.values[4], s.values[5]));
    }
    for p in f.samples.windows(2) {
        let (a, b) = (&p[0], &p[1]);
        if a.element_index != b.element_index {
            continue;
        }
        let dx = b.x_m - a.x_m;
        if dx <= 0. {
            continue;
        }
        let [y, mz] = momentenboegen(a, b);
        for m in [y, mz] {
            if m.c == 0. {
                continue;
            }
            let x = -m.b / (2. * m.c);
            if x > 0. && x < dx {
                orte.push(z.ort(Some(a.x_m + x), "Extremum", y.wert(x), mz.wert(x)));
            }
        }
    }
    orte
}

pub(super) fn pruefen(g: &Geometrie, z: &Zeile, f: Option<&stabschnitt::Fall>) -> Pruefung {
    match auswerten(g, z, prueforte(z, f)) {
        Ok(r) => Pruefung::Berechnet(Box::new(r)),
        Err(blocked) => Pruefung::Offen {
            fall: z.fall.clone(),
            blocked,
        },
    }
}

fn auswerten(g: &Geometrie, z: &Zeile, mut orte: Vec<Ort>) -> R<Nachrechnung> {
    let stationen = orte.len();
    let mut hinweise = vec![];
    // N bleibt innerhalb eines Falls konstant. Auf demselben Strahl ist
    // nur das größte Momentenpaar maßgebend. Keine Werte mischen.
    let winkel = |o: &Ort| o.mz_ed_abs_knm.atan2(o.my_ed_abs_knm);
    let laenge = |o: &Ort| o.my_ed_abs_knm.hypot(o.mz_ed_abs_knm);
    orte.sort_by(|a, b| {
        winkel(a)
            .total_cmp(&winkel(b))
            .then_with(|| laenge(b).total_cmp(&laenge(a)))
    });
    let mut strahlen = Vec::<Ort>::new();
    for ort in orte {
        if let Some(letzter) = strahlen.last_mut() {
            if (winkel(letzter) - winkel(&ort)).abs() <= 1e-13 {
                if laenge(&ort) > laenge(letzter) {
                    *letzter = ort
                }
                continue;
            }
        }
        strahlen.push(ort)
    }
    // Bei sehr fein unterteilten Stützen den Grenzzustand des Hauptnachweises
    // zusätzlich direkt prüfen. Die Begrenzung betrifft nur den Zusatzvergleich.
    if strahlen.len() > 512 {
        hinweise.push(format!("{} Richtungen. Direkte Querschnittsrechnung auf die maßgebende Station nach 5.39 beschränkt.",strahlen.len()));
        strahlen = vec![z.massgebend.clone()];
    }
    let richtungen = strahlen.len();
    let mut best = None;
    let mut max = -1.;
    let n = z.n_ed_kn * 1000.;
    for o in strahlen {
        let s = radial(g, n, o.my_ed_abs_knm, o.mz_ed_abs_knm)?;
        let eta = laenge(&o) * 1e6 / s.gesamt.my.hypot(s.gesamt.mz);
        if !eta.is_finite() || eta < 0. {
            return Err("Kein auswertbarer radialer Widerstand.".into());
        }
        if eta > max {
            max = eta;
            best = Some((o, s))
        }
    }
    let (o, s) = best.ok_or("Kein momententragender Schnitt.")?;
    let e = s.ebene;
    let k = s.gesamt;
    let querrest_knm = ((k.mz * o.my_ed_abs_knm - k.my * o.mz_ed_abs_knm) / laenge(&o)) * 1e-6;
    if max > 1. {
        hinweise.push("Die direkte Querschnittsrechnung überschreitet die Tragfähigkeit.".into())
    }
    Ok(Nachrechnung {
        fall: z.fall.clone(),
        stationen,
        richtungen,
        massgebend: o,
        n_ed_kn: z.n_ed_kn,
        my_rd_knm: k.my * 1e-6,
        mz_rd_knm: k.mz * 1e-6,
        eta_radial: max,
        druckrichtung_grad: e.sin.atan2(e.cos).to_degrees(),
        drucktiefe_mm: e.x,
        projektion_mm: e.hoehe,
        rand_promille: [e.rand, e.rand * (1. - e.hoehe / e.x)],
        stahl_promille: s.dehnung,
        beton_kn: s.beton.n * 0.001,
        stahl_kn: s.stahl.n * 0.001,
        rest_kn: (k.n - n) * 0.001,
        querrest_knm,
        exceeded: max > 1.,
        hinweise,
    })
}
pub(super) fn vergleich(n: &Nachweis) -> serde_json::Value {
    serde_json::json!({
        "method":"EC2 6.1 · zweiachsige Dehnungsebene mit Parabel-Rechteck und horizontalem Stahlast",
        "scope":"Direktvergleich der FEM-Stationen einschließlich Momentenextrema, Sprungseiten und maßgebender Stelle nach 5.39, bei manueller Eingabe nur die vorgegebenen Schnitte. Kein stetiges Maximum der direkten Rechnung.",
        "orientation":"Positive Beträge im gespiegelten Querschnitt. Druck positiv. Winkel der Druckzonentiefe ab z in Richtung y. Stahldehnungen als Minimum und Maximum.",
        "designApproved":false,
        "cases":n.faelle.iter().filter_map(|z|z.schief.as_ref()).collect::<Vec<_>>(),
    })
}

impl Nachrechnung {
    fn ebenenbild(&self, ui: &mut Ui, g: &Geometrie, v: &Eingabe) {
        use egui::{vec2, Color32, Stroke, StrokeKind};
        let w = ui.available_width().min(610.);
        if w < 184. {
            return;
        }
        let scale = ((w - 36.) / g.b_mm as f32).min(210. / g.h_mm as f32);
        let h = g.h_mm as f32 * scale;
        let (r, p) = ui.allocate_painter(vec2(w, h + 40.), egui::Sense::hover());
        let start = r.rect.left_top() + vec2(12., 12.);
        let at = |y: f64, z: f64| start + vec2(y as f32, z as f32) * scale;
        let w = self.druckrichtung_grad.to_radians();
        let eb = Ebene {
            sin: w.sin(),
            cos: w.cos(),
            hoehe: self.projektion_mm,
            x: self.drucktiefe_mm,
            rand: self.rand_promille[0],
        };
        let dunkel = ui.visuals().text_color();
        let grund = egui::Rect::from_min_max(start, at(g.b_mm, g.h_mm));
        p.rect_filled(grund, 0., ui.visuals().faint_bg_color);
        for (eps, farbe) in [
            (0., Color32::from_rgb(146, 210, 220)),
            (2., Color32::from_rgb(39, 155, 168)),
        ] {
            let teil = eb.rechteck(g).schneiden(eps, true);
            if teil.anz >= 3 {
                let pkte = teil.punkte[..teil.anz]
                    .iter()
                    .map(|q| at(q.y, q.z))
                    .collect();
                p.add(egui::Shape::convex_polygon(pkte, farbe, Stroke::NONE));
            }
        }
        p.rect_stroke(grund, 0., Stroke::new(1.3_f32, dunkel), StrokeKind::Inside);
        for stab in &g.staebe_ab_ecke_mm {
            let eps = eb.faser(stab.y, stab.z).eps;
            let mitte = at(stab.y, stab.z);
            let d = (v.korb.d as f32 * scale / 2.).max(1.7);
            let farbe = if eps < 0. {
                Color32::from_rgb(212, 94, 32)
            } else {
                Color32::from_rgb(15, 35, 57)
            };
            p.circle_filled(mitte, d, farbe);
            if r.hover_pos().is_some_and(|q| q.distance(mitte) <= d + 4.) {
                p.circle_stroke(mitte, d + 2., Stroke::new(1_f32, dunkel));
                r.clone().on_hover_text(format!(
                    "y {} · z {} mm\nε {} ‰ · σ {} MPa",
                    deutsch(stab.y),
                    deutsch(stab.z),
                    deutsch(eps),
                    deutsch((200. * eps).clamp(-g.fyd_mpa, g.fyd_mpa))
                ));
            }
        }
        for (text, ort) in [
            ("y →", grund.left_bottom() + vec2(0., 3.)),
            ("z ↓", grund.right_top() + vec2(3., 0.)),
        ] {
            p.text(
                ort,
                egui::Align2::LEFT_TOP,
                text,
                egui::FontId::proportional(13.),
                dunkel,
            );
        }
        ui.small("Türkis zeigt die Druckzone, der dunklere Teil das Spannungsplateau. Orange Stäbe stehen unter Zug. Ansicht von der gedrückten Ecke, für den symmetrischen Korb gespiegelt.");
        ui.collapsing("Dehnungen und Spannungen aller Stäbe", |ui| {
            for (i, s) in g.staebe_ab_ecke_mm.iter().enumerate() {
                let eps = eb.faser(s.y, s.z).eps;
                ui.label(format!(
                    "{} · y {} · z {} mm · ε {} ‰ · σ {} MPa",
                    i + 1,
                    deutsch(s.y),
                    deutsch(s.z),
                    deutsch(eps),
                    deutsch((200. * eps).clamp(-g.fyd_mpa, g.fyd_mpa))
                ));
            }
        });
    }
}
pub(super) fn anzeigen(ui: &mut Ui, g: &Geometrie, v: &Eingabe, f: &Zeile) {
    ui.separator();
    ui.strong("Geneigte Druckzone · EC2 6.1");
    match f.schief.as_ref() {
        Some(Pruefung::Berechnet(n)) => {
            let o = &n.massgebend;
            let ort = o.station_m.map_or_else(
                || o.seite.clone(),
                |x| format!("{} m ab A · {}", deutsch(x), o.seite),
            );
            ui.label(format!(
                "{} · η radial {} · {} Momentenrichtungen",
                ort,
                deutsch(n.eta_radial),
                n.richtungen
            ));
            for h in &n.hinweise {
                ui.colored_label(ui.visuals().warn_fg_color, h);
            }
            ui.label(format!(
                "|My,Ed| / |Mz,Ed| {} / {} kNm · zugehöriger Widerstand {} / {} kNm",
                deutsch(o.my_ed_abs_knm),
                deutsch(o.mz_ed_abs_knm),
                deutsch(n.my_rd_knm),
                deutsch(n.mz_rd_knm)
            ));
            ui.label(format!(
                "Druckzonentiefe {} von {} mm · Richtung {}° ab z · Randdehnungen {} / {} ‰",
                deutsch(n.drucktiefe_mm),
                deutsch(n.projektion_mm),
                deutsch(n.druckrichtung_grad),
                deutsch(n.rand_promille[0]),
                deutsch(n.rand_promille[1])
            ));
            ui.label(format!(
                "N aus Beton {} kN und Stahl {} kN · Gleichgewichtsreste {:.2e} kN und {:.2e} kNm",
                deutsch(n.beton_kn),
                deutsch(n.stahl_kn),
                n.rest_kn,
                n.querrest_knm
            ));
            n.ebenenbild(ui, g, v);
            ui.small("Radiale Ausnutzung bei festem N. Für automatische Fälle werden beide Sprungseiten, die Momentenextrema und die maßgebende Stelle nach 5.39 geprüft. Dazwischen bleibt die obere Schranke nach 5.39 maßgebend.");
        }
        Some(Pruefung::Offen { blocked, .. }) => {
            ui.colored_label(ui.visuals().warn_fg_color, blocked);
        }
        None => {
            ui.label("Querschnittsrechnung ausstehend.");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rechteck(b: f64, h: f64) -> Geometrie {
        let mut staebe_ab_ecke_mm = vec![];
        for z in [55., h / 2., h - 55.] {
            for y in [55., b / 2., b - 55.] {
                if y == b / 2. && z == h / 2. {
                    continue;
                }
                staebe_ab_ecke_mm.push(Stab { y, z });
            }
        }
        Geometrie {
            b_mm: b,
            h_mm: h,
            stahl_mm2: stahl(20.) * 8.,
            fcd_mpa: 17.,
            fyd_mpa: 500. / 1.15,
            staebe_ab_ecke_mm,
            min_licht_mm: 85.,
            max_buegel_mm: 180.,
            verdichtung_laenge_mm: 600.,
            hinweise: vec![],
        }
    }
    #[test]
    fn in_beiden_hauptachsen_entspricht_die_ebene_der_streifenloesung() {
        let g = rechteck(400., 590.);
        for n in [10_000., 525_000., 2_000_000., 4_500_000.] {
            for (i, p) in [[1., 0.], [0., 1.]].into_iter().enumerate() {
                let z = g.widerstand(i, n).unwrap();
                let q = radial(&g, n, p[0], p[1]).unwrap();
                let mr = q.gesamt.my.hypot(q.gesamt.mz);
                assert!((mr / z.m - 1.).abs() < 1e-7, "{i} {n} · {mr} / {}", z.m);
                assert!((q.ebene.x / z.x - 1.).abs() < 1e-7);
                assert!((q.gesamt.n - n).abs() < 0.01);
            }
        }
    }
    #[test]
    fn schraege_druckzone_mit_unabhaengiger_rasterintegration() {
        let g = rechteck(400., 590.);
        for n in [825_000., 4_500_000.] {
            let z = radial(&g, n, 60., 53.).unwrap();
            let e = z.ebene;
            assert!((z.gesamt.my / z.gesamt.mz - 60. / 53.).abs() < 1e-7);
            assert!((z.gesamt.n - n).abs() < 0.01);
            let mut k = Kraft::default();
            let spannung = |eps: f64| {
                if eps > 2. {
                    17.
                } else if eps > 0. {
                    17. * eps * (1. - eps / 4.)
                } else {
                    0.
                }
            };
            let dx = 0.5;
            for i in 0..800 {
                let y = (i as f64 + 0.5) * dx;
                for j in 0..1180 {
                    let z = (j as f64 + 0.5) * dx;
                    let f = spannung(e.faser(y, z).eps) * dx * dx;
                    k.n += f;
                    k.my += f * (295. - z);
                    k.mz += f * (200. - y);
                }
            }
            for st in &g.staebe_ab_ecke_mm {
                let eps = e.faser(st.y, st.z).eps;
                let kraft = ((eps * 200.).clamp(-g.fyd_mpa, g.fyd_mpa) - spannung(eps))
                    * std::f64::consts::PI
                    * 100.;
                k.n += kraft;
                k.my += (295. - st.z) * kraft;
                k.mz += (200. - st.y) * kraft;
            }
            for (a, b) in [(k.n, n), (k.my, z.gesamt.my), (k.mz, z.gesamt.mz)] {
                assert!((a / b - 1.).abs() < 2e-5, "{a} / {b}");
            }
            let gespiegelt = radial(&rechteck(590., 400.), n, 53., 60.).unwrap();
            assert!((gespiegelt.gesamt.my / z.gesamt.mz - 1.).abs() < 1e-7);
            assert!((gespiegelt.gesamt.mz / z.gesamt.my - 1.).abs() < 1e-7);
        }
        assert!(radial(&g, 50e6, 1., 1.).is_err());
    }
    #[test]
    fn quadrat_in_der_diagonale() {
        let q = radial(&rechteck(400., 400.), 862500., 70., 70.).unwrap();
        assert!((q.ebene.sin - q.ebene.cos).abs() < 1e-10);
        assert!((q.gesamt.my - q.gesamt.mz).abs() < 1e-5);
    }
}
