//! Stufenweise Verfeinerung markierter Schalen im gemeinsamen Gebäudenetz.
//! Auch auf der Gegenseite jedes Anschlusses wird die Kante geteilt. Die
//! Selbstlast, Bettung, Einwirkungen und Stabteilung folgen erst anschließend.
use super::*;
use crate::{
    bauwerkslauf::schnitte::{self, raum::Raum},
    bilanz::Rolle,
    polygon::{dot, Rand},
    system::{plus, R},
};
use serde::Deserialize;
use std::collections::BTreeSet;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Bereich {
    /// Für einen Anschlussraum dessen eindeutiger Name, sonst die Schalen-ID.
    pub id: String,
    /// Alle Schalen im aktuellen, orientierten Kasten. Optionaler Abstand
    /// in Metern über jede der sechs Seiten. Null bedeutet exakt die Box.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raumzugabe_m: Option<f64>,
    /// Ab dieser einsbasierten Stufe nur Dreiecke beidseits der sechs
    /// tatsächlichen Schnittflächen, frühere Teilungen samt Zugabe bleiben.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nur_rand_ab: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kreis: Option<Kreis>,
    pub stufen: u8,
    pub zusaetzlich: u8,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Kreis {
    pub mitte: Punkt,
    pub radius_m: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ende: Option<Punkt>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub raeumlich: bool,
}
impl Kreis {
    pub(crate) fn gebiet(&self) -> &'static str {
        match (self.ende.is_some(), self.raeumlich) {
            (true, true) => "entlang der Strecke in allen Schalen",
            (true, false) => "entlang der Strecke in dieser Schale",
            (false, true) => "in der Kugel über alle Schalen",
            (false, false) => "im Kreis",
        }
    }
}
pub(crate) fn eingabe(ui: &mut egui::Ui, s: &mut System, wahl: Option<&str>) {
    let titel = if s.verdichtung.is_empty() {
        "Lokal verdichten".into()
    } else {
        format!("Lokal verdichten · {} Bereiche", s.verdichtung.len())
    };
    ui.collapsing(titel,|ui|{
        ui.small("Jede Stufe halbiert die Kanten der gewählten Dreiecke. Öffnungen bleiben frei. Die Nachbarn erhalten gemeinsame Knoten. Überlappungen zählen nur einmal je Stufe.");
        let teile=s.teile.iter().filter(|t|t.rolle==Rolle::Tragend&&t.flaeche).collect::<Vec<_>>();
        let aktuell=teile.iter().find(|t|Some(t.id.as_str())==wahl).copied();
        let raeume:Vec<_>=s.schnitte.iter().flat_map(|p| &p.ebenen).filter(|e|e.kasten.is_some()).collect();
        if !raeume.is_empty() {
            let freie:Vec<_>=raeume.iter().copied().filter(|e| !s.verdichtung.iter().any(|b|b.raumzugabe_m.is_some() && b.id==e.name)).collect();
            ui.add_enabled_ui(!freie.is_empty() && s.verdichtung.len()<256, |ui| {
                ui.menu_button("Anschlussraum verdichten",|ui| {
                    ui.small("Der ganze Kasten mit allen geschnittenen Schalen wird verfeinert. Die Lage folgt dem benannten Raum. Die Zugabe ist ein zusätzlicher Abstand auf jeder Seite.");
                    if freie.len()>1 && ui.add_enabled(s.verdichtung.len()+freie.len()<=256,egui::Button::new("Alle fehlenden Anschlussräume")).clicked(){
                        s.verdichtung.extend(freie.iter().map(|e|Bereich::fuer_raum(&e.name,s.kontrollnetz.is_some())));
                        ui.close_menu();
                    }
                    for e in freie {
                        if ui.button(&e.name).clicked(){
                            s.verdichtung.push(Bereich::fuer_raum(&e.name,s.kontrollnetz.is_some()));
                            ui.close_menu();
                        }
                    }
                });
            });
        }
        if let Some(schnitte) = s.schnitte.as_ref().filter(|x| !x.linien.is_empty()) {
            ui.add_enabled_ui(s.verdichtung.len() < 256, |ui| {
                ui.menu_button("Um eine Messlinie verdichten", |ui| {
                    ui.small("Start- und Endpunkt werden als feste Lage übernommen. Die Verdichtung erfasst zunächst auch benachbarte Schalen im eingestellten Abstand. Radius und Stufen vor dem Lauf prüfen.");
                    for l in &schnitte.linien {
                        if ui.button(format!("{} · {}", l.name, l.id)).clicked() {
                            let radius = l.band[0].max(l.band[1]);
                            s.verdichtung.push(Bereich {
                                id:l.id.clone(),
                                raumzugabe_m:None,
                                nur_rand_ab:None,
                                kreis:Some(Kreis{mitte:l.a,ende:Some(l.b),radius_m:if radius>0.{radius}else{s.zielweite.unwrap_or(1.)},raeumlich:true}),
                                stufen:1,zusaetzlich:u8::from(s.kontrollnetz.is_some())
                            });
                            ui.close_menu();
                        }
                    }
                });
            });
        }
        if ui.add_enabled(!teile.is_empty()&&s.verdichtung.len()<256,egui::Button::new(if aktuell.is_some(){"Ausgewählte Fläche hinzufügen"}else{"Bereich hinzufügen"})).clicked(){
            let t=aktuell.unwrap_or(teile[0]);
            s.verdichtung.push(Bereich{id:t.id.clone(),raumzugabe_m:None,nur_rand_ab:None,kreis:None,stufen:1,zusaetzlich:u8::from(s.kontrollnetz.is_some())});
        }
        let mut raus=None;
        for (i,b) in s.verdichtung.iter_mut().enumerate(){
            ui.push_id(i,|ui|{
                ui.separator();
                ui.horizontal_wrapped(|ui|{
                    if b.raumzugabe_m.is_some(){
                        ui.label("Anschlussraum");
                        egui::ComboBox::from_id_salt("raum").width(188.).selected_text(&b.id).show_ui(ui,|ui|{
                            for e in &raeume{ui.selectable_value(&mut b.id,e.name.clone(),&e.name);}
                        });
                    }else{
                        egui::ComboBox::from_id_salt("lokal").width(188.).selected_text(&b.id).show_ui(ui,|ui|{
                            for t in &teile{
                                ui.selectable_value(&mut b.id,t.id.clone(),format!("{} · {}",t.geschoss,t.id));
                            }
                        });
                    }
                    if ui.button("Entfernen").clicked(){raus=Some(i)}
                });
                ui.horizontal_wrapped(|ui|{
                    ui.label("Stufen");
                    ui.add(egui::DragValue::new(&mut b.stufen).range(0..=4));
                    ui.label("Kontrolle zusätzlich");
                    ui.add(egui::DragValue::new(&mut b.zusaetzlich).range(0..=4u8.saturating_sub(b.stufen)));
                });
                if let Some(abstand)=b.raumzugabe_m.as_mut(){
                    ui.horizontal_wrapped(|ui|{
                        ui.label("Zugabe je Seite");
                        ui.add(egui::DragValue::new(abstand).range(0.0..=500.).speed(0.01).suffix(" m"));
                        let max=b.stufen.saturating_add(b.zusaetzlich).clamp(1,4);
                        let mut rand=b.nur_rand_ab.is_some();
                        if ui.checkbox(&mut rand, "Nur Schnittflächen ab Stufe").changed() {
                            b.nur_rand_ab=rand.then_some(max);
                        }
                        if let Some(ab)=&mut b.nur_rand_ab {
                            ui.add(egui::DragValue::new(ab).range(1..=max));
                            ui.small("Ab hier ohne Zugabe und ohne reine Innendreiecke.");
                        }
                    });
                    match b.raum(s.schnitte.as_ref()){
                        Ok(Some(r))=>{ui.small(format!("Alle Schalen um {:.3?} m · äußere Halbmaße {:.3?} m · Achsen wie im Freischnitt. Die Schnittlage bleibt gleich.",r.mitte,r.halb.unwrap()));}
                        Err(e)=>{ui.colored_label(crate::design::WARNUNG,e);}
                        Ok(None)=>{}
                    }
                    return;
                }
                let mut kreis=b.kreis.is_some();
                if ui.checkbox(&mut kreis,"Bereich um Punkt oder Strecke").changed(){
                    let mitte=teile.iter().find(|t|t.id==b.id).and_then(|t|{
                        t.kontur.first().copied().or_else(||t.punkte.map(|p|p[0])).map(|q|plus(q,t.versatz.unwrap_or_default()))
                    }).unwrap_or_default();
                    b.kreis=kreis.then_some(Kreis{mitte,radius_m:s.zielweite.unwrap_or(1.),..Default::default()});
                }
                if let Some(k)=&mut b.kreis{
                    let mut linie=k.ende.is_some();
                    if ui.checkbox(&mut linie,"Entlang einer Strecke").changed(){
                        k.ende=linie.then_some(k.mitte);
                    }
                    ui.checkbox(&mut k.raeumlich, "Alle Schalen im räumlichen Abstand erfassen");
                    if k.raeumlich {
                        ui.small("Auch Schalen ohne kraftschlüssigen Anschluss werden im Abstand verfeinert. Es entstehen keine neuen Verbindungen.");
                    }
                    ui.horizontal_wrapped(|ui|{
                        ui.label(if linie {"A"}else{"Mitte"});
                        for (v,bez) in k.mitte.iter_mut().zip(["X","Y","Z"]){
                            ui.label(bez);
                            ui.add(egui::DragValue::new(v).speed(0.01).max_decimals(9).suffix(" m"));
                        }
                        ui.label("Radius");
                        ui.add(egui::DragValue::new(&mut k.radius_m).range(0.001..=500.).speed(0.02).suffix(" m"));
                    });
                    if let Some(b)=k.ende.as_mut(){
                        ui.horizontal_wrapped(|ui|{
                            ui.label("B");
                            for (v,bez) in b.iter_mut().zip(["X","Y","Z"]){
                                ui.label(bez);
                                ui.add(egui::DragValue::new(v).speed(0.01).max_decimals(9).suffix(" m"));
                            }
                        });
                        if norm(minus(*b,k.mitte))<1e-6 {
                            ui.label("Endpunkt B in derselben Schalenebene festlegen.");
                        }
                    }
                }
            });
        }
        if let Some(i)=raus{s.verdichtung.remove(i);}
        if s.verdichtung.iter().any(|b|b.zusaetzlich>0){
            if let Some(k)=&mut s.kontrollnetz{
                if ui.button("Nur die lokalen Stufen im Kontrollnetz erhöhen").clicked(){
                    k.zielweite=s.zielweite;k.teilung=s.teilung;
                }
            }else{
                ui.small("Zusätzliche Stufen werden erst mit aktiviertem Kontrollnetz gerechnet.");
            }
        }
    });
}
type Kante = [[i64; 3]; 2];
type Tri = [usize; 3];

