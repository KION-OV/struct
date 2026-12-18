//! Einheitliche Stahltemperatur nach EN 1993-1-2, 4.2.5.
//! Alle Rechnungen in diesem Modul verwenden s, m, kg, J und °C.
use super::{belegt, im_bereich, Brandprofil, R};
use serde::{Deserialize, Serialize};

const DICHTE: f64 = 7850.;
const SIGMA: f64 = 5.67e-8;
const EMISSION: f64 = 0.7;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) enum Kurve {
    #[default]
    Einheit,
    Kohlenwasserstoff,
}
impl Kurve {
    fn temperatur(self, zeit_s: f64) -> f64 {
        let t = zeit_s / 60.;
        match self {
            Self::Einheit => 20. + 345. * (8. * t + 1.).log10(),
            Self::Kohlenwasserstoff => {
                20. + 1080. * (1. - 0.325 * (-0.167 * t).exp() - 0.675 * (-2.5 * t).exp())
            }
        }
    }
    fn konvektion(self) -> f64 {
        match self {
            Self::Einheit => 25.,
            Self::Kohlenwasserstoff => 50.,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) enum Bekleidung {
    #[default]
    Ohne,
    Profil,
    Kasten,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) enum Stoff {
    #[default]
    Produkt,
    PutzAA1,
    GipsAA1,
}
impl Stoff {
    pub fn werte(self) -> Option<[f64; 3]> {
        // DIN EN 1993-1-2/NA:2010-12, AA.1. Die Anwendbarkeit auf
        // das konkrete Produkt muss zusätzlich nachgewiesen sein.
        match self {
            Self::Produkt => None,
            Self::PutzAA1 => Some([0.12, 1100., 550.]),
            Self::GipsAA1 => Some([0.20, 1700., 945.]),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Schutz {
    pub aufbau: Bekleidung,
    pub stoff: Stoff,
    pub dicke_mm: f64,
    pub lambda_w_mk: f64,
    pub c_j_kgk: f64,
    pub rho_kg_m3: f64,
    pub dicke_zulaessig_mm: [f64; 2],
    pub faktor_zulaessig_m_inv: [f64; 2],
    pub stahl_bis_c: f64,
    pub dauer_bis_min: u32,
    pub beleg: String,
    pub geprueft: bool,
}
impl Schutz {
    fn pruefen(&self, de: bool, kurve: Kurve, faktor: f64, dauer: u32) -> R<()> {
        if self.aufbau == Bekleidung::Ohne {
            return Ok(());
        }
        if let Some(werte) = self.stoff.werte() {
            if !de
                || kurve != Kurve::Einheit
                || self.stahl_bis_c > 700.
                || [self.lambda_w_mk, self.c_j_kgk, self.rho_kg_m3] != werte
                || (self.stoff == Stoff::PutzAA1 && self.aufbau != Bekleidung::Profil)
            {
                return Err("Für Tabelle AA.1 die deutsche ETK, die zugehörigen Kennwerte und höchstens 700 °C Stahltemperatur verwenden. Putz hier nur profilfolgend.".into());
            }
        }
        let [d0, d1] = self.dicke_zulaessig_mm;
        let [a0, a1] = self.faktor_zulaessig_m_inv;
        if !belegt(&self.beleg) || !self.geprueft {
            return Err("Den Verwendbarkeitsnachweis mit Ausgabe und Fundstelle für die passive Bekleidung, ihren Einbau und ihre Kennwerte bestätigen.".into());
        }
        if !im_bereich(self.lambda_w_mk, 0.001, 10.)
            || !im_bereich(self.c_j_kgk, 10., 1e4)
            || !im_bereich(self.rho_kg_m3, 1., 1e4)
            || !im_bereich(d0, 0.05, 500.)
            || !im_bereich(d1, d0, 500.)
            || !im_bereich(self.dicke_mm, d0, d1)
            || !im_bereich(a0, 0., 1e5)
            || !im_bereich(a1, a0, 1e5)
            || !im_bereich(faktor, a0, a1)
            || !im_bereich(self.stahl_bis_c, 20.01, 1200.)
            || !(dauer..=1440).contains(&self.dauer_bis_min)
        {
            return Err(format!("Schutzsystem prüfen. Kennwerte, Schichtdicke, Stahltemperatur, Profilfaktor {faktor:.2} m⁻¹ und Nachweisdauer {dauer} min müssen innerhalb des belegten Bereichs liegen."));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Waerme {
    pub kurve: Kurve,
    pub dauer_min: u32,
    pub dreiseitig: bool,
    pub abschattung: bool,
    pub schutz: Schutz,
    pub beleg: String,
    pub innenbrand: bool,
    pub sonderbrand: String,
    pub temperaturmodell: bool,
    pub maximum_belegt: String,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub(super) struct Werkstoff {
    pub k_y: f64,
    pub k_p: f64,
    pub k_e: f64,
    pub c_j_kgk: f64,
    pub verlaengerung_mm_m: f64,
}
impl Werkstoff {
    pub fn bei(t: f64) -> Self {
        // Tabelle 3.1. Der erste Stützpunkt ist 20 °C, der zweite 100 °C.
        const REDUKTION: [[f64; 3]; 13] = [
            [1., 1., 1.],
            [1., 1., 1.],
            [1., 0.807, 0.9],
            [1., 0.613, 0.8],
            [1., 0.420, 0.7],
            [0.78, 0.360, 0.6],
            [0.47, 0.180, 0.31],
            [0.23, 0.075, 0.13],
            [0.11, 0.050, 0.09],
            [0.06, 0.0375, 0.0675],
            [0.04, 0.025, 0.045],
            [0.02, 0.0125, 0.0225],
            [0., 0., 0.],
        ];
        let i = ((t / 100.) as usize).min(11);
        let x = if i == 0 {
            (t - 20.) / 80.
        } else {
            t / 100. - i as f64
        };
        let r = |j: usize| REDUKTION[i][j] * (1. - x) + REDUKTION[i + 1][j] * x;
        let dehnung = if t < 750. {
            1.2e-5 * t + 4e-9 * t * t - 2.416e-4
        } else if t <= 860. {
            0.011
        } else {
            2e-5 * t - 0.0062
        };
        Self {
            k_y: r(0),
            k_p: r(1),
            k_e: r(2),
            c_j_kgk: kapazitaet(t),
            verlaengerung_mm_m: dehnung * 1000.,
        }
    }
}
fn kapazitaet(t: f64) -> f64 {
    if t < 600. {
        425. + t * (0.773 + t * (-0.00169 + 2.22e-6 * t))
    } else if t < 735. {
        666. + 13002. / (738. - t)
    } else if t < 900. {
        545. + 17820. / (t - 731.)
    } else {
        650.
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
pub(super) struct Punkt {
    pub zeit_s: u32,
    pub gas_c: f64,
    pub stahl_c: f64,
    pub stoff: Werkstoff,
}
#[derive(Serialize)]
pub(super) struct Verlauf {
    pub umfang_mm: f64,
    pub faktor_m_inv: f64,
    pub k_sh: Option<f64>,
    pub konvektion_w_m2k: Option<f64>,
    pub emissivitaet: Option<f64>,
    pub zeitschritt_max_s: f64,
    pub dauer_s: u32,
    pub spanne_k_min: Option<[f64; 2]>,
    pub erste_ueberschreitung_s: Option<u32>,
    pub minuten: Vec<Punkt>,
    #[serde(skip)]
    pub sekunden: Vec<Punkt>,
}
impl Waerme {
    pub fn rechnen(&self, q: &Brandprofil, de: bool) -> R<Verlauf> {
        if !(1..=240).contains(&self.dauer_min)
            || !self.innenbrand
            || !self.temperaturmodell
            || !belegt(&self.beleg)
        {
            return Err("Innenbrand, Branddauer 1 bis 240 min, Brandkonzept und Anwendbarkeit der einheitlichen Stahltemperatur prüfen.".into());
        }
        if self.kurve == Kurve::Kohlenwasserstoff && !belegt(&self.sonderbrand) {
            return Err("Die besondere Brandlast und die Zulässigkeit der Kohlenwasserstoffkurve projektspezifisch belegen.".into());
        }
        if self.dreiseitig && q.rund {
            return Err("Für Rundrohre ist nur die umlaufende Beflammung abgebildet.".into());
        }
        let schutz = &self.schutz;
        let blank = schutz.aufbau == Bekleidung::Ohne;
        let kasten = if self.dreiseitig {
            q.kasten_drei_mm
        } else {
            q.kasten_mm
        };
        let kontur = if self.dreiseitig {
            q.umfang_drei_mm.ok_or("Verdeckte Kontaktbreite fehlt.")?
        } else {
            q.umfang_mm
        };
        let umfang_mm = if schutz.aufbau == Bekleidung::Kasten {
            kasten
        } else {
            kontur
        };
        let faktor_m_inv = 1000. * umfang_mm / q.a_mm2;
        if !im_bereich(faktor_m_inv, if blank { 10. } else { 0.01 }, 1e5) {
            return Err("Profilfaktor außerhalb des zulässigen Bereichs. Ungeschützt sind mindestens 10 m⁻¹ erforderlich.".into());
        }
        let k = if self.abschattung {
            if !blank || !q.i_profil {
                return Err("Der Abschattungseffekt kann hier nur für ungeschützte I- und H-Profile angesetzt werden.".into());
            }
            0.9 * kasten / kontur
        } else {
            1.
        };
        if !im_bereich(k, 0.01, 1.) {
            return Err("Abschattungsfaktor prüfen.".into());
        }
        schutz.pruefen(de, self.kurve, faktor_m_inv, self.dauer_min)?;
        let d = schutz.dicke_mm / 1000.;
        let alpha = self.kurve.konvektion();
        let anzahl = 60 * self.dauer_min;
        let mut stahl: f64 = 20.;
        let mut sekunden = Vec::with_capacity(anzahl as usize + 1);
        let mut minuten = Vec::with_capacity(self.dauer_min as usize + 1);
        let mut spanne = [f64::INFINITY, 0_f64];
        let mut erste_ueberschreitung_s = None;
        // Schritte von höchstens 0,5 s. Bei steilen Anstiegen oder dünnen
        // Blechen wird zusätzlich bis auf höchstens 0,25 K je Schritt geteilt.
        const DT: f64 = 0.5;
        for zeit_s in 0..=anzahl {
            let ziel = f64::from(zeit_s);
            let mut jetzt = ziel - 1.;
            if zeit_s != 0 {
                while jetzt < ziel {
                    let gas = self.kurve.temperatur(jetzt);
                    let ca = kapazitaet(stahl);
                    let differenz = gas - stahl;
                    let (rate, traegheit) = if blank {
                        let strahlung =
                            EMISSION * SIGMA * ((gas + 273.).powi(4) - (stahl + 273.).powi(4));
                        (
                            k * faktor_m_inv * (alpha * differenz + strahlung) / (ca * DICHTE),
                            0.,
                        )
                    } else {
                        let phi =
                            schutz.c_j_kgk * schutz.rho_kg_m3 * d * faktor_m_inv / (ca * DICHTE);
                        if !im_bereich(phi, 0., 300.) {
                            return Err(
                                "Wärmekapazität der Schutzschicht außerhalb des Rechenbereichs."
                                    .into(),
                            );
                        }
                        (
                            schutz.lambda_w_mk * faktor_m_inv * differenz
                                / (d * ca * DICHTE * (1. + phi / 3.)),
                            (phi / 10.).exp_m1(),
                        )
                    };
                    if !im_bereich(rate, 0., 2500.) {
                        return Err("Wärmebilanz außerhalb des Rechenbereichs. Kennwerte und Geometrie prüfen.".into());
                    }
                    let dt = DT.min(ziel - jetzt).min(0.25 / rate.max(1e-10));
                    let gas_neu = self.kurve.temperatur(jetzt + dt);
                    // 4.25 bzw. 4.27 mit monoton steigender Gastemperatur.
                    let delta = (rate * dt - traegheit * (gas_neu - gas)).max(0.);
                    if stahl + delta > gas_neu + 1e-8 || !im_bereich(stahl + delta, 20., 1199.9999)
                    {
                        return Err("Stahltemperatur außerhalb des physikalischen oder tabellierten Bereichs.".into());
                    }
                    stahl += delta;
                    jetzt += dt;
                }
            }
            if !blank && stahl > schutz.stahl_bis_c {
                erste_ueberschreitung_s.get_or_insert(zeit_s);
                // Kein Fortschreiben außerhalb der belegten Produktgrenze.
                if (zeit_s - 1) % 60 != 0 {
                    if let Some(&letzter) = sekunden.last() {
                        minuten.push(letzter);
                    }
                }
                break;
            }
            let p = Punkt {
                zeit_s,
                gas_c: self.kurve.temperatur(ziel),
                stahl_c: stahl,
                stoff: Werkstoff::bei(stahl),
            };
            if zeit_s >= 60 {
                let vorher: &Punkt = &sekunden[(zeit_s - 60) as usize];
                let rate = stahl - vorher.stahl_c;
                spanne = [spanne[0].min(rate), spanne[1].max(rate)];
            }
            sekunden.push(p);
            if zeit_s % 60 == 0 {
                minuten.push(p);
            }
        }
        Ok(Verlauf {
            umfang_mm,
            faktor_m_inv,
            k_sh: blank.then_some(k),
            konvektion_w_m2k: blank.then_some(alpha),
            emissivitaet: blank.then_some(EMISSION),
            zeitschritt_max_s: DT,
            dauer_s: anzahl,
            spanne_k_min: spanne[0].is_finite().then_some(spanne),
            erste_ueberschreitung_s,
            minuten,
            sekunden,
        })
    }
}
