//! Die lokale Auslegung eindeutiger Kurzbefehle dient als Gegenprüfung nach der KI-Antwort.
use crate::fach::{Feld, Vorgabe};

#[derive(Debug, Clone, PartialEq)]
pub struct Auftrag {
    pub index: usize,
    pub ziel: String,
    pub aktion: &'static str,
    pub mm: Option<i32>,
    pub maximum: Option<bool>,
}
fn norm(s: &str) -> String {
    s.trim()
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
fn ziel(f: &Feld, s: &mut String) -> Result<(usize, String), String> {
    let mut namen = vec![(0, "Feld", false)];
    namen.extend(
        f.eingabe
            .zones
            .iter()
            .enumerate()
            .map(|(i, b)| (i + 1, b.name.as_str(), b.support)),
    );
    let mut treffer = vec![];
    for (i, name, locked) in &namen {
        let n = norm(name);
        if n.is_empty() {
            return Err("Bereich zuerst benennen.".into());
        }
        for prefix in ["im bereich ", "im feld ", "in ", "bereich ", "im ", ""] {
            let wort = format!(" {prefix}{n} ");
            if s.contains(&wort) {
                treffer.push((wort.len(), *i, *name, *locked, wort));
                break;
            }
        }
    }
    treffer.sort_by_key(|t| std::cmp::Reverse(t.0));
    if let Some((len, i, name, locked, wort)) = treffer.first() {
        if treffer.get(1).is_some_and(|t| t.0 == *len) || s.matches(wort).count() != 1 {
            return Err("Welcher einzelne Bereich ist gemeint?".into());
        }
        if *locked {
            return Err(
                "Die Auflagerzone ist geschützt. Welches freie Feld soll bearbeitet werden?".into(),
            );
        }
        *s = s.replacen(wort, " ", 1);
        Ok((*i, name.to_string()))
    } else if namen.len() == 1 {
        Ok((0, "Feld".into()))
    } else {
        Err(format!(
            "Welches Feld ist gemeint? Bitte einen Bereich nennen · {}",
            namen
                .iter()
                .filter(|n| !n.2)
                .map(|n| n.1)
                .collect::<Vec<_>>()
                .join(", ")
        ))
    }
}
impl Auftrag {
    pub fn lesen(f: &Feld, text: &str) -> Result<Self, String> {
        let mut s = norm(text);
        if s.is_empty() {
            return Err("Was soll geprüft oder geändert werden?".into());
        }
        s = s.trim_end_matches(['.', '!']).to_owned();
        for suffix in [
            "behalte beide randachsen",
            "behalte beide randbügel bei",
            "behalte die randachsen bei",
            "randachsen unverändert lassen",
        ] {
            if let Some(rest) = s.strip_suffix(suffix) {
                s = rest
                    .trim_end_matches([' ', '.', ','])
                    .trim_end_matches(" und")
                    .to_owned();
                if s.split_whitespace()
                    .any(|w| matches!(w, "start" | "ende" | "anfang" | "endachse" | "startachse"))
                {
                    return Err("Randachsen beibehalten oder eine Grenze verschieben?".into());
                }
                break;
            }
        }
        let mut s = format!(" {} ", norm(&s.replace(':', " ")));
        let (index, ziel) = ziel(f, &mut s)?;
        let mut auftrag = Self {
            index,
            ziel,
            aktion: "inspectLinks",
            mm: None,
            maximum: None,
        };
        let mut words = vec![];
        for w in s.split_whitespace() {
            if let Some(i) = w.find(|c: char| !c.is_ascii_digit()).filter(|i| *i > 0) {
                words.push(&w[..i]);
                words.push(&w[i..])
            } else {
                words.push(w)
            }
        }
        let hat = |liste: &[&str]| words.iter().any(|w| liste.contains(w));
        if hat(&[
            "prüfe",
            "prüfen",
            "zeige",
            "kontrolliere",
            "kontrollieren",
            "vergleiche",
            "wieviele",
            "wie",
        ]) || s.contains('?')
        {
            return Ok(auftrag);
        }
        let exakt = hat(&["exakt", "genau", "alle"]);
        let max = hat(&["höchstens", "maximal", "max", "höchstabstand", "≤"]);
        let arten = [
            (
                "spacing",
                hat(&[
                    "abstand",
                    "bügelabstand",
                    "achsabstand",
                    "höchstabstand",
                    "teilung",
                    "alle",
                ]),
            ),
            (
                "start",
                hat(&["start", "anfang", "startachse", "feldanfang"]),
            ),
            ("end", hat(&["ende", "endachse", "feldende"])),
            ("fix", hat(&["fixiere", "fixieren", "sperre", "fixpunkt"])),
            ("loesen", hat(&["löse", "lösen", "entferne", "entsperre"])),
        ];
        if hat(&["entferne", "löse", "lösen"]) && !hat(&["fixierung"]) {
            return Err(
                "Soll eine Fixierung gelöst werden? Bitte Fixierung und Achsmaß angeben.".into(),
            );
        }
        let mut arten = arten.into_iter().filter(|x| x.1);
        let Some((art, _)) = arten.next() else {
            return Err(
                "Was soll ich ändern? Bitte Abstand, Feldgrenze oder Fixierung angeben.".into(),
            );
        };
        if arten.next().is_some() || exakt && max {
            return Err(
                "Bitte nur eine Änderung und eine eindeutige Abstandsregel angeben.".into(),
            );
        }
        let mut rest = vec![];
        let mut it = words.into_iter();
        while let Some(w) = it.next() {
            if w.bytes().all(|c| c.is_ascii_digit()) {
                if auftrag.mm.is_some() {
                    return Err("Welches einzelne Maß soll gelten?".into());
                }
                let faktor = match it.next() {
                    Some("mm") => 1,
                    Some("cm") => 10,
                    _ => {
                        return Err("Welche Einheit hat das Maß? Bitte mm oder cm ergänzen.".into())
                    }
                };
                auftrag.mm = Some(
                    w.parse::<i32>()
                        .ok()
                        .and_then(|n| n.checked_mul(faktor))
                        .filter(|n| (1..=100000).contains(n))
                        .ok_or("Bitte ein positives ganzzahliges Maß mit Einheit angeben.")?,
                );
            } else if !matches!(
                w,
                "bitte"
                    | "ändere"
                    | "ändern"
                    | "setze"
                    | "setzen"
                    | "verschiebe"
                    | "verlege"
                    | "teile"
                    | "ein"
                    | "stelle"
                    | "auf"
                    | "bei"
                    | "den"
                    | "die"
                    | "das"
                    | "einen"
                    | "eine"
                    | "nur"
                    | "ausschließlich"
                    | "mit"
                    | "von"
                    | "zu"
                    | "bügel"
                    | "bügelachse"
                    | "achse"
                    | "abstand"
                    | "bügelabstand"
                    | "achsabstand"
                    | "höchstabstand"
                    | "teilung"
                    | "alle"
                    | "exakt"
                    | "genau"
                    | "höchstens"
                    | "maximal"
                    | "max"
                    | "≤"
                    | "start"
                    | "anfang"
                    | "startachse"
                    | "feldanfang"
                    | "ende"
                    | "endachse"
                    | "feldende"
                    | "fixiere"
                    | "fixieren"
                    | "sperre"
                    | "fixpunkt"
                    | "löse"
                    | "lösen"
                    | "entferne"
                    | "entsperre"
                    | "fixierung"
            ) {
                rest.push(w)
            }
        }
        if !rest.is_empty() {
            return Err(format!("Was bedeutet „{}“ für diesen Bereich? Bitte den Auftrag auf eine eindeutige Änderung begrenzen.",rest.join(" ")));
        }
        if auftrag.mm.is_none() {
            return Err("Welches Maß soll gelten? Bitte eine Zahl mit mm oder cm eingeben.".into());
        }
        if art == "spacing" {
            if !max && !exakt {
                return Err("Ist der Abstand exakt oder als Höchstabstand gemeint? Bitte „exakt“ oder „höchstens“ ergänzen.".into());
            }
            auftrag.maximum = Some(max);
        } else if max {
            return Err("Für eine einzelne Achse bitte ein eindeutiges Maß angeben.".into());
        }
        auftrag.aktion = art;
        Ok(auftrag)
    }
    pub fn vorschau(&self, f: &Feld) -> Result<Vorgabe, String> {
        let mut v = f.eingabe.clone();
        let Some(x) = self.mm else { return Ok(v) };
        let b = if self.index == 0 && self.ziel == "Feld" {
            &mut v
        } else {
            &mut v
                .zones
                .iter_mut()
                .enumerate()
                .find(|(i, b)| *i + 1 == self.index && b.name == self.ziel && !b.support)
                .ok_or("Bereich geändert oder gesperrt.")?
                .1
                .distribution
        };
        match self.aktion {
            "spacing" => {
                b.spacing = format!("{x} mm");
                b.maximum = self.maximum.ok_or("Abstandsregel fehlt.")?
            }
            "diameter" => b.diameter = x,
            "radius" => b.radius = Some(x),
            "shift" => b.shift = x,
            "start" => b.start = x,
            "end" => b.end = x,
            "fix" if !b.locks.contains(&x) => {
                b.locks.push(x);
                b.locks.sort()
            }
            "loesen" if b.locks.contains(&x) => b.locks.retain(|n| *n != x),
            _ => return Err("Fixierung bereits vorhanden oder zu lösende Achse fehlt.".into()),
        }
        let z = f.layout(&v)?;
        if !z.konflikte.is_empty() {
            return Err(z.konflikte.join("\n"));
        }
        Ok(v)
    }
    pub fn beschreibung(&self) -> String {
        let label = match self.aktion {
            "spacing" if self.maximum == Some(true) => "Höchstabstand",
            "spacing" => "Exakter Abstand",
            "diameter" => "Bügeldurchmesser",
            "radius" => "Biegeradius",
            "shift" => "Seitlicher Versatz",
            "start" => "Startachse",
            "end" => "Endachse",
            "fix" => "Fixierung setzen",
            "loesen" => "Fixierung lösen",
            _ => return format!("{} · nur prüfen", self.ziel),
        };
        format!(
            "{} · {} {} mm",
            self.ziel,
            label,
            self.mm.unwrap_or_default()
        )
    }
}
