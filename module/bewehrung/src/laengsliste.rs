//! Gemeinsame Positionsdaten für Listen und maßstäblichen Stabauszug.
use crate::{
    ausgabe::{html, zelle},
    fach::Feld,
    norm::Profil,
    vermassung::kurz,
};
use std::fmt::Write;

pub fn tabelle(out: &mut String, f: &Feld, profil: &Profil) {
    let Some(l) = &f.laengs else { return };
    let a = l.bilanz(&f.quelle);
    write!(out,"<h3>Längsstahl · Stabachsen · {}</h3><p>Bemessungsquelle {} · Zuordnung lokal bestätigt durch {} · Maße in mm ab Achsanfang · X / Y ab links oben</p>",html(&l.stahl),html(&l.quelle),html(&l.person)).unwrap();
    *out+="<table><thead><tr><th>Marke</th><th>X / Y</th><th>Ø</th><th>Anfang – Ende</th><th>Stück</th><th>Länge [mm]</th><th>As [cm²]</th><th>Anfang</th><th>Ende</th><th>Anrechenbar</th><th>kg</th></tr></thead>";
    let kg = |n: Option<f64>| n.map_or("offen".into(), |n| format!("{n:.3}"));
    let mut total = Some(0.);
    let mut mm = 0.;
    for s in &a.stab {
        let len = s.laenge();
        let masse = profil.kg(s.d).map(|k| k * len as f64 / 1000.);
        total = total.zip(masse).map(|(x, y)| x + y);
        mm += len;
        write!(out,"<tr><td>{}</td><td>{} / {}</td><td>{}</td><td>{}–{}</td><td>1</td><td>{len:.2}</td><td>{:.3}</td><td>{}</td><td>{}</td><td>{}–{}</td><td>{}</td></tr>",html(&s.id),s.x,s.y,s.d,s.von,s.bis,s.flaeche,html(&s.links),html(&s.rechts),s.ab,s.ende,kg(masse)).unwrap()
    }
    write!(
        out,
        "</table><p>Gesamt · {} Stäbe · {mm:.2} mm · {} kg</p>",
        a.stab.len(),
        kg(total)
    )
    .unwrap();
    write!(
        out,
        "<h3>Verbund · {} · {}</h3>",
        html(&l.verbund.land),
        html(&l.verbund.beleg)
    )
    .unwrap();
    for p in &a.stab {
        write!(
            out,
            "<p>{} · Gerade {:.2} + Bogen {:.2} mm</p>",
            html(&p.nachweis),
            p.gerade(),
            p.bogen()
        )
        .unwrap();
    }
    for t in &a.stoesse {
        write!(
            out,
            "<p>{} → {} · {}</p>",
            html(&t.links),
            html(&t.rechts),
            html(&t.nachweis)
        )
        .unwrap();
    }
    if !a.stoesse.is_empty() {
        *out+="<h3>Übergreifungsstöße</h3><table><tr><th>Verbindung</th><th>Bereich</th><th>Übergabe</th><th>Übergreifung / Soll</th><th>Licht / Maximum</th></tr>";
        for s in a.stoesse {
            write!(out,"<tr><td>{} → {}</td><td>{}–{}</td><td>{}</td><td>{} / {}</td><td>{:.2} / {}</td></tr>",html(&s.links),html(&s.rechts),s.von,s.bis,s.uebergang,s.bis-s.von,s.soll,s.licht,s.max).unwrap();
        }
        *out += "</table>"
    }
    *out+="<h3>Querschnittsfläche je Nachweis</h3><table><thead><tr><th>Lage / Nachweis</th><th>Station</th><th>Angerechnet</th><th>As erforderlich [cm²]</th><th>As vorhanden [cm²]</th></tr></thead>";
    for c in a.abschnitte {
        write!(
            out,
            "<tr><td>{}</td><td>{}–{}</td><td>{}</td><td>{:.3}</td><td>{:.3}</td></tr>",
            html(&c.bezug),
            c.von,
            c.bis,
            html(&c.ids.join(", ")),
            c.soll,
            c.ist
        )
        .unwrap();
    }
    *out += "</table>";
}
pub const SPALTEN:&str="Art;X_mm;Y_mm;Endstation_mm;Wirksam_von_mm;Wirksam_bis_mm;Anfang;Ende;Stoss;Nachweis;As_erf_cm2;As_vorh_cm2;Quelle;Bestaetigt_durch";
pub fn csv(out: &mut String, f: &Feld, profil: &Profil, muster: &[String]) {
    let Some(l) = &f.laengs else { return };
    let a = l.bilanz(&f.quelle);
    let mut zeile = |art: &str, mark: &str, x: i32, y: i32, extra: Vec<String>| {
        let mut row = muster.to_vec();
        for i in [
            5, 6, 8, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 28, 29, 35, 36, 37, 38, 39,
        ] {
            row[i].clear()
        }
        row[4] = mark.into();
        row[7] = x.to_string();
        row[9] = l.stahl.clone();
        row[40] = art.into();
        row[43] = y.to_string();
        row[52] = format!("{} · {} {}", l.quelle, l.verbund.land, l.verbund.beleg);
        row[53] = l.person.clone();
        if art == "Stab" {
            let s = a.stab.iter().find(|t| t.id == mark).unwrap();
            row[6] = format!(
                "{}/{}/L/{}",
                f.quelle.plan.model_id, f.quelle.plan.member_id, mark
            );
            row[10] = s.d.to_string();
            row[16] = format!("{:.2}", s.gerade());
            row[17] = format!("{:.2}", s.bogen());
            row[19] = format!("{:.2}", s.laenge());
            row[20] = if s.winkel.is_empty() {
                "gerade".into()
            } else {
                format!("{} × 90°", s.winkel.len())
            };
            row[49] = s.nachweis.clone();
            if let Some(kg) = profil.kg(s.d) {
                row[37] = kg.to_string();
                row[38] = format!("{:.3}", kg * s.laenge() / 1000.)
            }
        }
        for (j, val) in extra.into_iter().enumerate() {
            if !val.is_empty() {
                row[j + 41] = val
            }
        }
        out.push_str(&row.iter().map(|s| zelle(s)).collect::<Vec<_>>().join(";"));
        out.push_str("\r\n")
    };
    for s in &a.stab {
        zeile(
            "Stab",
            &s.id,
            s.von,
            s.bis,
            vec![
                s.x.to_string(),
                s.y.to_string(),
                String::new(),
                s.ab.to_string(),
                s.ende.to_string(),
                s.links.clone(),
                s.rechts.clone(),
                String::new(),
                String::new(),
                String::new(),
                format!("{:.3}", s.flaeche),
            ],
        )
    }
    for s in &a.stoesse {
        let mut e = vec![String::new(); 9];
        e[8] = s.nachweis.clone();
        e[7] = format!(
            "Übergabe {} mm · Länge {} / Soll {} mm · licht {:.2} / max {} mm",
            s.uebergang,
            s.bis - s.von,
            s.soll,
            s.licht,
            s.max
        );
        zeile(
            "Stoß",
            &format!("{} → {}", s.links, s.rechts),
            s.von,
            s.bis,
            e,
        )
    }
    for c in &a.abschnitte {
        let mut e = vec![String::new(); 11];
        e[8] = c.bezug.clone();
        e[9] = c.soll.to_string();
        e[10] = format!("{:.3}", c.ist);
        zeile("As", &c.ids.join(", "), c.von, c.bis, e)
    }
}
pub fn seiten(pages: &mut Vec<String>, f: &Feld, span: i32, m: f64) {
    let Some(l) = &f.laengs else { return };
    let a = l.bilanz(&f.quelle);
    let len = f.quelle.laenge();
    for start in (0..len).step_by(span as usize) {
        let end = (start + span).min(len);
        let at = |x: i32| 26. + (x.clamp(start, end) - start) as f64 / m;
        let aktiv = a
            .stab
            .iter()
            .filter(|s| s.von < end && s.bis > start)
            .collect::<Vec<_>>();
        for teil in aktiv.chunks(9) {
            let mut page=format!("<text x='10' y='27' font-size='5'>Längsstahl · Station {start}–{end} mm · {}</text><text x='10' y='34'>Tangentenstrecken je Marke · Achslängen maßstäblich · X / Y ab links oben · farbige Endstrecken bis zur Anrechnung oder Stoßübergabe</text>",kurz(&l.stahl,26));
            for (j, s) in teil.iter().enumerate() {
                let y = 48 + j * 21;
                let (x1, x2) = (at(s.von), at(s.bis));
                let (ab, bis) = (at(s.ab), at(s.ende));
                write!(page,"<text x='11' y='{}' font-weight='bold'>{} · Ø {} · X {} / Y {} · {}–{} · L {:.2} mm</text><text x='164' y='{}'>A {} · E {}</text><path d='M{x1} {y} H{x2}' stroke='#17334b' stroke-width='1'/><path d='M{x1} {y} H{ab} M{bis} {y} H{x2}' stroke='#a04b16' stroke-width='1.25'/>",y-5,kurz(&s.id,18),s.d,s.x,s.y,s.von,s.bis,s.laenge(),y-5,kurz(&s.links,36),kurz(&s.rechts,36)).unwrap();
                for x in [s.von, s.ab, s.ende, s.bis] {
                    if x >= start && x <= end {
                        write!(
                            page,
                            "<path d='M{} {} v6' stroke='#123' stroke-width='.3'/>",
                            at(x),
                            y - 3
                        )
                        .unwrap()
                    }
                }
                if let Some(st) = a
                    .stoesse
                    .iter()
                    .find(|st| st.links == s.id && st.von < end && st.bis > start)
                {
                    write!(page,"<path d='M{} {} v3 H{} v-3' stroke='#006576' stroke-width='.4' fill='none'/><text x='11' y='{}'>Stoß → {} · {}–{} · Übergreifung {} / Soll {} · Übergabe {}</text>",at(st.von),y+2,at(st.bis),y+10,kurz(&st.rechts,20),st.von,st.bis,st.bis-st.von,st.soll,st.uebergang).unwrap();
                }
            }
            pages.push(page)
        }
    }
}