fn key(p: Punkt, q: Punkt) -> Kante {
    let mut k = [p, q].map(|v| v.map(|x| (x * 1e9).round() as i64));
    k.sort_unstable();
    k
}
fn kanten(r: &Rand, t: Tri) -> [Kante; 3] {
    std::array::from_fn(|i| key(r.punkte[t[i]], r.punkte[t[(i + 1) % 3]]))
}
fn laengste(r: &Rand, t: Tri) -> usize {
    let l = |i: usize| norm(minus(r.punkte[t[i]], r.punkte[t[(i + 1) % 3]]));
    (0..3).max_by(|&a, &b| l(a).total_cmp(&l(b))).unwrap()
}
fn getroffen(r: &Rand, t: Tri, k: &Kreis) -> bool {
    if k.ende.is_some() || k.raeumlich {
        return abstand(
            t.map(|j| r.punkte[j]),
            k.mitte,
            k.ende.unwrap_or(k.mitte),
            k.radius_m,
        );
    }
    let mut innen = true;
    for i in 0..3 {
        let p = r.punkte[t[i]];
        let v = minus(k.mitte, p);
        let d = minus(r.punkte[t[(i + 1) % 3]], p);
        innen &= dot(kreuz(d, v), r.achsen[2]) >= 0.;
        let u = (dot(v, d) / dot(d, d)).clamp(0., 1.);
        if norm(minus(v, d.map(|x| x * u))) <= k.radius_m {
            return true;
        }
    }
    innen
}
/// Mindestabstand einer räumlichen Strecke zu einem geschlossenen
/// Dreieck. Zuerst wird auf das senkrechte Prisma über dem Dreieck
/// zugeschnitten, dann auf die drei endlichen Kanten mit runden Enden.
/// Die Dreiecksfolge und die Lage der Ebene im Raum sind beliebig.
fn abstand(p: [Punkt; 3], a: Punkt, b: Punkt, radius: f64) -> bool {
    let d = minus(b, a);
    let r2 = radius * radius;
    let n = kreuz(minus(p[1], p[0]), minus(p[2], p[0]));
    let h = norm(n);
    if h <= 0. {
        return false;
    }
    let n = n.map(|x| x / h);
    let mut lo = 0.0_f64;
    let mut hi = 1.0_f64;
    let nah = |v: Punkt, w: Punkt, l: f64, r: f64| {
        if l > r {
            return false;
        }
        let a = dot(w, w);
        let u = if a > 0. {
            (-dot(v, w) / a).clamp(l, r)
        } else {
            l
        };
        let x = plus(v, w.map(|v| v * u));
        dot(x, x) <= r2 * (1. + 1e-12)
    };
    for j in 0..3 {
        let v = minus(a, p[j]);
        let e = minus(p[(j + 1) % 3], p[j]);
        let w = kreuz(n, e);
        let y = dot(v, w);
        let t = dot(d, w);
        if t > 0. {
            lo = lo.max(-y / t)
        } else if t < 0. {
            hi = hi.min(-y / t)
        } else if y < 0. {
            lo = 2.;
        }
        // Kugelkappe am Eckpunkt und der Zylinder senkrecht zur Kante.
        if nah(v, d, 0., 1.) {
            return true;
        }
        let s = dot(v, e) / dot(e, e);
        let ds = dot(d, e) / dot(e, e);
        let (l, r) = if ds == 0. {
            if !(0.0..=1.0).contains(&s) {
                continue;
            }
            (0., 1.)
        } else {
            let (f, g) = (-s / ds, (1. - s) / ds);
            (f.min(g).max(0.), f.max(g).min(1.))
        };
        if nah(
            minus(v, e.map(|x| x * s)),
            minus(d, e.map(|x| x * ds)),
            l,
            r,
        ) {
            return true;
        }
    }
    // Abstand von der Ebene, solange der Lotfuß im Dreieck liegt.
    nah(
        [dot(minus(a, p[0]), n), 0., 0.],
        [dot(d, n), 0., 0.],
        lo,
        hi,
    )
}
impl Bereich {
    pub(crate) fn fuer_raum(id: &str, kontrolle: bool) -> Self {
        Self {
            id: id.into(),
            raumzugabe_m: Some(0.),
            nur_rand_ab: None,
            kreis: None,
            stufen: 1,
            zusaetzlich: u8::from(kontrolle),
        }
    }

