use super::*;
use crate::{
    arbeit::punkt,
    bauwerkslauf::{Spitze, Sprung},
    bilanz::Rolle,
    design::WARNUNG,
    raum::Modus,
    system::Körper,
};
use eframe::egui::{self, Ui};

fn zuordnung(ui: &mut Ui, a: &mut Messort, n: &str, teile: &[&Körper], wahl: Option<&str>) {
    ui.push_id(n, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.strong(n);
            egui::ComboBox::from_id_salt("zuordnung")
                .selected_text(&a.id)
                .width((ui.available_width() - 5.).clamp(64., 340.))
                .show_ui(ui, |ui| {
                    for t in teile {
                        ui.selectable_value(
                            &mut a.id,
                            t.id.clone(),
                            format!("{} · {}", t.geschoss, t.id),
                        );
                    }
                });
            if let Some(t) = teile.iter().find(|t| Some(t.id.as_str()) == wahl) {
                if ui
                    .small_button("Auswahl zuordnen")
                    .on_hover_text(&t.id)
                    .clicked()
                {
                    a.id = t.id.clone();
                }
            }
        });
        if let Some(t) = teile.iter().find(|t| t.id == a.id) {
            let v = t.eckpunkte();
            ui.horizontal_wrapped(|ui| {
                ui.small(if t.flaeche {
                    "Konturpunkt"
                } else {
                    "Achspunkt"
                });
                for (i, p) in v.iter().enumerate() {
                    if ui
                        .small_button(format!("{}", i + 1))
                        .on_hover_text(format!("{p:.6?} m"))
                        .clicked()
                    {
                        a.punkt = *p;
                    }
                }
                if !t.flaeche
                    && t.bogen.is_none()
                    && v.len() == 2
                    && ui.small_button("Mitte").clicked()
                {
                    a.punkt = mitte(v[0], v[1]);
                }
            });
        } else {
            ui.colored_label(WARNUNG, "Tragendes Bauteil neu zuordnen.");
        }
        punkt(ui, "XYZ · m", &mut a.punkt);
    });
}

fn platte(t: &Körper) -> bool {
    t.flaeche && {
        let v = t.eckpunkte();
        v.len() >= 3 && v.iter().all(|p| (p[2] - v[0][2]).abs() <= EPS)
    }
}
/// Nur tatsächlich vorhandene Kontur- und Achspunkte werden vorgeschlagen.
/// Gleiche Höhen einmal ausweisen. Die Identität bleibt in der Vorschau sichtbar.
fn lot(teile: &[&Körper], start: &Messort) -> Vec<Messort> {
    let mut m = Vec::new();
    for &t in teile {
        let ist_platte = platte(t);
        for p in t.eckpunkte() {
            if (start.punkt[0] - p[0]).hypot(start.punkt[1] - p[1]) <= EPS {
                m.push((p, t, ist_platte));
            }
        }
    }
    m.sort_by(|(a, t, p), (b, u, q)| {
        a[2].total_cmp(&b[2])
            .then_with(|| q.cmp(p))
            .then_with(|| t.id.cmp(&u.id))
    });
    let mut orte = Vec::new();
    for (p, t, _) in m {
        if orte
            .last()
            .is_some_and(|x: &Messort| (x.punkt[2] - p[2]).abs() <= EPS)
        {
            continue;
        }
        orte.push(Messort {
            punkt: p,
            id: t.id.clone(),
        })
    }
    orte
}

