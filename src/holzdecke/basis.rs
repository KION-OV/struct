//! Übergabe bestätigter Holzparameter und der wirklichen GZG-Fälle an die Deckenprüfung.
use super::*;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Bezug {
    pub id: String,
    pub klasse: String,
    pub stand: String,
    pub regelwerk: String,
    pub nk: u8,
    pub kdef: f64,
    pub b_m: f64,
    pub h_m: f64,
    pub laenge_m: f64,
    pub e_mpa: f64,
    pub g_mpa: f64,
    pub ei_nm2: f64,
    pub kga_n: f64,
    pub einfeld: bool,
    pub materialbeleg: String,
    pub feldbeleg: String,
}
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Gebrauch {
    pub fall: String,
    pub quasi: Option<String>,
    pub spannweite_m: [f64; 2],
    pub art: &'static str,
    pub x_m: f64,
    pub w_mm: f64,
    pub grenze_mm: f64,
    pub eta: f64,
    pub anfang_mm: f64,
    pub schub_mm: f64,
    pub quasi_mm: f64,
    pub kriechen_mm: f64,
    pub vorform_mm: f64,
}
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Stand {
    pub bezug: Bezug,
    pub gzg: Vec<Gebrauch>,
    pub offen: Vec<String>,
    pub ueberschritten: Vec<String>,
}
pub(crate) fn bezug(h: &Eingabe, t: &Körper, s: &System, run: &str) -> R<Bezug> {
    let (geo, p) = h.pruefen(t, s)?;
    if run.is_empty() || s.bestaetigt != run || h.bestaetigt != h.schluessel(run, &t.id) {
        return Err("Holzangaben und Systemstand in Holzbau prüfen und bestätigen.".into());
    }
    let einfeld = h.felder.len() == 1
        && h.felder[0].system == Systemart::Sehne
        && h.felder[0].anfang_m.abs() < 1e-8
        && (h.felder[0].ende_m - geo.laenge_m).abs() < 1e-8;
    Ok(Bezug {
        id: t.id.clone(),
        stand: h.bestaetigt.clone(),
        regelwerk: h.regelwerk.clone(),
        klasse: h.holz.klasse.clone(),
        nk: h.nk,
        kdef: p.kdef,
        b_m: t.b,
        h_m: t.h,
        laenge_m: geo.laenge_m,
        e_mpa: h.holz.e,
        g_mpa: h.holz.g,
        ei_nm2: h.holz.e * geo.i_mm4[0] * 1e-6,
        kga_n: h.holz.g * geo.flaeche_mm2 * (5. / 6.),
        einfeld,
        materialbeleg: h.holz.beleg.clone(),
        feldbeleg: h.feldbeleg.clone(),
    })
}
pub(crate) fn gebrauch(
    h: &Eingabe,
    t: &Körper,
    s: &System,
    run: &str,
    m: &Netz,
    l: &Lauf,
) -> R<Stand> {
    let bezug = bezug(h, t, s, run)?;
    let result = super::rechnen(h, t, run, s, m, l)?;
    let mut gzg = vec![];
    for fall in result.gzg {
        for (i, d) in fall.richtungen[1].iter().enumerate() {
            gzg.push(Gebrauch {
                fall: fall.fall.clone(),
                quasi: fall.qp.clone(),
                spannweite_m: fall.feld_m,
                art: ["Anfang", "Ende", "Netto"][i],
                x_m: d.ort_m,
                w_mm: d.wert_mm,
                grenze_mm: d.grenze_mm,
                eta: d.eta,
                anfang_mm: d.anfang_mm,
                schub_mm: d.schubanteil_anfang_mm,
                quasi_mm: d.quasi_mm,
                kriechen_mm: d.kriechen_mm,
                vorform_mm: d.vorform_mm,
            });
        }
    }
    Ok(Stand {
        bezug,
        gzg,
        offen: result.offen,
        ueberschritten: result.ueberschritten,
    })
}

