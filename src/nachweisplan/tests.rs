use super::*;
use crate::{arbeit, entwurf, stahlbau};
#[test]
fn von_der_aufgabe_bis_zum_fall_und_zur_vorlage() {
    let (p, mut s) = stahlbau::tests::beispiel("DE");
    let run = s.system.stand(&p);
    let mut q = Vorgabe {
        fach: 6,
        aufgabe: "Stabilität und Verformung".into(),
        quelle: "Prüfstand IPE 300 · synthetische Eingabe".into(),
        bearbeiter: "Test".into(),
        ..Default::default()
    };
    q.bestaetigt = q.key("ST-01", &basis(&s, &run));
    s.pruefplan.insert("ST-01".into(), q);
    let e = arbeit::vollstaendig(&p, &s).unwrap();
    let mut roh = teilberichte(&s, &p, &e, &run).unwrap();
    let b = bericht(&s, &run, &e, &roh);
    let t = &b["members"][0];
    assert_eq!(t["assignmentCurrent"], true);
    assert_eq!(t["checks"][0]["page"], 6);
    assert_eq!(
        t["checks"][0]["recordedCases"].as_array().unwrap().len(),
        e.m.design.len()
    );
    assert!(t["checks"][0]["missingCases"].is_null());
    assert_eq!(t["checks"][0]["kind"], "ULS_STR");
    assert_eq!(t["checks"][0]["factors"]["G"], 1.35);
    assert_eq!(t["state"], "Offen"); // Es fehlt bewusst ein feineres Netz.
    assert!(!t["meshOpen"].as_array().unwrap().is_empty());
    let f = &mut roh["steelDesign"]["members"][0];
    let vorher = f["result"]["tragfaehigkeit"][0]["fall"].clone();
    f["result"]["tragfaehigkeit"]
        .as_array_mut()
        .unwrap()
        .remove(0);
    let d = bericht(&s, &run, &e, &roh);
    assert_eq!(d["members"][0]["checks"][0]["missingCases"][0], vorher);
    roh["steelDesign"]["members"][0]["input"]["manuell"] = json!(true);
    let d = bericht(&s, &run, &e, &roh);
    assert!(d["members"][0]["checks"][0]["caseIndex"].is_null());
    let ziel = std::env::var_os("STRUCT_MATERIAL_PROBEN")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join(&p.bezug.projekt_id));
    std::fs::create_dir_all(&ziel).unwrap();
    let path = ziel.join("Stahl-Nachweisplan.json");
    entwurf::speichern(&path, &p, &s).unwrap();
    let neu = entwurf::lesen(&path, &p).unwrap();
    assert_eq!(s, neu);
    let daten = arbeit::erneut(&p, &neu).unwrap();
    assert_eq!(daten["materialSchedule"], b);
    s.pruefplan = vorrevision(&s.pruefplan);
    assert!(s.pruefplan["ST-01"].bestaetigt.is_empty());
    let mut teil = s.system.teile[0].clone();
    teil.id = "ST-02".into();
    teil.punkte = Some([[0., 2., 0.], [6., 2., 0.]]);
    s.system.teile.push(teil);
    let stand = s.system.stand(&p);
    let original = s.stahlbau.clone();
    vorlage::kopie(&mut s, "ST-01", "ST-02", 6, &stand).unwrap();
    assert_eq!(s.stahlbau["ST-01"], original["ST-01"]);
    let nachher = json!(s.stahlbau["ST-02"]);
    assert_eq!(nachher["bestaetigt"], "");
    assert_eq!(nachher["regeln"], false);
    assert!(vorlage::kopie(&mut s, "ST-01", "ST-02", 6, &stand).is_err());
    let mut falsch = s.system.teile[1].clone();
    falsch.e_gpa = 33.;
    assert!(!vorlage::passt(&s.system.teile[0], &falsch));
}
