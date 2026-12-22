//! Fallweise Auswertung. Originale Lastkombination, Schiefstellung und
//! Wechselzuschlag behalten jeweils eigene Einträge und Gegenrichtung.
use super::*;
use befestigung::Daten;
use modell::{Federn, Sammler};
use netz::Last;
use widerstand::{Ansatz, Pruefung};

struct Reihe<'a> {
    fall: &'a Fall,
    dauer: Dauer,
    last: Last,
    sammler: Sammler,
    membran: Vec<[f64; 3]>,
}
impl Wand {
    pub(super) fn vorbereiten(
        &self,
        g: &Geometrie,
        t: &Körper,
        n: &National,
        de: bool,
    ) -> R<Vec<Daten>> {
        let frei = netz::frei(g, &self.aussparungen)?;
        if self.tafeln.is_empty() || self.tafeln.len() > 64 {
            return Err("Eine bis 64 einzeln verankerte Tafeln eintragen.".into());
        }
        let mut vorher = 0.;
        let mut namen = BTreeSet::new();
        let mut daten = vec![];
        for q in &self.tafeln {
            if q.name.trim().is_empty()
                || !namen.insert(q.name.trim())
                || !pos(q.bis_m - q.von_m)
                || q.von_m < vorher - EPS
            {
                return Err("Tafeln eindeutig benennen und ohne Überschneidungen von links nach rechts anordnen.".into());
            }
            if !frei
                .iter()
                .any(|a| q.von_m >= a[0] - EPS && q.bis_m <= a[1] + EPS)
            {
                return Err(format!("{} · Die Tafel läuft durch eine Öffnung oder über den Wandrand hinaus. Nur geschlossene Vollhöhenfelder ansetzen.",q.name));
            }
            daten.push(
                befestigung::vorbereiten(self, q, n, g, t.b * 1000., de)
                    .map_err(|e| format!("{} · {e}", q.name))?,
            );
            vorher = q.bis_m;
        }
        Ok(daten)
    }

