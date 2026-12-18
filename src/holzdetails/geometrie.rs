//! Geometrische Grenzen der einzelnen Regeln. Abstände entlang +x in mm.
use super::*;
use verstaerkung::Zone;
#[derive(Clone, Copy, Debug, Serialize)]
pub(super) struct Masse {
    pub a: f64,
    pub hd: f64,
    pub d: f64,
    pub oben: f64,
    pub unten: f64,
    pub lv: f64,
    pub la: f64,
    pub rand: [f64; 2],
    pub lz: Option<f64>,
}
impl Loch {
    pub fn a(&self) -> f64 {
        if self.form == Form::Rund {
            self.hd_mm
        } else {
            self.a_mm
        }
    }
    pub fn rand(&self) -> [f64; 2] {
        let x = self.mitte_m * 1000.;
        let w = self.a() * 0.5;
        [x - w, x + w]
    }
    pub fn masse(&self, b: &Basis, v: &Stab, index: usize) -> Masse {
        let [l, r] = self.rand();
        let a = self.a();
        let hd = self.hd_mm;
        Masse {
            a,
            hd,
            d: if self.form == Form::Rund {
                hd
            } else {
                a.hypot(hd)
            },
            oben: b.h - self.unten_mm - hd,
            unten: self.unten_mm,
            lv: (l + v.ueberstand_mm[0]).min(b.l + v.ueberstand_mm[1] - r),
            la: b
                .auflager
                .iter()
                .map(|p| (l - p.x_mm).max(p.x_mm - r))
                .fold(f64::INFINITY, f64::min),
            rand: [l, r],
            lz: v
                .oeffnungen
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != index)
                .map(|(_, x)| {
                    let [a, b] = x.rand();
                    (l - b).max(a - r)
                })
                .min_by(f64::total_cmp),
        }
    }
    fn pruefen(&self, b: &Basis, m: Masse) -> R<()> {
        if !gueltig(m.a)
            || !gueltig(m.hd)
            || !gueltig(m.oben)
            || !gueltig(m.unten)
            || !self.mitte_m.is_finite()
            || m.rand[0] <= 0.
            || m.rand[1] >= b.l
        {
            return Err(
                "Öffnungsbreite, Höhe, Restgurte und Lage innerhalb der FEM-Achse prüfen.".into(),
            );
        }
        let rund = self.form == Form::Rund;
        if !rund && !(0.0..=m.a.min(m.hd) * 0.5).contains(&self.radius_mm) {
            return Err("Der Eckradius muss in Breite und Höhe passen.".into());
        }
        if self.rund_reduktion && (!rund || !b.de() || m.d <= 50.) {
            return Err("Der Faktor 0,7 für den Schubanteil ist hier nur für runde Durchbrüche nach DIN-NA vorgesehen.".into());
        }
        if !(self.k_sigma == 0. && self.k_tau == 0.
            || zuschlag(self.k_sigma) && zuschlag(self.k_tau) && beleg(&self.randbeleg))
        {
            return Err("Für örtliche Spannungsspitzen beide Faktoren ≥ 1 und den Beleg angeben oder beide Faktoren offen lassen.".into());
        }
        let innen = self.verstaerkung.innen();
        let aktiv = self.verstaerkung.aktiv();
        self.verstaerkung.pruefen(b, m.zone(rund))?;
        let (lv, lz, la, hg, a, hd, r) = if b.de() {
            if self.projekt.is_some() {
                return Err(
                    "Österreichische Projektansätze nicht gemeinsam mit dem DIN-NA verwenden."
                        .into(),
                );
            }
            if m.d <= 50. {
                if aktiv {
                    return Err("Bis 50 mm lichtem Maß wird hier ausschließlich der Nettoquerschnitt ohne Verstärkungsansatz behandelt.".into());
                }
                return Ok(());
            }
            if !aktiv {
                if !b.bsh || b.nk == 3 || !self.ohne_planquerzug {
                    return Err("NA.6.7 · Unverstärkt nur bei Brettschichtholz in NK 1 oder 2 und ohne planmäßigen Querzug.".into());
                }
                (
                    b.h,
                    (1.5 * b.h).max(300.),
                    b.h * 0.5,
                    b.h * 0.35,
                    b.h * 0.4,
                    b.h * 0.15,
                    15.,
                )
            } else {
                (
                    b.h,
                    b.h.max(300.),
                    b.h * 0.5,
                    b.h * 0.25,
                    b.h.min(2.5 * m.hd),
                    b.h * if innen { 0.3 } else { 0.4 },
                    15.,
                )
            }
        } else {
            let p = self
                .projekt
                .as_ref()
                .ok_or("Das österreichische Projektmodell für diesen Durchbruch fehlt.")?;
            p.pruefen(true)?;
            if ![
                p.lv_min_mm,
                p.lz_min_mm,
                p.la_min_mm,
                p.gurt_min_mm,
                p.a_max_mm,
                p.hd_max_mm,
            ]
            .into_iter()
            .all(gueltig)
                || !rund && !gueltig(p.r_min_mm)
            {
                return Err("Alle Mindest- und Höchstmaße nach dem Projektbeleg eingeben.".into());
            }
            (
                p.lv_min_mm,
                p.lz_min_mm,
                p.la_min_mm,
                p.gurt_min_mm,
                p.a_max_mm,
                p.hd_max_mm,
                p.r_min_mm,
            )
        };
        if m.lv + TOL < lv || m.la + TOL < la || m.lz.is_some_and(|x| x + TOL < lz) {
            return Err(format!("Licht am Ende mindestens {lv:.1} mm, zur Lagerachse {la:.1} mm und zwischen Öffnungen {lz:.1} mm einhalten."));
        }
        if m.oben.min(m.unten) + TOL < hg
            || m.a > a + TOL
            || m.hd > hd + TOL
            || !rund && self.radius_mm + TOL < r
        {
            return Err(format!("Restgurte mindestens {hg:.1} mm, Breite höchstens {a:.1} mm und Höhe höchstens {hd:.1} mm. Bei Rechtecken Eckradius mindestens {r:.1} mm."));
        }
        Ok(())
    }
}
impl Masse {
    pub fn zone(&self, rund: bool) -> Zone {
        Zone::Loch {
            a: self.a,
            hd: self.hd,
            min: self.oben.min(self.unten),
            max: self.oben.max(self.unten),
            rund,
        }
    }
}
impl Kerbe {
    pub fn lager<'a>(&self, b: &'a Basis, index: usize) -> R<&'a Auflager> {
        let p = if index == 0 {
            b.auflager.first()
        } else {
            b.auflager.last()
        };
        p.filter(|p| p.name == self.kontakt).ok_or(
            "Die Ausklinkung muss dem äußersten z-Auflager am gewählten Ende zugeordnet sein."
                .into(),
        )
    }
    pub fn ecke(&self, p: &Auflager, index: usize) -> f64 {
        p.x_mm + if index == 0 { self.x_mm } else { -self.x_mm }
    }
    pub fn ende(&self, b: &Basis, p: &Auflager, index: usize) -> f64 {
        self.ecke(p, index) + if index == 0 { 1. } else { -1. } * self.i * (b.h - self.hef_mm)
    }
    fn pruefen(&self, b: &Basis, index: usize) -> R<[f64; 2]> {
        let p = self.lager(b, index)?;
        if !gueltig(self.hef_mm)
            || self.hef_mm >= b.h
            || !gueltig(self.x_mm)
            || self.x_mm + TOL < 0.5 * p.laenge_mm
            || !(self.i == 0. || (0.001..=1000.).contains(&self.i))
        {
            return Err("Resthöhe, Ausklinkungslänge ab Lagerachse und Neigung kontrollieren. Die Ecke muss außerhalb der Auflagerfläche liegen.".into());
        }
        if self.i > 0. && b.de() && (1. / self.i).atan().to_degrees() > 24. + 1e-8 {
            return Err(
                "NCI zu 6.4.2 · Bei der Voute den Faseranschnitt auf 24° begrenzen.".into(),
            );
        }
        if self.na62 && (!b.de() || !self.gegenseite || self.x_mm >= self.hef_mm) {
            return Err("NA.62 ist nur auf der Gegenseite bei x < hef zulässig.".into());
        }
        if self.kerbfaktor != 0. && (!zuschlag(self.kerbfaktor) || !beleg(&self.kerbbeleg)) {
            return Err(
                "Für den belegten Kerbspannungsansatz einen Faktor ≥ 1 und eine Quelle angeben."
                    .into(),
            );
        }
        let tief = b.h - self.hef_mm;
        let v = &self.verstaerkung;
        v.pruefen(b, Zone::Kerbe { tiefe: tief })?;
        if b.de() {
            if self.projekt.is_some() {
                return Err("Zur deutschen Ausklinkung gehört kein separates österreichisches Projektmodell.".into());
            }
            if b.nk == 3 && !v.aktiv() {
                return Err("NCI zu 6.5.1 · Nutzungsklasse 3 erfordert eine Verstärkung.".into());
            }
            if v.aktiv() && (self.gegenseite || self.i > 0.) {
                return Err(
                    "NA.6.8.3 gilt hier nur für rechtwinklige Ausklinkungen auf der Auflagerseite."
                        .into(),
                );
            }
        } else if v.aktiv() {
            self.projekt
                .as_ref()
                .ok_or("Belegtes österreichisches Verstärkungsmodell ergänzen.")?
                .pruefen(false)?
        } else if self.projekt.is_some() {
            return Err("Bei der unverstärkten EC5-Ausklinkung das nicht verwendete Verstärkungsmodell entfernen.".into());
        }
        let ende = self.ende(b, p, index) + if index == 0 { 1. } else { -1. } * v.rand();
        if ende <= 0. || ende >= b.l {
            return Err("Die Ausklinkung einschließlich Voute oder Verstärkung muss innerhalb des Trägers enden.".into());
        }
        Ok(if index == 0 { [0., ende] } else { [ende, b.l] })
    }
}
impl Projekt {
    fn pruefen(&self, moment: bool) -> R<()> {
        if !beleg(&self.quelle)
            || !beleg(&self.widerstandsbeleg)
            || !gueltig(self.rd_kn)
            || !normwert(self.cv)
            || if moment {
                !normwert(self.cm_pro_m)
            } else {
                self.cm_pro_m != 0.
            }
        {
            return Err("Österreichisches Projektmodell mit Regel, Kraftfaktor, ggf. Momentenanteil und nachgewiesenem Bemessungswiderstand eingeben.".into());
        }
        Ok(())
    }
}
impl Quer {
    pub fn bereich(&self) -> [f64; 2] {
        let x = self.station_m * 1000.;
        let halbe = 0.5 * self.breite_mm + self.verstaerkung.rand();
        [x - halbe, x + halbe]
    }
    fn pruefen(&self, b: &Basis) -> R<()> {
        if !gueltig(self.breite_mm)
            || !gueltig(self.he_mm)
            || self.he_mm >= b.h
            || !self.station_m.is_finite()
            || !beleg(&self.kraftbeleg)
        {
            return Err("Anschlussbreite, Tiefe ab belastetem Rand und Beleg für die eindeutige Anschlusskraft eingeben.".into());
        }
        if !self.verstaerkung.aktiv() {
            return Err("Hier ist eine Querzugverstärkung erforderlich. Unverstärkte Verbindungen unter Holzanschlüsse prüfen.".into());
        }
        self.verstaerkung
            .pruefen(b, Zone::Quer { he: self.he_mm })?;
        if b.de() {
            if self.projekt.is_some() {
                return Err(
                    "Österreichisches Projektmodell für den DIN-Nachweis entfernen.".into(),
                );
            }
        } else {
            self.projekt
                .as_ref()
                .ok_or("Projektmodell für die österreichische Verstärkung fehlt.")?
                .pruefen(false)?;
        }
        Ok(())
    }
}
impl Stab {
    pub fn braucht_zug(&self, b: &Basis) -> bool {
        self.enden.iter().flatten().any(|a| a.i > 0.)
            || b.de()
                && self
                    .oeffnungen
                    .iter()
                    .enumerate()
                    .any(|(i, a)| !a.verstaerkung.aktiv() && a.masse(b, self, i).d > 50.)
    }
    pub fn pruefen(&self, b: &Basis) -> R<()> {
        if !beleg(&self.detailbeleg) || !self.kraftpfad {
            return Err("Geltung der Detailregeln und Eignung des Bruttomodells einschließlich Kraftpfaden und Lagern belegen.".into());
        }
        if self.enden.iter().all(Option::is_none)
            && self.oeffnungen.is_empty()
            && self.quer.is_empty()
        {
            return Err(
                "Mindestens eine Ausklinkung, eine Öffnung oder einen Queranschluss anlegen."
                    .into(),
            );
        }
        if self.oeffnungen.len() + self.quer.len() > 512 {
            return Err("Mehr als 512 Detailstellen an einem Stab.".into());
        }
        if (self.braucht_zug(b) || self.ft90_k != 0.)
            && (!(0.01..=10.).contains(&self.ft90_k) || !beleg(&self.zugbeleg))
        {
            return Err(
                "Zugfestigkeit quer zur Faser ft,90,k und zugehörigen Materialbeleg angeben."
                    .into(),
            );
        }
        if !self
            .ueberstand_mm
            .iter()
            .all(|v| (0.0..=50000.).contains(v))
        {
            return Err("Freie, unbelastete Holzüberstände ab A und B in mm angeben.".into());
        }
        for p in &b.auflager {
            if p.x_mm + self.ueberstand_mm[0] + TOL < p.laenge_mm * 0.5 + p.rand_mm[0]
                || b.l + self.ueberstand_mm[1] - p.x_mm + TOL < p.laenge_mm * 0.5 + p.rand_mm[1]
            {
                return Err(format!("{} · Die Kontaktlänge und die angesetzten freien Randabstände müssen innerhalb der Holzenden liegen.",p.name));
            }
        }
        let mut bereiche = Vec::new();
        for (i, k) in self.enden.iter().enumerate() {
            let Some(k) = k else { continue };
            let name = format!("Ausklinkung {}", um(i == 0, "A", "B"));
            let bereich = k.pruefen(b, i).map_err(|e| format!("{name} · {e}"))?;
            bereiche.push((name, bereich, Some(k.kontakt.as_str())));
        }
        for (i, h) in self.oeffnungen.iter().enumerate() {
            let name = format!("Öffnung {}", i + 1);
            let masse = h.masse(b, self, i);
            h.pruefen(b, masse).map_err(|e| format!("{name} · {e}"))?;
            let [l, r] = masse.rand;
            let zusatz = h.verstaerkung.rand();
            bereiche.push((name, [l - zusatz, r + zusatz], None));
        }
        for (i, k) in self.quer.iter().enumerate() {
            let name = format!("Queranschluss {}", i + 1);
            k.pruefen(b).map_err(|e| format!("{name} · {e}"))?;
            bereiche.push((name, k.bereich(), None));
        }
        bereiche.sort_by(|a, b| a.1[0].total_cmp(&b.1[0]));
        for (name, [l, r], zulaessig) in &bereiche {
            if *l < 0. || *r > b.l || zulaessig.is_none() && (*l <= TOL || *r >= b.l - TOL) {
                return Err(format!(
                    "{name} · Detail samt Verstärkung passt nicht in den FEM-Stab."
                ));
            }
            for p in &b.auflager {
                if *zulaessig != Some(p.name.as_str())
                    && *r > p.x_mm - p.laenge_mm * 0.5 - TOL
                    && *l < p.x_mm + p.laenge_mm * 0.5 + TOL
                {
                    return Err(format!("{name} schneidet die Lagerfläche {}.", p.name));
                }
            }
        }
        if let Some(pair) = bereiche.windows(2).find(|p| p[0].1[1] + TOL >= p[1].1[0]) {
            return Err(format!(
                "{} und {} einschließlich Verstärkungen trennen.",
                pair[0].0, pair[1].0
            ));
        }
        Ok(())
    }
}
