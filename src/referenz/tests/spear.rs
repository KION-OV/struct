//! SPEAR, JRC Ispra. Zwei unabhängige Veröffentlichungen der dynamischen
//! Kennwerte und eine statische Gleichgewichtsprobe am räumlichen Gesamtmodell.
//! Das eigene Ersatzmodell wird nicht auf die Frequenzen abgestimmt.
use super::*;
use crate::{
    anschluss::{Anschluss, Stelle},
    bauwerkslauf::schnitte::{
        self,
        geschoss::{Messort, Messung as Paar, Richtung},
    },
    erdbeben::vergleich::{Eingabe, Masse, Messung},
};
const XY: [[f64; 2]; 9] = [
    [3., 10.5],
    [8., 10.5],
    [3., 4.5],
    [9., 4.5],
    [0., 10.5],
    [3., 0.25],
    [9., 0.5],
    [0., 0.],
    [0., 5.],
];
const Z: [f64; 4] = [0., 2.75, 5.75, 8.75];
const B: [[[f64; 2]; 2]; 12] = [
    [[0., 10.5], [3., 10.5]],
    [[3., 10.5], [8., 10.5]],
    [[0., 5.], [3., 5.]],
    [[3., 4.5], [9., 4.5]],
    [[0., 0.], [3., 0.]],
    [[3., 0.5], [9., 0.5]],
    [[8., 4.5], [8., 10.5]],
    [[9., 0.5], [9., 4.5]],
    [[3., 4.5], [3., 10.5]],
    [[3., 0.], [3., 4.5]],
    [[0., 5.], [0., 10.5]],
    [[0., 0.], [0., 5.]],
];
const FALL: [&str; 4] = ["G-Masse", "X-Referenz", "Y-Referenz", "R-Referenz"];
const P: &str = "Pinho, Bento und Bhatt · 14WCEE 2008, 05-01-0158 · Tabelle 2.1";
fn vorgabe(k: usize) -> [f64; 4] {
    // M, xG, yG und J in t, m, m und t m², bezogen auf C8.
    if k == 3 {
        [62.8, 4.65, 5.44, 1363.]
    } else {
        [67.3, 4.58, 5.35, 1501.]
    }
}
fn messung() -> Eingabe {
    let mut v=Eingabe{horizontal:true,
        quelle:"Fajfar, Dolšek, Marušić und Stratan · SPEAR Workshop 2005, Tabelle 2 Post-test, Schwerpunkt ab C8, 67,3 / 67,3 / 62,8 t und 1501 / 1501 / 1363 t m². Positive Massen an neun Stützenknoten je Geschoss nach dem Prinzip maximaler Entropie mit gleicher Summe, Schwerpunkt und polarem Moment.".into(),
        vereinfachung:"JRC SPEAR · Versuchsgebäude im Maßstab 1:1. Räumliches Ersatzmodell mit verformbarer Platte. Vergleich nach Frequenzrang, nicht nach gesicherter Formidentität. Bei wechselnder Reihenfolge sind die Rangdifferenzen nicht als Modenfehler interpretierbar. Fremdrechnung mit starrer Deckenscheibe und Fasermodell. Messung aus pseudodynamischem Kleinlastversuch.".into(),
        anzahl:9,..Default::default()};
    for (i, (art, t, x, y)) in [
        ("X1", 0.62, 60.47, 7.82),
        ("R1", 0.53, 23.48, 42.98),
        ("Y1", 0.44, 3.14, 31.60),
        ("X2", 0.22, 7.41, 0.77),
        ("R2", 0.18, 2.82, 3.91),
        ("Y2", 0.14, 0.35, 7.86),
    ]
    .into_iter()
    .enumerate()
    {
        v.formen.push(Messung {
            kanal: format!("14WCEE · {art}"),
            hz: 1. / t,
            rang: i + 1,
            beleg: format!("{P} · {art}, T = {t} s, nach Frequenz sortiert."),
            aus_rechnung: true,
            referenz_prozent_xy: Some([x, y]),
            ..Default::default()
        });
    }
    for (i, (hz, art)) in [(1.19, "X"), (1.29, "Y"), (1.50, "Torsion")]
        .into_iter()
        .enumerate()
    {
        v.formen.push(Messung{kanal:format!("JRC · {art}"),hz,rang:i+1,beleg:format!("Mola, Negro und Pinto · 13WCEE 3304, S. 8. Pseudodynamischer Vorversuch bei 0,02 g · vorwiegend {art}."),..Default::default()});
    }
    v
}
fn verteilen(k: usize) -> [f64; 9] {
    // Gleiche Prioritäten. Maximum der Entropie unter M, Mx, My und J.
    // Eine unbeschränkte quadratische Projektion ergäbe an C8 negative
    // Massen. Die Exponentialform hält alle neun Massen strikt positiv.
    let [m, x, y, r] = vorgabe(k);
    let at = XY.map(|[a, b]| {
        let (u, v) = ((a - x) / 5., (b - y) / 5.);
        [1., u, v, u * u + v * v]
    });
    let ziel = [m, 0., 0., r / 25.];
    let mut lambda = [0_f64; 4];
    for _ in 0..15 {
        let mass = at.map(|col| m / 9. * (0..4).map(|j| col[j] * lambda[j]).sum::<f64>().exp());
        assert!(mass.iter().all(|q| q.is_finite() && *q > 0.));
        let mut matrix = [[0.; 5]; 4];
        for i in 0..4 {
            for j in 0..4 {
                matrix[i][j] = (0..9).map(|u| mass[u] * at[u][i] * at[u][j]).sum();
            }
            matrix[i][4] = ziel[i] - (0..9).map(|u| mass[u] * at[u][i]).sum::<f64>();
        }
        if matrix.iter().all(|q| q[4].abs() < 1e-11) {
            return mass;
        }
        for i in 0..4 {
            let d = matrix[i][i];
            assert!(d > 1e-8);
            for x in &mut matrix[i] {
                *x /= d;
            }
            for j in 0..4 {
                if j == i {
                    continue;
                }
                let f = matrix[j][i];
                for t in i..=4 {
                    matrix[j][t] -= f * matrix[i][t];
                }
            }
        }
        for j in 0..4 {
            lambda[j] += matrix[j][4];
        }
    }
    panic!("Verteilung der Geschossmassen nicht konvergiert")
}

