//! Anschlüsse an den Enden gerader Stahlstäbe. EC3, erste Generation.
//! Der Anschluss verwendet die vollständigen lokalen Schnittgrößen.
//! Er erzeugt keine neuen Gelenke oder Federsteifigkeiten im Gesamtmodell.
mod blech;
mod eingabe;
mod last;
mod naht;
mod schrauben;
mod stummel;
#[cfg(test)]
mod tests;
mod zeichnung;

use crate::{
    bilanz::Rolle,
    fem::{Lauf, Netz},
    system::{hash, Körper, System, R},
};
pub use eingabe::Sicht;
use last::{Handwert, Satz};
use naht::{Naehtedaten, Nahtfall, Nahtgruppe};
use schrauben::{Raster, Schraubendaten, Schraubenfall};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub type Liste = BTreeMap<String, Eingabe>;
const EPS: f64 = 1e-7;
const DE10: &str = "DIN EN 1993-1-8:2010-12 + DIN EN 1993-1-8/NA:2010-12";
const DE20: &str = "DIN EN 1993-1-8:2010-12 + DIN EN 1993-1-8/NA:2020-11";
const AT15: &str = "ÖNORM EN 1993-1-8:2012-03-01 + ÖNORM B 1993-1-8:2015-11-01";
const QUELLE:&str="DIN EN 1993-1-8/NA:2010-12 zu 2.2, 3.1.1, 3.4.2, 4.5.2 und 4.5.3.2. Für Querschnitte DIN EN 1993-1-1/NA:2015-08, 6.1(1), Hochbau.";
fn im_bereich(x: f64, min: f64, max: f64) -> bool {
    x.is_finite() && (min..=max).contains(&x)
}
fn belegt(s: &str) -> bool {
    let t = s.trim();
    t.chars().count() >= 5 && t.len() <= 4096 && t.chars().any(|c| c.is_alphabetic())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
enum Ende {
    #[default]
    A,
    B,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
enum Ebene {
    #[default]
    YZ,
    XZ,
    XY,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
enum Art {
    #[default]
    Schrauben,
    Kehlnaehte,
    Stirnplatte,
}
impl Art {
    fn schrauben(self) -> bool {
        self != Self::Kehlnaehte
    }
    fn naehte(self) -> bool {
        self != Self::Schrauben
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Basis {
    land: String,
    region: String,
    norm: String,
    geltung: String,
    quelle: String,
    gamma0: f64,
    gamma_netto: f64,
    gamma2: f64,
    gamma3: f64,
    gamma3_ser: f64,
    bestaetigt: bool,
}
impl Basis {
    fn din_alt(&self) -> bool {
        self.norm == DE10
    }
    fn setzen(&mut self, ausgabe: &str) {
        let alt = ausgabe == DE10;
        let land = if ausgabe == AT15 { "AT" } else { "DE" };
        let region = if self.land == land {
            self.region.clone()
        } else {
            String::new()
        };
        *self = Self {
            land: land.into(),
            region,
            norm: ausgabe.into(),
            quelle: if alt { QUELLE.into() } else { String::new() },
            gamma0: if alt { 1. } else { 0. },
            gamma_netto: if alt { 1.25 } else { 0. },
            gamma2: if alt { 1.25 } else { 0. },
            gamma3: if alt { 1.25 } else { 0. },
            gamma3_ser: if alt { 1.1 } else { 0. },
            ..Default::default()
        };
    }
    fn pruefen(&self, s: &System, v: &Eingabe) -> R<()> {
        if !matches!(
            (self.land.as_str(), self.norm.as_str()),
            ("DE", DE10 | DE20) | ("AT", AT15)
        ) || self.region.trim().chars().count() < 3
            || self.region.len() > 200
            || !belegt(&self.geltung)
            || !belegt(&self.quelle)
            || !self.bestaetigt
        {
            return Err("Für Deutschland oder Österreich die erste Normgeneration, Rechtsstand, Quellen der nationalen Regeln und die Anwendbarkeit belegen.".into());
        }
        if s.norm.as_ref().is_some_and(|n| {
            n.generation != 1 || n.country != self.land || n.region.trim() != self.region.trim()
        }) {
            return Err(
                "Land, Bundesland oder Normgeneration weichen vom Einwirkungsmodell ab.".into(),
            );
        }
        if self.din_alt()
            && [
                self.gamma0,
                self.gamma_netto,
                self.gamma2,
                self.gamma3,
                self.gamma3_ser,
            ] != [1., 1.25, 1.25, 1.25, 1.1]
        {
            return Err(
                "Die Parameter des deutschen Referenzstands stimmen nicht mit der Ausgabe überein."
                    .into(),
            );
        }
        let k = v.schrauben.kategorie;
        if !im_bereich(self.gamma2, 1., 2.)
            || v.art.schrauben()
                && (!im_bereich(self.gamma0, 1., 2.)
                    || !im_bereich(self.gamma_netto, 1., 2.)
                    || k == schrauben::Kategorie::B && !im_bereich(self.gamma3_ser, 1., 2.)
                    || k == schrauben::Kategorie::C && !im_bereich(self.gamma3, 1., 2.))
        {
            return Err("Die benötigten Teilsicherheitsbeiwerte für Verbindungen, Querschnitte und Gleiten prüfen.".into());
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stahl {
    sorte: String,
    nenn: u16,
    fy_mpa: f64,
    fu_mpa: f64,
    bis_mm: f64,
    quelle: String,
}
impl Stahl {
    fn pruefen(&self, dicke: f64) -> R<()> {
        if !matches!(self.nenn, 235 | 275 | 355 | 460)
            || self.sorte.trim().len() < 3
            || !belegt(&self.quelle)
            || !im_bereich(dicke, 3., 40.)
            || !im_bereich(self.bis_mm, dicke, 1e3)
            || !im_bereich(self.fy_mpa, self.nenn as f64 * 0.65, self.nenn as f64)
            || !im_bereich(self.fu_mpa, 1.1 * self.fy_mpa, 1000.)
        {
            return Err(format!("Baustahl S235, S275, S355 oder S460, Bezeichnung, Produktbeleg und Kennwerte für {dicke:.2} mm prüfen. Abgebildeter Dickenbereich 3 bis 40 mm."));
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Blech {
    b_mm: f64,
    h_mm: f64,
    t_mm: f64,
    versatz_mm: [f64; 2],
    stahl: Stahl,
}
impl Blech {
    fn enthaelt(&self, p: [f64; 2], rand: f64) -> bool {
        (0..2).all(|i| {
            (p[i] - self.versatz_mm[i]).abs() + rand <= [self.b_mm, self.h_mm][i] * 0.5 + EPS
        })
    }
    fn pruefen(&self) -> R<()> {
        if !im_bereich(self.b_mm, 1., 1e4)
            || !im_bereich(self.h_mm, 1., 1e4)
            || self.versatz_mm.iter().any(|&x| !im_bereich(x, -1e4, 1e4))
        {
            return Err("Blechabmessungen und Lage im Anschluss prüfen.".into());
        }
        self.stahl.pruefen(self.t_mm)
    }
}
#[derive(Debug, Serialize)]
struct Profil {
    form: &'static str,
    b_mm: f64,
    h_mm: f64,
    steg_mm: f64,
    gurt_mm: f64,
    radius_mm: f64,
    dicke_mm: f64,
    i_profil: bool,
    hohl: bool,
    rund: bool,
}
impl Profil {
    fn lesen(t: &Körper, fy: f64) -> R<Self> {
        // Gemeinsame Geometrieschnittstelle des Stahlbaus. Ausschließlich
        // Maße und Profilart übernehmen, keine Brandklassen oder Beiwerte.
        let p = t
            .stahlprofil
            .as_ref()
            .ok_or("Das tatsächliche Stahlprofil unter Bauteile wählen.")?
            .brandwerte(t.b, t.h, fy)?;
        Ok(Self {
            form: p.form,
            b_mm: p.b_mm,
            h_mm: p.h_mm,
            steg_mm: p.steg_mm,
            gurt_mm: p.gurt_mm,
            radius_mm: p.radius_mm,
            dicke_mm: p.dicke_mm,
            i_profil: p.i_profil,
            hohl: p.hohl,
            rund: p.rund,
        })
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Eingabe {
    #[serde(rename = "memberId")]
    pub(crate) bauteil: String,
    ende: Ende,
    art: Art,
    ebene: Ebene,
    seite_plus: bool,
    hebel_mm: [f64; 3],
    basis: Basis,
    stahl: Stahl,
    bleche: [Blech; 2],
    schrauben: Schraubendaten,
    naehte: Naehtedaten,
    lastpfad: String,
    anschlusswirkung: String,
    grenzen: bool,
    manuell: bool,
    hand: Vec<Handwert>,
    bestaetigt: String,
}
#[derive(Debug, Serialize)]
struct Geometrie {
    profil: Profil,
    achsen: [&'static str; 3],
    schrauben: Option<Raster>,
    naehte: Option<Nahtgruppe>,
}
#[derive(Debug, Serialize)]
struct Fall {
    satz: Satz,
    schrauben: Option<Schraubenfall>,
    naht: Option<Nahtfall>,
    ausnutzung: f64,
    offen: Vec<String>,
}
#[derive(Debug, Serialize)]
struct Ergebnis {
    stand: String,
    geometrie: Geometrie,
    faelle: Vec<Fall>,
    massgebend: String,
    ausnutzung: f64,
    offen: Vec<String>,
    bewertung: &'static str,
}
impl Eingabe {
    fn schluessel(&self, id: &str, run: &str) -> String {
        let mut v = self.clone();
        v.bestaetigt.clear();
        hash(&("EC3/Anschluss/1", run, id, v))
    }
    fn geometrie(&self, s: &System, t: &Körper) -> R<Geometrie> {
        if self.bauteil != t.id
            || t.rolle != Rolle::Tragend
            || t.flaeche
            || t.punkte.is_none()
            || t.bogen.is_some()
            || t.verhalten.is_some()
        {
            return Err("Den Anschluss einer geraden, tragenden Stahlstabachse zuordnen.".into());
        }
        self.basis.pruefen(s, self)?;
        if !self.grenzen
            || !belegt(&self.lastpfad)
            || !belegt(&self.anschlusswirkung)
            || self.hebel_mm.iter().any(|&x| !im_bereich(x, -1e4, 1e4))
        {
            return Err("Lastpfad, Hebelarm, statische Wirkung, Ausführung und Anwendungsgrenzen des Anschlussmodells bestätigen.".into());
        }
        let profil = Profil::lesen(t, self.stahl.fy_mpa)?;
        self.stahl
            .pruefen(profil.dicke_mm)
            .map_err(|e| format!("Stab · {e}"))?;
        for (i, b) in self
            .bleche
            .iter()
            .take(if self.art.schrauben() { 2 } else { 1 })
            .enumerate()
        {
            b.pruefen().map_err(|e| format!("Blech {} · {e}", i + 1))?;
        }
        if self.art == Art::Stirnplatte && self.ebene != Ebene::YZ {
            return Err("Für den geschraubten Stirnplattenstoß mit angeschweißtem Profil die Stabquerschnittsebene yz wählen.".into());
        }
        if self.art.naehte() && self.ebene == Ebene::YZ {
            let b = &self.bleche[0];
            if profil.rund {
                return Err("Rundnähte sind nicht mit geraden Nahtabschnitten abgebildet.".into());
            }
            if (self.hebel_mm[0] - b.versatz_mm[0]).abs() + profil.b_mm / 2. > b.b_mm / 2. + EPS
                || (self.hebel_mm[1] - b.versatz_mm[1]).abs() + profil.h_mm / 2. > b.h_mm / 2. + EPS
            {
                return Err("Die Profilkontur liegt außerhalb der Anschlussplatte.".into());
            }
        }
        let naehte = if self.art.naehte() {
            Some(Nahtgruppe::bilden(self, &profil)?)
        } else {
            None
        };
        let schrauben = if self.art.schrauben() {
            Some(Raster::bilden(self, &profil)?)
        } else {
            None
        };
        Ok(Geometrie {
            profil,
            achsen: self.achsen(),
            schrauben,
            naehte,
        })
    }
}
fn rechnen(
    id: &str,
    v: &Eingabe,
    t: &Körper,
    s: &System,
    run: &str,
    fem: Option<(&Netz, &Lauf)>,
) -> R<Ergebnis> {
    if id.trim().is_empty() || id.trim() != id || id.len() > 240 {
        return Err("Eindeutige Anschlusskennung angeben.".into());
    }
    let stand = v.schluessel(id, run);
    if run.is_empty() || v.bestaetigt != stand {
        return Err("Eingaben für den aktuellen Modellstand bestätigen.".into());
    }
    let geometrie = v.geometrie(s, t)?;
    let saetze = v.saetze(s, t, fem)?;
    let mut offen = Vec::new();
    if s.norm.as_ref().is_some_and(|n| n.probe) {
        offen.push("Synthetische Kennwerte. Nur zum Softwarevergleich.".into());
    }
    if v.manuell {
        offen.push("Die Übernahme umfasst nur die manuell eingegebenen Endkräfte. Vollständigkeit mit dem Gesamtmodell abgleichen.".into());
    }
    if v.schrauben.druck && v.art.schrauben() {
        offen.push("Druckbeanspruchung der Bleche, Beulen zwischen Schrauben und die Lastübertragung über Kontakt konstruktiv prüfen.".into());
    }
    let mut faelle = Vec::new();
    for satz in saetze {
        let mut fragen = Vec::new();
        let schrauben = geometrie
            .schrauben
            .as_ref()
            .map(|r| r.pruefen(v, &satz, &mut fragen))
            .transpose()
            .map_err(|e| format!("{} · {e}", satz.fall))?;
        let naht = if satz.gzg {
            None
        } else {
            geometrie
                .naehte
                .as_ref()
                .map(|r| r.pruefen(&v.naehte, satz.am_ursprung))
                .transpose()
                .map_err(|e| format!("{} · {e}", satz.fall))?
        };
        let ausnutzung = schrauben
            .as_ref()
            .map_or(0., |x| x.ausnutzung)
            .max(naht.as_ref().map_or(0., |x| x.ausnutzung));
        if !ausnutzung.is_finite() {
            return Err(format!(
                "{} · Ergebnis außerhalb des Rechenbereichs.",
                satz.fall
            ));
        }
        faelle.push(Fall {
            satz,
            schrauben,
            naht,
            ausnutzung,
            offen: fragen,
        });
    }
    let f = faelle
        .iter()
        .max_by(|a, b| a.ausnutzung.total_cmp(&b.ausnutzung))
        .ok_or("Keine Kombination verfügbar.")?;
    let (ausnutzung, massgebend) = (f.ausnutzung, f.satz.fall.clone());
    if ausnutzung < EPS {
        offen.push(
            "Keine nennenswerte Anschlusskraft. Stabende, Freigaben und Lastpfad überprüfen."
                .into(),
        );
    }
    let bewertung = if ausnutzung > 1. {
        "Mindestens ein untersuchter Grenzwert ist überschritten"
    } else if !offen.is_empty() || faelle.iter().any(|f| !f.offen.is_empty()) {
        "Auswertung enthält offene Punkte"
    } else {
        "Die untersuchten Anschlusskomponenten halten die berechneten Grenzwerte ein"
    };
    Ok(Ergebnis {
        stand,
        geometrie,
        faelle,
        massgebend,
        ausnutzung,
        offen,
        bewertung,
    })
}
pub fn ausgabe(liste: &Liste, s: &System, run: &str, m: &Netz, l: &Lauf) -> Value {
    let mut zuordnungen = BTreeMap::new();
    for v in liste.values() {
        *zuordnungen
            .entry((&v.bauteil, v.ende == Ende::A))
            .or_insert(0_u32) += 1;
    }
    let joints=liste.iter().map(|(id,v)|{
        let r=s.teile.iter().find(|t|t.id==v.bauteil).ok_or_else(||"Stahlstab fehlt.".to_string())
            .and_then(|t|rechnen(id,v,t,s,run,Some((m,l))));
        let mehrfach=zuordnungen[&(&v.bauteil,v.ende==Ende::A)]>1;
        match r {
            Ok(result)=>json!({"jointId":id,"memberId":v.bauteil,"multipleAtEnd":mehrfach,"input":v,"result":result}),
            Err(err)=>json!({"jointId":id,"memberId":v.bauteil,"multipleAtEnd":mehrfach,"input":v,"blocked":err}),
        }
    }).collect::<Vec<_>>();
    let blocked = joints.iter().filter(|z| z.get("blocked").is_some()).count();
    let zugeordnet = liste
        .values()
        .map(|v| v.bauteil.as_str())
        .collect::<BTreeSet<_>>();
    json!({
        "schema":"kionov.steel-joint-design/1","run":run,"joints":joints,"designApproved":false,
        "coverage":{"jointCount":liste.len(),"memberCount":zugeordnet.len(),"blockedCount":blocked},
        "method":"EN 1993-1-8 Generation 1 · 2.5, 3.4 bis 3.11, 4.5, 4.9, 4.11, 6.2.4 und 6.2.6.4.1 · EN 1993-1-1 6.2.3",
        "scope":"Gewählte Verbindungskomponenten unter vorwiegend ruhender Beanspruchung. Mehrere Einträge an einem Ende erhalten jeweils die volle Wirkung. Kein automatischer Ansatz einer Anschlusssteifigkeit oder einer Lastteilung.",
        "units":{"actions":"N, Vy, Vz in kN, Mt, My, Mz in kNm am positiven x-Schnittufer. Anschlusswirkung in u,v,w.","length":"mm","stress":"MPa","ratio":"1 entspricht 100 %"}
    })
}

// In lokalen Achsen wie in last::Satz. Der Hebel zeigt zum Stabende,
// deshalb wird er zur Bestimmung des Gruppenursprungs abgezogen.
impl Eingabe {
    pub(crate) fn detail3d(&self, t: &Körper) -> R<crate::raum::metall::Bauteile> {
        use crate::raum::metall::{Bauteile, Platte, Rahmen};
        let b = self.ende == Ende::B;
        let r = Rahmen::stab(t, b)?;
        let spiegel = |p: [f64; 3], s: bool| if s { p } else { p.map(|v| -v) };
        let (u, v, n) = match self.ebene {
            Ebene::YZ => (r.v, spiegel(r.n, !b), spiegel(r.u, !b)),
            Ebene::XY => (
                r.u,
                spiegel(r.v, self.seite_plus),
                spiegel(r.n, self.seite_plus),
            ),
            Ebene::XZ => (
                r.u,
                spiegel(r.n, !self.seite_plus),
                spiegel(r.v, self.seite_plus),
            ),
        };
        let raum = Rahmen { u, v, n, ..r }.ab(self.hebel_mm.map(|v| -v));
        let mut detail = Bauteile::default();
        let q = &self.schrauben;
        let verschraubt = self.art.schrauben();
        let zwei = verschraubt && q.zwei;
        let [b1, b2] = &self.bleche;
        let (h, t) = (b1.t_mm, b2.t_mm);
        let mut loecher = Vec::new();
        if verschraubt {
            if !q.raster_ok() {
                return Err("Schraubenraster ergänzen".into());
            }
            if q.futter_mm > 0. {
                detail.hinweise.push("Futterseite nicht bestimmt. Futter und zusätzliche Klemmlänge bleiben in der Ansicht offen.".into())
            }
            if zwei {
                detail.hinweise.push(
                    "Zwei Scherfugen · symmetrische Darstellung zur Mitte des Innenblechs".into(),
                )
            }
            for i in 0..q.anzahl[0] {
                for j in 0..q.anzahl[1] {
                    let [x, y] = q.punkt(i, j);
                    loecher.push([x, y]);
                    let (a, b) = if zwei {
                        (-h * 0.5 - t, h * 0.5 + t)
                    } else {
                        (-t, h)
                    };
                    if q.d_mm > 0. {
                        detail.stifte.push((
                            format!(
                                "Schraube {} · Loch Ø {:.1} mm · Klemmbereich",
                                loecher.len(),
                                q.d0_mm
                            ),
                            raum.ort([x, y, a]),
                            raum.ort([x, y, b]),
                            q.d_mm,
                        ));
                    }
                }
            }
            if q.d_mm <= 0. || q.d_mm > q.d0_mm {
                detail
                    .hinweise
                    .push("Schrauben- und Lochdurchmesser prüfen".into())
            }
        }
        let mut blech = |name: &str, p: &Blech, z: f64, farbe| {
            let [x, y] = p.versatz_mm;
            detail.platten.push(Platte {
                name: name.into(),
                rahmen: raum.ab([x, y, z]),
                mass: [p.b_mm, p.h_mm, p.t_mm],
                bohrungen: loecher
                    .iter()
                    .map(|[a, b]| [a - x, b - y, q.d0_mm])
                    .collect(),
                farbe,
            })
        };
        blech(
            "Blech 1",
            b1,
            if zwei {
                0.
            } else if verschraubt {
                h * 0.5
            } else {
                -h * 0.5
            },
            [119, 159, 187],
        );
        if verschraubt {
            blech(
                "Blech 2",
                b2,
                if zwei { -(h + t) * 0.5 } else { -t * 0.5 },
                [92, 121, 152],
            );
            if zwei {
                blech("Blech 2 · Gegenlasche", b2, (h + t) * 0.5, [92, 121, 152]);
            }
        }
        if self.art.naehte() {
            let z = if self.art == Art::Stirnplatte { h } else { 0. };
            for (i, p) in self.naehte.linien.iter().enumerate() {
                let [x, y] = p.von;
                let [u, v] = p.bis;
                detail.naehte.push((
                    format!(
                        "Nahtwurzel {} · a = {:.1} mm · {} der Linie",
                        i + 1,
                        p.a_mm,
                        if p.links { "links" } else { "rechts" }
                    ),
                    raum.ort([x, y, z]),
                    raum.ort([u, v, z]),
                    p.a_mm,
                ))
            }
        }
        Ok(detail)
    }
}
