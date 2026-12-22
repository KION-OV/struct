use super::*;
use crate::{arbeit::punkt, design::WARNUNG};
use eframe::egui::{self, Ui};

impl Kasten {
    pub(crate) fn vorschlag(name: String, mitte: Punkt) -> Ebene {
        Ebene {
            name,
            punkt: mitte,
            normale: [1., 0., 0.],
            einschliessen: false,
            kasten: Some(Self {
                halb_m: [0.; 3],
                quer: [0., 1., 0.],
                grundlage: String::new(),
            }),
        }
    }
}
pub(crate) fn raum_eingabe(ui: &mut Ui, p: &mut Ebene, linien: &[Linie]) {
    let Some(k) = &mut p.kasten else { return };
    ui.strong("Anschlussraum");
    ui.small("Alle geschnittenen Teile im gleichen Lastfall. Die Mitte ist der Momentenbezug. Die Schnitte sollen die Krafteinleitung vollständig umschließen.");
    if !linien.is_empty() {
        egui::ComboBox::from_id_salt(("Anschlussraum-Anker", &p.name))
            .width(212.)
            .selected_text("Mitte von Messlinie übernehmen")
            .show_ui(ui, |ui| {
                for l in linien {
                    for (j, a) in [l.a, l.b].into_iter().enumerate() {
                        if ui
                            .selectable_label(false, format!("{} · {}", l.name, ["A", "B"][j]))
                            .clicked()
                        {
                            p.punkt = a;
                        }
                    }
                }
            });
    }
    punkt(ui, "Mitte [m]", &mut p.punkt);
    punkt(ui, "Halbmaße XYZ [m]", &mut k.halb_m);
    ui.horizontal_wrapped(|ui| {
        if ui.small_button("Alle gleich X").clicked() {
            k.halb_m = [k.halb_m[0]; 3];
        }
        if ui.small_button("Globale Achsen").clicked() {
            p.normale = [1., 0., 0.];
            k.quer = [0., 1., 0.];
        }
    });
    punkt(ui, "Lokale X-Richtung", &mut p.normale);
    punkt(ui, "Richtung für Y", &mut k.quer);
    ui.small(
        "Y wird senkrecht zu X in Richtung des zweiten Vektors gewählt. Z folgt der rechten Hand.",
    );
    ui.checkbox(
        &mut p.einschliessen,
        "Knoten auf der Grenze zum Innenraum zählen",
    );
    ui.label("Grundlage für Lage und Größe");
    ui.add(
        egui::TextEdit::multiline(&mut k.grundlage)
            .desired_rows(2)
            .desired_width(f32::INFINITY),
    );
    match p.raum() {
        Err(e) => {
            ui.colored_label(WARNUNG, e);
        }
        Ok(r) => {
            ui.small(format!("Rechteckraum · Achsen {:.4?}", r.achsen));
        }
    }
}
fn q(v: Option<f64>) -> String {
    v.map_or_else(|| "offen".into(), |x| format!("{x:+.4}"))
}
fn kraft(ui: &mut Ui, n: &str, k: Kraft) {
    let [fx, fy, fz, mx, my, mz] = k;
    ui.label(format!(
        "{n} · [{fx:+.4}, {fy:+.4}, {fz:+.4}] kN · [{mx:+.4}, {my:+.4}, {mz:+.4}] kNm"
    ));
}
fn abstand(v: &Feldbilanz) -> String {
    let mut kennwerte = 0usize;
    let mut ueber = 0usize;
    for z in v.path_comparison.iter().chain(&v.flux_comparison) {
        if let Some(e) = &z.exceeded {
            kennwerte += 6 + usize::from(z.shear_difference_kn.is_some());
            ueber += e.len();
        }
    }
    if kennwerte == 0 {
        return "Vergleich offen".into();
    }
    let offen = if !v.open.is_empty() || v.recovered_residual.is_none() {
        " · Hinweise beachten"
    } else {
        ""
    };
    format!("{ueber} von {kennwerte} über Ziel{offen}")
}
pub(crate) fn fallwahl(
    ui: &mut Ui,
    p: &bauwerk::Schnitt,
    kontroll: Option<&bauwerk::Schnitt>,
    k: &mut usize,
) {
    ui.push_id(("Raumfälle",&p.plane.name),|ui|{
        ui.collapsing("Bilanz und Feld · alle Fälle",|ui|{
            ui.small("Zählt Abweichungen zwischen den beiden Auswertungen im selben Netz. Eine Zeile öffnet den zugehörigen vollständigen Fall.");
            for (i,c) in p.cases.iter().enumerate(){
                let Some(b)=c.boundary_field.as_ref() else {continue};
                let mut text=format!("{} · {}",c.case,abstand(b));
                if let Some(z)=kontroll.and_then(|m|m.cases.get(i)).filter(|y| y.case==c.case)
                    .and_then(|a|a.boundary_field.as_ref()){
                    text.push_str(&format!("\nKontrollnetz · {}",abstand(z)));
                }
                if ui.selectable_label(*k==i,text).clicked(){*k=i;}
            }
        });
    });
}
fn vergleich(ui: &mut Ui, netz: &str, v: &Feldbilanz) {
    if v.path_comparison.is_empty() {
        return;
    }
    let text = format!("{netz} · Bilanz und Feld · {}", abstand(v));
    if v.path_comparison
        .iter()
        .chain(&v.flux_comparison)
        .any(|q| q.exceeded.as_ref().is_none_or(|e| !e.is_empty()))
    {
        ui.colored_label(WARNUNG, text);
    } else {
        ui.label(text);
    }
    ui.collapsing(format!("Abweichungen im {netz}"),|ui|{
        ui.small("Feld minus Bilanz am selben Ort. F in kN, M in kNm. Q folgt der Schalennormalen. Die Summe vergleicht alle geschnittenen Schalen gemeinsam in XYZ. Numerische Ziele sind keine Bemessungsgrenzen.");
        for (z,voll) in v.path_comparison.iter().map(|z|(z,false)).chain(v.flux_comparison.iter().map(|z|(z,true))){
            ui.strong(format!("{} · {}",z.member.as_deref().unwrap_or("Schalensumme"),if voll{"Kraft- und Momentenausgleich"}else if z.recovered{"mit Q*"}else{"direkt"}));
            kraft(ui,"Differenz",z.difference);
            if let Some(g)=z.limits{kraft(ui,"Ziele ±",g);}
            if let Some(q)=z.shear_difference_kn{ui.label(format!("ΔQ {q:+.4} kN · Ziel ± {} kN",z.shear_limit_kn.map_or_else(||"offen".into(),|x|format!("{x:.4}"))));}
            match &z.exceeded{
                Some(e) if !e.is_empty()=>{ui.colored_label(WARNUNG,format!("Über Ziel · {}",e.join(", ")));},
                None=>{ui.colored_label(WARNUNG,"Bewertung offen");},
                _=>{}
            }
        }
    });
}
fn aufloesung_zeigen(
    ui: &mut Ui,
    name: &str,
    fall: &str,
    u: &Umfang,
    mut markierung: Option<&mut Option<Kantenblick>>,
) {
    let rows = &u.mesh_resolution;
    let teil = rows.iter().filter(|w| !w.fully_finer).count();
    let k = rows.iter().map(|w| w.finer_m).sum::<f64>();
    let l = rows.iter().map(|w| w.length_m).sum::<f64>();
    let titel = format!("Netz am Schnittrand · {k:.3} von {l:.3} m in beiden Richtungen feiner");
    if teil > 0 {
        ui.colored_label(WARNUNG,format!("{titel} · {teil} von {} Schnittseiten unvollständig. Unter Netz und Lauf den Anschlussraum verdichten.",rows.len()));
    } else {
        ui.label(titel);
    }
    ui.collapsing("Auflösung je Schale und Seite",|ui|{
        ui.small("Gemessen wird das ganze geschnittene Dreieck längs und quer zur Schnittlinie, in der Ebene der Schale. Das größte Verhältnis von neuer zu alter Abmessung zeigt die schwächste Verfeinerung. Kleine Wertänderungen auf unveränderten Abschnitten belegen keine Konvergenz.");
        for r in rows.iter().filter(|x|!x.fully_finer).chain(rows.iter().filter(|x|x.fully_finer)){
            ui.push_id((&r.member,r.side), |ui|{
                ui.separator();
                ui.strong(format!("{} · {}",r.member,r.side));
                let info=format!("Feiner {:.1} % · {:.4} von {:.4} m · Stücke {} → {}",r.finer_share*100.,r.finer_m,r.length_m,r.pieces[0],r.pieces[1]);
                if r.fully_finer {ui.label(info);}else{ui.colored_label(WARNUNG,info);
                    ui.small(format!("Gleiche Breiten {:.4} m · sonstige Teile {:.4} m",r.same_m,r.other_m));}
                if let Some(p)=&r.critical{
                    ui.label(format!("E{} → E{} · größtes Verhältnis {:.4}",p.faces[0],p.faces[1],p.largest_ratio));
                    ui.small(format!("Längs und quer {:.5?} → {:.5?} m",p.reference_m,p.refined_m));
                    ui.small(format!("Von {:.5?} bis {:.5?} m",p.from_m,p.to_m));
                    if let Some(wahl)=markierung.as_deref_mut(){
                        let art=Markierung::Teilung{seite:r.side,paar:p.clone()};
                        let aktiv=wahl.as_ref().is_some_and(|w|w.art==art&&w.id==r.member);
                        if ui.selectable_label(aktiv,if aktiv{"Markierung lösen"}else{"Schnittstück in 3D zeigen"}).clicked(){
                            *wahl=(!aktiv).then(||Kantenblick{raum:name.into(),fall:fall.into(),id:r.member.clone(),ort:[p.from_m,p.to_m],art});
                        }
                    }
                }
            });
        }
    });
}

