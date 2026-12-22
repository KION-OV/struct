//! Fachbereiche benutzen in der Suche, beim Öffnen und in der Auswahl dieselben Kennungen.
use crate::entwurf::Stand;

pub struct Bereich {
    pub id: usize,
    pub gruppe: &'static str,
    pub name: &'static str,
    begriffe: &'static str,
    pub aktiv: bool,
}
impl Bereich {
    pub fn passt(&self, q: &str) -> bool {
        let text =
            format!("{} {} {} Bemessung", self.gruppe, self.name, self.begriffe).to_lowercase();
        q.split_whitespace().all(|wort| text.contains(wort))
    }
}
pub fn liste(s: &Stand) -> Vec<Bereich> {
    let mut v = vec![];
    let mut add = |id, name, begriffe, aktiv| {
        v.push(Bereich {
            id,
            gruppe: gruppe(id),
            name,
            begriffe,
            aktiv,
        })
    };
    add(38, "Feld- und Schnittprüfung", "Feldmessung Durchbiegung Sehne Verformung Stahl Holz Platten Querkraft EC2 Streifen Material Bemessungsschnittgrößen", !s.felder.is_empty());
    add(39,"Nachweisplan","Bauteile Prüfplan Materialbemessung Stahlbeton Stahl Holz Mauerwerk Geotechnik Lastfälle Vollständigkeit",!s.pruefplan.is_empty());
    add(
        8,
        "Erdbeben",
        "EC8 Spektrum Eigenschwingung CQC 1998 Vertikalanteil XYZ Drift P-Delta Duktilität",
        s.erdbeben.is_some() || s.bebenraum.is_some(),
    );
    add(
        18,
        "Knicklast und Eigenformen",
        "Verzweigung Stabilität kritischer Lastfaktor Plattenbeulen",
        s.knicklast.is_some(),
    );
    add(
        5,
        "Stahlbetonstützen",
        "EC2 Druckglied Stützen Nennkrümmung 1992",
        !s.stuetzen.is_empty(),
    );
    add(
        33,
        "Stahlbetonträger",
        "EC2 Balken Plattenbalken T-Gurt Beton Rissbreite 1992",
        s.betontraeger.is_some(),
    );
    add(
        19,
        "Stahlbetonwände",
        "EC2 Wand Scheibe Bewehrung Höhenschnitt 1992",
        s.betonwand.is_some(),
    );
    add(
        21,
        "D-Bereiche",
        "EC2 Druckstrebe Stabwerk Knoten Zugband Konsole Sturz Auflager 1992",
        s.stabwerk.is_some(),
    );
    add(
        25,
        "Spannbeton",
        "EC2 Spannglied Spannkraft Anker Litzen Verluste Dekompression 1992",
        s.vorspannung.is_some(),
    );
    add(
        10,
        "Beton im Brandfall",
        "EC2 Feuerwiderstand 1992",
        s.betonbrand.is_some(),
    );
    add(
        13,
        "Mauerwerk",
        "EC6 Wand Mauerstein Mörtel 1996",
        s.mauerwerk.is_some(),
    );
    add(34,"Bewehrungsplanung","rebar Bewehrung Träger Stützen Platten Wände Pfahlköpfe Fundamente Spannstahl Zugbänder Verlegeplan Biegeliste",s.bewehrung.is_some());
    add(
        6,
        "Stahlbau",
        "EC3 Biegedrillknicken Profil Stabilität 1993",
        !s.stahlbau.is_empty(),
    );
    add(
        16,
        "Stahlanschlüsse",
        "EC3 Schweißnaht Schraube 1993",
        !s.stahlanschluss.is_empty(),
    );
    add(
        26,
        "Stützenfüße",
        "EC3 EC2 Fußplatte Anker Stahlstütze Betonausbruch Kontakt 1992 1993",
        s.stuetzenfuss.is_some(),
    );
    add(
        22,
        "Blechträger",
        "EC3 Beulen Klasse 4 Steg Schubbeulen Gurt Querlast 1993",
        s.blech.is_some(),
    );
    add(
        14,
        "Verbundbau",
        "EC4 Verbundträger Kopfbolzen 1994",
        s.verbund.is_some(),
    );
    add(
        30,
        "Kaltprofile",
        "EC3 1993-1-3 U C dünnwandig Lippen Beulen Forminstabilität Wölbtorsion",
        s.kaltprofil.is_some() || s.system.teile.iter().any(|t| t.kaltprofil.is_some()),
    );
    add(
        29,
        "Stahlermüdung",
        "EC3 1993 Kerbfall Rainflow Lastkollektiv Miner Schadenssumme",
        s.stahlermuedung.is_some(),
    );
    add(
        17,
        "Aluminium",
        "EC9 Wärmeeinfluss Legierung 1999",
        s.aluminium.is_some(),
    );
    add(
        12,
        "Stahl im Brandfall",
        "EC3 Feuerwiderstand 1993",
        !s.stahlbrand.is_empty(),
    );
    add(
        7,
        "Holzbau",
        "EC5 Holzträger Holzstab 1995",
        !s.holzbau.is_empty(),
    );
    add(
        35,
        "Holzwerkplanung",
        "timber Abbund Werkstatt Baugruppen Bohrungen Stifte Maschinen Aufspannung",
        s.holzwerk.is_some(),
    );
    add(
        11,
        "Holzanschlüsse",
        "EC5 Holzverbindung Bolzen 1995",
        !s.holzanschluss.is_empty(),
    );
    add(
        20,
        "Holzdetails",
        "EC5 Ausklinkung Öffnung Durchbruch Querzug 1995",
        s.holzdetails.is_some(),
    );
    add(
        23,
        "Holzdecken",
        "EC5 Schwingungen Frequenz Holzbalkendecke Durchbiegung 1995",
        s.holzdecke.is_some(),
    );
    add(
        27,
        "Holztafelwände",
        "EC5 Scheiben Wand Holzrahmen Anker Platten Beplankung 1995",
        s.holztafel.is_some(),
    );
    add(
        31,
        "Brettsperrholz",
        "EC5 Holzplatte CLT BSP Schichtaufbau Rollschub Orthotropie 1995",
        s.brettsperrholz.is_some() || !s.system.schichtplatten.is_empty(),
    );
    add(
        15,
        "Holz im Brandfall",
        "EC5 Feuerwiderstand Abbrand 1995",
        !s.holzbrand.is_empty(),
    );
    add(
        40,
        "Setzungslinien",
        "Geotechnik Bodenplatte Sohldruck Differenzsetzung Neigung Messlinie Bettung GEO",
        !s.sohllinien.is_empty(),
    );
    add(
        9,
        "Gründung",
        "EC7 Einzelfundament Sohle Baugrund Grundbruch 1997",
        s.gruendung.is_some(),
    );
    add(
        24,
        "Setzungen und Grundwasser",
        "EC7 Baugrund Schichten Setzung Differenzverdrehung UPL HYD Auftrieb Grundbruch 1997",
        s.baugrund.is_some(),
    );
    add(
        28,
        "Pfahlgruppen",
        "EC7 Tiefgründung Pfahl Bohrpfahl Zugpfahl Block Interaktion 1997",
        s.pfahlgruppe.is_some(),
    );
    add(
        32,
        "Stützwand",
        "EC7 EC2 Erddruck Wasser Winkelstützwand Grundbruch",
        s.system.stuetzwand.is_some(),
    );
    add(
        36,
        "Werkpläne und Listen",
        "Ausführung Stahl Biegeliste Stahlliste Zuschnitt Teileliste Stückliste Verlegeplan",
        false,
    );
    add(
        37,
        "Dokumentation",
        "Berichte Berechnung Prüfbericht Ausgaben Revisionen Archiv",
        false,
    );
    v
}

