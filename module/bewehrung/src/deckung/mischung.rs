//! Zusätzlicher Rechenweg für den ausdrücklich gewählten Ausgabestand.
//! Ohne Anrechnung von Zusatzstoffen. Strengere Projektvorgaben bleiben bindend.
use super::{kern::Lauf, *};

pub(super) fn grenzen(v: &Eingabe, x: &str, a: &Anforderung, l: &mut Lauf<'_>) -> R<Anforderung> {
    let mut g = a.clone();
    if !v.din_f {
        if a.xm2_behandlung {
            return Err(format!(
                "{x} · XM2-Variante aus DIN 1045-2:2008-08 ohne passenden Ausgabestand."
            ));
        }
        if a.wz_max.is_none() || a.zement_min.is_none() {
            if a.abweichend && belegt(&a.quelle) {
                l.zeile(format!("{x} · Fehlende Grenzwerte nach gesondertem Nachweis beurteilt. Kein rechnerischer Vergleich dieser Werte."));
            } else {
                l.offen(format!("{x} · w/z-Grenze und Mindestzement eintragen oder die abweichende Betonspezifikation mit Nachweis dokumentieren."));
            }
        }
        return Ok(g);
    }
    if a.xm2_behandlung && x != "XM2" {
        return Err(format!(
            "{x} · Oberflächenvariante ist nur für XM2 zulässig."
        ));
    }
    if x == "X0" {
        l.offen("X0 nach F.2.1, Fußnote a, gilt für unbewehrten Beton. Für bewehrtes X0 die maßgebende Betonspezifikation getrennt nachweisen.");
        return Ok(g);
    }
    let frost = matches!(x, "XF2" | "XF3");
    let pflicht_lp = frost && v.luftporen
        || x == "XF4" && v.xf4 == Frost::Regel
        || v.luftporen
            && (a.abzug && beton::chlorid(x)
                || a.niedrigere_klasse && (beton::erlaubt_lp(x) || x.starts_with("XM")));
    if pflicht_lp {
        let min = match v.dg_mm {
            8.0 => Some(5.5),
            16.0 => Some(4.5),
            32.0 => Some(4.0),
            63.0 => Some(3.5),
            _ => None,
        };
        if let Some(min) = min {
            g.luft_min = Some(g.luft_min.unwrap_or_default().max(min));
            if let Some(ist) = v.luft_einzel {
                l.grenze(
                    &format!("{x}, ungünstigster LP-Einzelwert in %"),
                    Some(ist),
                    Some(min - 0.5),
                    true,
                );
                l.zeile(format!(
                    "{x} · LP-Einzelwert {} %, Mindestwert {} %.",
                    mm(ist),
                    mm(min - 0.5)
                ));
            }
        } else {
            l.offen(format!("{x} · Größtkorn nicht in F.2.2, Fußnote f. Keine Interpolation des Mindestluftgehalts."));
        }
    }
    let lp = v.luftporen && v.luft.zip(g.luft_min).is_some_and(|(ist, min)| ist >= min);
    let (wz, zement): (f64, f64) = match x {
        "XC1" | "XC2" => (0.75, 240.0),
        "XC3" => (0.65, 260.0),
        "XC4" | "XF1" | "XA1" => (0.60, 280.0),
        "XD1" | "XS1" | "XM1" => (0.55, 300.0),
        "XD2" | "XS2" | "XA2" => (0.50, 320.0),
        "XD3" | "XS3" | "XA3" | "XM3" => (0.45, 320.0),
        "XF2" | "XF3" if lp => (0.55, 300.0),
        "XF2" | "XF3" => (0.50, 320.0),
        "XF4" if v.xf4 == Frost::Raeumer => (0.35, 360.0),
        "XF4" if v.xf4 == Frost::Erdfeucht => (0.40, 320.0),
        "XF4" => (0.50, 320.0),
        "XM2" if a.xm2_behandlung => (0.55, 300.0),
        "XM2" => (0.45, 320.0),
        _ => return Err(format!("{x} · Keine Zuordnung in F.2.1/F.2.2.")),
    };
    let korn = match x {
        "XF1" => "F4",
        "XF2" => "MS25",
        "XF3" => "F2",
        "XF4" => "MS18",
        _ => "",
    };
    if !korn.is_empty() {
        l.zeile(format!(
            "{x} · Anforderung an Gesteinskörnung {korn}. Eignung im Mischungsnachweis belegen."
        ));
    }
    if x.starts_with("XM") {
        let detail = match x {
            "XM2" if a.xm2_behandlung => "Oberflächenbehandlung nachweisen.",
            "XM3" => "Hartstoffe nach DIN 1100 nachweisen.",
            _ => "Verschleißwiderstand der Mischung prüfen.",
        };
        l.zeile(format!("{x} · Gesteinskörnung nach EN 12620. {detail}"));
        if v.fck <= 50.0 {
            l.grenze(
                &format!("{x}, Höchstzementgehalt in kg/m³"),
                v.zement,
                Some(360.0),
                false,
            );
            l.zeile(format!("{x} · Zement höchstens 360 kg/m³."));
        }
    }
    let z = if v.abzug_dg63 && !(x == "XF4" && v.xf4 == Frost::Raeumer) {
        zement - 30.0
    } else {
        zement
    };
    g.wz_max = Some(g.wz_max.unwrap_or(wz).min(wz));
    g.zement_min = Some(g.zement_min.unwrap_or(z).max(z));
    l.zeile(format!(
        "{x} · DIN 1045-2:2008-08, {} · w/z ≤ {}, Zement ≥ {} kg/m³{}.",
        if beton::korrosion(x) {
            "F.2.1"
        } else {
            "F.2.2"
        },
        mm(wz),
        mm(z),
        if z < zement {
            " nach Minderung bei 63 mm"
        } else {
            ""
        }
    ));
    Ok(g)
}
