//! Nationale Einwirkungsansätze für die bestehende Kombinationsermittlung.
use crate::{
    norm::{Aktion, Art, Muster},
    system::{hash, R},
};
use serde::{Deserialize, Serialize};
pub(crate) mod katalog;
mod sicht;
#[cfg(test)]
mod test;
use katalog::{liste, psi, Zeile};
pub(crate) use sicht::zeigen;

const DE: &str = "DIN EN 1990/NA:2010-12";
const AT: &str = "ÖNORM B 1990-1:2013-01-01";
const MARK: &str = " · EW1=";
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Wahl {
    code: String,
    klasse: String,
    rc: u8,
    sonder: bool,
    punkt: bool,
    wert: String,
    hoehe: String,
    flaeche: String,
    wand: String,
    reduktion: u8,
    bezug: String,
    beleg: String,
    abschnitt: String,
    datum: String,
    regel: String,
    hinweis: String,
    gamma: [String; 2],
    equ: [String; 2],
    psi: [String; 3],
    xi: String,
    alpha: String,
    pruefung: bool,
}
struct Vorschau {
    aktion: Aktion,
    werte: Vec<(String, f64)>,
    einheit: &'static str,
    k: f64,
    weg: String,
}
fn zahl(s: &str, name: &str) -> R<f64> {
    s.trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && v.abs() < 1e9)
        .ok_or_else(|| format!("{name} als Zahl ergänzen"))
}
fn bereich(s: &str, name: &str, min: f64, max: f64) -> R<f64> {
    let x = zahl(s, name)?;
    if x < min || x > max {
        return Err(format!("{name} außerhalb {min} bis {max}"));
    }
    Ok(x)
}
fn datum(d: &str) -> bool {
    if d.len() != 10 || !d.is_ascii() || &d[4..5] != "-" || &d[7..8] != "-" {
        return false;
    }
    let n = |s: &str| s.parse::<usize>().unwrap_or_default();
    let (y, m, t) = (n(&d[..4]), n(&d[5..7]), n(&d[8..]));
    let feb = if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) {
        29
    } else {
        28
    };
    (1900..=2200).contains(&y)
        && (1..=12).contains(&m)
        && t > 0
        && t <= [31, feb, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][m - 1]
}
fn kontext(land: &str, region: &str, basis: &str) -> R<bool> {
    let de = land == "DE";
    let (laender,en,na,fremd)=match land{
 "DE"=>("Baden-Württemberg|Bayern|Berlin|Brandenburg|Bremen|Hamburg|Hessen|Mecklenburg-Vorpommern|Niedersachsen|Nordrhein-Westfalen|Rheinland-Pfalz|Saarland|Sachsen|Sachsen-Anhalt|Schleswig-Holstein|Thüringen","DIN EN 1990:2010-12",DE,"ÖNORM"),
 "AT"=>("Burgenland|Kärnten|Niederösterreich|Oberösterreich|Salzburg|Steiermark|Tirol|Vorarlberg|Wien","ÖNORM EN 1990:2013-03-15",AT,"DIN"),
 _=>return Err("DE oder AT wählen".into())};
    if !laender.split('|').any(|a| a == region)
        || ![en, na].iter().all(|v| basis.contains(v))
        || [fremd, "1990:2023", "1990:2021", "1990-1:202"]
            .iter()
            .any(|v| basis.contains(v))
    {
        return Err(format!(
            "Bundesland und Ausgabe abgleichen · {en} + {na}. Keine Mischung mit anderen Ausgaben."
        ));
    }
    Ok(de)
}
impl Wahl {
    fn eigen(&self, de: bool) -> bool {
        !de || self.sonder || self.code == "Q"
    }
    fn last(&self, z: &Zeile, de: bool) -> R<(f64, &'static str, String)> {
        let f = z.code.starts_with('F');
        let mut min = if self.punkt { z.punkt } else { z.q };
        let mut weg = String::new();
        if de {
            if z.code == "D1" {
                bereich(&self.flaeche, "Verkaufsfläche m²", 1e-6, 50.)?;
            }
            if z.code == "A1" {
                bereich(&self.hoehe, "Lichte Höhe m", 1e-6, 1.8)?;
            }
            if z.code == "S" {
                bereich(&self.hoehe, "Standorthöhe m NN", -500., 9000.)?;
            }
            if z.code == "F1" && !self.punkt && !self.flaeche.is_empty() {
                let a = bereich(&self.flaeche, "Einflussfläche m²", 1e-6, 1e8)?;
                let q = (2.2 + 35. / a).clamp(2.5, 3.);
                min = Some(q);
                weg = format!("F1 · 2,2 + 35/{a} in [2,5 … 3] = {q} kN/m². ");
            }
            if self.punkt && min.is_none() || z.code == "H" && !self.punkt {
                return Err("Für diese Lastform liegt hier kein Tabellenwert vor".into());
            }
        }
        let k = if self.wert.trim().is_empty() {
            min.ok_or("Charakteristischen Wert aus Lastmodell oder Beleg eingeben")?
        } else {
            zahl(&self.wert, "Charakteristischer Wert")?
        };
        if k == 0. || k < 0. && !matches!(z.code, "W" | "T" | "Q") || min.is_some_and(|x| k < x) {
            return Err("Vorzeichen oder Unterschreitung des Katalogansatzes prüfen".into());
        }
        let einheit = if self.punkt {
            "kN"
        } else {
            match z.code {
                "G" | "Q" => match self.bezug.as_str() {
                    "kN/m" => "kN/m",
                    "kN" => "kN",
                    "kN/m³" => "kN/m³",
                    "kN/m²" => "kN/m²",
                    _ => return Err("Einheit wählen".into()),
                },
                "T" => "K",
                _ => "kN/m²",
            }
        };
        let mut zusatz = 0.;
        if !self.wand.trim().is_empty() {
            if !de || self.punkt || !self.wohnen() {
                return Err("Trennwandansatz prüfen".into());
            }
            let w = bereich(&self.wand, "Trennwandlast mit Putz kN/m", 1e-6, 5.)?;
            zusatz = if k >= 5. {
                0.
            } else if w <= 3. {
                0.8
            } else {
                1.2
            };
            weg += &format!("6.3.1.2(8) · {k} + {zusatz} kN/m² bei {w} kN/m. ");
        }
        if self.punkt && de {
            weg += if f {
                "Achse, zwei Räder à Qk/2, je 200 mm im Quadrat. "
            } else if z.code == "H" {
                "Wartungslast. "
            } else {
                "Örtlich 50 mm im Quadrat, ohne qk. "
            }
        }
        Ok((k + zusatz, einheit, weg))
    }
    fn wohnen(&self) -> bool {
        matches!(
            self.code.as_bytes().first(),
            Some(b'A' | b'B' | b'C' | b'D')
        )
    }
    fn alpha_de(&self, weg: &mut String) -> R<f64> {
        if self.reduktion == 0 {
            return Ok(1.);
        }
        if self.punkt || !self.wand.is_empty() {
            return Err("Keine Reduktion bei Einzellast oder pauschalem Trennwandzuschlag".into());
        }
        let ab = matches!(self.code.as_bytes().first(), Some(b'A' | b'B')) || self.code == "Z";
        if !self.wohnen() && !ab && self.code != "E1.1" {
            return Err("Hier keine Reduktion verfügbar".into());
        }
        match self.reduktion {
            1 => {
                let a = bereich(&self.bezug, "Einzugsfläche m²", 1e-6, 1e8)?;
                let c = if ab { 0.5 } else { 0.7 };
                *weg += &format!("6.1 DE · αA = min(1, {c} + 10/{a}). ");
                Ok((c + 10. / a).min(1.))
            }
            2 if self.code != "E1.1" => {
                let n = bereich(&self.bezug, "Geschosszahl gleicher Nutzung", 3., 999.)?;
                if n.fract() != 0. {
                    return Err("Ganze Geschosszahl eingeben".into());
                }
                *weg += &format!("6.2 DE · αn = 0,7 + 0,6/{n}. ");
                Ok(0.7 + 0.6 / n)
            }
            _ => Err("Unzulässige Geschossabminderung".into()),
        }
    }

