//! Exposition, Mindestfestigkeit und Beiträge zur Dauerhaftigkeit.
use super::{kern::Lauf, *};

pub(super) const KLASSEN: &[(&str, &str)] = &[
    ("X0", "Kein Angriffsrisiko"),
    ("XC1", "Trocken oder ständig nass"),
    ("XC2", "Nass, selten trocken"),
    ("XC3", "Mäßig feucht"),
    ("XC4", "Wechselnd nass und trocken"),
    ("XD1", "Chloride, mäßig feucht"),
    ("XD2", "Chloride, nass"),
    ("XD3", "Chloride, wechselnd nass"),
    ("XS1", "Meerluft"),
    ("XS2", "Unter Meerwasser"),
    ("XS3", "Gezeiten, Spritzwasser"),
    ("XF1", "Frost, mäßig wassergesättigt"),
    ("XF2", "Wie XF1 mit Taumittel"),
    ("XF3", "Frost, stark wassergesättigt"),
    ("XF4", "Wie XF3 mit Taumittel oder Meerwasser"),
    ("XA1", "Schwacher chemischer Angriff"),
    ("XA2", "Mäßiger chemischer Angriff"),
    ("XA3", "Starker chemischer Angriff"),
    ("XM1", "Mäßiger Verschleiß"),
    ("XM2", "Starker Verschleiß"),
    ("XM3", "Sehr starker Verschleiß"),
];
const C: &[(u8, u8)] = &[
    (12, 15),
    (16, 20),
    (20, 25),
    (25, 30),
    (30, 37),
    (35, 45),
    (40, 50),
    (45, 55),
    (50, 60),
    (55, 67),
    (60, 75),
    (70, 85),
    (80, 95),
    (90, 105),
];
const LC: &[(u8, u8)] = &[
    (12, 13),
    (16, 18),
    (20, 22),
    (25, 28),
    (30, 33),
    (35, 38),
    (40, 44),
    (45, 50),
    (50, 55),
    (55, 60),
    (60, 66),
    (70, 77),
    (80, 88),
];
pub(super) fn festigkeiten(leicht: bool) -> &'static [(u8, u8)] {
    if leicht {
        LC
    } else {
        C
    }
}
pub(super) fn klasse(f: f64, leicht: bool) -> String {
    festigkeiten(leicht)
        .iter()
        .find(|&&(z, _)| f == f64::from(z))
        .map_or_else(
            || format!("fck = {} MPa", mm(f)),
            |(z, w)| format!("{}{z}/{w}", if leicht { "LC" } else { "C" }),
        )
}
fn kleiner(f: f64) -> f64 {
    C.iter()
        .map(|&(z, _)| f64::from(z))
        .take_while(|&z| z < f)
        .last()
        .unwrap_or(f)
}
pub(super) fn korrosion(x: &str) -> bool {
    matches!(
        x,
        "X0" | "XC1" | "XC2" | "XC3" | "XC4" | "XD1" | "XD2" | "XD3" | "XS1" | "XS2" | "XS3"
    )
}
pub(super) fn chlorid(x: &str) -> bool {
    x.starts_with("XD") || x.starts_with("XS")
}
pub(super) fn erlaubt_lp(x: &str) -> bool {
    chlorid(x) || matches!(x, "XA2" | "XA3")
}
pub(super) fn erlaubt_r(x: &str, lp: bool) -> bool {
    matches!(x, "XD2" | "XS2" | "XA2") || (!lp && matches!(x, "XF2" | "XF3"))
}

pub(super) struct Dur {
    pub x: String,
    pub basis: f64,
    pub gamma: f64,
    pub abzug: f64,
    pub dev: f64,
    pub spann_plus: f64,
}

fn lp_erfuellt(v: &Eingabe, a: &Anforderung) -> bool {
    v.luftporen
        && belegt(&v.beton)
        && belegt(&a.quelle)
        && v.luft.zip(a.luft_min).is_some_and(|(ist, min)| ist >= min)
}

