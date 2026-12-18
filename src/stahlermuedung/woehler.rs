//! EN 1993-1-9 7.1, 7.2, 8 und Anhang A.
//! Die Faktoren für Einwirkung und Widerstand werden je einmal angesetzt.
use super::*;

const NC: f64 = 2_000_000.;
const ND: f64 = 5_000_000.;
const NL: f64 = 100_000_000.;
#[derive(Debug, Serialize)]
pub(super) struct Streifen {
    pub von: usize,
    pub bis: usize,
    pub unter_mpa: f64,
    pub ober_mpa: f64,
    pub mittel_mpa: f64,
    pub delta_mpa: f64,
    pub wirksam_mpa: f64,
    pub bemessung_mpa: f64,
    pub spiele: f64,
    pub kumuliert: f64,
    pub zweig: &'static str,
    pub m: Option<i32>,
    pub nr: Option<f64>,
    pub anteil: f64,
}
#[derive(Debug, Serialize)]
pub(super) struct Schaden {
    pub typ: &'static str,
    pub formel: &'static str,
    pub c_red_mpa: f64,
    pub c_rd_mpa: f64,
    pub d_rd_mpa: Option<f64>,
    pub l_rd_mpa: f64,
    pub dauerfest: bool,
    pub maximum_ed_mpa: f64,
    pub e2_mpa: f64,
    pub e2_ed_mpa: f64,
    pub eta_e2: f64,
    pub spiele: f64,
    pub gezaehlt_wirksam: f64,
    pub spektrum: Vec<Streifen>,
    pub bisher: f64,
    pub neu: f64,
    pub gesamt: f64,
}
impl Schaden {
    pub fn nr(&self, x: f64) -> (&'static str, Option<i32>, Option<f64>) {
        if x < self.l_rd_mpa {
            return ("Unter der Schwelle", None, None);
        }
        if self.dauerfest {
            return ("Unter der Dauerfestigkeit", None, None);
        }
        if let Some(d) = self.d_rd_mpa {
            if x >= d {
                return (
                    "Längsspannung",
                    Some(3),
                    Some(NC * (self.c_rd_mpa / x).powi(3)),
                );
            }
            ("Erweiterter Ast", Some(5), Some(ND * (d / x).powi(5)))
        } else {
            (
                "Schubspannung",
                Some(5),
                Some(NC * (self.c_rd_mpa / x).powi(5)),
            )
        }
    }
}

fn bereinigt(unten: f64, oben: f64, druck: bool) -> f64 {
    if druck {
        oben.max(0.) - unten.max(0.) + 0.6 * (oben.min(0.) - unten.min(0.))
    } else {
        oben - unten
    }
}