pub(in crate::bauwerkslauf::schnitte) fn eingabe(
    ui: &mut Ui,
    s: &System,
    wahl: Option<&str>,
    plan: &mut Plan,
    name: fn(&Plan, &str) -> String,
) {
    let teile = s
        .teile
        .iter()
        .filter(|t| t.rolle == Rolle::Tragend)
        .collect::<Vec<_>>();
    ui.separator();
    ui.strong("Messpunktpaare · Geschosswege und Setzungen");
    ui.small("A und B im selben Fall. Die gestrichelte Linie verbindet Messorte und trägt keine Last. Eingaben an den tatsächlichen FE-Achsen und Mittelflächen in m.");
    if ui
        .add_enabled(!teile.is_empty(), egui::Button::new("+ Messpaar"))
        .clicked()
    {
        let t = teile
            .iter()
            .copied()
            .find(|t| Some(t.id.as_str()) == wahl)
            .unwrap_or(teile[0]);
        let v = t.eckpunkte();
        let a = v.first().copied().unwrap_or_default();
        let b = v
            .iter()
            .find(|p| (p[0] - a[0]).hypot(p[1] - a[1]) <= EPS && (p[2] - a[2]).abs() > EPS)
            .or_else(|| v.get(1))
            .copied()
            .unwrap_or_default();
        plan.wege.push(Messung {
            name: name(plan, "Messpaar"),
            a: Messort {
                id: t.id.clone(),
                punkt: a,
            },
            b: Messort {
                id: t.id.clone(),
                punkt: b,
            },
            ..Default::default()
        });
    }
    let mut entfernen = None;
    let mut kopie = None;
    let mut vorschlag = None;
    let platten = teile
        .iter()
        .copied()
        .filter(|t| platte(t))
        .collect::<Vec<_>>();
    for (i, p) in plan.wege.iter_mut().enumerate() {
        egui::CollapsingHeader::new(format!("{} · {}",p.name,p.richtung.text()))
            .id_salt(("weg-auftrag",i)).default_open(p.grundlage.is_empty()).show(ui,|ui|{
            ui.horizontal_wrapped(|ui|{
                ui.text_edit_singleline(&mut p.name);
                if ui.small_button("Entfernen").clicked(){entfernen=Some(i)}
                if ui.small_button("Duplizieren").clicked(){kopie=Some(i)}
            });
            zuordnung(ui,&mut p.a,"A",&teile,wahl);
            zuordnung(ui,&mut p.b,"B",&teile,wahl);
            ui.horizontal_wrapped(|ui|{
                if ui.small_button("XY von A nach B").clicked(){p.b.punkt[..2].copy_from_slice(&p.a.punkt[..2]);}
                if ui.small_button("A und B tauschen").clicked(){std::mem::swap(&mut p.a,&mut p.b);}
                ui.label(format!("L {:.4} m · ΔZ {:+.4} m",norm(p.achse()),p.achse()[2]));
            });
            ui.collapsing("Geschossweise Messpaare aus den Eckpunkten über und unter A",|ui|{
                let kette=lot(&teile,&p.a);
                ui.small("Nur vorhandene Eckpunkte mit gleichem XY. Je Höhe wird die erste waagrechte Platte, sonst das erste Teil nach ID vorgeschlagen. Zuordnung, Öffnungen und fachliche Grundlage je Paar prüfen. Keine Wirkung als Verbindung.");
                for o in &kette{ui.label(format!("{:.4} m · {}",o.punkt[2],o.id));}
                if kette.len()<2{ui.colored_label(WARNUNG,"Mindestens zwei Höhen mit gleichem XY erforderlich.");}
                else if ui.button("Fehlende Paare zur Prüfung hinzufügen").clicked(){vorschlag=Some(kette);}
            });
            egui::ComboBox::from_id_salt("richtung").selected_text(p.richtung.text()).show_ui(ui,|ui|{
                for t in [Richtung::X,Richtung::Y,Richtung::Z,Richtung::Horizontal,Richtung::Raum,Richtung::Laengs]{
                    ui.selectable_value(&mut p.richtung,t,t.text());
                }
            });
            ui.label("Optionale Bezugsplatte für die Drehung");
            egui::ComboBox::from_id_salt("bezug").selected_text(if p.bezugsplatte.is_empty(){"Ohne Bezugsplatte"}else{p.bezugsplatte.as_str()})
                .width((ui.available_width()-8.).max(40.)).show_ui(ui,|ui|{
                ui.selectable_value(&mut p.bezugsplatte,String::new(),"Ohne Bezugsplatte");
                for t in &platten{ui.selectable_value(&mut p.bezugsplatte,t.id.clone(),format!("{} · {}",t.geschoss,t.id));}
            });
            if !p.bezugsplatte.is_empty(){
                ui.small("Kleine Drehung aus allen Verschiebungen der Platte. Der Restweg dient nur zur Diagnose. Für Grenzen zählt die gesamte Bewegung B minus A.");
                if !platten.iter().any(|t|t.id==p.bezugsplatte){ui.colored_label(WARNUNG,"Waagrechte Bezugsplatte neu wählen.");}
            }
            ui.strong("Projektgrenzen im Gebrauchszustand");
            ui.small("0 lässt die jeweilige Grenze offen. Wenn beide gesetzt sind, zählt der kleinere Betrag. L ist die räumliche Strecke zwischen A und B. L ist nur bei lotrechter Linie die Höhe.");
            for (j,art) in GZG.iter().enumerate(){
                ui.horizontal_wrapped(|ui|{
                    ui.small(*art);
                    ui.add(egui::DragValue::new(&mut p.grenze_mm[j]).speed(0.01).suffix(" mm"));
                    ui.add(egui::DragValue::new(&mut p.laenge_durch[j]).speed(1.).prefix("L / "));
                    if let Some(x)=p.grenze(art){ui.label(format!("→ {x:.3} mm"));}
                });
            }
            ui.label("Zweck, Richtung und Quelle der Grenzen");
            ui.text_edit_multiline(&mut p.grundlage);
            if p.grundlage.trim().is_empty(){ui.colored_label(WARNUNG,"Messauftrag begründen. Ohne Grenzwert die Beobachtung beschreiben.");}
        });
    }
    if let Some(i) = kopie {
        let mut p = plan.wege[i].clone();
        p.name = name(plan, "Messpaar");
        p.grundlage.clear();
        plan.wege.push(p);
    }
    if let Some(i) = entfernen {
        plan.wege.remove(i);
    }
    if let Some(z) = vorschlag {
        for v in z.windows(2) {
            if plan
                .wege
                .iter()
                .any(|q| q.a.punkt == v[0].punkt && q.b.punkt == v[1].punkt)
            {
                continue;
            }
            plan.wege.push(Messung {
                name: name(plan, "Geschossweg"),
                a: v[0].clone(),
                b: v[1].clone(),
                ..Default::default()
            });
        }
    }
}