fn fck_de(v: &Eingabe, x: &str, a: &Anforderung, l: &mut Lauf<'_>) -> f64 {
    // Anhang E.1DE. Fußnoten a und c sind Alternativen, niemals kumulativ.
    let mut grenze = match x {
        "X0" => 12.0,
        "XC1" | "XC2" => 16.0,
        "XC3" => 20.0,
        "XC4" | "XA1" | "XF1" => 25.0,
        "XD1" | "XS1" => 30.0,
        "XD2" | "XD3" | "XS2" | "XS3" | "XA2" | "XA3" => 35.0,
        "XF2" | "XF3" if lp_erfuellt(v, a) => 25.0,
        "XF2" | "XF3" => 35.0,
        "XF4" => match v.xf4 {
            Frost::Regel => {
                if !v.luftporen {
                    l.fehler("XF4 verlangt für den gewählten Regelweg Luftporenbeton.")
                }
                30.0
            }
            Frost::Erdfeucht => {
                l.grenze("XF4, erdfeucht, w/z", v.wz, Some(0.40), false);
                30.0
            }
            Frost::Raeumer => {
                l.grenze("XF4, Räumerlaufbahn, w/z", v.wz, Some(0.35), false);
                l.grenze(
                    "XF4, Räumerlaufbahn, Zement in kg/m³",
                    v.zement,
                    Some(360.0),
                    true,
                );
                40.0
            }
        },
        "XM1" if v.din_f => 30.0,
        "XM2" if v.din_f && a.xm2_behandlung => 30.0,
        "XM2" | "XM3" if v.din_f => 35.0,
        _ => {
            if a.fck.is_none() {
                l.offen(format!(
                    "{x} benötigt die Mindestfestigkeit aus der zugehörigen Betonspezifikation."
                ))
            }
            0.0
        }
    };
    if a.niedrigere_klasse {
        let lp = (erlaubt_lp(x) || v.din_f && x.starts_with("XM")) && lp_erfuellt(v, a);
        let r = erlaubt_r(x, v.luftporen) && v.langsam && v.r.is_some_and(|r| r < 0.30);
        if !(lp || r) {
            l.offen(format!(
                "{x} erfüllt die Voraussetzungen der gewählten Klassenminderung nach E.1DE nicht."
            ))
        } else if !belegt(&a.quelle) || !belegt(&v.beton) {
            l.offen(format!(
                "{x} benötigt den Nachweis der Klassenminderung nach E.1DE."
            ))
        } else {
            grenze = kleiner(grenze);
            l.zeile(format!(
                "{x} · Eine Klasse geringer nach {}.",
                if x.starts_with("XM") {
                    "F.2.2, Fußnote d · Luftporen"
                } else if lp {
                    "E.1DE, Fußnote a · Luftporen"
                } else {
                    "E.1DE, Fußnote c · r < 0,30, 28-Tage-Prüfung"
                }
            ));
        }
    }
    grenze
}

fn dauer_de(v: &Eingabe, x: &str, a: &Anforderung, l: &mut Lauf<'_>) -> Dur {
    // NA Tabellen 4.3DE bis 4.5DE. Ein zusätzlicher projektbezogener
    // Mindestwert darf durch den Tabellenabzug nicht unterschritten werden.
    let (basis, gamma, schwelle): (f64, f64, Option<f64>) = match x {
        "X0" | "XC1" => (10.0, 0.0, None),
        "XC2" => (20.0, 0.0, Some(25.0)),
        "XC3" => (20.0, 0.0, Some(30.0)),
        "XC4" => (25.0, 0.0, Some(35.0)),
        "XD1" | "XS1" => (30.0, 10.0, Some(40.0)),
        "XD2" | "XS2" => (35.0, 5.0, Some(45.0)),
        "XD3" | "XS3" => (40.0, 0.0, Some(45.0)),
        _ => unreachable!("Nur Bewehrungskorrosion"),
    };
    let mut abzug = 0.0;
    if a.abzug {
        if let Some(mut f) = schwelle {
            if chlorid(x) && lp_erfuellt(v, a) {
                f = kleiner(f)
            }
            if v.leicht || v.fck < f || v.wz.is_none() || !belegt(&a.quelle) || !belegt(&v.beton) {
                l.offen(format!("{x} · 4.3DE verlangt mindestens {}, passenden w/z-Wert und belegte Zuordnung für Normalbeton. Abzug ausgesetzt.",klasse(f,false)))
            } else {
                l.zeile(format!("{x} · 4.3DE, Schwelle {}. Nachgewiesene Zuordnung von Festigkeit und w/z-Wert.",klasse(f,false)));
                abzug = 5.0;
            }
        } else {
            l.offen(format!("{x} lässt keinen Abzug nach Tabelle 4.3DE zu."))
        }
    }
    Dur {
        x: x.into(),
        basis,
        gamma,
        abzug,
        dev: if x == "XC1" { 10.0 } else { 15.0 },
        spann_plus: if x == "X0" { 0.0 } else { 10.0 },
    }
}

