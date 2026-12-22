use super::*;
use crate::{
    entwurf::{self, Stand},
    norm::{Aktion, Ansatz},
    system::Lager,
};
use std::path::PathBuf;

const QUELLE: &str =
    "Synthetische Prüfannahme für die Softwarekontrolle. Keine normativen Vorgabewerte.";
pub(crate) fn pruefwerte(q: &[&str]) -> Ansatz {
    let mut aktionen = BTreeMap::new();
    aktionen.insert(
        "G".into(),
        Aktion {
            art: Art::G,
            kategorie: "Gewicht und ständige Auflast".into(),
            quelle: QUELLE.into(),
            gamma: [1., 1.35],
            ..Default::default()
        },
    );
    for id in q {
        aktionen.insert(
            id.to_string(),
            Aktion {
                art: Art::Q,
                kategorie: format!("Prüfbelegung {id}"),
                quelle: QUELLE.into(),
                gamma: [0., 1.5],
                psi: Some([0.7, 0.5, 0.3]),
                alpha: 1.,
                ..Default::default()
            },
        );
    }
    Ansatz {
        country: "DE".into(),
        region: "Bayern".into(),
        generation: 1,
        basis: "DIN EN 1990:2010-12 + DIN EN 1990/NA:2010-12 + A1:2024-05".into(),
        geltung: QUELLE.into(),
        probe: true,
        aktionen,
        ..Default::default()
    }
}
fn gewicht() -> Aufbau {
    Aufbau {
        name: "Boden".into(),
        fall: "G".into(),
        beleg: QUELLE.into(),
        lagen: vec![
            Lage {
                material: "Estrich".into(),
                dicke_mm: 60.,
                wichte: 20.,
                beleg: QUELLE.into(),
                ..Default::default()
            },
            Lage {
                material: "Belag".into(),
                direkt: Some(0.3),
                beleg: QUELLE.into(),
                ..Default::default()
            },
        ],
        ..Default::default()
    }
}
fn klasse(k: &str, fall: &str, q: f64) -> Nutzung {
    Nutzung {
        name: k.into(),
        fall: fall.into(),
        kategorie: format!("{k} · synthetisch"),
        qk: Some(q),
        beleg: QUELLE.into(),
        bedingungen: QUELLE.into(),
        ..Default::default()
    }
}
fn buch() -> Buch {
    Buch {
        land: "DE".into(),
        beleg: QUELLE.into(),
        aufbauten: vec![gewicht()],
        abgrenzung: "Nur Innenflächen, Aussparungen bleiben unbelastet. Keine Freigabe.".into(),
        ..Default::default()
    }
}
fn anwenden(s: &mut System, p: &Plan) -> Bilanz {
    let b = s.raumlasten.as_ref().unwrap();
    let x = b.vorschau(s, p).unwrap();
    assert!(x.konflikt.is_empty(), "{:?}", x.konflikt);
    ableitung::anwenden(s, p, &x.stand).unwrap()
}
// Dieselbe Platte durch die normale Eingabe übernehmen. Die räumliche
// Vorschau darf den gemerkten Stand und die freien Lasten nicht verändern.
fn mit_eingabe(s: &mut System, p: &Plan) -> Bilanz {
    use eframe::egui::*;
    let ctx = Context::default();
    crate::design::style(&ctx);
    let mut sicht = Sicht::default();
    let mut wahl = None;
    let mut klick = |s: &mut System, sicht: &mut Sicht, name: &str| {
        let mut frame = |events: Vec<Event>| {
            ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 900.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |ui| {
                        sicht.zeigen(ui, s, p, &mut wahl, None);
                    });
                },
            )
        };
        frame(vec![]);
        let bild = frame(vec![]);
        let pos = bild
            .shapes
            .iter()
            .find_map(|q| match &q.shape {
                Shape::Text(t) if t.galley.text() == name => {
                    let pos = t.pos + t.galley.size() * 0.5;
                    q.clip_rect.contains(pos).then_some(pos)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("Lastmanager · {name} fehlt."));
        frame(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
    };
    let stand = s.stand(p);
    for name in [
        "Lastbilanz",
        "Lastbilanz berechnen",
        "Vorschau der neuen Fälle in 3D",
    ] {
        klick(s, &mut sicht, name);
        assert_eq!(s.stand(p), stand);
    }
    let v = sicht.ansicht(2, s, p, false).expect("3D-Vorschau");
    assert!(v.bestaetigt.is_empty());
    assert!(sicht.ansicht(2, s, p, true).is_none());
    assert!(s.lasten.iter().all(|l| l.raum.is_none()));
    klick(s, &mut sicht, "Lasten und Zuordnungen übernehmen");
    assert_eq!(s.stand(p), v.stand(p));
    assert_ne!(s.stand(p), stand);
    assert!(sicht.ansicht(2, s, p, false).is_none());
    pruefstand(s, p).unwrap().unwrap()
}
fn zurueck(p: &Plan, stand: &Stand, name: &str) -> Stand {
    let ziel = std::env::var_os("STRUCT_LASTBEISPIELE").map(PathBuf::from);
    let ordner = ziel.clone().unwrap_or_else(std::env::temp_dir);
    let ziel = ordner.join(if ziel.is_some() {
        format!("{name}.json")
    } else {
        format!(
            "{name}-{}-{}.json",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        )
    });
    assert!(
        !ziel.exists(),
        "Kein Überschreiben des Beispiels {}",
        ziel.display()
    );
    entwurf::speichern(&ziel, p, stand).unwrap();
    let neu = entwurf::lesen(&ziel, p).unwrap();
    assert_eq!(neu.system.stand(p), stand.system.bestaetigt);
    assert!(neu == *stand, "Datei weicht vom Eingabestand ab");
    neu
}
#[test]
fn grundrisse_gewicht_stellungen_und_oeffnung() {
    let p = Plan::neu();
    let mut stand = Stand::neu(&p);
    let s = &mut stand.system;
    s.revision = "Rechenprobe 1".into();
    s.teilung = 1;
    s.zielweite = Some(0.75);
    s.name = "Platte mit Treppenloch · Rechenprobe".into();
    s.annahmen=format!("{QUELLE} Vier Ecklager. Die punktförmige Krafteinleitung und lokale Spitzen sind gesondert zu prüfen. Nutzlast als Gleichlast oder örtliche Alternative.");
    s.pruefer = "Softwarevergleich · keine Freigabe".into();
    let xy = |x: f64, y: f64| [2. + 0.8 * x - 0.6 * y, 0.6 * x + 0.8 * y];
    let rand = |x: f64, y: f64, u: f64, v: f64| vec![xy(x, y), xy(u, y), xy(u, v), xy(x, v)];
    let xyz = |[x, y]: XY| [x, y, 3.];
    let raum = |nr: &str, r: Vec<XY>| Raum {
        nummer: nr.into(),
        geschoss: "EG".into(),
        name: "Aufenthalt".into(),
        aufbau: "Boden".into(),
        klasse: "Probe".into(),
        rand: r,
        traeger: BTreeSet::from(["P".into()]),
        ..Default::default()
    };
    let kontur = rand(0., 0., 6., 4.)
        .into_iter()
        .map(xyz)
        .collect::<Vec<_>>();
    for &ort in &kontur {
        s.lager.push(Lager {
            ort,
            fix: [true, true, true, false, false, false],
            ..Default::default()
        })
    }
    s.teile.push(Körper {
        id: "P".into(),
        geschoss: "EG".into(),
        rolle: Rolle::Tragend,
        flaeche: true,
        kontur,
        aussparungen: vec![rand(2., 1., 4., 3.).into_iter().map(xyz).collect()],
        versatz: Some([0.; 3]),
        gelenke: Some([false; 2]),
        b: 0.20,
        material: "Rechenprobe".into(),
        e_gpa: 30.,
        nu: Some(0.2),
        wichte: Some(25.),
        ..Default::default()
    });
    let mut b = buch();
    b.eigenfall = "G".into();
    b.eigenbeleg = QUELLE.into();
    b.eigen.insert("P".into());
    let mut k = klasse("Probe", "Q", 2.5);
    k.einzelkn = Some(3.);
    b.klassen.push(k);
    let mut links = raum("01", rand(0., 0., 3., 4.));
    links.ergaenzung.push(Extra {
        name: "Aufbau im Randfeld".into(),
        fall: "G".into(),
        art: Art::G,
        form: Form::Teilflaeche,
        quelle: QUELLE.into(),
        wert: 1.,
        rand: rand(0.2, 0.2, 1.2, 1.2),
        ..Default::default()
    });
    links.ergaenzung.push(Extra {
        name: "Lokale Aufstandsfläche".into(),
        fall: "Qk".into(),
        art: Art::Q,
        form: Form::Kategorie,
        quelle: QUELLE.into(),
        ort: xy(1.25, 2.1),
        abmessung: [0.05, 0.05],
        winkel: 12.,
        ..Default::default()
    });
    let mut rechts = raum("02", rand(3., 0., 6., 4.));
    rechts.ergaenzung.push(Extra {
        name: "Feste Anlage".into(),
        fall: "G".into(),
        art: Art::G,
        form: Form::Einzelkraft,
        quelle: QUELLE.into(),
        wert: 7.,
        ort: xy(5., 2.),
        ..Default::default()
    });
    b.raeume = vec![links, rechts];
    s.raumlasten = Some(Box::new(b));
    s.norm = Some(pruefwerte(&["Q", "Qk"]));
    let x = mit_eingabe(s, &p);
    assert!((x.decken["P"].zugeordnet - 20.).abs() < 1e-8);
    assert!((x.faelle["G"].summe_kn - 138.).abs() < 1e-8);
    assert_eq!(
        x.alternativ,
        BTreeSet::from([("Q".to_owned(), "Qk".to_owned())])
    );
    serien::rasterprobe(s, &p);
    let mut felder = stellung::Wahl::neu(s, "Probe".into());
    felder.quelle = QUELLE.into();
    felder.teilen(s.raumlasten.as_ref().unwrap(), 2);
    let neu = felder.vorbereiten(s, &p).unwrap().ergebnis;
    let last = neu.raumlasten.as_ref().unwrap().pruefen(&neu, &p).unwrap();
    assert!((last.faelle["Q"].summe_kn - 25.).abs() < 1e-8);
    assert!((last.faelle["Q.02"].summe_kn - 25.).abs() < 1e-8);
    let m = neu.netz(&p).unwrap();
    assert!(!m.design.iter().any(|q| q.factors.contains_key("Qk")
        && (q.factors.contains_key("Q") || q.factors.contains_key("Q.02"))));
    for (a, b) in [(true, true), (false, true), (true, false)] {
        assert!(m.design.iter().any(|c| c.kind == "ULS_STR"
            && c.factors.contains_key("Q") == a
            && c.factors.contains_key("Q.02") == b));
    }
    assert_eq!(stellung::bericht(&neu)[0]["current"], true);
    let mut alt = s.clone();
    alt.raumlasten.as_mut().unwrap().raeume[1].ergaenzung[0].ort = xy(3.5, 2.);
    assert!(alt.raumlasten.as_ref().unwrap().vorschau(&alt, &p).is_err());
    alt = s.clone();
    alt.raumlasten.as_mut().unwrap().raeume[1].rand = rand(2., 0., 6., 4.);
    assert!(alt.raumlasten.as_ref().unwrap().vorschau(&alt, &p).is_err());
    alt = s.clone();
    alt.raumlasten.as_mut().unwrap().aufbauten[0].lagen[0].dicke_mm = 100.;
    assert!(alt.netz(&p).is_err());
    alt = s.clone();
    alt.lasten.last_mut().unwrap().v[2] = -900.;
    assert!(alt.netz(&p).is_err());
    alt = s.clone();
    for a in alt.norm.as_mut().unwrap().aktionen.values_mut() {
        a.ausschluss.clear()
    }
    assert!(alt.netz(&p).is_err());
    s.bestaetigt = s.stand(&p);
    let neu = zurueck(&p, &stand, "Platte-Lastmanager");
    let d = crate::arbeit::erneut(&p, &neu).unwrap();
    let plan = &d["loadManager"]["floorPlans"][0];
    assert_eq!(plan["plates"]["P"].as_array().unwrap().len(), 2);
    assert_eq!(plan["rooms"].as_array().unwrap().len(), 2);
    assert_eq!(
        plan["rooms"][0]["extras"][1]["ring"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    assert_eq!(
        plan["rooms"][1]["extras"][0]["point"],
        serde_json::json!(xy(5., 2.))
    );
    let faelle = d["loadManager"]["cases"].as_array().unwrap();
    for f in faelle {
        let factors = &f["factors"];
        assert!(factors["Q"].is_null() || factors["Qk"].is_null());
        let Some(posten) = (match f["case"].as_str().unwrap() {
            "G" => Some(vec![
                (130., xy(3., 2.)),
                (7., xy(5., 2.)),
                (1., xy(0.7, 0.7)),
            ]),
            "Q" => Some(vec![(50., xy(3., 2.))]),
            "Qk" => Some(vec![(3., xy(1.25, 2.1))]),
            _ => None,
        }) else {
            continue;
        };
        let mut soll = [0.; 6];
        for (kraft, [x, y]) in posten {
            soll[2] -= kraft;
            soll[3] -= kraft * y;
            soll[4] += kraft * x;
        }
        for (j, a) in soll.iter().enumerate() {
            assert!((f["load"][j].as_f64().unwrap() - a).abs() < 1e-7, "{f}");
            assert!((f["support"][j].as_f64().unwrap() + a).abs() < 1e-5, "{f}");
        }
    }
    assert!(
        d["buildingResponse"]["familien"]["ULS_STR"]["schale"]["Mx"]["min"]["wert"].is_number()
    );
    let mut kontrolle = neu;
    kontrolle.system.kontrollnetz = Some(crate::netzpruefung::kontrolle::Vorgabe {
        lagerbild: None,
        teilung: 2,
        zielweite: Some(0.75),
        auszug: "P".into(),
    });
    assert!(crate::arbeit::erneut(&p, &kontrolle).is_err());
    kontrolle.system.bestaetigt = kontrolle.system.stand(&p);
    let d2 = crate::arbeit::erneut(&p, &kontrolle).unwrap();
    let z = &d2["meshStudy"];
    assert_eq!(z["run"], d2["run"]);
    assert_eq!(
        z["refined"]["shells"].as_u64().unwrap(),
        4 * d["faces"].as_array().unwrap().len() as u64
    );
    assert_eq!(z["cases"].as_array().unwrap().len(), faelle.len());
    assert_eq!(z["commonNodes"], d["pointsM"].as_array().unwrap().len());
    assert_eq!(z["member"]["id"], "P");
    for (i, f) in z["cases"].as_array().unwrap().iter().enumerate() {
        assert_eq!(f["case"], faelle[i]["case"]);
        let paar = &f["rows"]["Schale Mx"]["largestChange"];
        let fl = &paar["refined"];
        let w = fl["weights"].as_array().unwrap();
        assert!((w.iter().map(|v| v[1].as_f64().unwrap()).sum::<f64>() - 1.).abs() < 1e-8);
        assert_eq!(
            w.iter().filter(|v| v[1].as_f64().unwrap() > 1e-5).count(),
            4
        );
        for a in w.iter().filter(|v| v[1].as_f64().unwrap() > 1e-5) {
            assert!((a[1].as_f64().unwrap() - 0.25).abs() < 1e-6);
        }
        let mw = w
            .iter()
            .map(|q| {
                let id = q[0].as_u64().unwrap().to_string();
                assert_eq!(z["refinedFaces"][&id]["id"], "P");
                f["refinedShellValues"][&id][3].as_f64().unwrap() * q[1].as_f64().unwrap()
            })
            .sum::<f64>();
        assert!((mw - fl["value"].as_f64().unwrap()).abs() < 1e-10);
        assert_eq!(fl["vector"][3], fl["value"]);
        assert_eq!(paar["reference"]["xyzM"], fl["xyzM"]);
        assert_eq!(
            z["member"]["cases"][i]["rows"]["Schale Mx"],
            f["rows"]["Schale Mx"]
        );
    }
}

#[test]
fn plan_raeume_im_geschossmodell() {
    use std::sync::atomic::AtomicBool;
    let Some(ordner) = std::env::var_os("STRUCT_3D_HAUS").map(PathBuf::from) else {
        return;
    };
    let datei = ordner.join("Haus.kplan");
    let bytes = std::fs::read(&datei).unwrap();
    let p = Plan::oeffnen(&datei, &AtomicBool::new(false)).unwrap();
    let mut stand = entwurf::lesen(&ordner.join("Tragwerk.json"), &p).unwrap();
    let s = &mut stand.system;
    assert_eq!(
        p.raeume.len(),
        16,
        "{:?}",
        p.raeume
            .iter()
            .map(|r| (&r.nummer, &r.offen))
            .collect::<Vec<_>>()
    );
    let mut b = buch();
    b.klassen = vec![
        klasse("Aufenthalt", "Q", 2.),
        klasse("Nebenflächen", "QN", 3.),
    ];
    let (daten, hinweise) = planbezug::vorlagen(&p);
    assert_eq!(daten.len(), 3, "{hinweise:?}");
    b.aufbauten.clear();
    b.eigenbeleg = QUELLE.into();
    b.eigenfall = "G".into();
    for q in &daten {
        let mut g = q.anlegen();
        assert!(g.berechnen().is_err());
        assert_eq!(g.lagen.len(), 3);
        for (l, gamma) in g.lagen.iter_mut().zip([20., 20., 1.]) {
            l.wichte = gamma;
            l.beleg = QUELLE.into();
        }
        assert!((g.berechnen().unwrap() - 1.535).abs() < 1e-10);
        g.fall = "G".into();
        g.beleg = QUELLE.into();
        g.abweichung="Synthetischer Vergleich. Fußbodenaufbau des jeweiligen Geschosses, auch im lokalen Anbau.".into();
        b.aufbauten.push(g);
    }
    for r in &p.raeume {
        assert!(r.offen.is_empty(), "{} · {}", r.nummer, r.offen);
        let mut u = Raum::aus_plan(&p, r, s);
        if u.traeger.is_empty() {
            assert_eq!(r.nummer, "E.03");
            let mut platte = u.platte_vorschlagen(s, &p).unwrap();
            assert!(!platte.offen.is_empty());
            assert!((feld::Platte::neu(&platte).unwrap().netto() - 24.).abs() < 1e-6);
            platte.offen.clear();
            platte.grund.push_str(" Synthetische Platte, über Wandachsen des Anbaus, durchgehend an die Geschossplatte angebunden, gleiche Dicke. Keine zusätzlichen Öffnungen. Lasten und Lagerung ausschließlich als Rechenprobe.");
            b.eigen.insert(platte.id.clone());
            s.teile.push(platte);
            assert!(u.platte_vorschlagen(s, &p).is_err());
            u = Raum::aus_plan(&p, r, s);
        }
        assert!(
            u.plan.is_some() && u.traeger.len() == 1,
            "{} · {:?}",
            u.titel(),
            u.traeger
        );
        u.klasse = if u.nutzung == "Nebenfläche" {
            "Nebenflächen"
        } else {
            "Aufenthalt"
        }
        .into();
        u.aufbau = daten
            .iter()
            .find(|q| q.platte == p.geschosse[r.geschoss].platte)
            .unwrap()
            .titel
            .clone();
        b.raeume.push(u)
    }
    let ids = b
        .raeume
        .iter()
        .flat_map(|u| u.traeger.iter())
        .collect::<BTreeSet<_>>();
    assert_eq!(ids.len(), 4);
    s.lasten.retain(|l| {
        if ids.contains(&l.id) && ableitung::flaechenansatz(l) && l.v == [0., 0., -2.] {
            b.ersetzt.push(l.clone());
            false
        } else {
            true
        }
    });
    assert_eq!(b.ersetzt.len(), 6);
    serien::hausprobe(s, &p, &b);
    b.abgleich="In allen drei Geschossen entfallen die pauschalen je 2 kN/m² für G und Q. Stattdessen Bodenaufbau aus den drei PLAN-Vorlagen und getrennte Nutzung nach Raum. Eigengewicht und Linienlasten bleiben unabhängig davon erhalten.".into();
    b.abgrenzung="Nutzung und Bodenaufbau nur auf den zugeordneten Innenflächen. Keine Raumlast auf Öffnungen, unter den Wänden und außerhalb der Räume. Leichte Ausstattung und Haustechnik in dieser Softwareprobe vernachlässigt.".into();
    // Die Fachtexte des Ausgangsbeispiels beschrieben eine pauschale
    // Flächenbelegung. In der Variante gilt das neue Lastbuch.
    for t in &mut s.teile {
        if let Some(z) = daten.iter().find(|q| q.id == t.id) {
            t.grund=format!("PLAN · Bodenaufbau · {}. Als Last über die Raumflächen auf {} angesetzt. Zusätzliche lokale Empfänger sind bei der Vorlage dokumentiert.",z.titel,z.platte);
        }
        if let Some(q) = p.teile.iter().find(|q| {
            q.token == t.id && matches!(q.art.as_str(), "Maß" | "Leuchte" | "Luftauslass")
        }) {
            t.grund=format!("PLAN · {} · Keine zusätzliche Last für Zeichenhilfen oder leichte Ausstattung in dieser Softwareprobe.",q.art);
        }
    }
    s.name = "Drei Geschosse · Lasten nach Raum · Rechenprobe".into();
    s.annahmen="Synthetische Softwareprüfung. Massivbau mit monolithischen Anschlüssen und horizontal geführter Flächenbettung. Der Anbau steht an beiden freien Ecken auf vertikalen Einzellagern. Treppen als Einfeldläufe ohne Steifigkeitsbeitrag. Gewicht nach Wandachsen ohne Knotenabzug. Klima, Bauzustände, weitere Laststellungen, Brand, Erdbeben, Grundbruch und Detailnachweise nicht abgedeckt.".into();
    s.annahmen.push_str(" Variante mit Raumbuch. Der Wintergarten außerhalb der PLAN-Geschossplatte erhält in dieser Softwareprobe eine lokale Platte auf den vier Wandachsen mit gleichem Aufbau wie der Rest des EG. Die pauschalen G- und Q-Flächenansätze der drei Geschossplatten sind durch Aufbauten und Nutzung auf Nettoflächen ersetzt. Unabhängige Belegung des Untergeschosses, gemeinsame Stellung von Treppen und oberirdischen Räumen. Gewichte des Tragwerks bleiben erhalten. Die verbleibenden Bereiche unter den Wänden und außerhalb der Räume erhalten hier keine zusätzliche Nutzung. Keine Freigabe.");
    s.norm = Some(pruefwerte(&["Q", "QN"]));
    s.raumlasten = Some(Box::new(b));
    let x = anwenden(s, &p);
    assert_eq!(x.zurueckgestellt_kn.len(), 6);
    assert!((x.zurueckgestellt_kn[0].unwrap() - 176.).abs() < 1e-6);
    for a in &daten {
        assert!(x
            .zeilen
            .iter()
            .any(|q| q.fall == "G" && q.id == a.platte && q.quelle == a.id));
    }
    let mut doppelt = s.clone();
    doppelt
        .lasten
        .push(s.raumlasten.as_ref().unwrap().ersetzt[0].clone());
    let pruef = doppelt
        .raumlasten
        .as_ref()
        .unwrap()
        .vorschau(&doppelt, &p)
        .unwrap();
    assert!(pruef.konflikt.iter().any(|k| k.contains("Doppelte Quelle")));
    let netto = x.raeume.iter().map(|v| v.netto).sum::<f64>();
    assert!(netto > 0. && (x.faelle["G"].summe_kn - netto * 1.535 - 132.).abs() < 1e-8);
    let mut alt = s.clone();
    alt.raumlasten.as_mut().unwrap().raeume[0]
        .plan
        .as_mut()
        .unwrap()
        .digest
        .push('x');
    assert!(pruefen(&alt, &p).is_err());
    s.bestaetigt = s.stand(&p);
    let neu = zurueck(&p, &stand, "Haus-Lastmanager");
    let d = crate::arbeit::erneut(&p, &neu).unwrap();
    assert_eq!(d["loadManager"]["roomCheck"]["stand"], x.stand);
    assert_eq!(d["buildingResponse"]["run"], d["run"]);
    assert!(
        d["buildingResponse"]["familien"]["SLS_CHAR"]["verschiebung"]["uz"]["min"]["wert"]
            .as_f64()
            .unwrap()
            < 0.
    );
    if let Some(ordner) = std::env::var_os("STRUCT_KONTROLLBEISPIEL") {
        let mut v = neu;
        v.system.kontrollnetz = Some(crate::netzpruefung::kontrolle::Vorgabe {
            lagerbild: None,
            teilung: 1,
            zielweite: Some(0.60),
            auszug: v
                .system
                .teile
                .iter()
                .find(|t| t.bettung.is_some())
                .unwrap()
                .id
                .clone(),
        });
        v.system.bestaetigt = v.system.stand(&p);
        let ziel = PathBuf::from(ordner).join("Haus-Netzvergleich.json");
        assert!(!ziel.exists(), "Kein Überschreiben des Netzvergleichs.");
        entwurf::speichern(&ziel, &p, &v).unwrap();
        let geladen = entwurf::lesen(&ziel, &p).unwrap();
        assert!(v == geladen);
        assert_eq!(geladen.system.bestaetigt, geladen.system.stand(&p));
    }
    assert_eq!(bytes, std::fs::read(datei).unwrap());
    println!(
        "Raumbuch · {:.4} m² · {} Fälle",
        netto,
        d["cases"].as_array().unwrap().len()
    );
}
