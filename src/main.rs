//! Eigenständiger Einstieg. Kein lokaler PLAN-Checkout und kein Server erforderlich.
mod aluminium;
mod anschluss;
mod ansicht;
mod anzeige;
mod app;
mod arbeit;
mod astra;
mod auswertung;
mod baugrund;
mod betonbrand;
mod betontraeger;
mod kaltprofil;
// Geometrie und Lastbilder werden mitgebaut. Die Übergabe in das Lastmodell
// ist noch unvollständig und bleibt getrennt vom produktiven Solver.
mod betonwand;
mod bettung;
mod bilanz;
mod blech;
mod brettsperrholz;
mod design;
mod druckglied;
mod einwirkung;
mod entwurf;
mod erdbeben;
#[allow(dead_code)]
mod gebaeudelasten;
mod linienlager;
mod stahlermuedung;
pub(crate) use erdbeben::bebenraum;
mod fach;
mod fem;
mod gebaeude;
mod gruendung;
mod holzanschluss;
mod holzbau;
mod holzbrand;
mod holzdecke;
mod holzdetails;
mod holztafel;
mod ideal;
mod knicklast;
mod kplan;
mod kurve;
mod last;
mod lastmodelle;
mod mauerwerk;
mod nachweise;
mod netzpruefung;
mod norm;
mod pfahlgruppe;
mod plan;
mod planauftrag;
mod planpunkt;
mod polygon;
mod profil;
mod pruefbericht;
mod schalenexport;
mod schnitt;
mod stabschnitt;
mod stabwerk;
mod stahlanschluss;
mod stahlbau;
mod stahlbrand;
mod streckenlast;
mod stuetzenfuss;
mod stuetzwand;
mod system;
mod verbund;
mod vorspannung;

