use super::*;
use crate::{
    bilanz::Rolle,
    entwurf::{self, Stand},
    system::{Körper, Last},
};
use std::path::PathBuf;

#[test]
fn zwei_federn_gleiche_biegung_und_ein_mm_mehr_senkung() {
    let p = Plan::neu();
    let mut stand = Stand::neu(&p);
    let s = &mut stand.system;
    s.name = "Einfeldträger auf starren und elastischen Lagern".into();
    s.annahmen = "Synthetische Lagerprüfung für beide Netze ohne Freigabe.".into();
    s.revision = "R1".into();
    s.pruefer = "Softwarevergleich".into();
    s.teilung = 1;
    s.teile.push(Körper {
        id: "B".into(),
        punkte: Some([[0.; 3], [6., 0., 0.]]),
        material: "Synthetisch".into(),
        e_gpa: 30.,
        nu: Some(0.2),
        rolle: Rolle::Tragend,
        gelenke: Some([true; 2]),
        b: 0.2,
        h: 0.4,
        versatz: Some([0.; 3]),
        ..Default::default()
    });
    for (x, fix) in [
        (0., [true, true, true, true, false, false]),
        (6., [false, true, true, false, false, false]),
    ] {
        s.lager.push(Lager {
            ort: [x, 0., 0.],
            fix,
            ..Default::default()
        });
    }
    for (name, q) in [("G", 6.), ("Q", 4.)] {
        s.lasten.push(Last {
            fall: name.into(),
            id: "B".into(),
            v: [0., 0., -q],
            ..Default::default()
        });
    }
    s.norm = Some(crate::lastmanager::tests::pruefwerte(&["Q"]));
    s.schnitte = Some(schnitte::Plan {
        ebenen: vec![schnitte::Ebene {
            name: "Mitte".into(),
            punkt: [3., 0., 0.],
            normale: [1., 0., 0.],
            kasten: None,
            einschliessen: false,
        }],
        ..Default::default()
    });
    let mut b = Lagerbild::von(s);
    b.name = "Zwei gleiche Federn".into();
    b.zuordnung = "Synthetisch · 30 kN je Millimeter".into();
    let m = s.netz(&p).unwrap();
    assert!(Lagerbild::netz(&b.modell(s).unwrap(), &m).is_err());
    for r in &mut b.punkte {
        r.fix[2] = false;
        r.feder[2] = 30000.;
    }
    let mut falsch = b.clone();
    falsch.punkte[1].ort[0] = 5.99;
    assert!(Lagerbild::netz(&falsch.modell(s).unwrap(), &m).is_err());
    falsch.punkte[1].kontakt = Some([0, 0, 1]);
    assert!(falsch.modell(s).is_err());
    s.kontrollnetz = Some(Vorgabe {
        teilung: 3,
        zielweite: None,
        auszug: "B".into(),
        lagerbild: Some(Box::new(b)),
    });
    s.bestaetigt = s.stand(&p);
    let d = crate::arbeit::erneut(&p, &stand).unwrap();
    let z = &d["meshStudy"]["supportSensitivity"];
    assert_eq!(z["designApproved"], false);
    assert_eq!(z["open"].as_array().unwrap().len(), 1);
    assert!(z["open"][0]
        .as_str()
        .unwrap()
        .contains("Ohne Projektgrenzen"));
    let gzg = z["cases"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|v| v["family"] == "SLS_CHAR")
        .min_by(|a, b| {
            let wert =
                |v: &serde_json::Value| v["responses"][0]["lowestZ"][0]["value"].as_f64().unwrap();
            wert(a).total_cmp(&wert(b))
        })
        .unwrap();
    for i in [0, 1] {
        let r = &gzg["responses"][i];
        let w = 1000. * 5. * 10. * 6_f64.powi(4) / (384. * 30e6 * (0.2 * 0.4_f64.powi(3) / 12.));
        assert!((r["lowestZ"][0]["value"].as_f64().unwrap() + w).abs() < 1e-8);
        assert!((r["lowestZ"][1]["value"].as_f64().unwrap() + w + 1.).abs() < 1e-8);
        assert!(r["differences"]["My"]["change"].as_f64().unwrap().abs() < 1e-8);
        assert!((r["differences"]["uz"]["change"].as_f64().unwrap() + 1.).abs() < 1e-8);
        assert!(gzg["sections"][0]["modelDifference"][i]
            .as_array()
            .unwrap()
            .iter()
            .all(|v| v.as_f64().unwrap().abs() < 1e-8));
    }
    assert!(stand.system.lager[1].fix[2]);
    stand
        .system
        .kontrollnetz
        .as_mut()
        .unwrap()
        .lagerbild
        .as_mut()
        .unwrap()
        .punkte[1]
        .feder[2] *= 2.;
    assert!(crate::arbeit::erneut(&p, &stand).is_err());
}

