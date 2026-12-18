use super::*;
use std::collections::BTreeSet;
pub(super) struct Fall {
    pub quelle: Value,
    pub name: String,
    pub art: String,
    pub q: [f64; 3],
    pub moment: f64,
    pub quer: f64,
}
fn nah(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-6 * (1. + a.abs().max(b.abs()))
}
impl Traeger {
    pub(super) fn faelle(
        &self,
        s: &System,
        t: &Körper,
        profil: Stahl,
        l: f64,
        (m, r): (&Netz, &Lauf),
    ) -> R<(Vec<Fall>, Value)> {
        let n = s.norm.as_ref().ok_or("Lastbasis fehlt")?;
        let id = &t.id;
        if hash(&(n, &m.design, &s.kombinationen)) != m.regelstand
            || m.design.is_empty()
            || m.iteration.is_some()
            || m.querschnitte.get(id) != Some(&t.stabwerte()?)
            || m.material.get(id).map(|d| d[0]) != Some(ES * 1000.)
        {
            return Err(
                "Rechenstand, Stahlquerschnitt oder FEM-Steifigkeit widersprüchlich".into(),
            );
        }
        let indices: Vec<_> = m
            .staebe
            .iter()
            .enumerate()
            .filter_map(|(i, a)| (&a.4 == id).then_some(i))
            .collect();
        let mut stab = t.clone();
        let raster = stab.raster.get_or_insert_with(Default::default);
        if !raster.stationen.iter().any(|v| (*v - l / 2.).abs() < 1e-9) {
            if raster.stationen.len() == 256 {
                raster.stationen.pop();
            }
            raster.stationen.push(l / 2.);
        }
        let reihe = stabschnitt::auswerten(&stab, m, r, &indices)?;
        let anfang = m.staebe[indices[0]].0;
        let ende = m.staebe[*indices.last().unwrap()].1;
        // Einspannung kann auch bei zufällig ausgeglichenen Momenten unerkannt bleiben.
        for (k, i, j) in [
            (anfang, indices[0], 0usize),
            (ende, *indices.last().unwrap(), 1usize),
        ] {
            let frei = m.frei.get(&i).is_some_and(|a| a[j]);
            let gekoppelt = m
                .staebe
                .iter()
                .any(|a| &a.4 != id && (a.0 == k || a.1 == k))
                || m.schalen.iter().any(|a| a.0.contains(&k))
                || m.arme.iter().any(|a| a.bezug == k || a.ende == k);
            if !frei
                && (gekoppelt
                    || m.fix.get(&k).is_some_and(|a| a[3] || a[4]) && {
                        let [u, v] = t.punkte.unwrap();
                        let dx = minus(v, u);
                        let fix = m.fix[&k];
                        fix[3] && dx[1].abs() > 1e-8 || fix[4] && dx[0].abs() > 1e-8
                    }
                    || m.federn.get(&k).is_some_and(|a| a[3] > 0. || a[4] > 0.))
            {
                return Err("Endanschluss mit möglicher Momentenübertragung. Nur freie Biegerotation oder nachgewiesene Gelenke".into());
            }
        }
        let innen: BTreeSet<_> = indices.iter().skip(1).map(|&i| m.staebe[i].0).collect();
        if m.staebe
            .iter()
            .any(|a| &a.4 != id && (innen.contains(&a.0) || innen.contains(&a.1)))
            || m.schalen
                .iter()
                .any(|a| a.0.iter().any(|i| innen.contains(i)))
            || m.arme
                .iter()
                .any(|a| innen.contains(&a.bezug) || innen.contains(&a.ende))
            || innen
                .iter()
                .any(|i| m.fix.contains_key(i) || m.federn.contains_key(i) || m.lager.contains(i))
            || indices.iter().enumerate().any(|(j, i)| {
                m.frei
                    .get(i)
                    .is_some_and(|g| j > 0 && g[0] || j + 1 < indices.len() && g[1])
            })
        {
            return Err("Zwischenanschluss, parallele Schale, Gelenk oder Zwischenlager · keine steifigkeitsunabhängige Schnittkraftübernahme".into());
        }
        let mut zeilen = vec![];
        let mut eindeutig = BTreeSet::new();
        let mut q = BTreeMap::<String, [f64; 3]>::new();
        let mut gewicht = [0; 2];
        let qs = profil.a * self.stahlwichte / 1e6;
        let qc = self.h * self.lastbreite * self.betonwichte / 1000.;
        for (i, p) in s.lasten.iter().enumerate().filter(|(_, v)| &v.id == id) {
            let zu = self
                .anteile
                .get(&i)
                .filter(|a| a.zeile == hash(p))
                .ok_or_else(|| format!("Lastzeile {} neu zuordnen", i + 1))?;
            if p.punkt.is_some()
                || p.moment.is_some()
                || p.lokal
                || p.v[0] != 0.
                || p.v[1] != 0.
                || p.eigengewicht && zu.art != Art::Stahl
                || p.manuelles_gewicht && zu.art != Art::Stahl
            {
                return Err(format!("Zeile {} · nur globale vertikale Gleichlasten, Eigengewicht nur für Stahlprofil",i+1));
            }
            if !eindeutig.insert(&zu.zeile) {
                return Err(
                    "Identische Lastzeilen am Träger zusammenfassen und Doppelansatz ausschließen"
                        .into(),
                );
            }
            let art = n.aktionen.get(&p.fall).ok_or("Einwirkung fehlt")?.art;
            if art
                != if zu.art == Art::Nutzlast {
                    crate::norm::Art::Q
                } else {
                    crate::norm::Art::G
                }
            {
                return Err(format!("{} · Lastphase widerspricht G/Q", p.fall));
            }
            let wert = if p.eigengewicht {
                t.wichte.ok_or("Stahlwichte fehlt")? * profil.a / 1e6
            } else {
                -p.v[2]
            };
            if !positiv(wert) {
                return Err("Nur abwärts gerichtete Lasten".into());
            }
            let a = q.entry(p.fall.clone()).or_default();
            match zu.art {
                Art::Stahl | Art::Platte => {
                    let k = (zu.art == Art::Platte) as usize;
                    gewicht[k] += 1;
                    let soll = [qs, qc][k];
                    if !nah(wert, soll) {
                        return Err(format!("{} · {:?} {:.6} statt {:.6} kN/m. Fläche, Wichte und Einzugsbreite prüfen",p.fall,zu.art,wert,soll));
                    }
                    a[if self.gestuetzt { 1 } else { 0 }] += wert;
                }
                Art::Ausbau => a[1] += wert,
                Art::Nutzlast => {
                    let k = zu
                        .lang
                        .filter(|x| (0.0..=1.).contains(x))
                        .ok_or("Langzeitanteil der Nutzlast zwischen 0 und 1 angeben")?;
                    a[1] += wert * k;
                    a[2] += wert * (1. - k)
                }
                Art::Offen => return Err(format!("{} · Lastphase fehlt", p.fall)),
            }
            zeilen.push(json!({"index":i,"case":p.fall,"phase":zu.art,"q":wert,"automatic":p.eigengewicht,"source":p.quelle,"key":zu.zeile}));
        }
        if gewicht != [1, 1] || zeilen.len() != self.anteile.len() {
            return Err(format!("Genau eine Stahl- und eine Plattenlast zuordnen ({qs:.6} und {qc:.6} kN/m). Veraltete Zuordnungen entfernen."));
        }
        let mut out = vec![];
        for d in m
            .design
            .iter()
            .filter(|d| matches!(d.kind, "ULS_STR" | "SLS_CHAR" | "SLS_FREQ" | "SLS_QP"))
        {
            let j = m
                .faelle
                .iter()
                .position(|v| v == &d.case)
                .ok_or("Kombination nicht im FEM-Lauf")?;
            let mut werte = [0.; 3];
            for (k, v) in &q {
                let faktor = d.factors.get(k).copied().unwrap_or_default();
                for a in 0..3 {
                    werte[a] += faktor * v[a]
                }
            }
            let sum: f64 = werte.iter().sum();
            let c = &reihe.cases[j];
            let mut moment: f64 = 0.;
            let mut quer: f64 = 0.;
            for p in &c.samples {
                let [n, vy, vz, mt, my, mz] = p.values;
                let x = p.x_m;
                if ![n, vy, mt, mz].into_iter().all(|v| nah(v, 0.))
                    || !nah(vz, sum * (x - l / 2.))
                    || !nah(my, -sum * x * (l - x) / 2.)
                {
                    return Err(format!("{} bei {:.3} m · FEM weicht vom freien Gleichlastfeld ab. Einspannung, Einzellasten, Fremdlasten, Verbundsteifigkeit und Eigengewicht prüfen",d.case,x));
                }
                moment = moment.max(-my);
                quer = quer.max(vz.abs());
            }
            if !nah(moment, sum * l * l / 8.) || !nah(quer, sum * l / 2.) {
                return Err("Extremstellen im Lauf unvollständig".into());
            }
            out.push(Fall{quelle:json!({"index":j,"combination":d,"midpoint":c.samples.iter().find(|p|nah(p.x_m,l/2.)),"ends":[c.samples.first(),c.samples.last()]}),name:d.case.clone(),art:d.kind.into(),q:werte,moment,quer});
        }
        for k in ["ULS_STR", "SLS_CHAR", "SLS_FREQ", "SLS_QP"] {
            if !out.iter().any(|d| d.art == k && d.moment > 0.) {
                return Err(format!("{k} mit Last fehlt"));
            }
        }
        Ok((
            out,
            json!({"indices":indices,"supportNodes":[anfang,ende],"ruleHash":m.regelstand,"EIsteelKNm2":profil.iy*ES*1e-9,"steelGravity":qs,"slabGravity":qc,"loads":zeilen,"basePhases":q,"model":"Steel EI, verified determinate forces. No global composite displacements."}),
        ))
    }
}
