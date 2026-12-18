//! Gerichtete Linienlager an geraden Schalenrändern. Einheiten kN und m.
//! Federn werden über die halben angrenzenden Randsegmentlängen auf die
//! Translationen des echten FEM-Netzes konzentriert. Keine Rotationsfedern.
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

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Linie {
    pub name: String,
    pub id: String,
    pub a: Punkt,
    pub b: Punkt,
    pub fix: [bool; 3],
    pub feder: [f64; 3],
    pub beleg: String,
}
#[derive(Clone, Debug, Serialize)]
struct Knoten {
    node: usize,
    station_m: f64,
    einfluss_m: f64,
    feder_kn_m: [f64; 3],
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
    fn pruefen(&self, s: &System) -> R<()> {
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
        if !t.flaeche || t.rolle != Rolle::Tragend || t.gesperrt || t.bogen.is_some() {
            return Err(
                "Linienlager auf einen geraden Rand einer tragenden ebenen Schale legen.".into(),
            );
        }
        if !(0..3).any(|j| self.fix[j] || self.feder[j] > 0.)
            || self
                .feder
                .iter()
                .enumerate()
                .any(|(j, &k)| !k.is_finite() || k < 0. || k > 0. && self.fix[j])
        {
            return Err("Mindestens eine Translation fixieren oder elastisch lagern. Je Achse eine eindeutige Vorgabe, Feder in kN/m².".into());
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
                for r in 0..3 {
                    if (self.fix[r] || self.feder[r] > 0.) && !belegt.insert(([i, j], r)) {
                        return Err(format!(
                            "Überlappende Linienlager an Kante K{i} bis K{j} in {}.",
                            ["X", "Y", "Z"][r]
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
            if k.feder_kn_m.iter().any(|x| !x.is_finite()) {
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
            for j in 0..3 {
                if !l.fix[j] && l.feder[j] == 0. {
                    continue;
                }
                let a = grad.entry((k.node, j)).or_default();
                if !a.eigentuemer.is_empty() && a.fix != l.fix[j] {
                    return Err(format!(
                        "{} · Feder und Fixierung treffen an K{} in {} zusammen.",
                        l.name,
                        k.node,
                        ["X", "Y", "Z"][j]
                    ));
                }
                // Ein Eckknoten hat nur eine Fixierung. Federbeiträge
                // benachbarter, nicht überlappender Längen sind additiv.
                a.fix = l.fix[j];
                a.k += k.feder_kn_m[j];
                if !a.k.is_finite() {
                    return Err("Summenfeder ist nicht endlich.".into());
                }
                a.eigentuemer.push(index);
                a.federn.push(k.feder_kn_m[j]);
            }
        }
        reihen.push(r);
    }
    Ok(Zuordnung { reihen, grad })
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
                ["X", "Y", "Z"][j]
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
#[derive(Serialize)]
struct Reaktionen {
    fall: String,
    kraft_kn: Punkt,
    moment_um_null_knm: Punkt,
    anteile_kn: Vec<Punkt>,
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
            if !a.fix {
                let feder = -a.k * f.u[i][j] * 0.001;
                if !feder.is_finite() || (feder - wert).abs() > 1e-5 * (1. + wert.abs()) {
                    return Err(format!(
                        "K{i} · Federkraft und Knotenreaktion widersprechen sich."
                    ));
                }
                for (&k, &fed) in a.eigentuemer.iter().zip(&a.federn) {
                    r.anteile_kn[k][j] += -fed * f.u[i][j] * 0.001;
                }
            } else if let &[k] = a.eigentuemer.as_slice() {
                r.anteile_kn[k][j] += wert;
            } else {
                r.gemeinsam_gehalten.push((i, j, wert));
            }
            let mut kraft = [0.; 3];
            kraft[j] = wert;
            let moment = crate::system::kreuz(m.punkte[i], kraft);
            r.kraft_kn[j] += wert;
            for (v, w) in r.moment_um_null_knm.iter_mut().zip(moment) {
                *v += w;
            }
        }
        Ok(r)
    }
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
            json!({
                "node":i,"axis":j,"lineIndices":a.eigentuemer,"fixed":a.fix,"stiffnessKNM":a.k
            })
        })
        .collect::<Vec<_>>();
    let ergebnis = m
        .faelle
        .iter()
        .zip(&l.faelle)
        .map(|(name, f)| z.reaktionen(m, f, name))
        .collect::<R<Vec<_>>>()?;
    Ok(
        json!({"schema":"kionov.line-supports/1","run":run,"input":s.linienlager,"lines":z.reihen,
        "groups":gruppen,"cases":ergebnis,"designApproved":false,
        "axes":"Globales XYZ, 0 bis 2. Knoten und Linien ab 0. Kräfte in kN, Momente um den globalen Ursprung in kNm.",
        "method":"Knotenfeder = verteilte Steifigkeit in kN/m² mal halbe Längen der angrenzenden Segmente. Eindeutige Linienanteile und separat geführte gemeinsame Fixierungen ergeben zusammen die Reaktion. Bei gemeinsam_gehalten gelten Knoten, Achse, Kraft."}),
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
        ui.small("Den geraden Außen- oder Öffnungsrand ganz oder teilweise lagern. Je globaler Translation ist eine Fixierung oder eine verteilte Feder möglich. Den gleichen Freiheitsgrad am Punktlager frei lassen.");
        let teile=s.teile.iter().filter(|t|t.rolle==Rolle::Tragend&&t.flaeche&&t.bogen.is_none()&&!t.gesperrt).collect::<Vec<_>>();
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
                for (a,k)in z.reihen.iter().zip(r.anteile_kn){
                    ui.collapsing(format!("{} · {:.3} m · {k:+.4?} kN",a.name,a.laenge_m),|ui|{
                        for n in &a.knoten{
                            ui.small(format!("K{} · s {:.3} m · Einfluss {:.3} m · Federn {:.3?} kN/m",n.node,n.station_m,n.einfluss_m,n.feder_kn_m));
                        }
                    });
                }
                if !r.gemeinsam_gehalten.is_empty(){
                    ui.small("Gemeinsam fixierte Ecken werden einmal zusätzlich zu den einzelnen Linienanteilen gezählt.");
                    for (i,j,w)in r.gemeinsam_gehalten{ui.label(format!("K{i} · {} · {w:+.4} kN",["X","Y","Z"][j]));}
                }
            }
            Err(e)=>{ui.colored_label(ui.visuals().error_fg_color,e);}
        }
    });
}
