use super::*;
use crate::{
    arbeit::punkt,
    bauwerkslauf::{Ort, Spitze, Sprung},
    bilanz::Rolle,
    design::WARNUNG,
    raum::Modus,
};
use eframe::egui::{self, Ui};

fn zahl(ui: &mut Ui, n: &str, v: &mut f64, e: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.label(n);
        ui.add(
            egui::DragValue::new(v)
                .speed(0.01)
                .max_decimals(6)
                .suffix(e),
        );
    });
}
fn name(plan: &Plan, typ: &str) -> String {
    for i in 1.. {
        let n = format!("{typ} {i}");
        if !plan.ebenen.iter().any(|e| e.name == n)
            && !plan.linien.iter().any(|e| e.name == n)
            && !plan.wege.iter().any(|e| e.name == n)
        {
            return n;
        }
    }
    unreachable!()
}
pub(crate) fn eingabe(ui: &mut Ui, s: &mut System, wahl: Option<&str>) {
    let anzahl = s
        .schnitte
        .as_ref()
        .map_or(0, |p| p.ebenen.len() + p.linien.len() + p.wege.len());
    egui::CollapsingHeader::new(format!("Gebäudeschnitte, Verformung und Rechenziele · {anzahl}")).id_salt("bauwerk_schnitte_und_wege").show(ui,|ui|{
        ui.small("Gebäudeschnitt für den Lastabtrag. Schalenlinie für eine Wand, Decke oder Bodenplatte. Änderungen am Prüfauftrag verlangen eine neue Bestätigung.");
        let teile=s.teile.iter().filter(|t|t.rolle==Rolle::Tragend && t.flaeche).collect::<Vec<_>>();
        let mut plan=s.schnitte.take().unwrap_or_default();
        let anfang=s.teile.iter().filter(|t|t.rolle==Rolle::Tragend).flat_map(|t|t.eckpunkte()).collect::<Vec<_>>();
        let mitte:Punkt=std::array::from_fn(|j|{
            if anfang.is_empty(){0.}else{
                let h=||anfang.iter().map(|p|p[j]);
                0.5*(h().fold(f64::INFINITY,f64::min)+h().fold(f64::NEG_INFINITY,f64::max))
            }
        });
        ui.horizontal_wrapped(|ui|{
            if ui.button("+ Gebäudeschnitt").clicked(){
                plan.ebenen.push(Ebene{name:name(&plan,"Ebene"),punkt:mitte,normale:[0.,0.,1.],kasten:None,einschliessen:false});
            }
            if ui.button("+ Anschlussraum").on_hover_text("Geschlossene Kontrolle aller Bauteile um einen gemeinsamen Punkt.").clicked(){
                plan.ebenen.push(raum::Kasten::vorschlag(name(&plan,"Anschlussraum"),mitte));
            }
            if ui.add_enabled(!teile.is_empty(),egui::Button::new("+ Schalenlinie")).clicked(){
                if let Some(t)=teile.iter().copied().find(|t|Some(t.id.as_str())==wahl).or_else(||teile.first().copied()){
                    let r=t.eckpunkte();
                    plan.linien.push(Linie{name:name(&plan,"Linie"),id:t.id.clone(),a:r.first().copied().unwrap_or_default(),b:r.get(1).copied().unwrap_or_default(),positive_seite:true,band:[0.;2],anschluss:false,netzkante:false,stationen_m:vec![]});
                }
            }
        });
        let mut h:Vec<_>=s.hoehen.iter().filter(|(_,z)|z.is_finite()).collect();
        h.sort_by(|a,b|a.1.total_cmp(b.1));
        if h.len()>1 && ui.button("Schnitte zwischen den Geschossen vorbereiten").on_hover_text("Je eine waagrechte Ebene in halber Höhe zwischen zwei Geschossbezügen. In 3D kontrollieren.").clicked(){
            for p in h.windows(2){
                let z=(p[0].1+p[1].1)*0.5;
                if (*p[1].1-*p[0].1).abs()<EPS ||plan.ebenen.iter().any(|v|v.normale==[0.,0.,1.]&&(v.punkt[2]-z).abs()<EPS){continue}
                plan.ebenen.push(Ebene{name:name(&plan,&format!("{} · Schnitt",p[0].0)),punkt:[mitte[0],mitte[1],z],normale:[0.,0.,1.],kasten:None,einschliessen:false});
            }
        }
        let mut weg=None;
        for (i,p) in plan.ebenen.iter_mut().enumerate(){
            ui.push_id(("ebene",i),|ui|ui.group(|ui|{
                ui.horizontal_wrapped(|ui|{
                    ui.text_edit_singleline(&mut p.name);
                    if ui.small_button("Entfernen").clicked(){weg=Some(i)}
                });
                if p.kasten.is_some(){
                    raum::raum_eingabe(ui,p,&plan.linien);
                    return;
                }
                punkt(ui,"Momentenbezug [m]",&mut p.punkt);
                punkt(ui,"Normale",&mut p.normale);
                ui.horizontal_wrapped(|ui|{
                    for j in 0..3{if ui.small_button(["+X","+Y","+Z"][j]).clicked(){p.normale=[0.;3];p.normale[j]=1.;}}
                    if ui.small_button("Umkehren").clicked(){p.normale=mal(p.normale,-1.)}
                });
                ui.checkbox(&mut p.einschliessen,"Knoten auf der Ebene zur negativen Seite zählen");
                ui.small("Wirkung auf den negativen Teil. Auflager und Punktlasten auf der Ebene folgen der Knotenauswahl.");
            }));
        }
        if let Some(i)=weg{plan.ebenen.remove(i);}
        let mut weg=None;
        for (i,p) in plan.linien.iter_mut().enumerate(){
            ui.push_id(("linie",i),|ui|ui.group(|ui|{
                ui.horizontal_wrapped(|ui|{
                    ui.text_edit_singleline(&mut p.name);
                    if ui.small_button("Entfernen").clicked(){weg=Some(i)}
                });
                egui::ComboBox::from_id_salt("teil").selected_text(&p.id).width(212.).show_ui(ui,|ui|{
                    for t in &teile{
                        if ui.selectable_value(&mut p.id,t.id.clone(),format!("{} · {}",t.geschoss,t.id)).changed(){
                            let r=t.eckpunkte();
                            p.a=r.first().copied().unwrap_or_default();
                            p.b=r.get(1).copied().unwrap_or_default();
                            p.anschluss=false;
                            p.netzkante=false;
                            p.stationen_m.clear();
                        }
                    }
                });
                if let Some(t)=teile.iter().find(|t|t.id==p.id){
                    let r=t.eckpunkte();
                    ui.horizontal_wrapped(|ui|{
                        ui.label("Außenkante");
                        for (i,&a) in r.iter().enumerate(){
                            if ui.small_button(format!("{}",i+1)).on_hover_text(format!("A {a:.4?}")).clicked(){p.a=a;p.b=r[(i+1)%r.len()];p.positive_seite=true;}
                        }
                    });
                }else{ui.colored_label(WARNUNG,"Bauteil prüfen. Keine tragende Schale mit dieser Kennung.");}
                punkt(ui,"A [m]",&mut p.a);punkt(ui,"B [m]",&mut p.b);
                ui.horizontal_wrapped(|ui|{
                    if ui.small_button("A und B tauschen").clicked(){
                        std::mem::swap(&mut p.a,&mut p.b);p.positive_seite=!p.positive_seite;p.band.swap(0,1);
                        let l=norm(minus(p.b,p.a));
                        p.stationen_m.reverse();
                        for x in &mut p.stationen_m{*x=l-*x;}
                    }
                    ui.selectable_value(&mut p.positive_seite,true,"Feldseite +");
                    ui.selectable_value(&mut p.positive_seite,false,"Feldseite −");
                });
                ui.small("Schnittnormale n = Schalennormale × A→B. Die Feldseite entscheidet auf einer Elementkante, von welcher Seite die Schnittgrößen stammen. Das positive Schnittufer bleibt gleich.");
                ui.checkbox(&mut p.anschluss,"Innere Knotenkräfte am durchgehenden Außenrand summieren");
                ui.checkbox(&mut p.netzkante,"Linie als feste Kante beider Netze anlegen")
                    .on_hover_text("Ergänzt nötige Teilungspunkte auch auf angrenzenden Bauteilen. Die Vernetzung ändert sich. Keine Zusatzsteifigkeit oder Lagerwirkung.");
                zahl(ui,"Streifen in Richtung −n",&mut p.band[0]," m");
                zahl(ui,"Streifen in Richtung +n",&mut p.band[1]," m");
                ui.small("Beide Breiten 0 schalten die zusätzliche Streifenauswertung aus. Die Öffnungen bleiben ausgespart.");
                if s.schubkontrolle || s.innenrotation || !p.stationen_m.is_empty(){p.stationen_eingabe(ui);}
            }));
        }
        if let Some(i)=weg{plan.linien.remove(i);}
        geschoss::eingabe(ui,s,wahl,&mut plan,name);
        let mut aktiv=plan.grenzen.is_some();
        if ui.checkbox(&mut aktiv,"Projektbezogene Ziele für den Netzvergleich").changed(){plan.grenzen=aktiv.then(Grenzen::default)}
        if let Some(g)=&mut plan.grenzen{
            if s.kontrollnetz.is_none(){ui.colored_label(WARNUNG,"Noch kein Kontrollnetz beauftragt. Die Zielkontrolle bleibt offen.");}
            ui.small("Zulässige Änderung je Vergleichspaar = absoluter Anteil + relativer Anteil am größeren Betrag. Fachlich festlegen, keine Normvorgabe.");
            zahl(ui,"Relativer Anteil",&mut g.relativ_prozent," %");
            zahl(ui,"Verschiebung",&mut g.weg_mm," mm");
            zahl(ui,"Kraft",&mut g.kraft_kn," kN");
            zahl(ui,"Moment",&mut g.moment_knm," kNm");
            zahl(ui,"Membran und Schub",&mut g.kraft_kn_m," kN/m");
            zahl(ui,"Schalenmoment",&mut g.moment_knm_m," kNm/m");
            ui.label("Grundlage und Geltung");
            ui.text_edit_multiline(&mut g.quelle);
            if let Err(e)=g.pruefen(){ui.colored_label(WARNUNG,e);}
        }
        if !plan.ebenen.is_empty()||!plan.linien.is_empty()||!plan.wege.is_empty()||plan.grenzen.is_some(){s.schnitte=Some(plan)}
    });
}

