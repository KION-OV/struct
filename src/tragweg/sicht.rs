use super::*;
use crate::design::{TEAL, WARNUNG};
use eframe::egui;
pub(crate) struct Markierung {
    pub key: String,
    pub teil: String,
    pub page: usize,
    pub fall: Option<usize>,
    pub titel: String,
    pub punkte: Vec<usize>,
    pub linien: Vec<[usize; 2]>,
    pub kraft: Option<(Punkt, Kraft)>,
}
#[derive(Default)]
pub(crate) struct Sicht {
    vorher: Option<(String, Graph)>,
    wahl: Index,
}
#[derive(Default)]
struct Index {
    id: usize,
    nur_offen: bool,
    text: String,
    seite: usize,
    alle: bool,
    bild: Option<Markierung>,
    schliessen: bool,
}
impl Sicht {
    pub fn ansicht(
        &mut self,
        raum: &mut crate::raum::Raum,
        key: &str,
        seite: usize,
        wahl: Option<&str>,
        fall: usize,
    ) {
        if std::mem::take(&mut self.wahl.schliessen) {
            raum.tragweg = None;
        }
        if let Some(q) = self.wahl.bild.take().filter(|q| {
            q.key == key
                && q.page == seite
                && Some(q.teil.as_str()) == wahl
                && q.fall.is_none_or(|v| v == fall)
        }) {
            raum.tragweg = Some(q);
            raum.startmodus(crate::raum::Modus::Netz, seite);
        }
        if raum.tragweg.as_ref().is_some_and(|q| {
            q.key != key
                || q.page != seite
                || Some(q.teil.as_str()) != wahl
                || q.fall.is_some_and(|v| v != fall)
        }) {
            raum.tragweg = None;
        }
    }
    pub fn pruefen(
        &mut self,
        ui: &mut egui::Ui,
        key: &str,
        m: &Netz,
        s: &System,
        wahl: &mut Option<String>,
    ) {
        ui.collapsing("Lastwege, Anschlüsse und räumliche Lagerung", |ui| {
            if self.vorher.as_ref().is_none_or(|v| v.0 != key) {
                self.vorher = Some((key.into(), Graph::neu(m, s)));
            }
            self.wahl
                .zeigen(ui, &self.vorher.as_ref().unwrap().1, key, m, wahl, None);
        });
    }
    pub fn ergebnis(
        &mut self,
        ui: &mut egui::Ui,
        b: &Bericht,
        m: &Netz,
        wahl: &mut Option<String>,
        fall: usize,
    ) {
        if !b.balance_available || b.unbalanced > 0 {
            ui.colored_label(WARNUNG, "Anschlussbilanzen offen · Lastwege prüfen.");
        }
        let kopf = format!("Lastwege · {} Anschlussbereiche", b.topology.joints.len());
        egui::CollapsingHeader::new(kopf).id_salt("Lastwege").show(ui,|ui|{
            if b.balance_available{
                ui.label(format!("{} Fälle · {} offene Bilanzen · größter Knotenrest {:.3e} kN und {:.3e} kNm",b.case_names.len(),b.unbalanced,
                    b.max_nodal_residual[..3].iter().copied().fold(0.,f64::max),b.max_nodal_residual[3..].iter().copied().fold(0.,f64::max)));
            }
            for h in &b.limitations{ui.colored_label(WARNUNG,h);}
            self.wahl.zeigen(ui,&b.topology,&b.run,m,wahl,Some(fall));
        });
    }
}
impl Index {
    fn zeigen(
        &mut self,
        ui: &mut egui::Ui,
        g: &Graph,
        key: &str,
        m: &Netz,
        wahl: &mut Option<String>,
        fall: Option<usize>,
    ) {
        let page = if fall.is_some() { 4 } else { 3 };
        ui.label(format!(
            "{} verbundene Bereiche · {} reine Punktanschlüsse von Schalen · {} freie Stabenden",
            g.components.len(),
            g.point_shell_joints,
            g.single_ends
        ));
        ui.small("Der Lagerweg verläuft über die kürzeste Folge von FE-Kanten ab dem am weitesten entfernten Bauteilknoten. Er zeigt die Verbindung, die Kräfte folgen aus der gemeinsamen Lösung.");
        if ui.button("3D-Markierung ausblenden").clicked() {
            self.schliessen = true;
        }
        ui.collapsing("Lager und Starrkörperbewegungen",|ui|{
            for (nr,k) in g.components.iter().enumerate(){
                ui.colored_label(if k.restraint_rank==6{TEAL}else{WARNUNG},
                    format!("Bereich {} · {} Knoten · {} Lagerpunkte · Rang {}/6",nr+1,k.nodes,k.supports,k.restraint_rank));
                if k.conditional_supports{ui.small("Einseitige Lager als mögliche Bindung angesetzt.");}
                for (j,fehlt) in k.missing_translation.iter().enumerate(){if *fehlt{ui.colored_label(WARNUNG,format!("Keine Abstützung in {}.",["X","Y","Z"][j]));}}
                ui.collapsing(format!("{} Bauteile im Bereich {}",k.members.len(),nr+1),|ui|{
                    for id in &k.members{if ui.link(id).clicked(){*wahl=Some(id.clone());}}
                });
            }
            ui.small("Rang aus Halterichtungen und Hebelarmen eines starr gedachten Teilnetzes. Innere Mechanismen, Gelenke und Abheben im Lastfall prüfen.");
        });
        if let Some((id, routen)) = wahl
            .as_ref()
            .and_then(|id| g.routes.get(id).map(|v| (id, v)))
        {
            ui.strong(id);
            for (j, v) in routen.iter().enumerate() {
                let name = ["X", "Y", "Z"][j];
                if let Some(t) = v {
                    if ui
                        .link(format!(
                            "{name} · K{} → K{} · {:.3} m · in 3D",
                            t.start, t.end, t.length_m
                        ))
                        .clicked()
                    {
                        let pfad = g.weg(t.start, j);
                        self.bild = Some(Markierung {
                            teil: id.clone(),
                            page,
                            fall,
                            key: key.into(),
                            titel: format!("{id} · {name} bis K{} · {:.3} m", t.end, t.length_m),
                            linien: pfad.windows(2).map(|w| [w[0], w[1]]).collect(),
                            punkte: vec![t.start, t.end],
                            kraft: None,
                        });
                    }
                } else {
                    ui.colored_label(
                        WARNUNG,
                        format!("{name} · Kein durchgehender Weg zu einem wirksamen Lager."),
                    );
                }
            }
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.text)
                    .hint_text("Bauteil, Knoten oder Anschluss")
                    .desired_width(200.),
            );
            ui.checkbox(&mut self.alle, "Alle Bauteile");
            ui.checkbox(&mut self.nur_offen, "Besonders prüfen");
        });
        let filter = self.text.trim().to_lowercase();
        let kandidaten = g
            .joints
            .iter()
            .enumerate()
            .filter(|(i, a)| {
                let passend = self.alle
                    || wahl.as_ref().is_none_or(|x| {
                        a.members.contains(x)
                            || a.arms
                                .iter()
                                .any(|&r| m.arme[r].id == *x || m.arme[r].ziel == *x)
                    });
                let offen = a.free_end
                    || a.point_only_shell_joint
                    || a.point_load
                    || fall.is_some_and(|j| a.cases.get(j).is_none_or(|v| !v.balanced));
                passend
                    && (!self.nur_offen || offen)
                    && (filter.is_empty()
                        || format!("A{}", i + 1).to_lowercase() == filter
                        || a.members.iter().any(|x| x.to_lowercase().contains(&filter))
                        || a.nodes.iter().any(|k| format!("k{k}") == filter))
            })
            .collect::<Vec<_>>();
        let mut r = kandidaten
            .iter()
            .position(|(i, _)| *i == self.id)
            .unwrap_or_default();
        if kandidaten.is_empty() {
            ui.small("Keine Anschlüsse für diese Auswahl.");
            return;
        }
        self.seite = r / 8;
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(r > 0, egui::Button::new("Voriger"))
                .clicked()
            {
                r -= 1;
            }
            if ui
                .add_enabled(r + 1 < kandidaten.len(), egui::Button::new("Nächster"))
                .clicked()
            {
                r += 1;
            }
            self.seite = r / 8;
            ui.add(
                egui::DragValue::new(&mut self.seite)
                    .range(0..=(kandidaten.len() - 1) / 8)
                    .prefix("Block "),
            );
            if r / 8 != self.seite {
                r = 8 * self.seite;
            }
            ui.label(format!("{} Treffer", kandidaten.len()));
        });
        for (nr, (i, a)) in kandidaten.iter().enumerate().skip(r / 8 * 8).take(8) {
            let typ = if a.point_only_shell_joint {
                "Schalenpunkt"
            } else if a.free_end {
                "freies Ende"
            } else if !a.arms.is_empty() {
                "Versatzarm"
            } else if a.point_load {
                "Einzellast"
            } else if a.support_dofs.contains(&true) {
                "Lager"
            } else {
                "Naht"
            };
            if ui
                .selectable_label(
                    nr == r,
                    format!(
                        "A{} · {typ} · {} Knoten · {}",
                        i + 1,
                        a.nodes.len(),
                        a.members.join(" / ")
                    ),
                )
                .clicked()
            {
                r = nr;
            }
        }
        let (nr, a) = kandidaten[r];
        self.id = nr;
        let x = &a.point_m;
        ui.strong(format!("A{} · Bezug {x:.4?} m", nr + 1));
        if a.point_only_shell_joint {
            ui.colored_label(WARNUNG,"Nur ein gemeinsamer Schalenpunkt. Anschlusstragwirkung und lokale Singularität prüfen.");
        }
        if a.free_end {
            ui.small("Freies Stabende. Kragarm oder fehlender Anschluss prüfen.");
        }
        if a.point_load {
            ui.small("Örtliche Lasteinleitung. Lastfläche und räumliche Ausbreitung prüfen.");
        }
        let mut markieren = |ui: &mut egui::Ui, id: &str, name: &str, kraft: Option<Kraft>| {
            let mut zeile = name.to_string();
            if let Some([a, b, c, x, y, z]) = kraft {
                zeile = format!(
                    "{name} · F [{a:.3}, {b:.3}, {c:.3}] kN · M [{x:.3}, {y:.3}, {z:.3}] kNm"
                );
            }
            if ui
                .link(&zeile)
                .on_hover_text("Im räumlichen Netz markieren")
                .clicked()
            {
                *wahl = Some(id.to_owned());
                self.bild = Some(Markierung {
                    key: key.to_owned(),
                    teil: id.to_owned(),
                    page,
                    fall,
                    titel: format!("A{} · {zeile}", nr + 1),
                    punkte: a.nodes.clone(),
                    linien: a.edges.clone(),
                    kraft: kraft.map(|v| (a.point_m, v)),
                });
            }
        };
        let Some(id) = a
            .members
            .first()
            .or_else(|| a.arms.first().map(|&i| &m.arme[i].id))
        else {
            return;
        };
        markieren(ui, id, "Anschluss in 3D anzeigen", None);
        if let Some((i, b)) = fall.and_then(|k| a.cases.get(k).map(|v| (k, v))) {
            ui.small(format!("{} · global X, Y, Z · Wirkung auf den Anschluss. Pfeile am gemeinsamen Bezugspunkt. Alle Beiträge gehören zum selben Fall.",m.faelle[i]));
            for (teil, v) in a.members.iter().zip(&b.from_members) {
                markieren(ui, teil, teil, Some(*v));
            }
            for (&j, v) in a.arms.iter().zip(&b.from_arms) {
                markieren(ui, &m.arme[j].id, &format!("Arm {}", j + 1), Some(*v));
            }
            markieren(ui, id, "Äußere Knotenlasten", Some(b.applied));
            if a.support_dofs.contains(&true) {
                markieren(ui, id, "Auflager", Some(b.support));
            }
            ui.colored_label(
                if b.balanced { TEAL } else { WARNUNG },
                format!(
                    "Bilanzrest {} · {}",
                    b.residual.map(|x| format!("{x:.2e}")).join(" / "),
                    if b.balanced {
                        "numerisch ausgeglichen"
                    } else {
                        "offen"
                    }
                ),
            );
            ui.small("Schalenbeiträge aus der inneren virtuellen Arbeit. Äußere Knotenlasten enthalten anteilige Flächenlasten. Stabstreckenlasten sind in den Stabendkräften enthalten.");
        }
    }
}
