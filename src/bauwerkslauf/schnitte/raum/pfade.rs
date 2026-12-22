//! Bilanz und Feldwirkung auf demselben Netz. Ein Netzvergleich allein
//! erkennt keinen systematischen Unterschied beider Auswertewege.
use super::*;

pub(super) const NAMEN: [&str; 7] = ["Fx", "Fy", "Fz", "Mx", "My", "Mz", "Q"];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Vergleich {
    /// None bedeutet Summe der Schalen mit auswertbarem Feldschnitt.
    pub member: Option<String>,
    pub recovered: bool,
    pub balance: Kraft,
    pub field: Kraft,
    pub difference: Kraft,
    pub limits: Option<Kraft>,
    pub shear_difference_kn: Option<f64>,
    pub shear_limit_kn: Option<f64>,
    /// Ohne Ziele oder bei rein diskreter Lastgrenze keine Bewertung.
    pub exceeded: Option<Vec<&'static str>>,
}

impl Vergleich {
    fn neu(
        member: Option<&str>,
        recovered: bool,
        balance: Kraft,
        field: Kraft,
        shear: Option<(f64, f64)>,
        g: Option<&Grenzen>,
    ) -> R<Self> {
        let difference: Kraft = std::array::from_fn(|j| field[j] - balance[j]);
        let limits = g.map(|v| {
            std::array::from_fn(|j| v.limit(balance[j], field[j], if j < 3 { "kN" } else { "kNm" }))
        });
        let shear_difference_kn = shear.map(|(b, f)| f - b);
        let shear_limit_kn = g.zip(shear).map(|(v, (b, f))| v.limit(b, f, "kN"));
        if difference
            .iter()
            .chain(limits.iter().flatten())
            .chain(&shear_difference_kn)
            .chain(&shear_limit_kn)
            .any(|x| !x.is_finite())
        {
            return Err(
                "Anschlussraum · Ungültiger Wert beim Vergleich von Bilanz und Feldschnitt.".into(),
            );
        }
        let exceeded = limits.map(|grenzen: [f64; 6]| {
            let mut offen = Vec::new();
            for j in 0..6 {
                if difference[j].abs() > grenzen[j] {
                    offen.push(NAMEN[j]);
                }
            }
            if shear_difference_kn
                .zip(shear_limit_kn)
                .is_some_and(|(x, g)| x.abs() > g)
            {
                offen.push(NAMEN[6]);
            }
            offen
        });
        Ok(Self {
            member: member.map(str::to_owned),
            recovered,
            balance,
            field,
            difference,
            limits,
            shear_difference_kn,
            shear_limit_kn,
            exceeded,
        })
    }
}

impl Feldbilanz {
    pub(crate) fn vergleichen(&mut self, vorgabe: Option<&Grenzen>) -> R<()> {
        if self.members.is_empty() {
            return Ok(());
        }
        let mut alle = [0.; 6];
        let mut direkt = [0.; 6];
        let mut neu = Some([0.; 6]);
        let mut komplett = Some([0.; 6]);
        let g = vorgabe.filter(|_| self.geometric_loads);
        if vorgabe.is_none() {
            self.open.push(
                "Keine numerischen Ziele für den Vergleich der Schnittwirkungen festgelegt.".into(),
            );
        }
        for (id, a) in &self.members {
            summe(&mut alle, a.balance);
            summe(&mut direkt, a.raw);
            if let Some(r) = a.equilibrated {
                if let Some(n) = &mut komplett {
                    summe(n, r);
                }
                self.flux_comparison
                    .push(Vergleich::neu(Some(id), true, a.balance, r, None, g)?);
            } else {
                komplett = None;
            }
            self.path_comparison.push(Vergleich::neu(
                Some(id),
                false,
                a.balance,
                a.raw,
                Some((a.balance_shear_kn, a.raw_shear_kn)),
                g,
            )?);
            if let Some((r, q)) = a.recovered.zip(a.recovered_shear_kn) {
                if let Some(n) = &mut neu {
                    summe(n, r);
                }
                self.path_comparison.push(Vergleich::neu(
                    Some(id),
                    true,
                    a.balance,
                    r,
                    Some((a.balance_shear_kn, q)),
                    g,
                )?);
            } else {
                neu = None;
            }
        }
        // Q ist an jeder Schale anders orientiert. Für die gemeinsame
        // Betrachtung dürfen nur globale Komponenten addiert werden.
        if self.members.len() > 1 {
            if let Some(n) = komplett {
                self.flux_comparison
                    .push(Vergleich::neu(None, true, alle, n, None, g)?);
            }
            self.path_comparison
                .push(Vergleich::neu(None, false, alle, direkt, None, g)?);
            if let Some(n) = neu {
                self.path_comparison
                    .push(Vergleich::neu(None, true, alle, n, None, g)?);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gegenlaeufige_anteile_einzelner_schalen_bleiben_sichtbar() {
        let g = Grenzen {
            relativ_prozent: 5.,
            kraft_kn: 2.,
            moment_knm: 1.,
            ..Default::default()
        };
        let mut b = Feldbilanz {
            geometric_loads: true,
            ..Default::default()
        };
        for (id, f) in [("A", 1.), ("B", -1.)] {
            let balance = [10. * f, 0., 0., 0., 0., 0.];
            let raw = [14. * f, 0., 0., 0., 0., -2. * f];
            b.members.insert(
                id.into(),
                super::super::feld::Beitrag {
                    balance,
                    raw,
                    recovered: Some(balance),
                    balance_shear_kn: balance[0],
                    raw_shear_kn: raw[0],
                    recovered_shear_kn: Some(balance[0]),
                    ..Default::default()
                },
            );
        }
        b.vergleichen(Some(&g)).unwrap();
        assert_eq!(b.path_comparison.len(), 6);
        for z in &b.path_comparison {
            let e = z.exceeded.as_ref().unwrap();
            if z.member.is_none() || z.recovered {
                assert!(e.is_empty())
            } else {
                assert_eq!(e, &["Fx", "Mz", "Q"]);
                assert_eq!(z.shear_limit_kn, Some(2.7));
            }
        }
        b.path_comparison.clear();
        b.geometric_loads = false;
        b.vergleichen(Some(&g)).unwrap();
        assert!(b.path_comparison.iter().all(|v| v.exceeded.is_none()));
    }
}