    pub(crate) fn raum(&self, plan: Option<&schnitte::Plan>) -> R<Option<Raum>> {
        let Some(zugabe) = self.raumzugabe_m else {
            return Ok(None);
        };
        if self.kreis.is_some() || !(0.0..=500.).contains(&zugabe) || self.id.trim().is_empty() {
            return Err(
                "Raumverdichtung benötigt einen Namen und 0 bis 500 m Zugabe ohne separaten Kreis."
                    .into(),
            );
        }
        let mut treffer = plan
            .into_iter()
            .flat_map(|p| &p.ebenen)
            .filter(|e| e.name == self.id);
        let Some(e) = treffer
            .next()
            .filter(|e| e.kasten.is_some() && treffer.next().is_none())
        else {
            return Err(format!("{} · Anschlussraum für die Verdichtung fehlt oder ist nicht eindeutig. Unter Netz und Lauf neu zuordnen.",self.id));
        };
        let mut r = e.raum()?;
        // Auch Dreiecke beiderseits eines auf der Grenze liegenden Knotens
        // verfeinern. Die Randzuordnung im Freischnitt bleibt unverändert.
        r.rand = true;
        r.halb = r.halb.map(|b| b.map(|x| x + zugabe));
        Ok(Some(r))
    }
    pub(super) fn kontrollieren(&mut self) {
        self.stufen = self.stufen.saturating_add(self.zusaetzlich);
        self.zusaetzlich = 0;
    }
    fn stufen_pruefen(&self) -> R<()> {
        if self.nur_rand_ab.is_some_and(|ab| {
            self.raumzugabe_m.is_none()
                || ab == 0
                || ab > self.stufen.saturating_add(self.zusaetzlich)
        }) {
            return Err(format!("{} · Die erste reine Randstufe muss in der Teilungsfolge eines Anschlussraums liegen.", self.id));
        }
        if self.stufen > 4
            || self.zusaetzlich > 4 - self.stufen
            || self.stufen + self.zusaetzlich == 0
        {
            return Err(format!(
                "{} · Für die lokale Verdichtung insgesamt eine bis vier Halbierungen wählen.",
                self.id
            ));
        }
        Ok(())
    }
    fn pruefen(&self, rand: &Rand) -> R<()> {
        if let Some(k) = &self.kreis {
            if let Some(b) = k.ende {
                if b.iter().any(|x| !x.is_finite() || x.abs() > 1e9)
                    || dot(minus(b, rand.punkte[0]), rand.achsen[2]).abs() > 1e-6
                    || norm(minus(b, k.mitte)) < 1e-6
                {
                    return Err(format!(
                        "{} · Zwei verschiedene Punkte in der Schalenebene erforderlich.",
                        self.id
                    ));
                }
            }
            if k.mitte.iter().any(|x| !x.is_finite() || x.abs() > 1e9)
                || !(0.001..=500.).contains(&k.radius_m)
                || dot(minus(k.mitte, rand.punkte[0]), rand.achsen[2]).abs() > 1e-6
            {
                return Err(format!("{} · Mittelpunkt in der Schalenebene und Radius von 0,001 bis 500 m erforderlich.",self.id));
            }
            if !rand.dreiecke.iter().any(|&t| getroffen(rand, t, k)) {
                return Err(format!(
                    "{} · Kein Element im Verdichtungsbereich. Öffnungen und Lage prüfen.",
                    self.id
                ));
            }
        }
        Ok(())
    }
}

