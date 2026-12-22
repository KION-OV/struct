use super::super::sicht::{ort, zahl};
use super::*;
use crate::{
    bauwerkslauf::{Spitze, Sprung},
    design::WARNUNG,
    raum::Modus,
};
use eframe::egui::{self, Ui};

pub(crate) fn eingabe(ui: &mut Ui, s: &mut System) {
    let Some(k) = s.kontrollnetz.as_ref() else {
        return;
    };
    let n = k
        .lagerbild
        .as_ref()
        .map(|b| b.name.as_str())
        .unwrap_or("Optional");
    let mut aktiv = k.lagerbild.is_some();
    egui::CollapsingHeader::new(format!("Zweite Lagerannahme · {n}")).id_salt("lagervariante").default_open(aktiv).show(ui,|ui|{
        ui.small("A ist das Tragwerk. B prüft eine alternative Verteilung oder Steifigkeit der Lager. Auf jeder der beiden Netzstufen bleiben alle Knoten, Elemente und Lasten gleich. Insgesamt vier Läufe.");
        if !aktiv {
            if ui.button("Lager für Variante B kopieren").clicked(){
                let neu=Lagerbild::von(s);
                s.kontrollnetz.as_mut().unwrap().lagerbild=Some(Box::new(neu));
                aktiv=true;
            }else{return;}
        }
        let mut b=s.kontrollnetz.as_mut().unwrap().lagerbild.take().unwrap();
        ui.label("Variante B · Bezeichnung");
        ui.text_edit_singleline(&mut b.name);
        ui.label("Planbezug, Geltung, Beleg und Annahme");
        ui.text_edit_multiline(&mut b.zuordnung);
        ui.small("Alle Punkte und Linienenden von B müssen in beiden Netzen von A schon vorkommen. Für Linien die Randknoten einer ebenen Schale wählen. A und B verwenden dieselbe Flächenbettung. Kontakt und Erdbebenersatzkräfte sind hier gesperrt.");
        ui.strong(format!("A · {} Punktlager, {} Linienlager, {} Auflagerflächen",s.lager.len(),s.linienlager.len(),s.auflagerflaechen.len()));
        // Die normale Lagereingabe arbeitet nur auf einer lokalen Arbeitskopie.
        // Keine Änderungen an A durch den Entwurf von B.
        ui.push_id("lager-b",|ui|{
            let mut eingabe=System{
                teile:s.teile.clone(),
                lager:std::mem::take(&mut b.punkte),
                linienlager:std::mem::take(&mut b.linien),
                auflagerflaechen:std::mem::take(&mut b.flaechen),
                ..Default::default()
            };
            ui.strong(format!("B · {} Punktlager, {} Linienlager, {} Auflagerflächen",eingabe.lager.len(),eingabe.linienlager.len(),eingabe.auflagerflaechen.len()));
            crate::arbeit::lager(ui,&mut eingabe);
            b.punkte=eingabe.lager;
            b.linien=eingabe.linienlager;
            b.flaechen=eingabe.auflagerflaechen;
        });
        if s.lager==b.punkte && s.linienlager==b.linien && s.auflagerflaechen==b.flaechen {
            ui.small("B entspricht noch A. Mindestens eine Lagerbedingung in B ändern.");
        }
        if ui.button("Variante B entfernen").clicked(){aktiv=false;}
        if aktiv {s.kontrollnetz.as_mut().unwrap().lagerbild=Some(b);}
    });
}