fn anzeige(ui: &mut Ui, r: &Zeile, titel: &str) {
    ui.strong(titel);
    ui.label(format!("A {:.4?} mm · B {:.4?} mm", r.a_mm, r.b_mm));
    ui.label(format!(
        "B − A {:+.4?} mm · horizontal {:.4} mm · längs {:+.4} mm",
        r.relative_mm, r.horizontal_mm, r.length_change_mm
    ));
    if let Some(q) = r.relative_horizontal_mrad {
        ui.small(format!("Horizontalweg geteilt durch Höhe · {q:.5} ‰"));
    }
    if let (Some(grenze), Some(eta)) = (r.limit_mm, r.utilization) {
        let t = format!(
            "Betrag {:.4} mm / Projektgrenze {grenze:.4} mm = {eta:.4}",
            r.selected_mm.abs()
        );
        if eta > 1. {
            ui.colored_label(WARNUNG, format!("{t} · überschritten"));
        } else {
            ui.label(t);
        }
    } else if GZG.contains(&r.family) {
        ui.colored_label(
            WARNUNG,
            "Für diese GZG-Gruppe ist kein Grenzwert hinterlegt.",
        );
    } else {
        ui.small("Außerhalb der drei GZG-Gruppen erfolgt nur die Messung.");
    }
    if let Some(t) = &r.rotation {
        let f = &t.fit;
        ui.label(format!(
            "Mittlerer Weg der Bezugsplatte {:+.4?} mm · kleine Drehung {:+.5?} mrad",
            f.mean_mm, f.rotation_mrad
        ));
        ui.label(format!(
            "Drehanteil {:+.4?} mm · verbleibend {:+.4?} mm",
            t.movement_mm, t.remaining_mm
        ));
        ui.small(format!("Abweichung der Platte von der starren Bewegung · quadratisches Mittel {:.4} mm · Maximum {:.4} mm bei {:.3?} m",f.rms_residual_mm,f.largest_residual_mm,f.largest_residual_at_m));
    }
}
fn sprung(p: &Daten, k: usize, i: usize, run: &str) -> Sprung {
    let f = &p.cases[k];
    let (a, t, u) = if i == 0 {
        (&p.pair.a, "A", f.a_mm)
    } else {
        (&p.pair.b, "B", f.b_mm)
    };
    let j = match p.pair.richtung {
        Richtung::X => 1,
        Richtung::Y => 2,
        Richtung::Z => 3,
        _ => 0,
    };
    let (art, index) = match p.endpoints[i] {
        Ort::Node { index } => ("Knoten", index),
        Ort::Bar { index, .. } => ("Stab", index),
        Ort::Triangle { index, .. } => ("Schale", index),
    };
    let ort = crate::bauwerkslauf::Ort {
        bauteil: a.id.clone(),
        fall: k,
        name: f.case.clone(),
        art,
        index,
        punkt_m: a.punkt,
        x_m: None,
        seite: "Messpunkt",
        u_mm: Some(u),
        gleichzeitig: u.to_vec(),
        achsen: None,
    };
    Sprung {
        key: run.into(),
        wert: Spitze {
            wert: crate::fem::biegelinie::wert(u, j),
            ort,
        },
        modus: Modus::U(j),
        j,
        bez: format!("Messpunkt {t} · absolut"),
        text: format!("{} · {t} · {}", p.pair.name, f.case),
        info: format!(
            "{t} absolut {u:+.4?} mm · Δu XYZ {:+.4?} mm · {} {:+.4} mm",
            f.relative_mm,
            p.pair.richtung.text(),
            f.selected_mm
        ),
    }
}