/// Kanten werden je globalem Koordinatenpaar entschieden, unabhängig von
/// Einbaureihenfolge und Orientierung der Flächennormalen. Bei Übergängen
/// auch die längste Kante markieren, bis alle Nachbarn übereinstimmen.
fn im_raum(raum: Raum, r: &Rand, t: Tri) -> bool {
    let dreieck = t.map(|j| r.punkte[j]);
    raum.innen(dreieck[0]) || raum.teilt(dreieck)
}

fn markiert(
    z: &[(&Bereich, Option<Raum>)],
    level: u8,
    netz: &BTreeMap<&String, Rand>,
) -> BTreeMap<Kante, Punkt> {
    let mut markiert = BTreeSet::<Kante>::new();
    let mut liste = Vec::new();
    for (&id, r) in netz {
        let aktiv = z
            .iter()
            .copied()
            .filter(|(a, raum)| {
                a.stufen > level
                    && (raum.is_some()
                        || &a.id == id
                        || a.kreis.as_ref().is_some_and(|k| k.raeumlich))
            })
            .map(|(a, mut raum)| {
                let rand = a.nur_rand_ab.is_some_and(|ab| level >= ab - 1);
                if rand {
                    if let Some(k) = &mut raum {
                        k.halb = k.halb.map(|b| b.map(|x| x - a.raumzugabe_m.unwrap_or(0.)));
                    }
                }
                (a, raum, rand)
            })
            .collect::<Vec<_>>();
        for &t in &r.dreiecke {
            let k = kanten(r, t);
            if aktiv.iter().any(|(a, raum, rand)| match raum {
                Some(k) if *rand => k.teilt(t.map(|j| r.punkte[j])),
                Some(k) => im_raum(*k, r, t),
                None => a.kreis.as_ref().is_none_or(|v| getroffen(r, t, v)),
            }) {
                markiert.extend(k);
            }
            liste.push((k, laengste(r, t), r, t));
        }
    }
    loop {
        let mut neu = false;
        for (k, i, _, _) in &liste {
            if !markiert.contains(&k[*i]) && k.iter().any(|a| markiert.contains(a)) {
                neu |= markiert.insert(k[*i]);
            }
        }
        if !neu {
            break;
        }
    }
    let mut map = BTreeMap::new();
    for (k, _, r, t) in liste {
        for j in 0..3 {
            if markiert.contains(&k[j]) {
                let [a, b] = [t[j], t[(j + 1) % 3]].map(|i| r.punkte[i]);
                map.entry(k[j])
                    .or_insert_with(|| plus(a, b).map(|x| x * 0.5));
            }
        }
    }
    map
}