#[test]
#[ignore = "Explizite Erzeugung nur am unveränderten synthetischen Haus"]
fn haus_auflager_als_zwei_linien() {
    let quelle = PathBuf::from(std::env::var_os("STRUCT_HAUS_PROBE").unwrap());
    let p = Plan::oeffnen(&quelle.join("Haus.kplan"), &AtomicBool::new(false)).unwrap();
    let mut stand = entwurf::lesen(&quelle.join("Haus-Halbierung.json"), &p).unwrap();
    let s = &mut stand.system;
    assert_eq!(
        s.stand(&p),
        "sha256:9e56bf20e8449bec9ea0d41dd21919caad0ddc58d2e96102b274de095d5afff4"
    );
    assert!(s.norm.as_ref().unwrap().probe);
    s.bestaetigt.clear();
    let mut b = Lagerbild::von(s);
    b.name = "Zwei vertikale Auflagerstreifen am Anbau".into();
    b.zuordnung="Synthetische Rechenprobe. Je 0,60 m auf der Außenwandachse bei X = 16 m in Z fest. Vergleich der Lastverteilung. Keine dokumentierte Ausführungsannahme. Auflagerbreite, Nachgiebigkeit und Zugübertragung sind offen.".into();
    let id = s
        .teile
        .iter()
        .find(|t| t.id.ends_with("8f2d"))
        .unwrap()
        .id
        .clone();
    assert_eq!(b.punkte.len(), 4);
    for (i, r) in b.punkte.iter().enumerate().skip(2) {
        let [x, y, z] = r.ort;
        assert_eq!(x, 16.);
        assert_eq!(r.fix, [false, false, true, false, false, false]);
        b.linien.push(Linie {
            name: format!("Randabschnitt {}", i - 1),
            id: id.clone(),
            a: [x, y, z],
            b: [x, if y < 5. { 2.6 } else { 7.4 }, z],
            fix: [false, false, true],
            feder: [0.; 3],
            drehung: Default::default(),
            beleg: b.zuordnung.clone(),
        });
    }
    b.punkte.truncate(2);
    s.name = "Haus · Lagereinfluss und Netzteilung · Rechenprobe".into();
    s.annahmen.push_str(" Unveränderte Punktlager im Hauptlauf A. B prüft auf identischen Netzen den Einfluss zweier kurzer Lagerlinien.");
    s.kontrollnetz.as_mut().unwrap().lagerbild = Some(Box::new(b));
    let m = s.netz(&p).unwrap();
    let z = vorbereiten(s, &p, &m).unwrap().unwrap();
    assert_eq!((m.schalen.len(), z.m.schalen.len()), (4744, 18976));
    s.bestaetigt = s.stand(&p);
    stand.felder = crate::bauwerkslauf::bemessung::hausprobe(s);
    let ziel =
        PathBuf::from(std::env::var_os("STRUCT_HAUS_NEU").unwrap()).join("Haus-Lagerannahmen.json");
    assert!(!ziel.exists());
    entwurf::speichern(&ziel, &p, &stand).unwrap();
    assert!(entwurf::lesen(&ziel, &p).unwrap() == stand);
}

