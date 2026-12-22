use super::*;
use crate::{
    bauwerkslauf::{Ort, Spitze as Fund, Sprung},
    design::WARNUNG,
    raum::Modus,
};
use eframe::egui::{self, Ui};

impl Linie {
    pub(crate) fn stationen_eingabe(&mut self, ui: &mut Ui) {
        let l = norm(minus(self.b, self.a));
        let n = self.stationen_m.len() + 1;
        egui::CollapsingHeader::new(format!("Schubkontrolle · {n} Messabschnitte"))
            .id_salt("querfenster").show(ui,|ui|{
            ui.small(format!("Länge {l:.5} m ab A. Feste Grenzen schneiden Linie und Streifen. Öffnungen bleiben ausgespart. Die Stationierung erzeugt keine Knoten."));
            ui.horizontal_wrapped(|ui|{
                ui.menu_button("Gleichmäßig aufteilen",|ui|{
                    for anzahl in [2,3,4,5,6,8,10,12,16,20,24,32,48,64]{
                        if ui.button(format!("{anzahl} × {:.4} m",l/anzahl as f64)).clicked(){
                            self.stationen_m=(1..anzahl).map(|k|l*k as f64/anzahl as f64).collect();
                            ui.close_menu();
                        }
                    }
                });
                if ui.add_enabled(n<64,egui::Button::new("Station hinzufügen")).clicked(){
                    let a=self.stationen_m.last().copied().unwrap_or_default();
                    self.stationen_m.push((l+a)/2.);
                }
                if n>1 && ui.small_button("Nur A und B").clicked(){self.stationen_m.clear();}
            });
            let mut weg=None;
            ui.label("A · 0 m");
            for (j,u) in self.stationen_m.iter_mut().enumerate(){
                ui.horizontal_wrapped(|ui|{
                    ui.label(format!("{}",j+1));
                    ui.add(egui::DragValue::new(u).speed(0.005).max_decimals(7).suffix(" m"));
                    if ui.small_button("Entfernen").clicked(){weg=Some(j);}
                });
            }
            ui.label(format!("B · {l:.5} m"));
            if let Some(i)=weg{self.stationen_m.remove(i);}
            if let Err(e)=self.stationierung(){ui.colored_label(WARNUNG,e);}
            ui.small("Zusätzlich wird bei durchgehender Knotenreihe jede Stationskraft aus einer dreieckigen Einflussfunktion bis zu den beiden Nachbarstationen gebildet. Keine Bemessungsbreite vorgegeben.");
        });
    }
}
fn opt(a: Option<f64>) -> String {
    a.map_or_else(|| "offen".into(), |x| format!("{x:+.4}"))
}
fn ziel(ui: &mut Ui, z: Option<bool>, l: Option<f64>, einheit: &str) {
    if let Some(v) = l {
        if z == Some(true) {
            ui.colored_label(WARNUNG, format!("Abweichung über Ziel {v:.4} {einheit}"));
        } else {
            ui.small(format!("Numerisches Ziel {v:.4} {einheit}"));
        }
    } else {
        ui.small("Ziel offen");
    }
}

