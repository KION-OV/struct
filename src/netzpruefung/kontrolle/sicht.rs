use super::*;
use crate::{
    bauwerkslauf::{Ort, Spitze, Sprung},
    bilanz::Rolle,
    raum::Modus,
};
use eframe::egui::{self, Ui};

pub(crate) fn eingabe(ui: &mut Ui, s: &mut System, wahl: Option<&str>) {
    let mut aktiv = s.kontrollnetz.is_some();
    let schale = s
        .teile
        .iter()
        .any(|t| t.rolle == Rolle::Tragend && t.flaeche);
    if schale || !s.verdichtung.is_empty() {
        crate::netzpruefung::lokal::eingabe(ui, s, wahl);
    }
    if s.kontrollnetz
        .as_ref()
        .is_some_and(|v| v.lagerbild.is_some())
    {
        ui.small("Die zweite Lagerannahme gehört zur Gegenrechnung. Beim Ausschalten entfällt die Eingabe B.");
    }
    if ui
        .checkbox(&mut aktiv, "Zusätzlich mit feinerem Netz gegenrechnen")
        .changed()
    {
        // Bedienvorschlag aus der bestehenden Diskretisierung, nie ein Grenzwert.
        let mut v = Vorgabe {
            lagerbild: None,
            teilung: (2 * s.teilung.min(24)).clamp(1, 24),
            zielweite: s.zielweite,
            auszug: String::new(),
        };
        if let Some(h) = s.zielweite.filter(|_| schale) {
            v.teilung = s.teilung;
            v.zielweite = Some((0.8 * h).max(0.001));
        }
        if s.verdichtung.iter().any(|b| b.zusaetzlich > 0) {
            v.teilung = s.teilung;
            v.zielweite = s.zielweite;
        }
        s.kontrollnetz = aktiv.then_some(v);
        if !aktiv {
            s.netzfolge = None;
        }
    }
    let Some(v) = s.kontrollnetz.as_mut() else {
        return;
    };
    ui.group(|ui|{
        ui.strong("Kontrollnetz · alle Lastfälle und Kombinationen");
        ui.small("Nur die Diskretisierung ändern. Beide Netze werden vor der Bestätigung aufgebaut. Vergleichswerte bleiben getrennt von den Bemessungsschnittgrößen.");
        let lokal = s.verdichtung.iter().any(|b| b.zusaetzlich > 0);
        if ui.add_enabled(!lokal && (1..=12).contains(&s.teilung),egui::Button::new("Grundraster beibehalten und alle Kanten halbieren"))
            .on_disabled_hover_text("Für eine gleichmäßige Halbierung die zusätzlichen lokalen Stufen auf null setzen und Grundteilung 1 bis 12 verwenden.")
            .clicked(){
            if let Err(e)=v.halbieren(s.teilung,s.zielweite){ui.colored_label(crate::design::WARNUNG,e);}
        }
        if !lokal && v.teilung==s.teilung.saturating_mul(2) && v.zielweite==s.zielweite{
            ui.small("Je Grunddreieck entstehen vier Dreiecke, je regulärem Stababschnitt zwei Teilstäbe. Ausfallstäbe bleiben ungeteilt. Tatsächliche Abdeckung und Lastverteilung nach der Rechnung prüfen.");
        }
        let (knoten,elemente)=if s.iteration.is_some(){(6000,12000)}else{(crate::system::MAX_KNOTEN,crate::system::MAX_ELEMENTE)};
        ui.small(format!("Pro Netz bis zu {knoten} Knoten und {elemente} Elemente. Die Speichergrenzen hängen zusätzlich von Kopplung und Zahl der Fälle ab."));
        ui.horizontal_wrapped(|ui|{
            ui.label("Zusätzlicher Lauf · Teilung");
            ui.add(egui::DragValue::new(&mut v.teilung).range(1..=24));
            if schale {
                if s.zielweite.is_none(){
                    let mut vorh=v.zielweite.is_some();
                    if ui.checkbox(&mut vorh,"Zielweite").changed(){v.zielweite=vorh.then_some(1.)}
                }else{ui.label("Zielweite");}
                if let Some(h)=&mut v.zielweite {
                    ui.add(egui::DragValue::new(h).range(0.001..=500.).speed(0.01).max_decimals(4).suffix(" m"));
                }else if let Some(h)=s.zielweite {
                    if ui.button("Zielweite übernehmen").clicked(){v.zielweite=Some(h)}
                }
            }
        });
        ui.horizontal_wrapped(|ui|{
            ui.label("Zusätzlicher Bauteilvergleich");
            egui::ComboBox::from_id_salt("vergleich-teil")
                .selected_text(if v.auszug.is_empty(){"Ohne"}else{&v.auszug})
                .width(175.).show_ui(ui,|ui|{
                    ui.selectable_value(&mut v.auszug,String::new(),"Ohne");
                    for t in s.teile.iter().filter(|t|t.rolle==Rolle::Tragend){
                        ui.selectable_value(&mut v.auszug,t.id.clone(),format!("{} · {}",t.geschoss,t.id));
                    }
                });
            if let Some(id)=wahl.filter(|id|s.teile.iter().any(|t|t.rolle==Rolle::Tragend && t.id==*id)){
                if ui.button("Auswahl verwenden").clicked(){v.auszug=id.into()}
            }
        });
        ui.small("Für die Druckausgabe kannst du ein Bauteil hervorheben. Der Löser rechnet beide Male das gesamte Tragwerk.");
    });
    if let Some(v) = &s.kontrollnetz {
        if let Err(e) = v.pruefen(s) {
            ui.colored_label(crate::design::WARNUNG, e);
        } else {
            let lokal = v.teilung == s.teilung
                && s.zielweite == v.zielweite
                && s.verdichtung.iter().any(|b| b.zusaetzlich > 0);
            let reserviert = s
                .verdichtung
                .iter()
                .any(|b| b.zusaetzlich > 0 && b.stufen as usize + b.zusaetzlich as usize >= 4);
            let aktion=ui.collapsing("Vergleich mit feinerem Grundnetz fortsetzen",|ui|{
                ui.small("Ändert die Netzeingaben des Entwurfs. Vorherigen Bericht bei Bedarf sichern. Im neuen Stand Modell und Netz prüfen und erneut bestätigen.");
                if v.lagerbild.is_some() {
                    ui.small("Bei alleiniger Übernahme des Kontrollnetzes entfällt auch die zweite Lagerannahme. Den Vergleich zuvor sichern.");
                }
                if ui.button("Kontrollnetz als Grundnetz übernehmen").clicked(){return Some(false)}
                if v.teilung==2*s.teilung && v.teilung<=12 && v.zielweite==s.zielweite && !s.verdichtung.iter().any(|b|b.zusaetzlich>0)
                    && ui.button("Übernehmen und alle Kanten nochmals halbieren").clicked(){return Some(true)}
                if lokal {
                    if reserviert{ui.small("Die nächste lokale Halbierung würde die vierte Stufe überschreiten.");}
                    else if ui.button("Übernehmen und lokal eine Stufe weiter prüfen").on_hover_text("Nur in den bisherigen Vergleichsbereichen eine weitere Halbierung der Kanten vormerken. Übrige Netzeinstellungen beibehalten.").clicked(){return Some(true)}
                }
                None
            }).body_returned.flatten();
            if let Some(weiter) = aktion {
                if let Err(e) = uebernehmen(s, weiter) {
                    ui.colored_label(crate::design::WARNUNG, e);
                }
            }
        }
    }
    lager::variante::eingabe(ui, s);
    if s.kontrollnetz.is_some() {
        folge::eingabe(ui, s);
    }
}

