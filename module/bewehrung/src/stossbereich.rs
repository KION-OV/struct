//! EC2 8.7. Ergänzt die Grundprüfung der tatsächlich eingetragenen Übergreifungen.
use crate::{
    fach::{Feld, Layout, Vorgabe},
    laengs::{Bilanz, Detail, Position, Verbindung},
    norm::Bericht,
    planblatt::Blatt,
};
use eframe::egui;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::f64::consts::PI;
type R<T> = Result<T, String>;
const DE: &str = "DE · DIN NA · Tabelle 8.3DE";
const AT: &str = "AT · EN 8.7 mit Projektfestlegungen";
const ZUG: &str = "Zug";
const DRUCK: &str = "Nur Druck";
const EPS: f64 = 1e-7;
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Eingabe {
    profil: String,
    ausgabe: String,
    stahl: String,
    fyk: String,
    gs: String,
    gc: String,
    alpha_ct: String,
    at_limit: String,
    at_rolle: String,
    stoesse: Vec<Satz>,
    stand: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Satz {
    links: String,
    rechts: String,
    art: String,
    beleg: String,
    kombi: String,
    herkunft: String,
    sigma: String,
    verbund: String,
    zone: String,
    zugelassen: bool,
    alpha_at: String,
    anteil_at: String,
    min_at: String,
    quer_at: String,
}
fn passt(s: &Satz, l: &str, r: &str) -> bool {
    s.links == l && s.rechts == r
}
fn stand(e: &Eingabe, bl: &Blatt, f: &Feld, v: &Vorgabe) -> String {
    let mut q = e.clone();
    q.stand.clear();
    format!(
        "{:x}",
        Sha256::digest(
            serde_json::to_vec(&(
                "EC2-8.7/1",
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
                f.lauf.as_ref().map(|l| &l.dateihash)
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
fn wert(t: &str, name: &str, a: f64, b: f64) -> R<f64> {
    t.trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|x| (a..=b).contains(x))
        .ok_or_else(|| format!("{name} · Eingabe von {a:.3} bis {b:.3} erforderlich"))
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
    .ok_or("Normalbeton C12/15 bis C50/60 nach Tabelle 3.1 erforderlich.".into())
}
fn area(d: i32) -> f64 {
    PI * (d as f64).powi(2) / 4.
}
fn mitte(s: &Verbindung) -> f64 {
    (s.bis + s.von) as f64 / 2.
}
fn lang(s: &Verbindung) -> f64 {
    (s.bis - s.von) as f64
}
fn stab<'a>(l: &'a Bilanz, id: &str) -> R<&'a Position> {
    l.stab
        .iter()
        .find(|p| p.id == id)
        .ok_or_else(|| format!("{id} · Stab fehlt"))
}
fn alpha_de(zug: bool, d: i32, rho: f64) -> f64 {
    if !zug {
        1.
    } else {
        match (d < 16, rho <= 33. + EPS) {
            (true, true) => 1.2,
            (false, false) => 2.,
            _ => 1.4,
        }
    }
}
fn versetzt(s: &Verbindung, t: &Verbindung) -> bool {
    let frei = s.von.max(t.von) - s.bis.min(t.bis);
    frei as f64 + EPS >= 0.3 * lang(s).max(lang(t))
}
fn licht(a: &Position, b: &Position) -> f64 {
    ((a.x - b.x) as f64).hypot((a.y - b.y) as f64) - (a.d + b.d) as f64 / 2.
}
// Ein durch Übergreifungen fortgesetzter Strang darf im Nenner nur einmal vorkommen.
fn strang<'a>(l: &'a Bilanz, p: &'a Position) -> R<&'a str> {
    let mut id = p.id.as_str();
    for _ in 0..=l.stoesse.len() {
        if let Some(s) = l.stoesse.iter().find(|s| s.rechts == id) {
            id = &s.links
        } else {
            return Ok(id);
        }
    }
    Err("Zyklische Stoßzuordnung".into())
}
struct Gruppe {
    rho: f64,
    mehrlagig: bool,
    abstand: f64,
    zahl: usize,
}
fn anteil(
    l: &Bilanz,
    s: &Verbindung,
    bedarf: &crate::laengs::Bedarf,
    h: i32,
    de: bool,
    b: &mut Bericht,
) -> R<Gruppe> {
    let a = stab(l, &s.links)?;
    let c = stab(l, &s.rechts)?;
    let y = a.y;
    ok(
        y == c.y && a.d == c.d && 2 * y != h,
        "Nur gleich dicke Stäbe derselben horizontalen Lage außerhalb der Mittelachse.",
    )?;
    let mut abschnitte = vec![s.von, s.bis];
    let mut stoss = BTreeMap::new();
    let mut abstand = f64::INFINITY;
    let mut mehrlagig = false;
    for p in &l.stab {
        if p.von >= s.bis || p.bis <= s.von {
            continue;
        }
        if p.y != y {
            if (2 * p.y < h) == (2 * y < h) {
                mehrlagig = true;
            }
            continue;
        }
        if p.id != a.id && p.id != c.id {
            abstand = abstand.min(licht(p, a)).min(licht(p, c));
        }
        for x in [p.ab, p.ende] {
            if x > s.von && x < s.bis {
                abschnitte.push(x)
            }
        }
    }
    for t in &l.stoesse {
        let p = stab(l, &t.links)?;
        let q = stab(l, &t.rechts)?;
        if p.y != y {
            continue;
        }
        let delta = (mitte(s) - mitte(t)).abs();
        let mit = if de {
            !versetzt(s, t)
        } else {
            delta <= 0.65 * lang(s) + EPS
        };
        if mit {
            ok(
                p.d == q.d && p.y == q.y,
                "Wechselnder Stabdurchmesser oder Lagenwechsel im Stoßsatz.",
            )?;
            let id = strang(l, p)?;
            ok(
                stoss.insert(id, area(p.d)).is_none(),
                "Mehrere Übergreifungen desselben Strangs im Stoßsatz.",
            )?;
        }
        if t.links == s.links {
            continue;
        }
        let gap = t.von.max(s.von) - t.bis.min(s.bis);
        let min = 0.3 * lang(s).max(lang(t));
        let hell = licht(p, a)
            .min(licht(p, c))
            .min(licht(q, a))
            .min(licht(q, c));
        if mit || (gap as f64) < min {
            b.notiz(format!("8.7.2 · {} → {} zu {} → {} · ΔMitte {delta:.1} mm · Endabstand {gap} mm · für Versatz ≥ {min:.1} mm · licht {hell:.1} mm · {}",s.links,s.rechts,t.links,t.rechts,if mit{"gemeinsamer Satz"}else{"anderer Satz"}));
            if gap >= 0 && !versetzt(s, t) {
                b.fehler(format!(
                    "8.7.2 · {} / {} · Längsabstand {gap} < {min:.1} mm.",
                    s.links, t.links
                ));
            }
            if gap < 0 && hell + EPS < (2. * a.d.max(p.d) as f64).max(20.) {
                b.fehler(format!(
                    "8.7.2 · {} / {} · benachbarte Stöße zu dicht.",
                    s.links, t.links
                ));
            }
        }
    }
    abschnitte.sort();
    abschnitte.dedup();
    let mut gesamt = f64::INFINITY;
    for u in abschnitte.windows(2) {
        let mut aktiv = BTreeMap::new();
        for p in &l.stab {
            if p.y == y && p.ab <= u[0] && p.ende >= u[1] && bedarf.ids.contains(&p.id) {
                aktiv.insert(strang(l, p)?, area(p.d));
            }
        }
        for (&id, &a) in &stoss {
            aktiv.insert(id, a);
        }
        gesamt = gesamt.min(aktiv.values().sum::<f64>());
    }
    let gestossen = stoss.values().sum::<f64>();
    ok(
        gesamt > 0. && gesamt.is_finite() && gestossen > 0.,
        "Wirksamer Stoßsatz fehlt.",
    )?;
    let rho = 100. * gestossen / gesamt;
    b.notiz(format!("8.7.3 · {} → {} · {} · Lage y = {y} mm · {} · Stränge {} · As gestoßen {gestossen:.2} / Bezug {gesamt:.2} mm² · ρ = {rho:.3} %",s.links,s.rechts,bedarf.bezug,if de{"Bild 8.7 · Längsversatz"}else{"Bild 8.8 · ±0,65 l0"},stoss.keys().copied().collect::<Vec<_>>().join(", ")));
    Ok(Gruppe {
        rho,
        mehrlagig,
        abstand,
        zahl: stoss.len(),
    })
}
struct Material {
    de: bool,
    fy: f64,
    ft: f64,
    rolle: f64,
}
impl Eingabe {
    fn material(&self, bl: &Blatt, f: &Feld) -> R<Material> {
        let de = bl.land == "DE";
        ok(
            (de && self.profil == DE || bl.land == "AT" && self.profil == AT)
                && beleg(&self.ausgabe)
                && beleg(&self.stahl)
                && !bl.bundesland.trim().is_empty()
                && beleg(&bl.grundlage),
            "Land, Bundesland, Ausgabe mit nationalen Abschnitten und Stahlbeleg erforderlich.",
        )?;
        let (fc, ft) = beton(&bl.beton)?;
        let fyk = wert(&self.fyk, "fyk", 400., 600.)?;
        let gs = wert(&self.gs, "γs", 1., 2.)?;
        let gc = wert(&self.gc, "γc", 1., 2.)?;
        let alpha = if de {
            1.
        } else {
            wert(&self.alpha_ct, "αct", 0.1, 1.)?
        };
        let rolle = if de {
            0.
        } else {
            wert(&self.at_rolle, "D/φ Bügel", 1., 50.)?
        };
        if let Some(ec) = bl.profil(f).ec2.get(&bl.land).filter(|e| e.aktiv) {
            for (k, x) in [("fyk", fyk), ("gs", gs), ("gc", gc), ("fck", fc)] {
                ok(
                    (ec.n(k)? - x).abs() < EPS,
                    &format!("{k} widerspricht dem aktiven EC2-Profil."),
                )?;
            }
        }
        Ok(Material {
            de,
            fy: fyk / gs,
            ft: alpha * ft / gc,
            rolle,
        })
    }
}
struct Modell<'a> {
    e: &'a Eingabe,
    f: &'a Feld,
    v: &'a Vorgabe,
    z: &'a Layout,
    l: &'a Bilanz,
    detail: &'a Detail,
    m: Material,
}
impl Modell<'_> {
    fn stoss(&self, s: &Verbindung, b: &mut Bericht) -> R<()> {
        let a = stab(self.l, &s.links)?;
        let c = stab(self.l, &s.rechts)?;
        let q = self
            .e
            .stoesse
            .iter()
            .find(|q| passt(q, &s.links, &s.rechts))
            .ok_or("Zuordnung für Stoß fehlt.")?;
        ok(
            q.zugelassen && beleg(&q.beleg) && beleg(&q.zone) && !q.kombi.trim().is_empty(),
            "Spannungsnachweis, Kombination, Verlegebereich und Bestätigung fehlen.",
        )?;
        ok(
            matches!(q.art.as_str(), ZUG | DRUCK) && matches!(q.verbund.as_str(), "gut" | "mäßig"),
            "Beanspruchung und Verbundlage auswählen.",
        )?;
        let sigma = wert(&q.sigma, "|σsd|", 0.01, self.m.fy)?;
        let de = self.m.de;
        let mut h = 0;
        let mut klein = i32::MAX;
        let mut breite = i32::MAX;
        for x in [s.von, s.bis].into_iter().chain(
            self.f
                .quelle
                .plan
                .sections_mm
                .iter()
                .map(|n| n[0])
                .filter(|&x| x > s.von && x < s.bis),
        ) {
            let [w, t] = self.f.quelle.schnitt(x);
            h = h.max(t);
            klein = klein.min(t);
            breite = breite.min(w);
        }
        ok(
            2 * a.y < klein || 2 * a.y > h,
            "Stablage wechselt die Querschnittshälfte.",
        )?;
        ok(
            s.von >= 0
                && s.bis <= self.f.quelle.laenge()
                && !self
                    .f
                    .oeffnungen()
                    .iter()
                    .any(|(_, v)| v[0] <= s.bis as f64 && v[1] >= s.von as f64),
            "Stoß außerhalb der Achse, in einer Aussparung.",
        )?;
        ok(
            (6..=32).contains(&a.d),
            "Nur einzelne gerippte Stäbe Ø6 bis Ø32.",
        )?;
        let gut = q.verbund == "gut";
        let grenze = if de {
            300f64.max(h as f64 - 300.)
        } else {
            wert(&self.e.at_limit, "Gute Verbundhöhe", 1., h as f64)?
        };
        ok(
            !gut || (h - a.y) as f64 <= grenze,
            "Gute Verbundlage bei Betonage von oben nicht belegt.",
        )?;
        let fd = 2.25 * self.m.ft * if gut { 1. } else { 0.7 };
        let mut fbd = fd;
        if q.herkunft == "STRUCT" {
            let liste = kombinationen(self.f)?;
            ok(
                liste.contains(&q.kombi),
                "Gültige STRUCT-Kombination ULS_STR auswählen.",
            )?;
        } else {
            ok(
                q.herkunft == "Extern"
                    && !self
                        .f
                        .lauf
                        .as_ref()
                        .is_some_and(|l| l.faelle.contains_key(q.kombi.trim())),
                "Externe Hülle eindeutig bezeichnen. STRUCT-Fälle über die Fallauswahl zuordnen.",
            )?;
        }
        b.notiz(format!(
            "8.7 · {} → {} · {} · {} · Spannung projektspezifisch bestätigt",
            s.links, s.rechts, q.herkunft, q.kombi
        ));
        for p in [a, c] {
            let st = self.detail.staebe.get(&p.id).ok_or("Stabdaten fehlen.")?;
            let v = &self.detail.verbund;
            let (ss, fb) = if let Some([ss, fb]) = &st.lokal {
                (ss, fb)
            } else {
                (&v.sigma, &v.fbd)
            };
            let projekt = wert(ss, "Stahlspannung am Längsstab", 0.01, self.m.fy)?;
            ok(
                sigma + EPS >= projekt,
                "Stoßspannung unterschreitet den Ansatz der Längsbewehrung.",
            )?;
            fbd = fbd.min(wert(fb, "fbd am Längsstab", 0.01, fd + EPS)?);
        }
        let mut bezug = self.detail.felder.iter().filter(|p| {
            p.ids.contains(&s.links)
                && p.ids.contains(&s.rechts)
                && p.von.trim().parse::<i32>().is_ok_and(|x| x <= s.von)
                && p.bis.trim().parse::<i32>().is_ok_and(|x| x >= s.bis)
        });
        let feld = bezug
            .next()
            .ok_or("Kein gemeinsamer Bemessungsabschnitt.")?;
        ok(
            bezug.next().is_none(),
            "Stoß mehreren Bemessungsabschnitten zugewiesen.",
        )?;
        let g = anteil(self.l, s, feld, h, de, b)?;
        if let Some(rho) = s.anteil_prozent {
            b.notiz(format!("8.7 · {} → {} · unabhängiger Projektvergleich {:.2} % im manuellen Fenster ±{} mm · normbezogener Stoßsatz {:.2} %",s.links,s.rechts,rho,self.detail.verbund.fenster,g.rho));
        }
        let zug = q.art == ZUG;
        let d = a.d as f64;
        let label = format!("{} → {} · {}–{} mm", s.links, s.rechts, s.von, s.bis);
        let (alpha, limit, min_at) = if de {
            (alpha_de(zug, a.d, g.rho), 100., 0.)
        } else {
            let en = (g.rho / 25.).sqrt().clamp(1., 1.5);
            (
                wert(&q.alpha_at, "α6 AT mindestens EN-Modell", en, 3.)?,
                wert(&q.anteil_at, "Stoßanteil AT", 0.01, 100.)?,
                wert(&q.min_at, "l0,min AT", 1., 100000.)?,
            )
        };
        let max = if zug && g.mehrlagig {
            limit.min(50.)
        } else {
            limit
        }
        .min(wert(
            &self.detail.verbund.anteil,
            "Projektgrenze Stoßanteil",
            0.01,
            100.,
        )?);
        if g.rho > max + EPS {
            b.fehler(format!(
                "8.7.2 · {label} · Anteil {:.2} % > {max:.2} %.",
                g.rho
            ));
        }
        let lb = d * sigma / (4. * fbd);
        let lb_min = if de { d * self.m.fy / (4. * fbd) } else { lb };
        let lmin = (0.3 * alpha * lb_min).max(15. * d).max(200.).max(min_at);
        let zuschlag = (s.licht - (4. * d).min(50.)).max(0.);
        let l0 = (alpha * lb).max(lmin) + zuschlag;
        let soll = l0
            .max(s.soll as f64)
            .max(s.erforderlich_mm.ok_or("Manueller Stoßnachweis fehlt.")?);
        b.notiz(format!("8.7.3 · {label} · {} · {} · {} · {} · |σsd| {sigma:.3} / fyd {:.3} MPa · {} · fbd {fbd:.3} / Grenze {fd:.3} MPa · Ø{} · α1,2,3,5 = 1 · α6 {alpha:.4} · lb,rqd {lb:.2} mm · Basis (8.11) {lb_min:.2} mm · l0,min {lmin:.2} mm · licht {:.1} mm · Zuschlag {zuschlag:.1} mm · l0 {l0:.2} mm · inkl. Projekt ≥ {:.0} mm",q.art,q.kombi,q.beleg,q.zone,self.m.fy,q.verbund,a.d,s.licht,soll.ceil()));
        if lang(s) + EPS < soll {
            b.fehler(format!(
                "8.7.3 · {label} · Länge {:.0} < {:.2} mm",
                lang(s),
                soll
            ));
        }
        if g.abstand.is_finite() {
            b.notiz(format!("8.7.2 · {label} · kleinster Abstand zu Nachbarstäben {:.1} mm · c1 {:.1} mm · keine α6-Ermäßigung",g.abstand,(a.x.min(c.x).min(breite-a.x.max(c.x))) as f64-d/2.));
        }
        self.quer(s, q, a, c, &g, h, b)
    }

    fn quer(
        &self,
        s: &Verbindung,
        q: &Satz,
        a: &Position,
        c: &Position,
        g: &Gruppe,
        h: i32,
        b: &mut Bericht,
    ) -> R<()> {
        let label = format!("{} → {}", s.links, s.rechts);
        let d = a.d as f64;
        let druck = q.art == DRUCK;
        let mehr = g.mehrlagig && g.rho > 50. + EPS;
        let voll = (d >= 20. && g.rho > 25. + EPS) || mehr;
        let mut muss = if voll { area(a.d) } else { 0. };
        if !self.m.de {
            muss = muss.max(wert(&q.quer_at, "ΣAst je Stoß AT", 0., 1e5)?);
        }
        let mut ast = [0.; 2];
        let mut aussen = [None, None];
        let mut bereiche: [Vec<i32>; 2] = Default::default();
        let mut text = vec![];
        let mut anzahl = 0;

        let oben = a.y * 2 < h;
        for (&x, &(i, r)) in self.z.stellen.range((s.von - 4 * a.d)..=(s.bis + 4 * a.d)) {
            let innen = s.von <= x && x <= s.bis;
            if !innen && !druck {
                continue;
            }
            let v = self.f.bereich(self.v, i).2;
            let gerade = v.kurve(r).map_err(|m| format!("Bügel bei {x} mm · {m}"))?;
            let phi = v.diameter;
            let haken = v.haken.as_ref().ok_or("Bügelschluss fehlt.")?;
            let rolle = 2.
                * v.radius
                    .ok_or("Biegeachsenradius fehlt.")?
                    .min(haken.links[1])
                    .min(haken.rechts[1]) as f64
                - phi as f64;
            let min = if self.m.de {
                if phi < 20 {
                    4.
                } else {
                    7.
                }
            } else {
                self.m.rolle
            };
            let [links, o, rechts, u] = r.map(f64::from);
            let umfasst = |p: &Position| {
                let rand = (phi + p.d) as f64 / 2.;
                let (x, y) = (p.x as f64, p.y as f64);
                x - links >= rand
                    && rechts - x >= rand
                    && y - o >= rand
                    && u - y >= rand
                    && gerade.abstand([x, y]) + EPS >= rand
            };
            let seite = if oben { o } else { u };
            // Nur der zur Lage parallele Schenkel auf der Bewehrungsseite.
            // Eine Öffnung im geraden Teil darf nicht als durchlaufend gelten.
            let durch = gerade.teile.iter().any(|t| match t {
                crate::bogen::Teil::Linie(p, q) => {
                    (p[1] - seite).abs() < EPS
                        && (q[1] - seite).abs() < EPS
                        && p[0].min(q[0]) <= a.x.min(c.x) as f64 + EPS
                        && p[0].max(q[0]) + EPS >= a.x.max(c.x) as f64
                }
                _ => false,
            });
            let passend = umfasst(a)
                && umfasst(c)
                && durch
                && rolle + EPS >= min * phi as f64
                && [haken.links, haken.rechts]
                    .iter()
                    .all(|w| matches!(w[0], 135 | 180) && w[2] >= 5 * phi && w[2] >= 50);
            if !passend {
                text.push(format!("{x} Ø{phi} ohne Ansatz"));
                continue;
            }
            if !innen {
                if x < s.von {
                    aussen[0] = Some(x)
                } else if aussen[1].is_none() {
                    aussen[1] = Some(x)
                }
                continue;
            }
            anzahl += 1;

            let mut ort = "Mitte";
            for (j, l) in [x - s.von, s.bis - x].into_iter().enumerate() {
                if 3. * l as f64 <= lang(s) + EPS {
                    let geteilt = self
                        .l
                        .stoesse
                        .iter()
                        .filter(|t| {
                            let Ok(p) = stab(self.l, &t.links) else {
                                return false;
                            };
                            (2 * p.y < h) == oben
                                && x >= t.von
                                && x <= t.bis
                                && 3. * (x - t.von).min(t.bis - x) as f64 <= lang(t) + EPS
                        })
                        .count()
                        .max(1);
                    ast[j] += area(phi) / geteilt as f64;
                    bereiche[j].push(x);
                    ort = if j == 0 { "A" } else { "B" };
                    if geteilt > 1 {
                        text.push(format!("{x} mm · Fläche auf {geteilt} Stöße verteilt"));
                    }
                }
            }
            text.push(format!("{x} Ø{phi} {ort}"));
        }
        if anzahl == 0 {
            b.fehler(format!("8.7.4 · {label} · keine anrechenbaren Bügel mit durchgehender Querachse auf der Stoßseite."));
        }
        if muss > 0. {
            for j in 0..2 {
                let rand = if j == 0 { s.von } else { s.bis };
                let abstand = bereiche[j].iter().map(|x| (x - rand).abs()).min();
                if ast[j] + EPS < muss / 2.
                    || abstand.is_none_or(|x| x > 150)
                    || bereiche[j].windows(2).any(|p| p[1] - p[0] > 150)
                {
                    b.fehler(format!("8.7.4.1 · {label} · Enddrittel {} · ΣAst {:.2} / {:.2} mm² · Abstände bis 150 mm prüfen.",j+1,ast[j],muss/2.));
                }
            }
        }
        if druck {
            for (j, x) in aussen.iter().enumerate() {
                if x.is_none() {
                    b.fehler(format!(
                        "8.7.4.2 · {label} · äußerer Bügel {} bis {} mm vom Stoßende fehlt.",
                        j + 1,
                        4 * a.d
                    ))
                }
            }
        }
        b.notiz(format!("8.7.4 · {label} · {} · {} Stöße im Satz · Lagen {} · außen {} / {} · ΣAst A {:.2} + B {:.2} mm² · gefordert je Ende {:.2} mm² · {}",if muss>0.{"Enddrittel Bild 8.9"}else{"vorhandene Querbewehrung nach 8.7.4.1 (2)"},g.zahl,if g.mehrlagig{"mehrlagig"}else{"einlagig"},aussen[0].map_or("–".into(),|x|x.to_string()),aussen[1].map_or("–".into(),|x|x.to_string()),ast[0],ast[1],muss/2.,text.join(", ")));
        if g.rho > 50. && g.abstand <= 10. * d {
            b.notiz(format!("8.7.4.1 · {label} · Anteil über 50 % und a ≤ 10φ · ausschließlich umschließende Bügel angesetzt."));
        }
        Ok(())
    }
}
fn rechnen(e: &Eingabe, bl: &Blatt, f: &Feld, v: &Vorgabe, z: &Layout, b: &mut Bericht) -> R<()> {
    let detail = f.laengs.as_ref().ok_or("Längsbewehrung fehlt.")?;
    ok(
        detail.verbund.land == bl.land && detail.bestaetigung == detail.hash(&f.quelle),
        "Längsbewehrung und Verbund dem aktuellen Land zuordnen und bestätigen.",
    )?;
    ok(
        e.stand == stand(e, bl, f, v),
        "Projekt, Stäbe, Bügel, Einwirkungen oder Nachweis geändert. Neu bestätigen.",
    )?;
    let m = e.material(bl, f)?;
    if let Some(basis) = f.lauf.as_ref().and_then(|lauf| lauf.design.as_ref()) {
        ok(
            basis.country == bl.land
                && basis.generation == 1
                && basis.region.trim() == bl.bundesland.trim(),
            "STRUCT-Region passt nicht zum Planblatt.",
        )?;
    }
    let l = detail.bilanz(&f.quelle);
    ok(
        l.fehler.is_empty(),
        &format!(
            "Grundprüfung der Stöße und Stabenden · {}",
            l.fehler.iter().cloned().collect::<Vec<_>>().join(" · ")
        ),
    )?;
    ok(
        !l.stoesse.is_empty() && l.stoesse.len() == e.stoesse.len() && l.stoesse.len() <= 500,
        "Stöße fehlen oder Anzahl nicht aktuell.",
    )?;
    ok(z.konflikte.is_empty(), "Bügelkonflikte im Layout beheben.")?;
    let kontrolliert = f.layout(v)?;
    ok(
        kontrolliert.stellen == z.stellen && kontrolliert.konflikte.is_empty(),
        "Übergebenes Layout entspricht nicht der aktuellen Verlegung.",
    )?;
    b.notiz(format!(
        "8.7 · {} · {} · {} · {} · {} · {} · fyk {} / γs {} = {:.3} MPa · γc {} · fctd {:.3} MPa",
        e.profil,
        bl.bundesland,
        e.ausgabe,
        e.stahl,
        detail.stahl,
        bl.beton,
        e.fyk,
        e.gs,
        m.fy,
        e.gc,
        m.ft
    ));
    let sys = Modell {
        e,
        f,
        v,
        z,
        l: &l,
        detail,
        m,
    };
    for s in &l.stoesse {
        if let Err(msg) = sys.stoss(s, b) {
            b.fehler(format!("8.7 · {} → {} · {msg}", s.links, s.rechts));
        }
    }
    b.notiz(format!("8.7 · Prüfstand {} · gerippte Einzelstäbe, gerade Stoßenden, ohne Ermäßigung · keine Freigabe",e.stand));
    b.fehlt("8.7 · Spannungsverlauf, Lage außerhalb hoch beanspruchter Zonen, symmetrische Anordnung und Verankerung der Bügelschlüsse fachlich prüfen.");
    if bl.land == "AT" {
        b.fehlt("8.7 · ÖNORM · Nationale Anwendbarkeit der EN-Stoßregel und ergänzende Projektvorgaben prüfen.");
    }
    Ok(())
}
pub(crate) fn pruefen(e: &Eingabe, bl: &Blatt, f: &Feld, v: &Vorgabe, z: &Layout, b: &mut Bericht) {
    if let Err(m) = rechnen(e, bl, f, v, z, b) {
        b.fehler(format!("8.7 · {m}"));
    }
}
mod sicht;
pub(crate) use sicht::zeigen;
#[cfg(test)]
mod tests;

fn kombinationen(f: &Feld) -> R<Vec<String>> {
    let lauf = f.lauf.as_ref().ok_or("STRUCT-Bericht fehlt.")?;
    let basis = lauf.design.as_ref().ok_or("STRUCT designBasis fehlt.")?;
    basis.pruefen(lauf)?;
    let vertrag = serde_json::to_value(basis).map_err(|m| m.to_string())?;
    let liste = vertrag["combinations"]
        .as_array()
        .ok_or("Kombinationen fehlen.")?;
    Ok(liste
        .iter()
        .filter(|k| k["kind"] == "ULS_STR")
        .filter_map(|k| k["case"].as_str().map(str::to_string))
        .collect())
}
