use super::*;
#[test]
fn ausgabe_mit_geaenderter_datei() {
    let (p, v) = crate::referenz::tests::balken();
    let d = crate::arbeit::erneut(&p, &v).unwrap();
    let temp = std::env::temp_dir().join(format!(
        "kionov-dokument-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    schreiben(&temp, &d, &p).unwrap();
    assert!(pruefen(&temp).unwrap().contains(d["run"].as_str().unwrap()));
    assert!(schreiben(&temp, &d, &p).is_err());
    let t = std::fs::read_to_string(temp.join(HTML)).unwrap();
    assert!(
        t.contains("Kragarm")
            && t.contains("Vergleich mit Berechnung oder Messung")
            && t.contains("Aus Eingaben")
    );
    let mut f = OpenOptions::new()
        .append(true)
        .open(temp.join("10-Gegenrechnung-01.csv"))
        .unwrap();
    f.write_all(b"Test").unwrap();
    drop(f);
    assert!(pruefen(&temp).unwrap_err().contains("10-Gegenrechnung"));
}
