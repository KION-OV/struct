//! Zugriff aus dem Holzbau auf bestätigte Daten. Das vollständige Materialmodell,
//! die Belegprüfung und die Kräfte am Kontakt bleiben im Holzbau gekapselt.
use super::*;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Auflager {
    pub name: String,
    pub x_mm: f64,
    pub von_unten: bool,
    pub laenge_mm: f64,
    pub breite_mm: f64,
    pub rand_mm: [f64; 2],
    pub beleg: String,
}
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Basis {
    pub land: String,
    pub region: String,
    pub regelwerk: String,
    pub holzstand: String,
    pub klasse: String,
    pub holzbeleg: String,
    pub bsh: bool,
    pub nk: u8,
    pub b: f64,
    pub h: f64,
    pub l: f64,
    pub gamma: f64,
    pub kcr: f64,
    pub auflager: Vec<Auflager>,
    pub schubbeleg: String,
    pub materialbeleg: String,
}
impl Basis {
    pub fn de(&self) -> bool {
        self.land == "DE"
    }
}
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Last {
    pub fall: String,
    pub faktoren: BTreeMap<String, f64>,
    pub kled: &'static str,
    pub bestimmend: Vec<String>,
    pub kmod: f64,
    pub fm: f64,
    pub ft: f64,
    pub fc: f64,
    pub fc90: f64,
    pub fv: f64,
    pub lager_kn: BTreeMap<String, f64>,
    pub lager_eta: BTreeMap<String, f64>,
    pub brutto_eta: f64,
    pub brutto_massgebend: String,
    pub brutto_offen: BTreeSet<String>,
}

pub(crate) fn grundlage(v: &Eingabe, t: &Körper, s: &System, run: &str) -> R<Basis> {
    let (geo, p) = v.pruefen(t, s)?;
    if run.is_empty() || s.bestaetigt != run || v.bestaetigt != v.schluessel(run, &t.id) {
        return Err("Holzbau und Systemstand für diesen Stab prüfen und bestätigen.".into());
    }
    let mut auflager = v
        .kontakte
        .iter()
        .filter(|a| a.richtung.index() == 2)
        .map(|a| Auflager {
            name: a.name.clone(),
            x_mm: 1000. * a.station_m,
            von_unten: a.richtung == Achse::PlusZ,
            laenge_mm: a.laenge_mm,
            breite_mm: a.breite_mm,
            rand_mm: a.rand_mm,
            beleg: a.beleg.clone(),
        })
        .collect::<Vec<_>>();
    auflager.sort_by(|a, b| a.x_mm.total_cmp(&b.x_mm));
    if auflager.is_empty()
        || auflager
            .windows(2)
            .any(|x| (x[1].x_mm - x[0].x_mm).abs() < 1e-5)
    {
        return Err("In Holzbau je örtlichem z-Auflager genau einen Kontakt mit eindeutiger Druckrichtung eingeben.".into());
    }
    Ok(Basis {
        land: v.land.clone(),
        region: v.region.clone(),
        regelwerk: v.regelwerk.clone(),
        holzstand: v.bestaetigt.clone(),
        klasse: v.holz.klasse.clone(),
        holzbeleg: v.holz.beleg.clone(),
        bsh: v.holz.art == Bauart::Brettschichtholz,
        nk: v.nk,
        b: geo.b_mm,
        h: geo.h_mm,
        l: geo.laenge_m * 1000.,
        gamma: p.gamma,
        kcr: p.kcr[1],
        auflager,
        schubbeleg: p.schubbeleg,
        materialbeleg: p.materialbeleg,
    })
}
pub(crate) fn kombination(
    v: &Eingabe,
    t: &Körper,
    f: &Fall,
    seg: &[Segment],
    m: &Netz,
    lager: &[[f64; 6]],
) -> R<Last> {
    let p = v.parameter()?;
    let geo = Profil::neu(t);
    let mut offen = BTreeSet::new();
    if f.factors.values().any(|k| !k.is_finite()) {
        return Err("Ungültiger Lastfaktor.".into());
    }
    let g = tragfaehigkeit::bemessen(v, &geo, &p, f, seg, m, lager, &mut offen)?;
    let mut lager_kn = BTreeMap::new();
    let mut lager_eta = BTreeMap::new();
    for (a, q) in v
        .kontakte
        .iter()
        .zip(&g.querdruck)
        .filter(|(a, _)| a.richtung.index() == 2)
    {
        if a.name != q.name || !q.kraft_kn.is_finite() || q.kraft_kn < -1e-6 {
            return Err(format!(
                "{} · {} hebt ab oder die Druckrichtung ist falsch. Kontakt neu beurteilen.",
                f.case, a.name
            ));
        }
        lager_kn.insert(a.name.clone(), q.kraft_kn);
        lager_eta.insert(a.name.clone(), q.eta);
    }
    let h = g.festigkeiten;
    Ok(Last {
        fall: f.case.clone(),
        faktoren: f.factors.clone(),
        kled: g.dauer.text(),
        bestimmend: g.bestimmend,
        kmod: g.kmod,
        fm: h.fm_mpa[0],
        ft: h.ft_mpa,
        fc: h.fc_mpa,
        fc90: h.quer_mpa,
        fv: h.fv_mpa,
        lager_kn,
        lager_eta,
        brutto_eta: g.maximal,
        brutto_massgebend: g.massgebend,
        brutto_offen: offen,
    })
}

#[cfg(test)]
pub(crate) fn beispiel(at: bool) -> (crate::plan::Plan, System, Eingabe) {
    use crate::system::{Lager, Last};
    let plan = crate::plan::Plan::neu();
    let mut s = crate::entwurf::Stand::neu(&plan).system;
    s.name = "Holzdetails H1 · synthetischer Rechenvergleich".into();
    s.revision = "HD1".into();
    s.teilung = 6;
    let t = Körper {
        id: "H1".into(),
        rolle: Rolle::Tragend,
        punkte: Some([[0.; 3], [6., 0., 0.]]),
        versatz: Some([0.; 3]),
        gelenke: Some([false; 2]),
        b: 0.18,
        h: 0.6,
        material: "GL24h · Prüfkörper".into(),
        e_gpa: 11.5,
        g_gpa: Some(0.65),
        nu: Some(0.25),
        ..Default::default()
    };
    s.teile.push(t.clone());
    s.lager.push(Lager {
        fix: [true, true, true, true, false, false],
        ..Default::default()
    });
    s.lager.push(Lager {
        ort: [6., 0., 0.],
        fix: [false, true, true, false, false, false],
        ..Default::default()
    });
    for (name, q) in [("G", 2.), ("Q", 3.)] {
        s.lasten.push(Last {
            fall: name.into(),
            id: "H1".into(),
            v: [0., 0., -q],
            ..Default::default()
        });
    }
    s.lasten.push(Last {
        fall: "Q".into(),
        id: "H1".into(),
        v: [0., 0., -4.],
        punkt: Some([3., 0., 0.]),
        ..Default::default()
    });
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
            breite_mm: 180.,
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
    v.bestaetigt = v.schluessel(&s.bestaetigt, "H1");
    (plan, s, v)
}