pub(super) fn kanal(
    p: &Programm,
    werte: &[f64],
    j: usize,
    c_red: f64,
    gamma_mf: f64,
    bisher: f64,
    druck: bool,
) -> R<Schaden> {
    let spiele = rainflow::zaehlen(p, werte)?;
    let c = c_red / gamma_mf;
    let d = (j == 0).then(|| c * (NC / ND).cbrt());
    let schwelle = d.map_or(c * (NC / NL).powf(0.2), |x| x * (ND / NL).powf(0.2));
    let mut spektrum = Vec::with_capacity(spiele.len());
    for ((von, bis), halb) in spiele {
        let unten = werte[von];
        let oben = werte[bis];
        let wirksam = bereinigt(unten, oben, j == 0 && druck);
        spektrum.push(Streifen {
            von,
            bis,
            unter_mpa: unten,
            ober_mpa: oben,
            mittel_mpa: (oben + unten) / 2.,
            delta_mpa: oben - unten,
            wirksam_mpa: wirksam,
            bemessung_mpa: p.gamma_ff * wirksam,
            spiele: halb as f64 / 2.,
            kumuliert: 0.,
            zweig: "",
            m: None,
            nr: None,
            anteil: 0.,
        });
    }
    spektrum.sort_by(|x, y| y.bemessung_mpa.total_cmp(&x.bemessung_mpa));
    let maximum = spektrum.first().map_or(0., |z| z.bemessung_mpa);
    let mut r = Schaden {
        typ: if j == 0 { "σ" } else { "τ" },
        formel: if j == 0 {
            "NR = 2·10⁶ (Cᵣd / ΔEd)³, unter Dᵣd bei Mischkollektiv oder Vorschaden NR = 5·10⁶ (Dᵣd / ΔEd)⁵"
        } else {
            "NR = 2·10⁶ (Cᵣd / ΔEd)⁵"
        },
        c_red_mpa: c_red,
        c_rd_mpa: c,
        d_rd_mpa: d,
        l_rd_mpa: schwelle,
        dauerfest: bisher == 0. && d.is_some_and(|x| maximum < x),
        maximum_ed_mpa: maximum,
        e2_mpa: 0.,
        e2_ed_mpa: 0.,
        eta_e2: 0.,
        spiele: 0.,
        gezaehlt_wirksam: 0.,
        spektrum: vec![],
        bisher,
        neu: 0.,
        gesamt: 0.,
    };
    // Kahan-Summation schützt kleine Beiträge neben großen Kollektivblöcken.
    let mut korrektur = 0.;
    for z in &mut spektrum {
        (z.zweig, z.m, z.nr) = r.nr(z.bemessung_mpa);
        r.spiele += z.spiele;
        z.kumuliert = r.spiele;
        if let Some(nr) = z.nr {
            if !nr.is_finite() || nr <= 0. {
                return Err("Ungültige Spielzahl. Wöhlerlinie und Spannung prüfen.".into());
            }
            z.anteil = z.spiele / nr;
            let y = z.anteil - korrektur;
            let t = r.neu + y;
            korrektur = (t - r.neu) - y;
            r.neu = t;
            r.gezaehlt_wirksam += z.spiele;
        }
    }
    r.spektrum = spektrum;
    r.gesamt = r.neu + r.bisher;
    if !r.gesamt.is_finite() {
        return Err("Der kumulierte Schaden liegt außerhalb des Zahlenbereichs.".into());
    }
    // Schädigungsäquivalent bei NC. Die lineare Akkumulation wird nicht
    // ein zweites Mal an der Schwelle oder der Dauerfestigkeit abgeschnitten.
    r.eta_e2 = if j == 0 {
        r.gesamt.cbrt()
    } else {
        r.gesamt.powf(0.2)
    };
    r.e2_ed_mpa = r.eta_e2 * c;
    r.e2_mpa = r.e2_ed_mpa / p.gamma_ff;
    Ok(r)
}

