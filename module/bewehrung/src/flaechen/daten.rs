//! Netz und Schnittgrößen bleiben bei einer Änderung der Bemessung unverändert.
//! Gemeinsame, beim Schreiben getrennte Daten halten Rücknahme und Varianten klein.
//! Das Dateiformat und die Quellenprüfung ändern sich dabei nicht.
use super::{Element, Last};
pub(super) mod paket;
use serde::{Deserialize, Serialize};
use std::ops::{Deref, DerefMut};
use std::sync::{Arc, Mutex, Weak};

#[derive(Debug, Clone)]
pub(super) struct Liste<T>(Arc<Vec<T>>);
impl<T> From<Vec<T>> for Liste<T> {
    fn from(v: Vec<T>) -> Self {
        Self(Arc::new(v))
    }
}
impl<T> Deref for Liste<T> {
    type Target = Vec<T>;
    fn deref(&self) -> &Vec<T> {
        &self.0
    }
}
impl<T: Clone> DerefMut for Liste<T> {
    fn deref_mut(&mut self) -> &mut Vec<T> {
        Arc::make_mut(&mut self.0)
    }
}
impl<T: PartialEq> PartialEq for Liste<T> {
    fn eq(&self, b: &Self) -> bool {
        Arc::ptr_eq(&self.0, &b.0) || self.0 == b.0
    }
}
impl<T: Serialize> Serialize for Liste<T> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.0.as_ref().serialize(s)
    }
}
impl<'de, T: Deserialize<'de>> Deserialize<'de> for Liste<T> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(Vec::<T>::deserialize(d)?.into())
    }
}
impl<'a, T> IntoIterator for &'a Liste<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

struct Eintrag {
    grundlage: String,
    netz: Weak<Vec<Element>>,
    lasten: Weak<Vec<Last>>,
    pruefwert: String,
}
#[derive(Clone, Default)]
pub(super) struct Merkmal(Arc<Mutex<Option<Eintrag>>>);
impl std::fmt::Debug for Merkmal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Quellstand")
    }
}
impl PartialEq for Merkmal {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
impl Merkmal {
    // Eine bestehende schwache Referenz wird schon beim ersten schreibenden
    // Zugriff durch make_mut getrennt, auch wenn keine Kopie mehr existiert.
    pub(super) fn wert(
        &self,
        grundlage: String,
        netz: &Liste<Element>,
        lasten: &Liste<Last>,
        neu: impl FnOnce() -> String,
    ) -> String {
        let Ok(mut alt) = self.0.lock() else {
            return neu();
        };
        let netz = Arc::downgrade(&netz.0);
        let lasten = Arc::downgrade(&lasten.0);
        if let Some(e) = &*alt {
            if e.grundlage == grundlage && e.netz.ptr_eq(&netz) && e.lasten.ptr_eq(&lasten) {
                return e.pruefwert.clone();
            }
        }
        let pruefwert = neu();
        *alt = Some(Eintrag {
            grundlage,
            netz,
            lasten,
            pruefwert: pruefwert.clone(),
        });
        pruefwert
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unabhaengige_varianten_und_stand() {
        let mut v = super::super::Feld::default();
        v.netz.push(Element {
            id: 7,
            punkte: [[0., 0.], [1., 0.], [0., 1.]],
        });
        v.lasten.push(Last {
            feld: None,
            element: 7,
            fall: "K".into(),
            art: "ULS_STR".into(),
            werte: [2.; 8],
        });
        let vorher = v.stand();
        let w = v.clone();
        assert!(Arc::ptr_eq(&v.lasten.0, &w.lasten.0));
        v.lasten[0].werte[0] = 4.;
        assert_ne!(v.stand(), vorher);
        assert_eq!(w.stand(), vorher);
        assert_eq!(w.lasten[0].werte[0], 2.);
        drop(w);
        v.lasten[0].werte[0] = 2.;
        assert_eq!(v.stand(), vorher);
        v.netz[0].punkte[0][0] = 0.1;
        assert_ne!(v.stand(), vorher);
        v.netz[0].punkte[0][0] = 0.;
        assert_eq!(v.stand(), vorher);
        v.dicke_mm += 1.;
        assert_ne!(v.stand(), vorher);
        let b = serde_json::to_vec(&v).unwrap();
        let n = serde_json::from_slice::<super::super::Feld>(&b).unwrap();
        assert_eq!(n.stand(), v.stand());
        assert_eq!(n, v);
    }
}
