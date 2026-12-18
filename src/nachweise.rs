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
    let mut gruppe = |art, teile: &[(usize, &'static str, &'static str, bool)]| {
        for &(id, name, begriffe, aktiv) in teile {
            v.push(Bereich {
                id,
                gruppe: art,
                name,
                begriffe,
                aktiv,
            });
        }
    };
    gruppe(
        "Gesamtmodell",
        &[
            (
                8,
                "Erdbeben",
                "EC8 Spektrum Eigenschwingung CQC 1998 Vertikalanteil XYZ Drift P-Delta Duktilität",
                s.erdbeben.is_some()||s.bebenraum.is_some(),
            ),
            (
                18,
                "Knicklast und Eigenformen",
                "Verzweigung Stabilität kritischer Lastfaktor Plattenbeulen",
                s.knicklast.is_some(),
            ),
            (
                9,
                "Gründung",
                "EC7 Einzelfundament Sohle Baugrund Grundbruch 1997",
                s.gruendung.is_some(),
            ),
            (32,"Stützwand","EC7 EC2 Erddruck Wasser Winkelstützwand Grundbruch",s.system.stuetzwand.is_some()),
            (28,"Pfahlgruppen","EC7 Tiefgründung Pfahl Bohrpfahl Zugpfahl Block Interaktion 1997",s.pfahlgruppe.is_some()),
            (24,"Setzungen und Grundwasser","EC7 Baugrund Schichten Setzung Differenzverdrehung UPL HYD Auftrieb Grundbruch 1997",s.baugrund.is_some()),
        ],
    );
    gruppe(
        "Bauteile",
        &[
            (
                5,
                "Stahlbetonstützen",
                "EC2 Druckglied Stützen Nennkrümmung 1992",
                !s.stuetzen.is_empty(),
            ),
            (
                33,
                "Stahlbetonträger",
                "EC2 Balken Plattenbalken T-Gurt Beton Rissbreite 1992",
                s.betontraeger.is_some(),
            ),
            (
                19,
                "Stahlbetonwände",
                "EC2 Wand Scheibe Bewehrung Höhenschnitt 1992",
                s.betonwand.is_some(),
            ),
            (
                21,
                "D-Bereiche",
                "EC2 Druckstrebe Stabwerk Knoten Zugband Konsole Sturz Auflager 1992",
                s.stabwerk.is_some(),
            ),
            (
                25,
                "Spannbeton",
                "EC2 Spannglied Spannkraft Anker Litzen Verluste Dekompression 1992",
                s.vorspannung.is_some(),
            ),
            (
                6,
                "Stahlbau",
                "EC3 Biegedrillknicken Profil Stabilität 1993",
                !s.stahlbau.is_empty(),
            ),
            (
                30,
                "Kaltprofile",
                "EC3 1993-1-3 U C dünnwandig Lippen Beulen Forminstabilität Wölbtorsion",
                s.kaltprofil.is_some() || s.system.teile.iter().any(|t| t.kaltprofil.is_some()),
            ),
            (
                29,
                "Stahlermüdung",
                "EC3 1993 Kerbfall Rainflow Lastkollektiv Miner Schadenssumme",
                s.stahlermuedung.is_some(),
            ),
            (
                22,
                "Blechträger",
                "EC3 Beulen Klasse 4 Steg Schubbeulen Gurt Querlast 1993",
                s.blech.is_some(),
            ),
            (
                14,
                "Verbundbau",
                "EC4 Verbundträger Kopfbolzen 1994",
                s.verbund.is_some(),
            ),
            (
                7,
                "Holzbau",
                "EC5 Holzträger Holzstab 1995",
                !s.holzbau.is_empty(),
            ),
            (
                27,
                "Holztafelwände",
                "EC5 Scheiben Wand Holzrahmen Anker Platten Beplankung 1995",
                s.holztafel.is_some(),
            ),
            (
                31,
                "Brettsperrholz",
                "EC5 Holzplatte CLT BSP Schichtaufbau Rollschub Orthotropie 1995",
                s.brettsperrholz.is_some() || !s.system.schichtplatten.is_empty(),
            ),
            (
                13,
                "Mauerwerk",
                "EC6 Wand Mauerstein Mörtel 1996",
                s.mauerwerk.is_some(),
            ),
            (
                17,
                "Aluminium",
                "EC9 Wärmeeinfluss Legierung 1999",
                s.aluminium.is_some(),
            ),
        ],
    );
    gruppe(
        "Anschlüsse",
        &[
            (
                16,
                "Stahlanschlüsse",
                "EC3 Schweißnaht Schraube 1993",
                !s.stahlanschluss.is_empty(),
            ),
            (
                26,
                "Stützenfüße",
                "EC3 EC2 Fußplatte Anker Stahlstütze Betonausbruch Kontakt 1992 1993",
                s.stuetzenfuss.is_some(),
            ),
            (
                23,
                "Holzdecken",
                "EC5 Schwingungen Frequenz Holzbalkendecke Durchbiegung 1995",
                s.holzdecke.is_some(),
            ),
            (
                20,
                "Holzdetails",
                "EC5 Ausklinkung Öffnung Durchbruch Querzug 1995",
                s.holzdetails.is_some(),
            ),
            (
                11,
                "Holzanschlüsse",
                "EC5 Holzverbindung Bolzen 1995",
                !s.holzanschluss.is_empty(),
            ),
        ],
    );
    gruppe(
        "Brand",
        &[
            (
                10,
                "Beton im Brandfall",
                "EC2 Feuerwiderstand 1992",
                s.betonbrand.is_some(),
            ),
            (
                12,
                "Stahl im Brandfall",
                "EC3 Feuerwiderstand 1993",
                !s.stahlbrand.is_empty(),
            ),
            (
                15,
                "Holz im Brandfall",
                "EC5 Feuerwiderstand Abbrand 1995",
                !s.holzbrand.is_empty(),
            ),
        ],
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
