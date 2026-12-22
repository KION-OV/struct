//! Explizite Bemessungsvorgaben entlang der lokalen Achse, unabhängig von der grafischen Zonierung.
use crate::{
    fach::{Feld, Layout, Vorgabe},
    norm::Bericht,
};
use eframe::egui::*;
use serde::{Deserialize, Serialize};

#[derive(Default, Serialize, Deserialize, PartialEq, Clone, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Abschnitt {
    pub stand: String,
    pub von: String,
    pub bis: String,
    pub asw: String,
    pub teilung: String,
    pub quer: String,
    pub gerade: String,
    pub eta: String,
}
pub fn ui(liste: &mut Vec<Abschnitt>, ui: &mut Ui, de: bool) {
    ui.collapsing("Vorgaben je Achsabschnitt",|ui|{
 ui.label("Aus der Bemessung übernehmen. Zweischenklige Bügel senkrecht zur Achse. Beide Grenzen in mm ab Trägeranfang. Eine Lücke über einer Grenze wird für beide Abschnitte geprüft.");
 let mut weg=None;
 for (i,a) in liste.iter_mut().enumerate(){
 ui.horizontal_wrapped(|ui|{ui.strong(format!("Abschnitt {}",i+1));if ui.button("Entfernen").clicked(){weg=Some(i)}});
 for (label,wert) in [("Quelle / Nachweis",&mut a.stand),("Von [mm]",&mut a.von),("Bis [mm]",&mut a.bis),("Vorgegebenes a_sw [cm²/m] ≥",&mut a.asw),("Achsabstand [mm] ≤",&mut a.teilung),("Schenkelabstand [mm] ≤",&mut a.quer),("Gerades Hakenende [mm] ≥",&mut a.gerade),("VEd / VRd,max",&mut a.eta)]{
 if !de&&label=="VEd / VRd,max"{continue}
 ui.horizontal_wrapped(|ui|{
 ui.add_sized([220.,22.],Label::new(label).halign(Align::Min));
 ui.add(TextEdit::singleline(wert).desired_width(180.).char_limit(120).hint_text("offen"));
 });
 }}
 if let Some(i)=weg{liste.remove(i);}
 if ui.add_enabled(liste.len()<128,Button::new("+ Abschnitt aus Bemessung")).clicked(){
 liste.push(Abschnitt::default())
 }
 });
}
pub struct Bereich {
    von: i32,
    bis: i32,
    eta: Option<f64>,
}
pub fn ausnutzung(bereiche: &[Bereich], a: i32, x: i32, gesamt: Option<f64>) -> Option<f64> {
    bereiche
        .iter()
        .filter(|s| {
            if x == a {
                a >= s.von && a <= s.bis
            } else {
                x > s.von && a < s.bis
            }
        })
        .filter_map(|s| s.eta)
        .chain(gesamt)
        .reduce(f64::max)
}
fn stahl(d: i32, abstand: i32) -> f64 {
    // zwei Schenkel, mm² je mm in cm²/m
    2. * std::f64::consts::PI * (d as f64 / 2.).powi(2) * 10. / abstand as f64
}
pub fn vergleichen(
    liste: &[Abschnitt],
    f: &Feld,
    v: &Vorgabe,
    z: &Layout,
    b: &mut Bericht,
    de: bool,
) -> Vec<Bereich> {
    let mut out = vec![];
    if liste.is_empty() {
        b.fehlt("Abschnittsweise Bewehrungsvorgabe a_sw");
        return out;
    }
    if liste.len() > 128 {
        b.fehler("Maximal 128 Bemessungsabschnitte eintragen.".into());
        return out;
    }
    let mut abgedeckt = vec![];
    for (i, s) in liste.iter().enumerate() {
        let nr = i + 1;
        let label = format!("Abschnitt {nr} · {}", s.stand.trim());
        let (Ok(von), Ok(bis)) = (s.von.trim().parse::<i32>(), s.bis.trim().parse::<i32>()) else {
            b.fehler(format!("{label} · Anfang und Ende in ganzen mm angeben."));
            continue;
        };
        if von < 0 || bis <= von || bis > f.quelle.laenge() {
            b.fehler(format!(
                "{label} · Grenzen {von}–{bis} außerhalb der Achse oder vertauscht."
            ));
            continue;
        }
        if s.stand.trim().is_empty() {
            b.fehler(format!("Abschnitt {nr} · Quelle und Stand ergänzen."))
        }
        let wert = |b: &mut Bericht, text: &str, name: &str| {
            nullwert(b, text, &format!("{label} · {name}"))
        };
        let soll = wert(b, &s.asw, "a_sw");
        let teilung = wert(b, &s.teilung, "Achsabstand");
        let quer = wert(b, &s.quer, "Schenkelabstand");
        let gerade = wert(b, &s.gerade, "Hakenende");
        if soll.is_none() {
            b.fehlt(&format!("{label} · a_sw aus Bemessung"))
        }
        let eta = if de && !s.eta.trim().is_empty() {
            b.zahl(&s.eta, &format!("{label} · VEd / VRd,max"), true)
        } else {
            None
        };
        if eta.is_some_and(|x| x > 1.) {
            b.fehler(format!("{label} · Querkraftausnutzung > 1"))
        }
        out.push(Bereich { von, bis, eta });
        let werttext = |x: Option<f64>| x.map_or("offen".into(), |x| x.to_string());
        b.notiz(format!("{label} · {von}–{bis} mm · Vorgabe a_sw {} cm²/m · Achse ≤ {} · quer ≤ {} · Hakenende ≥ {} mm{}",werttext(soll),werttext(teilung),werttext(quer),werttext(gerade),eta.map_or(String::new(),|x|format!(" · VEd / VRd,max {x}"))));
        let mut vor: Option<(i32, i32)> = None;
        let mut min = f64::INFINITY;
        let mut stelle = String::new();
        let mut max_ab = 0;
        let mut max_q = 0f64;
        let mut min_l = i32::MAX;
        let mut anzahl = 0;
        for (&x, &(index, r)) in &z.stellen {
            let form = f.bereich(v, index).2;
            let d = form.diameter;
            if x >= von && x <= bis {
                anzahl += 1;
                max_q = max_q.max((r[2] - r[0]) as f64);
                if let Some(h) = &form.haken {
                    min_l = min_l.min(h.links[2]).min(h.rechts[2])
                } else if gerade.is_some() {
                    b.fehler(format!("{label} · Hakenführung fehlt."))
                }
            }
            if let Some((a, d0)) = vor {
                if x > von && a < bis {
                    let ab = x - a;
                    max_ab = max_ab.max(ab);
                    let ist = stahl(d.min(d0), ab);
                    if d != d0 {
                        b.fehlt(&format!("{label} · Durchmesserwechsel mit kleinerem Ø verglichen, Übergang nachprüfen"))
                    }
                    if ist < min {
                        min = ist;
                        stelle = format!("{a}–{x} mm · Ø {} / {ab}", d.min(d0))
                    }
                }
            }
            vor = Some((x, d));
        }
        if anzahl == 0 {
            b.fehler(format!("{label} · kein Bügel im Abschnitt."))
        }
        if let (Some((&erste, _)), Some((&letzte, _))) =
            (z.stellen.first_key_value(), z.stellen.last_key_value())
        {
            if von < erste || bis > letzte {
                b.fehlt(&format!("{label} · Randstrecken außerhalb der ersten/letzten Bügelachse fachlich prüfen"))
            }
        }
        if min.is_finite() {
            let ergebnis =
                format!("{label} · {stelle} · kleinster geometrischer Wert a_sw {min:.3} cm²/m");
            b.notiz(ergebnis.clone());
            if let Some(n) = soll {
                abgedeckt.push((von, bis));
                if min + 1e-9 < n {
                    b.fehler(format!("{ergebnis} unter Vorgabe {n} cm²/m"))
                }
            }
        } else {
            b.fehler(format!("{label} · keine Teilung prüfbar."))
        }
        for (name, ist, grenze) in [
            ("Achsabstand", max_ab as f64, teilung),
            ("Schenkelabstand", max_q, quer),
        ] {
            if let Some(n) = grenze {
                if ist > n {
                    b.fehler(format!("{label} · {name} {ist} > {n} mm"))
                }
            }
        }
        if let Some(n) = gerade {
            if (min_l as f64) < n {
                b.fehler(format!("{label} · Hakenende {min_l} < {n} mm"))
            }
        }
    }
    abgedeckt.sort();
    let mut ende = 0;
    for (a, e) in abgedeckt {
        if a > ende {
            b.fehlt(&format!("a_sw · keine Vorgabe für {ende}–{a} mm"))
        }
        ende = ende.max(e)
    }
    if ende < f.quelle.laenge() {
        b.fehlt(&format!("a_sw · keine Vorgabe ab {ende} mm"))
    }
    out
}
fn nullwert(b: &mut Bericht, s: &str, name: &str) -> Option<f64> {
    if s.trim().is_empty() {
        None
    } else {
        b.zahl(s, name, false)
    }
}
pub fn vollstaendig(bereiche: &[Bereich], a: i32, x: i32) -> bool {
    let mut ende = a;
    while ende < x {
        let Some(bis) = bereiche
            .iter()
            .filter(|s| s.eta.is_some() && s.von <= ende && s.bis > ende)
            .map(|s| s.bis)
            .max()
        else {
            return false;
        };
        ende = bis
    }
    true
}