fn aufteilen(r: &mut Rand, map: &BTreeMap<Kante, Punkt>) -> R<()> {
    let mut mitte = BTreeMap::<Kante, usize>::new();
    let mut neu = Vec::new();
    for t in std::mem::take(&mut r.dreiecke) {
        let k = kanten(r, t);
        let Some(j) = k.iter().position(|v| map.contains_key(v)) else {
            neu.push(t);
            continue;
        };
        let j = if map.contains_key(&k[laengste(r, t)]) {
            laengste(r, t)
        } else {
            j
        };
        let [a, b, c] = [t[j], t[(j + 1) % 3], t[(j + 2) % 3]];
        let [d, e, f] = [k[j], k[(j + 1) % 3], k[(j + 2) % 3]].map(|id| {
            map.get(&id).map(|&p| {
                *mitte.entry(id).or_insert_with(|| {
                    r.punkte.push(p);
                    r.punkte.len() - 1
                })
            })
        });
        let d = d.ok_or("Inkonsistente Kantenmarkierung.")?;
        match (e, f) {
            (Some(e), Some(f)) => neu.extend([[a, d, f], [d, b, e], [f, e, c], [d, e, f]]),
            (Some(e), None) => neu.extend([[a, d, c], [d, b, e], [d, e, c]]),
            (None, Some(f)) => neu.extend([[a, d, f], [d, b, c], [d, c, f]]),
            (None, None) => neu.extend([[a, d, c], [d, b, c]]),
        }
    }
    let mut sum = 0.;
    for t in &neu {
        let p = t.map(|i| r.punkte[i]);
        let [_, h, l, _, area] = dreieck(p);
        if !h.is_finite()
            || h > 60.
            || l < 1e-6
            || dot(kreuz(minus(p[1], p[0]), minus(p[2], p[0])), r.achsen[2]) < 1e-10
        {
            return Err(format!(
                "Lokale Verdichtung erzeugt zu schmales oder entartetes Dreieck bei {:.5?} m.",
                p[0]
            ));
        }
        sum += area;
    }
    if (sum - r.netto).abs() > 1e-7 * r.netto {
        return Err("Lokale Verdichtung verändert die Nettofläche.".into());
    }
    r.dreiecke = neu;
    Ok(())
}