const KOMP: [&str; 6] = ["Fx", "Fy", "Fz", "Mx", "My", "Mz"];
impl effekt::Fund {
    fn sprung(&self, name: &str, k: usize, fall: &str, run: &str) -> Option<Sprung> {
        let (modus, j, u) = if let Some(i) = ["ux", "uy", "uz"].iter().position(|&n| n == name) {
            (
                Modus::U(i + 1),
                i + 1,
                Some(self.simultaneous[0].as_slice().try_into().ok()?),
            )
        } else if let Some(i) = ["N", "Vy", "Vz", "Mt", "My", "Mz"]
            .iter()
            .position(|&n| n == name)
        {
            (Modus::Stab(i), i, None)
        } else {
            let i = ["Nx", "Ny", "Nxy", "Mxx", "Myy", "Mxy", "Qx", "Qy"]
                .iter()
                .position(|&n| n == name)?;
            (Modus::Schale(i), i, None)
        };
        let text = format!(
            "{name} · A {} · B {} {}",
            zahl(self.primary),
            zahl(self.variant),
            self.unit
        );
        let info = format!(
            "{} · {} {} · {} m · Δ {} {} · gleicher Ort. {}",
            fall,
            self.source,
            self.index,
            ort(self.xyz_m),
            zahl(self.change),
            self.unit,
            if matches!(modus, Modus::Schale(_)) {
                "Wert am Elementrand, Farbe in der Elementmitte."
            } else {
                "Farbe des Grundnetzes A."
            }
        );
        Some(Sprung {
            key: run.into(),
            wert: Spitze {
                wert: self.primary,
                ort: bauwerkslauf::Ort {
                    bauteil: self.member_id.clone(),
                    fall: k,
                    name: fall.into(),
                    art: self.source,
                    index: self.index,
                    punkt_m: self.xyz_m,
                    x_m: None,
                    seite: self.side,
                    u_mm: u,
                    gleichzeitig: self.simultaneous[0].clone(),
                    achsen: self.axes,
                },
            },
            modus,
            j,
            bez: format!("Lagerannahme A · {name} · {}", self.unit),
            text,
            info,
        })
    }
}
impl Studie {
    pub(crate) fn zeigen(&self, ui: &mut Ui, k: usize) -> Option<Sprung> {
        let f = self.cases.get(k)?;
        let mut ziel = None;
        egui::CollapsingHeader::new(format!("Einfluss der Lagerung · {}",self.name)).id_salt("wirkung").show(ui,|ui|{
            ui.strong(format!("{} · {}",f.case,bauwerkslauf::titel(f.family)));
            ui.label(&self.basis);
            for (i,v) in self.variant_pads.iter().flatten().enumerate(){
                if !v.is_empty(){
                    ui.collapsing(["B · Druck im Grundnetz","B · Druck im Kontrollnetz"][i],|ui|crate::polster::zeigen(ui,v,k));
                }
            }
            ui.small("A ist die bestätigte Modellannahme. B ist eine Vergleichsrechnung auf beiden Netzen. Lagerdifferenz B − A jeweils auf demselben Netz. Keine Übernahme als Bemessungswert.");
            for w in self.open.iter().chain(&self.support_balance.open){ui.colored_label(WARNUNG,w);}
            ui.small(format!("Lager B · {} Überschreitungen beim Netzvergleich der Reaktionen.",self.support_balance.exceeded));
            if self.variant_mesh_criteria.limits.is_none(){ui.colored_label(WARNUNG,"Toleranzen des Netzvergleichs fehlen.");}
            for c in &f.sections {
                ui.collapsing(format!("{} · {}",c.name,ort(c.origin_m)),|ui|{
                    ui.small(if c.geometric{"Geometrische Lastgrenze"}else{"Äußere Lasten an den Knoten"});
                    for (j,name) in KOMP.iter().enumerate(){
                        let unit=if j<3{"kN"}else{"kNm"};
                        ui.strong(format!("{name} · {unit}"));
                        for i in 0..2 {
                            ui.label(format!("{} · A {} · B {} · Δ {}",["Grundnetz","Kontrolle"][i],zahl(c.primary[i][j]),zahl(c.variant[i][j]),zahl(c.model_difference[i][j])));
                        }
                        ui.small(format!("Netzänderung · A {} · B {} · Änderung des Lagereffekts {}",zahl(c.mesh_change_primary[j]),zahl(c.mesh_change_variant[j]),zahl(c.interaction[j])));
                    }
                });
            }
            for (i,d) in f.responses.iter().enumerate(){
                ui.strong(["Grundnetz","Kontrollnetz"][i]);
                for (j,q) in d.lowest_z.iter().enumerate(){
                    if let Some(q)=q{ ui.label(format!("{} · min. uz {} mm bei {} m",["A","B"][j],zahl(q.value),ort(q.xyz_m))); }
                }
                if let Some(t)=&d.variant_vertical_min{
                    let text=format!("B · kleinste vertikale Knotenreaktion {} kN bei {} m",zahl(t.value),ort(t.xyz_m));
                    if t.value< -1e-6 {
                        ui.colored_label(WARNUNG,format!("{text} · Rückhaltung oder Kontaktverhalten prüfen."));
                    }else{ui.small(text);}
                }
                egui::CollapsingHeader::new("Größte Änderungen am selben Ort").id_salt(("gleich",i)).show(ui,|ui|{
                    ui.small("Vorzeichen am Ort des größten absoluten Unterschieds. Bei Schalen gelten die Eckwerte des einzelnen Dreiecks.");
                    for (name,t) in &d.differences{
                        let text=format!("{name} · Δ {} {} · {} {}",zahl(t.change),t.unit,t.source,t.index);
                        if i==0 {
                            if ui.link(&text).on_hover_text("In A öffnen. Der Marker nennt die Werte beider Modelle.").clicked(){
                                ziel=t.sprung(name,k,&f.case,&self.primary_runs[0]);
                            }
                        } else {ui.label(&text);}
                        ui.small(format!("{} · {} m · A {} · B {}",t.member_id,ort(t.xyz_m),zahl(t.primary),zahl(t.variant)));
                    }
                });
            }
            ui.collapsing("Reaktionen B · Grundnetz → Kontrollnetz",|ui|{
                for (g,w) in self.support_balance.groups.iter().zip(&self.support_balance.cases[k].reactions){
                    ui.strong(&g.name);
                    ui.small(format!("Momentenbezug {} m",ort(g.origin_m)));
                    for (j,bez) in RICHTUNG.iter().enumerate().filter(|(j,_)|g.relevant(*j)){
                        ui.label(format!("{bez} · {} → {} {}",zahl(w[0][j]),zahl(w[1][j]),if j<3{"kN"}else{"kNm"}));
                    }
                }
            });
            ui.collapsing("Größte Änderungen der Fallgruppe auf dem Grundnetz",|ui|{
                for name in f.responses[0].differences.keys(){
                    if let Some((i,r,x))=self.cases.iter().enumerate().filter(|(_,r)|r.family==f.family)
                        .filter_map(|(i,r)|r.responses[0].differences.get(name).map(|d|(i,r,d)))
                        .max_by(|a,b|a.2.change.abs().total_cmp(&b.2.change.abs())){
                        if ui.link(format!("{name} · {} · Δ {} {}",r.case,zahl(x.change),x.unit)).clicked(){
                            ziel=x.sprung(name,i,&r.case,&self.primary_runs[0]);
                        }
                    }
                }
            });
        });
        ziel
    }
}
