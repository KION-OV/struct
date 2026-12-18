# Kaltprofile

Unter **Bauteile** an einem geraden Stab das kaltgeformte U- oder C-Profil aktivieren und Querschnitt, Nenndicke, Beschichtung, Toleranz, Biegeradius, Öffnungsrichtung und Quelle eingeben. Ein Stab kann jeweils nur ein Querschnittsmodell haben. Beim Abgleich mit einer geänderten PLAN-Datei die Zuordnung erneut prüfen.

Nach dem Gesamtlauf unter **Bemessung → Kaltprofile** den nationalen Anwendungsbereich und die Material-, Halterungs-, Lastangriffs- und Gebrauchstauglichkeitsdaten ergänzen. Die Berechnung verwendet den Bruttoquerschnitt im linearen Gesamtmodell. Die Nachweise unterscheiden wirksame Breiten für Druck und Biegung, Stabilität, Wölbtorsion und eine gesonderte Auswertung mit reduzierten Steifigkeiten. Die Diagramme beziehen sich auf das lokale Stabkoordinatensystem. Die Seite zeigt offene Angaben und das jeweils maßgebende Kriterium. Der JSON-Bericht enthält `coldFormedSteelDesign.members`.

Der Rechenbereich ist auf gerade Stäbe ohne Löcher, Zwischensteifen oder angeschlossene Dachhaut begrenzt. Ein bestätigter Parametersatz dokumentiert eine Eingabe. Projektanwendbarkeit, Produktdaten und die methodischen Grenzen des Berechnungsmodells sind gesondert zu prüfen.

## Stand der Einwirkungen

Die zusätzliche Berechnung von Wind- und Schneelastbildern aus PLAN-Gebäudevolumen ist als Quellstand enthalten. Lastübertragung der Fassaden, Paketbildung für alternative Laststellungen und die gemeinsame Bedienung sind noch offen. Sie erzeugt im aktuellen Gesamtmodell keine automatischen Lasten. Die bestehenden, einzeln eingegebenen [Einwirkungen](Einwirkung.md) bleiben verwendbar.
