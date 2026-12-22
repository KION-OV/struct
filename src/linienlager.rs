//! Gerichtete Linienlager an geraden Schalenrändern. Einheiten kN und m.
//! Federsteifigkeiten für Wege und Drehungen werden über die halben
//! angrenzenden Segmentlängen den echten FE-Knoten zugeordnet.
use crate::{
    bilanz::Rolle,
    fem::{norm, Fall, Lauf, Netz, Punkt},
    polygon::{dot, ringe},
    system::{minus, System, R},
};
use eframe::egui::{self, Ui};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

#[cfg(test)]
mod proben;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Linie {
    pub name: String,
    pub id: String,
    pub a: Punkt,
    pub b: Punkt,
    pub fix: [bool; 3],
    pub feder: [f64; 3],
    #[serde(default, skip_serializing_if = "Drehung::frei")]
    pub drehung: Drehung,
    pub beleg: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Drehung {
    pub fix: [bool; 3],
    /// Steifigkeit pro Meter Lagerlänge, kNm/(rad·m).
    pub feder: [f64; 3],
}
const ACHSEN: [&str; 6] = ["X", "Y", "Z", "φx", "φy", "φz"];
impl Drehung {
    pub(crate) fn frei(&self) -> bool {
        self.fix == [false; 3] && self.feder == [0.; 3]
    }

