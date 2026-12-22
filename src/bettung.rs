//! Vertikale Einzelfedern aus den Einzugsflächen des aktuellen Schalennetzes.
use crate::{
    fem::{norm, Lauf, Netz},
    system::{kreuz, minus, Körper, System, R},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Default, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Bettung {
    pub ks: f64,
    pub nur_druck: bool,
    pub quelle: String,
    pub grenze_kpa: Option<f64>,
    pub setzung_mm: Option<f64>,
}
impl Bettung {
    /// Gemeinsame Plausibilitätskontrolle für Bericht und 3D-Messstellen.
    /// Rz in kN, Nettoeinzugsfläche in m², uz in mm.
    pub(crate) fn knotenwerte(&self, a: f64, r: f64, uz: f64) -> Option<(f64, f64)> {
        let druck = r / a;
        let setz = -uz;
        let soll = if self.nur_druck { setz.max(0.) } else { setz } * self.ks;
        (a.is_finite()
            && a > 0.
            && druck.is_finite()
            && setz.is_finite()
            && soll.is_finite()
            && (druck - soll).abs() * a <= 1e-5 + 1e-6 * r.abs())
        .then_some((druck, setz))
    }
    pub fn anschliessen(&self, t: &Körper, m: &mut Netz, anteile: &BTreeMap<usize, f64>) -> R<()> {
        if !t.flaeche
            || t.rolle != crate::bilanz::Rolle::Tragend
            || !(0.001..=1e7).contains(&self.ks)
            || self.quelle.trim().len() < 5
            || self.quelle.len() > 2048
            || self.grenze_kpa.is_some_and(|x| !(0.001..=1e8).contains(&x))
            || self
                .setzung_mm
                .is_some_and(|x| !(0.0001..=1e5).contains(&x))
        {
            return Err(format!(
                "{} · Bettungsmodul in MN/m³, Gutachten und zulässige Vergleichswerte prüfen.",
                t.id
            ));
        }
        let z = m.punkte[*anteile.keys().next().ok_or("Bodenplatte ohne Knoten.")?][2];
        for (&i, &a) in anteile {
            if (m.punkte[i][2] - z).abs() > 1e-7 || a <= 0. || !a.is_finite() {
                return Err(format!(
                    "{} · Flächenbettung nur für horizontale Bodenplatten zulässig.",
                    t.id
                ));
            }
            if m.fix.get(&i).is_some_and(|f| f[2]) || m.federn.get(&i).is_some_and(|f| f[2] != 0.) {
                return Err(format!("{} · Vertikales Lager oder zweite Bettung am Knoten K{i}. Überlagerung klären.",t.id));
            }
            let kz = a * self.ks * 1000.;
            if !kz.is_finite() || kz <= 0. {
                return Err("Bettungsfeder unzulässig.".into());
            }
            m.lager.insert(i);
            m.fix.entry(i).or_default();
            m.federn.entry(i).or_default()[2] = kz;
            if self.nur_druck {
                m.kontakt.insert((i, 2), 1);
            }
        }
        Ok(())
    }
}
pub fn eingabe(ui: &mut eframe::egui::Ui, t: &mut Körper) {
    use eframe::egui::DragValue;
    let mut aktiv = t.bettung.is_some();
    if ui
        .checkbox(
            &mut aktiv,
            "Vertikale Flächenbettung auf der horizontalen Platte",
        )
        .changed()
    {
        t.bettung = aktiv.then(Default::default);
    }
    if let Some(b) = &mut t.bettung {
        ui.small("Knotenfedern aus den anteiligen Nettoflächen. Die horizontale Lagerung gesondert anlegen. Bei Zugreaktionen den Kontakt prüfen.");
        ui.horizontal_wrapped(|ui| {
            ui.label("Bettungsmodul");
            ui.add(DragValue::new(&mut b.ks).speed(0.1).suffix(" MN/m³"));
            ui.checkbox(&mut b.nur_druck, "Abheben zulassen · Lastschritte");
        });
        ui.label("Baugrundgutachten und Geltung");
        ui.text_edit_singleline(&mut b.quelle);
        for (name, wert) in [
            (
                "Sohldruck, charakteristischer GZG in kPa",
                &mut b.grenze_kpa,
            ),
            ("Setzung, quasi-ständiger GZG in mm", &mut b.setzung_mm),
        ] {
            ui.horizontal_wrapped(|ui| {
                let mut da = wert.is_some();
                if ui.checkbox(&mut da, name).changed() {
                    *wert = da.then_some(0.)
                }
                if let Some(x) = wert {
                    ui.add(DragValue::new(x).speed(0.1));
                }
            });
        }
    }
}

/// Knotenbezogene Sohldrücke im aktuellen Lastfall. Die Farbfläche ist
/// ausschließlich die lineare Interpolation der diskreten Knotenwerte.
pub fn ergebnis(ui: &mut eframe::egui::Ui, s: &System, m: &Netz, l: &Lauf, fall: &mut usize) {
    use crate::{
        anzeige::{flaeche, werte, zahl},
        design::{AQUA, NAVY, WHITE},
    };
    use eframe::egui::{vec2, Color32, Mesh, Shape, Stroke};
    for t in s.teile.iter().filter(|t| t.bettung.is_some()) {
        ui.collapsing(format!("Sohldruck und Setzung · {}",t.id),|ui|{
            let b=t.bettung.as_ref().unwrap();
            let anteile=koeffizienten(m,&t.id);
            if anteile.is_empty(){ui.label("Keine Einflussfläche im Netz.");return;}
            let lager:Vec<_>=m.lager.iter().enumerate().filter_map(|(j,i)|anteile.get(i).map(|a|(*i,j,*a))).collect();
            for (familie,text,grenze) in [("SLS_CHAR","Größter Druck im charakteristischen GZG",b.grenze_kpa),("SLS_QP","Größte Setzung im quasi-ständigen GZG",b.setzung_mm)]{
                let q=familie=="SLS_CHAR";
                let unit=if q{"kPa"}else{"mm"};
                let mut max=None;
                for (k,f) in l.faelle.iter().enumerate().filter(|(k,_)|m.familie(*k)==familie){
                    for &(i,j,a) in &lager{
                        let wert=if q {f.lager[j][2]/a}else{-f.u[i][2]};
                        if max.is_none_or(|(v,_,_)|wert>v){max=Some((wert,i,k))}
                    }
                }
                if let Some((v,i,k))=max {
                    ui.horizontal_wrapped(|ui|{
                        ui.label(text);
                        if ui.button(format!("{} · K{i}",m.faelle[k])).clicked(){*fall=k;}
                        if let Some(z)=grenze{
                            let text=format!("{} / {} {unit}",zahl(v,3),zahl(z,3));
                            if v>z{ui.colored_label(ui.visuals().error_fg_color,format!("{text} · Grenze überschritten"));}
                            else{ui.label(text);}
                        }else{ui.label("Projektgrenze offen");}
                    });
                }else{ui.label(format!("{text} · Kombinationen fehlen"));}
            }
            let f=&l.faelle[*fall];
            ui.strong(format!("{} · {} · {} MN/m³",m.faelle[*fall],if b.nur_druck{"Druckkontakt"}else{"Linear"},zahl(b.ks,2)));
            let mut werte_n=BTreeMap::new();
            let (mut unten,mut oben)=(f64::INFINITY,f64::NEG_INFINITY);
            let (mut x0,mut x1,mut y0,mut y1)=(f64::INFINITY,f64::NEG_INFINITY,f64::INFINITY,f64::NEG_INFINITY);
            let (mut summe,mut druck,mut zug)=(0.,0.,0.);
            let mut spitze=0;
            for &(i,j,a) in &lager{
                let q=f.lager[j][2]/a;
                let [x,y,_]=m.punkte[i];
                werte_n.insert(i,(q,-f.u[i][2],f.lager[j][2]));
                if q>oben{oben=q;spitze=i;}
                unten=unten.min(q);
                x0=x0.min(x);x1=x1.max(x);y0=y0.min(y);y1=y1.max(y);
                summe+=f.lager[j][2];
                if f.lager[j][2]>1e-7{druck+=a}
                if f.lager[j][2]< -1e-7{zug+=a}
            }
            werte(ui,&[("Reaktion",format!("{} kN",zahl(summe,2))),("Nettofläche",format!("{} m²",zahl(anteile.values().sum(),2))),("Druckfläche",format!("{} m²",zahl(druck,2))),("Zugfläche",format!("{} m²",zahl(zug,2)))]);
            if zug>1e-7{ui.colored_label(ui.visuals().error_fg_color,"Zug im Baugrund. Kontaktmodell und Stabilität prüfen.");}
            let farbe=|q:f64|{
                if q< -1e-6{return Color32::from_rgb(239,120,112)}
                if q<1e-6{return Color32::from_rgb(103,117,131)}
                if m.familie(*fall)=="SLS_CHAR"&&b.grenze_kpa.is_some_and(|v|q>v){return Color32::from_rgb(255,164,50)}
                let u=((q-unten.max(0.))/(oben-unten.max(0.)).max(1e-12)).clamp(0.,1.);
                Color32::from_rgb((38.+120.*u) as u8,(102.+146.*u) as u8,(156.+92.*u) as u8)
            };
            let (p,r,resp)=flaeche(ui,(ui.available_width()*0.48).clamp(170.,375.),true);
            let sk=(r.width() as f64/(x1-x0)).min(r.height() as f64/(y1-y0));
            let ort=|i:usize|{
                let [x,y,_]=m.punkte[i];
                r.center()+vec2(((x-(x0+x1)/2.)*sk) as f32,(((y0+y1)/2.-y)*sk) as f32)
            };
            let mut mesh=Mesh::default();
            let mut kanten=BTreeMap::<(usize,usize),usize>::new();
            for (ids,_,id) in &m.schalen{
                if *id!=t.id||ids.len()!=3{continue}
                let a=mesh.vertices.len() as u32;
                for (k,&i) in ids.iter().enumerate(){
                    mesh.colored_vertex(ort(i),farbe(werte_n[&i].0));
                    let j=ids[(k+1)%3];
                    *kanten.entry((i.min(j),i.max(j))).or_default()+=1;
                }
                mesh.add_triangle(a,a+1,a+2);
            }
            p.add(Shape::mesh(mesh));
            for ((a,b),anz) in kanten{
                p.line_segment([ort(a),ort(b)],if anz==1{Stroke::new(1.25_f32,WHITE)}else{Stroke::new(0.6_f32,NAVY.gamma_multiply(0.38))});
            }
            let i=resp.hover_pos().and_then(|pos|werte_n.keys().min_by(|&&i,&&j|ort(i).distance_sq(pos).total_cmp(&ort(j).distance_sq(pos))).copied()).unwrap_or(spitze);
            for (&j,&(q,_,_)) in &werte_n{p.circle_filled(ort(j),2.6,farbe(q));}
            p.circle_stroke(ort(i),6.,Stroke::new(2_f32,NAVY));
            p.circle_stroke(ort(i),8.,Stroke::new(1.5_f32,AQUA));
            let (q,w,re)=werte_n[&i];
            ui.strong(format!("K{i} · {} kPa · {} mm · {} kN · {} m²",zahl(q,3),zahl(w,3),zahl(re,3),zahl(anteile[&i],3)));
            ui.small(format!("+Y nach oben · Blau bis Türkis {} bis {} kPa · Grau ohne Kontakt · Rot Zug · Orange über der Druckgrenze. Zeiger auf dem Netz zeigt den nächsten Knoten.",zahl(unten.max(0.),3),zahl(oben.max(0.),3)));
            ui.small("Der Farbverlauf interpoliert Knotenwerte. Die Anteile sind diskrete Flächen des Federmodells. Ein Nachweis der Grundbruchsicherheit ist gesondert erforderlich.");
        });
    }
}

pub(crate) fn koeffizienten(m: &Netz, id: &str) -> BTreeMap<usize, f64> {
    let mut q = BTreeMap::new();
    for (ind, _, obj) in &m.schalen {
        if obj != id || ind.len() != 3 {
            continue;
        }
        let a = m.punkte[ind[0]];
        let fl = norm(kreuz(
            minus(m.punkte[ind[1]], a),
            minus(m.punkte[ind[2]], a),
        )) / 6.;
        for &i in ind {
            *q.entry(i).or_default() += fl
        }
    }
    q
}
pub fn ausgabe(s: &System, m: &Netz, l: &Lauf, run: &str) -> R<Value> {
    let mut platten = vec![];
    let lager = m
        .lager
        .iter()
        .enumerate()
        .map(|(i, &k)| (k, i))
        .collect::<BTreeMap<_, _>>();
    for t in s.teile.iter().filter(|t| t.bettung.is_some()) {
        let b = t.bettung.as_ref().unwrap();
        let anteile = koeffizienten(m, &t.id);
        let mut offen = BTreeSet::new();
        let mut faelle = vec![];
        let mut ueberschritten = false;
        let mut charfall = false;
        let mut quasifall = false;
        for (index, f) in l.faelle.iter().enumerate() {
            let (mut unten, mut oben) = (f64::INFINITY, f64::NEG_INFINITY);
            let (mut weich, mut tief) = (f64::INFINITY, f64::NEG_INFINITY);
            let (mut rz, mut kontakt, mut zug) = (0., 0., 0.);
            let mut qmax = 0;
            let mut smax = 0;
            for (&i, &a) in &anteile {
                let r = f.lager[*lager.get(&i).ok_or("Bettungsknoten verloren.")?][2];
                let (druck, setz) = b.knotenwerte(a, r, f.u[i][2]).ok_or_else(|| {
                    format!(
                        "{} · Feder und Auflagerreaktion an K{i} widersprechen sich.",
                        t.id
                    )
                })?;
                unten = unten.min(druck);
                if druck > oben {
                    oben = druck;
                    qmax = i
                }
                weich = weich.min(setz);
                if setz > tief {
                    tief = setz;
                    smax = i
                }
                rz += r;
                if r > 1e-7 {
                    kontakt += a
                }
                if r < -1e-7 {
                    zug += a
                }
            }
            if zug > 1e-7 {
                offen.insert(
                    "Zugreaktionen im linearen Modell. Abheben und einseitigen Kontakt prüfen.",
                );
            }
            let fam = m.familie(index);
            let eta_q = if fam == "SLS_CHAR" {
                charfall = true;
                b.grenze_kpa.map(|q| oben.max(0.) / q)
            } else {
                None
            };
            let eta_s = if fam == "SLS_QP" {
                quasifall = true;
                b.setzung_mm.map(|q| tief.max(0.) / q)
            } else {
                None
            };
            let zuviel = eta_q.is_some_and(|x| x > 1.) || eta_s.is_some_and(|x| x > 1.);
            ueberschritten |= zuviel;
            faelle.push(json!({"case":m.faelle[index],"family":fam,"reactionKN":rz,"pressureKPa":[unten,oben],"settlementMm":[weich,tief],"maxPressureNode":qmax,"maxSettlementNode":smax,"compressionAreaM2":kontakt,"tensionAreaM2":zug,"pressureRatio":eta_q,"settlementRatio":eta_s,"exceeded":zuviel}));
        }
        if !charfall || b.grenze_kpa.is_none() {
            offen.insert("Charakteristischer GZG oder projektbezogener Grenzdruck fehlt.");
        }
        if !quasifall || b.setzung_mm.is_none() {
            offen.insert("Quasi-ständiger GZG oder projektbezogene Setzungsgrenze fehlt.");
        }
        let knoten = anteile
            .iter()
            .map(|(&i, &a)| json!({"node":i,"areaM2":a,"stiffnessKNM":m.federn[&i][2]}))
            .collect::<Vec<_>>();
        platten.push(json!({"memberId":t.id,"input":b,"nodes":knoten,"areaM2":anteile.values().sum::<f64>(),"cases":faelle,"open":offen,"exceeded":ueberschritten}));
    }
    Ok(
        json!({"schema":"kionov.plate-bedding/1","run":run,"designApproved":false,"plates":platten,"scope":"Lokales Federkissenmodell. Positive Setzung und Druck. Knotenbezogene Einflussflächen, keine Kontinuumsberechnung. Grundbruch, Bauzustände, Grundwasser und Wechselwirkung gesondert prüfen."}),
    )
}