impl Kontrolle {
    pub(crate) fn zeigen(
        &self,
        ui: &mut Ui,
        k: usize,
        fein: Option<&Self>,
        sprung: &mut Option<Sprung>,
    ) {
        let Some(f) = self.cases.get(k) else { return };
        let u = fein
            .and_then(|z| z.cases.get(k))
            .filter(|u| u.case == f.case);
        let anzahl = f
            .members
            .values()
            .filter(|w| w.rms_exceeded == Some(true) || w.peak_exceeded == Some(true))
            .count();
        egui::CollapsingHeader::new(format!("Gleichgewicht der Schalen · {} Flächen",f.members.len())).id_salt("schubkontrolle").show(ui,|ui|{
            ui.strong(format!("{} · {}",f.case,f.family));
            ui.small("Q ist die direkte FEM-Querkraft. Q* folgt aus der Knotenarbeit, den Lasten und dem Gleichgewicht je Dreieck. Der Abstand beschreibt einen Modellunterschied am selben Netz. Er ist keine obere Fehlerschranke.");
            if anzahl>0{ui.colored_label(WARNUNG,format!("{anzahl} Flächen mit Zielüberschreitung für Q* gegen Q im gewählten Fall."));}
            if u.is_none(){ui.colored_label(WARNUNG,"Es fehlt ein zweites Netz mit derselben Krafteinleitung.");}
            for (id,grund) in &self.open{ui.colored_label(WARNUNG,format!("{id} · {grund}"));}
            let mut liste=f.members.iter().collect::<Vec<_>>();
            liste.sort_by(|x,y|y.1.discrepancy_peak.value_kn_m.total_cmp(&x.1.discrepancy_peak.value_kn_m));
            for (id,b) in liste{
                egui::CollapsingHeader::new(format!("{id} · Δ {:.3} kN/m",b.discrepancy_peak.value_kn_m)).id_salt(("schub",id)).show(ui,|ui|{
                    ui.label(format!("{} Dreiecke · {:.4} m²",b.faces,b.area_m2));
                    ui.label(format!("RMS in kN/m · Q {:.4} · Q* {:.4} · Abstand {:.4}",b.raw_rms_kn_m,b.recovered_rms_kn_m,b.discrepancy_rms_kn_m));
                    ziel(ui,b.rms_exceeded,b.limit_kn_m,"kN/m");
                    for (n,j,p) in [("FEM",10,&b.raw_peak),("Gleichgewicht",13,&b.recovered_peak),("Größte Differenz",15,&b.discrepancy_peak)]{
                        let text=format!("{n} · {:.4} kN/m · E{} K{}",p.value_kn_m,p.face,p.node);
                        let info=format!("Q {:+.4?} · Q* {:+.4?} kN/m · XYZ {:.4?} m",p.raw,p.recovered,p.xyz_m);
                        if ui.link(&text).on_hover_text(&info).clicked(){
                            let ort=Ort{bauteil:id.clone(),fall:k,name:f.case.clone(),art:"Schubfeld",index:p.face,punkt_m:p.xyz_m,x_m:None,seite:"einseitig",u_mm:None,gleichzeitig:vec![],achsen:Some(b.axes)};
                            *sprung=Some(Sprung{key:self.run.clone(),wert:Fund{wert:p.value_kn_m,ort},modus:Modus::Schale(j),j,bez:id.clone(),info,text});
                        }
                        if p.affected_by_corner{ui.colored_label(WARNUNG,"Ecke oder verzweigte Anschlusslinie. Aufteilung fachlich prüfen.");}
                        if p.interior_projection{ui.colored_label(WARNUNG,"Knotenrest im Inneren projiziert. Einzelwirkung prüfen.");}
                    }
                    ziel(ui,b.peak_exceeded,b.peak_limit_kn_m,"kN/m");
                    if let Some(h)=u.and_then(|z|z.members.get(id)){
                        ui.strong("Kontrollnetz");
                        ui.label(format!("Q {:.4} · Q* {:.4} · Spitzenabstand {:.4} kN/m",h.raw_peak.value_kn_m,h.recovered_peak.value_kn_m,h.discrepancy_peak.value_kn_m));
                        if let Some(v)=&h.mesh{
                            ui.label(format!("Q* zwischen beiden Netzen · RMS {:.4} kN/m · Maximum {:.4} kN/m bei {:.4?} m",v.difference_rms_kn_m,v.max_difference_kn_m,v.at_m));
                            ziel(ui,v.rms_exceeded,v.rms_limit_kn_m,"kN/m");
                            ziel(ui,v.max_exceeded,v.max_limit_kn_m,"kN/m");
                        }
                    }
                    ui.collapsing("Lasten und Gleichgewichtsreste",|ui|{
                        ui.label(format!("Normal zur Schale in kN · Fläche {:+.5} · Bettung {:+.5} · Auflagerflächen {:+.5}",b.face_load_kn,b.bed_kn,b.pad_kn));
                        if !b.edge_load_indices.is_empty(){ui.label(format!("Streckenlasten auf Netzkanten {:?} · {:+.5} kN als Sprung der Normalspur",b.edge_load_indices,b.edge_load_kn));}
                        if !b.projected_line_indices.is_empty(){ui.label(format!("Streckenlasten {:?} laufen durch Elemente. Als Knotenlasten erfasst, kein exakter Sprung.",b.projected_line_indices));}
                        ui.label(format!("Innen {:+.5} ({} projizierte Knoten) · Ränder und Nähte {:+.5} · davon an Ecken im Betrag {:.5}",b.interior_kn,b.projected_nodes,b.trace_kn,b.corner_abs_kn));
                        ui.label(format!("Reste in kN · gesamt {:.2e} · Element {:.2e} · Kante {:.2e} · Knoten {:.2e} · FE-Arbeit {:.2e}",b.force_residual_kn,b.max_cell_residual_kn,b.max_trace_residual_kn,b.max_vertex_residual_kn,b.max_fem_residual_kn));
                        ui.small(self.method);
                    });
                });
            }
        });
    }
}

