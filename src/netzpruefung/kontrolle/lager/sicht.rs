use super::*;
use crate::{
    bauwerkslauf::{Ort, Spitze, Sprung},
    design::WARNUNG,
    raum::Modus,
};
use eframe::egui::{self, Ui};

pub(super) fn zahl(x: f64) -> String {
    if x == 0. {
        "0".into()
    } else if x.abs() < 0.00005 {
        format!("{x:.2e}")
    } else {
        format!("{x:.4}")
    }
    .replace('.', ",")
}
pub(super) fn ort(p: Punkt) -> String {
    p.map(zahl).join(" / ")
}
fn rest(ui: &mut Ui, a: Paar) {
    let maximum = |j: usize| {
        a.iter()
            .flat_map(|x| &x[j..j + 3])
            .copied()
            .map(f64::abs)
            .fold(0., f64::max)
    };
    ui.small(format!(
        "Größter Bilanzrest beider Netze je Komponente · {} kN · {} kNm",
        zahl(maximum(0)),
        zahl(maximum(3))
    ));
}
fn einheit(j: usize) -> &'static str {
    if j < 3 {
        "kN"
    } else {
        "kNm"
    }
}

impl Gruppe {
    fn zur_reaktion(&self, k: usize, f: &Eintrag, paar: Paar, j: usize, run: &str) -> Sprung {
        let [a, b] = paar;
        let name = RICHTUNG[j];
        let unit = einheit(j);
        let text = format!("{} · {name} {} {unit}", self.name, zahl(a[j]));
        Sprung {
            key: run.into(),
            wert: Spitze {
                wert: a[j],
                ort: Ort {
                    bauteil: if self.member_ids.len() == 1 {
                        self.member_ids.first().unwrap().clone()
                    } else {
                        String::new()
                    },
                    fall: k,
                    name: f.case.clone(),
                    art: "Lagerknoten",
                    index: self.reference[0].node,
                    punkt_m: self.origin_m,
                    x_m: None,
                    seite: "",
                    u_mm: None,
                    gleichzeitig: a.to_vec(),
                    achsen: None,
                },
            },
            modus: Modus::Reaktion,
            j,
            bez: format!("Ausgangsnetz · {name} · {unit}"),
            info: format!(
                "{} · {} m · Kontrolle {} {unit} · Änderung {} {unit}",
                f.case,
                ort(self.origin_m),
                zahl(b[j]),
                zahl(b[j] - a[j])
            ),
            text,
        }
    }
}

