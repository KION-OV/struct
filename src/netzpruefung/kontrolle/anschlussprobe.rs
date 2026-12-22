//! Reproduzierbare Sensitivitätsanalyse ausschließlich am synthetischen PLAN-Haus.
//! Alle Fälle bleiben im räumlichen Zusammenhang. Keine Bestätigung eines
//! geänderten Entwurfs, kein Freigabestatus, keine Schreiboperation an der Quelle.
use super::*;
use std::path::PathBuf;

#[test]
#[ignore = "Gleichmäßige Halbierung nur am synthetischen Testprojekt mit den drei Freischnitten"]
fn halbierung_ganzes_haus() {
    let dir = PathBuf::from(std::env::var_os("STRUCT_HAUS_PROBE").unwrap());
    let p = Plan::oeffnen(&dir.join("Haus.kplan"), &AtomicBool::new(false)).unwrap();
    let mut stand = crate::entwurf::lesen(&dir.join("Haus-Kontrollschnitte.json"), &p).unwrap();
    let s = &mut stand.system;
    assert_eq!(
        s.stand(&p),
        "sha256:283207d7218df6f1649d07c41d50638964e94ab134cfcf35422601b7d0d1c657"
    );
    assert!(s.norm.as_ref().unwrap().probe);
    s.bestaetigt.clear();
    s.name = "Halbierte Kanten aller 26 Tragflächen · synthetische Netzstudie".into();
    s.zielweite = Some(0.60);
    s.kontrollnetz
        .as_mut()
        .unwrap()
        .halbieren(s.teilung, s.zielweite)
        .unwrap();
    let m = s.netz(&p).unwrap();
    let b = vorbereiten(s, &p, &m).unwrap().unwrap();
    assert_eq!((m.punkte.len(), m.schalen.len()), (2461, 4744));
    assert_eq!(b.m.schalen.len(), 4 * m.schalen.len());
    let mut ziel = ziel::Pruefung::neu(s);
    let _ = flaechen::Flächen::abbilden(&m, &b.m, &AtomicBool::new(false), &mut ziel).unwrap();
    assert_eq!(ziel.coverage.len(), 26);
    assert!(ziel
        .coverage
        .values()
        .all(|d| d.voll() && d.reference_elements * 4 == d.refined_elements));
    let mut weiter = s.clone();
    uebernehmen(&mut weiter, true).unwrap();
    assert!(weiter.bestaetigt.is_empty());
    assert_eq!(weiter.teilung, 2);
    assert_eq!(weiter.kontrollnetz.unwrap().teilung, 4);
    println!(
        "Ganzes Haus · {}/{} und {}/{} Knoten/Dreiecke",
        m.punkte.len(),
        m.schalen.len(),
        b.m.punkte.len(),
        b.m.schalen.len()
    );
    s.bestaetigt = s.stand(&p);
    if let Some(ordner) = std::env::var_os("STRUCT_HAUS_NEU") {
        let ziel = PathBuf::from(ordner).join("Haus-Halbierung.json");
        assert!(!ziel.exists());
        crate::entwurf::speichern(&ziel, &p, &stand).unwrap();
        assert!(crate::entwurf::lesen(&ziel, &p).unwrap() == stand);
    }
}

