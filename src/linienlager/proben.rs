//! Statisch bestimmtes Randmoment und räumlicher Torsionsversuch.
//! Alle Kräfte fließen durch die Eingabe, Vernetzung und reguläre Lösung.
use super::*;
use crate::{
    bauwerkslauf::schnitte,
    entwurf::{self, Stand},
    netzpruefung::kontrolle::Vorgabe,
    plan::Plan,
    system::{Körper, Last},
};
use std::path::PathBuf;

fn rechenprobe(id: &str) -> Plan {
    let projekt_id = format!("struct-local-probe-{id}");
    Plan::lokaler_stand(crate::plan::Bezug {
        digest: crate::system::hash(&projekt_id),
        projekt_id,
        revision: "Lokal".into(),
        beispiel: false,
    })
}

fn rand(s: &mut System, id: &str, a: Punkt, b: Punkt, kraft: f64, drehung: Drehung) {
    let rechts = |mut p: Punkt| {
        p[0] = if id == "P" { 3. } else { 10. };
        p
    };
    s.teile.push(Körper {
        id: id.into(),
        material: "Linear elastischer Vergleichswerkstoff".into(),
        e_gpa: 210.,
        nu: Some(0.30),
        rolle: Rolle::Tragend,
        gelenke: Some([false; 2]),
        b: 0.1,
        h: 0.1,
        flaeche: true,
        versatz: Some([0.; 3]),
        kontur: vec![a, rechts(a), rechts(b), b],
        ..Default::default()
    });
    s.linienlager.push(Linie {
        id: id.into(),
        name: format!("Einspannung {id}"),
        a,
        b,
        fix: [true; 3],
        drehung,
        beleg: "Versuchsrand im Schnitt x = 0 m".into(),
        ..Default::default()
    });
    if kraft != 0. {
        s.lasten.push(Last {
            id: id.into(),
            fall: if id == "P" { "Randlast" } else { "Torsion" }.into(),
            v: [0., 0., kraft],
            linie: Some(crate::streckenlast::Linie {
                a: rechts(a),
                b: rechts(b),
                faktor_b: 1.,
            }),
            ..Default::default()
        });
    }
}
#[test]
fn kragplatte_mit_drehfeder_und_festem_rand() {
    let p = Plan::neu();
    let mut s = System::quelle(&p);
    s.teilung = 1;
    s.zielweite = Some(0.55);
    s.innenrotation = true;
    rand(
        &mut s,
        "P",
        [0.; 3],
        [0., 2., 0.],
        -10.,
        Drehung {
            feder: [0., 10_000., 0.],
            ..Default::default()
        },
    );
    // 20 kN in -Z am freien Rand, M_y = +60 kNm. Die über die
    // Kantenlängen gewichtete mittlere Drehung ist 60/(2·10000).
    for fest in [false, true] {
        if fest {
            s.linienlager[0].drehung = Drehung {
                fix: [true; 3],
                ..Default::default()
            };
        }
        let m = s.netz(&p).unwrap();
        let l = crate::fem::rechnen(&m, false).unwrap();
        let z = zuordnen(&s, &m).unwrap();
        let f = &l.faelle[0];
        let r = z.reaktionen(&m, f, "Randlast").unwrap();
        let mittel = z.reihen[0]
            .knoten
            .iter()
            .map(|w| f.drehung[w.node][1] * w.einfluss_m)
            .sum::<f64>()
            / 2.;
        assert!((r.kraft_kn[2] - 20.).abs() < 1e-6);
        assert!((r.moment_um_null_knm[1] + 60.).abs() < 1e-6);
        assert!((r.drehanteile_knm[0][1] + 60.).abs() < 1e-6);
        assert!((mittel - if fest { 0. } else { 0.003 }).abs() < 1e-10);
        assert_eq!(
            ausgabe(&s, &m, &l, "Test").unwrap()["schema"],
            "kionov.line-supports/2"
        );
    }
    s.linienlager[0].drehung.fix = [false, false, true];
    assert!(s.linienlager[0]
        .pruefen(&s)
        .unwrap_err()
        .contains("Bohrrotation"));
    s.linienlager[0].drehung = Drehung::default();
    let v = json!(s.linienlager[0]);
    assert!(v.get("drehung").is_none());
    assert_eq!(
        serde_json::from_value::<Linie>(v).unwrap(),
        s.linienlager[0]
    );
}