fn koerper(id: String, k: usize, b: f64, h: f64) -> Körper {
    Körper {
        id,
        geschoss: format!("Ebene {k}"),
        rolle: Rolle::Tragend,
        versatz: Some([0.; 3]),
        gelenke: Some([false; 2]),
        b,
        h,
        e_gpa: 30.,
        nu: Some(0.20),
        material: "Lineares Ersatzmaterial · 30 GPa, ungerissen".into(),
        grund: "Kontrollrechnung, kein Bauteilnachweis".into(),
        ..Default::default()
    }
}

fn geschoss(s: &mut System, v: &mut Eingabe, c: &mut schnitte::Plan, k: usize) {
    let z = Z[k];
    s.hoehen.insert(format!("Ebene {k}"), z);
    let platte = format!("D{k}");
    let mut t = koerper(platte.clone(), k, 0.15, 0.15);
    t.flaeche = true;
    t.kontur = [
        [-0.125, -0.125],
        [3.125, -0.125],
        [3.125, 0.375],
        [9.70, 0.375],
        [9.70, 10.625],
        [-0.125, 10.625],
    ]
    .map(|[x, y]| [x, y, z])
    .to_vec();
    s.teile.push(t);
    let m = verteilen(k);
    let [total, cx, cy, pol] = vorgabe(k);
    for (i, [x, y]) in XY.into_iter().enumerate() {
        let id = format!("C{}-{k}", i + 1);
        let mut t = koerper(id.clone(), k, if i == 5 { 0.75 } else { 0.25 }, 0.25);
        let a = [x, y, Z[k - 1]];
        let b = [x, y, z];
        t.punkte = Some([a, b]);
        t.grund = format!(
            "Rechenprobe am Kopf aus {total} t und {pol} t m² · Massenanteil {} t. Keine Normlast.",
            m[i]
        );
        if k == 1 {
            s.lager.push(Lager {
                ort: a,
                fix: [true; 6],
                ..Default::default()
            });
        }
        s.teile.push(t);
        v.massen.push(Masse {
            ort: b,
            wert: m[i],
            name: id.clone(),
        });
        let f = 0.1 * m[i];
        let d = 100. * m[i] / pol;
        for (case, force) in FALL.into_iter().zip([
            [0., 0., -9.81 * m[i]],
            [f, 0., 0.],
            [0., f, 0.],
            [-d * (y - cy), d * (x - cx), 0.],
        ]) {
            s.lasten.push(Last {
                fall: case.into(),
                punkt: Some(b),
                v: force,
                id: id.clone(),
                ..Default::default()
            });
        }
        c.wege.push(Paar {
            name: format!("Drift {id}"),
            a: Messort {
                id: id.clone(),
                punkt: a,
            },
            b: Messort { id, punkt: b },
            richtung: Richtung::Horizontal,
            grundlage: "Relative Geschossverschiebung unter den statischen Prüflasten an jeder Stützenachse. Keine Bauwerksgrenze vorgegeben.".into(),
            ..Default::default()
        });
    }
    c.ebenen.push(schnitte::Ebene {
        name: format!("Geschossschnitt {k}"),
        punkt: [0., 0., 0.5 * (Z[k - 1] + z)],
        normale: [0., 0., 1.],
        kasten: None,
        einschliessen: false,
    });
    // 35 cm Unterzug unter der 15-cm-Platte. Nur der zusätzlich vorhandene
    // Beton wird als Stab angesetzt. Starre Verbinder an inneren Stationen.
    let mut gebunden = BTreeSet::new();
    for (i, [[a, b], [x, y]]) in B.into_iter().enumerate() {
        let id = format!("B{}-{k}", i + 1);
        let mut t = koerper(id.clone(), k, 0.25, 0.35);
        t.punkte = Some([[a, b, z - 0.25], [x, y, z - 0.25]]);
        s.teile.push(t);
        let n = ((x - a).hypot(y - b) / 0.55).ceil() as usize;
        for j in 1..n {
            let u = j as f64 / n as f64;
            let (xx, yy) = (a + u * (x - a), b + u * (y - b));
            if XY.iter().any(|[c, d]| (xx - c).hypot(yy - d) < 0.20)
                || !gebunden.insert([(xx * 1e6).round() as i32, (yy * 1e6).round() as i32])
            {
                continue;
            }
            s.arme.push(Anschluss {
                id: id.clone(),
                stelle: Stelle::Global([xx, yy, z - 0.25]),
                ziel: platte.clone(),
                bezug: Stelle::Global([xx, yy, z]),
            });
        }
    }
}