#[test]
#[ignore = "Fortsetzung nur am unveränderten synthetischen Testprojekt mit fester Messkante"]
fn folge_am_wandfuss() {
    let dir = PathBuf::from(std::env::var_os("STRUCT_HAUS_PROBE").unwrap());
    let p = Plan::oeffnen(&dir.join("Haus.kplan"), &AtomicBool::new(false)).unwrap();
    let mut stand = crate::entwurf::lesen(&dir.join("Haus-Messkante.json"), &p).unwrap();
    let s = &mut stand.system;
    assert_eq!(
        s.stand(&p),
        "sha256:1798a3d1744bef8e8dafe368805ddee64a8d8b7ea263d5ccca51ad52e175003d"
    );
    assert!(s.norm.as_ref().unwrap().probe);
    let original = s.clone();
    let m = s.netz(&p).unwrap();
    let alt = vorbereiten(s, &p, &m).unwrap().unwrap();
    uebernehmen(s, false).unwrap();
    assert_eq!(s.stand(&p), alt.run);
    assert!(s.bestaetigt.is_empty());
    *s = original;
    uebernehmen(s, true).unwrap();
    assert!(s.bestaetigt.is_empty());
    let m = s.netz(&p).unwrap();
    assert_eq!(m.punkte, alt.m.punkte);
    assert_eq!(m.schalen, alt.m.schalen);
    assert_eq!(m.lasten, alt.m.lasten);
    let b = vorbereiten(s, &p, &m).unwrap().unwrap();
    println!(
        "Messkante · Stufen 2 und 3 · {}/{} und {}/{} Knoten/Dreiecke",
        m.punkte.len(),
        m.schalen.len(),
        b.m.punkte.len(),
        b.m.schalen.len()
    );
    // Nur an dieser einen, per Prüfwert gebundenen synthetischen Quelle.
    s.bestaetigt = s.stand(&p);
    if let Some(ordner) = std::env::var_os("STRUCT_HAUS_NEU") {
        let ziel = PathBuf::from(ordner).join("Haus-Folgestufe.json");
        assert!(!ziel.exists());
        crate::entwurf::speichern(&ziel, &p, &stand).unwrap();
        assert!(crate::entwurf::lesen(&ziel, &p).unwrap() == stand);
    }
}