    fn paar(s: &[String; 2], g: bool, name: &str) -> R<[f64; 2]> {
        let unten = if g { bereich(&s[0], name, 0., 3.)? } else { 0. };
        Ok([unten, bereich(&s[1], name, unten.max(1.), 3.)?])
    }
    fn ansatz(&self, de: bool, z: &Zeile, v: &Aktion) -> R<Vorschau> {
        let g = z.code == "G";
        if g && (!v.ausschluss.is_empty() || v.muster != Muster::Zusammen) {
            return Err(
                "Vor einem Wechsel auf G bestehende Ausschlüsse und alternative Stellungen prüfen"
                    .into(),
            );
        }
        let (k, einheit, mut weg) = self.last(z, de)?;
        let mut a = v.clone();
        a.art = if g { Art::G } else { Art::Q };
        a.unfall = None;
        a.xi = 0.;
        a.psi = None;
        a.alpha = 0.;
        if !(1..=3).contains(&self.rc) {
            return Err("Zuverlässigkeitsklasse RC nach Beleg wählen".into());
        }
        if self.eigen(de) {
            a.gamma = Self::paar(&self.gamma, g, "γ STR")?;
            a.equ = if self.equ.iter().all(|x| x.is_empty()) {
                [0.; 2]
            } else {
                Self::paar(&self.equ, g, "γ EQU")?
            };
            if !g {
                let x = bereich(&self.psi[0], "ψ0", 0., 1.)?;
                let y = bereich(&self.psi[1], "ψ1", 0., x)?;
                let z = bereich(&self.psi[2], "ψ2", 0., y)?;
                a.psi = Some([x, y, z]);
                a.alpha = bereich(&self.alpha, "α", 1e-6, 1.)?;
                if a.alpha != 1. && (self.punkt || matches!(self.code.as_str(), "T" | "W" | "S")) {
                    return Err("Für Einzel- und Klimaeinwirkungen α = 1 ansetzen".into());
                }
            } else if !de && !self.xi.trim().is_empty() {
                a.xi = bereich(&self.xi, "ξ", 1e-6, 1.)?;
            }
            weg += "Belegte Projektfaktoren einschließlich Klasseneinfluss. ";
        } else {
            let fi = [0.9, 1., 1.1][self.rc as usize - 1];
            a.gamma = if g { [1., 1.35 * fi] } else { [0., 1.5 * fi] };
            a.equ = if g { [0.9, 1.1] } else { [0., 1.5] };
            if !g {
                let klasse = if z.klasse.is_empty() {
                    self.klasse.as_str()
                } else {
                    z.klasse
                };
                if z.klasse.is_empty() && !matches!(klasse, "A" | "B" | "C" | "D" | "E" | "F" | "G")
                {
                    return Err("T und Z der Nutzung des Gebäudeteils zuordnen".into());
                }
                a.psi = Some(psi(
                    klasse,
                    self.hoehe.trim().replace(',', ".").parse().ok(),
                )?);
                a.alpha = self.alpha_de(&mut weg)?;
            }
            weg+=&format!("{DE} NA.A.1.1 und NA.A.1.2(A/B), NDP A.1.3.1, EN 1990 Tab. B.3 · KFI {fi} nur auf ungünstigen STR-Anteil, ständig 6.10. ");
        }
        let mut werte = vec![];
        let mut plus = |name: &str, f: f64| werte.push((name.to_owned(), k * f));
        if g {
            plus("STR günstig", a.gamma[0]);
            plus("STR ungünstig", a.gamma[1]);
            if a.xi > 0. {
                plus("STR 6.10b ungünstig", a.gamma[1] * a.xi)
            }
            if a.equ[1] > 0. {
                plus("EQU stabilisierend", a.equ[0]);
                plus("EQU destabilisierend", a.equ[1])
            }
            plus("GZG", 1.);
        } else {
            let [x, y, z] = a.psi.unwrap();
            for (name, f) in [
                ("STR", a.gamma[1]),
                ("EQU", a.equ[1]),
                ("GZG charakteristisch", 1.),
            ] {
                if f > 0. {
                    plus(&format!("{name} führt"), a.alpha * f);
                    plus(&format!("{name} begleitet"), x * f);
                }
            }
            plus("GZG häufig führt", y);
            plus("GZG häufig begleitet / quasi-ständig", z);
        }
        a.kategorie = format!("{} · {}", z.code, z.name);
        if !self.klasse.is_empty() {
            a.kategorie += &format!(" · {}", self.klasse)
        }
        if self.punkt {
            a.kategorie += if z.code.starts_with('F') && de {
                " · Achslast"
            } else {
                " · Einzellast"
            }
        }
        Ok(Vorschau {
            aktion: a,
            k,
            werte,
            einheit,
            weg,
        })
    }
    fn vorbereiten(
        &self,
        id: &str,
        land: &str,
        region: &str,
        basis: &str,
        v: &Aktion,
    ) -> R<Vorschau> {
        let de = kontext(land, region, basis)?;
        let z = liste(de)
            .into_iter()
            .find(|z| z.code == self.code)
            .ok_or("Katalogzeile auswählen")?;
        let mut p = self.ansatz(de, &z, v)?;
        if id.trim().is_empty()
            || !datum(&self.datum)
            || self.regel.trim().len() < 5
            || self.beleg.trim().len() < 5
        {
            return Err(
                "Stichtag JJJJ-MM-TT, Landesvorschrift und Lastquelle mit Abschnitt angeben".into(),
            );
        }
        let fremd = if de { "ÖNORM" } else { "DIN EN" };
        if [
            &self.regel,
            &self.beleg,
            &self.abschnitt,
            &self.klasse,
            &self.hinweis,
        ]
        .iter()
        .any(|s| {
            s.to_uppercase().contains(fremd) || s.contains(MARK) || s.chars().any(char::is_control)
        }) {
            return Err("Widersprüchliche Länderangabe oder ungültiger Beleg".into());
        }
        if self.eigen(de)
            && (self.abschnitt.trim().len() < 5
                || self.klasse.trim().is_empty()
                || self.hinweis.trim().len() < 5)
        {
            return Err(
                "Projektklasse, Begründung und Abschnitt der nationalen Faktoren ergänzen".into(),
            );
        }
        if !de && (!self.abschnitt.contains(AT) || !self.beleg.contains("ÖNORM")) {
            return Err(format!(
                "Österreichische Lastquelle mit ÖNORM und Faktoren aus {AT} samt Abschnitt belegen"
            ));
        }
        if !self.pruefung {
            return Err("Geltung, Anwendungsgrenzen und Zuordnung zum Basisfall prüfen".into());
        }
        if self.eigen(de)
            && !de
            && !self.beleg.contains("ÖNORM B 1991-1-1:2020-12-01")
            && !matches!(z.code, "S" | "T" | "W" | "Q")
        {
            return Err(
                "ÖNORM B 1991-1-1:2020-12-01 und Abschnitt für die österreichische Nutzung angeben"
                    .into(),
            );
        }
        let a = &mut p.aktion;
        let art = if self.eigen(de) {
            "Projektwerte"
        } else {
            "DE-Katalog"
        };
        let quellen=format!("{art} · {land} {region} {} · {} · {basis} · RC{} · {} · {} · {} · {} · {} {} · {} · {} γSTR {:?}, γEQU {:?}, ψ {:?}, α {}, ξ {}",self.datum,self.regel,self.rc,z.quelle,self.beleg,self.abschnitt,self.hinweis,p.k,p.einheit,z.hinweis,p.weg,a.gamma,a.equ,a.psi,a.alpha,a.xi);
        let quellen = quellen.replace(" ·  · ", " · ").replace(" ·  · ", " · ");
        let data = serde_json::to_string(self).map_err(|_| "Eingabe nicht speicherbar")?;
        a.quelle = format!("{quellen}{MARK}{data}");
        let sig = signatur(id, land, region, basis, a);
        a.quelle += &format!(" · {sig}");
        Ok(p)
    }
}
fn signatur(id: &str, land: &str, region: &str, basis: &str, a: &Aktion) -> String {
    hash(&(
        id,
        land,
        region,
        basis,
        a.art,
        &a.kategorie,
        &a.quelle,
        a.gamma,
        a.equ,
        a.psi,
        a.alpha,
        a.xi,
        a.unfall,
    ))
}
// Kann zusätzlich im zentralen Ansatz::bilden vor der Fallbildung aufgerufen werden.
pub(crate) fn pruefen(id: &str, land: &str, region: &str, basis: &str, v: &Aktion) -> R<()> {
    if !v.quelle.contains(MARK) {
        return Ok(());
    }
    let (text, sig) = v
        .quelle
        .rsplit_once(" · ")
        .ok_or("Katalogbeleg unvollständig")?;
    let mut a = v.clone();
    a.quelle = text.into();
    if signatur(id, land, region, basis, &a) != sig {
        return Err(format!(
            "{id} · Katalogbezug veraltet. Neu übernehmen oder durch eigenen Beleg ersetzen."
        ));
    }
    let w = lesen(v).ok_or("Katalogbeleg nicht lesbar")?;
    if w.vorbereiten(id, land, region, basis, v)?.aktion != *v {
        return Err(format!("{id} · Katalog geändert. Ansatz erneut prüfen."));
    }
    Ok(())
}
fn lesen(v: &Aktion) -> Option<Wahl> {
    let data = v.quelle.split_once(MARK)?.1.rsplit_once(" · ")?.0;
    serde_json::from_str(data).ok()
}
/// Eine Wetterstellung erhält einen eigenen, am Ziel neu geprüften Beleg.
pub(crate) fn wetterfall(
    n: &crate::norm::Ansatz,
    v: &Aktion,
    code: &str,
    vorlage: &str,
    id: &str,
) -> R<Aktion> {
    if v.quelle.contains(MARK) {
        pruefen(vorlage, &n.country, &n.region, &n.basis, v)?;
        let w = lesen(v).ok_or("Katalogbeleg für das Lastbild fehlt.")?;
        if w.code != code {
            return Err(format!("{id} · Katalogzeile passt nicht zur Wetterart."));
        }
        return Ok(w
            .vorbereiten(id, &n.country, &n.region, &n.basis, v)?
            .aktion);
    }
    if v.art != crate::norm::Art::Q || v.kategorie.trim().is_empty() || v.quelle.trim().len() < 8 {
        return Err(format!(
            "{id} · Lastart und belastbare Quelle der Kombinationsfaktoren angeben."
        ));
    }
    Ok(v.clone())
}

