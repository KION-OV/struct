//! Vollmaßstab NFRL-CF2. Ausschließlich kalte Inkremente aus den
//! Originalkanälen des NIST. Keine Rückrechnung von Steifigkeiten aus VD5.
use super::*;
use crate::{
    anschluss::{Anschluss, Stelle},
    bauwerkslauf::schnitte,
};
const F: f64 = 0.3048;
const X: [f64; 4] = [-14. * F, 0., 30. * F, 44. * F];
const Y: [f64; 3] = [0., 20. * F, 34. * F];
const Z: f64 = 12. * F;
const H: f64 = 3.25 * 0.0254;
// Mittelfläche des Aufbetons über dem Profilmittelpunkt W16×31.
const PL: f64 = Z + 15.88 * 0.0254 / 2. + 3. * 0.0254 + H / 2.;
const DECKE: &str = "Decke 1";
#[derive(Deserialize)]
struct Stufe {
    fall: String,
    kraefte_kn: [f64; 4],
    uz_mm: [f64; 14],
}
#[derive(Deserialize)]
struct Daten {
    messorte_m: BTreeMap<String, [f64; 2]>,
    stufen: Vec<Stufe>,
    dehnung: Messreihe,
}
#[derive(Deserialize)]
struct Messreihe {
    stufen: Vec<BTreeMap<String, f64>>,
    versatz_s: f64,
}
fn platte(x: f64, y: f64) -> String {
    let i = if x < 0. {
        0
    } else if x <= X[2] {
        1
    } else {
        2
    };
    let j = usize::from(y > Y[1]);
    format!("P-{i}-{j}")
}
fn profil(id: &str) -> ([f64; 2], crate::stahlbau::Profil) {
    // h, tw, b, tf, R in inch. Nucor-Yamato, Katalog S. 27/29/31/33.
    let [h, tw, b, tf, r] = match id {
        "W18×35" => [17.70, 0.300, 6.000, 0.425, 0.59],
        "W16×31" => [15.88, 0.275, 5.525, 0.440, 0.59],
        "W16×26" => [15.69, 0.250, 5.500, 0.345, 0.59],
        "W14×22" => [13.74, 0.230, 5.000, 0.335, 0.39],
        "W12×106" => [12.89, 0.610, 12.220, 0.990, 0.79],
        _ => panic!(),
    };
    ([b*0.0254,h*0.0254],serde_json::from_value(json!({"form":"Walz","steg_mm":tw*25.4,"gurt_mm":tf*25.4,"radius_mm":r*25.4,"innenradius_mm":0.})).unwrap())
}
fn stahl(s: &mut System, id: String, typ: &str, a: Punkt, b: Punkt, verbund: bool) {
    let ([breite, hoehe], k) = profil(typ);
    s.teile.push(Körper{id:id.clone(),geschoss:if a[2].max(b[2])>Z{"Rahmen 2"}else{DECKE}.into(),rolle:Rolle::Tragend,
        punkte:Some([a,b]),versatz:Some([0.;3]),gelenke:Some([a[2]==b[2];2]),
        b:breite,h:hoehe,e_gpa:200.,material:format!("Stahl {typ} · NIST CF2"),nu:Some(0.30),stahlprofil:Some(k),
        grund:"Modellvergleich im kalten Zustand. Alle Riegel an den Enden biegegelenkig. Stützen durchlaufend. Einspannung am Stützenfuß idealisiert.".into(),..Default::default()});
    if verbund {
        let anzahl = (((b[0] - a[0]).abs() + (b[1] - a[1]).abs()) / F).round() as usize;
        for i in 0..anzahl {
            let t = (i as f64 + 0.5) / anzahl as f64;
            let x = a[0] + (b[0] - a[0]) * t;
            let y = a[1] + (b[1] - a[1]) * t;
            s.arme.push(Anschluss {
                id: id.clone(),
                stelle: Stelle::Global([x, y, Z]),
                ziel: platte(x, y),
                bezug: Stelle::Global([x, y, PL]),
            });
        }
    }
}
fn aufbau(s: &mut System) {
    for (i, &x) in X.iter().enumerate() {
        for (j, &y) in Y.iter().enumerate() {
            s.lager.push(Lager {
                ort: [x, y, 0.],
                fix: [true; 6],
                ..Default::default()
            });
            stahl(
                s,
                format!("C-{i}-{j}"),
                "W12×106",
                [x, y, 0.],
                [x, y, 2. * Z],
                false,
            );
        }
    }
    for i in 0..3 {
        for j in 0..2 {
            let test = i == 1 && j == 0;
            s.teile.push(Körper{id:format!("P-{i}-{j}"),geschoss:DECKE.into(),rolle:Rolle::Tragend,
            versatz:Some([0.;3]),gelenke:Some([false;2]),b:H,h:H,flaeche:true,
            kontur:vec![[X[i],Y[j],PL],[X[i+1],Y[j],PL],[X[i+1],Y[j+1],PL],[X[i],Y[j+1],PL]],
            e_gpa:if test{25.3}else{24.9},material:"Leichtbeton · NIST TN 2269 Tabelle 2".into(),nu:Some(0.20),
            grund:"Durchgehender Aufbeton 3,25 inch. Einfache lineare Mittelfläche ohne lokales Sickenblech, Rippen, Schlupf und Risse. Ca. ein starrer Verbundpunkt je Fuß Trägerlänge.".into(),..Default::default()});
        }
    }
    for k in 1..=2 {
        let z = Z * k as f64;
        for (i, &x) in X.iter().enumerate() {
            for j in 0..2 {
                stahl(
                    s,
                    format!("Y-{k}-{i}-{j}"),
                    if i == 1 || i == 2 {
                        "W18×35"
                    } else {
                        "W16×26"
                    },
                    [x, Y[j], z],
                    [x, Y[j + 1], z],
                    k == 1,
                );
            }
        }
        for i in 0..3 {
            for (j, y) in [0., 10. * F, 20. * F, 27. * F, 34. * F]
                .into_iter()
                .enumerate()
            {
                if k == 2 && j % 2 == 1 {
                    continue;
                }
                stahl(
                    s,
                    format!("X-{k}-{i}-{j}"),
                    if i == 1 { "W16×31" } else { "W14×22" },
                    [X[i], y, z],
                    [X[i + 1], y, z],
                    k == 1,
                );
            }
        }
    }
}

