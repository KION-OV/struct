//! EC2, erste Generation. Horizontale Verbundfugen im lokalen Rechteck.
use crate::{
    fach::{Feld, Layout, Vorgabe},
    norm::Bericht,
    planblatt::Blatt,
};
use eframe::egui;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::f64::consts::PI;
mod sicht;
pub(crate) use sicht::zeigen;
#[cfg(test)]
mod tests;
type R<T> = Result<T, String>;
const DE: &str = "DE · DIN NA 2013 + A1 · Generation 1";
const AT: &str = "AT · ÖNORM · Generation 1";
const ART: [&str; 4] = ["Sehr glatt", "Glatt", "Rau", "Verzahnt"];
const LAST: [&str; 3] = [
    "Statisch",
    "Dynamisch / Ermüdung",
    "Gerissen · ohne Adhäsion",
];
const ANKER: [&str; 3] = [
    "Gerade bis Tangente",
    "Mit Eckbogen nach Beleg",
    "Keine Anrechnung",
];
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Eingabe {
    profil: String,
    quelle: String,
    stahl: String,
    fyk: String,
    gs: String,
    gc: String,
    acc: String,
    act: String,
    zonen: Vec<Zone>,
    stand: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Zone {
    name: String,
    von: String,
    bis: String,
    oben: String,
    beton: String,
    art: String,
    beleg: String,
    f5: Option<bool>,
    sand: String,
    korn: String,
    c: String,
    mu: String,
    nu: String,
    anker: String,
    lo: String,
    lu: String,
    anteil: String,
    sx: String,
    sy: String,
    minimum: String,
    detail: String,
    faelle: Vec<Last>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Last {
    lauf: Option<String>,
    name: String,
    quelle: String,
    art: String,
    v: String,
    beta: String,
    z: String,
    sigma: String,
    zuschlag: String,
}
fn stand(e: &Eingabe, bl: &Blatt, f: &Feld, v: &Vorgabe) -> String {
    let mut q = e.clone();
    q.stand.clear();
    format!(
        "{:x}",
        Sha256::digest(
            serde_json::to_vec(&(
                "6.2.5/1",
                q,
                &bl.land,
                &bl.bundesland,
                &bl.grundlage,
                &bl.beton,
                &bl.exposition,
                &f.quelle,
                &f.laengs,
                &f.aussparungen,
                v,
                &f.lauf
            ))
            .unwrap()
        )
    )
}
fn ok(x: bool, m: &str) -> R<()> {
    if x {
        Ok(())
    } else {
        Err(m.into())
    }
}
fn beleg(t: &str) -> bool {
    (5..=1000).contains(&t.trim().len())
}
fn n(t: &str, k: &str, a: f64, b: f64) -> R<f64> {
    t.trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|x| (a..=b).contains(x))
        .ok_or_else(|| format!("{k} · Wert zwischen {a} und {b} erforderlich"))
}
fn beton(t: &str) -> R<(f64, f64)> {
    let t = t.replace(' ', "").to_uppercase();
    [
        (12, 15, 1.1),
        (16, 20, 1.3),
        (20, 25, 1.5),
        (25, 30, 1.8),
        (30, 37, 2.),
        (35, 45, 2.2),
        (40, 50, 2.5),
        (45, 55, 2.7),
        (50, 60, 2.9),
    ]
    .into_iter()
    .find(|&(fc, cube, _)| t == format!("C{fc}/{cube}"))
    .map(|(fc, _, ft)| (fc as f64, ft))
    .ok_or("Normalbeton C12/15 bis C50/60 nach Tabelle 3.1 angeben.".into())
}
impl Zone {
    fn grenzen(&self, f: &Feld) -> R<(i32, i32)> {
        let x = |t: &str| {
            t.trim()
                .parse::<i32>()
                .map_err(|_| "Stationen in ganzen mm angeben.".to_string())
        };
        let (a, b) = (x(&self.von)?, x(&self.bis)?);
        ok(
            a >= 0 && a < b && b <= f.quelle.laenge(),
            "Bereich außerhalb der Trägerachse oder leer.",
        )?;
        Ok((a, b))
    }
    fn rau(&self, de: bool) -> R<[f64; 3]> {
        let i = ART
            .iter()
            .position(|&a| a == self.art)
            .ok_or("Oberfläche klassifizieren.")?;
        ok(
            beleg(&self.beleg),
            "Herstellung, Messprotokoll und Fundstelle zur Rauigkeit angeben.",
        )?;
        if de {
            ok(
                self.f5 == Some(false) || i == 0 && self.f5 == Some(true),
                "Unbehandelte Oberfläche ab F5 nur sehr glatt ansetzen. Konsistenz bestätigen.",
            )?;
            if i >= 2 {
                n(
                    &self.sand,
                    "Mittlere Rautiefe im Sandflächenverfahren",
                    if i == 2 { 1.5 } else { 3. },
                    100.,
                )?;
                if i == 3 {
                    n(&self.korn, "Größtkorn", 16., 100.)?;
                }
            }
            Ok([
                [0., 0.5, 0.],
                [0.2, 0.6, 0.2],
                [0.4, 0.7, 0.5],
                [0.5, 0.9, 0.7],
            ][i])
        } else {
            Ok([
                n(&self.c, "c", 0., [0.1, 0.2, 0.4, 0.5][i])?,
                n(&self.mu, "μ", 0.01, [0.5, 0.6, 0.7, 0.9][i])?,
                n(&self.nu, "ν", 0., 1.)?,
            ])
        }
    }
}
struct Material {
    fy: f64,
    fc: f64,
    ft: f64,
}
impl Eingabe {
    fn material(&self, bl: &Blatt, f: &Feld, q: &Zone) -> R<Material> {
        let de = bl.land == "DE";
        ok(
            (de && self.profil == DE || bl.land == "AT" && self.profil == AT)
                && beleg(&self.quelle)
                && beleg(&bl.grundlage)
                && !bl.bundesland.trim().is_empty()
                && !self.stahl.trim().is_empty(),
            "Planblatt, Land, Generation 1, Ausgaben, Materialbeleg und Stahlsorte angeben.",
        )?;
        let (fc, ft) = beton(&bl.beton)?;
        let (cc, ct) = beton(&q.beton)?;
        let fy = n(&self.fyk, "fyk", 400., 600.)?;
        let gs = n(&self.gs, "γs", 1., 2.)?;
        let gc = n(&self.gc, "γc", 1., 2.)?;
        let (ac, at) = if de {
            (0.85, 0.85)
        } else {
            (n(&self.acc, "αcc", 0.1, 1.)?, n(&self.act, "αct", 0.1, 1.)?)
        };
        if let Some(ec) = bl.profil(f).ec2.get(&bl.land).filter(|e| e.aktiv) {
            for (k, x) in [
                ("fyk", fy),
                ("gs", gs),
                ("gc", gc),
                ("fck", fc),
                ("acc", ac),
            ] {
                ok(
                    (ec.n(k)? - x).abs() < 1e-7,
                    &format!("{k} widerspricht dem aktiven EC2-Profil."),
                )?;
            }
        }
        Ok(Material {
            fy: fy / gs,
            fc: ac * fc.min(cc) / gc,
            ft: at * ft.min(ct) / gc,
        })
    }
}
fn kombis(f: &Feld, bl: &Blatt) -> R<Vec<String>> {
    let Some(l) = &f.lauf else { return Ok(vec![]) };
    l.validieren()?;
    let p = &f.quelle.plan;
    let r = &f.quelle.request;
    ok(
        l.projekt == r.project_id
            && (l.revision == r.revision_id
                || (p.revision_digest.is_some()
                    && l.revision
                        .strip_prefix(&r.revision_id)
                        .and_then(|s| s.strip_prefix(" · Stand "))
                        .is_some_and(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()))))
            && p.revision_digest.as_ref().is_none_or(|d| {
                l.snapshot == crate::planauftrag::snapshot(&l.projekt, &l.modell, &l.revision, d)
            })
            && (p.snapshot_hash.is_empty()
                || p.snapshot_hash == l.snapshot && p.model_id == l.modell),
        "STRUCT · Projekt, Revision oder Snapshot weicht ab.",
    )?;
    ok(
        l.id == p.member_id
            && l.schnitt == p.section_mm
            && p.sections_mm.is_empty()
            && l.welt().map(|a| a[2]) == p.axis_mm.map(|a| a[2])
            && l.achse.map(|a| [a[0], a[1]]) == p.axis_mm.map(|a| [a[0], a[1]])
            && p.ffb_versatz_mm.is_none(),
        "STRUCT · Träger, Achse oder Querschnitt weicht ab.",
    )?;
    let Some(d) = &l.design else {
        return Ok(vec![]);
    };
    ok(
        d.country == bl.land && d.region.trim() == bl.bundesland.trim() && d.generation == 1,
        "STRUCT · Land, Region oder Generation abweichend.",
    )?;
    let data = serde_json::to_value(d).map_err(|e| e.to_string())?;
    let names: Vec<_> = data["combinations"]
        .as_array()
        .ok_or("STRUCT · Kombinationen fehlen.")?
        .iter()
        .filter(|x| x["kind"] == "ULS_STR")
        .filter_map(|x| x["case"].as_str().map(String::from))
        .collect();
    ok(
        !names.is_empty() && l.schnitte.is_some(),
        "STRUCT · ULS_STR mit Stationswerten erforderlich.",
    )?;
    Ok(names)
}
fn referenz(f: &Feld, name: &str, a: i32, b: i32) -> R<(f64, String)> {
    let l = f.lauf.as_ref().ok_or("STRUCT fehlt.")?;
    let fall = l
        .schnitte
        .as_ref()
        .and_then(|d| d.cases.iter().find(|p| p.case == name))
        .ok_or("Keine STRUCT-Stationen zum Fall.")?;
    let mut max: Option<&crate::schnittkraft::Probe> = None;
    for p in &fall.samples {
        let x = p.x_m * 1000.;
        if x < a as f64 - 1e-5 || x > b as f64 + 1e-5 {
            continue;
        }
        ok(
            p.values[1].abs() < 1e-6 && p.values[3].abs() < 1e-6,
            "Vy oder Torsion erfordert weiteren Fugenschubnachweis.",
        )?;
        if max.is_none_or(|m| p.values[2].abs() > m.values[2].abs()) {
            max = Some(p)
        }
    }
    let p = max.ok_or("Keine STRUCT-Station im Abschnitt. Bereich oder Stationsraster prüfen.")?;
    Ok((p.values[2].abs(),format!("STRUCT {} · größtes geliefertes |Vz| bei {:.3} mm {} E{} · N/Vy/Vz/Mt/My/Mz {} kN, kNm",l.run,p.x_m*1000.,p.seite(),p.element_index,crate::schnittkraft::vektor(&p.values))))
}

