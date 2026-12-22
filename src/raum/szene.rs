use super::*;
use crate::polygon::ringe;
use std::collections::{BTreeMap, BTreeSet};
pub const PETROL: Rgb = [0, 160, 177];
pub const DUNKEL: Rgb = [55, 76, 101];
const RAND: Rgb = [79, 102, 124];
const GRUEN: Rgb = [0, 135, 105];
const ORANGE: Rgb = [221, 109, 32];
const ROT: Rgb = [190, 49, 66];

pub(super) const VERTEILT: &str = "Verteiltes Lager";

pub(super) fn lagerzeichen(m: &Netz, i: usize) -> &'static str {
    if m.verteilt.contains(&i) {
        VERTEILT
    } else {
        "△"
    }
}

#[derive(Default)]
pub(super) struct Szene {
    pub rahmen: Vec<V>,
    pub referenzen: usize,
    pub fachfarben: bool,
    pub plan_y: bool,
    pub lastinfo: Option<String>,
    pub raumfarben: BTreeMap<String, Rgb>,
    pub einheiten: BTreeMap<u32, &'static str>,
    pub titel: BTreeMap<String, String>,
    pub obj: Vec<Teil>,
    pub flaechen: Vec<([Punkt; 3], Rgb, u32)>,
    pub linien: Vec<([Punkt; 2], Rgb, u32, f32)>,
    pub marken: Vec<Marke>,
    pub fang: Vec<Punkt>,
    pub offen: Vec<String>,
    pub pfeile_vorn: bool,
    pub pfeillaenge: f64,
    pub stahlzahl: usize,
    /// Sichtbare Stäbe je Herkunft, unabhängig von hinterlegten Entwürfen.
    pub verlegt: usize,
    pub vergleich: usize,
    pub planprobe: bool,
    pub stationen: usize,
    pub biegelinien: usize,
    pub stahltext: String,
    pub bereich: Option<[f64; 2]>,
    pub faktor: f64,
    pub mass: f64,
    pub mitte: Punkt,
    /// Mitte vor dem rein grafischen Geschossversatz, für die Schnitthöhe.
    pub original_z: Option<f64>,
    pub namen: Vec<(Punkt, String)>,
    pub zahlen: Vec<(Punkt, f64, u32)>,
    pub auszug: Option<inspektor::Auszug>,
    /// Resultierende um die geometrische Mitte. Nicht mit den Einzelwerten
    /// an den FE-Knoten in eine gemeinsame Rangfolge bringen.
    pub(super) auflager: Vec<inspektor::Auflagerwert>,
    pub fallnamen: Vec<String>,
    pub beschriftung: Vec<(Punkt, String, u32)>,
}
pub struct Teil {
    pub id: String,
    pub info: String,
    pub ziel: Option<Ziel>,
    pub(super) stelle: Option<messung::Stelle>,
    pub(super) massgebend: Option<usize>,
    pub(super) entfallen: bool,
    pub(super) fach: Option<(usize, usize)>,
    pub(super) werkziel: Option<holzwerk::Auswahl>,
    pub(super) stabziel: Option<usize>,
    pub(super) zuordnung: Vec<String>,
    pub(super) fach_id: Option<String>,
}
pub use ansicht3d::Marke;
impl Szene {
    pub(super) fn teil(&mut self, id: &str, info: String, ziel: Option<Ziel>) -> u32 {
        self.obj.push(Teil {
            id: id.into(),
            info,
            ziel,
            stelle: None,
            massgebend: None,
            entfallen: false,
            fach: None,
            werkziel: None,
            stabziel: None,
            zuordnung: Vec::new(),
            fach_id: None,
        });
        self.obj.len() as u32
    }
    pub(super) fn probe(&mut self, id: u32, stelle: messung::Stelle) {
        self.obj[id as usize - 1].stelle = Some(stelle);
    }
    pub fn objekt(&self, id: u32) -> Option<&Teil> {
        self.obj.get(id.checked_sub(1)? as usize)
    }
    pub(super) fn linie(&mut self, a: Punkt, b: Punkt, c: Rgb, id: u32, w: f32) {
        self.linien.push(([a, b], c, id, w))
    }
    pub(super) fn vier(&mut self, [a, b, c, d]: [Punkt; 4], rgb: Rgb, id: u32) {
        self.flaechen
            .extend([([a, b, c], rgb, id), ([a, c, d], rgb, id)]);
    }
    pub(super) fn marke(
        &mut self,
        p: Punkt,
        id: u32,
        v: Option<Punkt>,
        farbe: Rgb,
        symbol: &'static str,
    ) {
        self.marken.push(Marke {
            p,
            id,
            v,
            farbe,
            symbol,
        });
    }
    pub(super) fn basis(&mut self, p: Punkt, achsen: [Punkt; 3], id: u32) {
        for (i, v) in achsen.into_iter().enumerate() {
            self.marke(
                p,
                id,
                Some(v),
                [ROT, GRUEN, [56, 100, 188]][i],
                ["x", "y", "z"][i],
            );
        }
    }
    pub(super) fn bauteil(
        &mut self,
        t: &Körper,
        id: u32,
        k: &Raum,
        c: Rgb,
    ) -> Result<(Punkt, [Punkt; 3]), String> {
        let koerper = matches!(k.modus, Modus::Koerper | Modus::Karte | Modus::Detail(_))
            || k.modus == Modus::Last && k.vorn;
        if t.flaeche {
            let r = ringe(t)?;
            let rand = super::darstellungsrand(&r)?;
            let d = mal(rand.achsen[2], if koerper { t.b.max(0.) * 0.5 } else { 0. });
            for tr in &rand.dreiecke {
                let q = tr.map(|i| rand.punkte[i]);
                self.flaechen.push((q.map(|p| plus(p, d)), c, id));
                if norm(d) > 0. {
                    self.flaechen.push((q.map(|p| minus(p, d)), c, id));
                }
            }
            for rr in &r {
                self.fang.extend(rr);
                for (&a, &b) in rr.iter().zip(rr.iter().cycle().skip(1)) {
                    if norm(d) > 0. {
                        self.vier(
                            [plus(a, d), plus(b, d), minus(b, d), minus(a, d)],
                            mix(c, RAND, 0.28),
                            id,
                        );
                    }
                    self.linie(plus(a, d), plus(b, d), RAND, id, 1.);
                    if norm(d) > 0. {
                        self.linie(minus(a, d), minus(b, d), RAND, id, 0.9);
                        self.linie(plus(a, d), minus(a, d), RAND, id, 0.85);
                    }
                }
            }
            let tri = rand.dreiecke.first().ok_or("Keine Dreiecke")?;
            let p = mal(
                tri.iter().fold([0.; 3], |q, &i| plus(q, rand.punkte[i])),
                1. / 3.,
            );
            Ok((p, rand.achsen))
        } else {
            let [a, b] = t
                .punkte
                .ok_or("Achse fehlt")?
                .map(|p| plus(p, t.versatz.unwrap_or_default()));
            if norm(minus(a, b)) < 1e-7 {
                return Err("Achse ohne Länge".into());
            }
            self.fang.extend([a, b]);
            if koerper && t.h > 0. && t.b > 0. {
                let prof = profil::kontur(t);
                match prof.and_then(|prof| {
                    self.profil(a, b, &prof, c, id)?;
                    if let Some(obj) = self.obj.get_mut(id as usize - 1) {
                        if !obj.info.contains(prof.name) {
                            obj.info.push_str(&format!(
                                " · {} · {:.1} × {:.1} mm",
                                prof.name,
                                t.b * 1000.,
                                t.h * 1000.
                            ));
                        }
                    }
                    Ok(())
                }) {
                    Ok(()) => {}
                    Err(e) => {
                        self.linie(a, b, ORANGE, id, 2.);
                        return Err(format!("Nur Achse · {e}"));
                    }
                }
            } else {
                self.linie(a, b, c, id, 3.);
            }
            if let Some(g) = t.gelenke {
                for (o, p) in g.into_iter().zip([a, b]) {
                    if o {
                        self.marke(p, id, None, ORANGE, "○");
                    }
                }
            }
            Ok((mitte(a, b), crate::stabschnitt::achsen(minus(b, a))))
        }
    }
    pub(super) fn modell(&mut self, k: &Raum, d: &Daten, wahl: Option<&str>, fall: &str) {
        let s = d.system;
        let mut anschluss = BTreeMap::new();
        let quellen: BTreeMap<_, _> =
            d.p.teile
                .iter()
                .enumerate()
                .map(|(i, t)| (t.token.as_str(), i))
                .collect();
        // In der Raumkarte verdecken Dach und Wandscheiben die belegten
        // Flächen. Nur für diese Ansicht die empfangenden Platten isolieren.
        let raumkarte = k.modus == Modus::Last
            && k.raumkarte
            && k.entwurf.vorschau.is_none()
            && s.raumlasten.is_some();
        let empfaenger = if raumkarte && !k.last_kontext {
            s.raumlasten
                .iter()
                .flat_map(|b| &b.raeume)
                .filter(|r| !r.ausgenommen)
                .flat_map(|r| r.traeger.iter().map(String::as_str))
                .collect::<BTreeSet<_>>()
        } else {
            BTreeSet::new()
        };
        // Fehlende PLAN-Achsen ausschließlich in einer abgeleiteten Sicht ergänzen.
        let hilfe = if !d.p.lokal() && s.teile.iter().any(|t| t.grenzen().is_none()) {
            let mut v = System::quelle(d.p);
            v.regeln(d.p);
            Some(v)
        } else {
            None
        };
        for t in &s.teile {
            if !k.sichtbar(t, wahl) || !empfaenger.is_empty() && !empfaenger.contains(t.id.as_str())
            {
                continue;
            }
            if k.modus == Modus::Karte && k.karte.wandbild(self, &t.id, k.achsen) {
                continue;
            }
            // Das fertig bearbeitete Werkstück übernimmt die sichtbare Oberfläche.
            // Ein zweiter Vollquader würde die Bohrungen wieder verschließen.
            if matches!(k.modus, Modus::Detail(Fach::Holz | Fach::Montage))
                && d.stand.and_then(|s| s.holzwerk.as_ref()).is_some_and(|h| {
                    h.daten
                        .werk
                        .projekt
                        .gruppen
                        .iter()
                        .enumerate()
                        .any(|(i, g)| {
                            k.details.optionen.gruppe.is_none_or(|j| j == i)
                                && g.teile.iter().any(|p| {
                                    p.objekt() == Some(t.id.as_str())
                                        && crate::module::werkbezug_ok(p, s)
                                        && p.basis().is_some()
                                        && p.form_ok()
                                        && p.mass.iter().all(|v| *v > 0. && *v < 1e9)
                                })
                        })
                })
            {
                continue;
            }
            let mut teil = t;
            let mut abgeleitet = false;
            if t.grenzen().is_none() && !t.gesperrt {
                if let Some(v) = hilfe
                    .as_ref()
                    .and_then(|h| quellen.get(t.id.as_str()).and_then(|i| h.teile.get(*i)))
                    .filter(|v| v.id == t.id && v.grenzen().is_some())
                {
                    teil = v;
                    abgeleitet = true;
                }
            }
            if teil.grenzen().is_none() && t.rolle == Rolle::Nichttragend {
                if let Some(q) = quellen.get(t.id.as_str()).map(|i| &d.p.teile[*i]) {
                    if self.referenz(k, d, t, q) {
                        continue;
                    }
                }
            }
            // Öffnungen bleiben wählbar, erhalten aber keinen eigenen Körper.
            if t.grenzen().is_none() {
                if let Some(q) = quellen
                    .get(t.id.as_str())
                    .map(|i| &d.p.teile[*i])
                    .filter(|q| {
                        q.bezug.is_some()
                            && matches!(q.art.as_str(), "Fenster" | "Tür")
                            && q.hoehe > 0.
                    })
                {
                    if let (Some(z), Some(br)) = (s.hoehen.get(&t.geschoss), q.fach.bruestung_m) {
                        let a = [q.a.x, q.a.y, z + br];
                        let b = [q.b.x, q.b.y, z + br + q.hoehe];
                        let rand = crate::polygon::rechteck([a, b]);
                        let id = self.teil(
                            &t.id,
                            format!(
                                "{} · {} · PLAN-Öffnung in {}",
                                t.id,
                                q.art,
                                q.bezug.as_deref().unwrap_or_default()
                            ),
                            None,
                        );
                        for (v, w) in rand.iter().zip(rand.iter().cycle().skip(1)) {
                            self.linie(*v, *w, [37, 124, 159], id, 2.);
                        }
                        self.namen.push((mitte(a, b), t.id.clone()));
                        self.fang.extend(rand);
                        continue;
                    }
                }
            }
            let hue = match t.rolle {
                Rolle::Offen => [225, 176, 93],
                Rolle::Nichttragend => [199, 207, 216],
                Rolle::Ersetzt => [173, 161, 184],
                Rolle::Tragend => {
                    if t.flaeche {
                        [178, 204, 217]
                    } else {
                        [80, 142, 163]
                    }
                }
            };
            let id = self.teil(
                &t.id,
                format!(
                    "{} · {} · {:?}\n{} · b/d {:.3} m{}",
                    t.id,
                    t.geschoss,
                    t.rolle,
                    t.material,
                    t.b,
                    if abgeleitet {
                        " · abgeleitete Geometrie"
                    } else {
                        ""
                    },
                ),
                None,
            );
            let hue = if k.modus == Modus::Karte {
                let (farbe, info) = k.karte.info(&t.id);
                if let Some(a) = self.obj.last_mut() {
                    a.info.push_str(&format!("\n{info}"))
                }
                farbe
            } else {
                hue
            };
            let abschnitte = teil.bogen.as_ref().map(|b| b.zerlegen(teil));
            let teile = match &abschnitte {
                Some(Ok(v)) => v.as_slice(),
                Some(Err(e)) => {
                    self.offen.push(format!("{} · {e}", t.id));
                    continue;
                }
                None => std::slice::from_ref(teil),
            };
            for v in teile {
                match self.bauteil(v, id, k, hue) {
                    Ok((p, b)) => {
                        if anschluss.insert(t.id.as_str(), (p, b)).is_none() {
                            self.namen.push((p, t.id.clone()));
                            if k.achsen {
                                self.basis(p, b, id)
                            }
                        }
                    }
                    Err(e) => self.offen.push(format!("{} · {e}", t.id)),
                }
            }
        }
        if raumkarte && !k.last_kontext {
            self.raumliste(k, d, wahl);
            return;
        }
        if !k.ohne_lager && k.abstand == 0. {
            for (j, l) in s.lager.iter().enumerate() {
                if !k.am_punkt(l.ort, &self.fang) {
                    continue;
                }
                let id = self.teil(
                    "",
                    format!(
                        "Lager {} · {}\nFix {:?} · Federn {:?} · Kontakt {:?}",
                        j + 1,
                        ort(l.ort),
                        l.fix,
                        l.feder,
                        l.kontakt
                    ),
                    Some(Ziel::Lager(j)),
                );
                self.marke(l.ort, id, None, GRUEN, "△");
                self.fang.push(l.ort);
            }
            for (i, t) in s.linienlager.iter().enumerate() {
                if anschluss.contains_key(t.id.as_str()) {
                    let id = self.teil(
                        &t.id,
                        format!(
                            "{} · Linienlager {} · {:.3} m\nFix XYZ {:?} · Federn {:.4?} kN/m²\nFix φXYZ {:?} · Drehfedern {:.4?} kNm/(rad·m)\n{}",
                            t.id,
                            t.name,
                            norm(minus(t.a, t.b)),
                            t.fix,
                            t.feder,
                            t.drehung.fix,
                            t.drehung.feder,
                            t.beleg
                        ),
                        Some(Ziel::Linie(i)),
                    );
                    self.linie(t.a, t.b, GRUEN, id, 4.);
                    self.fang.extend([t.a, t.b]);
                    if k.modus == Modus::Achsen {
                        self.beschriftung.push((
                            mitte(t.a, t.b),
                            format!("{} · {:.3} m", t.name, norm(minus(t.a, t.b))),
                            id,
                        ));
                    }
                }
            }
            for (i, p) in s.auflagerflaechen.iter().enumerate() {
                if !anschluss.contains_key(p.id.as_str()) {
                    continue;
                }
                let Some(e) = p.ecken() else { continue };
                let id = self.teil(
                    &p.id,
                    format!(
                        "{} · {} · {}\n{:.4} × {:.4} m · {:.3} MN/m³\n{}",
                        p.name,
                        p.id,
                        p.text(),
                        p.laenge_m,
                        p.breite_m,
                        p.ks_mn_m3,
                        p.beleg
                    ),
                    Some(Ziel::Polster(i)),
                );
                self.fang.extend(e);
                for j in 0..4 {
                    self.linie(e[j], e[(j + 1) % 4], GRUEN, id, 3.8);
                }
                self.marke(p.mitte, id, None, GRUEN, "▣");
            }
            for (i, t) in s.arme.iter().enumerate() {
                if anschluss.contains_key(t.id.as_str()) || anschluss.contains_key(t.ziel.as_str())
                {
                    match t.punkte(&s.teile) {
                        Ok([a, b]) => {
                            let ziel = if t.ziel.is_empty() {
                                "Lager"
                            } else {
                                t.ziel.as_str()
                            };
                            let id = self.teil(
                                &t.id,
                                format!(
                                    "Starrarm {} · Bezug {} → Ende {}\nr {} · {:.4} m",
                                    i + 1,
                                    ziel,
                                    t.id,
                                    ort(minus(b, a)),
                                    norm(minus(b, a))
                                ),
                                Some(Ziel::Arm(i)),
                            );
                            self.linie(a, b, ORANGE, id, 3.);
                            self.fang.extend([a, b]);
                            if k.modus == Modus::Achsen {
                                self.beschriftung.push((
                                    mitte(a, b),
                                    format!("Arm {} · {:.3} m", i + 1, norm(minus(b, a))),
                                    id,
                                ));
                            }
                        }
                        Err(e) => self.offen.push(format!("Arm {} · {e}", i + 1)),
                    }
                }
            }
            if k.modus == Modus::Achsen {
                for t in &s.teile {
                    if let (Some(b), Some(&(p, _))) = (&t.bettung, anschluss.get(t.id.as_str())) {
                        let info = format!(
                            "{} · Bettung {:.4} MN/m³ · {}\n{}",
                            t.id,
                            b.ks,
                            if b.nur_druck {
                                "Druckkontakt"
                            } else {
                                "linear"
                            },
                            b.quelle
                        );
                        let id = self.teil(&t.id, info, None);
                        self.beschriftung
                            .push((p, format!("Bettung {:.3} MN/m³", b.ks), id));
                    }
                }
            }
        }
        let probe = k.entwurf.vorschau.as_ref();
        if k.modus == Modus::Last || probe.is_some() {
            if k.raumkarte && probe.is_none() && s.raumlasten.is_some() {
                self.raumliste(k, d, wahl);
                return;
            }
            let raumstand = if probe.is_none() {
                crate::lastmanager::pruefen(s, d.p)
            } else {
                Ok(())
            };
            if let Err(e) = &raumstand {
                self.offen.push(format!("Raumlasten ausgeblendet · {e}"))
            }
            if let Some(q) = probe {
                self.lastinfo = Some(format!(
                    "Vorschau · {} · {} · noch nicht übernommen",
                    q.fall,
                    kurz(&q.id)
                ));
            }
            let lasten = s
                .lasten
                .iter()
                .enumerate()
                .filter(|(_, l)| probe.is_none() && l.fall == fall)
                .map(|(j, l)| ((!d.vorschau).then_some(Ziel::Last(j)), l))
                .chain(probe.map(|l| (None, l)));
            for (ziel, l) in lasten {
                if l.raum.is_some() && raumstand.is_err() {
                    continue;
                }
                if l.thermisch && l.id.is_empty() {
                    self.lastinfo = Some(format!(
                        "{} · Temperaturbrand ohne mechanischen Lastvektor · {}",
                        l.fall, l.brandbeleg
                    ));
                    continue;
                }
                let Some(t) = s.teile.iter().find(|t| t.id == l.id) else {
                    self.offen.push(format!("{} · Last ohne Empfänger", l.id));
                    continue;
                };
                if t.rolle != Rolle::Tragend {
                    self.offen.push(format!(
                        "{} · Last erfordert einen tragenden Empfänger",
                        l.id
                    ));
                }
                if !k.sichtbar(t, wahl) {
                    continue;
                }
                let Some(&(p, basis)) = anschluss.get(l.id.as_str()) else {
                    self.offen
                        .push(format!("{} · Last ohne sichtbare Geometrie", l.id));
                    continue;
                };
                let mut v = l.v;
                let mut status = String::new();
                let mut modell = None;
                if let Some(q) = &l.modell {
                    match crate::lastmodelle::erwartung(l, t, d.p) {
                        Ok((key, e)) => {
                            if q.stand != key {
                                status = " · Vorschau · nicht übernommen".into();
                                self.offen
                                    .push(format!("{} · Lastansatz geändert, nur Vorschau", t.id))
                            }
                            v = mal(e.richtung, e.grundwert);
                            if !e.grenzen.is_empty() {
                                status.push_str(&format!(
                                    " · {} Zonen · Summe {:.4?} kN",
                                    e.grenzen.len(),
                                    e.summe_kn
                                ));
                                modell = Some(e)
                            }
                        }
                        Err(e) => {
                            self.offen.push(format!("{} · Lastmodell · {e}", l.id));
                            continue;
                        }
                    }
                }
                if l.eigengewicht {
                    let Some(g) = t.wichte.filter(|g| *g > 0.) else {
                        self.offen.push(format!("{} · Wichte fehlt", t.id));
                        continue;
                    };
                    let a = if t.flaeche {
                        t.b
                    } else {
                        match t.stabwerte() {
                            Ok(q) => q[0],
                            Err(e) => {
                                self.offen.push(format!("{} · {e}", t.id));
                                continue;
                            }
                        }
                    };
                    if a <= 0. {
                        self.offen.push(format!("{} · Querschnitt fehlt", t.id));
                        continue;
                    }
                    v = [0., 0., -g * a];
                }
                if l.lokal {
                    v = std::array::from_fn(|i| (0..3).map(|j| v[j] * basis[j][i]).sum())
                }
                let unit = if l.punkt.is_some() {
                    "kN"
                } else if l.linie.is_some() || !t.flaeche {
                    "kN/m"
                } else {
                    "kN/m²"
                };
                let moment = l.moment.map(|m| {
                    if l.lokal {
                        std::array::from_fn(|i| (0..3).map(|j| m[j] * basis[j][i]).sum())
                    } else {
                        m
                    }
                });
                let zusatz = moment
                    .map(|m| format!("\nM XYZ {m:.4?} kNm"))
                    .unwrap_or_default();
                let id = self.teil(
                    &l.id,
                    format!(
                        "{} · {} · {}{status}{}\nGlobal XYZ {:.4?} {unit}{zusatz}",
                        l.id,
                        l.fall,
                        if l.eigengewicht {
                            "Eigengewicht"
                        } else {
                            "Eingabe"
                        },
                        if l.lokal { " · lokal eingegeben" } else { "" },
                        v,
                    ),
                    ziel,
                );
                self.einheiten.insert(id, unit);
                if let Some(q) = &l.raum {
                    let teil = &mut self.obj[id as usize - 1];
                    teil.info.push_str(&format!(
                        "\n{}\n{}\n{}",
                        q.anzeige(&l.fall),
                        q.rechnung,
                        q.quelle
                    ));
                    teil.fach = q.index.map(|i| (2, i));
                    if !q.kontur.is_empty() {
                        if let Err(e) = self.raumlast(t, l, id, v, k.vorn) {
                            self.offen.push(format!("{} · {e}", l.id));
                        }
                        continue;
                    }
                }
                if t.flaeche
                    && l.punkt.is_none()
                    && l.linie.is_none()
                    && t.bogen.is_none()
                    && !l.thermisch
                {
                    if let Err(e) = self.flaechenlast(t, l, id, v, modell.as_ref()) {
                        self.offen.push(format!("{} · {e}", l.id));
                    }
                    continue;
                }
                let mut platz = vec![(l.punkt.unwrap_or(p), 1.)];
                if let Some(line) = &l.linie {
                    self.linie(line.a, line.b, ROT, id, 2.);
                    platz = (0..=4)
                        .map(|i| {
                            let a = i as f64 / 4.;
                            (
                                plus(line.a, mal(minus(line.b, line.a), a)),
                                1. + a * (line.faktor_b - 1.),
                            )
                        })
                        .collect();
                } else if l.punkt.is_none() && !t.flaeche && t.bogen.is_none() {
                    if let Some([a, b]) = t.punkte {
                        platz = (0..=4)
                            .map(|i| {
                                (
                                    plus(
                                        plus(a, t.versatz.unwrap_or_default()),
                                        mal(minus(b, a), i as f64 / 4.),
                                    ),
                                    1.,
                                )
                            })
                            .collect()
                    }
                }
                for (a, q) in platz {
                    let richtung = mal(v, q);
                    if norm(richtung) <= 1e-12 {
                        continue;
                    }
                    let nummer = if l.linie.is_some() {
                        let nr = self.teil(
                            &l.id,
                            format!(
                                "{} · {} · {}\nGlobal XYZ {richtung:.4?} {unit} · Faktor {q:.3}",
                                l.id,
                                l.fall,
                                ort(a)
                            ),
                            ziel,
                        );
                        self.einheiten.insert(nr, unit);
                        nr
                    } else {
                        id
                    };
                    self.marke(a, nummer, Some(richtung), ROT, "F");
                }
                if let Some(m) = moment.filter(|m| norm(*m) > 1e-12) {
                    self.marke(l.punkt.unwrap_or(p), id, Some(m), ORANGE, "M");
                }
            }
        }
    }

