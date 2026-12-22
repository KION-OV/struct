//! Sichtwechsel aus Projektbrowser, Suche und 3D-Menü teilen denselben Zustand.
use super::{eingabe::Art, *};
#[derive(Clone, Copy)]
enum Werkzeug {
    Ansicht(Modus),
    Werkzeug(Art),
    Schnitt,
    Fokus,
    Merken,
}
const BEFEHLE: &[(&str, Werkzeug)] = &[
    ("3D · Ansichten merken und öffnen", Werkzeug::Merken),
    ("3D · Öffnung zeichnen", Werkzeug::Werkzeug(Art::Oeffnung)),
    (
        "3D · Bewehrung und Planvergleich",
        Werkzeug::Ansicht(Modus::Bewehrung),
    ),
    (
        "3D · Bauteil oder Ecke verschieben",
        Werkzeug::Werkzeug(Art::Versetzen),
    ),
    ("3D · Stab zeichnen", Werkzeug::Werkzeug(Art::Stab)),
    ("3D · Fläche zeichnen", Werkzeug::Werkzeug(Art::Feld)),
    (
        "3D · Punktlager und Federn setzen",
        Werkzeug::Werkzeug(Art::Lager),
    ),
    (
        "3D · Linienlager auf Schalenrand",
        Werkzeug::Werkzeug(Art::Linie),
    ),
    (
        "3D · Starrarm zwischen Bauteilen oder zum Lager",
        Werkzeug::Werkzeug(Art::Arm),
    ),
    (
        "3D · Einzelkraft oder Moment",
        Werkzeug::Werkzeug(Art::Kraft),
    ),
    (
        "3D · Gleichlast auftragen",
        Werkzeug::Werkzeug(Art::Verteilt),
    ),
    (
        "3D · Streckenlast auftragen",
        Werkzeug::Werkzeug(Art::Strecke),
    ),
    ("3D · Abstand messen", Werkzeug::Werkzeug(Art::Messen)),
    ("3D · Lastbild", Werkzeug::Ansicht(Modus::Last)),
    ("3D · FE-Netz", Werkzeug::Ansicht(Modus::Netz)),
    ("3D · FE-Knotenlasten", Werkzeug::Ansicht(Modus::Knoten)),
    (
        "3D · Netzqualität · kleinster Winkel",
        Werkzeug::Ansicht(Modus::Qualitaet(0)),
    ),
    (
        "3D · Netzqualität · Formzahl",
        Werkzeug::Ansicht(Modus::Qualitaet(1)),
    ),
    (
        "3D · Netzqualität · kürzeste Kante",
        Werkzeug::Ansicht(Modus::Qualitaet(2)),
    ),
    (
        "3D · Netzqualität · längste Kante",
        Werkzeug::Ansicht(Modus::Qualitaet(3)),
    ),
    (
        "3D · Netzqualität · Dreiecksfläche",
        Werkzeug::Ansicht(Modus::Qualitaet(4)),
    ),
    (
        "3D · Netzqualität · Stablänge",
        Werkzeug::Ansicht(Modus::Qualitaet(5)),
    ),
    (
        "3D · Verschiebung |u| · Verformung",
        Werkzeug::Ansicht(Modus::U(0)),
    ),
    ("3D · Verschiebung ux", Werkzeug::Ansicht(Modus::U(1))),
    ("3D · Verschiebung uy", Werkzeug::Ansicht(Modus::U(2))),
    (
        "3D · Verschiebung uz · Durchbiegung",
        Werkzeug::Ansicht(Modus::U(3)),
    ),
    ("3D · Drehung φx · Rx", Werkzeug::Ansicht(Modus::Drehung(0))),
    ("3D · Drehung φy · Ry", Werkzeug::Ansicht(Modus::Drehung(1))),
    ("3D · Drehung φz · Rz", Werkzeug::Ansicht(Modus::Drehung(2))),
    (
        "3D · Stab · Normalkraft N",
        Werkzeug::Ansicht(Modus::Stab(0)),
    ),
    (
        "3D · Stab · Querkraft Vy",
        Werkzeug::Ansicht(Modus::Stab(1)),
    ),
    (
        "3D · Stab · Querkraft Vz",
        Werkzeug::Ansicht(Modus::Stab(2)),
    ),
    (
        "3D · Stab · Torsionsmoment Mt",
        Werkzeug::Ansicht(Modus::Stab(3)),
    ),
    (
        "3D · Stab · Biegemoment My",
        Werkzeug::Ansicht(Modus::Stab(4)),
    ),
    (
        "3D · Stab · Biegemoment Mz",
        Werkzeug::Ansicht(Modus::Stab(5)),
    ),
    (
        "3D · Schale · Normalkraft Nx",
        Werkzeug::Ansicht(Modus::Schale(0)),
    ),
    (
        "3D · Schale · Normalkraft Ny",
        Werkzeug::Ansicht(Modus::Schale(1)),
    ),
    (
        "3D · Schale · Schubfluss Nxy",
        Werkzeug::Ansicht(Modus::Schale(2)),
    ),
    (
        "3D · Schale · Biegemoment Mx",
        Werkzeug::Ansicht(Modus::Schale(3)),
    ),
    (
        "3D · Schale · Biegemoment My",
        Werkzeug::Ansicht(Modus::Schale(4)),
    ),
    (
        "3D · Schale · Drillmoment Mxy",
        Werkzeug::Ansicht(Modus::Schale(5)),
    ),
    (
        "3D · Schale · Querkraft Qx",
        Werkzeug::Ansicht(Modus::Schale(6)),
    ),
    (
        "3D · Schale · Querkraft Qy",
        Werkzeug::Ansicht(Modus::Schale(7)),
    ),
    (
        "3D · Schale · Querkraftbetrag |Q|",
        Werkzeug::Ansicht(Modus::Schale(9)),
    ),
    (
        "3D · Schale · Größte Querkraft an den Ecken",
        Werkzeug::Ansicht(Modus::Schale(10)),
    ),
    (
        "3D · Netzvergleich · Querkraftdifferenz",
        Werkzeug::Ansicht(Modus::Schale(11)),
    ),
    (
        "3D · Netzvergleich · Wegdifferenz",
        Werkzeug::Ansicht(Modus::Schale(12)),
    ),
    (
        "3D · Gleichgewicht · Schub Q* an Ecken",
        Werkzeug::Ansicht(Modus::Schale(13)),
    ),
    (
        "3D · Schubkontrolle · RMS aus Q* und FEM",
        Werkzeug::Ansicht(Modus::Schale(14)),
    ),
    (
        "3D · Schubkontrolle · Größte Differenz",
        Werkzeug::Ansicht(Modus::Schale(15)),
    ),
    (
        "3D · Schale · Hauptmoment am Elementrand",
        Werkzeug::Ansicht(Modus::Schale(16)),
    ),
    (
        "3D · Gleichgewicht · Querkraft Q*x",
        Werkzeug::Ansicht(Modus::Schale(17)),
    ),
    (
        "3D · Gleichgewicht · Querkraft Q*y",
        Werkzeug::Ansicht(Modus::Schale(18)),
    ),
    (
        "3D · Schale · Hauptmoment |M₁,₂|max",
        Werkzeug::Ansicht(Modus::Schale(8)),
    ),
    (
        "3D · Lagerreaktionen · Auflagerkräfte",
        Werkzeug::Ansicht(Modus::Reaktion),
    ),
    (
        "3D · Sohldruck · Flächenbettung",
        Werkzeug::Ansicht(Modus::Sohldruck),
    ),
    (
        "3D · Setzung · Flächenbettung",
        Werkzeug::Ansicht(Modus::Setzung),
    ),
    (
        "3D · Eigenformen · Knicken und Erdbeben",
        Werkzeug::Ansicht(Modus::Eigen),
    ),
    (
        "3D · Prüfkarte und Bemessung",
        Werkzeug::Ansicht(Modus::Karte),
    ),
    ("3D · Achsen und Flächen", Werkzeug::Ansicht(Modus::Achsen)),
    ("3D · Schnittebene umschalten", Werkzeug::Schnitt),
    ("3D · Auswahl einpassen", Werkzeug::Fokus),
    (
        "3D · Querschnitte und Körper",
        Werkzeug::Ansicht(Modus::Koerper),
    ),
    (
        "3D · Holzbau, Abbund und Bohrungen",
        Werkzeug::Ansicht(Modus::Detail(Fach::Holz)),
    ),
    (
        "3D · Stahlbau, Schrauben und Schweißnähte",
        Werkzeug::Ansicht(Modus::Detail(Fach::Stahl)),
    ),
    (
        "3D · Geotechnik, Wasser und Baugrund",
        Werkzeug::Ansicht(Modus::Detail(Fach::Grund)),
    ),
    (
        "3D · Montage aller Fachbereiche",
        Werkzeug::Ansicht(Modus::Detail(Fach::Montage)),
    ),
];
fn suchtext(q: &str) -> String {
    q.to_lowercase()
        .replace('ä', "ae")
        .replace('ö', "oe")
        .replace('ü', "ue")
        .replace('ß', "ss")
}

