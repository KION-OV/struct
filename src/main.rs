//! Eigenständiger Einstieg. Kein lokaler PLAN-Checkout und kein Server erforderlich.
mod agent;
mod aluminium;
mod anschluss;
mod ansicht;
mod anzeige;
mod app;
mod arbeit;
mod auswertung;
mod baugrund;
mod betonbrand;
mod betontraeger;
mod kaltprofil;
// Geometrie und Lastbilder werden mitgebaut. Die Übergabe in das Lastmodell
// ist noch unvollständig und bleibt getrennt vom produktiven Solver.
mod bauwerkslauf;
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
mod polster;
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
mod lastmanager;
mod lastmodelle;
mod mauerwerk;
mod module;
mod nachweise;
mod nachweisplan;
mod netzpruefung;
mod norm;
mod pfahlgruppe;
mod plan;
mod planauftrag;
mod planpunkt;
mod polygon;
mod profil;
mod pruefbericht;
mod querweg;
mod raum;
mod referenz;
mod schalenexport;
mod schnitt;
mod sohllinie;
mod stabschnitt;
mod stabwerk;
mod stahlanschluss;
mod stahlbau;
mod stahlbrand;
mod streckenlast;
mod stuetzenfuss;
mod stuetzwand;
mod system;
mod tragweg;
mod verbund;
mod vorspannung;

use eframe::egui;
use std::{path::PathBuf, sync::atomic::AtomicBool};
// Im Explorer entsteht bei einem Konsolenprogramm ein zusätzliches Fenster.
// Nur die allein benutzte eigene Konsole lösen. Die CLI behält ihre Ausgaben,
// den Prozessstatus, die Umleitung und das normale Warten der aufrufenden Shell.
#[cfg(windows)]
fn eigene_fensterkonsole() -> bool {
    use std::io::IsTerminal;
    if !std::io::stdout().is_terminal()
        || !std::io::stderr().is_terminal()
        || std::env::args_os().skip(1).any(|a| {
            matches!(
                a.to_str(),
                Some(
                    "--check"
                        | "--fem"
                        | "--help"
                        | "-h"
                        | "--capture"
                        | "--modellbild"
                        | "--rechnen"
                        | "--vorschlag"
                        | "--pruefbericht"
                        | "--rechendaten"
                        | "--pruefmappe"
                        | "--mappe-pruefen"
                )
            )
        })
    {
        return false;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetConsoleProcessList(ids: *mut u32, n: u32) -> u32;
        fn FreeConsole() -> i32;
    }
    let mut id = 0u32;
    // SAFETY: gültiger Schreibpuffer für genau eine Prozesskennung (DWORD).
    // Bei mehr als einem Prozess wird der Pufferinhalt nicht ausgewertet.
    unsafe {
        GetConsoleProcessList(&mut id, 1) == 1 && id == std::process::id() && FreeConsole() != 0
    }
}
fn main() -> Result<(), String> {
    #[cfg(windows)]
    let fenster = eigene_fensterkonsole();
    let status = starten();
    #[cfg(windows)]
    if fenster {
        if let Err(e) = &status {
            rfd::MessageDialog::new()
                .set_title("KIONOV.struct · Start nicht möglich")
                .set_description(e)
                .set_level(rfd::MessageLevel::Error)
                .show();
        }
    }
    status
}

