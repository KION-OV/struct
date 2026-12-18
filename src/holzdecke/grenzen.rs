//! Nationale Bewertung und ausdrücklich gewählte Fachvergleiche.
use super::*;

/// Stückweise lineare Verbindung der vier ablesbaren Punkte aus Bild 7.2.
pub(super) fn b_wert(a: f64) -> R<f64> {
    if !(0.5..=4.).contains(&a) {
        return Err("Für Bild 7.2 ein vereinbartes a von 0,5 bis 4,0 mm/kN angeben.".into());
    }
    Ok(if a <= 1. {
        180. - 60. * a
    } else if a <= 2. {
        160. - 40. * a
    } else {
        110. - 15. * a
    })
}
impl Oesterreich {
    pub fn werte(&self) -> Option<AtGrenzen> {
        match self.klasse {
            Klasse::I | Klasse::II => {
                let hoch = self.klasse == Klasse::I;
                Some(AtGrenzen {
                    min_hz: 4.5,
                    grenze_hz: if hoch { 8. } else { 6. },
                    w_mm_kn: if hoch { 0.25 } else { 0.5 },
                    a_rms_m_s2: if hoch { 0.05 } else { 0.10 },
                    alpha_exponent: 0.40,
                })
            }
            Klasse::Projekt => self.projekt,
            Klasse::III | Klasse::Offen => None,
        }
    }
}
pub(super) fn pruefen(v: &Decke) -> R<()> {
    match (&v.de, &v.at, v.land.as_str()) {
        (Some(d), None, "DE") => {
            b_wert(d.a_mm_kn)?;
            if !beleg(&d.vereinbarung) {
                return Err(
                    "Anforderungsniveau nach Bild 7.2 für die Nutzung vereinbaren und belegen."
                        .into(),
                );
            }
        }
        (None, Some(a), "AT") => {
            if a.klasse == Klasse::Offen
                || !beleg(&a.vereinbarung)
                || !beleg(&a.ausgabe)
                || !beleg(&a.aufbau)
            {
                return Err("Österreichische Deckenklasse oder Projektgrenzen, Aufbau, Vereinbarung und Fundstelle zum geltenden Normstand ergänzen.".into());
            }
            if a.klasse != Klasse::Projekt && a.projekt.is_some() {
                return Err(
                    "Projektgrenzen und historische Vergleichsklassen getrennt wählen.".into(),
                );
            }
            if !(0.0..=5000.).contains(&a.schuettung_kg_m2) || a.estrich == Estrich::Offen {
                return Err("Estrich und tatsächliche Schüttungsmasse angeben.".into());
            }
            if a.klasse != Klasse::III {
                let p = a.werte().ok_or("Österreichische Grenzwerte fehlen.")?;
                if matches!(a.klasse, Klasse::I | Klasse::II) && a.person_n != 700. {
                    return Err("Für den Fachvergleich mit 700 N rechnen. Abweichende Anregungen unter belegten Projektwerten eingeben.".into());
                }
                if !(1.0..=40.).contains(&p.min_hz)
                    || !(p.min_hz..=40.).contains(&p.grenze_hz)
                    || !pos(p.w_mm_kn)
                    || !pos(p.a_rms_m_s2)
                    || !(0.001..=5.).contains(&p.alpha_exponent)
                    || !(1.0..=5000.).contains(&a.person_n)
                {
                    return Err("Frequenzgrenzen, Punktnachgiebigkeit, Beschleunigung, Gewichtskraft und Exponent der Anregung belegen.".into());
                }
            }
        }
        _ => {
            return Err(
                "Nationale Angaben der Decke und Land im Modell stimmen nicht überein.".into(),
            )
        }
    }
    Ok(())
}