    pub(super) fn rechnen(&self, e: &Eingabe, s: &System, run: &str, f: Fem) -> R<Value> {
        let t = self.basis(e, s, run)?;
        let (m, l) = f.ok_or("Bestätigte lineare Gesamt-FEM öffnen.")?;
        if m.innenrotation {
            return Err(crate::schalenexport::FELDGRENZE.into());
        }
        let n = s.norm.as_ref().ok_or("Lastklassifizierung fehlt.")?;
        if self.key(e, run) != self.stand {
            return Err(
                "Geänderte Wand, nationale Angaben oder Systemstand erneut prüfen und bestätigen."
                    .into(),
            );
        }
        if m.regelstand != hash(&(n, &m.design, &s.kombinationen))
            || l.faelle.len() != m.faelle.len()
            || m.iteration.is_some()
            || m.material.get(&t.id) != Some(&[t.e_gpa * 1e6, t.nu.ok_or("Querdehnzahl fehlt.")?])
        {
            return Err("Ersatzschale, Kombinationen oder Rechenstand widersprüchlich.".into());
        }
        m.pruefen()?;
        let de = e.land == "DE";
        let a = self.national(de)?;
        let g = netz::geometrie(t, m)?;
        let b = g.grenzen[1];
        let h = g.grenzen[3] * 1000.;
        let daten = self.vorbereiten(&g, t, &a, de)?;
        let k = modell::steif(self, &daten, &a)?;
        let mut offen = BTreeSet::<String>::new();
        if e.probe {
            offen.insert("Synthetische Prüfannahmen ohne Projektgeltung.".into());
        }
        if !de {
            offen.insert("AT · Nationale Angaben sind belegpflichtige Projektwerte. Ausgabe 2023 und Eignung von Verfahren A einschließlich der Platten- und Verbindungsregeln fachlich abgleichen.".into());
        }
        if !s.kombinationen.is_empty() {
            offen.insert(
                "Freie Kombinationen außerhalb der klassifizierten Lastfälle gesondert beurteilen."
                    .into(),
            );
        }
        if !n.equ {
            offen.insert("Gesamtgleichgewicht EQU ist nicht Teil dieses Lastansatzes. Stand- und Lagesicherheit ergänzen.".into());
        }
        if !self.ohne_auftriebsgutschrift && !n.equ {
            return Err("Für eine Entlastung der Zuganker durch Auflast die Gleichgewichtskombinationen ergänzen.".into());
        }
        if g.ringe.len() > 1 || g.ringe[0].len() != 4 || !self.aussparungen.is_empty() {
            offen.insert("Öffnungen · Vollhöhenfelder und Lastübertragung über den Sammler berücksichtigt. Laibungen, örtliche Stürze, Brüstungen und Anschlüsse außerhalb der Tafeln gesondert prüfen.".into());
        }
        if !self.aussparungen.is_empty() {
            offen.insert("Ergänzende Aussparungen vermindern die angesetzten Tafelflächen. Ihre Auswirkung auf die Steifigkeit der globalen FEM separat nachführen.".into());
        }
        let anz = m.design.len();
        if anz.saturating_mul(g.felder.len()) > 90000
            || anz.saturating_mul(daten.iter().map(|r| r.x_mm.len()).sum::<usize>()) > 16000
        {
            return Err("Mehr als 90 000 Dreieck-Fall-Paare oder 16 000 Ständer-Fall-Paare. Das Modell fachgerecht in Einzelwände gliedern.".into());
        }
        let mut reihen = vec![];
        let mut arten = BTreeSet::new();
        let mut richtungen = [false; 2];
        let mut kriechen = [0_f64; 2];
        let mut quelle = ["", ""];
        for v in &m.design {
            if !matches!(
                v.kind,
                "ULS_STR" | "ULS_EQU" | "SLS_CHAR" | "SLS_FREQ" | "SLS_QP"
            ) {
                offen.insert(format!("{} · Sonderfall außerhalb des Verfahrens.", v.kind));
                continue;
            }
            let j = m
                .faelle
                .iter()
                .position(|q| q == &v.case)
                .ok_or("Bemessungsfall fehlt im Netz.")?;
            let result = &l.faelle[j];
            let last = netz::last(&g, t, m, result).map_err(|q| format!("{} · {q}", v.case))?;
            let dauer = e.kled(v)?;
            let grund = v
                .factors
                .iter()
                .filter(|(_, r)| r.abs() > 1e-12)
                .map(|(name, &f)| {
                    let b = m
                        .faelle
                        .iter()
                        .position(|q| q == name)
                        .ok_or_else(|| format!("{name} · Grundfall fehlt."))?;
                    if !f.is_finite() || l.faelle[b].mitte.len() != m.schalen.len() {
                        return Err("Ungültige Kombination der Grundfälle.".into());
                    }
                    Ok((f, &l.faelle[b]))
                })
                .collect::<R<Vec<_>>>()?;
            let mut membran = vec![];
            for z in &g.felder {
                let p = result.mitte[z.index];
                for i in 0..3 {
                    let ermittelt = grund
                        .iter()
                        .map(|(f, y)| f * y.mitte[z.index][i])
                        .sum::<f64>();
                    if !nah(p[i], ermittelt) {
                        return Err(format!(
                            "{} · Membrankräfte der Kombination passen nicht zu den Grundfällen.",
                            v.case
                        ));
                    }
                }
                let [x, y, t, ..] = g.drehen(p);
                membran.push([x, y, t]);
            }
            if last.quer_max.iter().any(|f| *f > 1e-5) {
                offen.insert("Biegung oder Querkraft senkrecht zur Wand. Platten, Ständer und ihre Interaktion mit dem Scheibenlastfall gesondert nachweisen.".into());
            }
            if last.v_gegen_kn.iter().all(|&x| x > 1e-5) {
                offen.insert("Gegenläufige Einzelkräfte im selben Kopfquerschnitt. Örtliche Krafteinleitungen und Sammleranschlüsse getrennt absichern.".into());
            }
            if v.kind == "ULS_STR" && last.h_kn.abs() > EPS {
                richtungen[modell::index(last.h_kn)] = true
            }
            let sammler = modell::sammler(self, &daten, &last, b)?;
            if v.kind == "SLS_QP" {
                let i = modell::index(last.h_kn);
                let creep = (last.h_kn * (1. / k[1][i].k_kn_mm - 1. / k[0][i].k_kn_mm)).abs();
                for (j, wert) in [creep, sammler.u_lot_mm * a.holz.kdef]
                    .into_iter()
                    .enumerate()
                {
                    if wert > kriechen[j] {
                        kriechen[j] = wert;
                        quelle[j] = &v.case
                    }
                }
            }
            arten.insert(v.kind);
            reihen.push(Reihe {
                fall: v,
                last,
                dauer,
                sammler,
                membran,
            })
        }
        if ["ULS_STR", "SLS_CHAR", "SLS_FREQ", "SLS_QP"]
            .iter()
            .any(|v| !arten.contains(v))
            || n.equ && !arten.contains("ULS_EQU")
        {
            return Err("STR, gegebenenfalls EQU, charakteristische, häufige und quasi-ständige GZG-Fälle erforderlich.".into());
        }
        if !richtungen.iter().any(|&v| v) {
            return Err("Keine horizontale STR-Scheibenkraft in dieser Wand. Krafteinleitung, Lager und Lastrichtungen prüfen.".into());
        }
        if !richtungen.iter().all(|&v| v) {
            offen.insert("Gegenrichtung im STR-Lauf fehlt. Laststellungen im Tragwerk ergänzen oder die Einseitigkeit nachweisen.".into());
        }
        let modell = Modell {
            w: self,
            d: &daten,
            k: &k,
            n: &a,
            de,
            b,
            h,
            kriechen,
        };
        let (mut faelle, mut eta, mut stelle, mut fehler) = (vec![], 0., String::new(), 0usize);
        let mut ueber = BTreeSet::<String>::new();
        for r in &reihen {
            let gzt = r.fall.kind.starts_with("ULS_");
            let mut varianten = vec![(0., None)];
            if gzt && r.last.druck_kn > EPS {
                let f = r.last.druck_kn / a.schiefstellung_n;
                varianten.extend([(f, None), (-f, None)])
            }
            if wechsellast(r) {
                let gegen = reihen
                    .iter()
                    .filter(|x| wechsellast(x) && x.last.h_kn * r.last.h_kn < 0.)
                    .max_by(|a, b| a.last.h_kn.abs().total_cmp(&b.last.h_kn.abs()));
                if let Some(q) = gegen {
                    let zusatz = varianten
                        .iter()
                        .map(|(imperf, _)| (*imperf, Some(q)))
                        .collect::<Vec<_>>();
                    varianten.extend(zusatz);
                }
            }
            let mut faelle_lokal = vec![];
            for (imperf, gegen) in varianten {
                let (wert, z) = modell
                    .pruefen(r, imperf, gegen)
                    .map_err(|e| format!("{} · {e}", r.fall.case))?;
                offen.extend(z.offen);
                if z.maximum > eta {
                    eta = z.maximum;
                    if let Some(row) = z.werte.iter().max_by(|a, b| a.eta.total_cmp(&b.eta)) {
                        stelle = format!(
                            "{} · {} · {} · {}",
                            r.fall.case,
                            wert["variante"].as_str().unwrap_or(""),
                            row.ort,
                            row.art
                        )
                    }
                }
                for v in z.werte.iter().filter(|v| v.eta > 1.) {
                    fehler += 1;
                    ueber.insert(format!("{} · {}", v.ort, v.art));
                }
                faelle_lokal.push(wert)
            }
            faelle.push(json!({"combination":r.fall,"dauer":r.dauer,"wallActions":r.last,"membrane_kn_m":r.membran,"sammler":r.sammler,"variants":faelle_lokal}));
        }
        let parent = s
            .profile
            .iter()
            .find(|(_, p)| p.ids.contains(&t.id))
            .map_or(&t.id, |(id, _)| id);
        let frei = netz::frei(&g, &self.aussparungen)?;
        Ok(
            json!({"memberId":self.id,"sourceId":parent,"storey":t.geschoss,"section":self.name,"modelMaterial":t.material,
            "equivalentE_gpa":t.e_gpa,"thicknessMm":1000.*t.b,"reviewCurrent":true,"stand":self.stand,
            "mesh":g,"volleHoehe_m":frei,"national":a,"tafelDaten":daten,"stiffness":k,
            "stiffnessOrder":"Zuerst Anfang, Ende, GZT. Darin je H positiv und H negativ. Anteile in der Reihenfolge Befestiger, Rippen, Zuganker, Winkel, Schwelle, Schubplatte.",
            "creepBoundMm":kriechen,"creepCases":quelle,"directions":richtungen,"cases":faelle,
            "eta":eta,"governing":stelle,"open":offen,"exceeded":ueber,"failedChecks":fehler,
            "criteriaMet":fehler==0&&offen.is_empty(),"designApproved":false}),
        )
    }
}