fn starten() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--mappe-pruefen")) {
        args.next();
        let ordner = PathBuf::from(args.next().ok_or("Ordner der Prüfmappe fehlt.")?);
        if args.next().is_some() {
            return Err("Genau eine lokale Prüfmappe angeben.".into());
        }
        println!("{}", pruefbericht::mappe::pruefen(&ordner)?);
        return Ok(());
    }
    let mut mappe = None;
    let mut pfad = None;
    let mut beispiel = false;
    let mut ausgabe = None;
    let mut entwurf = None;
    let mut pruefbericht = None;
    let mut rechendaten = None;
    let mut laden = None;
    let mut pruefen = false;
    let mut grat = false;
    let mut plan_3d = false;
    let mut cpu = false;
    let mut szene = None;
    let mut raumkarte = false;
    let mut huelle = None;
    let mut gruppe = None;
    let mut ansicht = None;
    let mut rebar = None;
    let mut bewehrung = None;
    let mut holzwerk = None;
    let mut bereich = None;
    let mut schnitt = None;
    let mut fall = None;
    let mut netz = None;
    let mut bild = None;
    let mut modellbild = false;
    let mut abstand = None;
    let mut isolieren = None;
    let mut anschlussraum = None;
    let mut size = [1440., 900.];
    while let Some(a) = args.next() {
        match a.to_str() {
            Some("--entwurf") => {
                if laden.is_some() {
                    return Err("Nur einen Entwurf öffnen.".into());
                }
                laden = Some(PathBuf::from(args.next().ok_or("Fachentwurf fehlt")?));
            }
            Some("--rechendaten") if rechendaten.is_none() => {
                rechendaten = Some(PathBuf::from(
                    args.next().ok_or("Dateiname mit .json fehlt.")?,
                ));
            }
            Some("--pruefbericht") if pruefbericht.is_none() => {
                pruefbericht = Some(PathBuf::from(
                    args.next().ok_or("Dateiname mit .html fehlt.")?,
                ));
            }
            Some("--pruefmappe") if mappe.is_none() => {
                mappe = Some(PathBuf::from(
                    args.next().ok_or("Neuer Ordner für die Prüfmappe fehlt.")?,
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
            Some("--plan-3d") => plan_3d = true,
            Some("--cpu") => cpu = true,
            Some("--ansicht") if ansicht.is_none() => {
                ansicht = Some(
                    args.next()
                        .and_then(|v| v.into_string().ok())
                        .filter(|v| !v.trim().is_empty())
                        .ok_or("Name der gespeicherten 3D-Ansicht fehlt")?,
                );
            }
            Some("--anschlussraum") if anschlussraum.is_none() => {
                anschlussraum = Some(
                    args.next()
                        .and_then(|v| v.into_string().ok())
                        .filter(|v| !v.trim().is_empty())
                        .ok_or("Name des Anschlussraums fehlt.")?,
                );
            }
            Some("--isolieren") if isolieren.is_none() => {
                isolieren = Some(
                    args.next()
                        .and_then(|v| v.into_string().ok())
                        .filter(|v| !v.trim().is_empty())
                        .ok_or("Vollständige Bauteilkennung fehlt.")?,
                );
            }
            Some("--abstand") if abstand.is_none() => {
                abstand = Some(
                    args.next()
                        .and_then(|v| v.to_str()?.parse::<f64>().ok())
                        .filter(|v| (0.0..=10.).contains(v))
                        .ok_or("Zusätzlichen Geschossabstand zwischen 0 und 10 m eingeben.")?,
                );
            }
            Some("--schnitt") if schnitt.is_none() => {
                schnitt = Some(
                    args.next()
                        .and_then(|v| v.into_string().ok())
                        .ok_or("Schnittebene fehlt")?,
                )
            }
            Some("--huelle") if huelle.is_none() => {
                huelle = Some(
                    args.next()
                        .and_then(|v| v.into_string().ok())
                        .ok_or("Hüllenart fehlt")?,
                );
            }
            Some("--gruppe") if gruppe.is_none() => {
                gruppe = Some(
                    args.next()
                        .and_then(|v| v.into_string().ok())
                        .ok_or("Fallgruppe fehlt")?,
                );
            }
            Some("--fall") if fall.is_none() => {
                fall = Some(
                    args.next()
                        .and_then(|v| v.into_string().ok())
                        .ok_or("Lastfallname fehlt")?,
                )
            }
            Some("--bereich") if bereich.is_none() => {
                bereich = Some(module::seite(
                    args.next()
                        .as_deref()
                        .and_then(|s| s.to_str())
                        .ok_or("Bereich angeben.")?,
                )?)
            }
            Some("--bewehrung") if bewehrung.is_none() => {
                bewehrung = Some(PathBuf::from(args.next().ok_or("Bewehrungsentwurf fehlt")?))
            }
            Some("--holzwerk") if holzwerk.is_none() => {
                holzwerk = Some(PathBuf::from(args.next().ok_or("Werkentwurf fehlt")?))
            }
            Some("--rebar") if rebar.is_none() => {
                rebar = Some(PathBuf::from(args.next().ok_or("Bewehrungsplan fehlt")?))
            }
            Some("--3d") if szene.is_none() => {
                szene = Some(match args.next().as_deref().and_then(|v| v.to_str()) {
                    Some("bauteile") => raum::Modus::Koerper,
                    Some("achsen") => raum::Modus::Achsen,
                    Some("lasten") => raum::Modus::Last,
                    Some("raeume" | "räume") => {
                        raumkarte = true;
                        raum::Modus::Last
                    }
                    Some("bewehrung") => raum::Modus::Bewehrung,
                    Some("holzbau") => raum::Modus::Detail(raum::Fach::Holz),
                    Some("stahlbau") => raum::Modus::Detail(raum::Fach::Stahl),
                    Some("geotechnik") => raum::Modus::Detail(raum::Fach::Grund),
                    Some("montage") => raum::Modus::Detail(raum::Fach::Montage),
                    Some("pruefkarte") => raum::Modus::Karte,
                    Some("netz") => raum::Modus::Netz,
                    Some("knoten") => raum::Modus::Knoten,
                    Some("reaktion") => raum::Modus::Reaktion,
                    Some("sohldruck") => raum::Modus::Sohldruck,
                    Some("setzung") => raum::Modus::Setzung,
                    Some(name) => raum::Modus::komponente(name)
                        .ok_or("Unbekannte 3D-Ansicht. Siehe --help.")?,
                    None => return Err("3D-Ansicht ergänzen".into()),
                });
            }
            Some("--fem") => {
                netz = Some(
                    args.next()
                        .and_then(|n| n.to_str()?.parse::<usize>().ok())
                        .ok_or("Netzstufe 2, 4 oder 6 ergänzen.")?,
                )
            }
            Some(opt @ ("--capture" | "--modellbild")) if bild.is_none() => {
                let path = PathBuf::from(args.next().ok_or("Dateiname für das PNG fehlt.")?);
                modellbild = opt == "--modellbild";
                if path.exists()
                    || modellbild
                        && !path
                            .extension()
                            .is_some_and(|x| x.eq_ignore_ascii_case("png"))
                {
                    return Err("Für das Bild einen neuen PNG-Dateinamen wählen.".into());
                }
                bild = Some(path);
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
                println!("{} [Projekt.kplan] [--beispiel] [--check] [--plan-3d] [--entwurf Entwurf.json] [--rechnen Entwurf.json [--pruefbericht Bericht.html] [--rechendaten Lauf.json] [--pruefmappe NeuerOrdner]] [--mappe-pruefen Ordner] [--vorschlag Entwurf.json] [--fem 2|4|6] [--grat] [--cpu] [--ansicht Name] [--bereich tragwerk|lastmanager|fem|ergebnisse|messfelder|nachweisplan|setzungslinien|erdbeben|massivbau|bewehrung|holzbau|holzwerk|stahlbau|geotechnik|ausfuehrung|dokumentation] [--bewehrung Bewehrung.json] [--holzwerk Werk.json] [--rebar Plan.json] [--3d bauteile|achsen|lasten|raeume|bewehrung|holzbau|stahlbau|geotechnik|montage|pruefkarte|netz|winkel|formzahl|kurzkante|langkante|dreieck|stablaenge|knoten|u|ux|uy|uz|rx|ry|rz|n|vy|vz|mt|my|mz|nx|ny|nxy|mxp|myp|mxy|qx|qy|mhaupt|qabs|qeck|qdelta|udelta|qgleich|qrest|qrestmax|mrand|qgleichx|qgleichy|reaktion|sohldruck|setzung] [--fall Name | --huelle min|max|betrag [--gruppe Name]] [--schnitt Z=2.5 | --abstand 1.5 | --isolieren Bauteilkennung | --anschlussraum Name] [--size 1440x900] [--capture Fenster.png | --modellbild Modell.png]",profil::NAME);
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
    if let Some(path) = &laden {
        if let Some(id) = module::fremd(path)? {
            let ziel = if id == module::BEWEHRUNG {
                &mut bewehrung
            } else {
                &mut holzwerk
            };
            if ziel.is_some() {
                return Err("Pro Bereich nur einen Entwurf angeben.".into());
            }
            *ziel = laden.take();
        }
    }
    if (bewehrung.is_some() || holzwerk.is_some() || bereich.is_some())
        && (beispiel
            || pruefen
            || netz.is_some()
            || ausgabe.is_some()
            || entwurf.is_some()
            || ansicht.is_some()
            || rebar.is_some())
    {
        return Err("Fachbereich und Fachentwürfe getrennt von P27, Rechenaufträgen, gespeicherten Ansichten und externen Vorschauplänen öffnen.".into());
    }
    if anschlussraum.is_some()
        && (laden.is_none()
            || abstand.is_some()
            || isolieren.is_some()
            || schnitt.is_some()
            || huelle.is_some()
            || ansicht.is_some()
            || !matches!(
                szene,
                Some(raum::Modus::Netz | raum::Modus::Schale(_) | raum::Modus::U(_))
            ))
    {
        return Err("--anschlussraum benötigt --entwurf und eine 3D-Ansicht für Netz, Schalen oder Wege. Getrennt von Hüllkurve, Einzelteil und anderen Schnitten öffnen.".into());
    }
    if isolieren.is_some()
        && (laden.is_none()
            || abstand.is_some()
            || schnitt.is_some()
            || !matches!(
                szene,
                Some(
                    raum::Modus::Schale(_)
                        | raum::Modus::Stab(_)
                        | raum::Modus::U(_)
                        | raum::Modus::Drehung(_)
                )
            ))
    {
        return Err("--isolieren erfordert --entwurf, --3d mit Schnittgrößen oder Verschiebungen und eine vollständige Kennung. Separat von Schnittbox und Geschossabstand aufrufen.".into());
    }
    if abstand.is_some()
        && (schnitt.is_some()
            || ansicht.is_some()
            || rebar.is_none()
                && !matches!(
                    szene,
                    Some(
                        raum::Modus::Koerper
                            | raum::Modus::Achsen
                            | raum::Modus::Last
                            | raum::Modus::Karte
                            | raum::Modus::Bewehrung
                    )
                ))
    {
        return Err("--abstand ist für Bauteile, Achsen, Lasten, Prüfkarte oder Bewehrung ohne Schnitt möglich.".into());
    }
    if raumkarte && fall.is_some() {
        return Err(
            "Die Raumkarte ist unabhängig vom Lastfall. Für einen Lastfall --3d lasten wählen."
                .into(),
        );
    }
    if modellbild && szene.is_none() && ansicht.is_none() && rebar.is_none() {
        return Err("--modellbild braucht --3d, --ansicht oder --rebar.".into());
    }
    if ansicht.is_some()
        && (laden.is_none()
            || szene.is_some()
            || rebar.is_some()
            || fall.is_some()
            || schnitt.is_some())
    {
        return Err("--ansicht setzt --entwurf voraus und enthält die Einstellungen für --3d, --fall, --rebar und --schnitt.".into());
    }
    if schnitt.is_some() && szene.is_none() && rebar.is_none() {
        return Err("--schnitt benötigt --3d oder --rebar".into());
    }
    if gruppe.is_some() && huelle.is_none() {
        return Err("--gruppe erfordert --huelle".into());
    }
    if huelle.is_some() && (!szene.is_some_and(|v| v.result()) || fall.is_some()) {
        return Err("--huelle erfordert eine 3D-Ergebnisgröße ohne --fall.".into());
    }
    if fall.is_some() && szene.is_none() {
        return Err("--fall benötigt --3d".into());
    }
    if szene.is_some_and(|m| {
        m.result()
            || matches!(
                m,
                raum::Modus::Netz
                    | raum::Modus::Qualitaet(_)
                    | raum::Modus::Knoten
                    | raum::Modus::Karte
            )
    }) && laden.is_none()
    {
        return Err("Für FE-Ansichten den Fachentwurf mit --entwurf angeben.".into());
    }
    if rebar.is_some()
        && (laden.is_none() || pfad.is_none() || szene.is_some_and(|m| m != raum::Modus::Bewehrung))
    {
        return Err(
            "--rebar benötigt das zugehörige PLAN-Modell und --entwurf, optional --3d bewehrung."
                .into(),
        );
    }
    if szene.is_some()
        && (pruefen || beispiel || ausgabe.is_some() || entwurf.is_some() || netz.is_some())
    {
        return Err("--3d öffnet ein Tragwerk zur Bearbeitung. Bitte getrennt von P27 und Rechenaufträgen starten.".into());
    }
    if laden.is_some()
        && (beispiel || pruefen || netz.is_some() || ausgabe.is_some() || entwurf.is_some())
    {
        return Err("--entwurf öffnet den Fachentwurf zur Bearbeitung. Bitte getrennt von Rechen- und Prüfaufträgen starten.".into());
    }
    if (pruefbericht.is_some() || rechendaten.is_some() || mappe.is_some()) && entwurf.is_none() {
        return Err(
            "--pruefbericht, --pruefmappe und --rechendaten setzen --rechnen mit einem Fachentwurf voraus."
                .into(),
        );
    }
    if plan_3d
        && (entwurf.is_some()
            || netz.is_some()
            || ausgabe.is_some()
            || szene.is_some()
            || bereich.is_some()
            || ansicht.is_some()
            || rebar.is_some()
            || bewehrung.is_some()
            || holzwerk.is_some()
            || modellbild)
    {
        return Err("--plan-3d zeigt die PLAN-Quelle. Bitte getrennt von Fachansicht und Rechenaufträgen aufrufen.".into());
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
        for (ziel, typ) in [
            (pruefbericht.as_ref(), "html"),
            (rechendaten.as_ref(), "json"),
        ] {
            if let Some(path) = ziel {
                if path.exists()
                    || !path
                        .extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case(typ))
                {
                    return Err(format!(
                        "Neuen Dateinamen mit .{typ} wählen · {}",
                        path.display()
                    ));
                }
            }
        }
        if mappe.as_ref().is_some_and(|x| x.exists()) {
            return Err("Für die Prüfmappe einen neuen Ordner angeben.".into());
        }
        let bericht = arbeit::erneut(&p, &s)?;
        if let Some(q) = &mappe {
            pruefbericht::mappe::schreiben(q, &bericht, &p)?;
            println!("Prüfmappe gespeichert und gegengelesen · {}", q.display());
        }
        if let Some(dest) = &rechendaten {
            p.aktuell()?;
            arbeit::rechendaten(dest, &bericht)?;
            println!("Rechendaten gespeichert · {}", dest.display());
        }
        if let Some(dest) = pruefbericht {
            p.aktuell()?;
            pruefbericht::speichern(&dest, &bericht)?;
            println!("Rechenbericht gespeichert · {}", dest.display());
        } else if rechendaten.is_none() && mappe.is_none() {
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
    if plan_3d {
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
            eframe::icon_data::from_png_bytes(include_bytes!("../assets/KIONOV.struct.png"))
                .map_err(|e| e.to_string())?,
        );
    if capture {
        viewport = viewport
            .with_min_inner_size([1., 1.])
            .with_active(false)
            .with_position([-8192., 0.])
            .with_taskbar(false)
            .with_decorations(false)
    }
    let config = eframe::NativeOptions {
        renderer: if cpu {
            eframe::Renderer::Glow
        } else {
            eframe::Renderer::Wgpu
        },
        depth_buffer: if cpu { 0 } else { 32 },
        viewport,
        persist_window: false,
        ..Default::default()
    };
    let bildfehler = std::sync::Arc::new(std::sync::Mutex::new(None::<String>));
    let meldung = bildfehler.clone();
    let result = ansicht3d::nativ::starten(
        profil::NAME,
        config,
        cpu,
        Box::new(move |cc| {
            if capture {
                cc.egui_ctx.set_pixels_per_point(1.)
            }
            let mut app = app::App::neu(&cc.egui_ctx, quelle, grat, bild);
            if capture {
                app.bildauftrag(modellbild, size, meldung);
            }
            if let Some(s) = stand {
                app.wiederherstellen(s);
            }
            if let Some(path) = bewehrung {
                app.fach_laden(module::BEWEHRUNG, &path)?
            }
            if let Some(path) = holzwerk {
                app.fach_laden(module::WERK, &path)?
            }
            if let Some(id) = bereich {
                app.bereich_starten(id)
            }
            if let Some(name) = ansicht {
                app.gemerkte_ansicht(&name)?;
            }
            if let Some(modus) = szene {
                if raumkarte {
                    app.raeume_3d(bereich == Some(2) && !modellbild)?;
                } else {
                    app.ansicht_3d(modus, fall.as_deref())?;
                }
                if let Some(h) = huelle {
                    app.huellenstart(&h, gruppe)?;
                }
                if bereich == Some(38) && modus.result() && !modellbild {
                    app.feldstart();
                }
                if let Some(id @ (39 | 40)) =
                    bereich.filter(|&id| modus == raum::Modus::Karte || id == 40 && modus.boden())
                {
                    app.nachweisstart(id, !modellbild);
                }
                if let Some(id) = isolieren {
                    app.allein_zeigen(&id)?;
                }
                if let Some(name) = anschlussraum {
                    app.anschlussraum_start(&name)?;
                }
            }
            if let Some(path) = rebar {
                app.rebarplan(&path)?;
            }
            if let Some(gap) = abstand {
                app.geschossabstand(gap)?;
            }
            if let Some(h) = schnitt {
                app.schnitt_3d(&h)?;
            }
            if plan_3d {
                app.plan_3d();
            }
            Ok(Box::new(app))
        }),
    );
    if let Some(e) = bildfehler.lock().unwrap().take() {
        return Err(e);
    }
    result.map_err(|e| e.to_string())
}
