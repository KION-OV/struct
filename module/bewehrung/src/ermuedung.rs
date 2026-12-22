//! EC2 6.8 für Stahlbeton-Rechteckträger. Stahl über Miner,
//! Beton und Druckstreben über die häufige Hülle nach (6.77).
use crate::{
    bemessung::{auswahl, wechselspannung, zahl, zeile, Eingabe, Satz},
    fach::{Feld, Layout, Vorgabe},
    norm::Bericht,
    planblatt::Blatt,
    schnittkraft::dez,
};
use eframe::egui;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
type R<T> = Result<T, String>;
const DE: &str = "DIN NA 2013 · Tabelle 6.3DE";
const AT: &str = "ÖNORM · Projektkennwerte";
const RISIKO: &str = "Korrosive Umgebung";
const NORMAL: &str = "Ohne korrosive Einflüsse";
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Plan {
    profil: String,
    quelle: String,
    stahl: String,
    umgebung: String,
    hochduktil: bool,
    alter: String,
    reife: String,
    parameter: BTreeMap<String, String>,
    schnitte: Vec<Ort>,
    stand: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Ort {
    station: String,
    seite: String,
    haeufig: [String; 2],
    beleg: String,
    paare: Vec<Paar>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Paar {
    fall: [String; 2],
    anzahl: String,
    quelle: String,
}
const FELDER: [(&str, &str); 11] = [
    ("gc", "γc,fat"),
    ("gs", "γs,fat"),
    ("gf", "γF,fat bereits im Lastmodell"),
    ("k", "k1 Beton (6.76)"),
    ("nu", "ν Druckstrebe"),
    ("n", "N*"),
    ("r", "ΔσRsk längs MPa"),
    ("rb", "ΔσRsk Bügel vor Biegeabminderung MPa"),
    ("a", "Exponent k1 Stahl"),
    ("b", "Exponent k2 Stahl"),
    ("faktor", "Reduktion für kleinste Biegerolle"),
];
pub(crate) fn stand(p: &Plan, e: &Eingabe, f: &Feld, v: &Vorgabe, bl: &Blatt) -> String {
    let mut plan = p.clone();
    plan.stand.clear();
    format!(
        "{:x}",
        Sha256::digest(
            serde_json::to_vec(&(
                "EC2-6.8/1",
                plan,
                e,
                &f.quelle,
                &f.laengs,
                &f.aussparungen,
                v,
                &bl.land,
                &bl.bundesland,
                &bl.beton,
                &bl.exposition,
                &bl.grundlage,
                f.lauf.as_ref().map(|l| &l.dateihash)
            ))
            .unwrap()
        )
    )
}
fn belegt(t: &str) -> bool {
    (5..=512).contains(&t.trim().len())
}
fn pruefe(ok: bool, m: &str) -> R<()> {
    if ok {
        Ok(())
    } else {
        Err(m.into())
    }
}
fn bereich(t: &str, a: f64, b: f64) -> R<f64> {
    let x = zahl(t)?;
    pruefe(
        (a..=b).contains(&x),
        &format!("Wert {t} außerhalb {a} bis {b}"),
    )?;
    Ok(x)
}
fn zyklen(t: &str) -> R<f64> {
    let n = bereich(t, 1., 1e12)?;
    pruefe(n.fract() == 0., "Lastwechsel ganzzahlig eingeben.")?;
    Ok(n)
}
fn passt(s: &Satz, x: f64, seite: &str) -> bool {
    (s.x - x).abs() < 1e-6
        && (s.seite == seite
            || (!s.seite.contains(" E")
                && seite.split_whitespace().next() == Some(s.seite.as_str()))
            || (!seite.contains(" E") && s.seite.split_whitespace().next() == Some(seite)))
}
pub(crate) fn dialog(
    ui: &mut egui::Ui,
    v: &mut Option<Plan>,
    daten: Result<&[Satz], &String>,
    e: &Eingabe,
    f: &Feld,
    bl: &Blatt,
) {
    if v.is_none() {
        if ui.button("Ermüdungsprüfung anlegen").clicked() {
            *v = Some(Plan::default());
        }
        return;
    }
    let p = v.as_mut().unwrap();
    ui.label("Nicht vorgespannter Rechteckträger · ungeschweißte Stäbe und senkrechte Bügel. ULS_FAT und SLS_FREQ oben auswählen oder manuell als vollständige Zustände einschließlich Grundlast anlegen.");
    auswahl(ui, "fatprofil", &mut p.profil, &[DE, AT]);
    zeile(
        ui,
        "Ausgabe, nationale Abschnitte und Geltung",
        &mut p.quelle,
    );
    zeile(
        ui,
        "Stahl, Zugversuch, Detailklasse und Exposition",
        &mut p.stahl,
    );
    auswahl(ui, "fatkor", &mut p.umgebung, &[NORMAL, RISIKO]);
    ui.checkbox(&mut p.hochduktil, "Hochduktilität belegt");
    zeile(
        ui,
        "Temperaturbereinigtes Betonalter t0 in Tagen",
        &mut p.alter,
    );
    zeile(ui, "Zementbeiwert s für βcc laut Quelle", &mut p.reife);
    if p.profil == AT {
        ui.label("AT · Werte mit passender Wöhlerlinie und Gültigkeit für alle Stabdurchmesser belegen. Nur γF,fat = 1 bei bereits vollständigen Zuständen.");
        for (id, t) in FELDER {
            zeile(ui, t, p.parameter.entry(id.into()).or_default());
        }
    } else if p.umgebung == RISIKO {
        zeile(
            ui,
            "Reduziertes k2 ≥ 5 und < 9",
            p.parameter.entry("b".into()).or_default(),
        );
    }
    let saetze = match daten {
        Ok(x) => x,
        Err(m) => {
            ui.label(m);
            &[]
        }
    };
    let mut loeschen = None;
    for (i, o) in p.schnitte.iter_mut().enumerate() {
        ui.push_id(("fat", i), |ui| {
            ui.separator();
            ui.strong(format!("Kollektiv {}", i + 1));
            let mut orte: BTreeMap<String, (f64, &str)> = BTreeMap::new();
            for s in saetze.iter().filter(|s| s.art == "ULS_FAT") {
                orte.insert(format!("{} mm · {}", s.x, s.seite), (s.x, &s.seite));
            }
            egui::ComboBox::from_id_salt("ort")
                .selected_text(format!("{} mm · {}", o.station, o.seite))
                .show_ui(ui, |ui| {
                    for (text, (x, seite)) in orte {
                        if ui
                            .selectable_label(o.station == x.to_string() && o.seite == seite, text)
                            .clicked()
                        {
                            o.station = x.to_string();
                            o.seite = seite.into();
                        }
                    }
                });
            let x = zahl(&o.station).unwrap_or(-1.);
            let faelle = |art: &str| {
                saetze
                    .iter()
                    .filter(|s| s.art == art && passt(s, x, &o.seite))
                    .map(|s| s.name.as_str())
                    .collect::<Vec<_>>()
            };
            let fat = faelle("ULS_FAT");
            let freq = faelle("SLS_FREQ");
            ui.label("Beton · vollständige häufige Hülle am selben Schnitt");
            for j in 0..2 {
                auswahl(ui, ("freq", j), &mut o.haeufig[j], &freq);
            }
            zeile(
                ui,
                "Beleg für Hülle, Gebrauchsdauer und Zählverfahren",
                &mut o.beleg,
            );
            let mut weg = None;
            for (j, a) in o.paare.iter_mut().enumerate() {
                ui.push_id(j, |ui| {
                    ui.label(format!("ULS_FAT · Wechselpaar {}", j + 1));
                    for m in 0..2 {
                        auswahl(ui, m, &mut a.fall[m], &fat);
                    }
                    zeile(
                        ui,
                        "Lastwechsel über die gesamte Nutzungsdauer",
                        &mut a.anzahl,
                    );
                    zeile(ui, "Lastquelle und Kollektivklasse", &mut a.quelle);
                    if ui.button("Paar entfernen").clicked() {
                        weg = Some(j);
                    }
                });
            }
            if let Some(j) = weg {
                o.paare.remove(j);
            }
            if ui.button("+ Wechselpaar").clicked() {
                o.paare.push(Paar::default());
            }
            if ui.button("Kollektiv entfernen").clicked() {
                loeschen = Some(i);
            }
        });
    }
    if let Some(i) = loeschen {
        p.schnitte.remove(i);
    }
    if ui.button("+ Prüfschnitt").clicked() {
        p.schnitte.push(Ort::default());
    }
    if p.stand != stand(p, e, f, &f.entwurf, bl)
        && ui
            .button("Beanspruchungen, Zyklen und Belege bestätigen")
            .clicked()
    {
        p.stand = stand(p, e, f, &f.entwurf, bl);
    }
    if ui.button("Ermüdungsprüfung entfernen").clicked() {
        *v = None;
    }
}
#[derive(Clone, Copy)]
struct Kurve {
    n: f64,
    a: f64,
    b: f64,
    r: f64,
}
impl Kurve {
    fn schaden(self, hub: f64, n: f64) -> f64 {
        n / self.n * (hub / self.r).powf(if hub >= self.r { self.a } else { self.b })
    }
    fn aequivalent(self, d: f64) -> f64 {
        self.r * d.powf(1. / if d >= 1. { self.a } else { self.b })
    }
}
struct Modell {
    gs: f64,
    gc: f64,
    k: f64,
    nu: f64,
    fcd: f64,
    fy: f64,
    cot: f64,
    arm: f64,
    kurve: Kurve,
}
impl Plan {
    fn wert(&self, id: &str, min: f64, max: f64) -> R<f64> {
        bereich(
            self.parameter
                .get(id)
                .ok_or_else(|| format!("{id} fehlt"))?,
            min,
            max,
        )
    }
    fn modell(&self, e: &Eingabe, bl: &Blatt) -> R<Modell> {
        let de = bl.land == "DE";
        pruefe(
            (de && self.profil == DE) || (bl.land == "AT" && self.profil == AT),
            "Land und Ermüdungsprofil prüfen.",
        )?;
        pruefe(
            belegt(&self.quelle)
                && belegt(&self.stahl)
                && matches!(self.umgebung.as_str(), NORMAL | RISIKO),
            "Normfassung, Materialbeleg und Exposition fehlen.",
        )?;
        let exp = bl.exposition.to_uppercase();
        if ["XC2", "XC3", "XC4", "XS", "XD"]
            .iter()
            .any(|x| exp.contains(x))
        {
            pruefe(
                self.umgebung == RISIKO,
                "Korrosive Exposition im Planblatt beachten.",
            )?
        }
        let fck = e.n("fck")?;
        pruefe(
            bl.beton
                .trim()
                .strip_prefix('C')
                .and_then(|x| x.split('/').next())
                .and_then(|x| zahl(x).ok())
                == Some(fck),
            "fck und Klasse auf dem Planblatt abstimmen.",
        )?;
        let cot = e.n("cot")?;
        let acc = e.n("acc")?;
        pruefe(
            (12.0..=50.).contains(&fck)
                && acc <= 1.
                && (1.0..=2.5).contains(&cot)
                && cot >= e.n("cotmin")?
                && cot <= e.n("cotmax")?
                && (!de || cot <= 1.2)
                && (10000.0..=60000.).contains(&e.n("ec")?)
                && (100000.0..=250000.).contains(&e.n("es")?)
                && (400.0..=600.).contains(&e.n("fyk")?),
            "Material, Steifigkeiten oder GZT-Druckstrebenneigung prüfen.",
        )?;
        let (gs, gc, k, nu, kurve) = if de {
            let b = if self.umgebung == RISIKO {
                self.wert("b", 5., 8.999999)?
            } else {
                9.
            };
            (
                1.15,
                1.5,
                1.,
                e.n("nu")?.min(0.75 * (1.1 - fck / 500.).min(1.)),
                Kurve {
                    n: 1e6,
                    a: 5.,
                    b,
                    r: 175. / 1.15,
                },
            )
        } else {
            self.wert("gf", 1., 1.)?;
            let gs = self.wert("gs", 1., 2.)?;
            let n = zyklen(self.parameter.get("n").ok_or("N* fehlt")?)?;
            (
                self.wert("gs", 1., 2.)?,
                self.wert("gc", 1., 2.)?,
                self.wert("k", 0.1, 1.)?,
                self.wert("nu", 0.05, 1.)?.min(e.n("nu")?),
                Kurve {
                    n,
                    a: self.wert("a", 1., 20.)?,
                    b: self.wert("b", 1., 25.)?,
                    r: self.wert("r", 1., e.n("fyk")?)? / gs,
                },
            )
        };
        pruefe(kurve.b >= kurve.a, "Exponenten der Wöhlerlinie prüfen.")?;
        let t = bereich(&self.alter, 3., 36525.)?;
        let s = bereich(&self.reife, 0.1, 0.5)?;
        let beta = (s * (1. - (28. / t).sqrt())).exp();
        let fcd = k * beta * acc * fck / gc * (1. - fck / 250.);
        Ok(Modell {
            gs,
            gc,
            k,
            nu,
            fcd,
            fy: e.n("fyk")? / gs,
            cot: cot.sqrt(),
            arm: e.n("z")?,
            kurve,
        })
    }
    fn linie(&self, m: &Modell, phi: f64, rolle: Option<f64>) -> R<Kurve> {
        pruefe(
            (4.0..=40.).contains(&phi),
            "Stabdurchmesser außerhalb des Modells.",
        )?;
        let mut k = m.kurve;
        if self.profil == DE {
            if phi > 28. {
                pruefe(
                    self.hochduktil,
                    "Ø > 28 mm erfordert nachgewiesene Hochduktilität.",
                )?;
                k.r = 145. / m.gs;
            }
            if let Some(d) = rolle {
                k.r *= (0.35 + 0.026 * d / phi).min(1.);
            }
        } else if rolle.is_some() {
            k.r = self.wert("rb", 1., k.r * m.gs)? * self.wert("faktor", 0.01, 1.)? / m.gs;
        }
        Ok(k)
    }

    pub(crate) fn rechnen(
        &self,
        e: &Eingabe,
        bl: &Blatt,
        f: &Feld,
        v: &Vorgabe,
        z: &Layout,
        daten: &[&Satz],
        b: &mut Bericht,
    ) -> R<()> {
        pruefe(
            self.stand == stand(self, e, f, v, bl),
            "Lastansatz, Material oder Verlegung geändert. Erneut bestätigen.",
        )?;
        pruefe(
            !self.schnitte.is_empty() && self.schnitte.len() <= 500,
            "1 bis 500 Prüfschnitte erforderlich.",
        )?;
        let m = self.modell(e, bl)?;
        let [breite, h] = f.quelle.plan.section_mm.map(f64::from);
        let l = f
            .laengs
            .as_ref()
            .ok_or("Längsbewehrung fehlt")?
            .bilanz(&f.quelle);
        pruefe(
            l.fehler.is_empty()
                && l.stoesse.is_empty()
                && z.konflikte.is_empty()
                && f.aussparungen.trim().is_empty()
                && f.quelle.plan.exclusions_mm.is_empty()
                && f.quelle.plan.sections_mm.is_empty(),
            "Vollquerschnitt und konfliktfreie Bewehrung ohne Stöße erforderlich.",
        )?;
        let [a, end] = f.welt();
        pruefe(a[2] == end[2], "Geneigte Achsen gesondert untersuchen.")?;
        b.notiz(format!("EC2 · 6.8 · {} · {} · {} · {} · γF,fat 1 · γs,fat {} · γc,fat {} · k1 Beton {} · t0 {} d · s {} · fcd,fat {} MPa · ν {} · z {} mm · cot θfat {} · fyd,fat {} MPa",self.profil,self.quelle,self.stahl,self.umgebung,dez(m.gs),dez(m.gc),dez(m.k),self.alter,self.reife,dez(m.fcd),dez(m.nu),dez(m.arm),dez(m.cot),dez(m.fy)));
        let mut orte: Vec<(f64, &str)> = vec![];
        let mut kritisch = (0., String::new());
        for (i, o) in self.schnitte.iter().enumerate() {
            let x = zahl(&o.station)?;
            pruefe(
                o.seite
                    .split_whitespace()
                    .next()
                    .is_some_and(|s| matches!(s, "links" | "rechts" | "innen")),
                "Schnittseite fehlt.",
            )?;
            pruefe(
                x >= 0.
                    && x <= f.quelle.laenge() as f64
                    && !orte.iter().any(|&(u, seite)| {
                        (u - x).abs() < 1e-6
                            && seite.split_whitespace().next() == o.seite.split_whitespace().next()
                    }),
                "Station fehlt oder doppelt. Alle Klassen je Schnitt zusammenfassen.",
            )?;
            orte.push((x, o.seite.as_str()));
            let titel = format!("6.8 · S{} · {} mm {}", i + 1, dez(x), o.seite);
            pruefe(
                belegt(&o.beleg) && !o.paare.is_empty() && o.paare.len() <= 500,
                "Je Schnitt sind Hüllenbeleg und Lastwechsel erforderlich.",
            )?;
            let finden = |name: &str, art: &str| -> R<&Satz> {
                let mut w = daten
                    .iter()
                    .copied()
                    .filter(|s| s.name == name && s.art == art && passt(s, x, &o.seite));
                let s = w
                    .next()
                    .ok_or_else(|| format!("{titel} · {art} {name} fehlt oder ist veraltet"))?;
                pruefe(w.next().is_none(), "Schnitt nicht eindeutig.")?;
                Ok(s)
            };
            let st: Vec<_> = l
                .stab
                .iter()
                .filter(|p| {
                    let ab = p.ab as f64;
                    let bis = p.ende as f64;
                    x >= ab
                        && x <= bis
                        && !(o.seite.starts_with("links") && x == ab)
                        && !(o.seite.starts_with("rechts") && x == bis)
                })
                .collect();
            pruefe(
                !st.is_empty() && st.iter().all(|p| p.winkel.is_empty()),
                "Voll verankerte gerade Stäbe ohne gebogene Längsanker erforderlich.",
            )?;
            let mut lagen = [0.; 2];
            for p in &st {
                let y = p.y as f64;
                pruefe(
                    y > 0. && y < h && y != h / 2.,
                    "Stablage außerhalb der getrennten Gurte.",
                )?;
                lagen[usize::from(y > h / 2.)] += PI * (p.d as f64).powi(2) / 4.;
            }
            pruefe(
                lagen.iter().all(|a| *a > 0.),
                "Bewehrung auf beiden Seiten erforderlich.",
            )?;
            let mut namen = vec![];
            let mut linien = vec![];
            for p in &st {
                namen.push(format!("{} Ø{} ({}/{})", p.id, p.d, p.x, p.y));
                linien.push(self.linie(&m, p.d as f64, None)?);
            }
            let mut asw = f64::INFINITY;
            let mut rueck = f64::INFINITY;
            let mut nachbar = vec![];
            for ((&u, &(j, r)), (&w, &(k, t))) in z.stellen.iter().zip(z.stellen.iter().skip(1)) {
                if x < u as f64
                    || x > w as f64
                    || x == u as f64 && o.seite.starts_with("links")
                    || x == w as f64 && o.seite.starts_with("rechts")
                {
                    continue;
                }
                for (index, rect) in [(j, r), (k, t)] {
                    let form = f.bereich(v, index).2;
                    form.kurve(rect)?;
                    let haken = form
                        .haken
                        .as_ref()
                        .ok_or("Bügelhaken geometrisch festlegen.")?;
                    let phi = form.diameter as f64;
                    let rolle = 2.
                        * form
                            .radius
                            .ok_or("Biegeachsenradius fehlt")?
                            .min(haken.links[1])
                            .min(haken.rechts[1]) as f64
                        - phi;
                    pruefe(rolle > 0., "Biegerolle ungültig.")?;
                    let a = PI * phi * phi / (2. * (w - u) as f64);
                    asw = asw.min(a);
                    rueck = rueck.min(self.linie(&m, phi, Some(rolle))?.r);
                    nachbar.push(format!(
                        "{u}–{w} mm · {} Ø{} · D {} mm",
                        form.steel,
                        phi,
                        dez(rolle)
                    ));
                }
            }
            pruefe(
                asw.is_finite() && asw > 0.,
                "Kein belegtes Bügelintervall an der Station.",
            )?;
            nachbar.dedup();
            namen.push(format!(
                "Bügel · {} · Asw/s {} mm²/mm",
                nachbar.join(" / "),
                dez(asw)
            ));
            linien.push(Kurve {
                r: rueck,
                ..m.kurve
            });
            let mut miner = vec![0.; namen.len()];
            let loesen = |s: &Satz| -> R<Spannung> {
                pruefe(
                    [1, 3, 5].iter().all(|&j| s.k[j].abs() < 1e-8),
                    "Vy, Torsion und Mz sind im einachsigen Ermüdungsmodell nicht abgedeckt.",
                )?;
                let (c, mut sigma) = wechselspannung(e, breite, h, &st, s)?;
                let vz = s.k[2] * 1000.;
                let last = if s.k[4] > 0. { 0 } else { 1 };
                let y = |j: usize| {
                    st.iter()
                        .filter(|p| usize::from(p.y as f64 > h / 2.) == j)
                        .map(|p| {
                            let a = if j == 0 { p.y as f64 } else { h - p.y as f64 };
                            a * PI * (p.d as f64).powi(2) / 4.
                        })
                        .sum::<f64>()
                        / lagen[j]
                };
                let d = h - y(last);
                pruefe(
                    m.arm <= 0.9 * d && m.arm <= h - y(0) - y(1) + 1e-6,
                    "Hebelarm überschreitet die verfügbare Gurthöhe.",
                )?;
                let zusatz = vz.abs() * m.cot / 2.;
                let mut band = vec![];
                for p in &st {
                    let j = usize::from(p.y as f64 > h / 2.);
                    band.push(if j == last || s.k[4].abs() < 1e-9 {
                        zusatz / lagen[j]
                    } else {
                        0.
                    });
                }
                sigma.push(vz.abs() / (m.arm * m.cot * asw));
                band.push(0.);
                let druck = vz.abs() * (m.cot + 1. / m.cot) / (breite * m.arm);
                Ok(Spannung {
                    sigma,
                    band,
                    beton: [
                        c[0],
                        c[1],
                        if vz > 0. { druck } else { 0. },
                        if vz < 0. { druck } else { 0. },
                    ],
                })
            };
            let mut min = [f64::INFINITY; 4];
            let mut max = [0f64; 4];
            pruefe(
                o.haeufig[0] != o.haeufig[1],
                "Zwei unterschiedliche häufige Zustände auswählen.",
            )?;
            for n in &o.haeufig {
                let s = finden(n, "SLS_FREQ")?;
                let z = loesen(s)?;
                for j in 0..4 {
                    min[j] = min[j].min(z.beton[j]);
                    max[j] = max[j].max(z.beton[j]);
                }
                b.notiz(format!(
                    "EC2 · {titel} · häufig · {} · {}",
                    s.text(),
                    o.beleg
                ));
            }
            for s in daten.iter().copied().filter(|s| {
                s.art == "SLS_FREQ" && passt(s, x, &o.seite) && !o.haeufig.contains(&s.name)
            }) {
                let z = loesen(s)?;
                pruefe(
                    (0..4).all(|j| z.beton[j] >= min[j] - 1e-7 && z.beton[j] <= max[j] + 1e-7),
                    "Häufige Hülle enthält nicht alle ausgewählten Druckzustände.",
                )?;
            }
            for (j, ort) in ["oben", "unten", "Druckstrebe +Vz", "Druckstrebe −Vz"]
                .into_iter()
                .enumerate()
            {
                let f = m.fcd * if j >= 2 { m.nu } else { 1. };
                let limit = (0.5 * f + 0.45 * min[j]).min(0.9 * f);
                let t = format!(
                    "EC2 · {titel} · (6.77) {ort} · min {} / max {} MPa · Grenze {} · η {}",
                    dez(min[j]),
                    dez(max[j]),
                    dez(limit),
                    dez(max[j] / limit)
                );
                if max[j] > limit {
                    b.fehler(t)
                } else {
                    b.notiz(t)
                }
            }
            let mut gesehen = BTreeSet::new();
            let mut gesamt = 0.;
            for (idx, paar) in o.paare.iter().enumerate() {
                let mut key = paar.fall.clone();
                key.sort();
                pruefe(
                    key[0] != key[1] && gesehen.insert(key) && belegt(&paar.quelle),
                    "Doppelte Wechselpaare zusammenfassen und Quelle angeben.",
                )?;
                let n = zyklen(&paar.anzahl)?;
                gesamt += n;
                let u = finden(&paar.fall[0], "ULS_FAT")?;
                let v = finden(&paar.fall[1], "ULS_FAT")?;
                pruefe(
                    u.k.iter().zip(v.k).any(|(a, b)| (a - b).abs() > 1e-8),
                    "Identische Zustände ergeben keinen Lastwechsel.",
                )?;
                let a = loesen(u)?;
                let c = loesen(v)?;
                let titel = format!("{titel} · Klasse {} · n {n}", idx + 1);
                b.notiz(format!(
                    "EC2 · {titel} · {} ↔ {} · {}",
                    u.text(),
                    v.text(),
                    paar.quelle
                ));
                for j in 0..namen.len() {
                    let hoch = (a.sigma[j] + a.band[j])
                        .abs()
                        .max((c.sigma[j] + c.band[j]).abs())
                        .max(a.sigma[j].abs())
                        .max(c.sigma[j].abs());
                    let mut hub = (a.sigma[j] - c.sigma[j]).abs() + (a.band[j] - c.band[j]).abs();
                    if j + 1 == namen.len() && u.k[2] * v.k[2] < 0. {
                        hub = a.sigma[j].max(c.sigma[j]);
                    }
                    let d = linien[j].schaden(hub, n);
                    pruefe(d.is_finite(), "Schädigung numerisch nicht auswertbar.")?;
                    miner[j] += d;
                    let t=format!("EC2 · {titel} · {} · σ {} / {} + Zugband {} / {} MPa · Δσ {} MPa · |σ|max {} MPa · Dᵢ {:.6e}",namen[j],dez(a.sigma[j]),dez(c.sigma[j]),dez(a.band[j]),dez(c.band[j]),dez(hub),dez(hoch),d);
                    if hoch > m.fy {
                        b.fehler(format!("Streckgrenze überschritten · {t}"))
                    } else {
                        b.notiz(t)
                    }
                }
            }
            for (j, k) in linien.into_iter().enumerate() {
                let d = miner[j];
                let t=format!("EC2 · {titel} · {} · Σn {gesamt} · N* {} · k1/k2 {}/{} · ΔσRd {} MPa · Δσequ(N*) {} MPa · Miner D {:.8e} < 1 erforderlich",namen[j],k.n,k.a,k.b,dez(k.r),dez(k.aequivalent(d)),d);
                if kritisch.1.is_empty() || d > kritisch.0 {
                    kritisch = (d, t.clone());
                }
                if d >= 1. {
                    b.fehler(t)
                } else {
                    b.notiz(t)
                }
            }
        }
        for s in daten.iter().filter(|s| s.art == "ULS_FAT") {
            if !self.schnitte.iter().any(|o| {
                passt(s, zahl(&o.station).unwrap_or(-1.), &o.seite)
                    && o.paare.iter().any(|p| p.fall.contains(&s.name))
            }) {
                b.fehlt(&format!("6.8 · {} nicht im Kollektiv", s.text()));
            }
        }
        b.notiz(format!("EC2 · 6.8 · maßgebender Stahl · {}", kritisch.1));
        b.notiz(format!("EC2 · 6.8 · Stand {} · Zustand II · Δσ längs als Summe der absoluten Änderungen aus N/My und Zugband · Miner nur für Stahl · Beton mit häufiger Hülle",self.stand));
        b.fehlt("6.8 · Vollständigkeit des Betriebskollektivs, Zählung, lokale Kerben, Endverankerung und Zwischenstationen fachlich prüfen");
        Ok(())
    }
}
struct Spannung {
    sigma: Vec<f64>,
    band: Vec<f64>,
    beton: [f64; 4],
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn miner_und_knick() {
        let k = Kurve {
            n: 1e6,
            a: 5.,
            b: 9.,
            r: 100.,
        };
        let d = k.schaden(50., 512e6) + k.schaden(200., 31250.);
        assert_eq!(d, 2.);
        assert_eq!(k.schaden(100., 1e6), 1.);
        assert_eq!(k.aequivalent(1. / 512.), 50.);
        assert_eq!(k.aequivalent(32.), 200.);
        assert_eq!(k.schaden(0., 2e9), 0.);
        assert!(zyklen("1,2").is_err());
    }
    #[test]
    fn richtung_und_element() {
        let s = Satz {
            name: "Z".into(),
            art: "ULS_FAT".into(),
            x: 1200.,
            seite: "links (x−) E2".into(),
            k: [0.; 6],
        };
        assert!(passt(&s, 1200., "links"));
        assert!(!passt(&s, 1200., "rechts"));
        assert!(!passt(&s, 1200., "links (x−) E3"));
        assert!(!passt(&s, 1201., "links"));
    }
}
#[cfg(test)]
pub(crate) fn probe(de: bool) -> Plan {
    let mut p = Plan {
        profil: if de { DE } else { AT }.into(),
        quelle: "Synthetischer Vergleich EC2 6.8 · keine nationale Bestätigung".into(),
        stahl: "Teststahl ohne Schweißung · Testversuch".into(),
        umgebung: NORMAL.into(),
        alter: "28".into(),
        reife: "0.25".into(),
        schnitte: vec![Ort {
            station: "3020".into(),
            seite: "innen".into(),
            haeufig: ["H1".into(), "H2".into()],
            beleg: "Hülle über zehn Jahre · synthetisch".into(),
            paare: [("F1", "F2", "100000"), ("F1", "F3", "200000")]
                .map(|(a, b, n)| Paar {
                    fall: [a.into(), b.into()],
                    anzahl: n.into(),
                    quelle: "Testkollektiv · gezählt".into(),
                })
                .to_vec(),
        }],
        ..Default::default()
    };
    if !de {
        for ((key, _), v) in FELDER.into_iter().zip([
            "1.5", "1.15", "1", "0.85", "0.6", "1000000", "150", "150", "5", "9", "0.45",
        ]) {
            p.parameter.insert(key.into(), v.into());
        }
    }
    p
}
#[cfg(test)]
impl Plan {
    pub(crate) fn bestaetigen(&mut self, e: &Eingabe, f: &Feld, bl: &Blatt) {
        self.stand = stand(self, e, f, &f.entwurf, bl);
    }
}
