use super::*;
pub(super) use ansicht3d::{abstand, Bild, Blick};
pub(super) fn farbe(c: Rgb) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}
fn raster(k: &Raum, mut linie: impl FnMut(Punkt, Punkt, Rgb)) {
    let z = &k.szene;
    if k.entwurf.aktiv() || z.obj.is_empty() {
        let j = k.entwurf.ebene;
        let raster = k.entwurf.raster * (z.mass / (k.entwurf.raster * 100.)).ceil().max(1.);
        if let Some(bezug) = k
            .entwurf
            .bezug
            .filter(|_| k.entwurf.am_teil && k.entwurf.aktiv())
        {
            match bezug {
                eingabe::Bezug::Flaeche {
                    start,
                    basis: [x, y, _],
                } => {
                    for (a, b) in [(x, y), (y, x)] {
                        let center = minus(z.mitte, start);
                        let na = (stahl::dot(a, center) / raster).round();
                        let nb = (stahl::dot(b, center) / raster).round();
                        for i in -55..=55 {
                            let q = na + i as f64;
                            let pos = plus(start, mal(a, q * raster));
                            linie(
                                plus(pos, mal(b, (nb - 55.) * raster)),
                                plus(pos, mal(b, (nb + 55.) * raster)),
                                if q == 0. {
                                    [148, 179, 192]
                                } else {
                                    [221, 229, 234]
                                },
                            );
                        }
                    }
                }
                eingabe::Bezug::Achse { start, x, len } => {
                    let y = crate::stabschnitt::achsen(x)[2];
                    for i in 0..=((len / raster).min(1000.) as usize) {
                        let q = plus(start, mal(x, i as f64 * raster));
                        linie(
                            minus(q, mal(y, raster * 0.1)),
                            plus(q, mal(y, raster * 0.1)),
                            [148, 179, 192],
                        );
                    }
                }
            }
            return;
        }
        let mut mitte = z.mitte;
        mitte[j] = k.entwurf.h;
        for axis in [(j + 1) % 3, (j + 2) % 3] {
            let o = 3 - j - axis;
            for i in -55..=55 {
                let mut p = mitte;
                p[axis] = ((mitte[axis] / raster).round() + i as f64) * raster;
                p[o] -= raster * 55.;
                let mut q = p;
                q[o] += raster * 110.;
                linie(
                    p,
                    q,
                    if p[axis].abs() < 1e-8 {
                        [159, 180, 197]
                    } else {
                        [223, 231, 237]
                    },
                )
            }
        }
    }
}
impl Raum {
    pub(super) fn zeichnen(
        &mut self,
        ui: &mut Ui,
        wahl: &mut Option<String>,
        height: f32,
        lesen: bool,
        erster_start: bool,
    ) {
        let (r, a) = ui.allocate_exact_size(
            vec2(ui.available_width(), height),
            if self.ausgabe.aktiv {
                Sense::hover()
            } else {
                Sense::click_and_drag()
            },
        );
        let size = [r.width(), r.height()].map(|v| v.round().clamp(8., 4096.) as usize);
        self.zoomen(size);
        let pos = ui
            .input(|i| i.pointer.hover_pos())
            .filter(|p| r.contains(*p));
        let mouse = (a.hovered() && !self.ausgabe.aktiv)
            .then_some(pos)
            .flatten();
        let doppel = a.double_clicked() && !self.entwurf.aktiv();
        let scroll = self.blick.steuern(ui, &a, mouse, doppel);
        if doppel {
            self.fokus = None;
        }
        let cfg = gpu::config(ui.ctx()).filter(|_| !self.cpu);
        let gpu = cfg.is_some() && gpu::Model::moeglich(&self.szene.bildfeld());
        self.anzeige = match cfg.as_ref() {
            Some(_) if !gpu => "CPU · Speichergrenze",
            Some(cfg) if cfg.software => "WGPU · Software",
            Some(_) => "GPU",
            None => "CPU",
        }
        .into();
        if let Some(cfg) = cfg.filter(|_| gpu) {
            self.gpu
                .get_or_insert_with(|| gpu::Model::new(cfg, &self.szene.bildfeld()));
        } else {
            self.gpu = None
        }
        let ss = if gpu || a.dragged() || scroll != 0. || size[0] * size[1] > 780000 {
            1
        } else {
            2
        };
        if self.bild.as_ref().is_none_or(|b| {
            b.blick != self.blick
                || b.size != size
                || b.ss != ss
                || &b.wahl != wahl
                || b.glas != self.sicht.glas
                || b.texture.is_none() != gpu
        }) {
            let mut feld = self.szene.bildfeld();
            feld.fachfarben |= matches!(
                self.modus,
                Modus::Karte | Modus::Bewehrung | Modus::Last | Modus::Knoten | Modus::Reaktion
            );
            self.bild = Some(Bild::bauen(
                ui.ctx(),
                &feld,
                self.blick,
                ansicht3d::Darstellung {
                    size,
                    ss,
                    wahl: wahl.as_ref(),
                    glas: self.sicht.glas.as_ref(),
                    schnitt: self.schnitt,
                    gpu,
                },
                |linie| raster(self, linie),
            ));
        }
        let b = self.bild.as_ref().unwrap();
        let p = ui.painter_at(r);
        if let Some(model) = &self.gpu {
            let at = |q| r.min + b.cam.screen(welt(q, self.szene.mitte)).to_vec2();
            raster(self, |a, b, c| {
                p.line_segment([at(a), at(b)], Stroke::new(0.65_f32, farbe(c)));
            });
            model.paint(&p, r, b, &self.szene.bildfeld(), self.schnitt);
        } else if let Some(t) = b.texture.as_ref() {
            p.image(
                t.id(),
                r,
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                WHITE,
            );
        }
        let o = self.szene.mitte;
        let at = |x: Punkt| r.min + b.cam.screen(welt(x, o)).to_vec2() / ss as f32;
        let origin = r.left_bottom() + vec2(40., -38.);
        let mut hit = mouse
            .filter(|_| !a.dragged() && !self.entwurf.aktiv())
            .map_or(0, |x| match &self.gpu {
                Some(model) => model
                    .index
                    .hit(&self.szene.bildfeld(), b, x - r.min, self.schnitt),
                None => b.hit(x - r.min),
            });
        let mut dist = 9.;
        let mut marker = |q: Pos2, id: u32| {
            if let Some(d) = mouse.map(|x| x.distance(q)) {
                if d < dist {
                    dist = d;
                    hit = id;
                }
            }
        };
        let mut maxima = [0.0_f64; 2];
        for m in &self.szene.marken {
            if let Some(v) = m.v {
                let j = usize::from(m.symbol == "M");
                maxima[j] = maxima[j].max(norm(v));
            }
        }
        for m in &self.szene.marken {
            if b.glas
                .as_ref()
                .is_some_and(|id| self.szene.objekt(m.id).is_some_and(|t| t.id == *id))
                || (!self.szene.pfeile_vorn && vektoren::raeumlich(m))
                || (gpu && m.symbol == "·")
                || abstand(m.p, self.schnitt) < 0.
            {
                continue;
            }
            let q = at(m.p);
            if m.symbol == "·" {
                let pt = b.cam.project(welt(m.p, o));
                let i = pt.1.max(0.) as usize * size[0] * ss + pt.0.max(0.) as usize;
                if b.tiefe.get(i).is_some_and(|t| *t > pt.2 + 2. / b.cam.scale) {
                    continue;
                }
            }
            if !r.expand(40.).contains(q) {
                continue;
            }
            let c = farbe(m.farbe);
            let st = Stroke::new(1.7_f32, c);
            if let Some(v) = m.v {
                let axis = matches!(m.symbol, "x" | "y" | "z");
                let vec = if norm(v) < 1e-12 {
                    Vec2::ZERO
                } else {
                    (at(plus(m.p, einheit(v))) - q) / (b.cam.scale / ss as f32)
                };
                let len = if axis {
                    23.
                } else {
                    16. + 34. * (norm(v) / maxima[usize::from(m.symbol == "M")].max(1e-12)) as f32
                };
                let start = if axis || m.symbol == "R" {
                    q
                } else {
                    q - vec * len
                };
                let end = start + vec * len;
                if vec.length() > 0.03 {
                    p.arrow(start, vec * len, st);
                } else {
                    p.circle_stroke(q, 4., st);
                }
                let label = if axis || m.symbol == "R" { end } else { start };
                p.text(
                    label + vec2(0., -3.),
                    Align2::CENTER_BOTTOM,
                    m.symbol,
                    sem(11.),
                    c,
                );
                marker(label, m.id);
                marker(start + vec * len * 0.5, m.id);
            } else {
                match m.symbol {
                    szene::VERTEILT => {
                        // Kleiner Fuß unterhalb des Knotens. Die Ergebnisprobe am Knoten selbst
                        // bleibt mit der Maus erreichbar, auch bei vielen Bodenfedern.
                        let fuss = q + vec2(0., 3.2);
                        p.circle(fuss, 1.75, c, Stroke::new(0.65_f32, WHITE));
                        if mouse.is_some_and(|x| x.distance(fuss) <= 2.4) {
                            marker(fuss, m.id);
                        }
                        continue;
                    }
                    "△" => {
                        let v = vec![q, q + vec2(-7., 11.), q + vec2(7., 11.)];
                        p.add(Shape::convex_polygon(v, WHITE, st));
                        marker(q + vec2(0., 7.), m.id);
                    }
                    "Licht" => {
                        p.circle(q, 5., WHITE, st);
                        for d in [vec2(3.2, 3.2), vec2(3.2, -3.2)] {
                            p.line_segment([q - d, q + d], st);
                        }
                    }
                    "Luft" => {
                        p.rect_filled(Rect::from_center_size(q, vec2(11., 11.)), 1, WHITE);
                        p.rect_stroke(
                            Rect::from_center_size(q, vec2(11., 11.)),
                            1,
                            st,
                            StrokeKind::Inside,
                        );
                        for i in [-2., 0., 2.] {
                            p.line_segment(
                                [q + vec2(-3., i), q + vec2(3., i)],
                                Stroke::new(0.9_f32, c),
                            );
                        }
                    }
                    "○" => {
                        p.circle(q, 4., WHITE, st);
                    }
                    _ => {
                        p.circle_filled(q, if m.symbol == "·" { 1.65 } else { 3.4 }, c);
                    }
                }
                marker(q, m.id);
            }
        }
        let mut schilder = Vec::<Rect>::new();
        // Legende und Raumnummern bleiben auch bei reduziertem Platz getrennt.
        if !self.szene.raumfarben.is_empty() && r.width() >= 260. && r.height() >= 120. {
            let max = ((r.height() * 0.43 / 19.).floor() as usize).clamp(2, 8);
            let n = self.szene.raumfarben.len();
            for (j, (klasse, c)) in self.szene.raumfarben.iter().take(max).enumerate() {
                let weitere = j + 1 == max && n > max;
                let label = if weitere {
                    format!("+ {} weitere", n - j)
                } else if klasse.chars().count() > 20 {
                    format!("{}…", klasse.chars().take(18).collect::<String>())
                } else {
                    klasse.clone()
                };
                let g = p.layout_no_wrap(label, sem(11.5), INK);
                let ort = r.min + vec2(8., 8. + j as f32 * 19.);
                let a = Rect::from_min_size(ort, vec2(g.size().x + 28., 18.));
                p.rect_filled(a, 3, WHITE.gamma_multiply(0.94));
                if !weitere {
                    p.rect_filled(
                        Rect::from_min_size(ort + vec2(4., 4.), vec2(10., 10.)),
                        2,
                        farbe(*c),
                    );
                }
                p.galley(ort + vec2(19., 2.), g, INK);
                schilder.push(a.expand(2.));
            }
        }
        if self.entwurf.vorschau.is_some()
            || !self.ohne_lastwerte
                && matches!(self.modus, Modus::Last | Modus::Knoten | Modus::Reaktion)
        {
            let mut genannt = std::collections::BTreeSet::new();
            for m in self.szene.marken.iter().filter(|m| vektoren::raeumlich(m)) {
                // Die Gesamtansicht bleibt bei dichten Gebäudelasten lesbar.
                // Alle Kräfte bleiben am Pfeil abfragbar.
                let platz = ((r.width() * r.height() / 16_000.) as usize).clamp(4, 80);
                if schilder.len() >= platz {
                    break;
                }
                if genannt.contains(&(m.id, m.symbol))
                    || abstand(m.p, self.schnitt) < 0.
                    || b.glas
                        .as_ref()
                        .is_some_and(|id| self.szene.objekt(m.id).is_some_and(|t| t.id == *id))
                {
                    continue;
                }
                let v = m.v.unwrap();
                let achse = einheit(v);
                let betrag = norm(v);
                let ratio = betrag / maxima[usize::from(m.symbol == "M")].max(1e-12);
                let q = at(m.p);
                let len = if self.szene.pfeile_vorn {
                    (16. + 34. * ratio) as f32 * ss as f32 / b.cam.scale
                } else {
                    (self.szene.pfeillaenge * (0.25 + 0.75 * ratio)) as f32
                };
                let ende = q
                    + (at(plus(m.p, achse)) - q)
                        * len
                        * match m.symbol {
                            "F" => -1.,
                            "M" => 0.58,
                            _ => 1.,
                        };
                if !r.contains(q) || !r.contains(ende) {
                    continue;
                }
                let unit = if m.symbol == "M" {
                    "kNm"
                } else {
                    self.szene.einheiten.get(&m.id).copied().unwrap_or("kN")
                };
                let zahl = if !(0.001..1e5).contains(&betrag) {
                    format!("{betrag:.2e}")
                } else {
                    format!("{betrag:.3}")
                        .trim_end_matches('0')
                        .trim_end_matches('.')
                        .to_owned()
                };
                let c = farbe(m.farbe);
                let g = p.layout_no_wrap(format!("{zahl} {unit}"), sem(11.), c);
                let dx = g.size().x * 0.5 + 10.;
                let dy = g.size().y * 0.5 + 11.;
                if let Some(rect) = [vec2(dx, -5.), vec2(-dx, -5.), vec2(0., -dy), vec2(0., dy)]
                    .into_iter()
                    .map(|d| Rect::from_center_size(ende + d, g.size()))
                    .find(|r2| {
                        r.shrink(5.).contains_rect(*r2)
                            && !schilder.iter().any(|a| a.intersects(r2.expand(4.)))
                    })
                {
                    p.line_segment([ende, rect.center()], Stroke::new(0.9_f32, c));
                    p.rect_filled(rect.expand(3.), 3, WHITE.gamma_multiply(0.95));
                    p.galley(rect.min, g, c);
                    schilder.push(rect.expand(5.));
                    genannt.insert((m.id, m.symbol));
                    if mouse.is_some_and(|h| rect.expand(3.).contains(h)) {
                        hit = m.id;
                    }
                }
            }
        }
        // Das gewählte Objekt zuerst beschriften. Bei großem Abstand zum Modell
        // nur kollisionsfreie Kennungen einblenden. Die volle ID bleibt im Inspektor.
        let karte = self.modus == Modus::Karte;
        // Der Abschnittstitel bleibt außerhalb der kleinen Teildreiecke.
        // Jedes Feld kann so auch bei eng stehenden Werten gewählt werden.
        if karte && !self.szene.beschriftung.is_empty() {
            if let Some(titel) = self.karte.abschnittstitel() {
                let g = p.layout(titel, sem(12.), WHITE, (r.width() - 34.).max(60.));
                let rand = Rect::from_min_size(r.min + vec2(6., 6.), g.size() + vec2(16., 9.));
                if rand.height() < r.height() * 0.3 && r.contains_rect(rand) {
                    schilder.push(rand.expand(4.));
                    p.rect_filled(rand, 5, INK.gamma_multiply(0.94));
                    p.galley(rand.min + vec2(8., 4.), g, WHITE);
                }
            }
        }
        let auswahl = wahl
            .as_ref()
            .or_else(|| karte.then_some(self.karte.ausserhalb.as_ref()).flatten());
        for gewaehlt in [true, false] {
            if !self.szene.raumfarben.is_empty() && !self.namen {
                break;
            }
            if (gewaehlt && auswahl.is_none()) || (!gewaehlt && !self.namen && !karte) {
                continue;
            }
            for (q, id) in &self.szene.namen {
                if schilder.len() >= 120 {
                    break;
                }
                if (auswahl == Some(id)) != gewaehlt
                    || b.glas.as_ref() == Some(id)
                    || abstand(*q, self.schnitt) < 0.
                {
                    continue;
                }
                let a = at(*q);
                if !r.contains(a) {
                    continue;
                }
                let mut titel = self
                    .szene
                    .titel
                    .get(id)
                    .cloned()
                    .unwrap_or_else(|| kurz(id));
                if karte {
                    if let Some(tag) = self.karte.schild(id) {
                        titel.push_str(" · ");
                        titel.push_str(&tag);
                    } else if !gewaehlt && !self.namen {
                        continue;
                    }
                }
                let g = p.layout_no_wrap(titel, sem(12.), INK);
                let mut rect = Rect::from_center_size(a - vec2(0., 15.), g.size());
                if !r.shrink(5.).contains_rect(rect) {
                    if !gewaehlt
                        || rect.width() + 10. > r.width()
                        || rect.height() + 10. > r.height()
                    {
                        continue;
                    }
                    let e = rect.size() * 0.5 + vec2(5., 5.);
                    rect =
                        Rect::from_center_size(rect.center().clamp(r.min + e, r.max - e), g.size());
                }
                let rand = rect.expand(3.);
                if schilder.iter().any(|s| s.intersects(rand)) {
                    continue;
                }
                schilder.push(rand.expand(2.));
                if karte && mouse.is_some_and(|h| rand.contains(h)) {
                    if let Some(i) = self.szene.obj.iter().position(|o| o.id == *id) {
                        hit = i as u32 + 1;
                    }
                }
                p.rect_filled(rand, 3, WHITE.gamma_multiply(0.93));
                p.galley(rect.min, g, INK);
            }
        }
        let sichtbar = |q: Punkt, id: u32| {
            if abstand(q, self.schnitt) < 0.
                || b.glas
                    .as_ref()
                    .is_some_and(|id2| self.szene.objekt(id).is_some_and(|t| t.id == *id2))
            {
                return false;
            }
            let V(x, y, d) = b.cam.project(welt(q, o));
            // Ein gemeinsamer Strahl für die wirkliche Messstelle. Ein gerundeter
            // Pixel kann bereits zur nächsten Station derselben Kurve gehören.
            let index = if let Some(model) = &self.gpu {
                &model.index
            } else {
                self.sichtindex
                    .get_or_init(|| treffer::Index::neu(&self.szene.bildfeld()))
            };
            let tiefe = index
                .treffer(&self.szene.bildfeld(), b, vec2(x, y), self.schnitt, false)
                .1;
            tiefe <= d + 0.00005 * self.szene.mass.max(1.) as f32 + 0.8 / b.cam.scale
        };
        let mut versuche = 0;
        for (q, text, id) in &self.szene.beschriftung {
            if schilder.len() >= 160 || versuche >= 600 {
                break;
            }
            if !r.contains(at(*q)) {
                continue;
            }
            let g = p.layout_no_wrap(text.clone(), sem(11.5), INK);
            let rect = Rect::from_center_size(at(*q), g.size());
            if !r.shrink(5.).contains_rect(rect)
                || schilder.iter().any(|s| s.intersects(rect.expand(3.)))
            {
                continue;
            }
            versuche += 1;
            if !sichtbar(*q, *id) {
                continue;
            }
            if mouse.is_some_and(|h| rect.expand(2.).contains(h)) {
                hit = *id;
            }
            schilder.push(rect.expand(4.));
            p.rect_filled(rect.expand(2.), 3, WHITE.gamma_multiply(0.9));
            p.galley(rect.min, g, INK);
        }
        if self.zahlen != werte::Umfang::Ohne && self.spitzen.pin.is_none() && !a.dragged() {
            let mut genannt = [false; 2];
            let schmal = self.zahlen == werte::Umfang::Spitzen;
            let peak = self.szene.zahlen.first().map_or(0., |q| q.1.abs());
            for &(q, v, id) in &self.szene.zahlen {
                if schilder.len() >= 130 || versuche >= 480 || schmal && genannt == [true, true] {
                    break;
                }
                let boden = self.szene.bereich.filter(|_| self.modus.bereich());
                let i = if let Some([lo, hi]) = boden {
                    usize::from(!boden::konstant([lo, hi]) && v < (lo + hi) * 0.5)
                } else {
                    usize::from(v < 0.)
                };
                if schmal && (genannt[i] || boden.is_none() && v.abs() <= peak * 1e-10) {
                    continue;
                }
                let h = at(q);
                if !r.contains(h) || schilder.iter().any(|a| a.contains(h)) {
                    continue;
                }
                let mut text = werte::kurzform(v);
                if let Some(name) = self
                    .szene
                    .objekt(id)
                    .and_then(|t| t.massgebend)
                    .and_then(|i| self.szene.fallnamen.get(i))
                {
                    text.push_str(" · ");
                    text.push_str(&kurz(name));
                }
                let g = p.layout_no_wrap(text, sem(11.5), INK);
                let d = g.size() * 0.5 + vec2(12., 11.);
                let Some(rect) = [vec2(0., -d.y), vec2(0., d.y), vec2(d.x, 0.), vec2(-d.x, 0.)]
                    .into_iter()
                    .map(|delta| Rect::from_center_size(h + delta, g.size()))
                    .find(|a| {
                        r.shrink(5.).contains_rect(*a)
                            && !schilder.iter().any(|s| s.intersects(a.expand(5.)))
                    })
                else {
                    continue;
                };
                versuche += 1;
                if !sichtbar(q, id) {
                    continue;
                }
                genannt[i] = true;
                if mouse.is_some_and(|h| rect.expand(3.).contains(h)) {
                    hit = id;
                }
                p.circle_filled(h, 2.4, INK);
                p.line_segment([h, rect.center()], Stroke::new(0.85_f32, INK));
                p.rect_filled(rect.expand(3.), 3, WHITE.gamma_multiply(0.96));
                p.galley(rect.min, g, INK);
                schilder.push(rect.expand(5.));
            }
        }
        for (i, c) in [
            Color32::from_rgb(201, 66, 61),
            Color32::from_rgb(23, 137, 104),
            Color32::from_rgb(50, 96, 189),
        ]
        .into_iter()
        .enumerate()
        {
            let mut v = V::default();
            match i {
                0 => v.0 = 1.,
                1 => v.1 = 1.,
                _ => v.2 = 1.,
            };
            let d = (b.cam.screen(v) - b.cam.screen(V::default())) * 23. / b.cam.scale;
            p.arrow(origin, d, Stroke::new(1.6_f32, c));
            p.text(
                origin + d * 1.35,
                Align2::CENTER_CENTER,
                ["X", "Y", "Z"][i],
                sem(11.),
                c,
            );
        }
        if let Some([lo, hi]) = self.szene.bereich {
            let betrag = self.modus.betragsskala();
            let peak = lo.abs().max(hi.abs());
            let titel = if self.modus == Modus::Eigen {
                "|φ| relativ"
            } else {
                self.huelle.einheit(self.modus)
            };
            let zahl = if peak >= 1e5 || (peak > 0. && peak < 0.0001) {
                format!("{peak:.3e}")
            } else {
                format!("{peak:.4}")
            };
            let skala = if self.modus.bereich() {
                if boden::konstant([lo, hi]) {
                    format!("{} · {titel}", werte::kurzform((lo + hi) * 0.5))
                } else {
                    format!(
                        "{} … {} · {titel}",
                        werte::kurzform(lo),
                        werte::kurzform(hi)
                    )
                }
            } else {
                format!("{}{zahl} · {titel}", if betrag { "0 … " } else { "±" })
            };
            let text = p.layout_no_wrap(skala, sem(11.), INK);
            let w = (text.size().x + 14.)
                .max(196.)
                .min((r.width() - 12.).max(42.));
            // Eine freie Ecke nutzen, damit Lager und Extremstellen sichtbar bleiben.
            let links = r.left() + 6.;
            let rechts = (r.right() - w - 6.).max(links);
            let oben = r.top() + 6.;
            let unten = (r.bottom() - 48.).max(oben);
            let ecken = [pos2(links, oben), pos2(rechts, oben), pos2(rechts, unten)];
            let ecken = ecken.map(|a| Rect::from_min_size(a, vec2(w, 42.)));
            let mut kosten = [0usize, 0, 0];
            for (i, e) in ecken.iter().enumerate() {
                let k = e.expand(8.);
                kosten[i] += schilder.iter().filter(|x| k.intersects(**x)).count() * 2000;
                kosten[i] += self
                    .szene
                    .marken
                    .iter()
                    .filter(|m| m.symbol != "·" && k.contains(at(m.p)))
                    .count()
                    * 1000;
            }
            for &v in self
                .szene
                .rahmen
                .iter()
                .step_by((self.szene.rahmen.len() / 1000).max(1))
            {
                let q = r.min + b.cam.screen(v).to_vec2() / ss as f32;
                for (i, e) in ecken.iter().enumerate() {
                    kosten[i] += usize::from(e.expand(6.).contains(q));
                }
            }
            let leg = ecken[(0..3).min_by_key(|&i| kosten[i]).unwrap()];
            let a = leg.min + vec2(7., 5.);
            p.rect_filled(leg, 5, WHITE.gamma_multiply(0.96));
            let dy = (w - 14.) / 90.;
            for i in 0..90 {
                p.rect_filled(
                    Rect::from_min_size(a + vec2(i as f32 * dy, 0.), vec2(dy + 0.1, 7.)),
                    0,
                    farbe(if self.modus.bereich() {
                        boden::farbe(lo + (hi - lo) * i as f64 / 89., [lo, hi])
                    } else if betrag {
                        szene::betrag(i as f64 / 89.)
                    } else {
                        szene::farbe((i as f64 / 44.5 - 1.) * peak, peak)
                    }),
                );
            }
            p.galley(a + vec2(0., 11.), text, INK);
        }
        let starten =
            erster_start && !self.entwurf.aktiv() && r.width() > 245. && r.height() >= 88.;
        if !starten
            && (self.szene.obj.is_empty()
                || self.szene.flaechen.is_empty()
                    && self.szene.linien.is_empty()
                    && self.szene.marken.is_empty()
                || self.modus == Modus::Bewehrung && self.szene.stahlzahl == 0)
            && !self.entwurf.aktiv()
        {
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                if self.modus == Modus::Bewehrung {
                    "Keine Stäbe sichtbar · Lagen und offene Punkte prüfen"
                } else {
                    "Keine sichtbare Geometrie"
                },
                sem(15.),
                SUB,
            );
        }
        if self.ausgabe.aktiv {
            self.spitzen.zeichnen(&p, r, at, &self.szene, self.modus);
            return;
        }
        if a.clicked() || a.secondary_clicked() {
            self.spitzen.pin = None;
            self.messung = Default::default();
        }
        self.spitzen.zeichnen(&p, r, at, &self.szene, self.modus);
        if self.entwurf.aktiv() && !lesen {
            self.entwurf
                .zeichnen(&p, r, b, mouse, &self.szene, a.clicked(), &mut self.hinweis);
        } else {
            if let Some(t) = self.szene.objekt(hit) {
                a.clone().on_hover_text(&t.info);
                if a.clicked() || a.secondary_clicked() {
                    self.bildwahl(hit, wahl, a.clicked());
                    ui.ctx().request_repaint();
                }
            } else if a.clicked() {
                self.auswahl = None;
                self.hinweis.clear();
            }
        }
        a.context_menu(|ui| {
            self.sicht.objekt(ui, wahl.as_deref());
            if !lesen && wahl.is_some() && ui.button("Geometrie verschieben").clicked() {
                self.entwurf.beginnen(eingabe::Art::Versetzen, "");
                ui.close_menu()
            }
            if !lesen && wahl.is_some() && ui.button("Bauteil bearbeiten").clicked() {
                self.bearbeiten = true;
                ui.close_menu();
            }
            if ui.button("KI-Agent fragen …").clicked() {
                self.agent = true;
                ui.close_menu();
            }
            if let Some(id) = wahl.as_ref() {
                if ui.button("Auf Auswahl zoomen").clicked() {
                    self.fokus = Some(id.clone());
                    ui.close_menu();
                }
            }
            if ui.button("Einpassen").clicked() {
                self.einpassen();
                ui.close_menu();
            }
        });
        if starten {
            let breite = ((r.width() - 16.) / 2.).min(136.);
            p.text(
                r.center() - vec2(0., 24.),
                Align2::CENTER_CENTER,
                "Erstes Bauteil in 3D zeichnen",
                sem(15.),
                INK,
            );
            for (i, text) in ["Stab zeichnen", "Fläche zeichnen"].into_iter().enumerate() {
                let at = r.center() + vec2((breite + 8.) * (i as f32 - 0.5), 12.);
                let rect = Rect::from_center_size(at, vec2(breite, 35.));
                if ui
                    .new_child(UiBuilder::new().id_salt(("einstieg", i)).max_rect(rect))
                    .add_sized(rect.size(), Button::new(text))
                    .clicked()
                {
                    self.gross = true;
                    self.zeichnen_starten(i == 1, "");
                    ui.ctx().request_repaint();
                }
            }
        }
    }
}