#[cfg(test)]
pub(crate) fn beispiel(at: bool) -> (crate::plan::Plan, System, Liste) {
    use crate::system::{Lager, Last};
    // Ein erneuter Prüflauf liest dieselbe lokale Projektkennung. Er
    // überschreibt keine bereits vorhandene Projektdatei.
    let plan = std::env::var_os("STRUCT_HOLZDECKE_ORDNER")
        .and_then(|o| {
            crate::entwurf::lokal(&std::path::Path::new(&o).join(if at {
                "Holzdecke-AT.json"
            } else {
                "Holzdecke-DE.json"
            }))
        })
        .unwrap_or_else(crate::plan::Plan::neu);
    let mut s = crate::entwurf::Stand::neu(&plan).system;
    s.name = "Holzbalkendecke D1 · synthetischer Rechenvergleich".into();
    s.revision = "D1".into();
    s.teilung = 12;
    let hoehe = if at { 0.28 } else { 0.32 };
    let staendig = if at { 1.45 } else { 1.28 };
    let t = Körper {
        id: "H1".into(),
        rolle: Rolle::Tragend,
        punkte: Some([[0.; 3], [6., 0., 0.]]),
        versatz: Some([0.; 3]),
        gelenke: Some([false; 2]),
        b: 0.16,
        h: hoehe,
        wichte: Some(5.),
        material: "GL24h · Prüfkörper".into(),
        e_gpa: 11.5,
        g_gpa: Some(0.65),
        nu: Some(0.25),
        ..Default::default()
    };
    for i in 0..6 {
        let y = 0.375 + i as f64 * 0.75;
        let mut a = t.clone();
        a.id = format!("H{}", i + 1);
        a.punkte = Some([[0., y, 0.], [6., y, 0.]]);
        s.teile.push(a.clone());
        s.lager.push(Lager {
            ort: [0., y, 0.],
            fix: [true, true, true, true, false, false],
            ..Default::default()
        });
        s.lager.push(Lager {
            ort: [6., y, 0.],
            fix: [false, true, true, false, false, false],
            ..Default::default()
        });
        s.lasten.push(Last {
            fall: "G".into(),
            id: a.id.clone(),
            eigengewicht: true,
            ..Default::default()
        });
        for (f, w) in [("G", staendig - 5. * hoehe * 0.16), ("Q", 1.8)] {
            s.lasten.push(Last {
                fall: f.into(),
                id: a.id.clone(),
                v: [0., 0., -w],
                ..Default::default()
            });
        }
    }
    let test = "Synthetische Prüfannahmen, keine bauaufsichtliche Geltung".to_string();
    s.norm = Some(Ansatz {
        country: if at { "AT" } else { "DE" }.into(),
        region: if at { "Tirol" } else { "Bayern" }.into(),
        generation: 1,
        probe: true,
        geltung: test.clone(),
        basis: if at {
            "ÖNORM EN 1990:2013-03-15 + ÖNORM B 1990-1:2013-01-01"
        } else {
            "DIN EN 1990:2010-12 + DIN EN 1990/NA:2010-12 + A1:2024-05"
        }
        .into(),
        aktionen: BTreeMap::from([
            (
                "G".into(),
                Aktion {
                    art: Art::G,
                    kategorie: "ständig".into(),
                    quelle: test.clone(),
                    gamma: [1., 1.35],
                    ..Default::default()
                },
            ),
            (
                "Q".into(),
                Aktion {
                    art: Art::Q,
                    kategorie: "A".into(),
                    quelle: test.clone(),
                    gamma: [0., 1.5],
                    psi: Some([0.7, 0.5, 0.3]),
                    alpha: 1.,
                    ..Default::default()
                },
            ),
        ]),
        ..Default::default()
    });
    s.pruefer = "Softwarevergleich".into();
    s.bestaetigt = s.stand(&plan);
    let mut v = Eingabe::neu(&s, &t);
    v.geltung = test.clone();
    v.holz = Stoff::gl24h();
    v.nk = 1;
    v.dauer.insert(
        "Q".into(),
        Dauer {
            kled: Kled::Mittel,
            quelle: test.clone(),
        },
    );
    v.stabil = Stabil {
        knicklaenge_m: [6.; 2],
        kippen: Kippform::Laenge,
        kipp_laenge_m: 5.4,
        beleg: "Gabellager und Gleichlast in der Achse · synthetisch".into(),
    };
    v.auflagerbeleg = test.clone();
    for (name, x) in [("A", 0.), ("B", 6.)] {
        v.kontakte.push(Kontakt {
            name: name.into(),
            station_m: x,
            kraft: Lagerart::Direkt,
            richtung: Achse::PlusZ,
            breite_mm: 160.,
            laenge_mm: 120.,
            rand_mm: if x == 0. { [0., 30.] } else { [30., 0.] },
            l1_mm: 5880.,
            fall_de: Kc90::Einzellager,
            kc_at: 1.,
            beleg: test.clone(),
        });
    }
    v.felder[0].grenzen = [[300., 200., 300.]; 2];
    v.feldbeleg = test.clone();
    v.gleiches_kriechen = true;
    v.voraussetzungen = true;
    if at {
        v.holz.beleg = test.clone();
        v.oesterreich = Some(Parameter {
            gamma: 1.25,
            kmod: [0.6, 0.7, 0.8, 0.9, 1.1],
            wind: 0.,
            kdef: 0.6,
            kcr: [0.67, 0.67, 1.],
            schub: Schubregel::AlleLinear,
            zweiachsig: Zweiachsig::NurGehalten,
            netto: Netto::Charakteristisch,
            kriechen_stabilitaet: true,
            materialbeleg: test.clone(),
            schubbeleg: test.clone(),
            stabilitaetsbeleg: test.clone(),
            verformungsbeleg: test,
        })
    }
    let mut holz = Liste::new();
    for a in &s.teile {
        let mut holzstab = v.clone();
        holzstab.bestaetigt = holzstab.schluessel(&s.bestaetigt, &a.id);
        holz.insert(a.id.clone(), holzstab);
    }
    (plan, s, holz)
}
