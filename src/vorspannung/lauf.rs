use super::*;
use crate::norm::Art;
use std::collections::BTreeSet;
fn last(a: &stabschnitt::Probe) -> [f64; 2] {
    [a.values[0] * 1000., -a.values[4] * 1e6]
}
fn nah(x: f64, y: f64) -> bool {
    (x - y).abs() < 1e-6 * (1. + x.abs().max(y.abs()))
}
impl Träger {
    fn modell(&self, s: &System, m: &Netz, l: &Lauf, t: &Körper, g: Geo) -> R<Vec<usize>> {
        let n = s.norm.as_ref().unwrap();
        if m.iteration.is_some()
            || !m.kontakt.is_empty()
            || !m.verhalten.is_empty()
            || m.regelstand != hash(&(n, &m.design, &s.kombinationen))
            || m.material
                .get(&t.id)
                .is_none_or(|a| !nah(a[0], self.ec * 1000.))
            || m.querschnitte.contains_key(&t.id)
            || l.faelle
                .iter()
                .any(|r| !r.fehler.is_finite() || r.fehler > 1e-5)
        {
            return Err("Lineare FEM, Bemessungsstand, E-Modul und Gleichgewicht prüfen".into());
        }
        let indices: Vec<_> = m
            .staebe
            .iter()
            .enumerate()
            .filter_map(|(i, a)| (a.4 == t.id).then_some(i))
            .collect();
        let start = m.staebe[*indices.first().ok_or("Keine FEM-Elemente")?].0;
        let ende = m.staebe[*indices.last().unwrap()].1;
        let [a, b] = t.punkte.unwrap();
        let d = minus(b, a);
        let (ax, rot) = if d[1].abs() < 1e-8 {
            (0, 4)
        } else if d[0].abs() < 1e-8 {
            (1, 3)
        } else {
            return Err("Längsfreigabe nur auf globaler X- oder Y-Achse prüfbar".into());
        };
        let mut knoten = BTreeSet::from([start, ende]);
        for &i in &indices {
            let v = &m.staebe[i];
            knoten.extend([v.0, v.1]);
            if m.frei.get(&i).is_some_and(|v| v[0] || v[1]) {
                return Err("Lokale Gelenke gesondert untersuchen".into());
            }
        }
        for k in &knoten {
            let fix = m.fix.get(k).copied().unwrap_or_default();
            if m.federn.get(k).is_some_and(|v| v.iter().any(|&a| a != 0.))
                || if *k == start || *k == ende {
                    !fix[2] || fix[rot] || fix[ax] != (*k == start)
                } else {
                    fix.contains(&true) || m.lager.contains(k)
                }
            {
                return Err("Sekundärwirkung möglich · A axial fest, B axial frei, beide vertikal fest und biegefrei drehbar, keine Federn oder Zwischenlager".into());
            }
        }
        if m.staebe
            .iter()
            .any(|v| v.4 != t.id && (knoten.contains(&v.0) || knoten.contains(&v.1)))
            || m.schalen
                .iter()
                .any(|v| v.0.iter().any(|i| knoten.contains(i)))
            || m.arme
                .iter()
                .any(|v| knoten.contains(&v.bezug) || knoten.contains(&v.ende))
        {
            return Err("Sekundärwirkung durch angeschlossene Stäbe, Schalen oder Versatzarme nicht ausgeschlossen".into());
        }
        let mut eigen = 0;
        let mut zeilen = BTreeSet::new();
        for p in s.lasten.iter().filter(|p| p.id == t.id) {
            let art = n
                .aktionen
                .get(&p.fall)
                .ok_or("Basisfall ohne Zuordnung")?
                .art;
            if !matches!(art, Art::G | Art::Q)
                || p.thermisch
                || p.lokal
                || p.moment.is_some()
                || p.manuelles_gewicht
                || !zeilen.insert(hash(&(&p.fall, p.punkt, p.v, p.eigengewicht)))
            {
                return Err("Reine G/Q-Lasten am Stab erforderlich. Doppelansatz, Momente oder Sonderlasten prüfen".into());
            }
            if p.eigengewicht {
                eigen += 1;
                if p.fall != self.uebergabe || art != Art::G {
                    return Err(
                        "Eigengewicht als eigenen ständigen Übertragungsfall auswählen".into(),
                    );
                }
            } else if p.fall == self.uebergabe
                || p.v[1 - ax] != 0.
                || p.v[2] > 0.
                || p.v[ax] != 0. && p.punkt != Some(b)
            {
                return Err("Nur Eigengewicht bei Übertragung, sonst abwärts gerichtete Lasten und axiale Kraft am freien Ende B".into());
            }
        }
        if eigen != 1 || !t.wichte.is_some_and(|v| ok(v, 15., 35.)) || g.l <= 0. {
            return Err("Eigengewicht einmal automatisch mit belegter Wichte ansetzen".into());
        }
        Ok(indices)
    }
    pub(super) fn rechnen(
        &self,
        e: &Eingabe,
        s: &System,
        run: &str,
        m: &Netz,
        l: &Lauf,
    ) -> R<Value> {
        let (t, g) = self.basis(e, s, run)?;
        let ids = self.modell(s, m, l, t, g)?;
        let mut zuege = vec![];
        let mut anker = vec![];
        let mut stab = t.clone();
        let raster = stab.raster.get_or_insert_with(Default::default);
        raster.teilung = raster.teilung.max(20);
        let p = self.form(g, 0.).1;
        let q = self.form(g, g.l).1;
        if p * q < 0. {
            raster.stationen.push(g.l * p / (p - q))
        }
        for gruppe in &self.gruppen {
            let z = self.spannen(g, gruppe)?;
            if z.front > 1e-6 && z.front < g.l - 1e-6 {
                raster.stationen.push(z.front)
            }
            anker.push(json!({"group":gruppe.name,"from":if gruppe.von_b{"B"}else{"A"},"jackKN":gruppe.kraft,"freeElongationMm":z.weg,"slipFrontM":z.front,"seatedEndsKN":[z.start,z.ende],"anchorRatio":gruppe.kraft/self.anker}));
            zuege.push(z);
        }
        raster.stationen.sort_by(f64::total_cmp);
        raster.stationen.dedup_by(|a, b| nah(*a, *b));
        let reihe = stabschnitt::auswerten(&stab, m, l, &ids)?;
        let suche = |name: &str| {
            reihe
                .cases
                .iter()
                .find(|c| c.case == name)
                .ok_or_else(|| format!("{name} · FEM-Fall fehlt"))
        };
        let transfer = suche(&self.uebergabe)?;
        let qp = suche(&self.dauer)?;
        if !m.design.iter().any(|d| {
            d.kind == "SLS_QP"
                && d.case == self.dauer
                && d.factors.get(&self.uebergabe) == Some(&1.)
        }) {
            return Err("Quasi-ständigen Verlustbezug mit Eigengewicht wählen".into());
        }
        let mut lagen = vec![];
        let mut verluste = vec![];
        let mut max = 0_f64;
        let mut mass = json!(null);
        if m.design.len() * qp.samples.len() * self.gruppen.len() > 60000 {
            return Err("Zu viele Stationsfälle · Raster oder Fallanzahl prüfen".into());
        }
        for (i, a) in transfer.samples.iter().enumerate() {
            let x = a.x_m;
            let lastfall = t.wichte.unwrap() * t.b * t.h;
            if !nah(a.values[4], -lastfall * x * (g.l - x) / 2.) || !nah(a.values[0], 0.) {
                return Err("Eigenmoment bei Übertragung widerspricht freiem Einfeldträger".into());
            }
            let v = self.verluste(g, x, &zuege, last(a), last(&qp.samples[i]), &e.regeln)?;
            if v.eta > max {
                max = v.eta;
                mass = json!({"case":transfer.case,"station":i,"phase":"transfer"})
            }
            lagen.push(json!({"source":a,"sustained":qp.samples[i],"calculation":v.data}));
            verluste.push(v);
        }
        let mut regeln = e.regeln.clone();
        if e.land == "DE" {
            regeln.deko = regeln.deko.max(g.h / 10.)
        }
        let mut faelle = vec![];
        let mut deko = false;
        let mut arten = BTreeSet::new();
        for k in &m.design {
            if !matches!(k.kind, "ULS_STR" | "SLS_CHAR" | "SLS_FREQ" | "SLS_QP") {
                continue;
            }
            let c = suche(&k.case)?;
            arten.insert(k.kind);
            let mut rows = vec![];
            for (i, a) in c.samples.iter().enumerate() {
                let [_, vy, _, mt, my, mz] = a.values;
                if [vy, mt, mz].into_iter().any(|x| !nah(x, 0.))
                    || ((nah(a.x_m, 0.) || nah(a.x_m, g.l)) && !nah(my, 0.))
                {
                    return Err(format!(
                        "{} · zweiachsiger, torsionaler oder eingespannter Fall",
                        k.case
                    ));
                }
                let v = &verluste[i];
                let mut checks = vec![];
                let [inf, sup] = e.regeln.streu;
                let streu = [inf, 1., sup];
                for &f in if k.kind == "ULS_STR" {
                    &[1.][..]
                } else {
                    &streu[..]
                } {
                    let vor = self.vor(g, v, last(&qp.samples[i]), f)?;
                    let (wert, eta) = if k.kind == "ULS_STR" {
                        self.gzt(g, v, &e.regeln, last(a), &vor)?
                    } else {
                        self.gzg(g, v, &regeln, last(a), &vor, k.kind, f)?
                    };
                    if eta > max {
                        max = eta;
                        mass = json!({"case":k.case,"station":i,"factor":f})
                    }
                    deko |= wert["decompressed"] == true;
                    checks.push(wert)
                }
                rows.push(json!({"station":i,"source":a,"checks":checks}));
            }
            faelle.push(json!({"combination":k,"rows":rows}));
        }
        if arten.len() != 4 {
            return Err(
                "STR sowie charakteristische, häufige und quasi-ständige GZG-Fälle erforderlich"
                    .into(),
            );
        }
        Ok(
            json!({"geometryMm":[g.b,g.h],"lengthM":g.l,"elements":ids,"transferCase":transfer.case,"sustainedCase":qp.case,"anchorage":anker,"stations":lagen,"cases":faelle,"maxRatio":max,"governing":mass,"exceeded":max>1.||deko||self.fcm0<self.minimum,"transferStrengthMet":self.fcm0>=self.minimum,"decompressionViolation":deko,"open":["Ankerzonen, Spaltzug, Querkraft, Umlenkung, Verbund und Ausführung separat","Rissbreite, Mindestbewehrung, Durchbiegung und Ermüdung separat","Messprotokoll, Spannweg und tatsächliche Reibung kontrollieren"],"designApproved":false}),
        )
    }
}