fn vektor(ui: &mut Ui, name: &str, v: Kraft) {
    let [a, b] = zerlege(v);
    ui.label(format!("{name} · {a:.3?} kN · {b:.3?} kNm"));
}
fn nahtbilanz(ui: &mut Ui, a: &naht::Anschluss, titel: &str) {
    let rest = |v: Kraft| v.map(|x| format!("{x:.2e}")).join(", ");
    let b = &a.geometric;
    let status = if let Some(v) = b {
        format!("Querkraftsprung {:+.3} kN", v.negative_minus_positive[2])
    } else {
        "diskrete Bilanz".into()
    };
    ui.collapsing(format!("{titel} · {status}"),|ui|{
        ui.small("Schnittachsen am Mittelpunkt. Wirkung der angeschlossenen Bauteile auf die Knotenreihe. Beide Grenzwerte haben dieselbe Schnittrichtung. Einheit kN und kNm.");
        if let Some(v)=b{
            vektor(ui,"Positive Feldseite",v.positive);
            vektor(ui,"Negative Feldseite",v.negative);
            vektor(ui,"Negativ abzüglich positiv",v.negative_minus_positive);
            vektor(ui,"An der Linie verbleibende Lasten",v.remaining_load);
        }else{
            vektor(ui,"Positive Feldseite, diskret",a.positive);
            vektor(ui,"Negative Feldseite, diskret",a.negative);
            vektor(ui,"Knotenlasten",a.external);
        }
        vektor(ui,"Lager",a.supports);
        for (id,&w) in &a.adjacent {vektor(ui,&format!("Nachbar {id}"),w)}
        for (id,&w) in &a.arms {vektor(ui,&format!("Versatzarm {id}"),w)}
        ui.small(format!("Rest [{}] · größte Reste je Knoten in XYZ [{}]",rest(a.residual),rest(a.max_node_residual)));
        ui.small("Am Einzelknoten gilt die diskrete Aufteilung der Lasten. Angezeigt sind globale Komponenten am Knoten selbst.");
        for n in &a.nodes{
            ui.collapsing(format!("x = {:.4} m · Knoten {}",n.x_m,n.index),|ui|{
                ui.small(format!("XYZ {:.4?} m",n.xyz_m));
                vektor(ui,"Positive Seite",n.positive);
                vektor(ui,"Negative Seite",n.negative);
                vektor(ui,"Knotenlasten",n.external);
                vektor(ui,"Lager",n.supports);
                for (id,&w) in &n.adjacent {vektor(ui,id,w)}
                for (id,&w) in &n.arms {vektor(ui,&format!("Arm {id}"),w)}
                ui.small(format!("Rest [{}]",rest(n.residual)));
            });
        }
    });
}
fn huelle<'a>(
    ui: &mut Ui,
    familie: &str,
    werte: impl Iterator<Item = (&'a str, &'static str, Kraft)> + Clone,
    fall: &mut usize,
) {
    ui.collapsing(
        format!("Maßgebende Fälle · {}", crate::bauwerkslauf::titel(familie)),
        |ui| {
            egui::Grid::new("huelle-schnitt")
                .striped(true)
                .show(ui, |ui| {
                    ui.label("Global");
                    ui.label("Min");
                    ui.label("Max");
                    ui.end_row();
                    for j in 0..6 {
                        ui.label(
                            [
                                "Fx [kN]", "Fy [kN]", "Fz [kN]", "Mx [kNm]", "My [kNm]", "Mz [kNm]",
                            ][j],
                        );
                        for sign in [1., -1.] {
                            if let Some((i, (name, _, v))) = werte
                                .clone()
                                .enumerate()
                                .filter(|(_, (_, f, _))| *f == familie)
                                .min_by(|(_, x), (_, y)| {
                                    (sign * x.2[j]).total_cmp(&(sign * y.2[j]))
                                })
                            {
                                if ui
                                    .link(format!("{:.3}", v[j]))
                                    .on_hover_text(format!("{name} · {v:.4?}"))
                                    .clicked()
                                {
                                    *fall = i;
                                    ui.ctx().request_repaint();
                                }
                            }
                        }
                        ui.end_row();
                    }
                });
        },
    );
}