pub(super) fn rechnen(
    p: &Programm,
    d: &Detail,
    s: &Schnitt,
    st: &Station,
    v: Verlauf,
) -> R<Ortsergebnis> {
    use detail::Fall;
    let mut offen = BTreeSet::new();
    if d.kerbe.fall == Fall::SchraubenSchaft
        && !d.kerbe.pass
        && v.haeufig_min[1].min(v.betrieb_min[1]) < -TOL
        && v.haeufig_max[1].max(v.betrieb_max[1]) > TOL
    {
        return Err(
            "Wechselnde Schubrichtung bei ungepasster Schraube nach Tabelle 8.1 Nr. 15 unzulässig."
                .into(),
        );
    }
    if d.kerbe.fall == Fall::SchraubeZug && v.haeufig_min[0].min(v.betrieb_min[0]) < -TOL {
        return Err("Druckanteil im Schraubenzugmodell. Abheben und einseitigen Kontakt örtlich untersuchen.".into());
    }
    if s.schlank {
        offen.insert("Schlankes Profil. Nachweise nach EN 1993-1-5 und Ausschluss von Blech- oder Stegblechatmen extern prüfen.".into());
    }
    if d.kerbe.fall == Fall::Hals {
        offen.insert("Der Längsschub in den Kehlen erfasst keine Nahtquerbeanspruchung. σwf und Grundwerkstoff getrennt nach Abschnitt 5(6) beurteilen.".into());
    }
    if d.kerbe.projekt || d.kerbe.fall.lokal() {
        offen.insert("Übertragung auf das lokale Detail und Gültigkeit des linearen Detailmodells über den gesamten Belastungsbereich gesondert nachweisen.".into());
    }
    if s.ungeprueft.iter().any(|&j| st.konstant[j].abs() > 1e-7) {
        offen.insert("Konstante Nebenkomponenten der ständigen Last sind im Spannungsmodell nicht vollständig erfasst. Lokale statische Beanspruchung separat belegen.".into());
    }
    if d.ufer != Ufer::Beide {
        offen.insert("Nur das ausgewählte Schnittufer ist Gegenstand dieser Detailprüfung.".into());
    }
    if v.punkte
        .iter()
        .map(|w| w.spannung_mpa)
        .chain(v.haeufig.values().copied())
        .any(|[a, b]| a.hypot(3f64.sqrt() * b) > d.fy_mpa)
    {
        offen.insert("Örtliche Vergleichsspannung über fy. Elastische Anwendbarkeit, plastische Beanspruchung und statische Tragfähigkeit gesondert klären.".into());
    }
    let mut grenzen = vec![];
    let mut grenze = |bezeichnung, regel, einheit, wert: f64, grenze: f64| {
        grenzen.push(Grenze {
            bezeichnung,
            regel,
            einheit,
            wert,
            grenze,
            eta: wert / grenze,
        })
    };
    let mut auswertung = |j: usize| -> R<Option<Schaden>> {
        if s.klasse[j] == 0 {
            if d.vorbelastung[j] != 0. {
                return Err(
                    "Vorschaden ohne zugehörige Kerbfallklasse. Fehlende Beanspruchung ergänzen."
                        .into(),
                );
            }
            return Ok(None);
        }
        let werte = v
            .punkte
            .iter()
            .map(|x| x.spannung_mpa[j])
            .collect::<Vec<_>>();
        let r = kanal(
            p,
            &werte,
            j,
            s.klasse[j] as f64 * s.ks[j],
            d.gamma_mf,
            d.vorbelastung[j],
            s.druck,
        )?;
        let spannweite = v.haeufig_max[j] - v.haeufig_min[j];
        let limit = 1.5 * d.fy_mpa / if j == 0 { 1. } else { 3f64.sqrt() };
        grenze(
            if j == 0 {
                "Häufige Einwirkungen · Δσ"
            } else {
                "Häufige Einwirkungen · Δτ"
            },
            "8(1), Gl. 8.1",
            "MPa",
            spannweite,
            limit,
        );
        grenze(
            if j == 0 {
                "Äquivalente Schwingbreite · γFf ΔσE,2"
            } else {
                "Äquivalente Schwingbreite · γFf ΔτE,2"
            },
            "8(2) und A.5/A.6 · schädigungsäquivalent",
            "MPa",
            r.e2_ed_mpa,
            r.c_rd_mpa,
        );
        grenze(
            if j == 0 {
                "Schädigung · Dσ"
            } else {
                "Schädigung · Dτ"
            },
            "A.5/A.6 · Dd = Dvor + Σ nᵢ/NRᵢ",
            "–",
            r.gesamt,
            1.,
        );
        if r.spiele == 0. || v.betrieb_max[j] - v.betrieb_min[j] < TOL {
            offen.insert(format!(
                "{} bleibt im Betriebsprogramm konstant. Rissort, Achsen und Lastfolge prüfen.",
                r.typ
            ));
        }
        if r.spektrum.iter().any(|x| x.nr.is_some_and(|n| n < 1e4)) {
            offen.insert("Spielzahl NR unter 10⁴. Kurzzeitermüdung und elastische Anwendbarkeit gesondert untersuchen.".into());
        }
        Ok(Some(r))
    };
    let normal = auswertung(0)?;
    let schub = auswertung(1)?;
    let schaden = normal.iter().chain(&schub).map(|x| x.gesamt).sum::<f64>();
    let neu = normal.iter().chain(&schub).map(|x| x.neu).sum::<f64>();
    if normal.is_some() && schub.is_some() {
        grenze(
            "Interaktion · Dσ + Dτ",
            "8(3) und A.5 · ησ³ + ητ⁵ mit äquivalenten Schwingbreiten",
            "–",
            schaden,
            1.,
        );
    }
    let restjahre_rechnerisch = if schaden >= 1. {
        Some(0.)
    } else if neu > 0. {
        Some((1. - schaden) * p.jahre / neu)
    } else {
        None
    };
    let oben = grenzen
        .iter()
        .max_by(|a, b| a.eta.total_cmp(&b.eta))
        .ok_or("Keine ermüdungsrelevante Klasse vorhanden.")?;
    Ok(Ortsergebnis {
        ufer: st.ufer,
        element: st.element,
        verlauf: v,
        normal,
        schub,
        massgebend: oben.bezeichnung,
        ausnutzung: oben.eta,
        grenzen,
        schaden,
        restjahre_rechnerisch,
        offen,
    })
}