impl Bilanz {
    fn gruppe(&self, ui: &mut Ui, i: usize, k: usize, run: &str, ziel: &mut Option<Sprung>) {
        let g = &self.groups[i];
        let f = &self.cases[k];
        let [a, b] = f.reactions[i];
        ui.strong(&g.name);
        ui.small(format!(
            "Bezug {} m · {} → {} Knoten",
            ort(g.origin_m),
            g.reference.len(),
            g.refined.len()
        ));
        // Schmale Inspektoren bekommen pro Komponente zwei kurze Zeilen.
        for (j, name) in RICHTUNG.iter().enumerate().filter(|(j, _)| g.relevant(*j)) {
            let unit = einheit(j);
            let d = b[j] - a[j];
            let grenze = self
                .input_limits
                .as_ref()
                .map(|g| g.limit(a[j], b[j], unit));
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{name} · {unit}"));
                if g.kind == "point" {
                    if ui
                        .small_button(zahl(a[j]))
                        .on_hover_text("Reaktion im Ausgangsnetz in 3D zeigen")
                        .clicked()
                    {
                        *ziel = Some(g.zur_reaktion(k, f, [a, b], j, run));
                    }
                } else {
                    ui.label(zahl(a[j]));
                }
                ui.label(format!("→ {}", zahl(b[j])));
            });
            let text = format!(
                "Δ {} · {}",
                zahl(d),
                grenze.map_or_else(
                    || "Ziel offen".into(),
                    |x| format!("Ziel ±{} {unit}", zahl(x))
                )
            );
            if grenze.is_some_and(|x| d.abs() > x) {
                ui.colored_label(WARNUNG, text);
            } else {
                ui.small(text);
            }
        }
    }
    fn schnitt(&self, ui: &mut Ui, f: &Gegenseite) {
        ui.small(format!(
            "Momente um {} m · {}",
            ort(f.origin_m),
            if f.geometric {
                "geometrischer Schnitt"
            } else {
                "Knotenseite"
            }
        ));
        ui.small("Gegenseite · äußere Lasten und Lager ergeben zusammen die Wirkung auf den negativen Teil. Alle Änderungen sind Kontrolle minus Ausgang.");
        for (j, name) in ["Fx", "Fy", "Fz", "Mx", "My", "Mz"].iter().enumerate() {
            let unit = einheit(j);
            let delta = |p: Paar| p[1][j] - p[0][j];
            let ziel = self
                .input_limits
                .as_ref()
                .map(|g| g.limit(f.internal[0][j], f.internal[1][j], unit));
            let d = delta(f.internal);
            let text = format!("Δ{name} {} {unit}", zahl(d));
            let header = if ziel.is_some_and(|v| d.abs() > v) {
                egui::RichText::new(format!("{text} · über Ziel")).color(WARNUNG)
            } else {
                egui::RichText::new(text)
            };
            egui::CollapsingHeader::new(header)
                .id_salt(("lagerschnitt", j))
                .show(ui, |ui| {
                    ui.label(format!(
                        "Schnitt {} → {} {unit}",
                        zahl(f.internal[0][j]),
                        zahl(f.internal[1][j])
                    ));
                    if let Some(t) = ziel {
                        ui.small(format!("Prüfziel ±{} {unit}", zahl(t)));
                    }
                    ui.label(format!(
                        "Δ Lasten {} · Δ Lager {} {unit}",
                        zahl(delta(f.external)),
                        zahl(delta(f.supports))
                    ));
                    for &(i, a) in &f.parts {
                        let g = &self.groups[i];
                        ui.label(format!(
                            "{} · {} → {} {unit} · Δ {}",
                            g.name,
                            zahl(a[0][j]),
                            zahl(a[1][j]),
                            zahl(delta(a))
                        ));
                        if j >= 3 && g.kind == "point" {
                            let r = minus(g.origin_m, f.origin_m);
                            let q = ab(a[1], a[0]);
                            let m = umsetzen([q[0], q[1], q[2], 0., 0., 0.], r, [0.; 3]);
                            ui.small(format!(
                                "r {} m · ΔR {} kN · Hebelanteil {} kNm · direkt {} kNm",
                                ort(r),
                                ort([q[0], q[1], q[2]]),
                                zahl(m[j]),
                                zahl(q[j] - m[j])
                            ));
                        }
                    }
                });
        }
        if let Some(q) = f.detail_open {
            ui.colored_label(WARNUNG, q);
        }
        rest(ui, f.residual);
    }
    pub(in crate::netzpruefung::kontrolle) fn zeigen(
        &self,
        ui: &mut Ui,
        k: usize,
        run: &str,
    ) -> Option<Sprung> {
        let f = self.cases.get(k)?;
        let mut ziel = None;
        ui.collapsing("Lager und Lastpfade",|ui|{
            ui.strong(format!("{} · {}",f.case,bauwerkslauf::titel(f.family)));
            ui.small("Ausgang → Kontrolle · globale Achsen. Linien und Bettungen als Resultierende mit Hebelarm. An einer Ecke gemeinsam fixierte Linien werden je Richtung zusammengefasst.");
            if self.exceeded>0{
                ui.colored_label(WARNUNG,format!("{} Lagerwerte über dem Prüfziel in allen Fällen zusammen.",self.exceeded));
            }
            for w in &self.open{ ui.colored_label(WARNUNG,w); }
            rest(ui,f.residual);
            ui.collapsing("Größte Änderungen dieser Fallgruppe",|ui|{
                for (j,&name) in RICHTUNG.iter().enumerate(){
                    let beste=self.cases.iter().enumerate().filter(|(_,r)|r.family==f.family)
                        .flat_map(|(n,r)|r.reactions.iter().enumerate().map(move |(i,a)|(n,i,(a[1][j]-a[0][j]).abs())))
                        .max_by(|a,b|a.2.total_cmp(&b.2));
                    let Some((n,i,d))=beste.filter(|b|b.2>0.)else{continue};
                    let g=&self.groups[i];
                    let r=&self.cases[n];
                    let t=format!("|Δ{name}| {} {} · {} · {}",zahl(d),einheit(j),r.case,g.name);
                    if g.kind=="point"{
                        if ui.link(t).on_hover_text("Fall und Reaktion im Ausgangsnetz in 3D öffnen").clicked(){
                            ziel=Some(g.zur_reaktion(n,r,r.reactions[i],j,run));
                        }
                    }else{ ui.label(t); }
                }
            });
            for (i,c) in f.cuts.iter().enumerate(){
                egui::CollapsingHeader::new(format!("Schnitt · {}",c.name)).id_salt(("lagerebene",i)).show(ui,|ui|self.schnitt(ui,c));
            }
            for (i,g) in self.groups.iter().enumerate(){
                egui::CollapsingHeader::new(&g.name).id_salt(("lager",i)).show(ui,|ui|self.gruppe(ui,i,k,run,&mut ziel));
            }
        });
        ziel
    }
}