// NAFEMS P18, LE5. A ist die Mittelfläche am unteren Flanschrand.
// Vergleichsgröße ist die Längsspannung, keine transversale Querkraft.
#[test]
#[ignore = "Veröffentlichter Schalenvergleich mit zwei vollständigen Netzen"]
fn nafems_le5() {
    let p = rechenprobe("le5-r1");
    let mut stand = Stand::neu(&p);
    let s = &mut stand.system;
    s.name = "Schalen unter Torsion · NAFEMS LE5".into();
    s.annahmen="Synthetische Rechenprobe nach NAFEMS P18, LE5. 10 m langes Z mit 0,1 m Wanddicke. Rechte und linke Kante tragen je 600 kN in entgegengesetzter Richtung. Ohne Eigengewicht. Längsspannung an A (2,5 / −1 / −1 m) in der Mittelfläche mit −108 MPa vergleichen. Keine Bemessung.".into();
    s.revision = "LE5-R1".into();
    s.pruefer = "Softwarevergleich · synthetischer Prüfstand".into();
    s.innenrotation = true;
    s.schubkontrolle = true;
    s.teilung = 4;
    s.zielweite = Some(0.65);
    let fest = Drehung {
        fix: [true; 3],
        ..Default::default()
    };
    rand(s, "A", [0., -1., -1.], [0., -1., 0.], -600., fest.clone());
    rand(s, "W", [0., -1., 0.], [0., 1., 0.], 0., fest.clone());
    rand(s, "B", [0., 1., 0.], [0., 1., 1.], 600., fest);
    let linien = [true, false]
        .into_iter()
        .map(|pos| schnitte::Linie {
            name: format!(
                "Punkt A · {} Ufer",
                if pos { "positives" } else { "negatives" }
            ),
            id: "A".into(),
            a: [2.5, -1., -1.],
            b: [2.5, -1., 0.],
            positive_seite: pos,
            band: [0.15; 2],
            anschluss: false,
            netzkante: pos,
            stationen_m: vec![],
        })
        .collect();
    s.schnitte = Some(schnitte::Plan {
        ebenen: vec![schnitte::Ebene {
            name: "Torsionsbilanz im Schnitt A".into(),
            punkt: [2.5, 0., 0.],
            normale: [1., 0., 0.],
            kasten: None,
            einschliessen: true,
        }],
        linien,
        ..Default::default()
    });
    s.kontrollnetz = Some(Vorgabe {
        teilung: 8,
        zielweite: s.zielweite,
        auszug: "A".into(),
        lagerbild: None,
    });
    s.bestaetigt = s.stand(&p);
    let d = crate::arbeit::erneut(&p, &stand).unwrap();
    assert_eq!(d["fixtureOnly"], true);
    let f = &d["lineSupports"]["cases"][0];
    for key in ["kraft_kn", "moment_um_null_knm"] {
        for j in 0..3 {
            let soll = if key == "moment_um_null_knm" && j == 0 {
                -1200.
            } else {
                0.
            };
            assert!((f[key][j].as_f64().unwrap() - soll).abs() < 1e-4, "{f}");
        }
    }
    let mut mittel = vec![];
    for z in [&d["sectionBalance"], &d["meshStudy"]["sectionBalance"]] {
        let ufer = [0, 1].map(|i: usize| {
            let a = &z["lines"][i]["cases"][0]["samples"][0];
            assert_eq!(a["xM"].as_f64().unwrap().abs(), 0.);
            a["localPerM"][0].as_f64().unwrap() / 100.
        });
        let sigma = 0.5 * (ufer[0] + ufer[1]);
        println!(
            "LE5: Ufer {ufer:?} MPa · Mittel {sigma:.6} MPa · Differenz {:.5} %",
            (sigma + 108.).abs() / 1.08
        );
        assert!(ufer.iter().all(|v| v.is_finite() && *v < 0.));
        mittel.push(sigma);
    }
    // mittel beider einseitiger Elementwerte. Keine Einzelspannung
    // glätten oder als bestandenen Bauteilnachweis ausgeben.
    assert!((mittel[1] + 108.).abs() < (mittel[0] + 108.).abs());
    assert!((mittel[1] + 108.).abs() < 3.24);
    if let Some(ziel) = std::env::var_os("STRUCT_HAUS_NEU") {
        let path = PathBuf::from(ziel).join("Z-Traeger.json");
        if !path.exists() {
            entwurf::speichern(&path, &p, &stand).unwrap();
        }
        assert!(entwurf::lesen(&path, &p).unwrap() == stand);
    }
    // Drittes Netz auch über den normalen Entwurf verfügbar machen.
    // Die Ausgangswerte der ersten beiden Netze bleiben erhalten.
    let s = &mut stand.system;
    s.teilung = 8;
    s.kontrollnetz.as_mut().unwrap().teilung = 16;
    s.bestaetigt = s.stand(&p);
    let d = crate::arbeit::erneut(&p, &stand).unwrap();
    let z = &d["meshStudy"]["sectionBalance"];
    let ufer = [0, 1].map(|i: usize| {
        z["lines"][i]["cases"][0]["samples"][0]["localPerM"][0]
            .as_f64()
            .unwrap()
            / 100.
    });
    let sigma = 0.5 * (ufer[0] + ufer[1]);
    println!(
        "LE5: Ufer {ufer:?} · mittel {sigma:.6} MPa · Differenz {:.5} %",
        (sigma + 108.).abs() / 1.08
    );
    assert!((sigma + 108.).abs() < (mittel[1] + 108.).abs());
    if let Some(ziel) = std::env::var_os("STRUCT_HAUS_NEU") {
        let path = PathBuf::from(ziel).join("Z-Traeger-Folge.json");
        if !path.exists() {
            entwurf::speichern(&path, &p, &stand).unwrap();
        }
        assert!(entwurf::lesen(&path, &p).unwrap() == stand);
    }
}