pub(crate) fn verdichten(
    z: &[Bereich],
    plan: Option<&schnitte::Plan>,
    netz: &mut BTreeMap<&String, Rand>,
    anker: &mut Vec<Punkt>,
    teilung: usize,
) -> R<()> {
    if z.is_empty() {
        return Ok(());
    }
    if z.len() > 256 {
        return Err("Maximal 256 lokale Netzbereiche.".into());
    }
    let mut aktiv = Vec::with_capacity(z.len());
    let mut namen = BTreeSet::new();
    for b in z {
        b.stufen_pruefen()?;
        let raum = b.raum(plan)?;
        aktiv.push((b, raum));
        if let Some(k) = raum {
            if !namen.insert(&b.id) {
                return Err(format!("{} · Verdichtung für denselben Anschlussraum zweimal angesetzt. Stufen an einem Eintrag einstellen.", b.id));
            }
            if !netz
                .values()
                .any(|r| r.dreiecke.iter().any(|&t| im_raum(k, r, t)))
            {
                return Err(format!(
                    "{} · Keine Schale im gewählten Anschlussraum und seiner Zugabe.",
                    b.id
                ));
            }
            continue;
        }
        b.pruefen(
            netz.get(&b.id).ok_or_else(|| {
                format!("{} · Tragende Schale für lokale Verdichtung fehlt.", b.id)
            })?,
        )?;
    }
    for level in 0..z.iter().map(|b| b.stufen).max().unwrap_or_default() {
        let map = markiert(&aktiv, level, netz);
        if map.is_empty() {
            return Err("In dieser Stufe wurde keine Schalenkante gefunden.".into());
        }
        // Die Systemroutine zerlegt anschließend alle auf einer Stabachse
        // liegenden Abschnitte, einschließlich der neuen Zwischenknoten.
        anker.extend(map.values().copied());
        let mut anzahl = 0usize;
        for (id, r) in netz.iter_mut() {
            aufteilen(r, &map).map_err(|e| format!("{id} · {e}"))?;
            anzahl += r.dreiecke.len();
            if anzahl.saturating_mul(teilung).saturating_mul(teilung) > crate::system::MAX_ELEMENTE
            {
                return Err(format!("Lokale Verdichtung überschreitet {} Elemente. Radius, Stufen oder Rasterteilung verringern.", crate::system::MAX_ELEMENTE));
            }
        }
    }
    Ok(())
}