fn diagramm(ui: &mut Ui, z: &linie::Strecke, x: &linie::Schnittfall, normal: bool) {
    let (r, p) = ui.allocate_painter(
        egui::vec2(ui.available_width().max(80.), 94.),
        egui::Sense::hover(),
    );
    let rect = r.rect.shrink(5.);
    let y = |v: &linie::Station| {
        if normal {
            dot(v.chord_mm, z.axes[2])
        } else {
            v.local_per_m[2]
        }
    };
    let grenze = x.samples.iter().map(|t| y(t).abs()).fold(1e-10, f64::max);
    let stelle = |s: f64, v: f64| {
        egui::pos2(
            rect.left() + rect.width() * (s / z.length_m) as f32,
            rect.center().y - rect.height() * 0.43 * (v / grenze) as f32,
        )
    };
    let farbe = ui.visuals().hyperlink_color;
    for &[a, b] in &z.spans_m {
        p.line_segment(
            [stelle(a, 0.), stelle(b, 0.)],
            egui::Stroke::new(1_f32, ui.visuals().weak_text_color()),
        );
    }
    for st in x.samples.chunks_exact(2) {
        let e = |j: usize| stelle(st[j].x_m, y(&st[j]));
        p.line_segment([e(0), e(1)], egui::Stroke::new(2_f32, farbe));
    }
    if let Some(q) = r.hover_pos() {
        if let Some(w) = x.samples.iter().min_by(|a, b| {
            stelle(a.x_m, y(a))
                .distance(q)
                .total_cmp(&stelle(b.x_m, y(b)).distance(q))
        }) {
            p.circle_filled(stelle(w.x_m, y(w)), 3., farbe);
            r.on_hover_text(format!(
                "E{} · {:.5} m ab A · {:+.5} {}\nF und M je m {:.4?}\nu XYZ {:.4?} mm",
                w.face,
                w.x_m,
                y(w),
                if normal { "mm" } else { "kN/m" },
                w.local_per_m,
                w.u_mm
            ));
        }
    }
}