pub(in crate::bauwerkslauf::schnitte) fn zeigen(
    ui: &mut Ui,
    bericht: &Bericht,
    fein: Option<&Bericht>,
    fall: &mut usize,
    ziel: &mut Option<Sprung>,
) {
    let k = *fall;
    if bericht.movement_pairs.is_empty() {
        return;
    }
    ui.strong("Messpunktpaare · Geschosswege und Setzungen");
    ui.small("Bewegung von B gegenüber A. Die Farbe und der 3D-Marker zeigen den absoluten Weg im Grundnetz. Die Messlinie überträgt keine Last.");
    for (i, p) in bericht.movement_pairs.iter().enumerate() {
        let Some(r) = p.cases.get(k) else { continue };
        let zweite = fein
            .and_then(|z| z.movement_pairs.get(i))
            .filter(|q| q.pair == p.pair);
        let anzahl = p
            .cases
            .iter()
            .filter(|v| v.utilization.is_some_and(|x| x > 1.))
            .count();
        let anzahl2 = zweite.map(|q| {
            q.cases
                .iter()
                .filter(|v| v.utilization.is_some_and(|x| x > 1.))
                .count()
        });
        ui.push_id(("paar",i),|ui|{
            if anzahl>0||anzahl2.unwrap_or(0)>0{
                ui.colored_label(WARNUNG,format!("{} · Überschreitungen in {anzahl} Fällen im Grundnetz{}",p.pair.name,anzahl2.map_or(String::new(),|n|format!(" und {n} in der Kontrolle"))));
            }
            ui.collapsing(format!("{} · {} {:+.4} mm",p.pair.name,p.pair.richtung.text(),r.selected_mm),|ui|{
                ui.strong(format!("{} · {} · L {:.4} m",r.case,r.family,p.length_m));
                ui.label(&p.pair.grundlage);
                ui.small(format!("A {} · {:.4?} m",p.pair.a.id,p.pair.a.punkt));
                ui.small(format!("B {} · {:.4?} m",p.pair.b.id,p.pair.b.punkt));
                ui.horizontal_wrapped(|ui|{
                    for j in 0..=1{
                        if ui.link(["A im Bauwerk","B im Bauwerk"][j]).clicked(){
                            *fall=k;
                            *ziel=Some(sprung(p,k,j,&bericht.run));
                        }
                    }
                });
                if let Some(t)=&p.reference{
                    ui.small(format!("{} · {:.3} m² · {} Dreiecke · {} Knoten. Gewicht je Knoten aus der anteiligen Nettofläche. Die Drehung ist eine Näherung für kleine Winkel, keine Ursache und kein Abzug von der Prüfung.",t.member_id,t.area_m2,t.face_count,t.node_count));
                }
                anzeige(ui,r,"Grundnetz");
                if let Some(q)=zweite.and_then(|x|x.cases.get(k)){
                    anzeige(ui,q,"Kontrollnetz");
                    ui.label(format!("Änderung der ausgewählten Komponente {:+.5} mm",q.selected_mm-r.selected_mm));
                }
                for art in GZG{
                    let mut da=false;
                    ui.horizontal_wrapped(|ui|{
                        for (wer,g) in [("Grundnetz",Some(p)),("Kontrolle",zweite)]{
                            if let Some((n,v))=g.and_then(|q|q.cases.iter().enumerate().filter(|(_,r)|r.family==art)
                                .max_by(|(_,a),(_,b)|a.selected_mm.abs().total_cmp(&b.selected_mm.abs()))){
                                da=true;
                                if ui.link(format!("{wer} · {} · {:+.4} mm",v.case,v.selected_mm)).on_hover_text("Größter Betrag in dieser Gruppe. Beide Netze auf denselben vollständigen Fall stellen.").clicked(){*fall=n;}
                            }
                        }
                    });
                    if !da && p.pair.grenze(art).is_some(){
                        ui.colored_label(WARNUNG,format!("{art} · Grenze vorhanden, zugehörige Kombinationen fehlen."));
                    }
                }
            });
        });
    }
}