#[test]
fn lokaler_uebergang_mit_oeffnung() {
    let (a, b) = ("W".to_owned(), "P".to_owned());
    let wand = vec![
        vec![[0., 0., 0.], [4., 0., 0.], [4., 0., 3.], [0., 0., 3.]],
        vec![[1., 0., 1.], [2., 0., 1.], [2., 0., 2.], [1., 0., 2.]],
    ];
    let platte = vec![vec![
        [4., 0., 0.],
        [0., 0., 0.],
        [0., -3., 0.],
        [4., -3., 0.],
    ]];
    let mut m = BTreeMap::from([
        (&a, Rand::neu(&wand, &[], &[]).unwrap()),
        (&b, Rand::neu(&platte, &[], &[]).unwrap()),
    ]);
    let mut anker = vec![];
    let mut zone = Bereich {
        id: a.clone(),
        raumzugabe_m: None,
        nur_rand_ab: None,
        kreis: Some(Kreis {
            mitte: [1.5, 0., 1.5],
            radius_m: 0.1,
            ..Default::default()
        }),
        stufen: 2,
        zusaetzlich: 1,
    };
    assert!(verdichten(&[zone.clone()], None, &mut m, &mut anker, 1).is_err());
    zone.kreis = Some(Kreis {
        mitte: [1., 0., 0.],
        radius_m: 0.6,
        ..Default::default()
    });
    verdichten(&[zone], None, &mut m, &mut anker, 1).unwrap();
    let rand = |r: &Rand| {
        let mut v = BTreeSet::new();
        for &t in &r.dreiecke {
            for k in kanten(r, t) {
                if k.iter().all(|p| p[1] == 0 && p[2] == 0) {
                    v.insert(k);
                }
            }
        }
        v
    };
    let k = rand(&m[&a]);
    assert_eq!(k, rand(&m[&b]));
    assert!(k.len() >= 3 && anker.contains(&[1., 0., 0.]));
    for r in m.values() {
        let mut kantenanteil = BTreeMap::new();
        for &t in &r.dreiecke {
            for k in kanten(r, t) {
                *kantenanteil.entry(k).or_insert(0) += 1;
            }
        }
        let umfang: f64 = kantenanteil
            .iter()
            .filter(|(_, n)| **n == 1)
            .map(|(k, _)| norm(std::array::from_fn(|i| (k[1][i] - k[0][i]) as f64 / 1e9)))
            .sum();
        assert!(
            (umfang
                - if (r.netto - 11.).abs() < 1e-8 {
                    18.
                } else {
                    14.
                })
            .abs()
                < 1e-8
        );
    }
}

#[test]
fn anschlussabstand_im_raum_und_zum_segmentende() {
    // Der schräg laufende Strahl schneidet die Platte tief im Innern.
    // Andere Fälle treffen nur eine Kante, nur einen Endpunkt oder gar
    // nichts, obwohl sich die Projektionen überschneiden.
    let p = [[0., 0., 0.], [8., 0., 0.], [0., 8., 0.]];
    let q = [p[1], p[0], p[2]];
    for (a, b, r, ja) in [
        ([1., 1., -2.], [3., 1., 2.], 0.001, true),
        ([1., 1., 0.05], [3., 1., 0.55], 0.04, false),
        ([1., 1., 0.05], [3., 1., 0.55], 0.05, true),
        ([-1., 2., -1.], [-1., 3., 1.], 1., true),
        ([-1., 2., -1.], [-1., 3., 1.], 0.99, false),
        // Oberhalb des Eckpunkts ist der Lotfuß auf x+y=8 näher
        // als die Ecke selbst. Abstand dort 0,14 / √2 m.
        ([8.06, 0.08, 0.], [8.12, 0.16, 0.], 0.099, true),
        ([8.06, 0.08, 0.], [8.12, 0.16, 0.], 0.098, false),
        // Unterhalb ist die Ecke im Abstand 0,10 m der nächste Punkt.
        ([8.06, -0.08, 0.], [8.12, -0.16, 0.], 0.10, true),
        ([8.06, -0.08, 0.], [8.12, -0.16, 0.], 0.099, false),
        ([2., 2., 1.], [2., 2., 1.], 0.9, false),
        ([2., 2., 1.], [2., 2., 1.], 1., true),
    ] {
        for t in [p, q] {
            assert_eq!(abstand(t, a, b, r), ja, "{t:?} {a:?} {b:?} {r}");
            assert_eq!(abstand(t, b, a, r), ja);
        }
    }
}

