//! Ausschließlich belegte Schnittstellen auf dem linken Stabteil, ohne Interpolation.
use crate::{
    fach::{Feld, Vorgabe},
    rechenlauf::Lauf,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use eframe::egui;
type P = [f64; 3];
fn delta(a: P, b: P) -> P {
    std::array::from_fn(|i| a[i] - b[i])
}
fn dot(a: P, b: P) -> f64 {
    (0..3).map(|i| a[i] * b[i]).sum()
}
fn norm(a: P) -> f64 {
    dot(a, a).sqrt()
}
fn cross([a, b, c]: P, [d, e, f]: P) -> P {
    [b * f - c * e, c * d - a * f, a * e - b * d]
}
fn unit(a: P) -> P {
    let n = norm(a);
    a.map(|x| x / n)
}
const K: [&str; 6] = ["N", "Vy", "Vz", "Mt", "My", "Mz"];
const EPS: f64 = 1e-5;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Probe {
    pub x_m: f64,
    pub element_index: usize,
    pub side: String,
    pub values: [f64; 6],
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Fall {
    pub case: String,
    pub samples: Vec<Probe>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Daten {
    schema: String,
    convention: String,
    pub cases: Vec<Fall>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct Wahl {
    zone: usize,
    komponente: usize,
    station: usize,
}
// Ausschließlich Anzeige und Vergleich auf numerisches Rauschen.
const RAUSCHEN: f64 = 1e-9;
pub fn dez(x: f64) -> String {
    if x.abs() <= RAUSCHEN {
        return "0".into();
    }
    let vor = if x < 0. { "−" } else { "" };
    if x.abs() < 0.001 {
        return if x < 0. {
            "−(<0,001)".into()
        } else {
            "+(<0,001)".into()
        };
    }
    let t = format!("{:.3}", x.abs());
    format!(
        "{vor}{}",
        t.trim_end_matches('0')
            .trim_end_matches('.')
            .replace('.', ",")
    )
}
pub fn punkt([x, y, z]: [i32; 3]) -> String {
    format!("({x} | {y} | {z})")
}
pub fn achse([a, b]: [[i32; 3]; 2]) -> String {
    format!("{} → {}", punkt(a), punkt(b))
}
pub fn vektor(x: &[f64]) -> String {
    K.iter()
        .zip(x)
        .map(|(k, &v)| format!("{k} {}", dez(v)))
        .collect::<Vec<_>>()
        .join(" · ")
}
impl Lauf {
    pub fn rahmen(&self) -> String {
        let [x, y, z] = self
            .basis()
            .map(|p| format!("({})", p.map(dez).join(" | ")));
        format!(
            "Achse XYZ {} mm · lokal x {x}, y {y}, z {z}",
            achse(self.welt())
        )
    }
}
impl Probe {
    fn mm(&self) -> f64 {
        self.x_m * 1000.
    }
    pub fn seite(&self) -> &str {
        match self.side.as_str() {
            "left" => "links (x−)",
            "right" => "rechts (x+) ",
            _ => "innen",
        }
    }
    fn text(&self, fall: &str) -> String {
        format!(
            "{fall} · {} mm · {} · Element {} · {} [kN, kNm]",
            dez(self.mm()),
            self.seite(),
            self.element_index,
            vektor(&self.values)
        )
    }
}
impl Lauf {
    pub fn welt(&self) -> [[i32; 3]; 2] {
        self.achse
            .map(|p| std::array::from_fn(|j| p[j] + self.versatz[j]))
    }
    pub fn basis(&self) -> [P; 3] {
        let [a, b] = self.welt().map(|p| p.map(f64::from));
        let x = unit(delta(b, a));
        let refz = if x[2].abs() > 0.95 {
            [1., 0., 0.]
        } else {
            [0., 0., 1.]
        };
        let z = unit(cross(x, cross(refz, x)));
        [x, cross(z, x), z]
    }
    pub fn netz(&mut self, r: &Value, idx: &[usize]) -> Result<(), String> {
        if self.schnitte.is_none() {
            return Ok(());
        }
        let [a, b] = self.welt().map(|p| p.map(f64::from));
        let [x, ..] = self.basis();
        for &i in idx {
            let bar = &r["bars"][i];
            let punkt = |j: usize| -> Result<f64, String> {
                let k = bar[j].as_u64().ok_or("STRUCT · Knotenindex fehlt.")? as usize;
                let p: P = serde_json::from_value(r["pointsM"][k].clone())
                    .map_err(|_| "STRUCT · Knoten fehlt.")?;
                let v = delta(p.map(|u| u * 1000.), a);
                let s = dot(v, x);
                if norm(delta(v, x.map(|u| u * s))) > EPS || s < -EPS || s > norm(delta(b, a)) + EPS
                {
                    return Err("STRUCT · Knoten liegt außerhalb der versetzten Stabachse.".into());
                }
                Ok(s)
            };
            let bereich = [punkt(0)?, punkt(1)?];
            if bereich[1] <= bereich[0] + EPS {
                return Err("STRUCT · falsche Elementrichtung.".into());
            }
            self.bereiche.insert(i, bereich);
        }
        self.validieren()
    }
    pub fn validieren(&self) -> Result<(), String> {
        if let Some(b) = &self.design {
            b.pruefen(self)?;
        }
        let Some(d) = &self.schnitte else {
            return if self.bereiche.is_empty() {
                Ok(())
            } else {
                Err("Schnittdaten fehlen.".into())
            };
        };
        if d.schema != "kionov.member-sections/1"
            || d.convention != "positive-x-face"
            || d.cases.is_empty()
            || d.cases.len() != self.faelle.len()
        {
            return Err("Schnittkonvention oder Lastfälle unvollständig.".into());
        }
        let [a, b] = self.welt().map(|p| p.map(f64::from));
        let len = norm(delta(b, a));
        let mut sort: Vec<_> = self.bereiche.iter().collect();
        sort.sort_by(|x, y| x.1[0].total_cmp(&y.1[0]));
        let mut namen = std::collections::BTreeSet::new();
        for f in &d.cases {
            let enden = self
                .faelle
                .get(&f.case)
                .ok_or("Unbekannter Schnittlastfall.")?;
            if !namen.insert(&f.case) || enden.keys().ne(self.bereiche.keys()) {
                return Err("Lastfall doppelt oder fremder Elementbezug.".into());
            }
            let mut samples = f.samples.iter().peekable();
            let mut x = 0.;
            for &(i, &[von, bis]) in &sort {
                if (von - x).abs() > EPS || bis <= von + EPS {
                    return Err("Lücke oder Überlappung im STRUCT-Netz.".into());
                }
                let pruefe = |p: &Probe, seite: &str, s: f64| -> Result<(), String> {
                    if p.side != seite
                        || p.element_index != *i
                        || (p.mm() - s).abs() > EPS
                        || !p.mm().is_finite()
                    {
                        return Err(format!("{} · Element {i} · Grenzwert {seite} bei {} mm fehlt oder falsch zugeordnet.",f.case,dez(s)));
                    }
                    // Konstante Linienlast im Element, x ab dessen Anfang in m.
                    let e = &enden[i];
                    let a: [f64; 6] = std::array::from_fn(|j| -e[j]);
                    let x = (s - von) / 1000.;
                    let u = (s - von) / (bis - von);
                    let [n, y, z]: [f64; 3] = std::array::from_fn(|j| a[j] + (e[j + 6] - a[j]) * u);
                    let soll = [
                        n,
                        y,
                        z,
                        a[3],
                        a[4] + x * (a[2] + z) / 2.,
                        a[5] - x * (a[1] + y) / 2.,
                    ];
                    for j in 0..6 {
                        let passt = |v: f64| {
                            v.is_finite()
                                && soll[j].is_finite()
                                && (v - soll[j]).abs() <= 1e-6 + 1e-9 * soll[j].abs()
                        };
                        if !passt(p.values[j]) || seite == "left" && !passt(e[j + 6]) {
                            return Err(format!("{} · Element {i} · {} bei {} mm widerspricht den Endkräften oder dem Gleichgewicht.",f.case,K[j],dez(s)));
                        }
                    }
                    Ok(())
                };
                pruefe(samples.next().ok_or("Elementanfang fehlt.")?, "right", von)?;
                let mut last = von;
                while samples.peek().is_some_and(|s| s.side == "inside") {
                    let p = samples.next().unwrap();
                    pruefe(p, "inside", p.mm())?;
                    if p.mm() <= last + EPS || p.mm() >= bis - EPS {
                        return Err(
                            "Innenstation nicht eindeutig oder außerhalb des Elements.".into()
                        );
                    }
                    last = p.mm();
                }
                pruefe(samples.next().ok_or("Elementende fehlt.")?, "left", bis)?;
                x = bis;
            }
            if samples.next().is_some() || (x - len).abs() > EPS {
                return Err("Schnittfolge unvollständig oder überzählig.".into());
            }
        }
        Ok(())
    }
}
impl Feld {
    pub fn welt(&self) -> [[i32; 3]; 2] {
        self.lauf
            .as_ref()
            .map_or(self.quelle.plan.axis_mm, Lauf::welt)
    }
    pub fn kraftzonen(&self, v: &Vorgabe) -> Vec<(String, f64, f64)> {
        let mut z = vec![("Gesamter Träger".into(), 0., f64::INFINITY)];
        for i in 0..=v.zones.len() {
            let (name, _, a) = self.bereich(v, i);
            z.push((name.into(), a.start as f64, a.end as f64))
        }
        if let Some(l) = &self.laengs {
            for a in &l.felder {
                if let (Ok(x), Ok(y)) = (a.von.trim().parse::<i32>(), a.bis.trim().parse::<i32>()) {
                    if x < y {
                        z.push((format!("As · {}", a.bezug), x as f64, y as f64))
                    }
                }
            }
        }
        z
    }
    pub fn krafttext(&self, v: &Vorgabe) -> Vec<String> {
        let Some(l) = &self.lauf else { return vec![] };
        let mut out = vec![format!(
            "{} · Schnitt rechts/unten entspricht −y/−z",
            l.rahmen()
        )];
        let Some(d) = &l.schnitte else {
            out.push(
                "Keine Schnittstationen im Altbericht. Nur Elementendkräfte verfügbar.".into(),
            );
            return out;
        };
        out.push("Schnitt am linken Stabteil · nur gelieferte Stationen, keine Aussage über Zwischenextrema.".into());
        for (i, (name, a, b)) in self.kraftzonen(v).into_iter().enumerate() {
            let gruppe = d.gruppe(a, b);
            if gruppe.is_empty() {
                out.push(format!("{name} · keine belegte Station"));
                continue;
            }
            for j in 0..6 {
                for (titel, fall, p) in extrema(&gruppe, j) {
                    out.push(format!("{name} · {titel} · {}", p.text(fall)));
                }
            }
            if self.wahl.zone == i {
                if let Some((fall, p)) = gruppe.get(self.wahl.station) {
                    out.push(format!("Auswahl · {name} · {}", p.text(fall)))
                }
            }
        }
        out
    }
}
impl Daten {
    fn gruppe(&self, a: f64, b: f64) -> Vec<(&str, &Probe)> {
        let mut g = vec![];
        for f in &self.cases {
            for p in &f.samples {
                let x = p.mm();
                if x >= a - EPS
                    && x <= b + EPS
                    && !(p.side == "left" && (x - a).abs() < EPS)
                    && !(p.side == "right" && (x - b).abs() < EPS)
                {
                    g.push((f.case.as_str(), p))
                }
            }
        }
        g
    }
}
fn extrema<'a>(g: &[(&'a str, &'a Probe)], j: usize) -> Vec<(String, &'a str, &'a Probe)> {
    let mut out = vec![];
    for (sign, name) in [(1., "+"), (-1., "−")] {
        let max = g.iter().map(|x| x.1.values[j] * sign).fold(0., f64::max);
        if max > RAUSCHEN {
            for &(fall, p) in g.iter().filter(|x| {
                (x.1.values[j] * sign - max).abs() <= RAUSCHEN && x.1.values[j] * sign > RAUSCHEN
            }) {
                out.push((format!("{} {name}", K[j]), fall, p));
            }
        }
    }
    out
}
pub fn ui(ui: &mut egui::Ui, f: &mut Feld) {
    let zonen = f.kraftzonen(&f.eingabe);
    let Some(l) = &f.lauf else { return };
    ui.collapsing("STRUCT · Schnittgrößen nach Zone und Station",|ui|{
 ui.label(l.text());ui.label(l.rahmen());
 let Some(d)=&l.schnitte else{ui.label("Altbericht ohne Schnittstationen. Elementendkräfte unter Träger bearbeiten.");return};
 ui.label("Am linken Stabteil · nur belegte Stationen. Rechte Schnittseite der Zeichnung = −y, unten = −z. Keine Zwischenextrema.");
 let w=&mut f.wahl;
 let vor=w.zone;
 egui::ComboBox::from_id_salt("kraftzone").selected_text(zonen.get(w.zone).map_or("Zone wählen",|z|z.0.as_str())).show_ui(ui,|ui|{
 for (i,(name,a,b)) in zonen.iter().enumerate(){ui.selectable_value(&mut w.zone,i,if i==0{name.clone()}else{format!("{name} · {a}–{b} mm")});}
 });
 if vor!=w.zone{w.station=0}
 let Some((_,a,b))=zonen.get(w.zone)else{return};
 let g=d.gruppe(*a,*b);
 if g.is_empty(){ui.label("Keine gelieferte Station in dieser Zone.");return}
 egui::ComboBox::from_id_salt("kraftstelle").selected_text("Lastfall · Station · Seite wählen").show_ui(ui,|ui|{
 for (i,(k,p)) in g.iter().enumerate(){ui.selectable_value(&mut w.station,i,format!("{k} · {} mm · {} · E{}",dez(p.mm()),p.seite(),p.element_index));}
 });
 if let Some((k,p))=g.get(w.station){ui.label(p.text(k));}
 ui.horizontal_wrapped(|ui|{for (i,name) in K.iter().enumerate(){ui.selectable_value(&mut w.komponente,i,*name);}});
 for (titel,k,p) in extrema(&g,w.komponente.min(5)){if ui.button(format!("{titel} · {}",p.text(k))).clicked(){w.station=g.iter().position(|t|std::ptr::eq(t.1,p)).unwrap();}}
 });
}

#[test]
#[ignore = "Benötigt den gemeinsamen synthetischen STRUCT-Bericht in REBAR_ABGLEICH"]
fn gemeinsamer_nachweis() {
    use crate::{ausgabe, entwurf, fach::Zone, plan::Plan, projekt::Formular};
    let dir = std::path::PathBuf::from(std::env::var_os("REBAR_ABGLEICH").unwrap());
    let p = Plan::oeffnen(
        &dir.join("Traeger.kplan"),
        &std::sync::atomic::AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(p.bezug.projekt_id, "STRUCT-REBAR-TEST");
    assert_eq!(p.bezug.revision, "A · Stand 1");
    let daten = std::fs::read(dir.join("Bericht.json")).unwrap();
    let l = Lauf::lesen(&daten, &p, "UZ-04", "schule").unwrap();
    assert_eq!(l.welt(), [[12000, 8000, 3200], [18000, 8000, 3200]]);
    assert_eq!(l.schnitt, [300, 550]);
    let d = l.schnitte.as_ref().unwrap();
    for (fall, vl, vr, my) in [
        ("G", -20., -20., -90.),
        ("Q", -20., 10., -40.),
        ("K", -57., -12., -170.66666666667),
    ] {
        for (a, b, seite, soll) in [(100., 2000., "left", vl), (2000., 4000., "right", vr)] {
            let g = d.gruppe(a, b);
            let an: Vec<_> = g
                .iter()
                .filter(|(k, r)| *k == fall && (r.mm() - 2000.).abs() < EPS)
                .collect();
            assert_eq!(an.len(), 1);
            assert_eq!(an[0].1.side, seite);
            assert!((an[0].1.values[2] - soll).abs() < 1e-6);
        }
        let min = d
            .gruppe(0., 6000.)
            .iter()
            .filter(|(k, _)| *k == fall)
            .map(|(_, r)| r.values[4])
            .fold(0., f64::min);
        println!("{fall} · My min {min:.6} kNm");
        assert!((min - my).abs() < 1e-6);
    }
    let mut form = Formular::aus_plan(&p, "UZ-04").unwrap();
    form.lauf = Some(l);
    form.relativ = false;
    form.hoehe = "3200 3200".into();
    form.schnitt = "300 550".into();
    form.deckung = "30 30 30 30 30 30".into();
    form.staebe = "L1 60 60 14\nL2 240 60 14\nL3 60 490 14\nL4 240 490 14".into();
    form.stand = "Synthetisch V1".into();
    form.marke = "B-12".into();
    form.stahl = "Teststahl".into();
    form.start = "100".into();
    form.ziel = "2000".into();
    form.abstand = "100 mm".into();
    form.d = "10".into();
    form.radius = "25".into();
    form.haken = "Doppelhaken".into();
    form.geometrie = Some(crate::bogen::Haken {
        abstand: 70,
        links: [135, 25, 60],
        rechts: [135, 25, 60],
        ..Default::default()
    });
    let basis = form.bauen(&p).unwrap().entwurf;
    for (name, start, end, spacing) in [
        ("Mitte", 2000, 4000, "200 mm"),
        ("Rechts", 4000, 5900, "100 mm"),
    ] {
        form.zones.push(Zone {
            name: name.into(),
            support: false,
            distribution: Vorgabe {
                start,
                end,
                spacing: spacing.into(),
                ..basis.clone()
            },
        });
    }
    let mut f = form.bauen(&p).unwrap();
    let mut d = crate::laengs::Detail::neu(&f.quelle);
    d.person = "Synthetischer Test".into();
    d.quelle = "Testvorgabe · keine Bemessung".into();
    d.stahl = "Teststahl".into();
    d.schluss = "Doppelhaken".into();
    d.verbund = crate::verbund::Verbund {
        land: "DE".into(),
        beleg: "Testansatz".into(),
        sigma: "180".into(),
        fbd: "3".into(),
        faktor: "1".into(),
        minimum: "200".into(),
        dorn: "56".into(),
        ..Default::default()
    };
    for s in d.staebe.values_mut() {
        s.von = "40".into();
        s.bis = "5960".into();
        s.links = ["260".into(), "240".into()];
        s.rechts = s.links.clone();
    }
    for (bezug, a, b) in [("oben", "L1", "L2"), ("unten", "L3", "L4")] {
        d.felder.push(crate::laengs::Bedarf {
            bezug: bezug.into(),
            von: "300".into(),
            bis: "5700".into(),
            soll: "3".into(),
            ids: [a.to_string(), b.into()].into_iter().collect(),
        });
    }
    d.bestaetigung = d.hash(&f.quelle);
    f.laengs = Some(d);
    f.wahl.komponente = 4;
    let z = f.layout(&f.entwurf).unwrap();
    let check = f.deckung(&f.entwurf, &z);
    println!("{:?}", check.werte);
    assert!(check.fehler.is_empty(), "{:?}", check.fehler);
    let mut falsch = f.clone();
    falsch.aussparungen = "O 500 600 50 80 50 80 30".into();
    assert!(!falsch.deckung(&f.entwurf, &z).fehler.is_empty());
    let mut stand = entwurf::Stand::default();
    stand.fach.feld = Some(f);
    stand.markierung = Some("UZ-04".into());
    stand.blatt.land = "DE".into();
    stand.blatt.massstab = "10".into();
    stand.blatt.nummer = "TEST-UZ04".into();
    stand.notiz = "Synthetische Geometrieprüfung. Keine Bemessung, keine Ausführung.".into();
    let mut defekt = stand.clone();
    let daten = defekt
        .fach
        .feld
        .as_mut()
        .unwrap()
        .lauf
        .as_mut()
        .unwrap()
        .schnitte
        .as_mut()
        .unwrap();
    daten.cases[0]
        .samples
        .iter_mut()
        .find(|r| r.side == "inside")
        .unwrap()
        .values[4] += 1.;
    assert!(ausgabe::dokument(&p, &defekt, false, false).is_err());
    let html = ausgabe::dokument(&p, &stand, false, false).unwrap();
    assert!(html.contains("−170,667") && !html.contains("167.999999") && !html.contains("e-14"));
    assert!(html.contains("Deckung links") && html.contains("My −"));
    let pfad = dir.join("Bewehrung.json");
    if !pfad.exists() {
        entwurf::speichern(&pfad, &p, &stand).unwrap();
    }
    let neu = entwurf::lesen(&pfad, &p).unwrap();
    assert_eq!(ausgabe::dokument(&p, &neu, false, false).unwrap(), html);
    assert!(ausgabe::dokument(&p, &neu, false, true)
        .unwrap()
        .contains("L1"));
    let mut alt = p.bezug.clone();
    alt.revision = "anderer Stand".into();
    let mut p = p;
    p.bezug = alt;
    assert!(entwurf::lesen(&pfad, &p).is_err());
}

#[test]
fn anzeige_ohne_scheinextremum() {
    assert_eq!(dez(-1.86e-14), "0");
    assert_eq!(dez(-167.99999999999994), "−168");
    assert_eq!(dez(-0.00002), "−(<0,001)");
    let p = Probe {
        x_m: 0.,
        element_index: 0,
        side: "right".into(),
        values: [1.86e-14; 6],
    };
    assert!(extrema(&[("G", &p)], 0).is_empty());
}