pub fn details(pages: &mut Vec<String>, f: &Feld, m: f64) -> Result<(), String> {
    let Some(l) = &f.laengs else { return Ok(()) };
    let a = l.bilanz(&f.quelle);
    let mut zeilen = Vec::new();
    for p in &a.stab {
        zeilen.push(p.nachweis.clone());
        for e in &p.winkel {
            let richtung = if e.seite == 0 { -1. } else { 1. };
            let seite = if e.seite == 0 { "Anfang" } else { "Ende" };
            let t = e.punkte[0];
            let hoch = (e.radius + e.schenkel + p.d as f64) / m;
            if hoch > 142. {
                return Err(format!(
                    "{} · Maßstabsnenner für Enddetail mindestens {:.0} wählen.",
                    p.id,
                    ((e.radius + e.schenkel + p.d as f64) / 142.).ceil()
                ));
            }
            let pts = e
                .punkte
                .iter()
                .map(|a| {
                    format!(
                        "{:.4},{:.4}",
                        182. + (a[0] - t[0]) / m,
                        56. + (a[1] - t[1]).hypot(a[2] - t[2]) / m
                    )
                })
                .collect::<Vec<_>>()
                .join(" ");
            let x = 182. + richtung * e.radius / m;
            let y = 56. + (e.radius + e.schenkel) / m;
            let basis = 182. - richtung * ((p.bis - p.von) as f64 / m).min(60.);
            let d = p.d as f64 / m;
            let id = kurz(&p.id, 28);
            let info = e.text();
            let xmass = x + richtung * 15.;
            let tx = xmass + richtung * 3.;
            let ystart = 56. + e.radius / m;
            let ty = (y + ystart) / 2.;
            let mass=format!("<g fill='none' stroke='#17334b' stroke-width='.22'><path d='M{x} {ystart} H{xmass} V{y} H{x} M{xmass} {ystart} l-1 1 m1 -1 l1 -1 M{xmass} {y} l-1 1 m1 -1 l1 -1 M182 46 H{x} V53 M182 43 V49'/></g><text text-anchor='middle' transform='translate({tx} {ty}) rotate(-90)'>{}</text><text x='182' y='44' text-anchor='middle'>R {}</text>",e.schenkel,e.radius);
            pages.push(format!("<text x='12' y='27' font-size='5'>Längsstab {id} · {seite} · Ø {} · Detail in Biegeebene</text><text x='12' y='36'>Tangente bei {} mm · {info} · Dorn Ø {:.2} mm</text>{mass}<polyline points='{basis},56 {pts}' stroke='#00566b' stroke-width='{d}' fill='none'/><path d='M182 48 V64 M{} {y} h12' stroke='#183347' stroke-width='.3'/><text x='12' y='211'>Biegerichtung im Schnitt {} · Stabachse bis zur Tangente gekürzt dargestellt · Achsmaße in mm</text><text x='12' y='219'>Geraden {:.2} + Bögen {:.2} = Zuschnitt {:.2} mm · gesamter Stab</text>",p.d,t[0],2.*e.radius-p.d as f64,x-6.,e.richtung,p.gerade(),p.bogen(),p.laenge()));
        }
    }
    for t in a.stoesse {
        zeilen.push(format!("{} → {} · {}", t.links, t.rechts, t.nachweis))
    }
    let mut druck = Vec::new();
    for zeile in zeilen {
        let mut line = String::new();
        for wort in zeile.split_whitespace() {
            if !line.is_empty() && line.chars().count() + wort.chars().count() > 118 {
                druck.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ')
            }
            line.push_str(wort);
        }
        druck.push(line);
    }
    for st in druck.chunks(22) {
        let mut page=format!("<text x='12' y='27' font-size='5'>Verbund und Stoßanteile · Projektvergleich · {}</text><text x='12' y='35'>Stahlspannung und Verbundfestigkeit in N/mm² · Längen in mm · {}</text>",kurz(&l.verbund.land,4),kurz(&l.verbund.beleg,78));
        for (i, s) in st.iter().enumerate() {
            write!(page, "<text x='12' y='{}'>{}</text>", 46 + i * 8, html(s)).unwrap();
        }
        pages.push(page)
    }
    Ok(())
}