fn balken(ui: &mut Ui, a: &zonen::Auswertung, b: Option<&zonen::Auswertung>) {
    let Some(w) = a.windows.last() else { return };
    let (r, p) = ui.allocate_painter(
        egui::vec2(ui.available_width().max(48.), 108.),
        egui::Sense::hover(),
    );
    let rect = r.rect.shrink(5.);
    let skala = std::iter::once(a)
        .chain(b)
        .flat_map(|x| &x.windows)
        .map(|w| w.raw_local[2].abs().max(w.recovered_shear_kn.abs()))
        .fold(1e-10, f64::max);
    let ort = |x: f64, y: f64| {
        egui::pos2(
            rect.left() + rect.width() * (x / w.to_m) as f32,
            rect.center().y - rect.height() * 0.46 * (y / skala) as f32,
        )
    };
    let farben = [
        ui.visuals().hyperlink_color,
        egui::Color32::from_rgb(34, 159, 118),
        ui.visuals().text_color(),
    ];
    p.line_segment(
        [ort(0., 0.), ort(w.to_m, 0.)],
        egui::Stroke::new(1_f32, ui.visuals().weak_text_color()),
    );
    let mut t = None;
    for (i, u) in a.windows.iter().enumerate() {
        if u.solid_m <= 0. {
            continue;
        }
        let mut v = vec![u.raw_local[2], u.recovered_shear_kn];
        if let Some(z) = b.and_then(|s| s.windows.get(i)) {
            v.push(z.recovered_shear_kn);
        }
        let h = (u.to_m - u.from_m) / (v.len() + 1) as f64;
        for (j, &y) in v.iter().enumerate() {
            let x = u.from_m + h * (j + 1) as f64;
            let d = (ort(x + h, 0.).x - ort(x, 0.).x).clamp(1., 9.);
            p.line_segment(
                [ort(x, 0.), ort(x, y)],
                egui::Stroke::new(d * 0.8, farben[j]),
            );
        }
        if r.hover_pos()
            .is_some_and(|p| p.x >= ort(u.from_m, 0.).x && p.x <= ort(u.to_m, 0.).x)
        {
            t = Some(format!(
                "{:.3} bis {:.3} m ab A · {v:+.4?} kN",
                u.from_m, u.to_m
            ));
        }
    }
    if let Some(t) = t {
        r.on_hover_text(t);
    }
    ui.horizontal_wrapped(|ui| {
        ui.colored_label(farben[0], "FEM");
        ui.colored_label(farben[1], "Q*");
        if b.is_some() {
            ui.colored_label(farben[2], "Q* Kontrollnetz");
        }
        ui.small("je Abschnitt in kN");
    });
}

