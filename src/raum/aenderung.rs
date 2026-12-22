//! Vergleich im Arbeitsspeicher. Alte Geometrie kommt nur als Kontur in
//! die Anzeige, niemals ins Fangraster, in die FE-Zuordnung oder in den Entwurf.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default, Copy, Clone, Debug, PartialEq, Eq)]
enum Bezug {
    #[default]
    Aus,
    Revision,
    Datei,
    Schritt,
    Vorschau,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Art {
    Neu,
    Geaendert,
    Entfallen,
}
impl Art {
    fn farbe(self) -> Rgb {
        match self {
            Self::Neu => [27, 175, 164],
            Self::Geaendert => [235, 160, 52],
            Self::Entfallen => [178, 60, 106],
        }
    }
    fn text(self) -> &'static str {
        match self {
            Self::Neu => "Neu",
            Self::Geaendert => "Geändert",
            Self::Entfallen => "Entfallen",
        }
    }
}
struct Zeile {
    art: Art,
    alt: Option<Körper>,
    text: String,
}
struct Altstand {
    name: String,
    system: System,
    hilfe: Option<System>,
    plan: BTreeSet<String>,
}
#[derive(Default)]
pub(super) struct Vergleich {
    quelle: Option<Altstand>,
    datei: bool,
    schritt: bool,
    vorschau: bool,
    wunsch: Bezug,
    aktiv: Bezug,
    nr: u64,
    stand: String,
    titel: String,
    zeilen: BTreeMap<String, Zeile>,
    gesamt: Vec<String>,
    lager: Vec<crate::system::Lager>,
    filter: String,
    nur: bool,
    vorher: bool,
}
fn hilfe(s: &System, p: &Plan) -> Option<System> {
    if p.lokal() || !s.teile.iter().any(|t| !t.gesperrt && t.grenzen().is_none()) {
        return None;
    }
    let mut basis = System::quelle(p);
    basis.regeln(p);
    Some(basis)
}
fn geometrie(a: &Körper, b: &Körper) -> bool {
    a.flaeche != b.flaeche
        || a.punkte != b.punkte
        || a.bogen != b.bogen
        || a.kontur != b.kontur
        || a.versatz != b.versatz
        || a.b != b.b
        || a.h != b.h
        || a.loecher != b.loecher
        || a.aussparungen != b.aussparungen
        || a.stahlprofil != b.stahlprofil
        || a.kaltprofil != b.kaltprofil
        || a.beton_gurt != b.beton_gurt
}
fn mass(t: &Körper) -> String {
    let l = if t.flaeche {
        format!("d {:.4} m", t.b)
    } else {
        format!("{:.4} × {:.4} m", t.b, t.h)
    };
    let p = t
        .grenzen()
        .map(|[a, b]| format!("{} → {}", ort(a), ort(b)))
        .unwrap_or_else(|| "Lage offen".into());
    format!(
        "{:?} · {} · {} · {}\n{p}",
        t.rolle, t.geschoss, t.material, l
    )
}
impl Vergleich {
    fn lesen(
        &mut self,
        alt: &System,
        neu: &System,
        plan: &BTreeSet<String>,
        quelle: Option<&System>,
    ) {
        self.zeilen.clear();
        self.gesamt.clear();
        self.lager.clear();
        let a: BTreeMap<_, _> = alt.teile.iter().map(|t| (t.id.as_str(), t)).collect();
        let b: BTreeMap<_, _> = neu.teile.iter().map(|t| (t.id.as_str(), t)).collect();
        let h: BTreeMap<_, _> = quelle
            .iter()
            .flat_map(|s| &s.teile)
            .map(|t| (t.id.as_str(), t))
            .collect();
        let ids: BTreeSet<_> = a.keys().chain(b.keys()).copied().collect();
        let mut last = BTreeMap::<&str, (Vec<_>, Vec<_>)>::new();
        for l in &alt.lasten {
            last.entry(&l.id).or_default().0.push(l);
        }
        for l in &neu.lasten {
            last.entry(&l.id).or_default().1.push(l);
        }
        let mut arme = BTreeMap::<&str, (Vec<_>, Vec<_>)>::new();
        for l in &alt.arme {
            for id in [&l.id, &l.ziel] {
                arme.entry(id).or_default().0.push(l);
            }
        }
        for l in &neu.arme {
            for id in [&l.id, &l.ziel] {
                arme.entry(id).or_default().1.push(l);
            }
        }
        let mut linien = BTreeMap::<&str, (Vec<_>, Vec<_>)>::new();
        for l in &alt.linienlager {
            linien.entry(&l.id).or_default().0.push(l);
        }
        for l in &neu.linienlager {
            linien.entry(&l.id).or_default().1.push(l);
        }
        for id in ids {
            let vorher = a.get(id).copied();
            let jetzt = b.get(id).copied();
            let mut gruppen = Vec::new();
            if plan.contains(id) {
                gruppen.push("PLAN-Quelldaten");
            }
            if last.get(id).is_some_and(|(x, y)| x != y) {
                gruppen.push("Lasten");
            }
            if arme.get(id).is_some_and(|(x, y)| x != y) {
                gruppen.push("Starrarme");
            }
            if linien.get(id).is_some_and(|(x, y)| x != y) {
                gruppen.push("Linienlager");
            }
            if alt.profile.get(id) != neu.profile.get(id)
                || alt.schichtplatten.get(id) != neu.schichtplatten.get(id)
            {
                gruppen.push("Aufbau");
            }
            let (art, kontur) = match (vorher, jetzt) {
                (None, Some(_)) => (Art::Neu, false),
                (Some(_), None) => (Art::Entfallen, true),
                (Some(x), Some(y)) => {
                    if x == y && gruppen.is_empty() {
                        continue;
                    }
                    let geo = geometrie(x, y);
                    if geo {
                        gruppen.push("Geometrie");
                    }
                    if x.loecher != y.loecher || x.aussparungen != y.aussparungen {
                        gruppen.push("Öffnungen");
                    }
                    if x.rolle != y.rolle || x.ersatz != y.ersatz {
                        gruppen.push("Rolle");
                    }
                    if x.geschoss != y.geschoss {
                        gruppen.push("Geschoss");
                    }
                    if x.material != y.material
                        || x.nu != y.nu
                        || x.e_gpa != y.e_gpa
                        || x.g_gpa != y.g_gpa
                        || x.wichte != y.wichte
                    {
                        gruppen.push("Material");
                    }
                    if x.gelenke != y.gelenke
                        || x.bettung != y.bettung
                        || x.verhalten != y.verhalten
                    {
                        gruppen.push("Bindung");
                    }
                    if x.gesperrt != y.gesperrt {
                        gruppen.push("Bearbeitungsschutz");
                    }
                    if gruppen.is_empty() {
                        gruppen.push("Fachdaten");
                    }
                    (Art::Geaendert, geo || plan.contains(id))
                }
                _ => continue,
            };
            let mut text = format!("{} · {id}", art.text());
            if !gruppen.is_empty() {
                text.push_str(&format!("\n{}", gruppen.join(" · ")));
            }
            if let Some(t) = vorher {
                text.push_str(&format!("\nBisher · {}", mass(t)));
            }
            if let Some(t) = jetzt {
                text.push_str(&format!("\nJetzt · {}", mass(t)));
            }
            let mut alt = vorher.filter(|_| kontur);
            if alt.is_some_and(|t| !t.gesperrt && t.grenzen().is_none()) {
                if let Some(t) = h.get(id).filter(|t| t.grenzen().is_some()) {
                    alt = Some(t);
                    text.push_str("\nFrühere Kontur aus PLAN abgeleitet.");
                }
            }
            if alt.is_some_and(|t| t.grenzen().is_none()) {
                text.push_str("\nBisher ohne darstellbare Kontur.");
            }
            self.zeilen.insert(
                id.into(),
                Zeile {
                    art,
                    alt: alt.cloned(),
                    text,
                },
            );
        }
        if alt.lager != neu.lager {
            self.lager
                .extend(alt.lager.iter().filter(|q| !neu.lager.contains(q)).cloned());
            self.gesamt.push(format!(
                "Punktlager geändert · {} → {}",
                alt.lager.len(),
                neu.lager.len()
            ));
        }
        if alt.hoehen != neu.hoehen {
            self.gesamt.push("Geschossbezüge geändert".into());
        }
        if alt.norm != neu.norm || alt.kombinationen != neu.kombinationen {
            self.gesamt
                .push("Einwirkungen oder Kombinationen geändert".into());
        }
        if alt.teilung != neu.teilung || alt.zielweite != neu.zielweite {
            self.gesamt.push("Netzeinstellungen geändert".into());
        }
        if alt.iteration != neu.iteration {
            self.gesamt.push("Rechenverfahren geändert".into());
        }
        if alt.stuetzwand != neu.stuetzwand {
            self.gesamt.push("Stützwandlasten geändert".into());
        }
        if alt.annahmen != neu.annahmen {
            self.gesamt.push("Annahmen geändert".into());
        }
        if alt.lasten != neu.lasten {
            self.gesamt.push(format!(
                "Lastzeilen geändert · {} → {}",
                alt.lasten.len(),
                neu.lasten.len()
            ));
        }
        if a.len() != alt.teile.len() || b.len() != neu.teile.len() {
            self.gesamt
                .push("Doppelte Kennungen · keine eindeutige Objektzuordnung".into());
            self.zeilen.clear();
        }
    }
}