struct Anschluss {
    as_m: f64,
    ort: String,
}
fn laengen(form: &Vorgabe, r: [f32; 4], y: f64, bogen: bool) -> R<[f64; 2]> {
    let k = form.kurve(r)?;
    let h = form.haken.as_ref().ok_or("Haken fehlen.")?;
    ok(
        !h.seitlich,
        "Seitlicher Bügelschluss · kein durchgehendes Schenkelpaar im Modell.",
    )?;
    let [l, t, re, u] = r.map(f64::from);
    let radius = form.radius.ok_or("Radius fehlt.")? as f64;
    let mut schenk = [false; 2];
    for teil in k.teile {
        if let crate::bogen::Teil::Linie(a, b) = teil {
            if (a[0] - b[0]).abs() < 1e-6 && a[1].min(b[1]) < y && a[1].max(b[1]) > y {
                for (i, x) in [l, re].into_iter().enumerate() {
                    if (a[0] - x).abs() < 1e-6 {
                        schenk[i] = true;
                    }
                }
            }
        }
    }
    ok(
        schenk == [true, true],
        "Fuge außerhalb der beiden geraden Bügelschenkel oder im Bogen.",
    )?;
    let mut d = [y - t - radius, u - radius - y];
    if bogen {
        // Enden an der ersten Hakentangente bzw. in der Mitte des gemeinsamen Querstegs.
        for (i, x) in d.iter_mut().enumerate() {
            let gap = if (i == 1) == h.unten {
                h.abstand as f64
            } else {
                0.
            };
            *x += PI * radius / 2. + (re - l - gap) / 2. - radius;
        }
    }
    Ok(d)
}
struct System<'a> {
    e: &'a Eingabe,
    bl: &'a Blatt,
    f: &'a Feld,
    v: &'a Vorgabe,
    z: &'a Layout,
}
impl System<'_> {
    fn stahl(&self, q: &Zone, [a, b]: [i32; 2], y: f64, bericht: &mut Bericht) -> R<Anschluss> {
        ok(
            ANKER.contains(&q.anker.as_str()) && beleg(&q.detail),
            "Ankerart und Beleg für Verankerung, Abstände und freie Stahlreserve angeben.",
        )?;
        if q.anker == ANKER[2] {
            return Ok(Anschluss {
                as_m: 0.,
                ort: "ohne Stahl".into(),
            });
        }
        let [lo, lu] = [
            n(&q.lo, "lbd oben", 1., 10000.)?,
            n(&q.lu, "lbd unten", 1., 10000.)?,
        ];
        let anteil = n(&q.anteil, "Freier Anteil in %", 0.01, 100.)? / 100.;
        let sx = n(&q.sx, "s längs", 1., 5000.)?;
        let sy = n(&q.sy, "s quer", 1., 5000.)?;
        let mut liste = Vec::new();
        // Halboffene Zuordnung verhindert Doppelzählung an Abschnittsgrenzen.
        for (&x, &(i, r)) in self.z.stellen.range(a..b) {
            let (name, _, form) = self.f.bereich(self.v, i);
            let d = form.diameter as f64;
            let pruefung = || -> R<[f64; 2]> {
                ok(
                    form.steel.trim() == self.e.stahl.trim(),
                    "Stahlsorte stimmt nicht überein.",
                )?;
                let ab = laengen(form, r, y, q.anker == ANKER[1])?;
                ok(
                    ab[0] >= lo && ab[1] >= lu,
                    &format!(
                        "Anker oben/unten {:.2}/{:.2} mm zu kurz für {lo}/{lu} mm.",
                        ab[0], ab[1]
                    ),
                )?;
                ok((r[2] - r[0]) as f64 <= sy, "Querabstand zu groß.")?;
                Ok(ab)
            };
            match pruefung() {
                Ok([o, u]) => liste.push((
                    x,
                    d,
                    format!(
                        "{name} · x {x} · 2 Ø{d} · quer {:.2} · Anker oben/unten {o:.2}/{u:.2} mm",
                        r[2] - r[0]
                    ),
                )),
                Err(msg) => bericht.notiz(format!(
                    "6.2.5 · {} · x {x} mm · ausgeschlossen · {msg}",
                    q.name
                )),
            }
        }
        ok(
            !liste.is_empty(),
            "Keine ausreichend verankerten Bügel. Detail korrigieren oder ohne Stahl prüfen.",
        )?;
        let mut kritisch = Anschluss {
            as_m: f64::INFINITY,
            ort: String::new(),
        };
        for (i, (x, d, text)) in liste.iter().enumerate() {
            let links = if i == 0 {
                2. * f64::from(x - a)
            } else {
                f64::from(x - liste[i - 1].0)
            };
            let rechts = liste
                .get(i + 1)
                .map_or(2. * f64::from(b - x), |p| f64::from(p.0 - x));
            let s = links.max(rechts);
            let as_m = anteil * 2. * PI * d * d / 4. * 1000. / s;
            if s > sx {
                bericht.fehler(format!(
                    "6.2.5 · {} · x {x} mm · Raster inkl. doppeltem Randabstand {s} > {sx} mm.",
                    q.name
                ))
            }
            if as_m < kritisch.as_m {
                kritisch = Anschluss {
                    as_m,
                    ort: format!("x {x} mm"),
                }
            }
            bericht.notiz(format!(
                "6.2.5 · {} · {text} · s angesetzt {s} mm · verfügbar {as_m:.2} mm²/m",
                q.name
            ))
        }
        Ok(kritisch)
    }
    fn zone(&self, q: &Zone, namen: &[String], b: &mut Bericht) -> R<()> {
        let f = self.f;
        let (a, end) = q.grenzen(f)?;
        let mut prev = [0, f.quelle.plan.section_mm[0], f.quelle.plan.section_mm[1]];
        for &p in &f.quelle.plan.sections_mm {
            ok(
                prev[0] >= end || p[0] <= a || prev[1..] == p[1..],
                "Veränderlicher Querschnitt im Abschnitt.",
            )?;
            prev = p;
        }
        let [breite, hoehe] = f.quelle.schnitt(a);
        let w = breite as f64;
        let h = hoehe as f64;
        let y = n(&q.oben, "Aufbeton", 1., h - 1.)?;
        let holes = f.oeffnungen();
        ok(
            holes.len()
                == f.aussparungen
                    .lines()
                    .filter(|l| !l.trim().is_empty())
                    .count()
                && holes
                    .iter()
                    .all(|(_, p)| p[0] > end as f64 || p[1] < a as f64)
                && f.quelle
                    .plan
                    .exclusions_mm
                    .iter()
                    .all(|(_, x, z)| *x > end || *z < a),
            "Aussparung oder Sperrbereich · ungestörte Fugenfläche nicht belegt.",
        )?;
        let m = self.e.material(self.bl, f, q)?;
        let de = self.bl.land == "DE";
        let [c, mu, nu] = q.rau(de)?;
        let minimum = n(&q.minimum, "Zusätzliche Mindestvorgabe mm²/m", 0., 1e6)?;
        b.notiz(format!("6.2.5 · {} · x {a}–{end} mm · bᵢ {w} × h {h} mm · Aufbeton {y} mm {} auf {} · schwächerer Beton fcd {:.4}, fctd {:.4} MPa · {} · c {c}, μ {mu}, ν {nu} · {} · {}",q.name,q.beton,self.bl.beton,m.fc,m.ft,q.art,q.beleg,if de{format!("unbehandelt ≥ F5 {} · Rautiefe {} mm · dg {} mm",if q.f5==Some(true){"ja"}else{"nein"},q.sand,q.korn)}else{"AT · Projektansatz".into()}));
        let st = self.stahl(q, [a, end], y, b)?;
        b.notiz(format!("6.2.5 · {} · {} · 90° · {} · min. {:.2} mm²/m an {} · Projektminimum {minimum} mm²/m · {}",q.name,q.anker,if q.anker==ANKER[2]{"ρ = 0".into()}else{format!("lbd oben/unten {}/{} mm · Anteil {} % · max. längs/quer {}/{} mm",q.lo,q.lu,q.anteil,q.sx,q.sy)},st.as_m,st.ort,q.detail));
        ok(
            !q.faelle.is_empty() && q.faelle.len() <= 256,
            "1 bis 256 ULS_STR-Fälle anlegen.",
        )?;
        for name in namen {
            ok(
                q.faelle.iter().any(|l| &l.name == name),
                &format!("STRUCT · {name} fehlt."),
            )?;
        }
        let mut worst = (f64::NEG_INFINITY, "");
        for (i, l) in q.faelle.iter().enumerate() {
            ok(
                !l.name.trim().is_empty()
                    && l.name.trim() == l.name
                    && !q.faelle[..i].iter().any(|p| p.name == l.name)
                    && beleg(&l.quelle)
                    && LAST.contains(&l.art.as_str()),
                "Fallnamen eindeutig vergeben und Einwirkung mit Quelle belegen.",
            )?;
            ok(
                l.lauf
                    == f.lauf
                        .as_ref()
                        .filter(|_| !namen.is_empty())
                        .map(|r| r.run.clone()),
                "Herkunft oder Rechenlauf geändert. Betroffene Fälle entfernen und neu zuordnen.",
            )?;
            let v = n(&l.v, "|Vz| in kN", 0., 1e8)?;
            let quelle = if !namen.is_empty() {
                ok(
                    namen.contains(&l.name),
                    "Nur klassifizierte STRUCT-Fälle ULS_STR verwenden.",
                )?;
                let (vz, text) = referenz(f, &l.name, a, end)?;
                ok(
                    v + 1e-8 >= vz,
                    &format!("{} · |Vz| kleiner als STRUCT {:.6} kN.", l.name, vz),
                )?;
                text
            } else {
                "Externe ULS_STR-Hülle".into()
            };
            let beta = n(&l.beta, "β", 0., 1.)?;
            let z = n(&l.z, "z", 1., h - 0.01)?;
            let sigma = n(&l.sigma, "σn", -100., 0.6 * m.fc)?;
            ok(sigma < 0.6 * m.fc, "σn muss kleiner als 0,6 fcd sein.")?;
            let extra = n(&l.zuschlag, "Zusatzschub in MPa", 0., 100.)?;
            let ed = beta * v * 1000. / (z * w) + extra;
            let ce = if sigma < 0. || l.art != LAST[0] {
                0.
            } else {
                c
            };
            let haft = ce * m.ft;
            let reib = mu * sigma;
            let rho = st.as_m / (1000. * w);
            let sehr = de && q.art == ART[0];
            let stahl = if sehr { 0. } else { rho * m.fy * mu };
            let grenze = if sehr { 0.1 * m.fc } else { 0.5 * nu * m.fc };
            let rd = (haft + reib + stahl).min(grenze);
            let bedarf = ((ed - haft - reib).max(0.) * w * 1000. / (mu * m.fy)).max(minimum);
            let label = format!("6.2.5 · {} · {}", q.name, l.name);
            b.notiz(format!("{label} · {} · {} · {quelle} · (6.24) β {beta} × {v} kN × 1000 / ({z} × {w}) + {extra} = {ed:.5} MPa · (6.25) σn {sigma} MPa · c eff {ce} · ρ {rho:.7} · fyd {:.3} MPa · Haftung {haft:.5} + Reibung {reib:.5} + Stahl {stahl:.5} · Grenze {grenze:.5} · vRdi {rd:.5} MPa · {}",l.art,l.quelle,m.fy,if sehr{"DE · nur Reibung bis 0,1 fcd · Stahl unwirksam".into()}else{format!("As erforderlich inkl. Minimum {bedarf:.2} mm²/m · vorhanden {:.2} mm²/m",st.as_m)}));
            if ed > rd + 1e-10 || minimum > st.as_m {
                b.fehler(format!("{label} · vEdi {ed:.6} / vRdi {rd:.6} MPa · Mindestvorgabe {minimum} / vorhanden {:.2} mm²/m · {}",st.as_m,if ed>grenze||sehr{"Fugenansatz ändern. Mehr Stahl allein genügt nicht.".to_string()}else{format!("Anschlussdefizit {:.2} mm²/m",(bedarf-st.as_m).max(0.))}))
            }
            if ed - rd > worst.0 {
                worst = (ed - rd, &l.name)
            }
            if sigma < 0. {
                b.fehlt(&format!(
                    "{label} · Normalzug und Interaktion mit dem Stahlanteil separat nachweisen."
                ))
            }
            if l.art == LAST[1] {
                b.fehlt(&format!("{label} · Zyklischen Nachweis gesondert führen."))
            }
        }
        b.notiz(format!(
            "6.2.5 · {} · geringste Reserve {:.6} MPa · {} · abschnittsweise Hülle",
            q.name, -worst.0, worst.1
        ));
        Ok(())
    }
}