pub fn einstieg(s: &Stand) -> Option<usize> {
    let fach = liste(s);
    let mut aktiv = fach.iter().filter(|z| z.aktiv);
    let id = aktiv.next()?.id;
    if aktiv.next().is_none() {
        return Some(id);
    }
    // Ein eigener Anschluss- oder Brandentwurf kann den Kaltzustand mitführen.
    let mut extra = fach.iter().filter(|z| z.aktiv && !matches!(z.id, 5..=7));
    let zusatz = extra.next()?.id;
    if extra.next().is_none() && s.system.teile.len() == 1 {
        Some(zusatz)
    } else {
        None
    }
}

pub const BEREICHE: &[(&str, usize, &str, usize)] = &[
    (crate::profil::GRUPPE, 0, "tragwerk", 4),
    ("Massivbau", 5, "massivbau", 5),
    ("Bewehrung", 34, "bewehrung", 13),
    ("Holzbau", 7, "holzbau", 7),
    ("Stahlbau", 6, "stahlbau", 6),
    ("Geotechnik", 9, "geotechnik", 8),
    ("Ausführung", 36, "ausfuehrung", 22),
    ("Dokumentation", 37, "dokumentation", 10),
];
pub fn gruppe(id: usize) -> &'static str {
    BEREICHE[match id {
        5 | 33 | 19 | 21 | 25 | 10 | 13 => 1,
        34 => 2,
        7 | 35 | 11 | 20 | 23 | 27 | 31 | 15 => 3,
        6 | 16 | 26 | 22 | 14 | 30 | 29 | 17 | 12 => 4,
        9 | 24 | 28 | 32 | 40 => 5,
        36 => 6,
        37 => 7,
        _ => 0,
    }]
    .0
}