    pub(crate) fn eingabe(&mut self, ui: &mut Ui) {
        let titel = if self.frei() {
            "Drehungen · frei"
        } else {
            "Drehungen · Randmomente"
        };
        ui.collapsing(titel,|ui|{
            ui.small("Globale Drehachsen in der Schalenebene oder alle drei fest. Keine einzelne Feder um die Flächennormale. Drehsteifigkeit je m Randlänge.");
            ui.horizontal_wrapped(|ui|{
                if ui.button("Alle Drehungen fest").clicked(){
                    self.fix=[true;3];self.feder=[0.;3];
                }
                if ui.button("Alle Drehungen frei").clicked(){*self=Default::default();}
            });
            for j in 0..3 {
                ui.horizontal_wrapped(|ui|{
                    if ui.checkbox(&mut self.fix[j],format!("{} fest",ACHSEN[j+3])).changed() && self.fix[j]{
                        self.feder[j]=0.;
                    }
                    ui.add_enabled(!self.fix[j],egui::DragValue::new(&mut self.feder[j]).speed(5.).max_decimals(6).suffix(" kNm/(rad·m)"));
                });
            }
        });
    }
}
#[derive(Clone, Debug, Serialize)]
struct Knoten {
    node: usize,
    station_m: f64,
    einfluss_m: f64,
    feder_kn_m: [f64; 3],
    drehfeder_knm_rad: [f64; 3],
}
#[derive(Serialize)]
struct Reihe {
    name: String,
    #[serde(rename = "memberId")]
    id: String,
    laenge_m: f64,
    knoten: Vec<Knoten>,
}
#[derive(Default)]
struct Anteil {
    fix: bool,
    k: f64,
    eigentuemer: Vec<usize>,
    federn: Vec<f64>,
}
struct Zuordnung {
    reihen: Vec<Reihe>,
    grad: BTreeMap<(usize, usize), Anteil>,
}
const EPS: f64 = 1e-7;
fn gleich(a: f64, b: f64) -> bool {
    (a - b).abs() <= EPS * (1. + a.abs().max(b.abs()))
}
impl Linie {
    pub(crate) fn gehalten(&self, j: usize) -> bool {
        if j < 3 {
            self.fix[j]
        } else {
            self.drehung.fix[j - 3]
        }
    }
    pub(crate) fn steifigkeit(&self, j: usize) -> f64 {
        if j < 3 {
            self.feder[j]
        } else {
            self.drehung.feder[j - 3]
        }
    }
    pub(crate) fn belegt(&self, j: usize) -> bool {
        self.gehalten(j) || self.steifigkeit(j) > 0.
    }
    pub(crate) fn pruefen(&self, s: &System) -> R<()> {
        if self.name.trim().is_empty()
            || self.id.trim().is_empty()
            || self.beleg.trim().len() < 5
            || self
                .a
                .iter()
                .chain(self.b.iter())
                .any(|x| !x.is_finite() || x.abs() > 1e6)
            || norm(minus(self.b, self.a)) < 1e-5
        {
            return Err("Eindeutiger Name, Bauteil, zwei getrennte Punkte in m und Beleg für die Lagerung erforderlich.".into());
        }
        let t = s
            .teile
            .iter()
            .find(|t| t.id == self.id)
            .ok_or("Das Last abtragende Bauteil fehlt.")?;
        // „Für den KI-Agenten sperren“ betrifft die automatische Bearbeitung. Manuell
        // zugeordnete gerade Ränder bleiben Teil der regulären Netzprüfung.
        if !t.flaeche || t.rolle != Rolle::Tragend || t.bogen.is_some() {
            return Err(
                "Linienlager auf einen geraden Rand einer tragenden ebenen Schale legen.".into(),
            );
        }
        if !(0..6).any(|j| self.belegt(j))
            || (0..6).any(|j| {
                let k = self.steifigkeit(j);
                !k.is_finite() || k < 0. || k > 0. && self.gehalten(j)
            })
        {
            return Err("Mindestens einen Weg oder eine Drehung halten. Pro Richtung entweder fest oder positive Feder je m Lagerlänge.".into());
        }
        if !self.drehung.frei() && self.drehung.fix != [true; 3] {
            let ringe = ringe(t)?;
            let r = ringe
                .first()
                .filter(|v| v.len() >= 3)
                .ok_or("Schalenebene fehlt.")?;
            let v = minus(r[1], r[0]);
            let a = r
                .iter()
                .skip(2)
                .map(|p| crate::system::kreuz(v, minus(*p, r[0])))
                .max_by(|a, b| norm(*a).total_cmp(&norm(*b)))
                .ok_or("Schalenebene fehlt.")?;
            let l = norm(a);
            if l <= 1e-14 || !l.is_finite() {
                return Err("Entartete Schalenebene.".into());
            }
            for j in 0..3 {
                if self.belegt(3 + j) && a[j].abs() > 1e-10 * l {
                    return Err(format!("{} liegt nicht in der Schalenebene. Keine unbestimmte Bohrrotation halten. Tangentiale globale Achse wählen oder bei räumlich starrem Anschluss alle Drehungen fixieren.",ACHSEN[j+3]));
                }
            }
        }
        Ok(())
    }
    fn reihe(
        &self,
        m: &Netz,
        kanten: &BTreeMap<[usize; 2], usize>,
        belegt: &mut BTreeSet<([usize; 2], usize)>,
    ) -> R<Reihe> {
        let d = minus(self.b, self.a);
        let len = norm(d);
        let e = d.map(|u| u / len);
        let ort = |i| {
            let p = minus(m.punkte[i], self.a);
            let u = dot(p, e);
            (u >= -EPS && u <= len + EPS && norm(minus(p, e.map(|x| x * u))) <= EPS).then_some(u)
        };
        let mut seg = vec![];
        for (&[i, j], &n) in kanten {
            if n != 1 {
                continue;
            }
            if let (Some(u), Some(v)) = (ort(i), ort(j)) {
                for r in 0..6 {
                    if self.belegt(r) && !belegt.insert(([i, j], r)) {
                        return Err(format!(
                            "Überlappende Linienlager an Kante K{i} bis K{j} in {}.",
                            ACHSEN[r]
                        ));
                    }
                }
                seg.push(if u < v { (u, v, i, j) } else { (v, u, j, i) });
            }
        }
        seg.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut knoten = Vec::<Knoten>::new();
        let punkt = |id, x| Knoten {
            node: id,
            station_m: x,
            einfluss_m: 0.,
            feder_kn_m: [0.; 3],
            drehfeder_knm_rad: [0.; 3],
        };
        for (u, v, i, j) in seg {
            if knoten.is_empty() {
                knoten.push(punkt(i, u));
            }
            let k = knoten.last_mut().unwrap();
            if k.node != i || !gleich(k.station_m, u) || v <= u {
                return Err(
                    "Unterbrochener, überlappender oder unvollständiger Schalenrand.".into(),
                );
            }
            k.einfluss_m += (v - u) * 0.5;
            let mut k = punkt(j, v);
            k.einfluss_m = (v - u) * 0.5;
            knoten.push(k);
        }
        if knoten.len() < 2
            || knoten[0].station_m.abs() > EPS
            || (knoten.last().unwrap().station_m - len).abs() > EPS
            || !gleich(knoten.iter().map(|t| t.einfluss_m).sum(), len)
        {
            return Err("A bis B muss lückenlos auf einer geraden Außenkante oder Öffnungskante der zugeordneten Schale verlaufen.".into());
        }
        for k in &mut knoten {
            k.feder_kn_m = self.feder.map(|v| v * k.einfluss_m);
            k.drehfeder_knm_rad = self.drehung.feder.map(|v| v * k.einfluss_m);
            if k.feder_kn_m
                .iter()
                .chain(&k.drehfeder_knm_rad)
                .any(|x| !x.is_finite())
            {
                return Err("Abgeleitete Knotenfeder ist nicht endlich.".into());
            }
        }
        Ok(Reihe {
            name: self.name.clone(),
            id: self.id.clone(),
            laenge_m: len,
            knoten,
        })
    }
}
pub(crate) fn anker(s: &System, anker: &mut Vec<Punkt>) -> R<()> {
    if s.linienlager.len() > 3000 {
        return Err("Mehr als 3000 Linienlager im System.".into());
    }
    let mut namen = BTreeSet::new();
    for (i, l) in s.linienlager.iter().enumerate() {
        l.pruefen(s)
            .map_err(|e| format!("Linienlager {} · {e}", i + 1))?;
        if !namen.insert(l.name.trim()) {
            return Err(format!(
                "{} · Name des Linienlagers doppelt vergeben.",
                l.name
            ));
        }
        anker.extend([l.a, l.b]);
    }
    Ok(())
}
fn zuordnen(s: &System, m: &Netz) -> R<Zuordnung> {
    let mut map: BTreeMap<&str, BTreeMap<[usize; 2], usize>> = s
        .linienlager
        .iter()
        .map(|l| (l.id.as_str(), BTreeMap::new()))
        .collect();
    for (q, _, id) in &m.schalen {
        let Some(kanten) = map.get_mut(id.as_str()) else {
            continue;
        };
        if q.len() != 3 {
            return Err(format!(
                "{id} · Ebenes Dreiecksnetz für Linienlager erforderlich."
            ));
        }
        for (&i, &j) in q.iter().zip(q.iter().cycle().skip(1)) {
            *kanten.entry([i.min(j), i.max(j)]).or_insert(0) += 1;
        }
    }
    let mut reihen = vec![];
    let mut grad = BTreeMap::<(usize, usize), Anteil>::new();
    let mut belegt = BTreeSet::new();
    for (index, l) in s.linienlager.iter().enumerate() {
        let r = l
            .reihe(m, &map[l.id.as_str()], &mut belegt)
            .map_err(|e| format!("{} · {e}", l.name))?;
        for k in &r.knoten {
            for j in 0..6 {
                if !l.belegt(j) {
                    continue;
                }
                let a = grad.entry((k.node, j)).or_default();
                if !a.eigentuemer.is_empty() && a.fix != l.gehalten(j) {
                    return Err(format!(
                        "{} · Feder und Fixierung treffen an K{} in {} zusammen.",
                        l.name, k.node, ACHSEN[j]
                    ));
                }
                // Ein Eckknoten hat nur eine Fixierung. Federbeiträge
                // benachbarter, nicht überlappender Längen sind additiv.
                a.fix = l.gehalten(j);
                let fed = l.steifigkeit(j) * k.einfluss_m;
                a.k += fed;
                if !a.k.is_finite() {
                    return Err("Summenfeder ist nicht endlich.".into());
                }
                a.eigentuemer.push(index);
                a.federn.push(fed);
            }
        }
        reihen.push(r);
    }
    Ok(Zuordnung { reihen, grad })
}
/// Tatsächlich gelagerte Netzkanten, unabhängig vom Verlauf am Nachbarrand.
/// Translationen und Rotationen bleiben getrennt. Eine rein rotatorische
/// Bindung liefert keine äußere Transversalkraft.
pub(crate) fn spuren(s: &System, m: &Netz) -> R<BTreeMap<[usize; 2], [bool; 6]>> {
    let mut aus = BTreeMap::<[usize; 2], [bool; 6]>::new();
    if s.linienlager.is_empty() {
        return Ok(aus);
    }
    for (r, l) in zuordnen(s, m)?.reihen.iter().zip(&s.linienlager) {
        for w in r.knoten.windows(2) {
            let mut k = [w[0].node, w[1].node];
            k.sort_unstable();
            let p = aus.entry(k).or_default();
            for (j, a) in p.iter_mut().enumerate() {
                *a |= l.belegt(j);
            }
        }
    }
    Ok(aus)
}

pub(crate) fn einsetzen(s: &System, m: &mut Netz) -> R<()> {
    if s.linienlager.is_empty() {
        return Ok(());
    }
    let z = zuordnen(s, m)?;
    for &(i, j) in z.grad.keys() {
        if m.fix.get(&i).is_some_and(|x| x[j])
            || m.federn.get(&i).is_some_and(|x| x[j] != 0.)
            || m.kontakt.contains_key(&(i, j))
        {
            return Err(format!(
                "K{i} · Punkt- und Linienlager belegen beide die Richtung {}.",
                ACHSEN[j]
            ));
        }
    }
    for ((i, j), a) in z.grad {
        m.lager.insert(i);
        m.fix.entry(i).or_default()[j] = a.fix;
        m.federn.entry(i).or_default()[j] = a.k;
    }
    Ok(())
}

/// (Knoten, Freiheitsgrad, beteiligte Linien, Anteil an der Reaktion).
/// Nur additive Federn haben ein eindeutiges Teilungsverhältnis.
/// Eine mehrfach fixierte Ecke bleibt gemeinsam ausgewiesen.
pub(crate) fn reaktionsanteile(s: &System, m: &Netz) -> R<Vec<(usize, usize, Vec<usize>, f64)>> {
    let mut aus = Vec::new();
    if s.linienlager.is_empty() {
        return Ok(aus);
    }
    for ((i, j), a) in zuordnen(s, m)?.grad {
        if m.fix.get(&i).is_none_or(|x| x[j] != a.fix)
            || m.federn.get(&i).is_none_or(|x| !gleich(x[j], a.k))
        {
            return Err(format!(
                "Linienlager an K{i} stimmt mit der Rechengeometrie nicht überein."
            ));
        }
        if a.fix {
            aus.push((i, j, a.eigentuemer, 1.));
        } else {
            for (linie, steifigkeit) in a.eigentuemer.into_iter().zip(a.federn) {
                aus.push((i, j, vec![linie], steifigkeit / a.k));
            }
        }
    }
    Ok(aus)
}
#[derive(Serialize)]
struct Reaktionen {
    fall: String,
    kraft_kn: Punkt,
    moment_um_null_knm: Punkt,
    anteile_kn: Vec<Punkt>,
    drehanteile_knm: Vec<Punkt>,
    moment_je_linie_um_null_knm: Vec<Punkt>,
    gemeinsam_gehalten: Vec<(usize, usize, f64)>,
}
impl Zuordnung {
    fn reaktionen(&self, m: &Netz, f: &Fall, name: &str) -> R<Reaktionen> {
        if f.lager.len() != m.lager.len() || f.u.len() != m.punkte.len() {
            return Err("Reaktionen oder Verschiebungen der Linienlager fehlen.".into());
        }
        let lager: BTreeMap<_, _> = m.lager.iter().copied().zip(&f.lager).collect();
        let mut r = Reaktionen {
            fall: name.into(),
            kraft_kn: [0.; 3],
            moment_um_null_knm: [0.; 3],
            anteile_kn: vec![[0.; 3]; self.reihen.len()],
            drehanteile_knm: vec![[0.; 3]; self.reihen.len()],
            moment_je_linie_um_null_knm: vec![[0.; 3]; self.reihen.len()],
            gemeinsam_gehalten: vec![],
        };
        for (&(i, j), a) in &self.grad {
            let wert = lager.get(&i).ok_or("Linienlager fehlt im Ergebnis.")?[j];
            if !wert.is_finite()
                || m.fix.get(&i).is_none_or(|t| t[j] != a.fix)
                || m.federn.get(&i).is_none_or(|t| !gleich(t[j], a.k))
            {
                return Err(format!(
                    "K{i} · Linienlager weicht von der Systemeingabe ab."
                ));
            }
            let moment = |q: f64| {
                let mut v = [0.; 3];
                v[j % 3] = q;
                if j >= 3 {
                    v
                } else {
                    crate::system::kreuz(m.punkte[i], v)
                }
            };
            let mut add = |k: usize, q: f64| {
                if j < 3 {
                    r.anteile_kn[k][j] += q;
                } else {
                    r.drehanteile_knm[k][j - 3] += q;
                }
                for (e, m) in r.moment_je_linie_um_null_knm[k].iter_mut().zip(moment(q)) {
                    *e += m;
                }
            };
            if !a.fix {
                let weg = if j < 3 {
                    f.u[i][j] * 0.001
                } else {
                    f.drehung.get(i).ok_or("Verdrehung der Lagerlinie fehlt.")?[j - 3]
                };
                let feder = -a.k * weg;
                if !feder.is_finite() || (feder - wert).abs() > 1e-5 * (1. + wert.abs()) {
                    return Err(format!(
                        "K{i} · Federkraft und Knotenreaktion widersprechen sich."
                    ));
                }
                for (&k, &fed) in a.eigentuemer.iter().zip(&a.federn) {
                    add(k, -fed * weg);
                }
            } else if let &[k] = a.eigentuemer.as_slice() {
                add(k, wert);
            } else {
                r.gemeinsam_gehalten.push((i, j, wert));
            }
            if j < 3 {
                r.kraft_kn[j] += wert;
            }
            for (v, w) in r.moment_um_null_knm.iter_mut().zip(moment(wert)) {
                *v += w;
            }
        }
        Ok(r)
    }
}
/// Eindeutige Linienanteile und separat geführte gemeinsame Fixierungen
/// aus derselben Zuordnung und Federkontrolle wie im Prüfbericht.
pub(crate) struct Bildlinie {
    pub id: String,
    pub name: String,
    pub knoten: Vec<usize>,
    pub r: Punkt,
    pub drehmoment: Punkt,
    pub um_null: Punkt,
}
pub(crate) fn bild(
    s: &System,
    m: &Netz,
    f: &Fall,
) -> R<(Vec<Bildlinie>, Vec<(usize, usize, f64)>)> {
    let z = zuordnen(s, m)?;
    let r = z.reaktionen(m, f, "")?;
    let linien = z
        .reihen
        .into_iter()
        .zip(r.anteile_kn)
        .enumerate()
        .map(|(i, (a, kraft))| Bildlinie {
            id: a.id,
            name: a.name,
            knoten: a.knoten.into_iter().map(|n| n.node).collect(),
            r: kraft,
            drehmoment: r.drehanteile_knm[i],
            um_null: r.moment_je_linie_um_null_knm[i],
        })
        .collect();
    Ok((linien, r.gemeinsam_gehalten))
}

pub(crate) fn ausgabe(s: &System, m: &Netz, l: &Lauf, run: &str) -> R<Value> {
    let z = zuordnen(s, m)?;
    if m.faelle.len() != l.faelle.len() {
        return Err("Linienlager · Lastfallzuordnung fehlt.".into());
    }
    let gruppen = z
        .grad
        .iter()
        .map(|(&(i, j), a)| {
            let mut v = json!({"node":i,"axis":j,"lineIndices":a.eigentuemer,"fixed":a.fix});
            v[if j < 3 {
                "stiffnessKNM"
            } else {
                "stiffnessKnmRad"
            }] = json!(a.k);
            v
        })
        .collect::<Vec<_>>();
    let ergebnis = m
        .faelle
        .iter()
        .zip(&l.faelle)
        .map(|(name, f)| z.reaktionen(m, f, name))
        .collect::<R<Vec<_>>>()?;
    let schema = if s.linienlager.iter().any(|l| !l.drehung.frei()) {
        "kionov.line-supports/2"
    } else {
        "kionov.line-supports/1"
    };
    Ok(
        json!({"schema":schema,"run":run,"input":s.linienlager,"lines":z.reihen,
        "groups":gruppen,"cases":ergebnis,"designApproved":false,
        "axes":"Globales XYZ, 0 bis 2 Wege, 3 bis 5 Drehungen. Knoten und Linien ab 0. Kräfte in kN, Momente in kNm.",
        "method":"Knotenfeder aus verteilter Steifigkeit je m Länge mal halbe Längen der angrenzenden Segmente. drehanteile_knm enthält nur Reaktionsmomente. moment_je_linie_um_null_knm enthält auch den Hebelarm der Kräfte. Gemeinsame Fixierungen sind einmal im Gesamtergebnis und separat mit Knoten, Achse und Kraft oder Moment ausgewiesen."}),
    )
}

fn punkt(ui: &mut Ui, name: &str, x: &mut Punkt) {
    ui.horizontal_wrapped(|ui| {
        ui.label(name);
        for (v, j) in x.iter_mut().zip(["X", "Y", "Z"]) {
            ui.add(
                egui::DragValue::new(v)
                    .speed(0.01)
                    .max_decimals(8)
                    .prefix(format!("{j} "))
                    .suffix(" m"),
            );
        }
    });
}
pub(crate) fn zeigen(ui: &mut Ui, s: &mut System) {
    ui.collapsing(format!("Linienlager an Schalenrändern · {}",s.linienlager.len()),|ui|{
        ui.small("Am geraden Außen- oder Öffnungsrand lassen sich Wege und Drehungen global fixieren oder elastisch lagern. Die Federwerte gelten je Meter. Am Punktlager dieselbe Richtung frei lassen.");
        let teile=s.teile.iter().filter(|t|t.rolle==Rolle::Tragend&&t.flaeche&&t.bogen.is_none()).collect::<Vec<_>>();
        let mut weg=None;
        for (index,l)in s.linienlager.iter_mut().enumerate(){
            ui.push_id(("linienlager",index),|ui|{
                ui.horizontal_wrapped(|ui|{
                    ui.strong(format!("L{}",index+1));
                    ui.text_edit_singleline(&mut l.name);
                    egui::ComboBox::from_id_salt("zuordnung").selected_text(if l.id.is_empty(){"Schale wählen"}else{&l.id}).show_ui(ui,|ui|{
                        for t in &teile{
                            if ui.selectable_value(&mut l.id,t.id.clone(),&t.id).changed(){l.a=[0.;3];l.b=[0.;3];}
                        }
                    });
                });
                if let Some(t)=teile.iter().find(|t|t.id==l.id){
                    if let Ok(r)=ringe(t){
                        egui::ComboBox::from_id_salt("kante").selected_text("Endpunkte vom Schalenrand übernehmen").show_ui(ui,|ui|{
                            for (i,p)in r.iter().enumerate(){
                                for (j,(&a,&b)) in p.iter().zip(p.iter().cycle().skip(1)).enumerate(){
                                    let rand=if i==0{"Außenrand".into()}else{format!("Öffnung {i}")};
                                    if ui.selectable_label(a==l.a&&b==l.b,format!("{rand} · Kante {} · {:.3} m · {:?} bis {:?}",j+1,norm(minus(b,a)),a,b)).clicked(){l.a=a;l.b=b;}
                                }
                            }
                        });
                    }
                }
                punkt(ui,"A",&mut l.a);
                punkt(ui,"B",&mut l.b);
                ui.small(format!("Länge {:.4} m · Globale Achsen",norm(minus(l.a,l.b))));
                for j in 0..3{
                    ui.horizontal_wrapped(|ui|{
                        ui.strong(["X","Y","Z"][j]);
                        if ui.checkbox(&mut l.fix[j],"fest").changed()&&l.fix[j]{l.feder[j]=0.;}
                        ui.add_enabled(!l.fix[j],egui::DragValue::new(&mut l.feder[j]).speed(5.).max_decimals(5).prefix("Feder ").suffix(" kN/m²"));
                    });
                }
                l.drehung.eingabe(ui);
                ui.label("Lastabtrag und Beleg für Lagerung oder Federsteifigkeit");
                ui.add(egui::TextEdit::singleline(&mut l.beleg).desired_width(ui.available_width()));
                if ui.button("Linienlager entfernen").clicked(){weg=Some(index);}
                ui.separator();
            });
        }
        if let Some(i)=weg{s.linienlager.remove(i);}
        if ui.button("Linienlager hinzufügen").clicked(){
            let nummer=(1..).find(|i|!s.linienlager.iter().any(|l|l.name==format!("L{i}"))).unwrap();
            let id=if teile.len()==1{teile[0].id.clone()}else{String::new()};
            s.linienlager.push(Linie{name:format!("L{nummer}"),id,..Default::default()});
        }
    });
}
pub(crate) fn ergebnis(ui: &mut Ui, s: &System, m: &Netz, f: &Fall) {
    if s.linienlager.is_empty() {
        return;
    }
    ui.collapsing("Linienlager und anteilige Knotenkräfte",|ui|{
        let z=zuordnen(s,m).and_then(|z|z.reaktionen(m,f,"").map(|r|(z,r)));
        match z{
            Ok((z,r))=>{
                ui.label(format!("Gesamt XYZ {:+.4?} kN · Moment um Null {:+.4?} kNm",r.kraft_kn,r.moment_um_null_knm));
                for (i,(a,k))in z.reihen.iter().zip(r.anteile_kn).enumerate(){
                    ui.collapsing(format!("{} · {:.3} m · {k:+.4?} kN",a.name,a.laenge_m),|ui|{
                        ui.label(format!("Reines Drehmoment {:+.4?} kNm · mit Hebelarm um Null {:+.4?} kNm",r.drehanteile_knm[i], r.moment_je_linie_um_null_knm[i]));
                        for n in &a.knoten{
                            ui.small(format!("K{} · s {:.3} m · Einfluss {:.3} m · Federn {:.3?} kN/m · Drehfedern {:.3?} kNm/rad",n.node,n.station_m,n.einfluss_m,n.feder_kn_m,n.drehfeder_knm_rad));
                        }
                    });
                }
                if !r.gemeinsam_gehalten.is_empty(){
                    ui.small("Gemeinsam fixierte Ecken werden einmal zusätzlich zu den einzelnen Linienanteilen gezählt.");
                    for (i,j,w)in r.gemeinsam_gehalten{ui.label(format!("K{i} · {} · {w:+.4} {}",ACHSEN[j],if j<3 {"kN"}else{"kNm"}));}
                }
            }
            Err(e)=>{ui.colored_label(ui.visuals().error_fg_color,e);}
        }
    });
}