#[test]
fn raumverdichtung_auch_ohne_eingeschlossenen_knoten() {
    use crate::bauwerkslauf::schnitte::raum::Kasten;
    let (a, b) = ("Platte".to_string(), "Wand".to_string());
    let p = vec![vec![[0., 0., 0.], [8., 0., 0.], [8., 8., 0.], [0., 8., 0.]]];
    let w = vec![vec![[3., 0., 1.], [3., 8., 1.], [3., 8., 6.], [3., 0., 6.]]];
    let netz = || {
        BTreeMap::from([
            (&a, Rand::neu(&p, &[], &[]).unwrap()),
            (&b, Rand::neu(&w, &[], &[]).unwrap()),
        ])
    };
    let mut plan = schnitte::Plan::default();
    let mut e = Kasten::vorschlag("Schief".into(), [3., 4., 0.1]);
    e.normale = [1., 1., 0.];
    e.kasten = Some(Kasten {
        halb_m: [0.6, 0.2, 0.2],
        quer: [-1., 1., 0.],
        grundlage: "Versetzte, gedrehte Prüfung".into(),
    });
    plan.ebenen.push(e.clone());
    let mut z = Bereich::fuer_raum(&e.name, true);
    let alte_lage = e.raum().unwrap();
    let mut m = netz();
    assert!(m[&a].punkte.iter().all(|q| !alte_lage.innen(*q)));
    for lage in [None, Some(&plan)] {
        let r = verdichten(std::slice::from_ref(&z), lage, &mut m, &mut vec![], 1);
        assert_eq!(r.is_ok(), lage.is_some());
    }
    assert!(m[&a].dreiecke.len() > 2);
    assert_eq!(m[&b].dreiecke.len(), 2);
    z.raumzugabe_m = Some(0.8);
    let mut n = netz();
    verdichten(
        std::slice::from_ref(&z),
        Some(&plan),
        &mut n,
        &mut vec![],
        1,
    )
    .unwrap();
    assert!(n[&b].dreiecke.len() > 2);
    z.nur_rand_ab = Some(1);
    let mut rand = netz();
    verdichten(
        std::slice::from_ref(&z),
        Some(&plan),
        &mut rand,
        &mut vec![],
        1,
    )
    .unwrap();
    assert_eq!(rand[&b].dreiecke.len(), 2);
    assert_eq!(rand[&a].dreiecke.len(), m[&a].dreiecke.len());
    z.nur_rand_ab = Some(2);
    z.kontrollieren();
    let mut folge = netz();
    verdichten(
        std::slice::from_ref(&z),
        Some(&plan),
        &mut folge,
        &mut vec![],
        1,
    )
    .unwrap();
    assert_eq!(folge[&b].dreiecke.len(), n[&b].dreiecke.len());
    assert!(folge[&a].dreiecke.len() > n[&a].dreiecke.len());
    assert!(plan.ebenen[0] == e);
    let daten = serde_json::to_string(&z).unwrap();
    assert_eq!(serde_json::from_str::<Bereich>(&daten).unwrap(), z);
    assert!(verdichten(
        &[z.clone(), z.clone()],
        Some(&plan),
        &mut netz(),
        &mut vec![],
        1
    )
    .is_err());
    plan.ebenen[0].name = "Umbenannt".into();
    assert!(z.raum(Some(&plan)).is_err());
    plan.ebenen[0].name = z.id.clone();
    plan.ebenen[0].punkt = [100., 4., 3.];
    assert!(verdichten(&[z], Some(&plan), &mut netz(), &mut vec![], 1).is_err());
}