fn rechnen(sys: &System<'_>, b: &mut Bericht) -> R<()> {
    let System { e, bl, f, v, z } = *sys;
    ok(
        !e.zonen.is_empty() && e.zonen.len() <= 64,
        "1 bis 64 Fugenabschnitte anlegen.",
    )?;
    let neu = f.layout(v)?;
    ok(
        neu.stellen == z.stellen && neu.konflikte.is_empty() && z.konflikte.is_empty(),
        "Layout veraltet oder Bügelkonflikte vorhanden.",
    )?;
    let namen = kombis(f, bl)?;
    if let Some(l) = &f.lauf {
        if !l.geprueft {
            b.fehlt("6.2.5 · STRUCT-Analyse fachlich prüfen.")
        }
        if l.design.is_none() {
            b.fehlt("6.2.5 · Altbericht ohne designBasis. Einstufung der externen Hüllen prüfen.")
        }
    }
    b.notiz(format!(
        "6.2.5 · {} · {} · {} · {} · {} · {} · fyk {} MPa · γs {} · γc {} · αcc/αct {}",
        e.profil,
        bl.bundesland,
        bl.grundlage,
        e.quelle,
        f.quelle.plan.member_id,
        e.stahl,
        e.fyk,
        e.gs,
        e.gc,
        if bl.land == "DE" {
            "0,85/0,85 · NA 3.1.6, 6.2.2 (6), 6.2.5".into()
        } else {
            format!("{}/{}", e.acc, e.act)
        }
    ));
    for (i, q) in e.zonen.iter().enumerate() {
        ok(
            !q.name.trim().is_empty()
                && !e.zonen[..i].iter().any(|u| u.name.trim() == q.name.trim()),
            "Eindeutige Abschnittsnamen erforderlich.",
        )?;
        let (a, end) = q.grenzen(f)?;
        for other in &e.zonen[..i] {
            let (x, y) = other.grenzen(f)?;
            ok(
                end <= x || y <= a,
                "Überlappende Abschnitte · Mehrfachnutzung der Anschlüsse ausgeschlossen.",
            )?;
        }
        if let Err(m) = sys.zone(q, &namen, b) {
            b.fehler(format!("6.2.5 · {} · {m}", q.name));
        }
    }
    b.fehlt("6.2.5 · Ausführung der Oberfläche, Ankerdetail, Verfügbarkeit neben Querkraft und vollständige Abschnittshüllen fachlich prüfen.");
    if bl.land == "AT" {
        b.fehlt("6.2.5 · Nationale Anwendbarkeit und Parameter mit der angegebenen ÖNORM-Ausgabe prüfen.")
    }
    Ok(())
}
pub(crate) fn pruefen(e: &Eingabe, bl: &Blatt, f: &Feld, v: &Vorgabe, z: &Layout, b: &mut Bericht) {
    if e.stand != stand(e, bl, f, v) {
        b.fehler(
            "6.2.5 · Nachweis offen. Planstand, Hüllen, Bügel und Belege neu zuordnen.".into(),
        );
        b.notiz("6.2.5 · Unbestätigte Vorschau · keine Freigabe".into());
    } else {
        b.notiz(format!("6.2.5 · Prüfstand {} · keine Freigabe", e.stand));
    }
    if let Err(m) = rechnen(&System { e, bl, f, v, z }, b) {
        b.fehler(format!("6.2.5 · {m}"))
    }
}