impl kanten::Station {
    fn zeigen(&self, ui: &mut Ui) {
        ui.small(format!(
            "Q* am FE-Knoten gewichtet {:+.4} kN (Anteil aus Gewichtung {:+.4}) · weitere Kanten {:+.4} · Projektion {:+.4} · Rest {:.2e} kN",
            self.nodal_trace_kn, self.interpolation_kn, self.branch_kn, self.projected_kn, self.residual_kn));
    }
}
impl kanten::Bilanz {
    fn zeigen(&self, ui: &mut Ui, netz: &str) {
        ui.strong(netz);
        ui.label(format!(
            "Q* auf der Linie {:+.4} kN · weitere Kanten {:+.4} kN · Projektion {:+.4} kN · Anschluss {:+.4} kN",
            self.trace_kn, self.branch_kn, self.projected_kn, self.side_kn));
        ui.small(format!("Summe der Beträge · weitere Kanten {:.4} · Projektion {:.4} kN · größter Bilanzrest {:.2e} kN",
            self.branch_abs_kn,self.projected_abs_kn,self.max_residual_kn));
        ui.push_id(netz, |ui| {
            ui.collapsing("Zuordnung zu einzelnen Knoten und Kanten", |ui| {
                for k in &self.nodes {
                    ui.label(format!("K{} bei {:.4} m · Spur {:+.4} · weitere Kanten {:+.4} · Projektion {:+.4} · Anschluss {:+.4} kN",
                        k.node,k.x_m,k.trace_kn,k.branch_kn,k.projected_kn,k.side_kn));
                    for a in &k.branches {
                        let art = if a.contributions == 2 {"Sprung"} else {"Rand"};
                        ui.small(format!("{art} K{} → K{} · XYZ {:.4?} m · {:+.4} kN",k.node,a.to_node,a.to_m,a.shear_kn));
                    }
                }
            });
        });
    }
}
impl zonen::Auswertung {
    pub(crate) fn zeigen(&self, ui: &mut Ui, fein: Option<&Self>) {
        ui.strong("Örtliche Schubkontrolle");
        ui.label(format!(
            "Gesamtschnitt · FEM {:+.4} · Q* {:+.4} · Anschluss {} kN",
            self.raw_shear_kn,
            self.recovered_shear_kn,
            opt(self.joint_shear_kn)
        ));
        if self.edge_criterion == Some(true) {
            ui.colored_label(
                WARNUNG,
                "Q* und Anschlusskraft weichen stärker ab als vorgegeben.",
            );
        }
        balken(ui, self, fein);
        if let Some(t) = &self.transfer {
            ui.collapsing("Wie gelangt die Querkraft zum Anschluss?", |ui| {
                ui.small("Q* auf der Linie plus Anteile der übrigen Kanten im selben Knotenstern plus örtliche Projektion ergeben die Anschlusskraft. Die Eckaufteilung folgt der Rekonstruktion und ist keine eindeutige Aufteilung der physischen Anschlusslast.");
                t.zeigen(ui, "Gewähltes Netz");
                if let Some(v) = fein.and_then(|a| a.transfer.as_ref()) {
                    v.zeigen(ui, "Kontrollnetz");
                }
            });
        }
        for w in &self.open {
            ui.colored_label(WARNUNG, w);
        }
        ui.collapsing("Abschnitte, Momente und Verformungen",|ui|{
            ui.small("Die Kräfte sind in den Achsen der Schnittlinie angegeben. Die Momente beziehen sich auf die jeweilige Abschnittsmitte.");
            for (i,w) in self.windows.iter().enumerate(){
                ui.strong(format!("{:.3} bis {:.3} m · netto {:.4} m",w.from_m,w.to_m,w.solid_m));
                if w.solid_m==0.{ui.label("Keine Materiallänge im Schnitt.");}else{
                    ui.label(format!("Q {:+.4} · Q* {:+.4} · Δ {:+.4} kN",w.raw_local[2],w.recovered_shear_kn,w.difference_kn));
                    ziel(ui,w.exceeded,w.limit_kn,"kN");
                    ui.label(format!("FEM · F {:+.4?} kN · M {:+.4?} kNm",&w.raw_local[..3],&w.raw_local[3..]));
                    ui.label(format!("Mittlerer Weg XYZ {:+.4?} mm · gegenüber Sehne {} mm",w.u_mean_mm.unwrap(),opt(w.chord_normal_mean_mm)));
                    ui.small(format!("{} Elemente · längstes Stück {:.4} m · größte Q-Werte {} und {} kN/m",w.segments,w.max_segment_m,opt(w.raw_peak_signed_kn_m),opt(w.recovered_peak_signed_kn_m)));
                }
                if let Some(b)=&w.strip{
                    ui.label(format!("Streifen {:.4} m² · Q {:+.3?} · Q* {:+.3?} kN/m · RMS Abstand {:.4} kN/m",b.area_m2,b.mean,b.recovered_mean,b.difference_rms_kn_m));
                    ui.small(format!("{} Dreiecke · größter Flächenanteil {:.1} %",b.faces,b.largest_share*100.));
                }
                if let Some(v)=fein.and_then(|f|f.windows.get(i)).filter(|f|f.solid_m>0.){
                    ui.label(format!("Kontrolle · Q {:+.4} · Q* {:+.4} kN · relativ {} mm",v.raw_local[2],v.recovered_shear_kn,opt(v.chord_normal_mean_mm)));
                    if let Some(t)=&v.mesh{ui.push_id(i,|ui|t.anzeigen(ui));}
                }
            }
        });
        if self.weighted_joint.is_empty() {
            return;
        }
        ui.collapsing("Kräfte an den Anschlussstationen",|ui|{
            ui.small("Lineare Gewichte zu den Nachbarstationen. Die Summe erhält Kräfte und Momente der Knotenreihe. Die Querkräfte der gewählten Seite enthalten die zugehörigen Flächenlasten, die übrigen Vektoren zeigen die diskrete Aufteilung.");
            for (j,z) in self.weighted_joint.iter().enumerate(){
                ui.collapsing(format!("{:.4} m ab A · Anschluss {} kN",z.x_m,opt(z.corrected_side_shear_kn)),|ui|{
                    ui.label(format!("Wirksame Länge {:.5} m · Q {:+.4} · Q* {:+.4} kN",z.weight_length_m,z.raw_weighted_kn,z.recovered_weighted_kn));
                    z.transfer.zeigen(ui);
                    if let Some(w)=fein.and_then(|f|f.weighted_joint.get(j)){
                        ui.label(format!("Kontrolle · Anschluss {} · Q {:+.4} · Q* {:+.4} kN",opt(w.corrected_side_shear_kn),w.raw_weighted_kn,w.recovered_weighted_kn));
                        w.transfer.zeigen(ui);
                    }
                    ziel(ui,z.exceeded,z.limit_kn,"kN");
                    for (titel,a) in [("Feld +",z.positive),("Feld −",z.negative),("Lasten",z.external),("Lager",z.supports)]{
                        ui.label(format!("{titel} · F {:+.4?} kN · M {:+.4?} kNm",&a[..3],&a[3..]));
                    }
                    for (id,f) in z.adjacent.iter().chain(&z.arms){ui.label(format!("{id} · F {:+.4?} kN · M {:+.4?} kNm",&f[..3],&f[3..]));}
                    ui.small(format!("Knoten und Gewichte {:.5?} · Reste {:.9?}",z.nodes,z.residual));
                });
            }
        });
    }
}