#[test]
#[ignore = "Gesonderte Untersuchung am synthetischen PLAN-Haus mit vier Gesamtnetzen"]
fn schub_am_wandfuss() {
    let dir = PathBuf::from(std::env::var_os("STRUCT_HAUS_PROBE").unwrap());
    let p = Plan::oeffnen(&dir.join("Haus.kplan"), &AtomicBool::new(false)).unwrap();
    let mut stand = crate::entwurf::lesen(&dir.join("Haus-Netzvergleich.json"), &p).unwrap();
    let mut s = stand.system.clone();
    assert_eq!(
        s.stand(&p),
        "sha256:53f73e3f8ad90c399e66e2ea7b0396ad9aa22dd8848887d86c927d7a357c70da"
    );
    assert_eq!(s.stand(&p), s.bestaetigt);
    let id = "k18f178d876133c980000278c0000000000008f09";
    s.bestaetigt.clear();
    s.kontrollnetz = None;
    for h in [0.75, 0.60, 0.50, 0.42] {
        s.zielweite = Some(h);
        let m = s.netz(&p).unwrap();
        println!(
            "h={h:.3} · {} Knoten, {} Elemente",
            m.punkte.len(),
            m.schalen.len()
        );
        let l = fem::rechnen(&m, false).unwrap();
        let fall = |name| &l.faelle[m.faelle.iter().position(|k| k == name).unwrap()];
        let uls = fall("ULS_STR-008");
        let sls = fall("SLS_CHAR-019");
        let w = sls.u.iter().map(|u| u[2]).fold(0., f64::min);
        assert!(l.faelle.iter().all(|f| f.fehler < 1e-5));
        assert!((uls.last[2] + 8109.39880286).abs() < 1e-5);
        let mut spitze = 0_f64;
        let mut rand = BTreeMap::<usize, f64>::new();
        let mut zeilen = vec![];
        for (i, (k, _, name)) in m.schalen.iter().enumerate() {
            if name != id {
                continue;
            }
            let q = uls.mitte[i];
            spitze = spitze.max(q[6].hypot(q[7]));
            for (&j, &wert) in k.iter().zip(&uls.schalen[i]) {
                if (m.punkte[j][2] + 3.1).abs() < 1e-7 {
                    *rand.entry(j).or_default() += wert
                }
            }
            zeilen.push(serde_json::json!({"index":i, "nodes":k, "result":q, "normalForces":uls.schalen[i]}));
        }
        let ecke = rand
            .iter()
            .find(|(j, _)| (m.punkte[**j][0] - 8.).abs() < 1e-7)
            .unwrap()
            .1;
        // Referenz aus der ursprünglichen, direkten Profilzerlegung. Sie
        // prüft bei Änderung von Gleichungsreihenfolge und Speicherverfahren
        // neben der Kinematik auch die lokale Kraft und den ganzen Wandrand.
        let soll = match (h * 100.).round() as i32 {
            75 => [552.21625, -8.19597, 291.62127, 202.5262],
            60 => [746.39450, -8.30344, 310.60835, 197.1704],
            50 => [704.57821, -8.37636, 308.37684, 169.4334],
            _ => [779.33238, -8.42477, 309.81644, 157.7202],
        };
        for (x, y) in [spitze, w, rand.values().sum::<f64>(), *ecke]
            .into_iter()
            .zip(soll)
        {
            assert!(
                (x - y).abs() < 0.0001,
                "Abweichung zur Profilzerlegung {x} / {y}"
            );
        }
        println!("h={h:.3} · w {w:.5} mm · Q {spitze:.4} kN/m · Knoten Ecke {ecke:.4} kN · Fuß inkl. Ecken {:.4} kN", rand.values().sum::<f64>());
        if let Some(ordner) = std::env::var_os("STRUCT_PROBE_AUSGABE") {
            let path = PathBuf::from(ordner).join(format!("Haus-{h:.2}.json"));
            let datei = std::fs::File::create_new(path).unwrap();
            let daten = serde_json::json!({"synthetic":true, "designApproved":false, "source":p.bezug, "trial":s.stand(&p),"id":id,"case":"ULS_STR-008","actions":uls.last,"nodes":m.punkte,"translationMm":uls.u,"rotationRad":uls.drehung,"wall":zeilen,"base":rand, "uzSlsChar019Mm":w, "h":h});
            serde_json::to_writer(datei, &daten).unwrap();
        }
    }
    if let Some(ordner) = std::env::var_os("STRUCT_HAUS_NEU") {
        use crate::bauwerkslauf::schnitte::{Ebene, Grenzen, Linie, Plan as Schnitte};
        s.schnitte=Some(Schnitte{
            wege:vec![],
            ebenen:[-1.6,1.5,4.7].into_iter().enumerate().map(|(i,z)|Ebene{name:format!("Geschossschnitt {}",i+1),punkt:[6.,4.,z],normale:[0.,0.,1.],kasten:None,einschliessen:false}).collect(),
            linien:vec![
                Linie{name:"Wandfuß am Rücksprung".into(),id:id.into(),a:[8.,2.,-3.1],b:[12.,2.,-3.1],positive_seite:true,band:[0.,0.36],stationen_m:vec![],netzkante:false,anschluss:true},
                Linie{name:"Quer durch das Fenster".into(),id:id.into(),a:[8.,2.,-1.],b:[12.,2.,-1.],positive_seite:true,band:[0.15,0.15],stationen_m:vec![],netzkante:false,anschluss:false},
                Linie{name:"Decke über Untergeschoss".into(),id:s.teile.iter().find(|t|t.id.ends_with("8f26")).unwrap().id.clone(),a:[0.,4.,-0.22],b:[12.,4.,-0.22],positive_seite:true,band:[0.5,0.5],stationen_m:vec![],netzkante:false,anschluss:false},
                Linie{name:"Plattenfeld vor der Treppe".into(),id:s.teile.iter().find(|t|t.id.ends_with("8f26")).unwrap().id.clone(),a:[1.,2.8,-0.22],b:[7.,2.8,-0.22],positive_seite:true,band:[0.25,0.25],stationen_m:vec![],netzkante:false,anschluss:false},
                Linie{name:"Wand 54 cm über der Sohle".into(),id:id.into(),a:[8.,2.,-2.56],b:[12.,2.,-2.56],positive_seite:true,band:[0.18,0.18],stationen_m:vec![],netzkante:false,anschluss:false},
            ],
            grenzen:Some(Grenzen{relativ_prozent:5.,kraft_kn:2.,moment_knm:2.,kraft_kn_m:5.,moment_knm_m:1.,weg_mm:0.1,quelle:"Synthetische Prüfziele ausschließlich für den Softwarevergleich. Kein Normwert. Lokale Überschreitungen sind bewusst sichtbar.".into()}),
        });
        s.name = "Freischnitte am Gesamtgebäude · synthetische Netzstudie".into();
        s.zielweite = Some(0.50);
        s.kontrollnetz = Some(Vorgabe {
            lagerbild: None,
            teilung: 1,
            zielweite: Some(0.42),
            auszug: id.into(),
        });
        let m = s.netz(&p).unwrap();
        vorbereiten(&s, &p, &m).unwrap();
        s.bestaetigt = s.stand(&p);
        stand.felder = crate::bauwerkslauf::bemessung::hausprobe(&s);
        stand.system = s;
        let ziel = PathBuf::from(ordner).join("Haus-Kontrollschnitte.json");
        assert!(!ziel.exists());
        crate::entwurf::speichern(&ziel, &p, &stand).unwrap();
        assert!(crate::entwurf::lesen(&ziel, &p).unwrap() == stand);
        // Gezielte Gegenrechnung am ganzen Wandkopf und -fuß mit gleich
        // bleibendem Grundraster. Die Nachbarschalen bleiben angeschlossen.
        let s = &mut stand.system;
        s.bestaetigt.clear();
        s.name = "Verdichteter Kelleranschluss · synthetische Netzstudie".into();
        s.verdichtung = vec![crate::netzpruefung::lokal::Bereich {
            id: id.into(),
            raumzugabe_m: None,
            nur_rand_ab: None,
            kreis: None,
            stufen: 1,
            zusaetzlich: 1,
        }];
        s.kontrollnetz.as_mut().unwrap().zielweite = Some(0.50);
        let m = s.netz(&p).unwrap();
        let b = vorbereiten(s, &p, &m).unwrap().unwrap();
        println!(
            "Lokales Netz · {}/{} und {}/{} Knoten/Dreiecke",
            m.punkte.len(),
            m.schalen.len(),
            b.m.punkte.len(),
            b.m.schalen.len()
        );
        s.bestaetigt = s.stand(&p);
        stand.felder = crate::bauwerkslauf::bemessung::hausprobe(s);
        let ziel = PathBuf::from(std::env::var_os("STRUCT_HAUS_NEU").unwrap())
            .join("Haus-Lokalvergleich.json");
        assert!(!ziel.exists());
        crate::entwurf::speichern(&ziel, &p, &stand).unwrap();
        assert!(crate::entwurf::lesen(&ziel, &p).unwrap() == stand);
        let s = &mut stand.system;
        s.bestaetigt.clear();
        s.name = "Kellerwand mit fester Messkante · synthetische Netzstudie".into();
        let v = &mut s.schnitte.as_mut().unwrap().linien;
        let mut unten = v.last().unwrap().clone();
        v.last_mut().unwrap().netzkante = true;
        unten.positive_seite = false;
        unten.name = "Wand 54 cm über der Sohle · untere Feldseite".into();
        v.push(unten);
        let m = s.netz(&p).unwrap();
        let b = vorbereiten(s, &p, &m).unwrap().unwrap();
        println!(
            "Messkante · {}/{} und {}/{} Knoten/Dreiecke",
            m.punkte.len(),
            m.schalen.len(),
            b.m.punkte.len(),
            b.m.schalen.len()
        );
        s.bestaetigt = s.stand(&p);
        stand.felder = crate::bauwerkslauf::bemessung::hausprobe(s);
        let ziel =
            PathBuf::from(std::env::var_os("STRUCT_HAUS_NEU").unwrap()).join("Haus-Messkante.json");
        assert!(!ziel.exists());
        crate::entwurf::speichern(&ziel, &p, &stand).unwrap();
        assert!(crate::entwurf::lesen(&ziel, &p).unwrap() == stand);
    }
}
