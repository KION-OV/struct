//! Rainflow für einen endlichen, chronologisch geordneten Verlauf nach A.3.
//! Gezählt wird in halben Spielen. Ein Block darf nur vervielfacht werden,
//! wenn der vollständige Reststapel einschließlich Trend wieder identisch ist.
use super::*;

pub(super) type Spiele = BTreeMap<(usize, usize), u64>;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Punkt {
    index: usize,
    x: f64,
}
#[derive(Clone, Debug, Default, PartialEq)]
struct Rest {
    stapel: Vec<Punkt>,
    letztes: Option<Punkt>,
    trend: i8,
}
fn eintragen(z: &mut Spiele, key: (usize, usize), n: u64) -> R<()> {
    let alt = z.entry(key).or_default();
    *alt = alt.checked_add(n).ok_or("Zu viele gezählte Lastwechsel.")?;
    Ok(())
}
fn zyklus(z: &mut Spiele, x: Punkt, y: Punkt, n: u64) -> R<()> {
    if x.x == y.x {
        return Ok(());
    }
    let key = if x.x < y.x {
        (x.index, y.index)
    } else {
        (y.index, x.index)
    };
    eintragen(z, key, n)
}
impl Rest {
    fn umkehr(&mut self, neu: Punkt, z: &mut Spiele) -> R<()> {
        self.stapel.push(neu);
        while self.stapel.len() >= 3 {
            let n = self.stapel.len();
            let a = self.stapel[n - 3];
            let b = self.stapel[n - 2];
            let c = self.stapel[n - 1];
            // X ist die neue, Y die vorangegangene Schwingbreite.
            if (c.x - b.x).abs() < (b.x - a.x).abs() {
                break;
            }
            if n == 3 {
                zyklus(z, a, b, 1)?;
                self.stapel.remove(0);
            } else {
                zyklus(z, a, b, 2)?;
                self.stapel.truncate(n - 3);
                self.stapel.push(c);
            }
        }
        Ok(())
    }
    fn folge(&mut self, werte: &[f64], start: usize, ende: usize) -> R<Spiele> {
        let mut z = Spiele::default();
        for (j, &x) in werte[start..ende].iter().enumerate() {
            let neu = Punkt {
                index: j + start,
                x,
            };
            if let Some(alt) = self.letztes {
                if alt.x == neu.x {
                    continue;
                }
                let trend = if neu.x > alt.x { 1 } else { -1 };
                if self.trend != trend {
                    self.umkehr(alt, &mut z)?;
                }
                self.trend = trend;
            }
            self.letztes = Some(neu);
        }
        Ok(z)
    }
    fn abschliessen(mut self, z: &mut Spiele) -> R<()> {
        if let Some(letztes) = self.letztes {
            self.umkehr(letztes, z)?
        }
        for e in self.stapel.windows(2) {
            zyklus(z, e[0], e[1], 1)?
        }
        Ok(())
    }
}
fn wiederholen(
    rest: &mut Rest,
    anzahl: u64,
    ziel: &mut Spiele,
    mut durchlauf: impl FnMut(&mut Rest) -> R<Spiele>,
) -> R<()> {
    for i in 0..anzahl {
        if i >= 32 {
            return Err("Wiederholungsfolge erreicht keinen stabilen Rainflow-Rest. Programm in tatsächlich beobachtete Abschnitte gliedern.".into());
        }
        let vorher = (i + 1 < anzahl).then(|| rest.clone());
        let delta = durchlauf(rest)?;
        let gleich = vorher.as_ref() == Some(rest);
        let faktor = if gleich { anzahl - i } else { 1 };
        for (key, n) in delta {
            eintragen(
                ziel,
                key,
                n.checked_mul(faktor).ok_or("Zählgrenze überschritten.")?,
            )?;
        }
        if gleich {
            break;
        }
    }
    Ok(())
}
pub(super) fn zaehlen(p: &Programm, werte: &[f64]) -> R<Spiele> {
    if werte.is_empty()
        || werte.iter().any(|x| !x.is_finite())
        || werte.len() != p.folge.iter().map(|f| f.schritte.len()).sum::<usize>()
    {
        return Err("Spannungsfolge fehlt oder passt nicht zum Betriebsprogramm.".into());
    }
    let mut z = Spiele::default();
    let mut rest = Rest::default();
    wiederholen(&mut rest, p.anzahl, &mut z, |rest| {
        let mut zp = Spiele::default();
        let mut beginn = 0;
        for f in &p.folge {
            let ende = beginn + f.schritte.len();
            wiederholen(rest, f.anzahl, &mut zp, |r| r.folge(werte, beginn, ende))?;
            beginn = ende;
        }
        Ok(zp)
    })?;
    rest.abschliessen(&mut z)?;
    Ok(z)
}
