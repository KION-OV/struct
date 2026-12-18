//! Explizite Idealisierung einer PLAN-Zeichnungsreferenz als lotrechte Stütze.
//! Nur der Fußpunkt im Grundriss kommt vom Zeichenobjekt.
use crate::{
    bilanz::Rolle,
    plan::{Bauteil, Plan, Pt},
    system::{Körper, R},
};
use eframe::egui::{self, Ui};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Zuordnung {
    pub punkt: Punkt,
    pub annahme: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Punkt {
    Anfang,
    Ende,
    Mitte,
}
impl Punkt {
    fn daten(self, teil: &Bauteil) -> R<(&'static str, &'static str, Pt)> {
        if !teil.laenge().is_finite() || teil.laenge() <= 1e-8 {
            return Err("Die PLAN-Referenz hat keine eindeutige Länge.".into());
        }
        match (self, teil.art.as_str()) {
            (Self::Anfang, "Linie") => Ok(("LINE", "a", teil.a)),
            (Self::Ende, "Linie") => Ok(("LINE", "b", teil.b)),
            (Self::Mitte, "Kreis") => Ok(("CIRCLE", "a", teil.a)),
            _ => Err(
                "Für die Stützenzuordnung einen Linienendpunkt oder Kreismittelpunkt wählen."
                    .into(),
            ),
        }
    }
}
impl Zuordnung {
    fn ort(&self, t: &Körper, p: &Plan) -> R<(&'static str, &'static str, Pt)> {
        let i = p
            .index(&t.id)
            .ok_or("Das PLAN-Objekt fehlt. Zuordnung prüfen oder lösen.")?;
        let teil = &p.teile[i];
        let (art, ende, xy) = self.punkt.daten(teil)?;
        if p.bezug.beispiel || p.pfad.is_none() || p.ebenen.get(teil.geschoss) != Some(&t.geschoss)
        {
            return Err(
                "Diese Stützenreferenz passt nicht zur PLAN-Datei oder zum Geschoss.".into(),
            );
        }
        let [a, b] = t.punkte.ok_or("Fuß- und Kopfpunkt der Stütze ergänzen.")?;
        if t.rolle != Rolle::Tragend
            || t.flaeche
            || t.bogen.is_some()
            || !t.kontur.is_empty()
            || !t.aussparungen.is_empty()
            || !t.loecher.is_empty()
            || t.versatz != Some([0.; 3])
            || t.stahlprofil.is_some()
            || t.kaltprofil.is_some()
            || t.beton_gurt.is_some()
            || t.b <= 0.
            || t.h <= 0.
            || b[2] <= a[2] + 1e-6
            || [a, b].iter().any(|q| {
                q.iter().any(|x| !x.is_finite()) || (q[0] - xy.x).hypot(q[1] - xy.y) > 1e-8
            })
        {
            return Err("Für den bestätigten PLAN-Punkt eine lotrechte, unversetzte Achse mit positivem Rechteckquerschnitt und aufsteigenden Höhen eingeben.".into());
        }
        if !(8..=2048).contains(&self.annahme.trim().chars().count())
            || !self.annahme.chars().any(|x| x.is_alphabetic())
        {
            return Err(
                "Annahme zu Stützenlage, Höhen und Querschnitt nachvollziehbar begründen.".into(),
            );
        }
        Ok((art, ende, xy))
    }
    pub fn pruefen(&self, t: &Körper, p: &Plan) -> R<()> {
        self.ort(t, p)
            .map(|_| ())
            .map_err(|e| format!("{} · {e}", t.id))
    }
    fn bericht(&self, t: &Körper, p: &Plan, run: &str) -> R<Value> {
        let (kind, point, xy) = self.ort(t, p)?;
        Ok(json!({"kind":kind,"point":point,"xyM":[xy.x,xy.y],"assumption":self.annahme,"run":run}))
    }
}

pub fn ergaenzen(bericht: &mut Value, p: &Plan, teile: &[Körper], run: &str) -> R<()> {
    let anker = teile
        .iter()
        .filter_map(|t| t.planpunkt.as_ref().map(|a| (t.id.as_str(), (t, a))))
        .collect::<std::collections::BTreeMap<_, _>>();
    if anker.is_empty() {
        return Ok(());
    }
    for v in bericht["members"]
        .as_array_mut()
        .ok_or("Stützenbericht ohne Bauteile.")?
    {
        if let Some((t, a)) = v["memberId"].as_str().and_then(|id| anker.get(id)) {
            v["planAnchor"] = a.bericht(t, p, run)?;
        }
    }
    Ok(())
}

pub fn eingabe(ui: &mut Ui, p: &Plan, t: &mut Körper) {
    let teil = p.index(&t.id).map(|i| &p.teile[i]);
    let art = teil.map(|v| v.art.as_str()).unwrap_or_default();
    if t.planpunkt.is_none() && (!matches!(art, "Linie" | "Kreis") || p.pfad.is_none()) {
        return;
    }
    let aktiv = t.planpunkt.is_some();
    egui::CollapsingHeader::new("Stütze an einem PLAN-Punkt").default_open(aktiv).id_salt(("planpunkt",&t.id)).show(ui,|ui|{
        ui.label("Die Zeichnung liefert nur die Lage im Grundriss. Höhen, Maße, Material, Lager und Gelenke am Stab eingeben. Die Zuordnung wird mit dem Tragwerk bestätigt.");
        if let Some(q)=teil{
            let mut wahl=None;
            ui.horizontal_wrapped(|ui|{
                for (ort,titel) in [(Punkt::Anfang,"Linienanfang"),(Punkt::Ende,"Linienende"),(Punkt::Mitte,"Kreismittelpunkt")]{
                    if let Ok((_,_,xy))=ort.daten(q){
                        let text=format!("{titel} · {:.3} / {:.3} m",xy.x,xy.y);
                        if ui.selectable_label(t.planpunkt.as_ref().is_some_and(|a|a.punkt==ort),text)
                           .on_hover_text("Beide XY-Koordinaten auf diesen Punkt legen und die beiden Höhen erhalten.").clicked(){wahl=Some((ort,xy))}
                    }
                }
            });
            if let Some((punkt,xy))=wahl {
                if t.flaeche||t.bogen.is_some()||!t.kontur.is_empty()||t.stahlprofil.is_some() || t.kaltprofil.is_some() || t.beton_gurt.is_some(){
                    ui.colored_label(ui.visuals().warn_fg_color,"Zuerst eine gerade Rechteckachse wählen.");
                }else{
                    let [z0,z1]=t.punkte.map(|ab|[ab[0][2],ab[1][2]]).unwrap_or_default();
                    t.punkte=Some([[xy.x,xy.y,z0],[xy.x,xy.y,z1]]);
                    t.rolle=Rolle::Tragend;
                    t.gesperrt=true;
                    t.geschoss=p.ebenen[q.geschoss].clone();
                    let annahme=t.planpunkt.take().filter(|a|a.punkt==punkt).map(|a|a.annahme).unwrap_or_default();
                    t.planpunkt=Some(Zuordnung{punkt,annahme});
                }
            }
        }
        if let Some(a)=&mut t.planpunkt{
            ui.label("Begründung für Lage, Höhen und Querschnitt");
            ui.add(egui::TextEdit::multiline(&mut a.annahme).desired_rows(2).desired_width(ui.available_width()));
        }
        if let Some(a)=&t.planpunkt{
            if let Err(e)=a.pruefen(t,p){ui.colored_label(ui.visuals().warn_fg_color,e);}
            if ui.button("Punktbezug lösen und Achse behalten").clicked(){t.planpunkt=None}
        }
    });
}
