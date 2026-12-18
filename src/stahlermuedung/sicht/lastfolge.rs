//! Eingabe der Betriebszustände und Import einer begrenzten, unveränderten Reihenfolge.
use super::*;

fn lastfaelle(s: &System) -> Vec<String> {
    s.norm
        .as_ref()
        .map(|n| {
            n.aktionen
                .iter()
                .filter(|(_, a)| a.art == Art::Q)
                .map(|(k, _)| k.clone())
                .collect()
        })
        .unwrap_or_default()
}
fn neu(name: &str) -> Bild {
    Bild {
        name: name.into(),
        dynamik: 1.,
        anteile: BTreeMap::new(),
    }
}
fn phase() -> Phase {
    Phase {
        name: "Betrieb".into(),
        anzahl: 1,
        schritte: vec![neu("Ruhe"), neu("Belastet"), neu("Ruhe")],
    }
}
pub(super) fn anfang(s: &System) -> Programm {
    let mut p = Programm {
        folge: vec![phase()],
        anzahl: 1,
        ..Default::default()
    };
    if let Some(n) = &s.norm {
        p.land = n.country.clone();
        p.grundlage = if p.land == "DE" { last::DE } else { last::AT }.into()
    }
    p
}

pub(in crate::stahlermuedung) fn import(raw: &str, namen: &[String]) -> R<Vec<Phase>> {
    if raw.len() > 2_000_000 {
        return Err("Tabelle über 2 MB. Lastprogramm in kleinere Phasen aufteilen.".into());
    }
    let mut lines = raw
        .trim_start_matches('\u{feff}')
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty());
    let (_, kopf) = lines.next().ok_or("Tabelle mit Kopfzeile einfügen.")?;
    let trenn = if kopf.contains('\t') { '\t' } else { ';' };
    let header = kopf.split(trenn).map(str::trim).collect::<Vec<_>>();
    if header.len() < 5 || header[..4] != ["Phase", "Wiederholungen", "Schritt", "Dynamik"] {
        return Err(
            "Kopfzeile und mindestens einen veränderlichen Basisfall wie in der Vorlage angeben."
                .into(),
        );
    }
    if header[4..].iter().collect::<BTreeSet<_>>().len() != header.len() - 4
        || header[4..].iter().any(|k| !namen.iter().any(|n| n == k))
    {
        return Err(
            "Jede Lastspalte muss einem eindeutigen veränderlichen FEM-Basisfall entsprechen."
                .into(),
        );
    }
    let mut phasen: Vec<Phase> = vec![];
    for (i, line) in lines {
        let error = || {
            format!("Zeile {}. Phasenname, Wiederholungen, Schritt, Dynamik und die Lastfaktoren prüfen.",i+1)
        };
        let x = line.split(trenn).map(str::trim).collect::<Vec<_>>();
        if x.len() != header.len() || x[0].is_empty() || x[2].is_empty() || i > 4096 {
            return Err(error());
        }
        let anzahl = x[1].parse::<u64>().map_err(|_| error())?;
        let zahl = |s: &str| s.replace(',', ".").parse::<f64>().map_err(|_| error());
        let dynamik = zahl(x[3])?;
        if !(1..=1_000_000_000_000).contains(&anzahl) || !bereich(dynamik, 1., 100.) {
            return Err(error());
        }
        let mut anteile = BTreeMap::new();
        for (k, v) in header[4..].iter().zip(&x[4..]) {
            let f = zahl(v)?;
            if !bereich(f, 0., 1e4) {
                return Err(error());
            }
            if f > 0. {
                anteile.insert((*k).into(), f);
            }
        }
        if phasen.last().is_none_or(|f| f.name != x[0]) {
            phasen.push(Phase {
                name: x[0].into(),
                anzahl,
                schritte: vec![],
            });
        }
        let f = phasen.last_mut().ok_or_else(error)?;
        if anzahl != f.anzahl {
            return Err(format!(
                "Zeile {}. Innerhalb einer Phase dieselbe Wiederholungszahl verwenden.",
                i + 1
            ));
        }
        f.schritte.push(Bild {
            name: x[2].into(),
            dynamik,
            anteile,
        })
    }
    if phasen.is_empty() || phasen.len() > 128 {
        return Err("Eine bis 128 Phasen erforderlich.".into());
    }
    Ok(phasen)
}
fn reihe<T: Clone>(ui: &mut Ui, items: &mut Vec<T>, i: &mut usize, vorlage: T, titel: &str) {
    ui.horizontal_wrapped(|ui| {
        if ui.button(format!("+ {titel}")).clicked() {
            items.push(vorlage);
            *i = items.len() - 1
        }
        if items.is_empty() {
            *i = 0;
            return;
        }
        *i = (*i).min(items.len() - 1);
        if ui.small_button("Kopieren").clicked() {
            items.insert(*i + 1, items[*i].clone());
            *i += 1;
        }
        if *i > 0 && ui.small_button("Nach vorn").clicked() {
            items.swap(*i - 1, *i);
            *i -= 1
        }
        if *i + 1 < items.len() && ui.small_button("Nach hinten").clicked() {
            items.swap(*i, *i + 1);
            *i += 1
        }
        if ui.small_button(format!("{titel} löschen")).clicked() {
            items.remove(*i);
            *i = (*i).min(items.len().saturating_sub(1));
        }
    });
}

