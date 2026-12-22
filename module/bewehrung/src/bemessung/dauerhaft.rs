use super::*;
use crate::deckung::{self, Ergebnis};

pub(super) fn eingabe(ui: &mut egui::Ui, e: &mut Eingabe, bl: &Blatt, f: &Feld) {
    ui.collapsing("4.4.1 · Exposition und Betondeckung",|ui|{
        ui.label("Die sechs Außenflächen stammen aus dem verlegten Rechteckträger. Je Durchmesser zählt die geringste Deckung aller Bügel und danach der Längsstäbe. Öffnungen separat prüfen.");
        let geo=f.layout(&f.entwurf).and_then(|z|f.deckungsseiten(&f.entwurf,&z));
        match geo{
            Ok(g)=>g.zeigen(ui,&mut e.deckung,&bl.land,&bl.bundesland,&f.quelle.plan.member_id),
            Err(m)=>crate::betondeckung::unvollstaendig(ui,&mut e.deckung,m)
        }
    });
}
fn auswerten(e: &Eingabe, bl: &Blatt, f: &Feld, v: &Vorgabe, z: &Layout) -> R<Ergebnis> {
    let d = e
        .deckung
        .as_ref()
        .ok_or("Exposition und Deckung nicht angelegt.")?;
    let feld = f.deckungsseiten(v, z)?;
    let dg = zahl(&bl.profil(f).groesstkorn).map_err(|_| "Größtkorn im Fachprofil eingeben.")?;
    let mut erg = feld.pruefen(
        d,
        &bl.land,
        &bl.bundesland,
        &f.quelle.plan.member_id,
        e.n("fck")?,
        Some(dg),
    )?;
    for (name, c) in ["Links", "Rechts", "Oben", "Unten", "Anfang A", "Ende B"]
        .into_iter()
        .zip(f.quelle.plan.cover_mm)
    {
        let s = erg
            .seiten
            .get(name)
            .ok_or("Zuordnung der Bauteilseiten ist unvollständig.")?;
        if f64::from(c) + 1e-6 < s.cv_mm {
            erg.fehler.push(format!("Deckung {name} · PLAN-Vorgabe {c} mm unterschreitet das erforderliche Verlegemaß {:.3} mm.",s.cv_mm));
        }
    }
    if !f.aussparungen.trim().is_empty() {
        erg.offen
            .push("Deckung und Exposition der Aussparungsflächen zusätzlich nachweisen.".into())
    }
    Ok(erg)
}
pub(super) fn pruefen(e: &Eingabe, bl: &Blatt, f: &Feld, v: &Vorgabe, z: &Layout, b: &mut Bericht) {
    if e.deckung.is_none() {
        b.fehlt("EC2 · 4.4.1 · Exposition, Dauerhaftigkeit und Betondeckung gesondert beurteilen.");
        return;
    }
    match auswerten(e, bl, f, v, z) {
        Ok(x) => {
            b.offen.extend(x.offen);
            b.fehler.extend(x.fehler);
            for (name, s) in x.seiten {
                b.notiz(format!("EC2 · 4.4.1 · {name} · c_min {:.2} mm · c_nom {:.2} mm · Verlegemaß {:.2} mm · vorhanden {:.2} mm · {}",s.c_min_mm,s.c_nom_mm,s.cv_mm,s.ist_mm,s.massgebend));
            }
        }
        Err(m) => b.fehler(format!("EC2 · 4.4.1 · {m}")),
    }
}
pub(crate) fn deckungsbericht(f: &Feld, bl: &Blatt, v: &Vorgabe, z: &Layout) -> String {
    let p = bl.profil(f);
    if let Some(e) = p
        .ec2
        .get(&bl.land)
        .filter(|e| e.aktiv && e.deckung.is_some())
    {
        if let Ok(q) = auswerten(e, bl, f, v, z) {
            return deckung::bericht(&q);
        }
    }
    String::new()
}
#[cfg(test)]
mod tests {
    use crate::{ausgabe, entwurf, plan::Plan};
    #[test]
    #[ignore = "Echte Übergabe aus dem synthetischen Zwangsbeispiel über REBAR_ABGLEICH"]
    fn traeger_und_deckung() {
        let root =
            std::path::PathBuf::from(std::env::var_os("REBAR_ABGLEICH").unwrap()).join("Bemessung");
        for land in ["DE", "AT"] {
            let dir = root.join(land);
            let p = Plan::oeffnen(
                &dir.join("Traeger.kplan"),
                &std::sync::atomic::AtomicBool::new(false),
            )
            .unwrap();
            assert_eq!(p.bezug.projekt_id, "STRUCT-REBAR-TEST");
            let mut s = entwurf::lesen(&dir.join("Zwang/Bewehrung.json"), &p).unwrap();
            let f = s.fach.feld.as_ref().unwrap();
            let z = f.layout(&f.entwurf).unwrap();
            let g = f.deckungsseiten(&f.entwurf, &z).unwrap();
            let bl = &mut s.blatt;
            let mut profil = bl.profil(f);
            profil.groesstkorn = "16".into();
            let e = profil.ec2.get_mut(land).unwrap();
            let d = g.beispiel(&bl.land, &bl.bundesland, &f.quelle.plan.member_id);
            assert!(d.abgleich(25., Some(16.)).is_err());
            e.deckung = Some(d);
            bl.profile.insert(crate::norm::schluessel(f), profil);
            let b = bl.bericht(f, &f.entwurf, &z);
            assert_eq!(
                b.vergleich
                    .iter()
                    .filter(|x| x.starts_with("EC2 · 4.4.1 ·") && x.contains("vorhanden"))
                    .count(),
                6,
                "{:?}",
                b.fehler
            );
            println!("{land} · {:?} · {} offene Punkte", b.fehler, b.offen.len());
            let ziel = dir.join("Dauerhaftigkeit");
            std::fs::create_dir_all(&ziel).unwrap();
            let datei = ziel.join("Bewehrung.json");
            if !datei.exists() {
                entwurf::speichern(&datei, &p, &s).unwrap();
            }
            let neu = entwurf::lesen(&datei, &p).unwrap();
            assert_eq!(neu, s);
            let druck = ziel.join("Pruefprotokoll.html");
            if !druck.exists() {
                ausgabe::protokoll(&druck, &p, &neu).unwrap();
            }
            let text = std::fs::read_to_string(druck).unwrap();
            assert!(text.contains("Verlegemaß") && text.contains("Betondeckung"));
        }
    }
}
