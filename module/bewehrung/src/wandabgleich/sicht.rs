use super::*;
use egui::{Color32, DragValue, Pos2, Stroke, Ui};
const H: Color32 = Color32::from_rgb(0, 116, 112);
const V: Color32 = Color32::from_rgb(60, 106, 200);
const QUER: Color32 = Color32::from_rgb(206, 112, 23);
fn zahl(ui: &mut Ui, name: &str, x: &mut f64, schritt: f64) {
    ui.label(name);
    ui.add(DragValue::new(x).speed(schritt).max_decimals(8));
}
fn beleg(ui: &mut Ui, name: &str, x: &mut String) {
    ui.label(name);
    ui.add(egui::TextEdit::singleline(x).desired_width(ui.available_width()));
}
fn opt(x: Option<f64>) -> String {
    x.map(z).unwrap_or_else(|| "offen".into())
}
impl Eingabe {
    pub(crate) fn uebernehmen(
        &self,
        index: usize,
        stahl: &mut crate::flaechenstahl::Eingabe,
    ) -> R<()> {
        let p = &self.quelle.projekt;
        let w = p.waende.get(index).ok_or("Abschnitt fehlt.")?;
        pruefe(
            self.quelle
                .status
                .get(index)
                .is_some_and(|s| s.aktuell && s.gesperrt.is_none() && w.name == s.name),
            "In STRUCT zuerst die aktuellen Wandangaben bestätigen.",
        )?;
        stahl.wand_uebernehmen(
            &p.land,
            &p.region,
            [
                w.fck,
                w.fyk,
                w.ecm,
                w.fct,
                w.dg,
                w.phi.ok_or("Kriechen fehlt.")?,
                w.wk,
            ],
        );
        stahl.stab_mm = std::array::from_fn(|i| w.stahl[i / 2][i % 2].d);
        stahl.teilung_mm = std::array::from_fn(|i| w.stahl[i / 2][i % 2].s);
        stahl.aussen_y = w.vert_aussen;
        stahl.deckung_mm = w.decke;
        Ok(())
    }
}
fn bild(
    ui: &mut Ui,
    ringe: &[Vec<P>],
    achsen: &[verlegung::Achse],
    punkte: &[P],
    fenster: Option<[f64; 4]>,
) {
    let Some(a) = ringe.first() else { return };
    let [l, r, u, o] = netz::grenze(a);
    let breite = ui.available_width().max(80.);
    if !(r > l && o > u) {
        return;
    }
    let s = (((breite as f64 / 2. - 12.) / (r - l)).min(245. / (o - u))) as f32;
    let hoehe = s * (o - u) as f32;
    let (platz, antwort) =
        ui.allocate_exact_size(egui::vec2(breite, hoehe + 37.), egui::Sense::hover());
    if !ui.is_rect_visible(platz) {
        return;
    }
    let mal = ui.painter_at(platz);
    let farbe = ui.visuals().text_color();
    for seite in 0..2 {
        let x = platz.left() + breite * (0.25 + seite as f32 * 0.5);
        let y = platz.bottom() - 6.;
        let punkt = |p: P| {
            Pos2::new(
                x + (p[0] - (r + l) * 0.5) as f32 * s,
                y - (p[1] - u) as f32 * s,
            )
        };
        mal.text(
            egui::pos2(x, platz.top() + 4.),
            egui::Align2::CENTER_TOP,
            ["−n", " +n"][seite],
            egui::FontId::proportional(14.),
            farbe,
        );
        for ring in ringe {
            for (p, q) in verlegung::kanten(ring) {
                mal.line_segment([punkt(p), punkt(q)], Stroke::new(1.7_f32, farbe));
            }
        }
        for st in achsen.iter().filter(|st| st.lage / 2 == seite) {
            mal.line_segment(
                [punkt(st.a), punkt(st.b)],
                Stroke::new((st.d as f32 * s).clamp(0.9, 3.), [H, V][st.richtung()]),
            );
        }
        for &p in punkte {
            mal.circle_filled(punkt(p), 2.6, QUER);
        }
        if let Some([a, b, c, d]) = fenster {
            for (p, q) in verlegung::kanten(&[[a, c], [b, c], [b, d], [a, d]]) {
                mal.line_segment([punkt(p), punkt(q)], Stroke::new(2_f32, QUER));
            }
        }
        if let Some(p) = antwort
            .hover_pos()
            .filter(|p| (p.x - x).abs() <= s * (r - l) as f32 / 2. && p.y <= y && p.y >= y - hoehe)
        {
            let h = ((p.x - x) / s) as f64 + (l + r) * 0.5;
            let v = u + ((y - p.y) / s) as f64;
            let ids = achsen
                .iter()
                .filter(|st| {
                    st.lage / 2 == seite
                        && (st.ort() - [v, h][st.richtung()]).abs() < (4. / s) as f64
                        && st.trifft([h, v][st.richtung()])
                })
                .map(|q| q.pos.to_string())
                .collect::<Vec<_>>()
                .join(", ");
            antwort.clone().on_hover_text(format!(
                "h {} mm · v {} mm · Pos. {ids}",
                z(h.round()),
                z(v.round())
            ));
        }
    }
    ui.horizontal_wrapped(|ui| {
        ui.colored_label(H, "━ waagrecht");
        ui.colored_label(V, "━ senkrecht");
        if !punkte.is_empty() {
            ui.colored_label(QUER, "● Querabstützung");
        }
        if fenster.is_some() {
            ui.colored_label(QUER, "□ Ausschnitt");
        }
    });
    ui.small("Beide Seiten in derselben Blickrichtung. h nach rechts und v nach oben. Nullpunkt am linken unteren Rand des Umrisses.");
}
fn vorschau(
    ringe: &[Vec<P>],
    staebe: &R<Vec<Grundstab>>,
) -> R<(Vec<Vec<P>>, Vec<verlegung::Achse>)> {
    let [l, r, u, o] = netz::grenze(ringe.first().ok_or("Umriss fehlt.")?);
    pruefe(r > l && o > u, "Konturangaben prüfen.")?;
    let ort = |p: P| [p[0] - l, p[1] - u];
    let ringe = ringe
        .iter()
        .map(|r| r.iter().copied().map(ort).collect())
        .collect();
    let achsen = staebe
        .as_ref()
        .map_err(Clone::clone)?
        .iter()
        .map(|st| verlegung::Achse {
            lage: st.lage,
            pos: st.pos,
            d: st.d,
            a: ort(st.a),
            b: ort(st.b),
            rand: 0.,
        })
        .collect();
    Ok((ringe, achsen))
}
fn haken(
    ui: &mut Ui,
    d: &mut Detail,
    stahl: &crate::flaechenstahl::Eingabe,
    ringe: &[Vec<P>],
    staebe: &R<Vec<Grundstab>>,
) {
    if let Some(v) = &mut d.at {
        ui.strong("Österreichische Projektvorgaben");
        beleg(
            ui,
            "Ausgabe, Fundstelle und Geltung für Querabstützung und freie Ränder",
            &mut v.quelle,
        );
        ui.horizontal_wrapped(|ui| {
            zahl(ui, "Schenkel je m²", &mut v.querdichte, 0.1);
            zahl(
                ui,
                "ρv für geschlossene Bügel",
                &mut v.grenze_buegel,
                0.0001,
            );
            zahl(
                ui,
                "ρ je Seite für Randsicherung",
                &mut v.grenze_rand,
                0.0001,
            );
        });
        ui.small("Anteile am Betonquerschnitt als Dezimalzahlen eingeben. Die Werte benötigen einen projektspezifischen Beleg.");
        ui.checkbox(
            &mut v.entfall,
            "Entfall der Haken nach nationaler Regel für diese Verlegung belegt",
        );
    }
    ui.checkbox(
        &mut d.aussen_haupt,
        "Außenliegende Hauptbewehrung berücksichtigen",
    );
    ui.small("Außenliegende vertikale Stäbe werden immer berücksichtigt. Bei hoher vertikaler Bewehrung geschlossene Bügel gesondert nachweisen.");
    beleg(
        ui,
        "Hauptrichtung, Ausknicksicherung und konstruktive Grundlage",
        &mut d.querbeleg,
    );
    let mut aktiv = d.haken.is_some();
    if ui
        .checkbox(&mut aktiv, "Querhaken an konkreten Stabpaaren anordnen")
        .changed()
    {
        d.haken = aktiv.then(Haken::default);
    }
    let daten = vorschau(ringe, staebe);
    if let Some(v) = &mut d.haken {
        let dichte = d.at.as_ref().map_or(4., |x| x.querdichte);
        ui.horizontal_wrapped(|ui| {
            zahl(ui, "Ø Haken in mm", &mut v.d, 0.5);
            if ui
                .add_enabled(
                    zwischen(v.d, 5., 32.) && daten.is_ok() && dichte > 0.,
                    egui::Button::new("Positionen aus Achsen neu bilden"),
                )
                .clicked()
            {
                if let Ok((r, a)) = &daten {
                    match quer::anordnen(r, a, stahl.aussen_y, dichte, stahl.rand_mm + v.d / 2.) {
                        Ok(orte) => v.orte = orte,
                        Err(m) => {
                            ui.colored_label(ui.visuals().error_fg_color, m);
                        }
                    }
                }
            }
        });
        beleg(
            ui,
            "Biegeform, Hakenenden, Abstand und Montage",
            &mut v.beleg,
        );
        ui.collapsing(
            format!(
                "{} Positionen in mm · jede Position verbindet beide Seiten",
                v.orte.len()
            ),
            |ui| {
                if ui
                    .add_enabled(v.orte.len() < 5000, egui::Button::new("Position ergänzen"))
                    .clicked()
                {
                    v.orte.push([0., 0.]);
                }
                let mut weg = None;
                egui::ScrollArea::vertical()
                    .id_salt("querhaken")
                    .max_height(240.)
                    .show_rows(ui, 25., v.orte.len(), |ui, bereich| {
                        for i in bereich {
                            ui.push_id(i, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label((i + 1).to_string());
                                    zahl(ui, "h", &mut v.orte[i][0], 0.1);
                                    zahl(ui, "v", &mut v.orte[i][1], 0.1);
                                    if ui.small_button("Entfernen").clicked() {
                                        weg = Some(i);
                                    }
                                });
                            });
                        }
                    });
                if let Some(i) = weg {
                    v.orte.remove(i);
                }
            },
        );
    }
    match daten {
        Ok((r, a)) => bild(
            ui,
            &r,
            &a,
            d.haken
                .as_ref()
                .map(|v| v.orte.as_slice())
                .unwrap_or_default(),
            None,
        ),
        Err(m) => {
            ui.label(format!("Vorschau · {m}"));
        }
    }
}
pub(crate) fn zeigen(
    ui: &mut Ui,
    v: &mut Eingabe,
    stahl: &mut crate::flaechenstahl::Eingabe,
    ringe: &[Vec<P>],
    staebe: &R<Vec<Grundstab>>,
) -> bool {
    let p = &v.quelle.projekt;
    let mut neu = false;
    ui.heading("Wandabschnitte aus STRUCT");
    ui.label(format!(
        "{} · {} · {} · {} Abschnitte",
        p.land,
        p.region,
        v.quelle.kennung,
        p.waende.len()
    ));
    ui.small(&p.norm);
    ui.small(&p.quelle);
    if p.probe {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            "Synthetische Eingabe für die Softwareprüfung",
        );
    }
    ui.label("Ein Profil ersetzt Durchmesser, Teilungen, Deckung beider Wandseiten, Reihenfolge und gemeinsame Materialwerte für die ganze Wand. Stirndeckung, Randdetails und nationale Ergänzungen getrennt prüfen.");
    for (i, (w, s)) in p.waende.iter().zip(&v.quelle.status).enumerate() {
        ui.push_id(i,|ui|{
            ui.group(|ui|{
                ui.strong(&w.name);
                if let Some(m)=&s.gesperrt{ui.label(format!("Gesperrt · {m}"));return}
                ui.label(format!("{} Kombinationen · η STRUCT {} · {} offene Punkte",s.faelle.len(),z(s.max_eta),s.offen.len()));
                if let Some([l,r,u,o])=w.fenster{ui.label(format!("h {}–{} m · v {}–{} m",z(l),z(r),z(u),z(o)));}
                ui.collapsing("Profil, Lagerung und Nachweise",|ui|{
                    for j in 0..4{
                        let st=w.stahl[j/2][j%2];
                        ui.label(format!("{} · Ø {} / {} · Achse {} mm",typ(j),z(st.d),z(st.s),z(w.lage(j/2,j%2))));
                    }
                    ui.label(format!("fck {} MPa · fyk {} MPa · Ecm {} MPa · l₀ {} m · wk {} mm",z(w.fck),z(w.fyk),z(w.ecm),z(w.l0),z(w.wk)));
                    for t in [&w.material,&w.lagerung,&w.risse,&w.details,&w.d_beleg].into_iter().chain(&s.offen){
                        if !t.is_empty(){ui.label(t);}
                    }
                });
                if !s.aktuell{ui.label("Aktuelle STRUCT-Bestätigung fehlt.");}
                if ui.add_enabled(s.aktuell,egui::Button::new("Profil auf die ganze Wand übertragen")).clicked(){
                    match v.uebernehmen(i,stahl){
                        Ok(())=>{neu=true;ui.label("Wandprofil übernommen. Querschnitt und Verlegung erneut bestätigen.");}
                        Err(m)=>{ui.colored_label(ui.visuals().error_fg_color,m);}
                    }
                }
            });
        });
    }
    ui.separator();
    ui.strong("Projektbelege");
    let d = &mut v.ausbau;
    beleg(ui, "Lagerung und Aussteifung", &mut d.beleg);
    beleg(ui, "Ausführung und Montage", &mut d.ausfuehrung);
    beleg(ui, "Verankerung, Anschlüsse und Stöße", &mut d.verankerung);
    if ringe.len() > 1 {
        beleg(
            ui,
            "Sturz, Brüstung und Kraftumlenkung an Öffnungen",
            &mut d.umlenkung,
        );
    }
    ui.separator();
    ui.strong("Querabstützung");
    if neu {
        ui.label("Vorschau wird mit dem gewählten Profil aktualisiert.");
    } else {
        haken(ui, d, stahl, ringe, staebe);
    }
    neu
}
pub(crate) fn anzeigen(ui: &mut Ui, e: &Ergebnis) {
    ui.heading("Wandabgleich");
    ui.label(format!(
        "{} Abschnitte · {} m² Nettofläche · {} m² ohne Nachweis · {} Überschreitungen · {} offen",
        e.abschnitte.len(),
        z(e.quer.flaeche_m2),
        z(e.fehlende_flaeche_m2),
        e.fehler.len(),
        e.offen.len()
    ));
    let punkte = e
        .quer
        .punkte
        .iter()
        .map(|p| p.koordinaten_mm)
        .collect::<Vec<_>>();
    bild(ui, &e.ringe_mm, &e.achsen, &punkte, None);
    for a in &e.abschnitte {
        ui.collapsing(format!("{} · {} Elemente · η STRUCT {} · η mit Verlegung {}",a.name,a.elemente,z(a.eta_quelle),opt(a.faelle.iter().filter(|f|f.element.is_some()).map(|f|f.eta).reduce(f64::max))),|ui|{
            bild(ui,&e.ringe_mm,&e.achsen,&punkte,Some(a.bereich_mm));
            if let Some([y,l,r])=a.belegung.vert_stelle_mm{ui.label(format!("ρv,max mit geraden Zusatzstäben {} % bei v {} mm und h {}–{} mm",z(a.belegung.vert_beide*100.),z(y),z(l),z(r)));}
            for (j,l)in a.vergleich.iter().enumerate(){
                ui.strong(&l.lage);
                let [d,s,t]=a.geplant[j];
                ui.label(format!("STRUCT Ø {} / {} · a {} mm   |   {} Teilstücke Ø {} · s max. {} · a {} · c {} · Rand {} mm",z(d),z(s),z(t),l.anzahl_teile,z(l.d_mm),opt(l.max_luecke_mm),z(l.achse_mm),z(l.deckung_mm),z(l.stirn_mm)));
                ui.label(format!("As in mm²/m · verlegt {} · STRUCT {} · Schale {} · konstruktiv {} · Risse {} · erforderlich {}",opt(l.vorhanden_mm2_m),z(l.soll_mm2_m),opt(l.gzt_mm2_m),z(l.konstruktiv),z(l.risse),z(l.erforderlich)));
            }
            ui.collapsing("Wandschnitte und Kombinationen",|ui|{
                for q in &a.schnitte{
                    ui.label(format!("v {} mm · {} · h {}–{} mm · {} / {} vertikale Stäbe · As {} / {} mm²",z(q.hoehe_mm),if q.von_oben{"von oben"}else{"von unten"},z(q.grenzen_mm[0]),z(q.grenzen_mm[1]),q.staebe[0],q.staebe[1],z(q.as_mm2[0]),z(q.as_mm2[1])));
                }
                for f in &a.faelle{ui.label(format!("{} · {} · η {} → {} · {} offen · {} überschritten",f.name,f.art,z(f.eta_quelle),opt(f.element.map(|_|f.eta)),f.fehlend.len(),f.ueber.len()));}
            });
        });
    }
    ui.collapsing("Randdetails und Öffnungen",|ui|{
        for q in &e.raender{ui.label(format!("Ring {} · Kante {} · {} · {} Steckbügel · längs {} / {} · {} diagonal",q.ring,q.kante+1,q.art,q.steckbuegel,q.laengs[0],q.laengs[1],q.diagonalen));}
        for q in &e.unterbrechungen{ui.label(format!("Öffnung {} · {} · {} unterbrochene Achsen · je Seite {} mm² erforderlich · {} / {} mm² anrechenbar",q.ring,typ(q.lage),q.achsen_mm.len(),z(q.unterbrochen_mm2/2.),z(q.ersatz_mm2[0]),z(q.ersatz_mm2[1])));}
    });
    let q = &e.quer;
    ui.label(format!(
        "Querabstützung · ρv,max {} % · {} anrechenbare Schenkel · geschlossene Bügel {}",
        z(q.vert_max * 100.),
        q.vorhanden,
        if q.geschlossen {
            "erforderlich"
        } else if q.grenze.is_some() {
            "unter Grenzwert"
        } else {
            "offen"
        }
    ));
    for t in &e.fehler {
        ui.colored_label(ui.visuals().error_fg_color, t);
    }
    for t in &e.offen {
        ui.label(t);
    }
}