fn erzeugen(p: &Plan, profil: &Daten) -> Stand {
    let mut stand = Stand::neu(p);
    let s = &mut stand.system;
    s.name = "NFRL · Stahlrahmen CF2 · Kalte Inkremente".into();
    s.pruefer = "Rechenvergleich · keine Fachfreigabe".into();
    s.revision = "NIST TN 2203 · 1".into();
    s.annahmen="Lokale Rekonstruktion des gebauten zweigeschossigen Versuchsrahmens NIST CF2. Nur Inkremente der vier Hydraulikpressen gegenüber [240,270) s. Keine erneute Aufbringung von Grundlasten. 3 × 2 Felder, 12 durchlaufende Stützen, obere Rahmenebene ohne Scheibe mit idealisierten Randquerschnitten. Gemeinsame Riegelebene, starrer Verbund zum Aufbeton, keine Nachgiebigkeit der Schubdübel. Überschneidungen von Stützen und Riegeln idealisiert gelenkig in Biegung. Durchlaufende, ungerissene 82,55-mm-Schale, keine Fugen-, Blech- oder Rippenwirkung. Ersatzannahmen und Messstellen siehe docs/Gebaeudevergleich.md. Keine Brandrechnung, Normklassifizierung oder Eignungsbestätigung.".into();
    s.teilung = 1;
    s.zielweite = Some(0.72);
    s.innenrotation = true;
    aufbau(s);
    for stufe in &profil.stufen {
        for (j, &kraft) in stufe.kraefte_kn.iter().enumerate() {
            let west = j >= 2;
            let nord = j % 2 == 0;
            for x in [2., 7., 12.] {
                for y in [2.5, 7.5] {
                    let ort = [
                        if west { x } else { 30. - x } * F,
                        if nord { 20. - y } else { y } * F,
                        PL,
                    ];
                    s.lasten.push(Last {
                        fall: stufe.fall.clone(),
                        id: "P-1-0".into(),
                        v: [0., 0., -kraft / 6.],
                        punkt: Some(ort),
                        ..Default::default()
                    });
                }
            }
        }
    }
    s.schnitte = Some(schnitte::Plan {
        ebenen: vec![schnitte::Ebene {
            name: "Alle Stützen unter der Versuchsebene".into(),
            punkt: [0., 0., Z / 2.],
            normale: [0., 0., 1.],
            kasten: None,
            einschliessen: false,
        }],
        ..Default::default()
    });
    s.bestaetigt = s.stand(p);
    let b = Bindung::neu(s, p, None, &s.bestaetigt).unwrap();
    let mut q = Serie::neu(&b);
    q.name = "CF2 · lokale Verschiebung vor Zündung".into();
    q.art = Art::Messung;
    q.urheber = "NIST · M. Hoehler, Daten des Versuchsteams".into();
    q.dokument="https://doi.org/10.18434/mds2-2792 · Arbeitsblätter 3, 4 und 7 · NIST TN 2203, Abb. 3, 4, 7, 27".into();
    q.verfahren="Arithmetische Mittel von je 30 Zeitschritten ab 945 s bzw. 1800 s abzüglich Mittel ab 240 s. Downward displacement mit umgekehrtem Vorzeichen in globalem z. Unveränderte Verdrahtung angenommen.".into();
    q.abgrenzung="Vertikalweg an Messkoordinate auf die Mittelfläche bezogen. Keine Toleranz vereinbart. VD4 wegen Widerspruch zwischen Kanaltext und Messplan und VD11 wegen relativer Referenz ausgeschlossen. Keine Aussage über Einzelspannungen oder die Tragfähigkeit.".into();
    for a in &profil.stufen {
        for j in 1..=14 {
            if j == 4 || j == 11 {
                continue;
            }
            let tag = format!("VD{j}");
            let [x, y] = profil.messorte_m[&tag];
            q.punkte.push(Punktwert {
                zeichen: format!("{}-{tag}", a.fall),
                fall: a.fall.clone(),
                ort: Ort::Weg,
                name: platte(x, y),
                punkt_m: Some([x, y, PL]),
                komponente: "uz".into(),
                einheit: "mm".into(),
                wert: Some(a.uz_mm[j - 1]),
                fundstelle: format!("All Other Data · {tag}"),
                ..Default::default()
            });
        }
    }
    stand.referenzen.push(q);
    let mut q = Serie::neu(&b);
    q.name = "Gleichgewicht · Statik im Untergeschoss".into();
    q.art = Art::Handrechnung;
    q.urheber = "Handansatz am Gesamtsystem".into();
    q.dokument = "Messlasten und Lage der Pressen nach NIST TN 2203 Abb. 4b.".into();
    q.verfahren="Vier Lastgruppen jeweils auf den Schwerpunkt von sechs Presspunkten reduziert. Kräfte und Hebelmomente aus der statischen Bestimmtheit der Resultierenden.".into();
    q.abgrenzung="Reaktionssumme um Nullpunkt. Schnitt der zwölf Stützen bei halber Geschosshöhe. Keine Vorhersage des Anteils einer einzelnen Stütze.".into();
    q.grundlage = "Numerische Kontrollgrenze für das Gleichgewicht, kein Normwert.".into();
    for a in &profil.stufen {
        let [ne, se, nw, sw] = a.kraefte_kn;
        let fz = ne + se + nw + sw;
        let mx = F * ((ne + nw) * 15. + (se + sw) * 5.);
        let my = -F * ((ne + se) * 23. + (nw + sw) * 7.);
        for (o, sg) in [(Ort::Gesamtreaktion, 1.), (Ort::Schnitt, -1.)] {
            for (j, &(k, u)) in o.groessen().iter().enumerate() {
                q.punkte.push(Punktwert {
                    zeichen: format!("{}-{o:?}-{k}", a.fall),
                    fall: a.fall.clone(),
                    ort: o,
                    name: if o == Ort::Schnitt {
                        s.schnitte.as_ref().unwrap().ebenen[0].name.clone()
                    } else {
                        String::new()
                    },
                    komponente: k.into(),
                    einheit: u.into(),
                    wert: Some(sg * [0., 0., fz, mx, my, 0.][j]),
                    ziel: Some(Ziel {
                        absolut: 1e-5,
                        prozent: 0.,
                    }),
                    ..Default::default()
                });
            }
        }
    }
    stand.referenzen.push(q);
    dehnung(&mut stand, profil, &b);
    stand
}