fn schritte(ui: &mut Ui, f: &mut Phase, namen: &[String], i: &mut usize) {
    text(ui, "Phase", &mut f.name);
    anzahl(ui, "Wiederholungen je Programm", &mut f.anzahl);
    *i = (*i).min(f.schritte.len().saturating_sub(1));
    let nr = f.schritte.get(*i).map_or_else(
        || "Schritt anlegen".to_string(),
        |b| format!("{} · {}", *i + 1, b.name),
    );
    ComboBox::from_id_salt("m_schritt")
        .selected_text(nr)
        .show_ui(ui, |ui| {
            for (j, b) in f.schritte.iter().enumerate() {
                ui.selectable_value(i, j, format!("{} · {}", j + 1, b.name));
            }
        });
    reihe(ui, &mut f.schritte, i, neu("Schritt"), "Schritt");
    if let Some(b) = f.schritte.get_mut(*i) {
        ui.push_id(*i,|ui|{
            text(ui,"Name der Momentaufnahme",&mut b.name);
            zahl(ui,"Dynamik · nur Q",&mut b.dynamik,0.01);
            ui.small("Alle G wirken ständig mit 1,0. Q als Anteil des zugehörigen Basisfalls eingeben. Die Dynamik multipliziert alle aktiven Q dieses Schritts.");
            for k in namen{
                let mut x=b.anteile.get(k).copied().unwrap_or_default();
                zahl(ui,k,&mut x,0.01);
                if x!=0.{b.anteile.insert(k.clone(),x);}else{b.anteile.remove(k);}
            }
            for k in b.anteile.keys().filter(|k|!namen.contains(k)).cloned().collect::<Vec<_>>(){
                ui.colored_label(ui.visuals().warn_fg_color,format!("Basisfall {k} fehlt oder ist keine Q-Einwirkung."));
                if ui.small_button(format!("{k} entfernen")).clicked(){b.anteile.remove(&k);}
            }
        });
    }
}
pub(super) fn zeigen(
    ui: &mut Ui,
    s: &System,
    p: &mut Programm,
    phase_nr: &mut usize,
    schritt_nr: &mut usize,
    tabelle: &mut String,
) {
    let namen = lastfaelle(s);
    ui.strong(&p.grundlage);
    ui.small("Nur erste Generation. Anwendbarkeit am Projektort und für den Bauwerkstyp prüfen.");
    if p.land == "AT" {
        ui.small("Für Österreich nationale Vorgaben, Faktoren und Inspektionsregeln aus dem Volltext mit Fundstelle belegen.");
    } else {
        ui.small("Für Deutschland gilt in der Regel Schadenstoleranz mit Inspektion. Abweichungen und besondere Anwendungsnormen prüfen.");
    }
    text(ui, "Geltungsgrundlage und Anwendungsteil", &mut p.geltung);
    text(
        ui,
        "Nationale Festlegungen mit Ausgabe und Abschnitt",
        &mut p.national,
    );
    ui.checkbox(&mut p.regelabgleich, "Sicherheitsbeiwerte, Ausführung und Inspektion mit nationalem Volltext und Anwendungsnorm abgeglichen");
    text(
        ui,
        "Ausführung, EN 1090 und Prüfanforderungen",
        &mut p.ausfuehrung,
    );
    zahl(ui, "γFf", &mut p.gamma_ff, 0.01);
    text(ui, "Einwirkung und Fundstelle für γFf", &mut p.einwirkung);
    text(
        ui,
        "Herkunft der Betriebslasten und Lastwechsel",
        &mut p.betrieb,
    );
    text(ui, "Dynamische Einflüsse und Herleitung", &mut p.dynamik);
    zahl(ui, "Betrachtungszeitraum [Jahre]", &mut p.jahre, 0.5);
    anzahl(ui, "Programme im gesamten Zeitraum", &mut p.anzahl);
    ui.small(MASS);
    if namen.is_empty() {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            "Im Gesamtmodell veränderliche Basisfälle definieren.",
        );
    }
    ui.collapsing("Lastfolge aus einer Tabelle einfügen",|ui|{
        ui.small("Mit Tabulator oder Semikolon trennen. Dezimalpunkt und Komma sind erlaubt. Aufeinanderfolgende Zeilen derselben Phase bilden einen Block. Alle Felder ausfüllen.");
        let h=format!("Phase;Wiederholungen;Schritt;Dynamik;{}",namen.join(";"));
        ui.monospace(&h);
        if !namen.is_empty()&&ui.small_button("Kopfzeile kopieren").clicked(){ui.ctx().copy_text(h);}
        ui.text_edit_multiline(tabelle);
        match import(tabelle,&namen){
            Ok(zeilen)=>{
                ui.label(format!("{} Phasen · {} Momentaufnahmen",zeilen.len(),zeilen.iter().map(|f|f.schritte.len()).sum::<usize>()));
                if ui.button("Als neue Phasen anhängen").clicked(){
                    *phase_nr=p.folge.len();*schritt_nr=0;p.folge.extend(zeilen);tabelle.clear()
                }else if ui.button("Bisherige Phasen durch Tabelle ersetzen").clicked(){
                    *phase_nr=0;*schritt_nr=0;p.folge=zeilen;tabelle.clear()
                }
            }
            Err(x)=>{ui.small(x);}
        }
    });
    *phase_nr = (*phase_nr).min(p.folge.len().saturating_sub(1));
    let name = p.folge.get(*phase_nr).map_or_else(
        || "Phase anlegen".to_string(),
        |f| format!("{} · {}", *phase_nr + 1, f.name),
    );
    ComboBox::from_id_salt("m_phase")
        .selected_text(name)
        .show_ui(ui, |ui| {
            for (i, f) in p.folge.iter().enumerate() {
                if ui
                    .selectable_value(
                        phase_nr,
                        i,
                        format!("{} · {} × {}", i + 1, f.name, f.anzahl),
                    )
                    .changed()
                {
                    *schritt_nr = 0;
                }
            }
        });
    reihe(ui, &mut p.folge, phase_nr, phase(), "Phase");
    if let Some(f) = p.folge.get_mut(*phase_nr) {
        ui.push_id(*phase_nr, |ui| schritte(ui, f, &namen, schritt_nr));
    }
    ui.collapsing("Reihenfolge und aktive Basisfälle", |ui| {
        for (i, f) in p.folge.iter().enumerate() {
            ui.strong(format!("{} · {} × {}", i + 1, f.name, f.anzahl));
            for (j, b) in f.schritte.iter().enumerate() {
                let q = b
                    .anteile
                    .iter()
                    .map(|(k, x)| format!(" + {x} × {k}"))
                    .collect::<String>();
                if ui
                    .selectable_label(
                        *phase_nr == i && *schritt_nr == j,
                        format!("{} · {} · G{q} · φ = {}", j + 1, b.name, b.dynamik),
                    )
                    .clicked()
                {
                    *phase_nr = i;
                    *schritt_nr = j;
                }
            }
        }
    });
    ui.checkbox(&mut p.vollstaendig,"Betriebszustände, Übergänge, Häufigkeiten und dynamische Einflüsse sind vollständig erfasst");
}