impl Probe {
    fn details(&self) -> String {
        let p = self.xyz_m;
        let mut t = format!(
            "{} · {} {} · XYZ ({:.4}, {:.4}, {:.4}) m",
            self.id, self.element, self.index, p[0], p[1], p[2]
        );
        if let Some(x) = self.x_m {
            t.push_str(&format!(
                " · x {x:.4} m · {}",
                match self.side {
                    "left" => "links",
                    "right" => "rechts",
                    _ => "im Feld",
                }
            ));
        }
        if !self.weights.is_empty() {
            t.push_str(&format!(" · {} Teilflächen", self.weights.len()));
        }
        t
    }
    fn sprung(
        &self,
        n: &str,
        unit: &str,
        k: usize,
        fall: &Fall,
        run: &str,
        info: String,
    ) -> Option<Sprung> {
        let modi: [(Modus, &[&str]); 3] = [
            (
                Modus::Stab(0),
                &[
                    "Stab N", "Stab Vy", "Stab Vz", "Stab Mt", "Stab My", "Stab Mz",
                ],
            ),
            (
                Modus::Schale(0),
                &[
                    "Schale Nx",
                    "Schale Ny",
                    "Schale Nxy",
                    "Schale Mx",
                    "Schale My",
                    "Schale Mxy",
                    "Schale Qx",
                    "Schale Qy",
                    "Schale |M₁,₂|max",
                    "Schale |Q|",
                ],
            ),
            (Modus::U(0), &["|u|", "ux", "uy", "uz"]),
        ];
        let (modus, j) = modi.into_iter().find_map(|(m, l)| {
            let j = l.iter().position(|&x| x == n)?;
            Some((
                match m {
                    Modus::U(_) => Modus::U(j),
                    Modus::Stab(_) => Modus::Stab(j),
                    _ => Modus::Schale(j),
                },
                j,
            ))
        })?;
        let u_mm = if matches!(modus, Modus::U(_)) {
            Some(self.vector.as_slice().try_into().ok()?)
        } else {
            None
        };
        let ort = Ort {
            bauteil: self.id.clone(),
            fall: k,
            name: fall.case.clone(),
            art: self.element,
            index: self.index,
            punkt_m: self.xyz_m,
            x_m: self.x_m,
            seite: self.side,
            u_mm,
            gleichzeitig: self.vector.clone(),
            achsen: self.axes,
        };
        Some(Sprung {
            key: run.into(),
            wert: Spitze {
                wert: self.value,
                ort,
            },
            modus,
            j,
            bez: format!("Ausgangsnetz · {n} · {unit}"),
            info,
            text: self.details(),
        })
    }
}
impl Bericht {
    pub(crate) fn zeigen(&self, ui: &mut Ui, k: usize) -> Option<Sprung> {
        let mut ziel = self.support_balance.zeigen(ui, k, &self.run);
        if let Some(v) = &self.support_sensitivity {
            if let Some(t) = v.zeigen(ui, k) {
                ziel = Some(t);
            }
        }
        if self.ziel.limits.is_none() {
            ui.small("Netzvergleich ohne projektbezogene Toleranzen. Die numerische Beurteilung bleibt offen.");
        } else if self.ziel.exceeded > 0 || !self.ziel.offen.is_empty() {
            ui.colored_label(crate::design::WARNUNG,format!("Rechenziele · {} Abweichungen außerhalb der Vorgaben · {} Bauteile oder Schnitte mit offenen Punkten",self.ziel.exceeded,self.ziel.offen.len()));
        } else {
            ui.label(format!("{} Vergleichspaare innerhalb der gewählten Toleranzen. Lokale Details gesondert beurteilen.",self.ziel.comparisons));
        }
        ui.collapsing("Wo wurde das Netz feiner?",|ui|{
            ui.small("Ein Ausgangselement zählt nur, wenn alle dort überlappenden Elemente im zweiten Netz weniger Fläche oder Länge haben. Die Teilung sagt noch nichts über die Ergebnisqualität.");
            for (id,d) in &self.ziel.coverage {
                let text=format!("{id} · {}",d.beschreibung());
                if d.voll(){ui.label(text);}else{ui.colored_label(crate::design::WARNUNG,text);}
            }
        });
        ui.collapsing("Rechenziele nach Kombinationstyp",|ui|{
            ui.small("Je Größe der größte Betrag der Abweichung abzüglich Toleranz. Jedes Wertepaar gehört zu einem einzelnen Fall.");
            for (familie,werte) in &self.ziel.families{
                ui.collapsing(bauwerkslauf::titel(familie),|ui|{
                    for (g,w) in werte {
                        let ziel=w.limit.map_or_else(||"Ziel offen".into(),|x|format!("Ziel {x:.4} · {} darüber",w.exceeded));
                        let text=format!("{g} · {:.4} {} · {ziel} · {} Paare",w.absolute_difference,w.unit,w.comparisons);
                        if w.exceeded>0{ui.colored_label(crate::design::WARNUNG,text);}else{ui.label(text);}
                        ui.small(format!("{} · {} · {}",w.case,w.subject,w.component));
                    }
                });
            }
        });
        ui.collapsing("Rechenziele je Bauteil und Schnitt",|ui|{
            ui.small("Je Größe ist das Paar mit der größten Differenz abzüglich Toleranz angegeben. Ohne Toleranz zählt die größte absolute Änderung. Jede Zeile benennt den zugehörigen Fall.");
            for (typ,werte) in [("Schnitte",&self.ziel.sections),("Bauteile",&self.ziel.members)]{
                if werte.is_empty(){continue}
                ui.strong(typ);
                let mut liste=werte.iter().collect::<Vec<_>>();
                liste.sort_by_key(|(_,m)|!m.values().any(|q|q.exceeded));
                for (id,m) in liste{
                    let name=if m.values().any(|v|v.exceeded)||self.ziel.offen.contains_key(id){format!("Prüfen · {id}")}else{id.clone()};
                    ui.push_id((typ,id),|ui|ui.collapsing(name,|ui|{
                        for (g,f) in m{
                            let text=format!("{g} · {} · {} · {:.4} → {:.4} {} · Δ {:+.4} · Ziel {}",f.case,f.component,f.reference,f.refined,f.unit,f.delta,f.limit.map_or_else(||"offen".into(),|v|format!("{v:.4}")));
                            if f.exceeded{ui.colored_label(crate::design::WARNUNG,text);}else{ui.label(text);}
                            ui.small(format!("{} · XYZ {:.4?} m",f.side,f.xyz_m));
                        }
                    }));
                }
            }
            for (id,e) in &self.ziel.offen{ui.colored_label(crate::design::WARNUNG,format!("{id} · {e}"));}
        });
        let mut gruppe = |ui: &mut Ui, x: &Fall, name: &str| {
            ui.push_id(name,|ui|{
                ui.strong(format!("{} · {} · {}",name,bauwerkslauf::titel(x.family),x.case));
                if !x.displacement_fields.is_empty(){
                    ui.collapsing("Verformung über die gesamte Fläche",|ui|{
                        ui.small("Kontrollnetz minus Grundnetz in globalem XYZ am selben Ort. Der Betrag des Differenzvektors erfasst auch Richtungswechsel. RMS ist die Wurzel des flächenbezogenen mittleren Quadrats. Numerische Ziele sind keine zulässigen Durchbiegungen.");
                        let mut felder=x.displacement_fields.iter().collect::<Vec<_>>();
                        felder.sort_by(|(_,a),(_,b)|b.max_difference_mm.total_cmp(&a.max_difference_mm));
                        for (id,h) in felder{
                            let ziel=|v:Option<f64>|v.map_or_else(||"offen".into(),|x|format!("{x:.5} mm"));
                            let text=format!("{id} · {:.3} m² · größte Vektordifferenz {:.5} mm · Ziel {}",h.area_m2,h.max_difference_mm,ziel(h.max_limit_mm));
                            if h.max_exceeded==Some(true){ui.colored_label(crate::design::WARNUNG,text);}else{ui.label(text);}
                            ui.small(format!("XYZ {:.5?} m · FE {:?}\nWeg {:.5?} → {:.5?} mm\nÄnderung {:+.5?} mm",h.at_m,h.elements,h.reference_mm,h.refined_mm,h.difference_mm));
                            let text=format!("RMS {:.5} → {:.5} mm · RMS der Differenz {:.5} mm · Ziel {}",h.reference_rms_mm,h.refined_rms_mm,h.difference_rms_mm,ziel(h.rms_limit_mm));
                            if h.rms_exceeded==Some(true){ui.colored_label(crate::design::WARNUNG,text);}else{ui.small(text);}
                            ui.separator();
                        }
                    });
                }
                if !x.shear_fields.is_empty(){
                    ui.collapsing("Querkraft über die gesamte Fläche",|ui|{
                        ui.small("Die Differenz beider Vektoren wird vor dem Quadrieren gebildet. Gegenläufige Änderungen heben sich nicht auf. RMS ist die Wurzel aus dem flächenbezogenen mittleren Quadrat.");
                        let mut felder=x.shear_fields.iter().collect::<Vec<_>>();
                        felder.sort_by(|(_,a),(_,b)|b.exceeded.cmp(&a.exceeded).then_with(||b.difference_rms.total_cmp(&a.difference_rms)));
                        for (id,h) in felder{
                            let text=format!("{id} · {:.3} m² · RMS {:.3} → {:.3} kN/m · RMS der Differenz {:.3} kN/m · Ziel {}",h.area_m2,h.reference_rms,h.refined_rms,h.difference_rms,h.limit.map_or_else(||"offen".into(),|x|format!("{x:.3} kN/m")));
                            if h.exceeded{ui.colored_label(crate::design::WARNUNG,text);}else{ui.label(text);}
                            ui.small(format!("Größter Unterschied im Feld {:.2} kN/m bei XYZ {:.4?} m · Elemente {:?} · lokal {:.2?} → {:.2?} kN/m",h.max_difference,h.xyz_m,h.elements,h.reference_q,h.refined_q));
                            if let Some(l)=h.max_limit{
                                let text=format!("Ziel für den örtlichen Unterschied {:.2} kN/m · größte Beträge je Netz {:.2} → {:.2} kN/m",l,h.reference_max,h.refined_max);
                                if h.max_exceeded{ui.colored_label(crate::design::WARNUNG,text);}else{ui.small(text);}
                            }
                        }
                    });
                }
                if let Some(q)=&x.shear_diagnosis {
                    let r=&x.rows["Schale |Q|"];
                    let (a,b,w)=(r.reference.as_ref().unwrap(),r.refined.as_ref().unwrap(),r.at_reference_peak.as_ref().unwrap());
                    ui.label(format!("Querkraft |Q| · Spitzen {:.2} → {:.2} kN/m · Kontrolle auf ursprünglicher Fläche {:.2} kN/m",a.value,b.value,w.value));
                    ui.small(q.erklaerung());
                    ui.collapsing("Querkraft und Anschluss im Detail",|ui|{
                        ui.small("Kraft des einzelnen Dreiecks am Knoten in Richtung der Schalennormalen. Doppelte Kraft geteilt durch gegenüberliegende Kantenlänge ergibt den senkrechten Anteil der mittleren Querkraft in der Schalenebene.");
                        for (label,h,z) in [("Ausgang",a,&q.reference),("Kontrolle",b,&q.refined)]{
                            ui.label(format!("{label} · {} · {:.5} m²", h.details(),z.area_m2));
                            for u in &z.nodes {
                                ui.small(format!("K{} · {:.3?} m · {} Bauteile · F {:+.3} kN · Kante {:.4} m · Q senkrecht / parallel {:+.2} / {:+.2} kN/m",u.index,u.position_m,u.connected.len(),u.element_kn,u.opposite_m,u.perpendicular_kn_m,u.parallel_kn_m)).on_hover_text(u.connected.iter().cloned().collect::<Vec<_>>().join("\n"));
                            }
                        }
                        ui.colored_label(crate::design::WARNUNG,"Wandernde Spitzen sind kein Nachweis der örtlichen Konvergenz. Anschluss, Öffnungsecken und tatsächliche Lastbreiten gesondert beurteilen.");
                    });
                }
                ui.small("Die Spitzen können an verschiedenen Stellen liegen. Die Ortsdifferenz vergleicht dieselbe Stelle oder Fläche. Bei Schalenwegen zählen auch gemeinsame Schnittpunkte der Netze.");
                egui::ScrollArea::horizontal().id_salt("gegenprobe").show(ui,|ui|{
                    egui::Grid::new("kontrollzeilen").striped(true).spacing([10.,5.]).show(ui,|ui|{
                        for h in ["Größe","Ausgang","Feiner","Alte Fläche¹","Größte Ortsdifferenz","Änderung"]{ui.small(h);}
                        ui.end_row();
                        for (&n,z) in &x.rows{
                            let (Some(a),Some(b),Some(d))=(&z.reference,&z.refined,&z.largest_change) else {continue};
                            ui.label(format!("{n} · {}",z.unit));
                            let wert=|v:f64| if v.abs()<0.000005{"0".into()}else{format!("{v:.5}")};
                            let info=format!("{}\n{}\n{} → {} {} · Δ {:+.6} {}",d.reference.details(),d.refined.details(),wert(d.reference.value),wert(d.refined.value),z.unit,d.delta,z.unit);
                            if let Some(sprung)=a.sprung(n,z.unit,k,x,&self.run,format!("Ausgangsnetz · {n} · {} {}",wert(a.value),z.unit)){
                                if ui.link(wert(a.value)).on_hover_text(format!("{}\nIn 3D öffnen",a.details())).clicked(){ziel=Some(sprung);}
                            }else{ui.label(wert(a.value)).on_hover_text(a.details());}
                            ui.label(wert(b.value)).on_hover_text(b.details());
                            if let Some(p)=&z.at_reference_peak {ui.label(wert(p.value)).on_hover_text(p.details());}else{ui.label("–");}
                            if let Some(sprung)=d.reference.sprung(n,z.unit,k,x,&self.run,info.clone()){
                                if ui.link(format!("{} → {}",wert(d.reference.value),wert(d.refined.value))).on_hover_text(format!("{info}\nStelle im Ausgangsnetz zeigen")).clicked(){ziel=Some(sprung);}
                            }else{ui.label(format!("{} → {}",wert(d.reference.value),wert(d.refined.value))).on_hover_text(&info);}
                            ui.label(wert(d.delta)).on_hover_text(info);
                            ui.end_row();
                        }
                    })
                });
                ui.small("¹ Kontrollnetz über der ursprünglichen Spitzenfläche integriert. Die größte Ortsdifferenz kann an einer anderen Stelle liegen.");
            });
        };
        ui.collapsing("Gegenrechnung · gleiches Bauwerk, feineres Netz",|ui|{
            ui.label(format!("{} → {} Knoten · {} identische Orte · {} Ausgangsdreiecke",self.reference.nodes,self.refined.nodes,self.common_nodes,self.patches));
            ui.small("Keine Freigabe durch den Netzvergleich. Bei großen Änderungen Lastflächen, Lager, Öffnungsecken und lokale Lastpfade prüfen. Link öffnet das Ausgangsnetz.");
            for (id,m) in &self.unsupported_members{ui.label(format!("{id} · {m}"));}
            if let Some(f)=self.cases.get(k){gruppe(ui,f,"Gesamtmodell");}
            if let Some(t)=&self.member{
                if let Some(f)=t.cases.get(k){gruppe(ui,f,&format!("Bauteil {}",t.id));}
            }
        });
        ziel
    }
}