fn dehnung(stand: &mut Stand, d: &Daten, b: &Bindung) {
    let mut mm = Serie::neu(b);
    mm.name = "CF2 · lokale Dehnungen an den Stahlprofilen".into();
    mm.art = Art::Messung;
    mm.urheber = "NIST · M. Hoehler, Messrechner für Dehnungen".into();
    mm.dokument =
        "https://doi.org/10.18434/mds2-2792 · Arbeitsblätter 3, 5 und 8 · TN 2203 Abb. 40 bis 42."
            .into();
    mm.verfahren=format!("30 Sekunden je Fenster wie beim Weg. Gemeinsame NTP-Zeit, Start der Dehnungsmessung um {:.5} s versetzt. Stegmitte als Schwerpunkt angesetzt. Untergurt der beiden Hauptträger aus dem Mittel der symmetrischen Messstellen 3 und 4. Stützenschwerpunkt näherungsweise aus dem Mittel der vier Eckdehnungen.",d.dehnung.versatz_s);
    mm.abgrenzung="B6_4 ist in der Kanalliste einem Dübel zugewiesen. Kein Ansatz des Untergurts B6. Keine genaue Querposition der Einzelgeber am Steg. Kleine Querbiegung dort vernachlässigt. Keine Korrektur von lokaler Lasteinleitung, Dehnungsausgleich, Temperaturdrift und Wölbung. Kein Spannungsnachweis.".into();
    let mut nm = mm.clone();
    nm.art = Art::Rechenprobe;
    nm.name = "CF2 · aus Dehnung geschätzte Schnittkräfte".into();
    nm.urheber = "Eigene Rückrechnung aus NIST-Messdaten".into();
    nm.dokument
        .push_str(" Nucor-Yamato Katalog S. 27, 29 und 33. E = 200 GPa nach TN 2269.");
    nm.verfahren="N = E A εSteg bzw. E A εMittel. My = E Iy (εSteg − εunten)/(h/2). Werte in µm/m, Katalogmaße in inch. Positives x-Ufer. Nur im Stahlprofil. Messorte und Mittelung wie in der Serie der Dehnungen.".into();
    nm.abgrenzung.push_str(" Die Werte sind aus Dehnungen erschlossen, keine direkt gemessenen Kräfte. Gleiches E wie im Modell, unabhängige gerundete Katalogwerte.");
    for (i, stufe) in d.stufen.iter().enumerate() {
        let werte = &d.dehnung.stufen[i];
        let inch = 0.0254_f64;
        // E [kN/m²] mal Umrechnung von µm/m in m/m.
        let e = 200.;
        let mut zeile =
            |name: &str, x: f64, code: &str, eps: f64, z: f64, refwert: f64, details: &str| {
                let t = stand.system.teile.iter().find(|t| t.id == name).unwrap();
                let [a, b] = t.punkte.unwrap();
                let achse = crate::stabschnitt::achsen(crate::system::minus(b, a));
                let p = Punktwert {
                    zeichen: format!("{}-{code}", stufe.fall),
                    fall: stufe.fall.clone(),
                    ort: Ort::Faser,
                    name: name.into(),
                    komponente: "εx".into(),
                    einheit: "µm/m".into(),
                    seite: Some(Seite::Rechts),
                    station_m: Some(x),
                    achsen: Some(achse),
                    wert: Some(eps),
                    faser_yz_m: Some([0., z]),
                    fundstelle: format!("Strain Data · {code} · {eps:.5} µm/m"),
                    ..Default::default()
                };
                mm.punkte.push(p.clone());
                let (k, u) = if z == 0. { ("N", "kN") } else { ("My", "kNm") };
                nm.punkte.push(Punktwert {
                    zeichen: format!("{}-{code}-{k}", stufe.fall),
                    ort: Ort::Stab,
                    komponente: k.into(),
                    einheit: u.into(),
                    fundstelle: format!("{} · {details}", p.fundstelle),
                    wert: Some(refwert),
                    faser_yz_m: None,
                    ..p
                });
            };
        for (beam, id, a, x) in [
            ("B6", "X-1-1-1", 9.12, 15.),
            ("B13", "Y-1-1-0", 10.3, 10.),
            ("B16", "Y-1-2-0", 10.3, 10.),
        ] {
            let code = format!("{beam}_2");
            let eps = werte[&code];
            zeile(
                id,
                x * F,
                &code,
                eps,
                0.,
                e * eps * a * inch.powi(2),
                &format!("A={a} in²"),
            );
            if beam != "B6" {
                let bot = 0.5 * (werte[&format!("{beam}_3")] + werte[&format!("{beam}_4")]);
                let h = 17.70 * 0.5 * inch;
                let my = e * 510. * inch.powi(4) * (eps - bot) / h;
                zeile(
                    id,
                    x * F,
                    &format!("{beam}_3+4"),
                    bot,
                    -h,
                    my,
                    &format!("Iy=510 in⁴ · h=17,70 in · Steg {eps:.5} µm/m"),
                );
            }
        }
        for (c, id) in [
            ("SW", "C-1-0"),
            ("SE", "C-2-0"),
            ("NW", "C-1-1"),
            ("NE", "C-2-1"),
        ] {
            let eps = (4..=7).map(|j| werte[&format!("{c}B_{j}")]).sum::<f64>() * 0.25;
            zeile(
                id,
                0.29,
                &format!("{c}B_4-7"),
                eps,
                0.,
                e * eps * 31.2 * inch.powi(2),
                "A=31,2 in² · 0,29 m über Fußplattenoberseite",
            );
        }
    }
    stand.referenzen.extend([mm, nm]);
}