// Zwei rechtwinklige, entlang Y gleich belastete Schalen. Für ν = 0 sind
// alle in die Breite gekoppelten Spannungen null. Die streifenweise
// Timoshenko-Lösung erfüllt dann auch die freien seitlichen Ränder.
fn winkel(p: &Plan, n: usize) -> Stand {
    let mut stand = Stand::neu(p);
    let s = &mut stand.system;
    s.name = "Kragdecke an einer Wand · prüfbare Anschlusskräfte".into();
    s.annahmen="Synthetische Rechenprobe mit ν = 0 und 2 m Breite. Nur eine gleichmäßige Randlast (+8 / 0 / −12 kN/m), kein Eigengewicht. Freie Seiten. Bezug der Momente ist die Mitte der Anschlusskante. Keine Baustoffbemessung.".into();
    s.revision = "Winkel-R1".into();
    s.pruefer = "Softwarevergleich · synthetischer Prüfstand".into();
    s.teilung = n;
    s.zielweite = Some(0.52);
    s.schubkontrolle = true;
    s.innenrotation = true;
    let a = [0.; 3];
    let b = [0., 2., 0.];
    let a0 = [0., 0., -3.];
    let b0 = [0., 2., -3.];
    let a1 = [2., 0., 0.];
    let b1 = [2., 2., 0.];
    let mut linien = Vec::new();
    for (id, umriss) in [("Decke", vec![a, a1, b1, b]), ("Wand", vec![a0, b0, b, a])] {
        s.teile.push(Körper {
            id: id.into(),
            material: "Synthetischer Vergleichswerkstoff".into(),
            e_gpa: 30.,
            nu: Some(0.),
            rolle: Rolle::Tragend,
            gelenke: Some([false; 2]),
            b: 0.20,
            h: 0.20,
            flaeche: true,
            versatz: Some([0.; 3]),
            kontur: umriss,
            ..Default::default()
        });
        let l = schnitte::Linie {
            name: format!("{id} · Anschluss"),
            id: id.into(),
            a,
            b,
            positive_seite: false,
            band: [0.20, 0.],
            anschluss: true,
            netzkante: false,
            stationen_m: vec![0.3, 1., 1.7],
        };
        let versatz = if id == "Wand" {
            [0., 0., 0.5]
        } else {
            [-0.5, 0., 0.]
        };
        linien.push(l.clone());
        linien.push(schnitte::Linie {
            name: format!("{id} · 50 cm vom Anschluss"),
            a: minus(a, versatz),
            b: minus(b, versatz),
            band: [0.1; 2],
            anschluss: false,
            ..l
        });
    }
    s.linienlager.push(Linie {
        id: "Wand".into(),
        name: "Wandfuß".into(),
        a: a0,
        b: b0,
        fix: [true; 3],
        drehung: Drehung {
            fix: [true; 3],
            ..Default::default()
        },
        beleg: "Vollständig eingespannter Wandfuß für die Handrechnung".into(),
        ..Default::default()
    });
    s.lasten.push(Last {
        id: "Decke".into(),
        fall: "Randlast".into(),
        v: [8., 0., -12.],
        linie: Some(crate::streckenlast::Linie {
            a: a1,
            b: b1,
            faktor_b: 1.,
        }),
        ..Default::default()
    });
    s.schnitte=Some(schnitte::Plan{
        ebenen:vec![schnitte::Ebene{name:"Wand unter dem Anschluss".into(),punkt:[0.,1.,-0.50],normale:[0.,0.,1.],kasten:None,einschliessen:true},
            schnitte::Ebene{name:"Wand und Decke · je 50 cm".into(),punkt:[0.,1.,0.],normale:[1.,0.,0.],einschliessen:false,
                kasten:Some(schnitte::raum::Kasten{quer:[0.,1.,0.],halb_m:[0.5,1.1,0.5],grundlage:"Handrechnung über die volle Breite, je 50 cm Abstand beider Schnitte vom gemeinsamen Rand.".into()})}],
        linien,..Default::default()
    });
    s.kontrollnetz = Some(Vorgabe {
        teilung: n * 2,
        zielweite: s.zielweite,
        auszug: "Decke".into(),
        lagerbild: None,
    });
    s.bestaetigt = s.stand(p);
    stand
}
#[test]
fn winkelecke_mit_handrechnung() {
    // Doppelter Lastpfad. Die Querkraft der Decke wird in der Wand
    // zur Normalkraft und deren Querkraft ist die Normalkraft der Decke.
    let p = Plan::neu();
    let stand = winkel(&p, 2);
    let s = &stand.system;
    let m = s.netz(&p).unwrap();
    let l = crate::fem::rechnen(&m, false).unwrap();
    let z = zuordnen(s, &m).unwrap();
    let f = &l.faelle[0];
    let r = z.reaktionen(&m, f, "Randlast").unwrap();
    assert!(norm(minus(r.kraft_kn, [-16., 0., 24.])) < 1e-6);
    assert!((r.drehanteile_knm[0][1] + 96.).abs() < 1e-6);
    assert!(norm(minus(r.moment_um_null_knm, [24., -48., 16.])) < 1e-6);
    let d = schnitte::Bericht::neu(
        s,
        "Winkel",
        &m,
        &l,
        &std::sync::atomic::AtomicBool::new(false),
    )
    .unwrap();
    let ziel = [[16., 0., 24., 0., 48., 0.], [-24., 0., 16., 0., -48., 0.]];
    for (i, soll) in ziel.into_iter().enumerate() {
        let c = &d.lines[2 * i].cases[0];
        let naht = c.joint_balance.as_ref().unwrap();
        let k = c.shear_check.as_ref().unwrap();
        println!(
            "Winkel {} · Anschluss {:?} · Q={} Q*={} kN",
            i, naht.negative, k.raw_shear_kn, k.recovered_shear_kn
        );
        for (x, y) in naht.negative.iter().zip(soll) {
            assert!((x - y).abs() < 1e-6);
        }
        assert!(naht.max_node_residual.iter().all(|v| v.abs() < 1e-6));
        assert!((k.joint_shear_kn.unwrap() - soll[2]).abs() < 1e-6);
        assert!((k.recovered_shear_kn - soll[2]).abs() < 1e-5);
        let frei = d.lines[2 * i + 1].cases[0].shear_check.as_ref().unwrap();
        println!(
            "50 cm · Q={} Q*={} kN",
            frei.raw_shear_kn, frei.recovered_shear_kn
        );
        assert!((frei.recovered_shear_kn - soll[2]).abs() < 1e-5);
    }
    let z = &d.cuts[1].cases[0];
    let umf = z.boundary_field.as_ref().unwrap();
    for (id, sign, q) in [("Decke", 1., 24.), ("Wand", -1., 16.)] {
        let a = &umf.members[id];
        assert!((a.length_m - 2.).abs() < 1e-7);
        for (f, w) in a.balance.iter().zip([16., 0., -24., 0., 48., 0.]) {
            assert!((f - sign * w).abs() < 1e-5, "{} {:?}", id, a.balance);
        }
        // Die Kraft auf den Innenraum ist jeweils die Gegenkraft zu der am Anschluss.
        assert!((a.recovered_shear_kn.unwrap() + q).abs() < 1e-5);
        assert!((a.balance_shear_kn + q).abs() < 1e-5);
    }
    let (h, b, fx, fz, t, e) = (3., 2., 8., -12., 0.20_f64, 30e6);
    let (d, schub, a) = (e * t.powi(3) / 12., 5. * e * t / 12., e * t);
    let phi = fx * h * h / (2. * d) - fz * b * h / d;
    let ux = fx * h * h * h / (3. * d) - fz * b * h * h / (2. * d) + fx * h / schub + fx * b / a;
    let uz = fz * h / a - b * phi + fz * (b * b * b / (3. * d) + b / schub);
    let ist = |v: &[Punkt], x: f64, j: usize| {
        let mut reihe = m
            .punkte
            .iter()
            .enumerate()
            .filter(|(_, p)| p[2].abs() < 1e-8 && (p[0] - x).abs() < 1e-8)
            .map(|(i, p)| (p[1], v[i][j]))
            .collect::<Vec<_>>();
        reihe.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert!(reihe.len() >= 2);
        reihe
            .windows(2)
            .map(|p| 0.25 * (p[1].0 - p[0].0) * (p[1].1 + p[0].1))
            .sum::<f64>()
    };
    for (wert, soll) in [
        (ist(&f.drehung, 0., 1), phi),
        (ist(&f.u, b, 0), 1000. * ux),
        (ist(&f.u, b, 2), 1000. * uz),
    ] {
        println!("Winkel · FE {wert:.9} · Handrechnung {soll:.9}");
        assert!((wert / soll - 1.).abs() < 0.03);
    }
}
#[ignore = "Kontrollnetz und wieder ladbare eigenständige Rechenprobe"]
#[test]
fn winkelprojekt() {
    let p = rechenprobe("winkel-r1");
    let stand = winkel(&p, 4);
    let d = crate::arbeit::erneut(&p, &stand).unwrap();
    for z in [&d["sectionBalance"], &d["meshStudy"]["sectionBalance"]] {
        for (i, soll) in [24., 24., 16., 16.].into_iter().enumerate() {
            let v = &z["lines"][i]["cases"][0]["shearCheck"];
            println!(
                "Winkel · Linie {i} · Q {} · Q* {} · Knotenbilanz {}",
                v["rawShearKn"], v["recoveredShearKn"], v["jointShearKn"]
            );
            if i % 2 == 0 {
                assert!((v["jointShearKn"].as_f64().unwrap() - soll).abs() < 1e-6);
            } else {
                assert!((v["recoveredShearKn"].as_f64().unwrap() - soll).abs() < 1e-5);
            }
        }
    }
    if let Some(ziel) = std::env::var_os("STRUCT_HAUS_NEU") {
        let path = PathBuf::from(ziel).join("Wandecke.json");
        if !path.exists() {
            entwurf::speichern(&path, &p, &stand).unwrap();
        }
        assert!(entwurf::lesen(&path, &p).unwrap() == stand);
    }
}