impl Bericht {
    pub(crate) fn zeigen(
        &self,
        ui: &mut Ui,
        fall: &mut usize,
        fein: Option<&Self>,
    ) -> Option<Sprung> {
        let mut ziel = None;
        if self.cuts.is_empty()
            && self.lines.is_empty()
            && self.movement_pairs.is_empty()
            && self.pads.is_empty()
            && self.shear_recovery.is_none()
        {
            return None;
        }
        let k = *fall;
        ui.collapsing("Gebäudeschnitte und Verformungslinien",|ui|{
            geschoss::zeigen(ui,self,fein,fall,&mut ziel);
            if let Some(q)=&self.shear_recovery{
                q.zeigen(ui,k,fein.and_then(|z|z.shear_recovery.as_ref()),&mut ziel);
            }
            if let Some(z)=fein.filter(|z| !z.pads.is_empty()){
                ui.collapsing("Auflagerflächen im Kontrollnetz", |ui|crate::polster::zeigen(ui,&z.pads,k));
            }
            ui.small("Kräfte und Momente beziehen sich auf den jeweiligen Schnittpunkt bzw. die Mitte A–B. Jede Zeile stammt vollständig aus dem ausgewählten Fall.");
            for (i,p) in self.cuts.iter().enumerate(){
                let Some(x)=p.cases.get(k) else{continue};
                ui.push_id(("geb",i),|ui|ui.collapsing(&p.plane.name,|ui|{
                    ui.strong(&x.case);
                    if let Some(b)=&p.boundary{
                        let kontrollschnitt=fein.and_then(|v|v.cuts.get(i));
                        raum::fallwahl(ui,p,kontrollschnitt,fall);
                        let kontroll=kontrollschnitt.and_then(|v|v.cases.get(k)).filter(|v|v.case==x.case).and_then(|v|v.boundary_field.as_ref());
                        raum::raum_zeigen(ui,p,b,x,kontroll,kontrollschnitt.and_then(|z|z.boundary.as_ref()),None);
                    }else{
                        ui.label(format!("{} Knoten im negativen Bereich · P {:.3?} m · n {:.3?}",p.negative_nodes,p.plane.punkt,p.axes[0]));
                    }
                    vektor(ui,"Äußere Lasten",x.external);
                    vektor(ui,"Lager",x.supports);
                    vektor(ui,"Schnitt XYZ",x.internal);
                    if let Some(y)=fein.and_then(|v|v.cuts.get(i)).and_then(|v|v.cases.get(k)){vektor(ui,"Kontrolle XYZ",y.internal);}
                    if let Some(a)=&x.geometric{
                        ui.strong("Mit geometrisch geteilter Schalenlast");
                        ui.small("Verteilte Lasten und Auflagerflächen sind an der Schnittgrenze geteilt. Andere Lager, Federn und Einzelkräfte bleiben an den FE-Knoten.");
                        if let Some(v)=a.corrected_supports{vektor(ui,"Abgegrenzte Lager",v);}
                        vektor(ui,"Änderung der Lasten",a.load_correction);
                        vektor(ui,"Schnitt XYZ",a.internal);
                        if let Some(y)=fein.and_then(|v|v.cuts.get(i)).and_then(|v|v.cases.get(k)).and_then(|a|a.geometric.as_ref()){vektor(ui,"Kontrolle XYZ",y.internal);}
                        ui.collapsing("Hülle mit geometrischer Lastgrenze",|ui|huelle(ui,x.family,p.cases.iter().filter_map(|e|Some((e.case.as_str(),e.family,e.geometric.as_ref()?.internal))),fall));
                        ui.strong("Diskrete Knotenbilanz");
                    }else if let Some(h)=&p.load_boundary_open{ui.colored_label(crate::design::WARNUNG,h);}
                    vektor(ui,"Schnitt lokal",x.local);
                    ui.small(format!("Lokale Achsen {:.4?} · größter Bilanzrest {:.2e}",p.axes,x.residual.iter().map(|v|v.abs()).fold(0.,f64::max)));
                    ui.collapsing("Einzelbeiträge XYZ",|ui|{for (id,w) in &x.contributions{vektor(ui,id,*w);}});
                    huelle(ui,x.family,p.cases.iter().map(|e|(e.case.as_str(),e.family,e.internal)),fall);
                }));
            }
            for (i,z) in self.lines.iter().enumerate(){
                let Some(x)=z.cases.get(k) else{continue};
                ui.push_id(("linie",i),|ui|ui.collapsing(&z.line.name,|ui|{
                    ui.strong(format!("{} · {}",z.line.id,x.case));
                    ui.label(format!("Material {:.3} von {:.3} m · Bezug {:.3?} m",z.solid_m,z.length_m,z.origin_m));
                    ui.small(format!("Achsen n, −AB, z {:.3?}",z.axes));
                    vektor(ui,"Linienintegral lokal",x.local);
                    vektor(ui,"Linienintegral XYZ",x.global);
                    if let Some(h)=&z.section_reference.open{ui.colored_label(crate::design::WARNUNG,h);}
                    if let Some(a)=&x.section_force{
                        ui.strong("Gegenrechnung über die ganze Schale");
                        ui.small(if z.section_reference.follows_edges{"Vollständiger Kantenschnitt mit Endknoten und Anschlüssen."}else{"Die Linie quert Elemente. Anschlusskräfte bleiben diskret. Für einen festen Knotenverlauf die Linie als Netzkante anlegen."});
                        vektor(ui,"Aus Knotenkräften lokal",a.local);
                        vektor(ui,"Integral abzüglich Knotenwert lokal",a.stress_minus_local);
                        if let Some(w)=a.load_correction{vektor(ui,"Lastkorrektur XYZ",w);}
                        if let Some(q)=fein.and_then(|v|v.lines.get(i)).and_then(|v|v.cases.get(k)).and_then(|a|a.section_force.as_ref()){vektor(ui,"Kontrolle aus Knotenkräften lokal",q.local);}
                        ui.small("Die Differenz prüft die beiden Rechenwege. Eine Einzelkraft am Schnitt kann die beiden Feldseiten unterscheiden.");
                        ui.collapsing("Hülle der Knotenbilanz XYZ",|ui|huelle(ui,x.family,z.cases.iter().filter_map(|a|Some((a.case.as_str(),a.family,a.section_force.as_ref()?.global))),fall));
                    }
                    if let Some(w)=x.edge_internal{
                        vektor(ui,"Randknoten XYZ",w);
                        ui.small("Innere Elementkräfte einschließlich beider Randknoten. Lasten direkt an diesen Knoten sind enthalten. Keine isolierte Lagerreaktion.");
                    }
                    if let Some(b)=&x.joint_balance{
                        nahtbilanz(ui,b,"Knotenreihe");
                        if let Some(c)=fein.and_then(|v|v.lines.get(i)).and_then(|v|v.cases.get(k)).and_then(|q|q.joint_balance.as_ref()){
                            nahtbilanz(ui,c,"Knotenreihe im Kontrollnetz");
                        }
                    }else if z.section_reference.full_width && z.section_reference.follows_edges{
                        ui.small("Knotenreihe nicht durchgehend auswertbar. Kanten und Stäbe nach Theorie II. Ordnung prüfen.");
                    }
                    if let Some(v)=x.strips_mean{
                        ui.label(format!("Band {:.5} m² · |Q̄| {:.3} kN/m",z.strip_area_m2,v[6].hypot(v[7])));
                        ui.small(format!("Nx Ny Nxy, Mx My Mxy, Qx Qy · Schalenachsen {v:.3?}"));
                    }
                    if let Some(y)=fein.and_then(|v|v.lines.get(i)).and_then(|v|v.cases.get(k)){
                        vektor(ui,"Kontrolle integral XYZ",y.global);
                        if let Some(w)=y.edge_internal{vektor(ui,"Kontrolle Rand XYZ",w);}
                        if let Some(v)=y.strips_mean{ui.small(format!("Kontrolle Band {v:.3?}"));}
                    }
                    ui.small("Querkraft über A–B [kN/m] · Grenzwerte je Element");
                    if let Some(messung)=&x.shear_check{
                        let vergleich=fein.and_then(|v|v.lines.get(i)).and_then(|v|v.cases.get(k)).and_then(|v|v.shear_check.as_ref());
                        messung.zeigen(ui,vergleich);
                    }
                    diagramm(ui,z,x,false);
                    ui.small("Verformung normal zur Schale gegenüber der Sehne [mm]");
                    diagramm(ui,z,x,true);
                    for (n,(v,intervall)) in x.spans.iter().zip(&z.spans_m).enumerate(){
                        ui.label(format!("Abschnitt {} · {:.3} bis {:.3} m · Q-Spitze {:+.3} kN/m",n+1,intervall[0],intervall[1],v.shear_kn_m));
                        ui.small(format!("Senkrecht {:+.4} mm · relativ {:+.4} mm · relativ Z {:+.4} mm",v.normal_mm,v.chord_normal_mm,v.chord_z_mm));
                        if let Some(a)=v.balance.as_ref().filter(|a|a.load_correction.is_some()){
                            ui.small(format!("Bezug Abschnittsmitte {:.4?} m · Bilanz lokal {:+.4?} · Feld minus Bilanz {:+.4?} (kN, kNm)",v.center_m,a.local,a.stress_minus_local));
                        }
                        if let Some(t)=z.span_references.get(n).and_then(|a|a.open.as_deref()){ui.colored_label(crate::design::RED,t);}
                    }
                    if let Some(u)=x.span_residual_global{ui.small(format!("Gesamtbilanz abzüglich Abschnitte an gemeinsamer Mitte {} (kN, kNm)",u.map(|x|format!("{x:.3e}")).join(" · ")));}
                    if let Some(p)=x.samples.iter().max_by(|a,b|a.local_per_m[2].abs().total_cmp(&b.local_per_m[2].abs())){
                        if ui.link("Ort der höchsten Schnittquerkraft in 3D zeigen").clicked(){
                            let info=format!("{} · Q an der Linie {:+.4} kN/m · Farbfläche zeigt |Q| in Elementmitte",z.line.name,p.local_per_m[2]);
                            let ort=Ort{bauteil:z.line.id.clone(),fall:k,name:x.case.clone(),art:"Schalenlinie",index:p.face,punkt_m:minus(z.line.a,mal(z.axes[1],p.x_m)),x_m:None,seite:"",u_mm:Some(p.u_mm),gleichzeitig:p.surface.into(),achsen:None};
                            ziel=Some(Sprung{key:self.run.clone(),wert:Spitze{wert:p.local_per_m[2],ort},modus:Modus::Schale(9),j:9,bez:z.line.name.clone(),info,text:format!("{} · {:.3} m ab A",z.line.name,p.x_m)});
                        }
                    }
                    huelle(ui,x.family,z.cases.iter().map(|e|(e.case.as_str(),e.family,e.global)),fall);
                }));
            }
        });
        ziel
    }
}