fn ergaenzen(v: &mut Stand, d: &Daten) {
    use sha2::{Digest, Sha256};
    let Some(path) = std::env::var_os("STRUCT_NFRL_RITZ") else {
        return;
    };
    let b: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let sha = |x: &[u8]| format!("{:x}", Sha256::digest(x));
    assert_eq!(
        b["quelle"],
        sha(include_bytes!("../../../beispiele/NFRL-Daten.json"))
    );
    assert_eq!(
        b["verfahren"],
        sha(include_bytes!("../../../Werkzeuge/NFRL_Ritz.py"))
    );
    for (i, k) in [
        ("kontrolle", "Ritz · Kontrollraster"),
        ("fein", "Ritz · feines Raster"),
    ] {
        let r = &b[i];
        let mut q = Serie::neu(&v.referenzen[0].stand);
        q.name = k.into();
        q.art = Art::Rechenprobe;
        q.urheber = "Separate NumPy-Rechnung · projektinterner Methodenvergleich".into();
        q.dokument = format!(
            "Werkzeuge/NFRL_Ritz.py · SHA-256 {} · Quelldaten SHA-256 {}",
            b["verfahren"], b["quelle"]
        );
        q.verfahren=format!("Bikubische Kirchhoff-Platte, biquadratische Membran. Raster {}, {} Freiheitsgrade. Größter Rest {}.",r["raster"],r["freiheitsgrade"],r["rest"]);
        q.abgrenzung="Eigenständige Kinematik, Netz, Lastaufbringung und Blocklösung. Durchlaufende Rippen und elastische Stützen statt diskreter Versatzarme und vollständigem Rahmen. Keine externe Prüfung.".into();
        for (c, stufe) in d.stufen.iter().enumerate() {
            assert_eq!(b["faelle"][c], stufe.fall);
            for p in v.referenzen[0]
                .punkte
                .iter()
                .filter(|x| x.fall == stufe.fall)
            {
                let tag = p.zeichen.split('-').next_back().unwrap();
                let mut z = p.clone();
                z.wert = Some(r["werte_mm"][tag][c].as_f64().unwrap());
                z.fundstelle = format!("{i} · {tag}");
                q.punkte.push(z);
            }
            for (j, p) in r["auflager"].as_array().unwrap().iter().enumerate() {
                q.punkte.push(Punktwert {
                    zeichen: format!("{}-F{j:02}", stufe.fall),
                    fall: stufe.fall.clone(),
                    ort: Ort::Auflager,
                    punkt_m: Some([p[0].as_f64().unwrap(), p[1].as_f64().unwrap(), 0.]),
                    komponente: "Fz".into(),
                    einheit: "kN".into(),
                    wert: Some(p[2 + c].as_f64().unwrap()),
                    ..Default::default()
                });
            }
        }
        v.referenzen.push(q)
    }
}
#[test]
fn nfrl_cf2_messwerte_vor_brand() {
    let p = plan("nfrl-cf2");
    let d: Daten =
        serde_json::from_str(include_str!("../../../beispiele/NFRL-Daten.json")).unwrap();
    let mut stand = erzeugen(&p, &d);
    ergaenzen(&mut stand, &d);
    let r = crate::arbeit::erneut(&p, &stand).unwrap();
    assert_eq!(r["referenceOnly"], true);
    let a = r["referenceComparison"]["series"].as_array().unwrap();
    for v in a {
        let q = &v["comparison"];
        assert_eq!(q["open"], json!([]), "{}", v["input"]["name"]);
        assert_eq!(
            q["compared"].as_u64().unwrap() as usize,
            v["input"]["punkte"].as_array().unwrap().len()
        );
        assert_eq!(q["exceeded"], 0, "{q}");
    }
    assert_eq!(a[0]["comparison"]["withoutLimit"], 24);
    assert_eq!(a[1]["comparison"]["withoutLimit"], 0);
    assert_eq!(a[2]["comparison"]["withoutLimit"], 18);
    assert_eq!(a[3]["comparison"]["withoutLimit"], 18);
    for v in a {
        for (u, p) in v["comparison"]["rows"]
            .as_array()
            .unwrap()
            .iter()
            .zip(v["input"]["punkte"].as_array().unwrap())
        {
            if p["zeichen"] == "NFRL-1800-VD5" {
                println!(
                    "{} · VD5 · Bezug {} · STRUCT {} mm",
                    v["input"]["name"], p["wert"], u["sample"]["value"]
                );
            }
        }
    }
    speichern("NFRL-CF2", &p, &stand);
}
