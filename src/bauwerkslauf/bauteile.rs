//! Bauteilverzeichnis aus demselben Lauf wie die Gebäudehülle. Einmalig
//! indizieren, auch bei vielen kleinen Teilen keine bauteilweise FEM.
use super::*;
use crate::raum::Modus;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Katalog {
    schema: &'static str,
    run: String,
    pub members: BTreeMap<String, Eintrag>,
    design_approved: bool,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Eintrag {
    pub storey: String,
    pub material: String,
    pub parent: Option<String>,
    pub elements: usize,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub field_maxima: Vec<Feldmax>,
    pub response: Auswertung,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Feldmax {
    case_index: usize,
    element_index: usize,
    element_parameter: f64,
    xyz_m: Punkt,
    u_mm: Punkt,
    pub maximum_mm: f64,
    pub complete: bool,
}
fn feldmax(m: &Netz, l: &Lauf, netz: &Teilnetz) -> R<Vec<Feldmax>> {
    let Some(indices) = netz.staebe.values().next() else {
        return Ok(vec![]);
    };
    if netz.staebe.len() != 1 || !netz.schalen.is_empty() {
        return Err("Kennung gleichzeitig an verschiedenen Elementarten.".into());
    }
    let mut raus = vec![];
    for (k, f) in l.faelle.iter().enumerate() {
        let mut sp = Feldmax {
            case_index: k,
            element_index: 0,
            element_parameter: 0.,
            xyz_m: [0.; 3],
            u_mm: [0.; 3],
            maximum_mm: -1.,
            complete: true,
        };
        for &i in indices {
            let (a, b, ..) = m.staebe[i];
            let mut pruefen = |x, u| {
                let d = norm(u);
                if d > sp.maximum_mm {
                    sp.maximum_mm = d;
                    sp.element_index = i;
                    sp.element_parameter = x;
                    sp.xyz_m = zwischen(m.punkte[a], m.punkte[b], x);
                    sp.u_mm = u;
                }
            };
            pruefen(0., f.u[a]);
            pruefen(1., f.u[b]);
            if let Some(linie) = Linie::neu(m, f, k, i) {
                for x in linie.innen(0) {
                    pruefen(x, linie.u(x));
                }
            } else {
                sp.complete = false
            }
        }
        if !sp.maximum_mm.is_finite() || sp.maximum_mm < 0. {
            return Err("Feldextremum nicht endlich.".into());
        }
        raus.push(sp);
    }
    Ok(raus)
}
impl Katalog {
    pub(crate) fn neu(s: &System, m: &Netz, l: &Lauf, run: &str, stop: &AtomicBool) -> R<Self> {
        let mut netze = BTreeMap::<&str, Teilnetz>::new();
        for (i, (a, b, _, _, id)) in m.staebe.iter().enumerate() {
            netze.entry(id).or_default().stab(id, i, *a, *b)
        }
        for (i, (q, _, id)) in m.schalen.iter().enumerate() {
            netze.entry(id).or_default().schale(id, i, q)
        }
        let lager = m
            .lager
            .iter()
            .enumerate()
            .map(|(i, &n)| (n, i))
            .collect::<BTreeMap<_, _>>();
        let teile = s
            .teile
            .iter()
            .map(|t| (t.id.as_str(), t))
            .collect::<BTreeMap<_, _>>();
        let parent = s
            .profile
            .iter()
            .flat_map(|(id, p)| p.ids.iter().map(move |k| (k.as_str(), id)))
            .collect::<BTreeMap<_, _>>();
        let mut members = BTreeMap::new();
        for (id, mut feld) in netze {
            if stop.load(Ordering::Relaxed) {
                return Err("Auswertung der Bauteile abgebrochen.".into());
            }
            let t = teile
                .get(id)
                .ok_or_else(|| format!("{id} · Modellbezug des Bauteils fehlt."))?;
            feld.lager = feld
                .knoten
                .keys()
                .filter_map(|&i| Some((i, *lager.get(&i)?)))
                .collect();
            let elements = feld.schalen.len() + feld.staebe.values().map(Vec::len).sum::<usize>();
            let field_maxima = feldmax(m, l, &feld)?;
            let response = teilwerte(s, m, l, Some(id), feld)?;
            members.insert(
                id.to_owned(),
                Eintrag {
                    elements,
                    response,
                    field_maxima,
                    material: t.material.clone(),
                    storey: t.geschoss.clone(),
                    parent: parent.get(id).copied().cloned(),
                },
            );
        }
        Ok(Self {
            schema: "kionov.member-envelopes/1",
            run: run.into(),
            members,
            design_approved: false,
        })
    }
}
/// Die Kandidaten jeder Größe tragen Einheit und den passenden 3D-Modus.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Art {
    Weg,
    Sehne,
    Stab,
    Schale,
    Ecke,
    Lager,
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct Groesse(Art, usize);
impl Groesse {
    fn groessen() -> impl Iterator<Item = Self> {
        [
            (Art::Weg, UX.len()),
            (Art::Sehne, UX.len()),
            (Art::Stab, STAB.len()),
            (Art::Schale, SCHALEN.len()),
            (Art::Ecke, 7),
            (Art::Lager, REAKTION.len()),
        ]
        .into_iter()
        .flat_map(|(art, n)| (0..n).map(move |j| Self(art, j)))
    }
    fn name(self) -> (&'static str, &'static str, &'static str, Modus) {
        let j = self.1;
        match self.0 {
            Art::Weg => ("Verformung", UX[j], "mm", Modus::U(j)),
            Art::Sehne => ("Stabsehne", UX[j], "mm", Modus::U(j)),
            Art::Stab => (
                "Stab",
                STAB[j],
                if j < 3 { "kN" } else { "kNm" },
                Modus::Stab(j),
            ),
            Art::Schale => (
                "Schale · Mitte",
                SCHALEN[j],
                if matches!(j, 3..=5 | 8) {
                    "kNm/m"
                } else {
                    "kN/m"
                },
                Modus::Schale(j),
            ),
            Art::Ecke => (
                if j < 3 {
                    "Schale · Ecke"
                } else {
                    "Schale · Kantenmitte"
                },
                SCHALEN[[6, 7, 9, 3, 4, 5, 8][j]],
                if j < 3 { "kN/m" } else { "kNm/m" },
                Modus::Schale([6, 7, 10, 3, 4, 5, 8][j]),
            ),
            Art::Lager => (
                "Lagerknoten",
                REAKTION[j],
                if j < 3 { "kN" } else { "kNm" },
                Modus::Reaktion,
            ),
        }
    }
    fn text(self) -> String {
        let (gruppe, n, ein, _) = self.name();
        format!("{gruppe} · {n} [{ein}]")
    }
    fn paar<'a>(self, e: &'a Eintrag, familie: &str) -> Option<&'a Paar> {
        let g = e.response.familien.get(familie)?;
        let b = match self.0 {
            Art::Weg => &g.verschiebung,
            Art::Sehne => &g.sehne,
            Art::Stab => &g.stab,
            Art::Schale => &g.schale,
            Art::Ecke => &g.schalenrand,
            Art::Lager => &g.auflager,
        };
        b.get(self.name().1)
    }
}
#[derive(Default)]
pub(super) struct Liste {
    groesse: Option<Groesse>,
    suche: String,
    offen: bool,
}
impl Liste {
    pub(super) fn zeigen(
        &mut self,
        ui: &mut eframe::egui::Ui,
        e: &crate::arbeit::Ergebnis,
        familie: &str,
    ) -> Option<Sprung> {
        use eframe::egui;
        let kat = &e.teile;
        let mut sprung = None;
        ui.collapsing(format!("Alle {} Bauteile · {}",kat.members.len(),titel(familie)),|ui|{
            let da=|w:Groesse|kat.members.values().any(|q|w.paar(q,familie).is_some());
            let vor=if familie.starts_with("SLS_"){Groesse(Art::Weg,3)}else if da(Groesse(Art::Schale,9)){Groesse(Art::Schale,9)}else{Groesse(Art::Stab,4)};
            let mut j=self.groesse.filter(|&j|da(j)).unwrap_or(vor);
            egui::ComboBox::from_id_salt("liste-groesse").width(ui.available_width().max(80.)).selected_text(j.text()).show_ui(ui,|ui|{
                for x in Groesse::groessen().filter(|&x|da(x)){
                    if ui.selectable_value(&mut j,x,x.text()).clicked(){self.groesse=Some(x)}
                }
            });
            ui.add(egui::TextEdit::singleline(&mut self.suche).hint_text("Geschoss, Material oder Bauteil"));
            ui.checkbox(&mut self.offen,"Nur mit offenen Netzfragen");
            let suche=self.suche.trim().to_lowercase();
            let mut liste=Vec::new();
            for (id,q) in &kat.members {
                let Some(p)=j.paar(q,familie)else{continue};
                let offen=e.vergleich.as_ref().is_none_or(|v|v.ziel.offen_fuer(id));
                if self.offen && !offen {continue}
                if !suche.is_empty() && ![id.as_str(),&q.storey,&q.material,q.parent.as_deref().unwrap_or("")].iter().any(|s|s.to_lowercase().contains(&suche)){continue}
                liste.push((id,q,p,offen,p.max.wert.abs().max(p.min.wert.abs())));
            }
            liste.sort_by(|a,b|b.4.total_cmp(&a.4).then(a.0.cmp(b.0)));
            ui.small(format!("{} Bauteile nach Betrag. Min. und Max. sind getrennte Fälle oder Orte. Klicke einen Wert für die zugehörigen Komponenten im Ausgangsnetz.",liste.len()));
            if j.0==Art::Lager {ui.small("Die Reaktion gehört zum gemeinsamen Knoten. Beim Zusammenzählen jeden Knoten nur einmal berücksichtigen.");}
            if j.0==Art::Ecke {ui.small("Grenzwerte an Dreiecksecken. Der kleinste Betrag an den Ecken schließt kleinere Beträge im Element nicht aus.");}
            if e.vergleich.is_some(){ui.small("Kontrolle zeigt die eigene Extremstelle des zweiten Netzes. Für den ortsfesten Vergleich die Rechenziele öffnen.");}
            let (g,name,ein,modus)=j.name();
            let bez=j.text();
            egui::ScrollArea::vertical().id_salt("bauteile-alle").max_height(380.).show(ui,|ui|{
                for (id,q,p,offen,_) in liste{
                    ui.push_id(id,|ui|{
                        ui.separator();
                        ui.strong(format!("{} · {} · {} Elemente",q.storey,q.material,q.elements));
                        ui.small(id);
                        if let Some(v)=&q.parent{ui.small(format!("PLAN-Bezug {v}"));}
                        if offen{ui.colored_label(crate::design::WARNUNG,"Netzkontrolle offen");}
                        if let Some(v)=&e.vergleich{
                            if let Some(d)=v.ziel.coverage.get(id){ui.small(d.beschreibung());}
                            if let Some(z)=v.ziel.member_families.get(id).and_then(|a|a.get(familie)){
                                ui.collapsing("Prüfgrößen für diesen Kombinationstyp",|ui|{
                                    for (typ,w) in z{
                                        let status=w.limit.map_or_else(||"ohne Grenzwert".into(),|l|format!("Ziel {l:.4} · {} von {} darüber",w.exceeded,w.comparisons));
                                        let text=format!("{typ} · {} · {} · Δ {:.4} {} · {status}",w.case,w.component,w.absolute_difference,w.unit);
                                        if w.exceeded>0{ui.colored_label(crate::design::WARNUNG,text);}else{ui.small(text);}
                                    }
                                });
                            }
                        }
                        let andere=e.vergleich.as_ref().and_then(|v|v.member_envelopes.members.get(id)).and_then(|z|j.paar(z,familie));
                        for (typ,t,neu) in [("Min.",&p.min,andere.map(|v|&v.min)),("Max.",&p.max,andere.map(|v|&v.max))]{
                            ui.horizontal_wrapped(|ui|{
                                ui.label(typ);
                                if super::sicht::knopf(ui,t,&bez,typ,g){
                                    let info=match j.0{Art::Sehne=>" · 3D zeigt die absolute Verformung",Art::Ecke if j.1!=2=>" · Farbfläche zeigt den Wert in Elementmitte",_=>""};
                                    sprung=Some(Sprung{key:kat.run.clone(),wert:t.clone(),modus,j:j.1,bez:format!("{g} · {typ} {name} [{ein}]"),info:format!("{}{info}",t.ort.vektor()),text:format!("{id} · {}",t.ort.stelle())});
                                }
                                ui.small(&t.ort.name);
                            });
                            if let Some(b)=neu{
                                let abstand=norm(minus(b.ort.punkt_m,t.ort.punkt_m));
                                ui.small(format!("Kontrolle {:+.4} {ein} · {} · Δ Ort {:.3} m",b.wert,b.ort.name,abstand))
                                    .on_hover_text(format!("{} · {}",b.ort.stelle(),b.ort.vektor()));
                            }
                        }
                    });
                }
            });
        });
        sprung
    }
}