impl Raum {
    pub(crate) fn vor_revision(&mut self, alt: &Plan, s: &System, neu: &Plan) {
        self.delta = Default::default();
        if alt.bezug.projekt_id != neu.bezug.projekt_id
            || alt.modell != neu.modell
            || alt.bezug == neu.bezug
            || alt.bezug.beispiel
            || neu.bezug.beispiel
        {
            return;
        }
        let vorher: BTreeMap<_, _> = alt.teile.iter().map(|t| (&t.token, t)).collect();
        let plan = neu
            .teile
            .iter()
            .filter(|t| vorher.get(&t.token).copied() != Some(*t))
            .map(|t| t.token.clone())
            .collect();
        self.delta.quelle = Some(Altstand {
            name: format!(
                "Entwurf bei {} → {}",
                alt.bezug.revision, neu.bezug.revision
            ),
            system: s.clone(),
            hilfe: hilfe(s, alt),
            plan,
        });
        self.delta.wunsch = Bezug::Revision;
        self.delta.vorher = true;
    }
    pub(crate) fn abgleich(
        &mut self,
        p: &Plan,
        s: &System,
        gesichert: Option<&System>,
        schritt: Option<&System>,
        vorschlag: Option<&System>,
    ) {
        let t = &mut self.delta;
        t.datei = gesichert.is_some();
        t.schritt = schritt.is_some();
        if t.vorschau != vorschlag.is_some() {
            t.vorschau = vorschlag.is_some();
            t.wunsch = if t.vorschau {
                Bezug::Vorschau
            } else {
                Bezug::Aus
            };
            t.vorher = true;
        }
        let neu = vorschlag.unwrap_or(s);
        let alt = match t.wunsch {
            Bezug::Vorschau => Some((s, "Vorschau gegenüber Eingabe")),
            Bezug::Revision => t.quelle.as_ref().map(|q| (&q.system, q.name.as_str())),
            Bezug::Datei => gesichert.map(|s| (s, "Gegenüber dem gespeicherten Entwurf")),
            Bezug::Schritt => schritt.map(|s| (s, "Gegenüber dem letzten Bearbeitungsschritt")),
            Bezug::Aus => None,
        };
        let Some((alt, titel)) = alt else {
            if t.aktiv != Bezug::Aus {
                t.nr += 1;
            }
            t.aktiv = Bezug::Aus;
            t.wunsch = Bezug::Aus;
            t.zeilen.clear();
            t.gesamt.clear();
            t.lager.clear();
            return;
        };
        let code = crate::system::hash(&(alt, neu));
        if t.aktiv == t.wunsch && t.stand == code {
            return;
        }
        let mut neuvergleich = Vergleich::default();
        if let Some(q) = t.quelle.as_ref().filter(|_| t.wunsch == Bezug::Revision) {
            neuvergleich.lesen(alt, neu, &q.plan, q.hilfe.as_ref());
        } else {
            neuvergleich.lesen(alt, neu, &BTreeSet::new(), hilfe(alt, p).as_ref());
        }
        t.titel = titel.into();
        t.aktiv = t.wunsch;
        t.zeilen = neuvergleich.zeilen;
        t.gesamt = neuvergleich.gesamt;
        t.lager = neuvergleich.lager;
        t.stand = code;
        t.nr += 1;
    }
    pub(super) fn vergleicht(&self) -> bool {
        self.delta.aktiv != Bezug::Aus
            && !self.entwurf.aktiv()
            && matches!(self.modus, Modus::Koerper | Modus::Achsen)
    }
    pub(super) fn unterschiede(&mut self, ui: &mut Ui, d: &Daten, wahl: &mut Option<String>) {
        if !matches!(self.modus, Modus::Koerper | Modus::Achsen)
            || self.entwurf.aktiv()
            || d.p.bezug.beispiel
            || !(self.delta.datei
                || self.delta.schritt
                || self.delta.vorschau
                || self.delta.quelle.is_some())
        {
            return;
        }
        let aktiv = self.vergleicht();
        let titel = if aktiv {
            format!("Änderungen · {}", self.delta.zeilen.len())
        } else {
            "Änderungen".into()
        };
        let mut ziel = None;
        let t = &mut self.delta;
        let basis = t.wunsch;
        ui.menu_button(titel, |ui| {
            ui.set_width(304.);
            for (nr, name, bereit) in [
                (Bezug::Aus, "Vergleich aus", true),
                (Bezug::Revision, "Voriger PLAN-Stand", t.quelle.is_some()),
                (Bezug::Datei, "Gespeicherter Entwurf", t.datei),
                (Bezug::Schritt, "Vor der letzten Änderung", t.schritt),
                (Bezug::Vorschau, "Eingabe vor dem Vorschlag", t.vorschau),
            ] {
                if bereit {
                    ui.selectable_value(&mut t.wunsch, nr, name);
                }
            }
            if !aktiv || t.wunsch != t.aktiv {
                return;
            }
            ui.separator();
            ui.strong(&t.titel);
            ui.checkbox(&mut t.nur, "Nur geänderte Bauteile");
            ui.checkbox(&mut t.vorher, "Bisherige Konturen und Punktlager");
            ui.small("Türkis · neu     Ocker · geändert     Weinrot · bisher");
            for info in &t.gesamt {
                ui.small(info);
            }
            if t.zeilen.is_empty() {
                ui.small("Keine zugeordneten Bauteiländerungen.");
            } else {
                ui.add(
                    TextEdit::singleline(&mut t.filter).hint_text("Kennung, Geometrie, Lasten …"),
                );
                let suche = t.filter.trim().to_lowercase();
                ScrollArea::vertical()
                    .id_salt("zuordnung_delta")
                    .max_height(172.)
                    .show(ui, |ui| {
                        for (id, v) in &t.zeilen {
                            if !suche.is_empty() && !v.text.to_lowercase().contains(&suche) {
                                continue;
                            }
                            ui.horizontal(|ui| {
                                ui.colored_label(bild::farbe(v.art.farbe()), "●");
                                if ui
                                    .selectable_label(
                                        wahl.as_deref() == Some(id),
                                        format!("{} · {}", v.art.text(), kurz(id)),
                                    )
                                    .on_hover_text(&v.text)
                                    .clicked()
                                {
                                    ziel = Some((id.clone(), v.art, v.text.clone()));
                                    ui.close_menu();
                                }
                            });
                        }
                    });
            }
        })
        .response
        .on_hover_text("Geometrie und Fachwerte nach stabilen Kennungen vergleichen");
        if aktiv && ui.button("Vergleich aus").clicked() {
            t.wunsch = Bezug::Aus;
        }
        if t.wunsch != basis {
            t.nur = false;
            t.vorher = true;
            t.filter.clear();
            ui.ctx().request_repaint();
        }
        if let Some((id, art, text)) = ziel {
            if art == Art::Entfallen {
                self.delta.vorher = true;
                *wahl = None;
            } else {
                *wahl = Some(id.clone());
            }
            self.sicht.reset();
            self.schnitt = None;
            self.solo = false;
            self.nur_system = false;
            self.filter.clear();
            self.einpassen();
            self.auswahl = None;
            self.fokus = Some(id);
            self.hinweis = text;
        }
    }
    pub(super) fn vergleichstext(&self) -> String {
        let mut v = [0; 3];
        for q in self.delta.zeilen.values() {
            v[match q.art {
                Art::Neu => 0,
                Art::Geaendert => 1,
                Art::Entfallen => 2,
            }] += 1;
        }
        format!(
            "{} · {} neu · {} geändert · {} entfallen",
            self.delta.titel, v[0], v[1], v[2]
        )
    }
    pub(super) fn vergleichscode(&self) -> String {
        let t = &self.delta;
        if self.vergleicht() {
            format!("|Ä {} {} {}", t.nr, t.nur, t.vorher)
        } else {
            String::new()
        }
    }
    pub(super) fn vergleichssicht(&self, id: &str) -> bool {
        !self.vergleicht() || !self.delta.nur || self.delta.zeilen.contains_key(id)
    }
    pub(super) fn vergleich_aus(&mut self) {
        self.delta.wunsch = Bezug::Aus;
        self.delta.aktiv = Bezug::Aus;
    }
}