pub(crate) fn raum_zeigen(
    ui: &mut Ui,
    p: &bauwerk::Schnitt,
    b: &Umfang,
    x: &bauwerk::Bilanz,
    kontrolle: Option<&Feldbilanz>,
    fein: Option<&Umfang>,
    mut markieren: Option<&mut Option<Kantenblick>>,
) {
    let (Some(k), Some(v)) = (&p.plane.kasten, &x.boundary_field) else {
        return;
    };
    ui.strong(format!("{} · {}", p.plane.name, x.case));
    ui.label(format!(
        "Mitte {:.4?} m · Halbmaße {:.4?} m · {} Knoten innen · {} Schnittstücke",
        p.plane.punkt,
        k.halb_m,
        p.negative_nodes,
        b.segments.len()
    ));
    ui.small(&k.grundlage);
    if let Some(wahl) = markieren.as_deref_mut() {
        if wahl
            .as_ref()
            .is_some_and(|w| w.raum != p.plane.name || w.fall != x.case)
        {
            *wahl = None;
        }
        if let Some(w) = wahl {
            ui.strong("Markierter Abschnitt in der Bezugslage");
            ui.label(w.beschreibung());
            ui.small(format!("Von {:.4?} bis {:.4?} m", w.ort[0], w.ort[1]));
            if ui.button("Markierung lösen").clicked() {
                *wahl = None
            }
        }
    }
    ui.small("Q in kN, jeweils in Richtung der positiven Schalennormalen. Vektoren in globalem XYZ. Die Momente beziehen sich auf die Mitte.");
    if let Some(u) = v.centre_u_mm {
        ui.label(format!("Weg der Mitte {u:+.5?} mm"));
    }
    vergleich(ui, "Grundnetz", v);
    if let Some(z) = kontrolle {
        vergleich(ui, "Kontrollnetz", z);
    }
    if let Some(q) = fein.filter(|q| !q.mesh_resolution.is_empty()) {
        aufloesung_zeigen(ui, &p.plane.name, &x.case, q, markieren.as_deref_mut());
    }
    for h in b.open.iter().chain(&v.open) {
        ui.colored_label(WARNUNG, h);
    }
    for (id, a) in &v.members {
        let kontroll = kontrolle.and_then(|z| z.members.get(id));
        ui.push_id((&p.plane.name, id),|ui| ui.group(|ui| {
            ui.strong(id);
            ui.label(format!(
                "Q · Bilanz {:+.3} · Feld {:+.3} · Q* {} kN",
                a.balance_shear_kn,
                a.raw_shear_kn,
                q(a.recovered_shear_kn)
            ));
            if let Some(y) = kontroll {
                ui.label(format!(
                    "Kontrollnetz {:+.3} · {:+.3} · {} kN",
                    y.balance_shear_kn,
                    y.raw_shear_kn,
                    q(y.recovered_shear_kn)
                ));
            }
            ui.collapsing("Woher kommt der Unterschied bei Q?",|ui|{
                ui.small("Feld minus Bilanz in kN. Die Kantenanteile vergleichen die Gewichtung an den Knoten mit dem tatsächlich erfassten Stück der Kante. Die Lastgrenze berücksichtigt verteilte Lasten und Lagerdrücke. Bei Q* kommen Flächenanteil und Projektion hinzu.");
                for (titel,z) in [("Grundnetz",Some(a)),("Kontrollnetz",kontroll)] {
                    let Some(t)=z.and_then(|z|z.shear_balance.as_ref()) else {continue};
                    ui.strong(titel);
                    ui.label(format!("Schale am Knoten {:+.4} · Lastgrenze {:+.4} · weitere Anteile {:+.4}", t.nodal_kn,t.load_correction_kn,t.other_kn));
                    ui.label(format!("ΔQ {:+.4} · Kanten {:+.4} · Rechenrest {:.2e}", t.raw_difference_kn,t.raw_edge_kn,t.raw_residual_kn));
                    if let (Some(d),Some(r))=(t.difference_kn,t.residual_kn) {
                        ui.label(format!("ΔQ* {d:+.4} · Kanten {} · Fläche {} · Projektion {} · Rechenrest {r:.2e}",q(t.edge_kn),q(t.distributed_kn),q(t.projected_kn)));
                    }
                    ui.small("Die Rechnung kann auch bei großer Abweichung aufgehen. Beträge mit den Projektzielen und mit dem zweiten Netz prüfen.");
                    if !t.largest_edges.is_empty(){
                        ui.push_id(titel,|ui|ui.collapsing(format!("Stärkste Beiträge aus {} Kanten",t.edge_count),|ui|{
                            for e in &t.largest_edges {
                                ui.label(format!("Knoten {}–{} · Q {:+.4} · Q* {}",e.nodes[0],e.nodes[1],e.raw_kn,q(e.recovered_kn)));
                                ui.small(format!("{:.4?} bis {:.4?} m · {} angrenzende FE",e.a_m,e.b_m,e.faces));
                                if let Some(wahl)=markieren.as_deref_mut() {
                                    let art=Markierung::Sprung{netz:titel,knoten:e.nodes,q:e.raw_kn,q_stern:e.recovered_kn};
                                    let aktiv=wahl.as_ref().is_some_and(|w|w.art==art&&w.id==*id);
                                    if ui.selectable_label(aktiv,if aktiv{"Markierung lösen"}else{"Kante in 3D zeigen"}).on_hover_text("Zeigt die unverformte Kante im Anschlussraum und hebt bestehende Sichtfilter auf. Die Rechnung bleibt unverändert.").clicked() {
                                        *wahl=(!aktiv).then(||Kantenblick{
                                            raum:p.plane.name.clone(),fall:x.case.clone(),id:id.clone(),art,
                                            ort:[e.a_m,e.b_m],
                                        });
                                    }
                                }
                            }
                            ui.label(format!("Übrige Kanten · Q {:+.4} · Q* {}",t.remaining_raw_kn,q(t.remaining_kn)));
                        }));
                    }
                }
            });
            if a.flux_balance.is_some(){
                ui.collapsing("Woher kommen die Kraft- und Momentendifferenzen?",|ui|{
                    ui.small("Alle sechs Komponenten in XYZ. Der Ausgleich kontrolliert die Übertragung über die Schnittränder. Das ursprüngliche Spannungsfeld und alle Grenzwerte bleiben bestehen.");
                    for (titel,z) in [("Grundnetz",Some(a)),("Kontrollnetz",kontroll)]{
                        let Some(t)=z.and_then(|z|z.flux_balance.as_ref()) else {continue};
                        ui.push_id(titel,|ui|{
                            ui.strong(titel);
                            kraft(ui,"Lastgrenze",t.load_boundary);
                            kraft(ui,"Weitere Beiträge",t.other);
                            for (name,k) in [("Direkt",&t.direct),("Mit Q*",&t.with_shear),("Alle Kräfte und Momente",&t.equilibrated)]{
                                kraft(ui,name,k.difference);
                                ui.collapsing(format!("Anteile · {name}"),|ui|{
                                    kraft(ui,"Knotenarbeit",k.local_work);
                                    kraft(ui,"Divergenz im Zuschnitt",k.divergence);
                                    kraft(ui,"Anteil der Kanten",k.edges);
                                    kraft(ui,"Rechenrest",k.residual);
                                });
                            }
                            ui.small("Zweite Kontrolle des Ausgleichs. Die folgenden drei Anteile ergeben gemeinsam Knotenarbeit und Divergenz.");
                            kraft(ui,"Verteilte Lasten",t.distributed);
                            kraft(ui,"Knotenprojektion",t.projected);
                            kraft(ui,"Hebelarm der Randkraft",t.transfer);
                            ui.collapsing(format!("Größte Beiträge aus {} Kanten",t.edge_count),|ui|{
                                for e in &t.dominant{
                                    ui.strong(format!("K{}–{} · {} Elemente",e.nodes[0],e.nodes[1],e.faces));
                                    kraft(ui,"Direkt",e.direct);
                                    kraft(ui,"Mit Q*",e.with_shear);
                                    kraft(ui,"Mit Ausgleich",e.equilibrated);
                                    if let Some(wahl)=markieren.as_deref_mut(){
                                        let art=Markierung::Wirkung{netz:titel,knoten:e.nodes,direkt:e.direct,ausgeglichen:e.equilibrated};
                                        let aktiv=wahl.as_ref().is_some_and(|w|w.art==art&&w.id==*id);
                                        if ui.push_id(e.nodes,|ui|ui.selectable_label(aktiv,if aktiv{"Markierung lösen"}else{"Kante in 3D zeigen"})).inner.clicked(){
                                            *wahl=(!aktiv).then(||Kantenblick{raum:p.plane.name.clone(),fall:x.case.clone(),id:id.clone(),art,ort:[e.a_m,e.b_m]});
                                        }
                                    }
                                }
                                kraft(ui,"Übrige direkt",t.direct.unlisted_edges);
                                kraft(ui,"Übrige mit Q*",t.with_shear.unlisted_edges);
                                kraft(ui,"Übrige mit Ausgleich",t.equilibrated.unlisted_edges);
                            });
                        });
                    }
                });
            }
            ui.collapsing("Kräfte, Momente und Verformung", |ui| {
                for (titel, z) in [("Grundnetz", Some(a)), ("Kontrollnetz", kontroll)] {
                    let Some(z) = z else { continue };
                    ui.strong(titel);
                    ui.label(format!(
                        "{:.5} m Material · Normale {:.4?}",
                        z.length_m, z.normal
                    ));
                    kraft(ui, "Bilanz", z.balance);
                    kraft(ui, "Feld", z.raw);
                    if let Some(g) = z.recovered {
                        kraft(ui, "Feld mit Q*", g);
                    }
                    if let Some(g)=z.equilibrated {kraft(ui,"Mit Kraft- und Momentenausgleich",g);}
                    ui.label(format!(
                        "Wegmittel {:+.5?} mm · am größten Betrag {:+.5?} mm bei {:.5?} m",
                        z.mean_u_mm, z.peak_u_mm, z.at_m
                    ));
                    for (n, r) in &z.sides {
                        ui.label(format!(
                            "Seite {n} · {:.5} m · {} Teile · Q {:+.4} · Q* {} kN",
                            r.length_m,
                            r.pieces,
                            r.raw_shear_kn,
                            q(r.recovered_shear_kn)
                        ));
                        kraft(ui, "Feld", r.raw);
                        if let Some(g)=r.equilibrated {kraft(ui,"Ausgleich",g);}
                    }
                }
            });
        }));
    }
    ui.collapsing("Gleichgewicht um die Mitte", |ui| {
        ui.small(b.method);
        kraft(ui, "Knotenrest", x.residual);
        kraft(ui, "Rest bei direkter Feldintegration", v.raw_residual);
        if let Some(r) = v.recovered_residual {
            kraft(ui, "Rest mit Q*", r);
        }
        if let Some(z) = kontrolle {
            for h in &z.open {
                ui.colored_label(WARNUNG, format!("Kontrollnetz · {h}"));
            }
            kraft(ui, "Kontrollnetz · Feldrest", z.raw_residual);
            if let Some(r) = z.recovered_residual {
                kraft(ui, "Kontrollnetz · mit Q*", r);
            }
        }
    });
}