pub(super) fn anforderungen(v: &Eingabe, d: &Detail, l: &mut Lauf<'_>) -> R<Vec<Dur>> {
    if d.x.len() > 40 {
        return Err("Zu viele Expositionsklassen an einer Oberfläche.".into());
    }
    if !d.x.keys().any(|x| korrosion(x)) {
        l.offen("Die Klasse für Bewehrungskorrosion fehlt. XF, XA und XM allein bestimmen keine Korrosionsdeckung.")
    }
    if d.x.contains_key("X0") {
        if d.x.len() > 1 {
            l.fehler("X0 ist mit einer weiteren Angriffsklasse unvereinbar.")
        }
        if v.de() {
            l.grenze("X0, relative Feuchte in %", d.rh, Some(30.0), false);
        }
    }
    if v.de() && !matches!(d.feuchte.as_str(), "WO" | "WF" | "WA") {
        l.offen("Feuchtigkeitsklasse WO, WF oder WA nach Tabelle 4.1 NA.7 und Zusatzanforderungen der Betonspezifikation prüfen.");
    }
    if !belegt(&d.eingestuft) {
        l.offen("Umgebung, Feuchte und Einstufung dieser Oberfläche begründen.");
    }
    if d.befahren && d.x.keys().any(|x| chlorid(x)) && !belegt(&d.schutz) {
        l.offen("Dach- oder Verkehrsfläche mit Chloriden benötigt ein Schutz-, Inspektions- und Instandhaltungskonzept für Risse.");
    }
    if d.x.contains_key("XA3") && !belegt(&d.schutz) {
        l.offen("Schutz gegen starken chemischen Angriff belegen.")
    }
    l.zeile(format!(
        "Einstufung · {}. Feuchte {}. RH {} %. {}",
        d.eingestuft,
        d.feuchte,
        wert(d.rh),
        if d.befahren {
            "Dach- oder Verkehrsfläche."
        } else {
            ""
        }
    ));
    if !d.schutz.trim().is_empty() {
        l.zeile(format!("Schutz und Instandhaltung · {}", d.schutz))
    }
    let mut regeln = Vec::new();
    for (x, a) in &d.x {
        if !KLASSEN.iter().any(|(code, _)| code == x)
            && (v.de()
                || x.len() > 18
                || !x.starts_with('X')
                || !x
                    .bytes()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'_'))
        {
            return Err(format!("Ungültige Expositionsklasse {x}."));
        }
        optional(a.fck, 1.0, 120.0, "Mindestdruckfestigkeit")?;
        optional(a.dur, 0.0, 500.0, "Mindestdeckung für die Dauerhaftigkeit")?;
        optional(a.gamma, 0.0, 200.0, "Sicherheitselement")?;
        optional(a.dev, 0.0, 200.0, "Vorhaltemaß für Dauerhaftigkeit")?;
        optional(a.wz_max, 0.01, 2.0, "Höchster w/z-Wert")?;
        optional(a.zement_min, 1.0, 1500.0, "Mindestzementgehalt")?;
        optional(a.luft_min, 0.01, 50.0, "Mindestluftgehalt")?;
        if !belegt(&a.quelle) {
            l.offen(format!(
                "{x} · Fundstelle für Betonspezifikation, Grenzwerte und Erfüllung fehlt."
            ))
        }
        let auswahl = mischung::grenzen(v, x, a, l)?;
        let a = &auswahl;
        let f = if v.de() {
            let f = fck_de(v, x, a, l);
            if v.leicht && a.fck.is_none() {
                l.offen(format!(
                    "{x} · Mindestfestigkeit und zusätzliche LC-Anforderungen belegen."
                ))
            }
            if a.dur.is_some() || a.gamma.is_some() || a.dev.is_some() {
                return Err(format!(
                    "{x} · Deutsche Tabellenwerte dürfen nicht überschrieben werden."
                ));
            }
            f.max(a.fck.unwrap_or_default())
        } else {
            if a.abzug || a.niedrigere_klasse {
                return Err(format!(
                    "{x} · Keine deutschen Klassenminderungen im österreichischen Profil."
                ));
            }
            if a.fck.is_none() {
                l.offen(format!(
                    "{x} · Mindestfestigkeit nach B 4710-1 und Projektvorgaben fehlt."
                ))
            }
            a.fck.unwrap_or_default()
        };
        l.wert.fck_min = l.wert.fck_min.max(f);
        if f > v.fck {
            l.fehler(format!("{x} verlangt mindestens {}. Vorgesehen ist {}. Festigkeit auch für Mindestbewehrung und Rissbreite abgleichen.",klasse(f,v.leicht),klasse(v.fck,v.leicht)));
        }
        l.zeile(format!("{x} · Mindestfestigkeit {}, vorhanden {}. w/z ≤ {}, Zement ≥ {} kg/m³, Luft ≥ {} %. {}",
            if f>0.0{klasse(f,v.leicht)}else{"offen".into()},klasse(v.fck,v.leicht),wert(a.wz_max),wert(a.zement_min),wert(a.luft_min),a.quelle));
        l.grenze(&format!("{x}, w/z"), v.wz, a.wz_max, false);
        l.grenze(
            &format!("{x}, Zement in kg/m³"),
            v.zement,
            a.zement_min,
            true,
        );
        l.grenze(&format!("{x}, Luftgehalt in %"), v.luft, a.luft_min, true);
        if v.luftporen
            && (x.starts_with("XF")
                || a.niedrigere_klasse && (erlaubt_lp(x) || v.din_f && x.starts_with("XM"))
                || a.abzug && chlorid(x))
            && a.luft_min.is_none()
        {
            l.offen(format!(
                "{x} · Mindestluftgehalt vor dem Einbau für den LP-Ansatz belegen."
            ));
        }
        if korrosion(x) {
            let t = if v.de() {
                dauer_de(v, x, a, l)
            } else {
                let (Some(basis), Some(gamma), Some(dev)) = (a.dur, a.gamma, a.dev) else {
                    l.offen(format!("{x} · cmin,dur, Δcdur,γ und Δcdev,dur für die verwendeten Stähle nach ÖNORM ergänzen."));
                    continue;
                };
                Dur {
                    x: x.clone(),
                    basis,
                    gamma,
                    abzug: 0.0,
                    dev,
                    spann_plus: 0.0,
                }
            };
            l.zeile(format!("{x} · cmin,dur {} mm, Δcdur,γ {} mm, Festigkeitsabzug {} mm, Δcdev,dur vor Anpassung {} mm. {}",
                mm(t.basis),mm(t.gamma),mm(t.abzug),mm(t.dev),
                if v.de(){"4.3DE bis 4.5DE. Δcdur,add = 0 mm nach NA/A1."}else{"Maßgebende Projektwerte für alle vorhandenen Stahlsorten."}));
            regeln.push(t);
        } else if a.dur.is_some() || a.gamma.is_some() || a.dev.is_some() || a.abzug {
            return Err(format!(
                "{x} · Die Korrosionsdeckung gehört zu X0, XC, XD oder XS."
            ));
        }
    }
    Ok(regeln)
}