#[test]
#[ignore = "Ergänzende Entwürfe nur mit der unveränderten synthetischen PLAN-Probe"]
fn haus_schubkontrolle_und_auflager() {
    use crate::{
        bauwerkslauf::schnitte::Linie as Schnitt,
        polster::{Auflager, Wirkung},
    };
    let quelle = PathBuf::from(std::env::var_os("STRUCT_HAUS_PROBE").unwrap());
    let ziel = PathBuf::from(std::env::var_os("STRUCT_HAUS_NEU").unwrap());
    let p = Plan::oeffnen(&quelle.join("Haus.kplan"), &AtomicBool::new(false)).unwrap();
    let original = entwurf::lesen(&quelle.join("Haus-Geschosswege.json"), &p).unwrap();
    assert_eq!(
        original.system.stand(&p),
        "sha256:ad63ca7466706e9f8e8c90077437b304e89e62d71fc7be6040b349c009be00fa"
    );
    assert!(original.system.norm.as_ref().unwrap().probe);
    for (name, innen, folge, felder) in [
        ("Haus-Anschluss-Standard", false, false, true),
        ("Haus-Anschluss-Plus", true, false, true),
        ("Haus-Anschluss-Folge", true, true, true),
        ("Haus-Punkt-Folge", false, true, false),
        ("Haus-Wandfuss", true, false, true),
        ("Haus-Anschlussraum", true, false, true),
        ("Haus-Raumgrenze", true, false, true),
        ("Haus-Raumfolge", true, false, true),
    ] {
        let raum = matches!(name, "Haus-Raumgrenze" | "Haus-Raumfolge");
        let lokal = raum || matches!(name, "Haus-Wandfuss" | "Haus-Anschlussraum");
        let path = ziel.join(format!("{name}.json"));
        let mut stand = original.clone();
        let s = &mut stand.system;
        assert_eq!(s.lager.len(), 4);
        s.bestaetigt.clear();
        s.schubkontrolle = true;
        s.innenrotation = innen;
        let id = s
            .teile
            .iter()
            .find(|t| t.id.ends_with("E.03"))
            .unwrap()
            .id
            .clone();
        let t = s.schnitte.as_mut().unwrap();
        assert_eq!(t.linien.len(), 5);
        for (i, q) in t.linien.iter_mut().enumerate() {
            q.stationen_m = match i {
                0 | 1 | 4 => vec![0.36, 0.72, 1.44, 2., 2.56, 3.28, 3.64],
                2 => vec![1., 2., 4., 6., 8., 10., 11.],
                _ => vec![1., 2., 3., 4., 5.],
            };
        }
        let fuss = t.linien[0].clone();
        t.linien.push(Schnitt {
            name: "Wand 36 cm über der Sohle".into(),
            a: [8., 2., -2.74],
            b: [12., 2., -2.74],
            band: [0.18, 0.18],
            netzkante: false,
            anschluss: false,
            ..fuss
        });
        t.linien.push(Schnitt {
            name: "Anbau · innere Lagerkante".into(),
            id: id.clone(),
            a: [15.4, 2., -0.22],
            b: [15.4, 8., -0.22],
            positive_seite: true,
            band: [0.6, 0.6],
            netzkante: false,
            anschluss: false,
            stationen_m: vec![0.6, 1.2, 2., 3., 4., 4.8, 5.4],
        });
        s.name = format!(
            "Haus · {} · {} · {}",
            if felder {
                "Auflagerflächen"
            } else {
                "Eckpunkte"
            },
            if innen {
                "innere Drehungen"
            } else {
                "Grundelement"
            },
            if folge { "Folgenetz" } else { "Lagervergleich" }
        );
        if felder {
            if !folge && !lokal {
                let mut b = Lagerbild::von(s);
                b.name = "Eckpunkte in Z fest".into();
                b.zuordnung="Synthetische Ausgangsannahme am Anbau, vertikale Einzellager bei X = 16 m und Y = 2 bzw. 8 m. Netz bleibt unverändert. Kein reales Detail.".into();
                s.kontrollnetz.as_mut().unwrap().lagerbild = Some(Box::new(b));
            }
            s.lager.truncate(2);
            s.annahmen=s.annahmen.replace("Der Anbau steht an beiden freien Ecken auf vertikalen Einzellagern.","Synthetische Variante am Anbau mit zwei nachgiebigen, zugfest verbundenen Rechtecken 0,60 × 0,60 m als reine Rechenannahme. Abmessungen, Verbund und Bettungsmodul sind frei gewählt und am Bauwerk offen.");
            for (i, y) in [2.30, 7.70].into_iter().enumerate() {
                s.auflagerflaechen.push(Auflager{
                    name:format!("Anbau F{}",i+1),id:id.clone(),mitte:[15.7,y,-0.22],laenge_m:0.6,breite_m:0.6,
                    winkel_grad:0.,ks_mn_m3:500.,wirkung:Some(Wirkung::ZugUndDruck),
                    beleg:"Synthetisch. Hypothetische Druck- und Zugfeder E = 100 MPa auf 0,20 m. Kein Kennwert oder Nachweis, kein reiner Druckkontakt.".into(),
                });
            }
        }
        if folge {
            s.teilung = 2;
            let v = s.kontrollnetz.as_mut().unwrap();
            v.teilung = 4;
            assert!(v.lagerbild.is_none());
        }
        if lokal {
            use crate::netzpruefung::lokal::{Bereich, Kreis};
            s.name = "Haus · Wandfuß am Rücksprung · räumlich verdichteter Anschluss".into();
            if raum {
                let zweite = name == "Haus-Raumfolge";
                s.name = if zweite {
                    "Haus · verdichtete Kontrollräume mit feinerem Gesamtnetz"
                } else {
                    "Haus · verdichtete Kontrollräume um beide Wandenden"
                }
                .into();
                if zweite {
                    s.teilung = 2;
                }
                s.annahmen.push_str(if zweite {
                    " Synthetische Netzstudie. Im ganzen Haus Teilung zwei. Zusätzlich werden die Schalen um die Fußlinie und in den beiden 72-cm-Räumen einschließlich 18 cm Zugabe auf jeder Seite zweimal lokal halbiert, im Kontrollnetz dreimal. Die Werte der getrennten Untersuchung mit Teilung eins haben dieselbe Sollteilung im Kern der Ecke. Übergänge prüfen."
                }else{
                    " Synthetische Netzstudie. Entlang der Fußlinie und in beiden 72-cm-Räumen einschließlich 18 cm Zugabe auf jeder Seite werden die Schalen dreimal lokal halbiert, im Kontrollnetz viermal. Alle Geschosse bleiben gekoppelt. Die zusätzliche Verfeinerung verändert keine Last und keinen Freischnitt."
                });
            } else {
                s.annahmen.push_str(" Entlang des Kellerwandfußes werden im räumlichen Abstand 0,60 m alle Schalen lokal dreimal und im Kontrollnetz viermal halbiert. Das übrige Haus behält sein Grundraster. Die Abweichung ist daher nur für diese lokale Änderung aussagekräftig.");
            }
            let l = &s.schnitte.as_ref().unwrap().linien[0];
            s.verdichtung = vec![Bereich {
                id: l.id.clone(),
                raumzugabe_m: None,
                nur_rand_ab: None,
                kreis: Some(Kreis {
                    mitte: l.a,
                    ende: Some(l.b),
                    radius_m: 0.6,
                    raeumlich: true,
                }),
                stufen: if name == "Haus-Raumfolge" { 2 } else { 3 },
                zusaetzlich: 1,
            }];
            s.kontrollnetz.as_mut().unwrap().teilung = s.teilung;
        }
        // Derselbe physische Freischnitt in drei gleichmäßig und zwei
        // örtlich verfeinerten Netzen, ohne Änderung an Lagerung oder Lasten.
        if innen && felder && name != "Haus-Wandfuss" {
            if name == "Haus-Anschlussraum" {
                s.name = "Haus · Freischnitte um beide Wandecken".into();
            }
            let plan = s.schnitte.as_mut().unwrap();
            let [a, b] = [plan.linien[0].a, plan.linien[0].b];
            for (e, punkt) in [("A", a), ("B", b)] {
                for cm in [36, 54, 72] {
                    let r = f64::from(cm) * 0.01;
                    plan.ebenen.push(schnitte::Ebene {
                        name: format!("Wandfuß {e} · {cm} cm"),
                        punkt,
                        normale: [1., 0., 0.],
                        einschliessen: false,
                        kasten: Some(schnitte::raum::Kasten {
                            halb_m: [r; 3],
                            quer: [0., 1., 0.],
                            grundlage: "Synthetische Abstandsreihe mit 1, 1,5 und 2 Wanddicken um die Ecke der Mittelflächen. FE-Bettung an ihren Knoten. Keine Festlegung eines Bemessungsschnitts.".into(),
                        }),
                    });
                }
            }
        }
        if raum {
            for ende in ["A", "B"] {
                let mut v = crate::netzpruefung::lokal::Bereich::fuer_raum(
                    &format!("Wandfuß {ende} · 72 cm"),
                    true,
                );
                v.raumzugabe_m = Some(0.18);
                v.stufen = s.verdichtung[0].stufen;
                s.verdichtung.push(v);
            }
        }
        let m = s.netz(&p).unwrap();
        let z = vorbereiten(s, &p, &m).unwrap().unwrap();
        let n = if folge { 18976 } else { 4744 };
        if lokal {
            assert!(m.schalen.len() > n && z.m.schalen.len() > m.schalen.len());
        } else {
            assert_eq!((m.schalen.len(), z.m.schalen.len()), (n, n * 4));
        }
        assert_eq!((m.faelle.len(), z.m.faelle.len()), (27, 27));
        s.bestaetigt = s.stand(&p);
        println!(
            "{name} · {} · {} + {} Knoten, {} Lastanteile",
            s.bestaetigt,
            m.punkte.len(),
            z.m.punkte.len(),
            z.m.lasten.len()
        );
        stand.felder = crate::bauwerkslauf::bemessung::hausprobe(s);
        if !path.exists() {
            entwurf::speichern(&path, &p, &stand).unwrap();
        }
        assert!(entwurf::lesen(&path, &p).unwrap() == stand);
    }
}
