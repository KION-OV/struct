use super::*;
use crate::{
    bauwerkslauf::{Ort, Spitze, Sprung},
    design::WARNUNG,
    raum::Modus,
};
use eframe::egui::{self, Ui};

pub(crate) fn eingabe(ui: &mut Ui, s: &mut System) {
    let mut aktiv = s.netzfolge.is_some();
    if ui
        .checkbox(&mut aktiv, "Netze automatisch weiter verfeinern")
        .changed()
    {
        s.netzfolge = aktiv.then(Auftrag::default);
    }
    let Some(a) = s.netzfolge.as_mut() else {
        return;
    };
    ui.group(|ui|{
        ui.strong("Netzfolge im Gesamtgebäude");
        ui.small("Der erste Vergleich verwendet das oben eingestellte Netzpaar. Danach werden nur die Netzparameter verändert. Die letzten zwei Vergleiche müssen das Ziel bei tatsächlich feinerer Auflösung einhalten.");
        ui.horizontal_wrapped(|ui|{
            ui.selectable_value(&mut a.anschlussraeume,false,"Gesamtes Tragwerk");
            ui.selectable_value(&mut a.anschlussraeume,true,"Alle Anschlussräume");
        });
        if a.anschlussraeume{
            ui.small("Ziel je definiertem Raum und Fall sind Bilanz, Kraft- und Momentenausgleich, Seitenwerte und mittlere Verschiebungen. Direkte Felder und die übrigen Bauteile werden zusätzlich beurteilt.");
            if !s.schubkontrolle&&!s.innenrotation&&ui.button("Schubkontrolle einschalten").clicked(){s.schubkontrolle=true;}
        }else{
            ui.small("Örtlich nach größter normierter Feldänderung je Dreieck und Fläche verfeinern. Für eine Aussage zum gesamten Gebäude muss anschließend die vollständige Abdeckung erreicht werden.");
            ui.horizontal_wrapped(|ui|{
                ui.label("Anteil am Markierungsmaß");
                ui.add(egui::DragValue::new(&mut a.anteil_prozent).range(1.0..=100.0).suffix(" %"));
                ui.label("Bereiche je Stufe");
                ui.add(egui::DragValue::new(&mut a.bereiche).range(1..=64));
            });
            ui.horizontal_wrapped(|ui|{
                let mut fest=a.radius_m.is_some();
                if ui.checkbox(&mut fest,"Fester Radius").changed(){a.radius_m=fest.then_some(s.zielweite.unwrap_or(0.5));}
                if let Some(r)=&mut a.radius_m{ui.add(egui::DragValue::new(r).speed(0.01).range(0.001..=500.).suffix(" m"));}
                else{ui.small("Automatisch mit 1,5 × längster Kante.");}
            });
        }
        ui.horizontal_wrapped(|ui|{
            ui.label("Max. Vergleiche");
            ui.add(egui::DragValue::new(&mut a.schritte).range(2..=6));
            ui.label("Max. Elemente je Netz");
            ui.add(egui::DragValue::new(&mut a.max_elemente).speed(100).range(1..=crate::system::MAX_ELEMENTE));
        });
        ui.label("Ziel der Untersuchung und Begründung");
        ui.add(egui::TextEdit::multiline(&mut a.begruendung).desired_rows(2).desired_width(f32::INFINITY));
        ui.small("Toleranzen mit Quelle bei den Kontrollschnitten eintragen. Markierungsparameter steuern nur den Rechenaufwand.");
    });
    if let Err(e) = s.netzfolge.as_ref().unwrap().pruefen(s) {
        ui.colored_label(WARNUNG, e);
    }
}
fn weg(e: &crate::arbeit::Ergebnis, id: &str, p: Punkt, k: usize) -> Option<Punkt> {
    use crate::{polygon::dot, system::kreuz};
    e.m.schalen
        .iter()
        .filter(|v| v.2 == id)
        .find_map(|(q, ..)| {
            let &[i, j, l] = q.as_slice() else {
                return None;
            };
            let [a, b, c] = [i, j, l].map(|r| e.m.punkte[r]);
            let [u, v, d] = [b, c, p].map(|x| minus(x, a));
            let n = kreuz(u, v);
            if dot(n, d).abs() > 1e-7 * norm(n) {
                return None;
            }
            let x = dot(n, kreuz(d, v)) / dot(n, n);
            let y = dot(n, kreuz(u, d)) / dot(n, n);
            let w = [1. - x - y, x, y];
            if w.iter().any(|b| !b.is_finite() || *b < -1e-5) {
                return None;
            }
            let f = &e.l.faelle[k];
            Some(std::array::from_fn(|r| {
                (0..3).map(|h| f.u[q[h]][r] * w[h]).sum()
            }))
        })
}
impl marken::Spitze {
    fn sprung(&self, e: &crate::arbeit::Ergebnis, key: &str, stufe: usize) -> Option<Sprung> {
        let k = e.m.faelle.iter().position(|c| c == &self.case)?;
        let h = feld::NAMEN.iter().position(|v| *v == self.component)?;
        let modus = match h {
            8..=10 => Modus::U(h - 7),
            11..=12 => Modus::Schale(h + 6),
            _ => Modus::Schale(h),
        };
        let p = self.point;
        let ort = Ort {
            bauteil: self.member.clone(),
            fall: k,
            name: self.case.clone(),
            art: "Kontrollnetz",
            index: p.faces[1],
            punkt_m: p.xyz_m,
            x_m: None,
            seite: "Folgestufe",
            u_mm: weg(e, &self.member, p.xyz_m, k),
            gleichzeitig: vec![],
            achsen: None,
        };
        let text = format!(
            "Vergleich {stufe} · {} · {} {:.5} → {:.5} {}",
            self.case, self.component, p.reference, p.refined, self.unit
        );
        Some(Sprung{key:key.into(),wert:Spitze{wert:p.refined,ort},modus,j:h,
            bez:format!("Folgestufe {stufe} · {}",self.component),
            info:format!("{text}\nE{} → E{} · Ziel ± {:.5} {} · Pin aus Folgestufe, Farbkarte im Ausgangsnetz",p.faces[0],p.faces[1],p.limit,self.unit),
            text})
    }
}
impl Folge {
    pub(crate) fn zeigen(
        &self,
        ui: &mut Ui,
        e: &crate::arbeit::Ergebnis,
        k: usize,
    ) -> (Option<Sprung>, Option<usize>) {
        let mut ziel = None;
        let mut anwenden = None;
        ui.group(|ui|{
            ui.strong(format!("Automatische Netzfolge · {} vollständige Gebäudeläufe",1+self.steps.len()));
            if self.target_met{ui.label(&self.termination);}else{ui.colored_label(WARNUNG,&self.termination);}
            if !self.whole_verified{ui.colored_label(WARNUNG,"Durchgehende Konvergenzkontrolle für das Gesamtmodell offen.");}
            ui.small("Alle Stufen für alle Geschosse und Kombinationen. Das Ausgangsnetz bleibt maßgebend, bis ein neuer Entwurf geprüft und gerechnet wird.");
            for (ix,x) in self.steps.iter().enumerate(){
                ui.push_id(ix,|ui|{
                    let n=x.size.bars+x.size.shells;
                    let titel=format!("Vergleich {} · {n} Elemente · {} von 2 Zielpaaren",x.number,x.consecutive);
                    ui.collapsing(titel,|ui|{
                        ui.label(&x.reason);
                        ui.small(format!("{} Knoten · {} Stäbe · {} Schalen · Teilung {} · {} lokale Bereiche",x.size.nodes,x.size.bars,x.size.shells,x.settings.subdivisions,x.settings.regions.len()));
                        ui.label(format!("{} von {} Vergleichen über dem Ziel · {} offene Zuordnungen oder Bereiche",x.exceeded,x.comparisons,x.open.len()));
                        if x.fields.comparisons>0{
                            ui.label(format!("{} Feldvergleiche · {} über Ziel · {} rechnerisch unentschieden",x.fields.comparisons,x.fields.exceeded,x.fields.uncertain));
                            ui.small("Jede Schnittzelle zählt je Komponente und Lastfall. Auch Biegemomente im Inneren und beide Spuren gemeinsamer Kanten werden geprüft.");
                        }
                        if !x.joints.rooms.is_empty(){
                            ui.label(format!("Raumresultierende · {} · {} Überschreitungen in den zusätzlichen direkten Feldvergleichen",if x.locally_consistent{"Ziele im Netzpaar eingehalten"}else{"offen"},x.joints.direct_exceeded));
                            for (name,r) in &x.joints.rooms{
                                ui.collapsing(format!("{name} · {} über Ziel",r.exceeded),|ui|{
                                    let w=&r.critical;
                                    ui.label(format!("Auf allen Schnittseiten mindestens {:.2} % feiner belegt",r.least_finer_share*100.));
                                    ui.label(format!("{} · {} · {} · {} · {:.5} → {:.5} {} · Ziel ± {:.5}",w.member,w.case,w.measure,w.component,w.a,w.b,w.unit,w.limit));
                                    for h in &r.open{ui.colored_label(WARNUNG,h);}
                                });
                            }
                            for t in &x.joints.warnings{ui.small(t);}
                        }
                        if !x.marked.peaks.is_empty(){
                            ui.collapsing("Kritische Stellen in 3D",|ui|{
                                for (i,q) in x.marked.peaks.iter().enumerate(){
                                    ui.push_id(i,|ui|{
                                        ui.strong(format!("{} · {} · {} · {:.2} × Ziel",q.member,q.case,q.component,q.point.ratio));
                                        ui.label(format!("{:.5} → {:.5} {} · XYZ {:.4?} m",q.point.reference,q.point.refined,q.unit,q.point.xyz_m));
                                        for h in &q.features{ui.small(h);}
                                        if let Some(w)=q.warning{ui.colored_label(WARNUNG,w);}
                                        if q.uncertain {ui.small("Ziel rechnerisch offen. Die dargestellte Stelle ist ein ausgewerteter Feldwert.");}
                                        if ui.button("Ort und Fall im Ausgangsnetz zeigen").clicked(){ziel=q.sprung(e,&self.run,x.number);}
                                    });
                                }
                            });
                        }
                        if let Some(case)=self.cases.get(k).filter(|_|x.fields.stored_all){
                            ui.collapsing(format!("Feldänderungen · {case}"),|ui|{
                                for d in x.fields.by_member.iter().filter(|v|v.case==*case){
                                    ui.collapsing(&d.member,|ui|{
                                        for u in &d.components{
                                            let a=u.largest_change;
                                            ui.label(format!("{} · Δ RMS {:.5} · |Δ|max {:.5} {} · {} über Ziel",u.component,u.rms[2],(a.reference-a.refined).abs(),u.unit,u.over));
                                        }
                                    });
                                }
                            });
                        }
                        ui.collapsing("Bereiche und offene Punkte",|ui|{
                            for (id,m) in &x.open{ui.label(format!("{id} · {m}"));}
                            for a in &x.marked.areas{ui.label(format!("{} · {} · {} · {:.4?} m · r {:.3} m · Stufe {}",a.member,a.case,a.component,a.centre_m,a.radius_m,a.level));}
                            for m in &x.marked.trials{ui.small(m);}
                            if !x.next.is_empty(){ui.label(&x.next);}
                            ui.small(&x.to);
                        });
                        ui.collapsing("Netzparameter als Entwurf verwenden",|ui|{
                            ui.small("Übernimmt diese Teilung und die Verdichtungsbereiche. Die Netzfolge endet und die Laufbestätigung entfällt. Aktuelle Ausgabe bei Bedarf vorher sichern.");
                            if ui.button("Netz in den Entwurf übernehmen").clicked(){anwenden=Some(ix);}
                        });
                    });
                });
            }
        });
        (ziel, anwenden)
    }
}
