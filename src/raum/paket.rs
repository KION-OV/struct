//! Fachadapter für den gemeinsamen Viewer. Bei PLAN bleiben alle Mess- und
//! FEM-Werte in ihrem ursprünglichen System. Nur die normierte Ausgabe wird
//! in eine neue Szene mit +Y nach oben überführt.
use super::*;
use crate::{
    entwurf::Stand,
    system::{hash, R},
};
use ansicht3d::{Ansicht, Bezug, Kennung, Objekt, Paket, Quelle};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Write,
    path::Path,
};

type Quellen = BTreeMap<String, ansicht3d::Stand>;
fn quellen(p: &Plan, s: &Stand) -> R<Quellen> {
    if p.bezug.beispiel {
        return Err("Die Rechenprobe ist keine Projektquelle.".into());
    }
    let mut q = Quellen::new();
    let modell = if p.lokal() {
        p.bezug.projekt_id.clone()
    } else {
        s.system
            .modell(p, s.auftrag.as_ref())?
            .ok_or("Bitte die Modellkennung zuordnen.")?
            .to_owned()
    };
    let basis = ansicht3d::Stand {
        projekt: p.bezug.projekt_id.clone(),
        modell,
        revision: p.bezug.revision.clone(),
        pruefwert: p.bezug.digest.clone(),
    };
    if !p.lokal() {
        q.insert("plan".into(), basis.clone());
    }
    let pruefwert = hash(&(
        s.system.stand(p),
        &s.system.bestaetigt,
        module::bauteilstand(s),
        bewehrung::Bereich::ALLE.map(|b| crate::module::Eisen::basis(s, b)),
        &s.bewehrung,
        &s.holzwerk,
    ));
    q.insert("struct".into(), ansicht3d::Stand { pruefwert, ..basis });
    Ok(q)
}
fn bezug(p: &Plan, id: &str) -> Bezug {
    if !p.lokal() && !id.starts_with("lokal/") && p.index(id).is_some() {
        Bezug {
            stand: "plan".into(),
            quelle: Quelle::Plan { token: id.into() },
        }
    } else {
        Bezug {
            stand: "struct".into(),
            quelle: Quelle::Fach {
                modul: "struct".into(),
                objekt: id.into(),
            },
        }
    }
}
fn kennung(t: &szene::Teil, p: &Plan, s: &Stand) -> Kennung {
    let layer = match t.fach.map(|a| a.0) {
        Some(34) => "Bewehrung",
        Some(11 | 20 | 35) => "Holzbau",
        Some(16 | 26) => "Stahlbau",
        Some(9 | 24 | 28 | 32) => "Geotechnik",
        _ if matches!(
            t.ziel,
            Some(Ziel::Lager(_) | Ziel::Linie(_) | Ziel::Polster(_))
        ) =>
        {
            "Lager"
        }
        _ if matches!(t.ziel, Some(Ziel::Schnitt(..) | Ziel::Anschlussraum(_))) => "Messabschnitte",
        _ => "Tragwerk",
    };
    let mut quellen = BTreeSet::new();
    if !t.id.is_empty() {
        quellen.insert(bezug(p, &t.id));
    }
    for stamm in &t.zuordnung {
        quellen.insert(bezug(p, stamm));
    }
    // Fachdaten ohne PLAN-Token erhalten einen eigenen, standgebundenen
    // Schlüssel. Niemals einen Rasterindex als CAD-Token verwenden.
    let id = if let Some(id) = &t.fach_id {
        id.clone()
    } else if !t.id.is_empty() {
        t.id.clone()
    } else {
        match t.fach {
            Some((9, i)) => s
                .gruendung
                .as_ref()
                .and_then(|b| b.fundamente.get(i))
                .map(|q| format!("Fundament/{}", q.id)),
            Some((28, i)) => s
                .pfahlgruppe
                .as_ref()
                .and_then(|b| b.gruppen.get(i))
                .map(|q| format!("Pfahlgruppe/{}", q.id)),
            _ => None,
        }
        .unwrap_or_else(|| format!("Detail/{}", hash(&(layer, &t.info))))
    };
    if t.fach.is_some() || quellen.is_empty() {
        quellen.insert(Bezug {
            stand: "struct".into(),
            quelle: Quelle::Fach {
                modul: "struct".into(),
                objekt: format!("{layer}/{id}"),
            },
        });
    }
    let gruppe = if t.id.is_empty() {
        format!("{layer}/{id}")
    } else {
        t.id.clone()
    };
    Kennung {
        id,
        gruppe,
        layer: layer.into(),
        titel: t.info.lines().next().unwrap_or(layer).into(),
        bezuege: quellen.into_iter().collect(),
    }
}
pub(crate) struct Vorschau {
    pub ansicht: Ansicht,
    vorwahl: Option<String>,
    pub offen: Vec<String>,
    pub sprung: Vec<String>,
    pub meldung: String,
}
impl Vorschau {
    pub fn neu(p: &Plan, s: &Stand) -> R<Self> {
        p.aktuell()?;
        let mut paket = Paket {
            staende: quellen(p, s)?,
            ..Paket::default()
        };
        let mut k = Raum {
            modus: Modus::Detail(Fach::Montage),
            ..Raum::default()
        };
        let d = Daten {
            gesamt: None,
            p,
            system: &s.system,
            stand: Some(s),
            netz: None,
            lauf: None,
            probe: None,
            formen: Vec::new(),
            fall: 0,
            vorschau: false,
        };
        k.details.aenderung(&d, &s.system.stand(p));
        let z = Szene::neu(&k, &d, None, "");
        let orientierung = z.bildfeld().herkunft;
        let mut zu = vec![None];
        let mut ids = BTreeMap::new();
        for t in &z.obj {
            let k = kennung(t, p, s);
            let name = (k.layer.clone(), k.id.clone());
            let i = *ids.entry(name).or_insert_with(|| {
                paket.objekte.push(Objekt::neu(k.clone()));
                paket.objekte.len() - 1
            });
            let alt = &mut paket.objekte[i].kennung;
            if alt.bezuege != k.bezuege || alt.gruppe != k.gruppe {
                return Err(format!(
                    "{} / {} ist nicht eindeutig zuordenbar.",
                    k.layer, k.id
                ));
            }
            zu.push(Some(i))
        }
        let index = |id: u32| zu.get(id as usize).copied().flatten();
        for (f, c, id) in z.flaechen {
            if let Some(i) = index(id) {
                let q = orientierung.dreieck(f);
                if norm(kreuz(minus(q[1], q[0]), minus(q[2], q[0]))) >= 1e-14 {
                    paket.objekte[i].dreiecke.push((q, c))
                }
            }
        }
        for ([a, b], c, id, h) in z.linien {
            if let Some(i) = index(id).filter(|_| a != b) {
                paket.objekte[i]
                    .linien
                    .push(([a, b].map(|p| orientierung.punkt(p)), c, h))
            }
        }
        for m in z.marken {
            if let Some(i) = index(m.id) {
                paket.objekte[i]
                    .punkte
                    .push((orientierung.punkt(m.p), m.farbe))
            }
        }
        paket
            .objekte
            .retain(|q| !q.dreiecke.is_empty() || !q.linien.is_empty() || !q.punkte.is_empty());
        if paket.objekte.is_empty() {
            return Err("Noch keine positionierte Geometrie im Entwurf.".into());
        }
        let ansicht = Ansicht::neu(paket, &quellen(p, s)?)?;
        Ok(Self {
            ansicht,
            vorwahl: None,
            offen: z.offen,
            sprung: Vec::new(),
            meldung: String::new(),
        })
    }
    pub fn schreiben(&self, path: &Path, p: &Plan, s: &Stand) -> R<()> {
        p.aktuell()?;
        self.ansicht.abgleichen(&quellen(p, s)?)?;
        if !self.offen.is_empty() {
            return Err("Zunächst offene Modellbezüge prüfen. Die Vorschau enthält nur darstellbare Geometrie.".into());
        }
        if !path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("json"))
        {
            return Err("Neuer Dateiname mit .json erforderlich.".into());
        }
        let data = serde_json::to_vec(self.ansicht.paket()).map_err(|e| e.to_string())?;
        let mut f = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(path)
            .map_err(|e| e.to_string())?;
        f.write_all(&data)
            .and_then(|_| f.sync_all())
            .map_err(|e| e.to_string())?;
        drop(f);
        let gelesen: Paket =
            serde_json::from_slice(&std::fs::read(path).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        gelesen.abgleichen(&quellen(p, s)?)?;
        if &gelesen != self.ansicht.paket() {
            return Err("Geometrie oder Referenzen beim Wiederlesen abweichend.".into());
        }
        Ok(())
    }
    pub fn zeigen(
        &mut self,
        ui: &mut Ui,
        p: &Plan,
        s: &Stand,
        wahl: Option<&str>,
    ) -> R<Option<String>> {
        let referenz = quellen(p, s)?;
        if self.vorwahl.as_deref() != wahl {
            self.vorwahl = wahl.map(str::to_owned);
            self.ansicht.viewer.gruppe = self.vorwahl.clone();
            self.sprung.clear();
            self.meldung.clear();
        }
        let a = self
            .ansicht
            .zeigen(ui, &referenz, vec2(ui.available_width(), 320.))?;
        if a.sicht_geaendert || a.geklickt {
            self.sprung.clear();
            self.meldung.clear();
        }
        if let Some(t) = a.treffer {
            p.aktuell()?;
            self.ansicht.aufloesen(&t, &referenz)?;
            self.meldung = format!(
                "{} · {} · {}",
                t.kennung.layer,
                t.kennung.titel,
                ort(t.punkt_m)
            );
            for b in t.kennung.bezuege {
                let id = match &b.quelle {
                    Quelle::Plan { token } => token,
                    Quelle::Fach { objekt, .. } => objekt,
                };
                if s.system.teile.iter().any(|q| &q.id == id)
                    && bezug(p, id) == b
                    && !self.sprung.contains(id)
                {
                    self.sprung.push(id.clone())
                }
            }
            if self.sprung.len() == 1 {
                return Ok(self.sprung.first().cloned());
            }
        }
        ui.label(&self.meldung);
        if self.sprung.len() > 1 {
            ui.label("Mehrere Bauteile beteiligt");
            for id in &self.sprung {
                if ui.link(id).clicked() {
                    p.aktuell()?;
                    return Ok(Some(id.clone()));
                }
            }
        }
        Ok(None)
    }
}