fn bauen() -> (Plan, Stand) {
    let p = plan("spear-ispra");
    let mut stand = Stand::neu(&p);
    let s = &mut stand.system;
    s.name = "Ispra · SPEAR · räumliches Vergleichsmodell".into();
    s.teilung = 1;
    s.zielweite = Some(0.90);
    s.innenrotation = true;
    s.revision = "Rekonstruktion nach WCEE 2004 und 2008".into();
    s.pruefer = "Interne Kontrollrechnung · keine Freigabe".into();
    s.annahmen="SPEAR · JRC, Ispra. Bhatt et al., 14WCEE 2008, 05-01-0159 Abb. 1 und Abschnitt 2. Mola et al., 13WCEE 3304 Abb. 2. Ursprung C8, X nach rechts und Y nach oben im Plan. Rechteckstützen und C6 als Stab, Fuß starr. 2,75 / 3 / 3 m bis zur rechnerischen Deckenebene. Kontur und kurze Versätze C6, B5, B6 sowie Randüberstände aus Grundriss angenähert. Flexible Schale 15 cm mit 35 cm Unterzug und starrem Verbund an Zwischenstellen, reale Knotenzonen idealisiert. Elastische Kontrollannahme E = 30 GPa, ν = 0,20 ohne Risse, keine Anpassung an Messfrequenzen. Prüfkräfte aus Punktmassen, kein zusätzlicher Eigengewichtsansatz. Weder Normlasten noch Simulation der Erregungszeitreihen.".into();
    let mut v = messung();
    let mut c = schnitte::Plan::default();
    for k in 1..=3 {
        geschoss(s, &mut v, &mut c, k);
    }
    s.eigenprobe = Some(Box::new(v));
    s.schnitte = Some(c);
    s.bestaetigt = s.stand(&p);
    let b = Bindung::neu(s, &p, None, &s.bestaetigt).unwrap();
    let mut q = Serie::neu(&b);
    q.name = "SPEAR · Geschossresultierende".into();
    q.art = Art::Handrechnung;
    q.urheber = "Gleichgewicht am Gebäude".into();
    q.dokument="Fajfar et al. · SPEAR 2005, Tabelle 2, Post-test. Statische Prüflasten aus Massen und Schwerpunkt, kein Lastversuch.".into();
    q.verfahren="Schwere g=9,81 m/s², in +X und +Y je 0,1 m/s² und je Geschoss alternativ 100 kNm reine Torsion. Hebel zum Mittelpunkt des Schnitts. Wirkung der oberen Geschosse auf den unteren Teil.".into();
    q.abgrenzung="Prüft die Summen an allen drei Ebenen und die Lastverteilung im Grundriss in ihren Resultierenden. Keine unabhängige Bestimmung einzelner Bauteilkräfte.".into();
    q.grundlage = "Rein numerische Toleranz des Kräftegleichgewichts".into();
    for k in 1..=3 {
        for (j, fall) in FALL.iter().enumerate() {
            let mut r = [0.; 6];
            for i in k..=3 {
                let [m, x, y, _] = vorgabe(i);
                let h = Z[i] - 0.5 * (Z[k - 1] + Z[k]);
                let f = m * 0.1;
                let g = -9.81 * m;
                let last = match j {
                    0 => [0., 0., g, y * g, -x * g, 0.],
                    1 => [f, 0., 0., 0., h * f, -y * f],
                    2 => [0., f, 0., -h * f, 0., x * f],
                    _ => [0., 0., 0., 0., 0., 100.],
                };
                for (u, z) in r.iter_mut().zip(last) {
                    *u += z;
                }
            }
            for (u, &(name, unit)) in Ort::Schnitt.groessen().iter().enumerate() {
                q.punkte.push(Punktwert {
                    zeichen: format!("{fall}-{k}-{name}"),
                    fall: fall.to_string(),
                    ort: Ort::Schnitt,
                    name: format!("Geschossschnitt {k}"),
                    komponente: name.into(),
                    einheit: unit.into(),
                    wert: Some(r[u]),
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
    (p, stand)
}
#[test]
fn spear_raeumlich_mit_drehung() {
    let (p, v) = bauen();
    let d = crate::arbeit::erneut(&p, &v).unwrap();
    let c = &d["referenceComparison"]["series"][0]["comparison"];
    assert_eq!(c["compared"], 72, "{c}");
    assert_eq!(c["exceeded"], 0, "{c}");
    let w = &d["modalComparison"];
    assert_eq!(
        w["rows"].as_array().map(Vec::len),
        Some(9),
        "{} · {}",
        w["block"],
        w["open"]
    );
    assert_eq!(w["open"], json!([]));
    assert_eq!(w["rows"][0]["externalCalculation"], true);
    assert_eq!(w["rows"][6]["externalCalculation"], false);
    assert!(w["rows"][2]["differencePercentagePointsXY"].is_array());
    assert_eq!(w["coverage"][2], 0.);
    for k in 1..=3 {
        let [m, x, y, j] = vorgabe(k);
        let b = &w["levels"][k - 1];
        for (a, e) in [
            (&b["massT"], m),
            (&b["centerM"][0], x),
            (&b["centerM"][1], y),
            (&b["polarTm2"], j),
        ] {
            assert!((a.as_f64().unwrap() - e).abs() < 1e-7, "{b}");
        }
    }
    speichern("SPEAR", &p, &v);
}