pub(super) fn bemessen(v: &Decke, z: &mut Ergebnis) -> R<()> {
    let ref_w = z.feld.as_ref().map_or(&z.fem, |a| &a.antwort);
    let modal = ref_w.frequenz_hz;
    let punkt = ref_w.punktlast_mm_kn.wert + v.lokal_mm_kn.unwrap_or(0.);
    let impuls = ref_w.impuls_m_ns2.wert;
    let summe = z
        .fem
        .moden
        .iter()
        .map(|u| u.effektive_masse_kg)
        .sum::<f64>();
    if summe > z.massen.gekoppelt_kg * (1. + EPS) {
        return Err("Beteiligte Modalmasse überschreitet die Gesamtmasse.".into());
    }
    if v.modell == Modell::System {
        z.offen("Die Punktlast- und Impulssuche erfasst die Knoten der gewählten Träger. Netzkonvergenz, Zwischenlagen, Schubverformungen der Stäbe und die Beschränkung auf vertikale Massen prüfen.");
        if z.balken.iter().any(|a| a.knoten.len() < 9) {
            z.offen("Weniger als acht Stabelemente entlang eines Trägers. Für die dynamische Beurteilung die Netzfeinheit erhöhen.");
        }
    } else {
        z.offen("Die ergänzende Deckenrechnung verändert die FEM-Verformungen der Einzelstäbe nicht. Die Anwendung des getrennten Querverbandsmodells und die Lagerausbildung prüfen.");
        if v.modell == Modell::Balkenfeld {
            z.offen("Die Masse der Querschichten ist auf die Balken verteilt. Eigene lokale Schwingformen des Belags bis 40 Hz und dynamische Nachgiebigkeit der Verbindungen gesondert beurteilen.");
        }
    }
    if v.lokal_mm_kn.is_none() {
        z.offen("Zusätzliche lokale Nachgiebigkeit von Oberfläche, Verbindungen und Belag ist offen. Die Punktlastprüfung umfasst nur die berechneten Anteile.");
    }
    if z.feld.as_ref().is_some_and(|q| q.balken_kg_m2.is_none()) {
        z.offen("Bei manueller Gewichtslast ohne Wichte ist die Aufteilung zwischen Balken und Querlagen gesondert nachzuweisen.");
    }
    if let Some(q) = &z.feld {
        if q.toleranz_punkt_mm_kn > 0.02 * q.antwort.punktlast_mm_kn.wert {
            z.offen("Die obere Schranke der Punktsuche liegt mehr als zwei Prozent über der unteren. Für eine genauere Aussage das Feldmodell verfeinern.");
        }
    }
    if let Some(d) = &v.de {
        let b = b_wert(d.a_mm_kn)?;
        let mut f = modal;
        let mut v_ec = None;
        let mut n40 = None;
        if let Some(q) = &z.feld {
            f = f.min(q.frequenz_ohne_schub_hz);
            if q.ei_quer_nm > 0. && f > 8. && f <= 40. {
                let anzahl =
                    (((40. / f).powi(2) - 1.) * (q.breite_m / q.laenge_m).powi(4) * q.ei_laengs_nm
                        / q.ei_quer_nm)
                        .powf(0.25);
                let wert =
                    4. * (0.4 + 0.6 * anzahl) / (q.masse_kg_m2 * q.breite_m * q.laenge_m + 200.);
                n40 = Some(anzahl);
                v_ec = Some(wert);
            }
        }
        let v_bem = v_ec.map_or(impuls, |x| x.max(impuls));
        let grenze = b.powf(f * v.daempfung - 1.);
        z.bemessung = json!({"verfahren":"DIN EN 1995-1-1 Abschnitt 7.3.3","f_modell_Hz":modal,"f_Bemessung_Hz":f,
            "a_mm_kN":d.a_mm_kn,"b":b,"zeta":v.daempfung,"w_1kN_mm":punkt,"n40_Gl_7_7":n40,"v_Gl_7_6":v_ec,
            "v_modal":impuls,"v_Bemessung":v_bem,"v_Grenze":(f>8.).then_some(grenze),"sonderpruefung":f<=8.});
        if f <= 8. {
            z.offen("7.3.3 (1) · Bei f1 ≤ 8 Hz ist eine besondere Schwingungsuntersuchung erforderlich. Die vereinfachten Komfortnachweise (7.3) und (7.4) werden nicht als Entscheidung verwendet.");
        } else {
            z.wert(
                "Punktlast 1 kN",
                "7.3.3 (7.3) und Bild 7.2",
                punkt,
                d.a_mm_kn,
                "mm/kN",
                false,
            )?;
            if f > 40. {
                z.offen("Grundfrequenz über 40 Hz. In (7.7) ist der Radikand negativ. Kein rechnerischer Impulsnachweis mit dieser Näherung.");
            } else {
                z.wert(
                    "Einheitsimpuls 1 Ns",
                    "7.3.3 (7.4) · maximale Reaktion bis 40 Hz",
                    v_bem,
                    grenze,
                    "m/(Ns²)",
                    false,
                )?;
            }
        }
        if v.modell == Modell::Getrennt {
            z.offen("Keine wirksame Querbiegesteifigkeit. Direkte Balkenantwort ausgewertet. Das Ersatzverfahren des NCI zu 7.3.3 (NA.6) ist gesondert zu beurteilen.");
        }
        return Ok(());
    }
    let at = v.at.as_ref().ok_or("Österreichischer Ansatz fehlt.")?;
    z.offen(AT);
    if let Some(q) = &z.feld {
        let erfasst = at.schuettung_kg_m2 + q.deckschichten_kg_m2 + q.balken_kg_m2.unwrap_or(0.);
        if erfasst > q.masse_kg_m2 + EPS || q.balken_kg_m2.is_none() && erfasst >= q.masse_kg_m2 {
            return Err("Masse von Schüttung, mitwirkenden Schichten und Balken widerspricht der Gewichtsangabe. Die ständigen Lasten und Doppelzählungen prüfen.".into());
        }
    }
    if at.klasse == Klasse::III {
        z.offen("Klasse III · Die Vereinbarung ohne Schwingungsanforderung gesondert begründen. Es werden keine Komfortgrenzen angesetzt.");
        z.bemessung =
            json!({"klasse":at.klasse,"f_modell_Hz":modal,"w_1kN_mm":punkt,"v_modal":impuls});
        return Ok(());
    }
    let gr = at.werte().ok_or("Projektgrenzen für Österreich fehlen.")?;
    let historisch = matches!(at.klasse, Klasse::I | Klasse::II);
    let regel = if historisch {
        "IHBV 2017, Tabellen IV.4–7 und IHBV-Beispielsammlung 2022, III.2 · Fachvergleich"
    } else {
        "Belegter österreichischer Projektansatz"
    };
    if historisch {
        let schwer = at.schuettung_kg_m2 >= 60.;
        let passend = at.schwimmend
            && match at.klasse {
                Klasse::I => at.estrich == Estrich::Nass && schwer,
                Klasse::II => {
                    at.estrich == Estrich::Nass || at.estrich == Estrich::Trocken && schwer
                }
                _ => false,
            };
        if !passend {
            z.offen("IHBV Tabelle IV.4 · Aufbau außerhalb der vereinfachten Anforderungen für Holzbalkendecken. Konstruktiver Sondernachweis erforderlich.")
        }
    }
    let mut f = modal;
    let mut fb = None;
    let mut bf = None;
    let mut modalmasse = None;
    let mut w_ref = None;
    if let Some(q) = &z.feld {
        let ratio = q.ei_quer_nm / q.ei_laengs_nm;
        let f_at = q.frequenz_ohne_schub_hz
            * if ratio >= 0.05 {
                (1. + (q.laenge_m / q.breite_m).powi(4) * ratio).sqrt()
            } else {
                1.
            };
        f = f.min(f_at);
        fb = Some(f_at);
        let breite = if ratio > 0. {
            (q.laenge_m / 1.1 * ratio.powf(0.25)).min(q.breite_m)
        } else {
            q.abstand_m
        };
        // Bei sehr geringer Quersteifigkeit wird kein günstigerer Ansatz
        // als die Balkenbreite des zugeordneten Streifens vorausgesetzt.
        bf = Some(breite);
        w_ref = Some(1e6 * q.laenge_m.powi(3) / (48. * q.ei_laengs_nm * breite));
        if ratio > 0. {
            modalmasse = Some(q.masse_kg_m2 * q.laenge_m * breite * 0.5)
        }
        if ratio > 0. && ratio < 0.05 {
            z.offen("EI quer / EI längs < 0,05. Für den Frequenzvergleich wird keine Erhöhung aus Querbiegung genutzt. Die Querverteilung unter Punktlast ist gesondert zu begründen.")
        }
    }
    let w_bem = w_ref.map_or(punkt, |w| w.max(punkt));
    z.wert("Punktlast 1 kN", regel, w_bem, gr.w_mm_kn, "mm/kN", false)?;
    z.wert("Mindestfrequenz", regel, f, gr.min_hz, "Hz", true)?;
    let alpha = (-gr.alpha_exponent * f).exp();
    let zusatz = f >= gr.min_hz && f <= gr.grenze_hz;
    let rms = if zusatz {
        modalmasse.map(|m| 0.4 * alpha * at.person_n / (2. * v.daempfung * m))
    } else {
        None
    };
    // IHBV 2022, III.2, setzt für denselben Vergleich einen kleineren
    // Exponenten an als proHolz 2013, Gl. (6.23). Bei f > 0 ergibt 0,40
    // stets die größere Beschleunigung. Projektwerte bleiben davon getrennt.
    let proholz = if historisch && zusatz {
        modalmasse.map(|m| 0.4 * (-0.47 * f).exp() * at.person_n / (2. * v.daempfung * m))
    } else {
        None
    };
    let ihbv = if historisch { rms } else { None };
    if f < gr.min_hz {
        z.offen("Unterhalb der Mindestfrequenz ist der vereinfachte Beschleunigungsansatz nicht anwendbar.");
    } else if zusatz {
        if let Some(wert) = rms {
            z.wert(
                "Schwingbeschleunigung",
                regel,
                wert,
                gr.a_rms_m_s2,
                "m/s²",
                false,
            )?;
            z.offen("Die RMS-Näherung setzt die Eignung des Aufbaus, eine gesicherte mitwirkende Breite und insbesondere bei leichten Decken einen projektspezifischen Anwendbarkeitsnachweis voraus.");
        } else {
            z.offen("Frequenz im Zwischenbereich. Ohne nachgewiesene wirksame Querbreite ist eine eigene Beschleunigungsuntersuchung erforderlich.");
        }
    }
    z.bemessung = json!({"klasse":at.klasse,"regel":regel,"grenzen":gr,"f_modell_Hz":modal,"frequenzvergleich_Hz":fb,
        "f_Bemessung_Hz":f,"bF_m":bf,"M_modal_kg":modalmasse,"w_1kN_mm":punkt,"w_vergleich_mm":w_ref,
        "w_Bemessung_mm":w_bem,"zeta":v.daempfung,"alpha":alpha,"person_N":at.person_n,"a_rms_m_s2":rms,
        "a_IHBV_2022_m_s2":ihbv,"a_proHolz_2013_m_s2":proholz,
        "beschleunigung_erforderlich":zusatz,"v_modal_ohne_DE_Grenze":impuls});
    Ok(())
}