/// Die Einwirkungsart bleibt gleich. Flächenreduktionen dürfen nach
/// dem Aufteilen der Bezugsfläche nicht einfach übernommen werden.
pub(crate) fn flaechenstellung(
    n: &crate::norm::Ansatz,
    von: &str,
    id: &str,
    qk: f64,
    klasse: &str,
    grund: &str,
) -> R<Aktion> {
    let a = n
        .aktionen
        .get(von)
        .ok_or("Erst die Flächenaktion klassifizieren.")?;
    if a.art != Art::Q
        || a.psi.is_none()
        || a.gamma[1] <= 0.
        || a.quelle.trim().len() < 5
        || a.alpha != 1.
    {
        return Err(format!("{von} · Belegte qk-Aktion ohne Flächen- oder Geschossreduktion erforderlich. Die maßgebende Fläche ändert sich."));
    }
    pruefen(von, &n.country, &n.region, &n.basis, a)?;
    let mut neu = a.clone();
    if let Some(w) = lesen(a) {
        if w.punkt || w.reduktion != 0 {
            return Err("Katalogansatz für unverminderte Flächenlast auswählen.".into());
        }
        neu = w
            .vorbereiten(id, &n.country, &n.region, &n.basis, a)?
            .aktion;
        raumwert(&neu, klasse, false, std::iter::once(qk))?;
    } else if id != von {
        neu.quelle = format!(
            "{} · Feld {} aus {} · {} · {}",
            n.country, id, von, grund, a.quelle
        );
    }
    Ok(neu)
}