impl Szene {
    pub(super) fn unterschiede(&mut self, k: &Raum, wahl: Option<&str>) {
        if !k.vergleicht() {
            return;
        }
        self.fachfarben = true;
        let delta = &k.delta;
        self.lastinfo = Some(format!(
            "{} · Türkis neu · Ocker geändert · Weinrot bisher",
            k.vergleichstext()
        ));
        let mut farben = vec![None; self.obj.len() + 1];
        for (i, t) in self.obj.iter_mut().enumerate() {
            if t.id.is_empty() || t.ziel.is_some() {
                continue;
            }
            if let Some(q) = delta.zeilen.get(&t.id) {
                farben[i + 1] = Some(q.art.farbe());
                t.info.push_str(&format!("\n{}", q.text));
            } else {
                farben[i + 1] = Some([200, 210, 220]);
            }
        }
        for (_, c, id) in &mut self.flaechen {
            if let Some(f) = farben[*id as usize] {
                *c = f;
            }
        }
        for (_, c, id, w) in &mut self.linien {
            if let Some(f) = farben[*id as usize] {
                *c = mix(f, [44, 65, 84], if *w > 1.8 { 0.12 } else { 0.35 });
            }
        }
        if !delta.vorher {
            return;
        }
        let altfarbe = Art::Entfallen.farbe();
        for (name, q) in &delta.zeilen {
            let Some(t) = q
                .alt
                .as_ref()
                .filter(|t| t.grenzen().is_some() && k.sichtbar(t, wahl))
            else {
                continue;
            };
            let mut umriss = Self::default();
            let id = umriss.teil(name, String::new(), None);
            let segmente = t.bogen.as_ref().map(|b| b.zerlegen(t));
            let segmente = match &segmente {
                Some(Ok(v)) => v.as_slice(),
                Some(Err(e)) => {
                    self.offen
                        .push(format!("{name} · bisherige Krümmung · {e}"));
                    continue;
                }
                None => std::slice::from_ref(t),
            };
            for v in segmente {
                if let Err(e) = umriss.bauteil(v, id, k, altfarbe) {
                    self.offen.push(format!("{name} · bisherige Lage · {e}"));
                }
            }
            if umriss.linien.is_empty() {
                continue;
            }
            let id = self.teil(
                name,
                format!("Bisherige Kontur · {}\n{}", delta.titel, q.text),
                None,
            );
            self.obj[id as usize - 1].entfallen = q.art == Art::Entfallen;
            for ([a, b], ..) in umriss.linien {
                let v = minus(b, a);
                let n = (norm(v) / 0.28).ceil().clamp(1., 16.) as usize;
                for u in 0..n {
                    let start = u as f64 / n as f64;
                    self.linie(
                        plus(a, mal(v, start)),
                        plus(a, mal(v, start + 0.63 / n as f64)),
                        altfarbe,
                        id,
                        1.8,
                    );
                }
            }
        }
        if !k.ohne_lager && k.filter.is_empty() && !k.solo {
            for l in &delta.lager {
                let id = self.teil(
                    "",
                    format!(
                        "Bisheriges Lager · {}\nFix {:?} · Federn {:?} · Kontakt {:?}",
                        ort(l.ort),
                        l.fix,
                        l.feder,
                        l.kontakt
                    ),
                    None,
                );
                self.marke(l.ort, id, None, altfarbe, "○");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn revisionskonturen_bleiben_getrennt_vom_aktuellen_tragwerk() {
        let a = Plan::neu();
        let mut b = Plan::neu();
        b.bezug = a.bezug.clone();
        b.bezug.revision = "Revision B".into();
        b.modell = a.modell.clone();
        let teil = |id: &str, y: f64| Körper {
            id: id.into(),
            rolle: Rolle::Tragend,
            punkte: Some([[0., y, 0.], [4., y, 0.]]),
            versatz: Some([0.; 3]),
            b: 0.25,
            h: 0.45,
            gesperrt: true,
            ..Default::default()
        };
        let mut alt = System::quelle(&a);
        alt.teile = vec![teil("A", 1.), teil("B", 2.), teil("C", 3.)];
        let mut neu = System::quelle(&b);
        neu.teile = vec![teil("B", 2.4), teil("C", 3.), teil("D", 4.)];
        let key = neu.stand(&b);
        let mut k = Raum::default();
        k.vor_revision(&a, &alt, &b);
        k.abgleich(&b, &neu, None, None, None);
        assert!(k.vergleicht());
        let d = Daten {
            gesamt: None,
            stand: None,
            system: &neu,
            p: &b,
            netz: None,
            lauf: None,
            probe: None,
            formen: vec![],
            fall: 0,
            vorschau: false,
        };
        k.delta.nur = true;
        let z = Szene::neu(&k, &d, None, "");
        assert_eq!(k.delta.zeilen["A"].art, Art::Entfallen);
        assert_eq!(k.delta.zeilen["B"].art, Art::Geaendert);
        assert_eq!(k.delta.zeilen["D"].art, Art::Neu);
        assert!(!z.obj.iter().any(|q| q.id == "C"));
        assert!(z.obj.iter().any(|q| q.id == "A" && q.entfallen));
        assert!(z.linien.iter().any(|l| l.1 == Art::Entfallen.farbe()));
        assert!(z.fang.iter().all(|p| p[1] >= 2.4));
        assert_eq!(neu.stand(&b), key);
        k.vergleich_aus();
        let jetzt = Szene::neu(&k, &d, None, "");
        assert!(jetzt.obj.iter().any(|q| q.id == "C"));
        assert!(!jetzt.obj.iter().any(|q| q.id == "A"));
        b.bezug.projekt_id.push('X');
        k.vor_revision(&a, &alt, &b);
        assert!(k.delta.quelle.is_none());
    }
}