fn wechsellast(r: &Reihe) -> bool {
    r.fall.kind == "ULS_STR"
        && matches!(r.dauer, Dauer::Lang | Dauer::Mittel)
        && r.last.h_kn.abs() > EPS
}
struct Modell<'a> {
    w: &'a Wand,
    d: &'a [Daten],
    k: &'a Federn,
    n: &'a National,
    de: bool,
    b: f64,
    h: f64,
    kriechen: [f64; 2],
}
impl Modell<'_> {
    fn pruefen(&self, r: &Reihe, im: f64, gegen: Option<&Reihe>) -> R<(Value, Pruefung)> {
        let w = self.w;
        let gzt = r.fall.kind.starts_with("ULS_");
        let delta = -0.5 * gegen.map_or(0., |a| a.last.h_kn);
        let f = r.last.h_kn + im + delta;
        let index = modell::index(f);
        let k = &self.k[if gzt { 2 } else { 0 }][index];
        let a = modell::horizontal(
            w,
            self.d,
            k,
            &r.last,
            &r.sammler,
            self.b,
            im,
            gegen.map(|q| &q.last),
        )?;
        let mut z = Pruefung::default();
        let mut tragend = Value::Null;
        let mut gzg = Value::Null;
        let gr = if self.de {
            "DIN-NA (NA.139) und (NA.17)"
        } else {
            "Beleg AT · Schiefstellung und Kopfverschiebung"
        };
        if gzt {
            let dauer = gegen.map_or(r.dauer, |u| u.dauer.min(r.dauer));
            tragend = Ansatz {
                w,
                n: self.n,
                d: self.d,
                de: self.de,
                dauer,
                k,
                kraft: &a,
                vert: &r.sammler,
                last: &r.last,
            }
            .tragend(&mut z)?;
            if gegen.is_none() {
                let u = a.u_mm.abs().max(r.last.spitze_mm);
                z.wert(
                    "Wandkopf",
                    "Horizontale Verformung",
                    gr,
                    u,
                    self.h / self.n.grenze_n,
                    "mm",
                )?;
            }
        } else {
            let u = a.u_mm.abs().max(r.last.spitze_mm);
            let u_ende = u + self.kriechen[0];
            let lot = r.sammler.u_lot_mm + self.kriechen[1];
            let l = if r.sammler.kragarm_mm > r.sammler.spannweite_mm {
                r.sammler.kragarm_mm
            } else {
                r.sammler.spannweite_mm
            };
            let abweichung = if a.u_mm.abs() > 1e-6 {
                Some(100. * (a.u_mm - r.last.u_fem_mm).abs() / a.u_mm.abs())
            } else {
                None
            };
            if r.fall.kind == "SLS_CHAR" {
                z.wert(
                    "Wandkopf",
                    "Anfangsverschiebung",
                    "GZG · Projektgrenze",
                    u,
                    self.h / w.verformung_n,
                    "mm",
                )?;
                z.wert(
                    "Wandkopf",
                    "Endverschiebung",
                    "2.2.3 · ungünstige Kriechschranke",
                    u_ende,
                    self.h / w.endwert_n,
                    "mm",
                )?;
                z.wert(
                    "Rähm",
                    "Lotverformung über Öffnungen und Ständern",
                    "GZG · obere Schranke",
                    lot,
                    l / w.lot_n,
                    "mm",
                )?;
                if let Some(v) = abweichung {
                    z.wert(
                        "Ersatzschale",
                        "Abweichung der Kopfverschiebung",
                        "5.3 (2)P · Projekttoleranz",
                        v,
                        w.toleranz_prozent,
                        "%",
                    )?;
                    let streu = 100. * r.last.spreizung_mm / a.u_mm.abs();
                    z.wert(
                        "Wandkopf und Fuß",
                        "Abweichung von starrer Verteilung",
                        "Modellannahme · Projekttoleranz",
                        streu,
                        w.toleranz_prozent,
                        "%",
                    )?;
                    if v > w.toleranz_prozent || streu > w.toleranz_prozent {
                        z.offen.insert("Ersatzsteifigkeit oder Kopfverteilung außerhalb der Projekttoleranz. Wand und Anschlüsse im Gesamtmodell anpassen und neu rechnen.".into());
                    }
                } else if r.last.spitze_mm > 1e-4 {
                    z.offen.insert("Verschiebung bei nahezu verschwindender Kopfkraft. Lastumleitung oder Kopplung im Gesamtmodell untersuchen.".into());
                }
            }
            let anteile = k
                .tafel
                .iter()
                .zip(&a.schub_kn)
                .map(|(y, x)| y.nachgiebig_mm_kn.map(|v| v * x))
                .collect::<Vec<_>>();
            gzg = json!({"u_anteile_mm":anteile,"u_fem_mm":r.last.u_fem_mm,"u_fem_max_mm":r.last.spitze_mm,"u_tafeln_mm":a.u_mm,
                 "abweichung_prozent":abweichung,"anfang_max_mm":u,"ende_oben_mm":u_ende,"rahmen_ende_oben_mm":lot})
        }
        let mut variante = if im == 0. {
            "Original".into()
        } else {
            format!("Schiefstellung {im:+.4} kN")
        };
        if let Some(q) = gegen {
            variante = format!("{variante} · 8.1.5 mit 50 % Gegenlast aus {}", q.fall.case)
        }
        let wert = json!({"variante":variante,"schiefstellung_kn":im,"wechsel_kn":delta,"gegenfall":gegen.map(|q|&q.fall.case),
            "h_kn":f,"k_kn_mm":k.k_kn_mm,"weiterleitung":a,"tragend":tragend,"gzg":gzg,"eta":z.maximum,
            "checks":z.werte,"open":z.offen});
        Ok((wert, z))
    }
}