/// Eine Punktstellung erhält einen eigenen Beleg. Die fallgebundene
/// Signatur einer geprüften Flächenaktion ist nicht übertragbar.
pub(crate) fn einzelstellung(
    n: &crate::norm::Ansatz,
    quelle: &str,
    ziel: &str,
    q: f64,
    klasse: &str,
) -> R<Aktion> {
    let a = n
        .aktionen
        .get(quelle)
        .ok_or("Erst die Flächenaktion eingeben.")?;
    let mut neu = n
        .aktionen
        .get(ziel)
        .ok_or("Lastbilanz zuerst übernehmen.")?
        .clone();
    if a.art != Art::Q
        || neu.art != Art::Q
        || a.psi.is_none()
        || a.gamma[1] <= 0.
        || a.quelle.trim().len() < 5
        || !neu.quelle.is_empty()
        || neu.gamma != [0.; 2]
        || neu.equ != [0.; 2]
        || neu.psi.is_some()
        || neu.kategorie != klasse
        || neu.alpha != 1.
        || !neu.gruppe.is_empty()
        || neu.muster != Muster::Zusammen
        || neu.xi != 0.
        || neu.unfall.is_some()
    {
        return Err(
            "Gültige Q-Flächenaktion und unbearbeitete örtliche Stellung erforderlich.".into(),
        );
    }
    pruefen(quelle, &n.country, &n.region, &n.basis, a)?;
    if let Some(mut w) = lesen(a) {
        if w.punkt {
            return Err("Quellaktion ist keine Flächenlast.".into());
        }
        w.punkt = true;
        w.reduktion = 0;
        w.alpha = "1".into();
        w.wert = q.to_string();
        neu = w
            .vorbereiten(ziel, &n.country, &n.region, &n.basis, &neu)?
            .aktion;
        raumwert(&neu, klasse, true, std::iter::once(q))?;
    } else {
        neu.gamma = a.gamma;
        neu.psi = a.psi;
        neu.equ = a.equ;
        neu.quelle = format!(
            "{} · {} · Lage {} · Qk {q:.6} kN · α 1 · Projektfaktoren aus {} · {}",
            n.country, n.region, ziel, quelle, a.quelle
        );
    }
    Ok(neu)
}

/// Ein Lastkatalogeintrag ist keine zweite Last. Belegt er qk oder Qk einer
/// Raumzuweisung, müssen Lastform und charakteristischer Wert übereinstimmen.
pub(crate) fn raumwert(
    v: &Aktion,
    klasse: &str,
    lokal: bool,
    werte: impl Iterator<Item = f64>,
) -> R<()> {
    let Some(w) = lesen(v) else { return Ok(()) };
    let de = v.quelle.contains(DE);
    let z = liste(de)
        .into_iter()
        .find(|q| q.code == w.code)
        .ok_or("Katalogbezug fehlt.")?;
    for q in werte {
        if lokal != w.punkt || (de && z.code != klasse && z.code != "Q") {
            return Err("Raumkategorie oder Lastform weicht vom Einwirkungskatalog ab.".into());
        }
        let (k, e, _) = w.last(&z, de)?;
        if e != if lokal { "kN" } else { "kN/m²" } || (k - q).abs() > 1e-8 * (1. + q.abs()) {
            return Err(format!(
                "Raumlast {q:.4} stimmt nicht mit dem Katalogbezug {k:.4} {e} überein."
            ));
        }
    }
    Ok(())
}