use eframe::egui;
use std::{path::PathBuf, sync::atomic::AtomicBool};
fn main() -> Result<(), String> {
    let mut raum = false;
    let mut args = std::env::args_os().skip(1);
    let mut pfad = None;
    let mut beispiel = false;
    let mut ausgabe = None;
    let mut entwurf = None;
    let mut pruefbericht = None;
    let mut laden = None;
    let mut pruefen = false;
    let mut grat = false;
    let mut netz = None;
    let mut bild = None;
    let mut size = [1440., 900.];
    while let Some(a) = args.next() {
        match a.to_str() {
            Some("--entwurf") => {
                if laden.is_some() {
                    return Err("Nur einen Entwurf öffnen.".into());
                }
                laden = Some(PathBuf::from(args.next().ok_or("Fachentwurf fehlt")?));
            }
            Some("--pruefbericht") if pruefbericht.is_none() => {
                pruefbericht = Some(PathBuf::from(
                    args.next().ok_or("Dateiname mit .html fehlt.")?,
                ));
            }
            Some("--rechnen") if entwurf.is_none() => {
                entwurf = Some(PathBuf::from(args.next().ok_or("Fachentwurf fehlt")?))
            }
            Some("--vorschlag") => {
                ausgabe = Some(PathBuf::from(args.next().ok_or("Fachentwurf fehlt")?))
            }
            Some("--beispiel") => beispiel = true,
            Some("--check") => pruefen = true,
            Some("--grat") => grat = true,
            Some("--plan-3d") => raum = true,
            Some("--cpu") => {}
            Some("--fem") => {
                netz = Some(
                    args.next()
                        .and_then(|n| n.to_str()?.parse::<usize>().ok())
                        .ok_or("Netzstufe 2, 4 oder 6 ergänzen.")?,
                )
            }
            Some("--capture") => {
                bild = Some(PathBuf::from(
                    args.next().ok_or("Dateiname für Sichtprobe fehlt.")?,
                ))
            }
            Some("--size") => {
                let size_arg = args.next().ok_or("Fenstergröße fehlt.")?;
                let (w, h) = size_arg
                    .to_str()
                    .and_then(|s| s.split_once('x'))
                    .ok_or("Erwartet wird Breite x Höhe.")?;
                let w: u32 = w.parse().map_err(|_| "Breite ungültig.")?;
                let h: u32 = h.parse().map_err(|_| "Höhe ungültig.")?;
                if !(720..=4096).contains(&w) || !(620..=2400).contains(&h) {
                    return Err("Unterstützte Größe 720×620 bis 4096×2400.".into());
                }
                size = [w as f32, h as f32]
            }
            Some("--help" | "-h") => {
                println!("{} [Projekt.kplan] [--beispiel] [--check] [--entwurf Entwurf.json] [--rechnen Entwurf.json [--pruefbericht Bericht.html]] [--vorschlag Entwurf.json] [--fem 2|4|6] [--grat] [--size 1440x900] [--plan-3d] [--cpu] [--capture Ausgabe.png]",profil::NAME);
                return Ok(());
            }
            _ if pfad.is_none()
                && PathBuf::from(&a)
                    .extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case("kplan")) =>
            {
                pfad = Some(PathBuf::from(a))
            }
            _ => return Err("Unbekannter Parameter. --help zeigt die Optionen.".into()),
        }
    }
    if laden.is_some()
        && (beispiel || pruefen || netz.is_some() || ausgabe.is_some() || entwurf.is_some())
    {
        return Err("--entwurf öffnet den Fachentwurf zur Bearbeitung. Bitte getrennt von Rechen- und Prüfaufträgen starten.".into());
    }
    if pruefbericht.is_some() && entwurf.is_none() {
        return Err("--pruefbericht setzt --rechnen mit einem Fachentwurf voraus.".into());
    }
    if let Some(path) = entwurf {
        if netz.is_some() || ausgabe.is_some() || pruefen || bild.is_some() || beispiel {
            return Err(
                "--rechnen erwartet einen geprüften Fachentwurf und ggf. seine PLAN-Datei.".into(),
            );
        }
        let p = if let Some(datei) = pfad {
            plan::Plan::oeffnen(&datei, &AtomicBool::new(false))?
        } else {
            entwurf::lokal(&path)
                .ok_or("Bitte zugehörige .kplan mitgeben oder ein lokales Tragwerk öffnen")?
        };
        let s = entwurf::lesen(&path, &p)?;
        let bericht = arbeit::erneut(&p, &s)?;
        if let Some(dest) = pruefbericht {
            p.aktuell()?;
            pruefbericht::speichern(&dest, &bericht)?;
            println!("Rechenbericht gespeichert · {}", dest.display());
        } else {
            println!("{bericht}");
        }
        return Ok(());
    }
    if let Some(path) = ausgabe {
        if pfad.is_some() || netz.is_some() || pruefen || bild.is_some() {
            return Err("Vorschlag nur für einen lokalen P27-Entwurf.".into());
        }
        let p = plan::Plan::beispiel();
        let s = entwurf::lesen(&path, &p)?;
        println!("{}", s.fach.austausch(&p)?);
        return Ok(());
    }
    if let Some(n) = netz {
        if pfad.is_some() || pruefen {
            return Err("--fem berechnet ausschließlich den eingebetteten Testbau P27.".into());
        }
        fach::kommando(n, bild.is_some())?;
        if bild.is_none() {
            return Ok(());
        }
    }
    let quelle = if let Some(datei) = pfad {
        plan::Plan::oeffnen(&datei, &AtomicBool::new(false))?
    } else if let Some(path) = &laden {
        entwurf::lokal(path)
            .ok_or("Bitte die zugehörige .kplan mitgeben oder ein lokales Tragwerk öffnen.")?
    } else if beispiel || pruefen || netz.is_some() {
        plan::Plan::beispiel()
    } else {
        plan::Plan::neu()
    };
    if raum {
        let b = &quelle.bezug;
        let g = quelle.raummodell.abgleichen(
            &b.projekt_id,
            &quelle.raumkennung,
            &b.revision,
            &b.digest,
        )?;
        if pruefen {
            println!("{}", g.pruefbericht()?);
            return Ok(());
        }
    }
    if pruefen {
        let d = fach::Fach::default();
        if !d.gueltig() || !d.vorschlag().gueltig() {
            return Err("Fachbeispiel ungültig.".into());
        }
        println!(
            "{}",
            serde_json::json!({"balance":d.bilanz.daten(&quelle),"module":profil::ID,"plan":quelle.bezug,"levels":quelle.ebenen.len(),"objects":quelle.teile.len(),
            "summary":(!quelle.bezug.beispiel).then(||serde_json::json!({"columns":auswertung::SPALTEN,"levels":auswertung::gruppieren(&quelle)})),"hint":fach::pruefe(&quelle),"preview":quelle.bezug.beispiel.then(||d.empfehlung())})
        );
        return Ok(());
    }
    let stand = laden
        .map(|path| entwurf::lesen(&path, &quelle))
        .transpose()?;
    let capture = bild.is_some();
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size(size)
        .with_min_inner_size([720., 620.])
        .with_icon(
            eframe::icon_data::from_png_bytes(include_bytes!("../assets/KIONOV-128.png"))
                .map_err(|e| e.to_string())?,
        );
    if capture {
        viewport = viewport
            .with_active(false)
            .with_position([-8192., 0.])
            .with_taskbar(false)
            .with_decorations(false)
    }
    let config = eframe::NativeOptions {
        viewport,
        persist_window: false,
        ..Default::default()
    };
    ansicht3d::nativ::starten(
        profil::NAME,
        config,
        std::env::args_os().any(|a| a == "--cpu"),
        Box::new(move |cc| {
            if capture {
                cc.egui_ctx.set_pixels_per_point(1.)
            }
            let mut app = app::App::neu(&cc.egui_ctx, quelle, grat, bild);
            if let Some(s) = stand {
                app.wiederherstellen(s);
            }
            if raum {
                app.plan_3d();
            }
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| e.to_string())
}