impl Raum {
    pub(crate) fn befehle(q: &str) -> impl Iterator<Item = (usize, &'static str)> + '_ {
        BEFEHLE
            .iter()
            .enumerate()
            .filter({
                let q = suchtext(q);
                move |(_, (name, _))| {
                    if q.is_empty() {
                        return false;
                    }
                    let n = suchtext(name);
                    q.split_whitespace().all(|w| n.contains(w))
                }
            })
            .map(|(i, (n, _))| (i, *n))
    }
    pub(crate) fn ansichtsmodus(i: usize) -> Option<Modus> {
        match BEFEHLE.get(i)?.1 {
            Werkzeug::Ansicht(m) => Some(m),
            _ => None,
        }
    }
    pub(crate) fn ergebnisfall(&mut self, i: usize, seite: usize) {
        self.gross = true;
        self.aus = false;
        self.seite = Some(seite);
        self.mit_netz = true;
        if !self.modus.result() {
            self.modus = Modus::U(0);
        }
        self.fallfilter.clear();
        self.auswahl = None;
        self.huelle.wechsel(self.modus, None);
        self.spitzen.pin = None;
        self.hinweis.clear();
        self.fall = i;
    }
    pub(crate) fn befehl(&mut self, i: usize, wahl: Option<&str>, ebene: &str, seite: usize) {
        let Some(&(_, w)) = BEFEHLE.get(i) else {
            return;
        };
        self.gross = true;
        self.aus = false;
        self.seite = Some(seite);
        match w {
            Werkzeug::Ansicht(m) => {
                self.entwurf.abbrechen();
                self.auswahl = None;
                self.spitzen.pin = None;
                self.hinweis.clear();
                if m.result() || m.netzbild() || matches!(m, Modus::Knoten | Modus::Eigen) {
                    self.mit_netz = true;
                }
                self.modus = m;
            }
            Werkzeug::Werkzeug(a) => self.entwurf.beginnen(a, ebene),
            Werkzeug::Schnitt => {
                self.entwurf.abbrechen();
                self.schnitt = if self.schnitt.is_some() {
                    None
                } else {
                    Some((
                        2,
                        self.szene.original_z.unwrap_or(self.szene.mitte[2]),
                        false,
                    ))
                };
            }
            Werkzeug::Merken => self.ansichten.offen = true,
            Werkzeug::Fokus => {
                if let Some(id) = wahl {
                    self.fokus = Some(id.into())
                }
            }
        }
    }
    pub(crate) fn zeichnen_starten(&mut self, flaeche: bool, ebene: &str) {
        self.entwurf
            .beginnen(if flaeche { Art::Feld } else { Art::Stab }, ebene);
    }
    /// Ausschnitt mit etwas Kontext um die gedrehte Prüfgeometrie. Nur
    /// Darstellung. Die physische Auswertung verwendet exakt die Halbmaße.
    pub(crate) fn anschlussbox(&mut self, r: Option<crate::bauwerkslauf::schnitte::raum::Raum>) {
        let box3d = r.map(|r| {
            let mut radius = [0_f64; 3];
            for i in 0..8 {
                for (j, w) in minus(r.ecke(i), r.mitte).into_iter().enumerate() {
                    radius[j] = radius[j].max(w.abs());
                }
            }
            if let Some(v) = &self.kantenblick {
                for p in v.ort {
                    for (j, w) in minus(p, r.mitte).into_iter().enumerate() {
                        radius[j] = radius[j].max(w.abs());
                    }
                }
            }
            let u = radius.map(|x| 1.32 * x);
            [minus(r.mitte, u), plus(r.mitte, u)]
        });
        self.fokus = None;
        self.schnitt = None;
        self.abstand = 0.;
        self.filter.clear();
        self.sicht.reset();
        self.solo = false;
        self.sicht.box3d = box3d;
        self.sicht.entwurf = box3d;
        self.einpassen();
    }
    pub(crate) fn schnitt_setzen(&mut self, angabe: &str) -> Result<(), String> {
        let (achse, wert) = angabe
            .split_once('=')
            .ok_or("Schnittebene als X=1.5, Y=0 oder Z=2.8 angeben")?;
        let (j, rev) = match achse.to_ascii_lowercase().as_str() {
            "x" => (0, false),
            "y" => (1, false),
            "z" => (2, false),
            "-x" => (0, true),
            "-y" => (1, true),
            "-z" => (2, true),
            _ => return Err("Schnittachse X, Y oder Z wählen. Minus kehrt die Seite um.".into()),
        };
        let h = wert
            .replace(',', ".")
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite() && v.abs() <= 1e6)
            .ok_or("Schnitthöhe in m prüfen")?;
        self.schnitt = Some((j, h, rev));
        Ok(())
    }
    pub(crate) fn geschoss(&self) -> &str {
        &self.filter
    }
    pub(crate) fn ebene_zeigen(&mut self, name: &str) {
        self.sicht.reset();
        self.filter = name.into();
        self.solo = false;
        self.zuruecksetzen();
    }
    fn zuruecksetzen(&mut self) {
        self.auswahl = None;
        self.hinweis.clear();
        self.spitzen.pin = None;
        self.messung = Default::default();
        self.schnitt = None;
        self.einpassen();
    }
    pub(crate) fn finden(&mut self, id: &str, s: &System, zoom: bool) {
        self.hinweis.clear();
        self.spitzen.pin = None;
        self.messung = Default::default();
        self.auswahl = None;
        self.sicht.zeigen(id);
        if zoom {
            self.sicht.box3d = None;
        }
        let t = s.teile.iter().find(|t| t.id == id);
        if t.is_none_or(|t| t.geschoss != self.filter) {
            self.filter.clear()
        }
        if t.is_some_and(|t| matches!(t.rolle, Rolle::Nichttragend | Rolle::Ersetzt)) {
            self.nur_system = false;
            self.last_kontext = true;
        }
        if t.is_some_and(|t| t.rolle == Rolle::Nichttragend && t.grenzen().is_none()) {
            self.referenzen = true;
        }
        if zoom {
            self.schnitt = None;
            self.fokus = Some(id.to_owned());
        }
    }
    pub(super) fn zoomen(&mut self, [w, h]: [usize; 2]) {
        let suche = self.details.suche.take();
        let Some(id) = self.fokus.take() else { return };
        let z = &self.szene;
        let cam = Camera::quelle(
            &[],
            self.blick.yaw,
            self.blick.pitch,
            w,
            h,
            self.szene.bildfeld().herkunft,
        );
        let ziel = |k| {
            z.objekt(k).is_some_and(|t| {
                if let Some((seite, index, werk)) = suche {
                    t.fach == Some((seite, index))
                        && (seite != 20 || t.id == id)
                        && werk.is_none_or(|w| t.werkziel == Some(w))
                        && (seite != 34
                            || t.stabziel
                                .and_then(|i| self.details.staebe.eisen.get(i))
                                .is_some_and(|l| l.teil == id))
                } else if matches!(self.auswahl, Some(Ziel::Anschlussraum(_))) {
                    t.ziel == self.auswahl
                } else {
                    t.id == id
                }
            })
        };
        let punkte = z
            .flaechen
            .iter()
            .filter(|x| ziel(x.2))
            .flat_map(|x| x.0)
            .chain(z.linien.iter().filter(|x| ziel(x.2)).flat_map(|x| x.0))
            .chain(z.marken.iter().filter(|m| ziel(m.id)).map(|m| m.p));
        let mut unten = [f64::INFINITY; 3];
        let mut oben = [f64::NEG_INFINITY; 3];
        for q in punkte.clone() {
            for j in 0..3 {
                unten[j] = unten[j].min(q[j]);
                oben[j] = oben[j].max(q[j]);
            }
        }
        if !unten[0].is_finite() {
            self.hinweis = format!("{id} · In dieser Ansicht ohne sichtbare Geometrie");
            return;
        }
        let mitte = mitte(unten, oben);
        let mut radius = 0_f32;
        for q in punkte {
            let v = welt(q, mitte);
            radius = radius
                .max(v.dot(cam.right).abs() / w as f32)
                .max(v.dot(cam.down).abs() / h as f32);
        }
        let spanne = (2. * radius * w.min(h) as f32 / 0.79).max(0.08);
        self.blick.ziel = Some((mitte, spanne));
        self.blick.pan = Vec2::ZERO;
        self.blick.zoom = 1.;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bauteil_bleibt_beim_drehen_und_bei_neuem_szenenursprung_im_blick() {
        let mut raum = Raum::default();
        let a = [600002.0, 5800005.0, 22.0];
        let b = plus(a, [0., 0., 4.]);
        let id = raum.szene.teil("S-09", "".into(), None);
        raum.szene.linie(a, b, [0; 3], id, 1.);
        raum.fokus = Some("S-09".into());
        raum.zoomen([1200, 600]);
        for yaw in [0., 1.4, -2.1] {
            raum.blick.yaw = yaw;
            raum.szene.mitte = plus(a, [yaw as f64 * 15., -5., 0.]);
            let cam = raum.blick.kamera(&raum.szene.bildfeld(), [600, 740]);
            let ort = cam.screen(welt(mitte(a, b), raum.szene.mitte));
            assert!(ort.distance(pos2(300., 370.)) < 0.001);
        }
        raum.einpassen();
        assert!(raum.blick.ziel.is_none());
    }
}