impl vergleich::Messung {
    fn anzeigen(&self, ui: &mut Ui) {
        let status = self.exceeded.map_or_else(
            || "Ziele offen".to_owned(),
            |k| format!("{k} von {} Größen über Ziel", self.measures.len()),
        );
        let mut titel = format!("Am gleichen Ort · {status}");
        if !self.open.is_empty() {
            titel.push_str(" · fachlich offen");
        }
        ui.collapsing(titel,|ui|{
            ui.small(format!("Überdeckung {:.4} m · {} Teilstücke. Bei Q / Q* stehen die beiden Ansätze eines Netzes nebeneinander, sonst Grundnetz und Kontrollnetz.",self.length_m,self.pieces));
            for h in &self.open{ui.colored_label(WARNUNG,*h);}
            for a in &self.measures{
                let p=&a.governing;
                ui.horizontal_wrapped(|ui|{
                    ui.strong(format!("{} · {}",a.component,a.unit));
                    if a.exceeded==Some(true){ui.colored_label(WARNUNG,"Über Ziel");}
                });
                ui.label(format!("RMS {:.4} / {:.4} · Δ RMS {:.4} · Ziel {}",a.reference_rms,a.control_rms,a.difference_rms,opt(a.rms_limit)));
                ui.label(format!("Größter Abstand {:.4} · maßgebender Zielvergleich bei {:.4} m ab A",a.max_absolute_difference,p.x_m));
                ui.small(format!("E{} / E{} · {:+.4} / {:+.4} · Δ {:+.4} · Ziel {}",p.faces[0],p.faces[1],p.reference,p.control,p.difference,opt(p.limit)));
            }
        });
    }
}
impl Bericht {
    pub(crate) fn abschnitt(
        &self,
        ui: &mut Ui,
        linie: usize,
        j: usize,
        k: usize,
        fein: Option<&Self>,
    ) {
        let Some(v) = self.lines.get(linie) else {
            return;
        };
        let Some(f) = v.cases.get(k) else { return };
        let Some(q) = &f.shear_check else { return };
        let Some(w) = q.windows.get(j) else { return };
        ui.strong(format!("{} · {}", v.line.name, f.case));
        ui.small(format!(
            "{} · Abschnitt {} · {:.3} bis {:.3} m ab A · netto {:.3} m",
            f.family,
            j + 1,
            w.from_m,
            w.to_m,
            w.solid_m
        ));
        let kontrolle = fein
            .and_then(|b| b.lines.get(linie))
            .filter(|u| u.line == v.line)
            .and_then(|u| u.cases.get(k))
            .filter(|c| c.case == f.case)
            .and_then(|c| c.shear_check.as_ref());
        for (titel, z) in [
            ("Grundnetz", Some(w)),
            ("Kontrollnetz", kontrolle.and_then(|c| c.windows.get(j))),
        ] {
            let Some(b) = z else { continue };
            ui.label(format!(
                "{titel} · Q {:+.3} · Q* {:+.3} kN",
                b.raw_local[2], b.recovered_shear_kn
            ));
            ui.small(format!(
                "Lokal um die Abschnittsmitte · F {:+.3?} kN · M {:+.3?} kNm",
                &b.raw_local[..3],
                &b.raw_local[3..]
            ));
            if let Some(u) = b.u_mean_mm {
                ui.small(format!(
                    "Weg XYZ {u:+.4?} mm · zur Sehne {} mm",
                    opt(b.chord_normal_mean_mm)
                ));
            }
            if b.exceeded == Some(true) {
                ui.colored_label(WARNUNG, "Abstand zwischen FEM und Q* über Ziel.");
            }
            if let Some(t) = &b.mesh {
                t.anzeigen(ui);
            }
        }
        if w.corner || w.projection {
            ui.colored_label(
                WARNUNG,
                "Lokale Einleitung, Ecke oder Verzweigung gesondert beurteilen.",
            );
        }
        if let Some([a, b]) = q.weighted_joint.get(j..j + 2) {
            ui.collapsing("Anschluss · benachbarte Stationen",|ui|{
                ui.small("Lineare Gewichte bis zur nächsten Station auf beiden Seiten. Die beiden Kräfte gehören zu überlappenden Einzugsbereichen.");
                for z in [a,b]{
                    ui.label(format!("x = {:.3} m · FEM {:+.3} · Q* {:+.3} · Anschluss {} kN",z.x_m,z.raw_weighted_kn,z.recovered_weighted_kn,opt(z.corrected_side_shear_kn)));
                    z.transfer.zeigen(ui);
                    ui.small(format!("{} Knoten · größter Rest {:.2e} kN bzw. kNm",z.nodes.len(),z.residual.iter().map(|x|x.abs()).fold(0.,f64::max)));
                }
            });
        }
    }
}