    fn fem(&mut self, k: &Raum, d: &Daten, wahl: Option<&str>, m: &Netz) {
        let f = d.ergebnis().filter(|_| k.modus.result());
        let mut maxu = f.map_or(0., |f| f.u.iter().map(|q| norm(*q)).fold(0., f64::max));
        let mut kurven = vec![];
        let mut feldwerte = vec![];
        if let (Some(f), Modus::U(j)) = (f, k.modus) {
            if !k.nur_knoten && !d.p.bezug.beispiel && !m.staebe.is_empty() {
                if m.iteration.is_some() {
                    self.offen
                        .push("Stabwege im inkrementellen Lauf nur an FE-Knoten".into());
                } else {
                    let mut fehlt = 0;
                    for i in 0..m.staebe.len() {
                        let linie = biegelinie::Linie::neu(m, f, d.fall, i);
                        if let Some(b) = linie {
                            self.biegelinien += 1;
                            maxu = maxu.max(b.maximum());
                            for t in b.innen(j) {
                                feldwerte.push(biegelinie::wert(b.u(t), j));
                            }
                        } else {
                            fehlt += 1;
                            if fehlt <= 4 {
                                self.offen.push(format!(
                                    "{} · E{i} · Feldweg nicht rekonstruierbar, nur FE-Knoten",
                                    m.staebe[i].4
                                ));
                            }
                        }
                        kurven.push(linie);
                    }
                    if fehlt > 4 {
                        self.offen.push(format!(
                            "{} weitere Elemente mit reinen Knotenwerten",
                            fehlt - 4
                        ))
                    }
                }
            }
        }
        let (center, diam) = grenzen(m.punkte.iter().copied());
        self.mitte = center;
        self.mass = diam;
        self.faktor = if f.is_some() && (k.form || matches!(k.modus, Modus::U(_))) {
            if k.faktor > 0. {
                k.faktor
            } else if maxu > 1e-12 {
                (diam * 70. / maxu).clamp(1., 1e6)
            } else {
                1.
            }
        } else {
            0.
        };
        let faktor = self.faktor;
        let punkt = |i: usize| {
            if let Some(f) = f {
                plus(m.punkte[i], mal(f.u[i], faktor * 0.001))
            } else {
                m.punkte[i]
            }
        };
        if k.modus.boden() {
            if let Some(f) = f {
                if let Err(e) = self.boden(k, d, m, f, wahl, punkt) {
                    *self = Self::default();
                    self.offen.push(e);
                }
            }
            return;
        }
        let wert = |i: usize| {
            f.and_then(|f| match k.modus {
                Modus::U(0) => Some(norm(f.u[i])),
                Modus::U(j) => Some(f.u[i][j - 1]),
                Modus::Drehung(j) => Some(f.drehung[i][j]),
                _ => None,
            })
        };
        let stationen = if matches!(k.modus, Modus::Stab(_)) && !k.enden && f.is_some() {
            diagramm::stationen(d, m, self)
        } else {
            Default::default()
        };
        self.stationen = stationen.values().map(Vec::len).sum();
        let mut werte = feldwerte;
        let mut schalenwerte = vec![];
        if let Some(f) = f {
            match k.modus {
                Modus::U(_) | Modus::Drehung(_) => {
                    werte.extend((0..m.punkte.len()).filter_map(wert))
                }
                Modus::Stab(j) => {
                    werte.extend(stationen.values().flatten().map(|q| q.values[j]));
                    for x in &f.enden {
                        werte.extend([-x[j], x[j + 6]])
                    }
                }
                Modus::Schale(j) => {
                    for i in 0..m.schalen.len() {
                        let Some(v) = schalen::lesen(m, f, i, j) else {
                            if matches!(j,13..=15|17..=18) {
                                self.offen.push(format!("E{i} · Schubkontrolle fehlt. Nur vollständige Gegenrechnung aller gezeigten Schalen darstellen. Offene Bauteile im Bericht prüfen."));
                                return;
                            }
                            self.offen.push(if matches!(j,11|12){"Kein vollständiger Netzvergleich. Kontrollnetz einrichten und Gesamtgebäude rechnen.".into()}else{"Für diese Darstellung fehlen Dreiecks- oder Ergebnisdaten.".into()});
                            return;
                        };
                        werte.push(v.wert);
                        schalenwerte.push(v);
                    }
                }
                _ => {}
            }
        }
        let mut peak = 0.0_f64;
        if !werte.is_empty() {
            let mut lo = f64::INFINITY;
            let mut hi = f64::NEG_INFINITY;
            for v in werte {
                lo = lo.min(v);
                hi = hi.max(v)
            }
            self.bereich = Some([lo, hi]);
            peak = hi.abs().max(lo.abs());
        }
        let farbe = |v: f64, peak: f64| {
            if k.modus.betragsskala() {
                betrag(v / peak.max(1e-15))
            } else {
                farbe(v, peak)
            }
        };
        let sichtbar: BTreeSet<_> = d
            .system
            .teile
            .iter()
            .filter(|t| k.sichtbar(t, wahl))
            .map(|t| t.id.as_str())
            .collect();
        let zeigen = |name: &str| {
            if d.p.bezug.beispiel {
                !k.sicht.aus.contains(name) && (!k.solo || wahl == Some(name))
            } else {
                sichtbar.contains(name)
            }
        };
        let mut knoten = BTreeSet::new();
        let mut namen = BTreeSet::new();
        let qual = qualitaet::Feld::fuer(self, m, k.modus);
        let mut sektoren = std::collections::HashMap::new();
        let knotenwert = |z: &mut Self, name: &str, nr: usize, w: f64| {
            let id = z.teil(
                name,
                format!("{name} · K{nr}\n{} · {w:.6}", k.modus.text()),
                None,
            );
            z.probe(id, messung::Stelle::Knoten(nr));
            id
        };
        for (i, (q, _, name)) in m.schalen.iter().enumerate() {
            if !zeigen(name) {
                continue;
            }
            knoten.extend(q.iter().copied());
            let r = q.iter().map(|&a| punkt(a)).collect::<Vec<_>>();
            let p = mal(r.iter().copied().fold([0.; 3], plus), 1. / r.len() as f64);
            if namen.insert(name) {
                self.namen.push((p, name.clone()))
            }
            let mut info = format!("{name} · Schale {i} · Knoten {q:?}");
            let mut col = [192, 214, 224];
            if f.is_some() {
                if let Modus::Schale(j) = k.modus {
                    let v = schalenwerte[i].wert;
                    col = farbe(v, peak);
                    info.push_str(&format!(
                        "\n{} · {v:.5} · {}",
                        k.modus.text(),
                        schalen::quelle(j)
                    ));
                    let detail = schalenwerte[i].detail();
                    if !detail.is_empty() {
                        info.push('\n');
                        info.push_str(&detail);
                    }
                }
                if wert(q[0]).is_some() {
                    for &a in q {
                        info.push_str(&format!(
                            "\nK{a} · {:.6} {}",
                            wert(a).unwrap(),
                            k.modus.text()
                        ));
                    }
                }
            }
            let zelle = qual.as_ref().and_then(|q| q.farbe(i, false, &mut info, m));
            let id = self.teil(name, info, None);
            if let Some((farbe, v)) = zelle {
                col = farbe;
                self.zahlen.push((p, v, id));
            }
            if let (Some(_), Modus::Schale(_)) = (f, k.modus) {
                self.probe(id, messung::Stelle::Schale(i));
                let v = schalenwerte[i];
                let lage = if let Some([a, b]) = v.kante {
                    mitte(punkt(a), punkt(b))
                } else {
                    v.ecke.map_or(p, punkt)
                };
                self.zahlen.push((lage, v.wert, id));
            }
            for j in 1..q.len() - 1 {
                let ix = [0, j, j + 1];
                if wert(q[0]).is_some() {
                    // Knotenwerte an den Ecken, drei Teilflächen pro Dreieck je Knoten.
                    let c = mal(plus(r[0], plus(r[j], r[j + 1])), 1. / 3.);
                    for l in 0..3 {
                        let a = ix[l];
                        let b = ix[(l + 1) % 3];
                        let e = ix[(l + 2) % 3];
                        let id = *sektoren
                            .entry((name, q[a]))
                            .or_insert_with(|| knotenwert(self, name, q[a], wert(q[a]).unwrap()));
                        self.vier(
                            [r[a], mitte(r[a], r[b]), c, mitte(r[a], r[e])],
                            farbe(wert(q[a]).unwrap(), peak),
                            id,
                        );
                    }
                } else {
                    self.flaechen.push((ix.map(|a| r[a]), col, id))
                }
            }
            for (a, b) in r.iter().zip(r.iter().cycle().skip(1)) {
                self.linie(
                    *a,
                    *b,
                    if self.bereich.is_some() {
                        mix(
                            col,
                            RAND,
                            if matches!(k.modus, Modus::Schale(8..=16)) {
                                0.32
                            } else {
                                0.65
                            },
                        )
                    } else {
                        RAND
                    },
                    id,
                    0.7,
                );
            }
            if k.achsen {
                if let Some(b) = m.basis(i, name) {
                    self.basis(p, *b, id);
                }
            }
        }
        if k.modus == Modus::Netz {
            for b in &d.system.verdichtung {
                let Some(v) = b.kreis.as_ref() else { continue };
                if !zeigen(&b.id) {
                    continue;
                }
                let Some(basis) = m
                    .schalen
                    .iter()
                    .enumerate()
                    .find(|(_, (_, _, id))| id == &b.id)
                    .and_then(|(i, _)| m.basis(i, &b.id))
                else {
                    continue;
                };
                let id=self.teil(&b.id,format!("Lokale Verdichtung {} · {} Stufen + {} Kontrolle · Radius {:.3} m · feste Lage im Ausgangsmodell",
                    v.gebiet(), b.stufen,b.zusaetzlich,v.radius_m),None);
                let a = v.mitte;
                let e = v.ende.unwrap_or(a);
                let t = if norm(minus(e, a)) > 1e-8 {
                    einheit(minus(e, a))
                } else {
                    basis[0]
                };
                let x = kreuz(basis[2], t);
                // Kontur in der Quellfläche und bei räumlicher Auswahl ein
                // zweiter Meridian. Die Hilfslinien erzeugen keine Stäbe.
                for dir in [x, basis[2]]
                    .into_iter()
                    .take(if v.raeumlich { 2 } else { 1 })
                {
                    for (o, vor) in [(a, -1.), (e, 1.)] {
                        let punkt = |j| {
                            let w = std::f64::consts::PI * (j as f64) / 16.;
                            plus(
                                o,
                                mal(plus(mal(dir, w.cos()), mal(t, vor * w.sin())), v.radius_m),
                            )
                        };
                        for j in 0..16 {
                            self.linie(punkt(j), punkt(j + 1), ORANGE, id, 1.7);
                        }
                        if v.ende.is_some() {
                            let y = mal(dir, vor * v.radius_m);
                            self.linie(plus(a, y), plus(e, y), ORANGE, id, 1.7);
                        }
                    }
                }
            }
        }
        if matches!(k.modus, Modus::Netz | Modus::Schale(_) | Modus::U(_)) {
            if let Some(plan) = &d.system.schnitte {
                let raumwahl = matches!(k.auswahl, Some(Ziel::Anschlussraum(_)));
                for v in plan.wege.iter().filter(|_| !raumwahl) {
                    if !zeigen(&v.a.id) && !zeigen(&v.b.id) {
                        continue;
                    }
                    match v.bild(m, f, d.fall, faktor) {
                        Ok(([a, b], info)) => {
                            let farbe = [200, 74, 25];
                            let beide = zeigen(&v.a.id) && zeigen(&v.b.id);
                            for (i, p, name) in [(0, a, &v.a.id), (1, b, &v.b.id)] {
                                if !zeigen(name) {
                                    continue;
                                }
                                let id = self.teil(
                                    name,
                                    format!("{} · {}", if i == 0 { "A" } else { "B" }, info),
                                    None,
                                );
                                self.marke(p, id, None, farbe, if i == 0 { "A" } else { "B" });
                                if beide {
                                    // Unterbrochene Messlinie ohne Steifigkeit.
                                    for j in 0..6 {
                                        let x = (i * 6 + j) as f64 / 12.;
                                        let ort = |v: f64| plus(a, mal(minus(b, a), v));
                                        self.linie(ort(x), ort(x + 0.057), farbe, id, 2.1);
                                    }
                                    if i == 1 {
                                        self.beschriftung.push((p, v.name.clone(), id));
                                    }
                                }
                            }
                        }
                        Err(e) => self.offen.push(format!("{} · {e}", v.name)),
                    }
                }
                for (ix, v) in plan.linien.iter().enumerate().filter(|_| !raumwahl) {
                    if !zeigen(&v.id) {
                        continue;
                    }
                    let mut erstes = true;
                    if let Err(e) = v.bild(m, f, faktor, |i, j, [a, b], info| {
                        let key =
                            self.teil(&v.id, info, (!d.vorschau).then_some(Ziel::Schnitt(ix, j)));
                        self.probe(key, messung::Stelle::Schale(i));
                        self.linie(
                            a,
                            b,
                            if j % 2 == 0 {
                                [218, 65, 123]
                            } else {
                                [121, 52, 155]
                            },
                            key,
                            3.8,
                        );
                        if erstes {
                            self.beschriftung.push((a, v.name.clone(), key));
                            erstes = false;
                        }
                    }) {
                        self.offen.push(format!("{} · {e}", v.name));
                    }
                }
                for (ix, v) in plan.ebenen.iter().enumerate() {
                    if matches!(k.auswahl,Some(Ziel::Anschlussraum(i)) if i!=ix) {
                        continue;
                    }
                    if v.kasten.is_some() {
                        let r = match v.raum() {
                            Ok(r) => r,
                            Err(e) => {
                                self.offen.push(e);
                                continue;
                            }
                        };
                        let ziel = (!d.vorschau).then_some(Ziel::Anschlussraum(ix));
                        let mut erstes = true;
                        for (i, (q, _, id)) in m.schalen.iter().enumerate() {
                            if !zeigen(id) {
                                continue;
                            }
                            let ort = |p: Punkt| {
                                if f.is_none() || faktor == 0. {
                                    return p;
                                }
                                let a = m.punkte[q[0]];
                                let [u, w, y] =
                                    [m.punkte[q[1]], m.punkte[q[2]], p].map(|b| minus(b, a));
                                use crate::{polygon::dot, system::kreuz};
                                let n = kreuz(u, w);
                                let gewicht = |z| dot(z, n) / dot(n, n);
                                let e = punkt(q[0]);
                                plus(
                                    e,
                                    plus(
                                        mal(minus(punkt(q[1]), e), gewicht(kreuz(y, w))),
                                        mal(minus(punkt(q[2]), e), gewicht(kreuz(u, y))),
                                    ),
                                )
                            };
                            let mut fehler = None;
                            if let Err(e) = r.segmente(m, i, |t| {
                                let key = self.teil(
                                    id,
                                    format!(
                                        "{} · Anschlussraum · {}\n{} · E{i} · {:.5} m · n {:.4?}",
                                        v.name,
                                        ["+X", "−X", "+Y", "−Y", "+Z", "−Z"][t.side],
                                        id,
                                        norm(minus(t.a_m, t.b_m)),
                                        t.normal
                                    ),
                                    ziel,
                                );
                                if erstes {
                                    self.beschriftung.push((ort(t.a_m), v.name.clone(), key));
                                    erstes = false;
                                }
                                self.linie(ort(t.a_m), ort(t.b_m), [170, 55, 106], key, 3.0);
                            }) {
                                fehler = Some(e);
                            }
                            if let Some(e) = fehler {
                                self.offen.push(e);
                                break;
                            }
                        }
                        if let Some(e) = k.kantenblick.as_ref().filter(|e| {
                            matches!(k.auswahl, Some(Ziel::Anschlussraum(i)) if i==ix)
                                && !d.vorschau
                                && d.ergebnis().is_some()
                                && m.faelle.get(d.fall) == Some(&e.fall)
                                && e.raum == v.name
                                && zeigen(&e.id)
                        }) {
                            // Das Kontrollnetz hat eine eigene Knotennummerierung.
                            // Beide Netze immer unverformt im gemeinsamen Bezug markieren.
                            let key = self.teil(&e.id, e.beschreibung(), ziel);
                            let [a, b] = e.ort;
                            let blau = [14, 61, 206];
                            self.linie(a, b, blau, key, 5.);
                            self.marke(a, key, None, blau, "K");
                            self.marke(b, key, None, blau, "K");
                            self.beschriftung
                                .push((mal(plus(a, b), 0.5), e.label(), key));
                        }
                        for (i, &(a, b, .., ref id)) in m.staebe.iter().enumerate() {
                            if !zeigen(id) {
                                continue;
                            }
                            if let Some([von, bis]) = r.strecke(m.punkte[a], m.punkte[b]) {
                                for t in [von, bis] {
                                    if t == 0. && r.innen(m.punkte[a])
                                        || t == 1. && r.innen(m.punkte[b])
                                    {
                                        continue;
                                    }
                                    let key=self.teil(id,format!("{} · Anschlussraum\n{id} · Stab E{i} · {:.5} m ab K{a}",v.name,t*norm(minus(m.punkte[b],m.punkte[a]))),ziel);
                                    let p = kurven.get(i).copied().flatten().map_or_else(
                                        || plus(punkt(a), mal(minus(punkt(b), punkt(a)), t)),
                                        |z| {
                                            plus(
                                                plus(
                                                    m.punkte[a],
                                                    mal(minus(m.punkte[b], m.punkte[a]), t),
                                                ),
                                                mal(z.u(t), faktor * 0.001),
                                            )
                                        },
                                    );
                                    self.marke(p, key, None, [170, 55, 106], "S");
                                }
                            }
                        }
                        continue;
                    }
                    let n = einheit(v.normale);
                    let h = |i: usize| crate::polygon::dot(minus(m.punkte[i], v.punkt), n);
                    let innen = |x: f64| {
                        if v.einschliessen {
                            x <= 1e-8
                        } else {
                            x < -1e-8
                        }
                    };
                    let mut erstes = true;
                    for (q, _, id) in &m.schalen {
                        if !zeigen(id) {
                            continue;
                        }
                        let mut schnitt = vec![];
                        for (&a, &b) in q.iter().zip(q.iter().cycle().skip(1)) {
                            let (x, y) = (h(a), h(b));
                            if innen(x) != innen(y) {
                                schnitt.push(plus(
                                    punkt(a),
                                    mal(minus(punkt(b), punkt(a)), (x / (x - y)).clamp(0., 1.)),
                                ));
                            }
                        }
                        if let &[a, b] = schnitt.as_slice() {
                            if norm(minus(a, b)) < 1e-8 {
                                continue;
                            }
                            let key = self.teil(
                                id,
                                format!("{} · Gebäudeschnitt\n{} · n {n:.4?}", v.name, id),
                                None,
                            );
                            self.linie(a, b, [68, 80, 183], key, 2.4);
                            if erstes {
                                self.beschriftung.push((a, v.name.clone(), key));
                                erstes = false;
                            }
                        }
                    }
                    for (i, &(a, b, .., ref id)) in m.staebe.iter().enumerate() {
                        let (x, y) = (h(a), h(b));
                        if !zeigen(id) || innen(x) == innen(y) {
                            continue;
                        }
                        let t = (x / (x - y)).clamp(0., 1.);
                        let p = kurven.get(i).copied().flatten().map_or_else(
                            || plus(punkt(a), mal(minus(punkt(b), punkt(a)), t)),
                            |z| {
                                plus(
                                    plus(m.punkte[a], mal(minus(m.punkte[b], m.punkte[a]), t)),
                                    mal(z.u(t), faktor * 0.001),
                                )
                            },
                        );
                        let key = self.teil(
                            id,
                            format!("{} · Gebäudeschnitt\n{} · n {n:.4?}", v.name, id),
                            None,
                        );
                        self.marke(p, key, None, [68, 80, 183], "S");
                        if erstes {
                            self.beschriftung.push((p, v.name.clone(), key));
                            erstes = false;
                        }
                    }
                }
            }
        }
        for (i, (a, b, _, _, name)) in m.staebe.iter().enumerate() {
            if !zeigen(name) {
                continue;
            }
            let (a, b) = (*a, *b);
            knoten.extend([a, b]);
            let (u, v) = (punkt(a), punkt(b));
            let kurve = kurven.get(i).copied().flatten();
            if namen.insert(name) {
                let mitte = kurve.map_or(mitte(u, v), |c| {
                    plus(
                        mitte(m.punkte[a], m.punkte[b]),
                        mal(c.u(0.5), faktor * 0.001),
                    )
                });
                self.namen.push((mitte, name.clone()))
            }
            let mut info = format!("{name} · Stab {i} · K{a} → K{b}");
            let mut paar = wert(a).zip(wert(b));
            if let (Some(f), Modus::Stab(j)) = (f, k.modus) {
                paar = Some((-f.enden[i][j], f.enden[i][j + 6]));
                info.push_str("\nPositives x-Ufer · Endwerte");
            }
            if let Some((x, y)) = paar {
                info.push_str(&format!("\nA {x:.6} · B {y:.6} · {}", k.modus.text()));
            }
            let laenge = qual.as_ref().and_then(|q| q.farbe(i, true, &mut info, m));
            let id = self.teil(name, info, None);
            let basis = crate::stabschnitt::achsen(minus(m.punkte[b], m.punkte[a]));
            if k.achsen {
                self.basis(mitte(u, v), basis, id);
            }
            if let Some((farbe, l)) = laenge {
                self.linie(u, v, farbe, id, 5.);
                self.zahlen.push((mitte(u, v), l, id));
            } else if let (Some(linie), Modus::U(j)) = (kurve, k.modus) {
                // Innere Extremstellen immer als echte Stützstellen einfügen.
                let schritte = (90000 / m.staebe.len().max(1)).clamp(4, 32);
                let mut t = linie.innen(j);
                t.extend((0..=schritte).map(|p| p as f64 / schritte as f64));
                t.sort_by(f64::total_cmp);
                t.dedup_by(|a, b| (*a - *b).abs() < 1e-8);
                self.linie(m.punkte[a], m.punkte[b], [154, 167, 182], id, 1.);
                let mut zuletzt: Option<(Punkt, Rgb, u32)> = None;
                for x in t {
                    let weg = linie.u(x);
                    let stelle = plus(m.punkte[a], mal(minus(m.punkte[b], m.punkte[a]), x));
                    let p = plus(stelle, mal(weg, faktor * 0.001));
                    let mess = biegelinie::wert(weg, j);
                    let col = farbe(mess, peak);
                    let beschreibung=format!("{name} · {} · E{i} · {:.5} m ab K{a}\n{} · {mess:.6}\nu XYZ {weg:.6?} mm · Feldweg aus Endkräften und Knotenwegen",m.faelle[d.fall],x*linie.laenge,k.modus.text());
                    let idx = self.teil(name, beschreibung, None);
                    self.probe(idx, messung::Stelle::Feld(i, x));
                    self.zahlen.push((p, mess, idx));
                    if let Some((alt, c, key)) = zuletzt {
                        let h = mitte(alt, p);
                        self.linie(alt, h, c, key, 4.);
                        self.linie(h, p, col, idx, 4.);
                    }
                    zuletzt = Some((p, col, idx));
                }
            } else if let Some((x, y)) = paar {
                if let Modus::Stab(j) = k.modus {
                    self.linie(u, v, DUNKEL, id, 2.);
                    let faktor = diam * 0.105 * (if k.diagramm > 0. { k.diagramm } else { 1. })
                        / peak.max(1e-15);
                    if let Some(vs) = stationen.get(&i) {
                        diagramm::Diagramm {
                            name,
                            fall: &m.faelle[d.fall],
                            j,
                            basis,
                            spanne: [u, v],
                            peak,
                            faktor,
                        }
                        .zeichnen(self, vs);
                    } else {
                        // Nicht unterstützte Lastverläufe nur an den Enden zeigen.
                        for (ende, (p, w)) in [(u, x), (v, y)].into_iter().enumerate() {
                            let id = self.teil(
                                name,
                                format!(
                                    "{name} · E{i} · {} · {} · {w:.6}",
                                    if ende == 1 { "B" } else { "A" },
                                    k.modus.text()
                                ),
                                None,
                            );
                            self.probe(id, messung::Stelle::Ende(i, ende == 1));
                            let e = plus(
                                p,
                                mal(basis[if j == 1 || j == 5 { 1 } else { 2 }], w * faktor),
                            );
                            self.linie(p, e, farbe(w, peak), id, 3.);
                            self.marke(e, id, None, farbe(w, peak), "•");
                            self.zahlen.push((e, w, id));
                        }
                    }
                } else {
                    let ia = knotenwert(self, name, a, x);
                    let ib = knotenwert(self, name, b, y);
                    self.linie(u, mitte(u, v), farbe(x, peak), ia, 4.);
                    self.linie(mitte(u, v), v, farbe(y, peak), ib, 4.);
                }
            } else {
                self.linie(u, v, DUNKEL, id, 3.);
            }
            if let Some(g) = m.frei.get(&i) {
                for (j, &p) in [u, v].iter().enumerate() {
                    if g[j] {
                        self.marke(p, id, None, ORANGE, "○");
                    }
                }
            }
        }
        for (i, arm) in m.arme.iter().enumerate() {
            if knoten.contains(&arm.ende) || knoten.contains(&arm.bezug) {
                let bezug = if arm.ziel.is_empty() {
                    "Lager"
                } else {
                    arm.ziel.as_str()
                };
                let mut info = format!(
                    "Starrarm {} · Bezug {} K{} → Ende {} K{}\nr {:.6?} m",
                    i + 1,
                    bezug,
                    arm.bezug,
                    arm.id,
                    arm.ende,
                    arm.vektor
                );
                if let Some(kraft) = f.and_then(|f| f.armkraefte.get(i)) {
                    let a = kraft.am_bezug;
                    let b = kraft.am_ende;
                    info.push_str(&format!("\nGlobal · Wirkung des Arms auf die Knoten\nBezug F {:+.5?} kN · M {:+.5?} kNm\nEnde F {:+.5?} kN · M {:+.5?} kNm",&a[..3],&a[3..],&b[..3],&b[3..]));
                }
                let id = self.teil(&arm.id, info, None);
                self.linie(punkt(arm.bezug), punkt(arm.ende), ORANGE, id, 3.);
                knoten.extend([arm.bezug, arm.ende]);
            }
        }
        let mut gemeinsam = BTreeMap::new();
        let polsterknoten = m
            .polster
            .iter()
            .flat_map(|g| g.knoten.iter().map(move |&i| (i, g.index)))
            .collect::<BTreeMap<_, _>>();
        if let (Modus::Reaktion, Some(f)) = (k.modus, f) {
            match crate::polster::bild(d.system, m, f, d.fall) {
                Err(e) => self.offen.push(e),
                Ok(bilder) => {
                    let skala = bilder
                        .iter()
                        .map(|b| {
                            b.wert
                                .max_pressure_kpa
                                .abs()
                                .max(b.wert.min_pressure_kpa.abs())
                        })
                        .fold(0., f64::max)
                        .max(1e-12);
                    for bild in bilder {
                        let p = &d.system.auflagerflaechen[bild.index];
                        if !zeigen(&p.id) {
                            continue;
                        }
                        let w = bild.wert;
                        let info=format!("{} · {} · {}\nRz {:+.4} kN · Mx/My {:+.4?} kNm um die Mitte\nDruck (+) / Zug (−) {:+.4} bis {:+.4} kPa · abgehoben {:.5} m²\nOrdinaten der Pressung in Z, größte Pressung im Betrag {:.4} kPa",p.name,p.id,w.case,w.at_centre[2],&w.at_centre[3..5],w.min_pressure_kpa,w.max_pressure_kpa,w.separation_m2,skala);
                        let ziel = Some(Ziel::Polster(bild.index));
                        let id = self.teil(&p.id, info.clone(), ziel);
                        if !d.vorschau
                            && d.probe.is_none()
                            && !k.schieben
                            && k.huelle.aktiv.is_none()
                            && bild::abstand(p.mitte, k.schnitt) >= -1e-8
                            && k.sicht.box3d.is_none_or(|[a, b]| {
                                (0..3)
                                    .all(|j| p.mitte[j] >= a[j] - 1e-8 && p.mitte[j] <= b[j] + 1e-8)
                            })
                        {
                            self.auflager.push(inspektor::Auflagerwert {
                                id,
                                name: p.name.clone(),
                                fall: d.fall,
                                wert: w.at_centre,
                            });
                        }
                        let e = p.ecken().unwrap();
                        for j in 0..4 {
                            self.linie(e[j], e[(j + 1) % 4], GRUEN, id, 3.8);
                        }
                        if let Some(angriff) = w.centroid_m {
                            self.marke(angriff, id, Some([0., 0., w.at_centre[2]]), GRUEN, "R");
                        }
                        self.beschriftung.push((
                            p.mitte,
                            format!("{} · {:+.2} kN", p.name, w.at_centre[2]),
                            id,
                        ));
                        for (x, q, offen) in bild.zellen {
                            let h = 0.45 * p.laenge_m.min(p.breite_m) / skala;
                            let r = std::array::from_fn(|j| plus(x[j], [0., 0., q[j] * h]));
                            let v = q.iter().sum::<f64>() / 3.;
                            let name = if offen {
                                "abgehoben".into()
                            } else {
                                format!("Eckdrücke {q:+.4?} kPa · Mittel {v:+.4} kPa")
                            };
                            let nr = self.teil(&p.id, format!("{info}\n{name}"), ziel);
                            let col = if offen { ORANGE } else { farbe(v, skala) };
                            self.flaechen.push((r, col, nr));
                            for j in 0..3 {
                                self.linie(r[j], r[(j + 1) % 3], col, nr, 1.8);
                                if q[j].abs() > 1e-10 {
                                    self.linie(x[j], r[j], farbe(q[j], skala), nr, 1.2);
                                }
                            }
                        }
                    }
                }
            }
            if !d.system.linienlager.is_empty() {
                match crate::linienlager::bild(d.system, m, f) {
                    Ok((linien, ecken)) => {
                        for l in linien {
                            if !zeigen(&l.id) {
                                continue;
                            }
                            let id=self.teil(&l.id,format!("{} · {} · eindeutiger Linienanteil XYZ {:+.5?} kN\nReines Drehmoment {:+.5?} kNm · mit Hebelarm um Null {:+.5?} kNm\nGemeinsame Fixierungen stehen separat am jeweiligen Knoten.",l.id,l.name,l.r,l.drehmoment,l.um_null),None);
                            for e in l.knoten.windows(2) {
                                self.linie(punkt(e[0]), punkt(e[1]), GRUEN, id, 3.8);
                            }
                        }
                        for (i, j, w) in ecken {
                            let text = gemeinsam.entry(i).or_insert_with(String::new);
                            text.push_str(&format!(
                                "\n{} · gemeinsame Fixierung {w:+.5} {} (einmal)",
                                ["X", "Y", "Z", "φx", "φy", "φz"][j],
                                if j < 3 { "kN" } else { "kNm" }
                            ));
                        }
                    }
                    Err(e) => self.offen.push(e),
                }
            }
        }
        for &i in &knoten {
            let p = m.punkte[i];
            if f.is_none() {
                self.fang.push(p);
            }
            if k.modus == Modus::Netz || wert(i).is_some() {
                let mut text = format!("K{i} · {}", ort(p));
                if let Some(f) = f {
                    text.push_str(&format!(
                        "\nu {:.5?} mm · φ {:.6?} rad",
                        f.u[i], f.drehung[i]
                    ));
                }
                let id = self.teil("", text, None);
                if k.modus == Modus::Netz && k.knotennamen {
                    self.beschriftung.push((punkt(i), format!("K{i}"), id));
                }
                if let Some(v) = wert(i) {
                    self.probe(id, messung::Stelle::Knoten(i));
                    self.zahlen.push((punkt(i), v, id));
                }
                self.marke(
                    punkt(i),
                    id,
                    None,
                    wert(i).map_or(DUNKEL, |v| farbe(v, peak)),
                    "·",
                );
            }
        }
        if !k.ohne_lager || k.modus == Modus::Reaktion {
            for (j, &i) in m
                .lager
                .iter()
                .enumerate()
                .filter(|(_, i)| knoten.contains(*i))
            {
                let flaeche = polsterknoten.get(&i);
                if flaeche.is_some()
                    && m.fix.get(&i).is_none_or(|a| !a.iter().any(|x| *x))
                    && m.federn.get(&i).is_none_or(|a| a.iter().all(|x| *x == 0.))
                {
                    continue;
                }
                let mut info = format!(
                    "{} K{i} · {}\nFix {:?} · Feder {:?}",
                    if flaeche.is_some() {
                        "Z ist bereits im Auflagerfeld enthalten · FE-Anteil"
                    } else if m.verteilt.contains(&i) {
                        VERTEILT
                    } else {
                        "Punktlager"
                    },
                    ort(m.punkte[i]),
                    m.fix.get(&i),
                    m.federn.get(&i)
                );
                let v = f.map(|f| f.lager[j]);
                if let Some(r) = v {
                    info.push_str(&format!("\nR {:.4?} kN · M {:.4?} kNm", &r[..3], &r[3..]));
                }
                if let Some(text) = gemeinsam.get(&i) {
                    info.push_str(text);
                }
                let id = self.teil("", info, None);
                self.marke(punkt(i), id, None, GRUEN, lagerzeichen(m, i));
                if let (Modus::Reaktion, Some([x, y, z, a, b, c])) = (k.modus, v) {
                    self.probe(id, messung::Stelle::Reaktion(i));
                    for (v, col, s) in [
                        ([x, y, if flaeche.is_some() { 0. } else { z }], GRUEN, "R"),
                        ([a, b, c], ORANGE, "M"),
                    ] {
                        if norm(v) > 1e-10 {
                            self.marke(punkt(i), id, Some(v), col, s);
                        }
                    }
                }
            }
        }
        if k.modus == Modus::Knoten {
            for (a, [x, y, z, mx, my, mz]) in m.eingangsvektor(d.fall) {
                if !knoten.contains(&a) {
                    continue;
                }
                let id = self.teil(
                    "",
                    format!("K{a} · F {:.4?} kN · M {:.4?} kNm", [x, y, z], [mx, my, mz]),
                    None,
                );
                for (v, c, s) in [([x, y, z], ROT, "F"), ([mx, my, mz], ORANGE, "M")] {
                    if norm(v) > 1e-12 {
                        self.marke(punkt(a), id, Some(v), c, s)
                    }
                }
            }
        }
    }
    pub fn neu(k: &Raum, d: &Daten, wahl: Option<&str>, fall: &str) -> Self {
        let mut z = Self::default();
        z.plan_y = d.p.pfad.is_some() && !d.p.bezug.beispiel;
        if k.modus == Modus::Karte {
            z.fachfarben = true;
            z.modell(k, d, wahl, fall);
            if !k.solo && k.filter.is_empty() {
                k.karte.grund(&mut z, d, k);
            }
            z.offen.extend_from_slice(k.karte.offen());
        } else if let Modus::Detail(f) = k.modus {
            z.detailbild(k, d, wahl, fall, f)
        } else if k.modus == Modus::Bewehrung {
            z.bewehrung(k, d, wahl)
        } else if let Some(m) = d
            .netz
            .filter(|_| !matches!(k.modus, Modus::Koerper | Modus::Achsen | Modus::Last))
        {
            if let Some(a) = k.huelle.aktiv.as_ref().filter(|_| k.modus.result()) {
                if let Err(e) = z.huellbild(k, d, m, a, wahl) {
                    z = Self {
                        plan_y: z.plan_y,
                        ..Self::default()
                    };
                    z.offen.push(e);
                }
            } else if k.modus == Modus::Eigen {
                if let Err(e) = z.eigen(k, d, wahl, m) {
                    z.offen.push(e)
                }
            } else {
                z.fem(k, d, wahl, m);
                if let Some(a) = k.tragweg.as_ref().filter(|_| k.modus == Modus::Netz) {
                    let id = z.teil(&a.teil, a.titel.clone(), None);
                    for &[i, j] in &a.linien {
                        if let (Some(&x), Some(&y)) = (m.punkte.get(i), m.punkte.get(j)) {
                            z.linie(x, y, ORANGE, id, 4.);
                        }
                    }
                    for &i in &a.punkte {
                        if let Some(&x) = m.punkte.get(i) {
                            z.marke(x, id, None, ORANGE, "K");
                            if a.punkte.len() <= 10 {
                                z.beschriftung.push((x, format!("K{i}"), id));
                            }
                        }
                    }
                    if let Some((p, [a, b, c, u, v, w])) = a.kraft {
                        if norm([a, b, c]) > 1e-10 {
                            z.marke(p, id, Some([a, b, c]), ROT, "F");
                        }
                        if norm([u, v, w]) > 1e-10 {
                            z.marke(p, id, Some([u, v, w]), ORANGE, "M");
                        }
                    }
                } else if k.modus == Modus::Netz && k.weg_lager {
                    z.verbindung(m, wahl);
                }
            }
        } else {
            z.modell(k, d, wahl, fall);
        }
        if let (Some(Ziel::Anschlussraum(i)), Some(id)) = (k.auswahl, wahl) {
            if let Some(v) = d
                .system
                .schnitte
                .as_ref()
                .and_then(|p| p.ebenen.get(i))
                .filter(|v| v.kasten.is_some())
            {
                if let Ok(r) = v.raum() {
                    let key=z.teil(id,format!("{} · räumlicher Bezug vor Verformung\nMitte {:.5?} m · Halbmaße {:.5?} m",v.name,r.mitte,r.halb.unwrap_or_default()),Some(Ziel::Anschlussraum(i)));
                    for j in 0..8 {
                        for e in [1, 2, 4] {
                            if j & e == 0 {
                                z.linie(r.ecke(j), r.ecke(j | e), ORANGE, key, 1.4);
                            }
                        }
                    }
                    z.marke(r.mitte, key, None, ORANGE, "P");
                    if k.modus == Modus::Netz {
                        for b in &d.system.verdichtung {
                            if b.id != v.name || !b.raumzugabe_m.is_some_and(|x| x > 0.) {
                                continue;
                            }
                            if let Ok(Some(zone)) = b.raum(d.system.schnitte.as_ref()) {
                                let zusatz=z.teil(id,format!("{} · Bereich der lokalen Verdichtung\nÄußere Halbmaße {:.4?} m · {} Stufen und {} zusätzliche im Kontrollnetz",
                                    v.name,zone.halb.unwrap_or_default(),b.stufen,b.zusaetzlich),Some(Ziel::Anschlussraum(i)));
                                for j in 0..8 {
                                    for e in [1, 2, 4] {
                                        if j & e == 0 {
                                            z.linie(
                                                zone.ecke(j),
                                                zone.ecke(j | e),
                                                [0, 129, 148],
                                                zusatz,
                                                1.4,
                                            );
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        z.unterschiede(k, wahl);
        z.spreizen(d, k.abstand);
        (z.mitte, z.mass) = grenzen(
            z.flaechen
                .iter()
                .flat_map(|x| x.0)
                .chain(z.linien.iter().flat_map(|x| x.0))
                .chain(z.marken.iter().map(|a| a.p)),
        );
        z.pfeile_vorn = k.vorn;
        if !k.vorn
            && (matches!(k.modus, Modus::Last | Modus::Knoten | Modus::Reaktion)
                || matches!(k.modus, Modus::Detail(Fach::Grund | Fach::Montage))
                || k.entwurf.vorschau.is_some())
        {
            z.vektoren(if k.pfeilfaktor > 0. {
                k.pfeilfaktor
            } else {
                1.
            });
            (z.mitte, z.mass) = grenzen(
                z.flaechen
                    .iter()
                    .flat_map(|x| x.0)
                    .chain(z.linien.iter().flat_map(|x| x.0))
                    .chain(z.marken.iter().map(|m| m.p)),
            );
        }
        if let Some(grenzen) = k.sicht.box3d {
            z.boxen(
                grenzen,
                matches!(k.modus, Modus::Koerper | Modus::Karte | Modus::Detail(_)),
                k.modus == Modus::Bewehrung,
            );
            (z.mitte, z.mass) = self::grenzen(
                z.flaechen
                    .iter()
                    .flat_map(|x| x.0)
                    .chain(z.linien.iter().flat_map(|x| x.0))
                    .chain(z.marken.iter().map(|a| a.p)),
            );
        }
        z.ordnen(k.modus);
        z.auszug = inspektor::Auszug::neu(&z, k, d);
        z.titel =
            d.p.teile
                .iter()
                .filter(|t| t.token.chars().count() > 19)
                .map(|t| (t.token.clone(), bezeichnung(&t.token, &t.art)))
                .collect();
        z.rahmen = ansicht3d::kamerarahmen(&z.bildfeld());
        if let Some(schnitt) = k.schnitt.filter(|_| {
            !k.schieben
                && matches!(
                    k.modus,
                    Modus::Koerper | Modus::Bewehrung | Modus::Karte | Modus::Detail(_)
                )
        }) {
            z.kappen(schnitt, k.modus == Modus::Bewehrung);
        }
        z
    }
}
/// Große Netze verwenden äußere Stützpunkte anstelle aller Elementduplikate
/// zum Einpassen. Der Renderer und die Trefferprüfung behalten alle Elemente.
pub use ansicht3d::grenzen;
impl ansicht3d::Gruppe for Teil {
    fn gruppe(&self) -> &str {
        &self.id
    }
}
impl Szene {
    pub(super) fn bildfeld(&self) -> ansicht3d::Szene<'_> {
        ansicht3d::Szene {
            herkunft: if self.plan_y {
                ansicht3d::Herkunft::PlanYAbwaerts
            } else {
                ansicht3d::Herkunft::ZOben
            },
            mitte: self.mitte,
            mass: self.mass,
            rahmen: &self.rahmen,
            flaechen: &self.flaechen,
            linien: &self.linien,
            marken: &self.marken,
            obj: &self.obj,
            fachfarben: self.fachfarben
                || self.stahlzahl > 0
                || self.marken.iter().any(vektoren::raeumlich),
            direktfarbe: self.bereich.is_some() || !self.raumfarben.is_empty(),
        }
    }
}
pub fn farbe(v: f64, peak: f64) -> Rgb {
    mix(
        [219, 232, 237],
        if v < 0. { [31, 90, 177] } else { [215, 59, 42] },
        (v.abs() / peak.max(1e-15)) as f32,
    )
}

pub fn betrag(v: f64) -> Rgb {
    let skala = [
        [49, 86, 151],
        [20, 157, 179],
        [96, 198, 154],
        [255, 205, 80],
        [211, 59, 46],
    ];
    let t = v.clamp(0., 1.) * 4.;
    let i = (t as usize).min(3);
    mix(skala[i], skala[i + 1], (t - i as f64) as f32)
}
