//! Eigenständige Kurzbezeichnungen. Lasten und Fundstellen nur für den bezeichneten Stand.
use super::*;
#[derive(Clone, Copy)]
pub(crate) struct Zeile {
    pub code: &'static str,
    pub name: &'static str,
    pub klasse: &'static str,
    pub q: Option<f64>,
    pub punkt: Option<f64>,
    pub quelle: &'static str,
    pub hinweis: &'static str,
}
const TAB: &str = "DIN EN 1991-1-1/NA:2010-12 Tab. 6.1DE";
const PARK: &str = "DIN EN 1991-1-1/NA/A1:2015-05 Tab. 6.8DE";
const STAPLER: &str = "DIN EN 1991-1-1/NA:2010-12 Tab. 6.4DE";
const AUSSEN: &str = "Gebäudenutzung für ψ zuordnen. Kein α auf lokale Einzellasten.";
const BETRIEB: &str =
    "Nur ruhender Betrieb. Tatsächliche Lager- und Maschinenlasten und Kennzeichnung prüfen.";
const FAHRT:&str="Bis 30 kN Fahrzeuggewicht. Achse 20 kN als zwei Räder à 10 kN nach Bild 6.2 mit je 200 × 200 mm getrennt untersuchen.";
pub(crate) fn liste(de: bool) -> Vec<Zeile> {
    let mut out = vec![];
    let mut add = |code, name, klasse, q, punkt, quelle, hinweis| {
        out.push(Zeile {
            code,
            name,
            klasse,
            q,
            punkt,
            quelle,
            hinweis,
        })
    };
    add("G","Eigengewicht und feste Aufbauten","",None,None,"EN 1991-1-1 § 5","Nur dauerhaft vorhandene Anteile. Lose entfernbare Auflasten gesondert bewerten. Gleichen Ursprung gemeinsam gruppieren.");
    if de {
        for (code, name, k, q, p, h) in [
            (
                "A1",
                "Zugänglicher Spitzboden",
                "A",
                1.,
                1.,
                "Kein Wohnen, lichte Höhe bis 1,80 m.",
            ),
            (
                "A2",
                "Wohnen, Hotelzimmer, Bettenzimmer",
                "A",
                1.5,
                0.,
                "Ausreichende Querverteilung nachweisen. Kein Tabellenwert Qk.",
            ),
            (
                "A3",
                "Wohnen ohne Querverteilung",
                "A",
                2.,
                1.,
                "Keine Weiterleitungsreduktion eingerechnet.",
            ),
            (
                "B1",
                "Büro oder Praxis",
                "B",
                2.,
                2.,
                "Keine schweren Geräte.",
            ),
            (
                "B2",
                "Behandlung, Krankenhausflur, Wohnkeller",
                "B",
                3.,
                3.,
                "Keine schweren Geräte.",
            ),
            (
                "B3",
                "Büro oder Praxis mit schweren Geräten",
                "B",
                5.,
                4.,
                "Tatsächliche Gerätelasten prüfen.",
            ),
            (
                "C1",
                "Unterricht, Kita, Gastronomie",
                "C",
                3.,
                4.,
                "Bereiche mit Tischen.",
            ),
            (
                "C2",
                "Sitzreihen, Hörsaal, Kino",
                "C",
                4.,
                4.,
                "Fest montierte Sitze.",
            ),
            (
                "C3",
                "Museum, Ausstellung, Foyer",
                "C",
                5.,
                4.,
                "Freie Personenbewegung.",
            ),
            (
                "C4",
                "Sport, Tanz, Bühne",
                "C",
                5.,
                7.,
                "Schwingungsnachweis gesondert.",
            ),
            (
                "C5",
                "Großveranstaltung, Sitztribüne",
                "C",
                5.,
                4.,
                "Menschenansammlungen und Dynamik prüfen.",
            ),
            (
                "C6",
                "Stehtribüne, regelmäßiges Gedränge",
                "C",
                7.5,
                10.,
                "Dynamik und horizontale Einwirkungen separat.",
            ),
            (
                "D1",
                "Kleinverkauf in Wohn- oder Bürohaus",
                "D",
                2.,
                2.,
                "Verkaufsraum bis 50 m².",
            ),
            (
                "D2",
                "Einzelhandel, Warenhaus",
                "D",
                5.,
                4.,
                "Erhöhte Regallasten separat prüfen.",
            ),
            (
                "D3",
                "Verkauf mit hohen Regalen",
                "D",
                5.,
                7.,
                "Tatsächliche Stützenlasten prüfen.",
            ),
            ("E1.1", "Leichte Werkstatt, Großvieh", "E", 5., 4., BETRIEB),
            ("E1.2", "Lager, Bibliothek", "E", 6., 7., BETRIEB),
            (
                "E2.1",
                "Mittlerer und schwerer Betrieb",
                "E",
                7.5,
                10.,
                BETRIEB,
            ),
            ("T1", "Wohn- und Bürotreppe", "", 3., 2., AUSSEN),
            ("T2", "Sonstige Treppen und Podeste", "", 5., 2., AUSSEN),
            ("T3", "Fluchtweg einer Stehtribüne", "", 7.5, 3., AUSSEN),
            ("Z", "Balkon, Loggia, Dachterrasse", "", 4., 2., AUSSEN),
        ] {
            add(code, name, k, Some(q), (p > 0.).then_some(p), TAB, h)
        }
        for (code, name, q) in [
            ("E2.2", "Stapler FL1", 12.5),
            ("E2.3", "Stapler FL2", 15.),
            ("E2.4", "Stapler FL3", 17.5),
            ("E2.5", "Stapler FL4 bis FL6", 20.),
        ] {
            add(
                code,
                name,
                "E",
                Some(q),
                None,
                STAPLER,
                "Zusätzliche Achslasten nach Tabelle 6.6 und Schwingbeiwert separat prüfen.",
            )
        }
        add(
            "F1",
            "Leichte Fahrzeuge auf Parkflächen",
            "F",
            Some(3.),
            Some(20.),
            PARK,
            FAHRT,
        );
        add(
            "F2",
            "Rampe für leichte Fahrzeuge",
            "F",
            Some(5.),
            Some(20.),
            PARK,
            FAHRT,
        );
        add(
            "H",
            "Dach für Wartung",
            "H",
            None,
            Some(1.),
            "DIN EN 1991-1-1/NA:2010-12 Tab. 6.10DE",
            "Nur Erhaltung oder Reparatur. Ausschluss mit Schnee prüfen.",
        );
    } else {
        for (k, name) in [
            ("A", "Wohnen"),
            ("B", "Büro"),
            ("C", "Versammlung"),
            ("D", "Verkauf"),
            ("E", "Lager und Betrieb"),
            ("F", "Leichte Fahrzeuge"),
            ("Gv", "Schwerere Fahrzeuge"),
            ("H", "Wartungsdach"),
            ("AT", "Weitere Nutzung nach ÖNORM"),
        ] {
            add(
                k,
                name,
                k,
                None,
                None,
                "ÖNORM B 1991-1-1:2020-12-01",
                "Suchgruppe. Österreichische Unterklasse und Lastmodell mit Fundstelle belegen.",
            );
        }
    }
    add(
        "W",
        "Wind · Druck oder Sog",
        "W",
        None,
        None,
        "EN 1991-1-4",
        "Gesamtdruck aus zugehörigem Innen- und Außendruck. Alternative Richtungen nicht addieren.",
    );
    add(
        "S",
        "Schnee · reguläre Dachlast",
        "S",
        None,
        None,
        "EN 1991-1-3",
        "Dachlast nach Form, Verwehung und Standort. Außergewöhnliche Situationen separat.",
    );
    add("T","Temperatur · außerhalb Brand","T",None,None,"EN 1991-1-5","Temperaturdifferenz in K. Vorzeichen und Zwang prüfen. Keine Umrechnung in eine mechanische Last.");
    add(
        "Q",
        "Weitere veränderliche Einwirkung",
        "",
        None,
        None,
        "Projekt",
        "Maschinen, Sondernutzung und weitere veränderliche Lasten mit eigenen Belegen.",
    );
    out
}
pub(super) fn psi(k: &str, hoehe: Option<f64>) -> R<[f64; 3]> {
    Ok(match k {
        "A" | "B" | "G" => [0.7, 0.5, 0.3],
        "C" | "D" | "F" => [0.7, 0.7, 0.6],
        "E" => [1., 0.9, 0.8],
        "H" => [0.; 3],
        "W" => [0.6, 0.2, 0.],
        "T" => [0.6, 0.5, 0.],
        "S" => {
            if hoehe.ok_or("Höhe über NN ergänzen")? > 1000. {
                [0.7, 0.5, 0.2]
            } else {
                [0.5, 0.2, 0.]
            }
        }
        _ => return Err("Nutzungsklasse für die Kombination wählen".into()),
    })
}
