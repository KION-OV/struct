
# Baugrund und Grundwasser

Der Bereich ergänzt die [Gründung](Gruendung.md). Im bestätigten linearen Gesamtmodell je Fundament sämtliche Lager zuordnen und den Oberbau ohne Betongewicht des Fundaments, Überdeckung oder Wasser ansetzen. Für die Schichtsetzung dieselbe tatsächlich gerechnete GZG-Kombination je Fundament genau einmal übernehmen. Die vereinfachte Bettungsrechnung der Gründung bleibt separat. Ihre Verschiebungen werden nicht addiert.

## Bedienung

1. Land, Region, Ausgabe, Geltung, Fundamentgeometrie und Lager in der Gründung prüfen und bestätigen. Nur rechteckige, getrennte Sohlen auf gleicher Höhe mit einheitlicher Wasserwichte sind zulässig.
2. Gutachten mit Verfasser, Datum, Bohrprofil und Seiten, nationale Regel mit Abschnitt, genehmigte Wasserstände, Faktorsätze und Anwendungsbegründung eintragen. Das Programm prüft, ob Angaben fehlen. Die Prüfung der Dokumente selbst bleibt bei der Fachperson.
3. Das gemeinsame Profil ab Sohlhöhe nach unten aufbauen. Die letzte Schicht endet an der im Gutachten begründeten Grenztiefe. Schichtdicken in m, Steifemodule in kPa, vertikale Durchlässigkeit in m/s und gesättigte Wichte in kN/m³ eingeben. Die Zeichnung zeigt den ersten Standort und hydrostatische Pegel in Blau.
4. Je Bauzustand eine GZG-Kombination und den Nullzeitpunkt wählen. Für die Mitte jeder Sohle gilt eine gemeinsame Toleranz für den Betrag der Setzung. Alle Paare werden zusätzlich auf Differenz und relative Verdrehung geprüft. Fehlende Nachbarlasten oder unterschiedliche Wasserstände sind vor dem Vergleich zu klären.
5. UPL und HYD je Wassersituation getrennt wählen. Alle Höhen sind globale Potenzialkoten in m. Faktoren sind positive Projektwerte mit Beleg. Für UPL auch einen entfallenden Zusatzwiderstand ausdrücklich mit 0 angeben.
6. Vorschau rechnen und die Einzelbeiträge prüfen. Gesperrte Situationen verhindern die Bestätigung. Eine Überschreitung bleibt auch im bestätigten Bericht sichtbar. Änderungen an Baugrund, Gründung oder Lauf erfordern eine neue Prüfung. Der Bericht enthält die Eingangsdaten und alle Fälle unter `kionov.ground/1`. Es gibt keine automatische Freigabe.

## Rechenweg und Grenzen

**Schichten.** Zentrische Vertikalkräfte, volle Kontaktfläche, unveränderter hydrostatischer Spiegel und gleichzeitiger Aushub über jedem Fundamentgrundriss. Das Beispiel nimmt unter Wasser einen gefluteten Aushub ohne Änderung des Porendrucks an. Die wirksame Vorlast q₀ folgt den Wichten der Gründung über der Sohle. Nach Aushub ist die Auflast null, am Ende gilt q = N′/A. Setzungswirksam ist q − q₀. Die Tiefenwirkung jeder Rechtecklast wird unter dem jeweiligen Mittelpunkt aus dem über die Lastfläche integrierten Boussinesq-Kern berechnet. Vier Eckbeiträge mit u und v als gerichteten Randabständen, r² = u² + v² + z², ergeben in Summe

    I = Σ [atan2(uv,zr) + uvz/r · (1/(u²+z²) + 1/(v²+z²))] / (2π)

Für jede Schicht liefert die zusammengesetzte Simpson-Regel den mittleren Einfluss. Ab 32 Teilintervallen müssen zwei aufeinanderfolgende Mittelwerte um weniger als 10⁻⁸ voneinander abweichen. Nach 2048 Intervallen wird gesperrt. Bis zur Ausgangsspannung gilt Ew, darüber Es. Die Summe der Schichtbeiträge d · Δσ′/E liefert die Setzung. Der Bericht trennt Hebung beim Aushub, Wiederbelastung und Erstbelastung. Bei Nullmessung nach Aushub entfällt die Hebung. Die Nachbarwirkung überlagert Spannungen vor der Modulwahl. β = |Δs|/L verwendet den horizontalen Mittelpunktabstand ohne Abzug einer Starrkörperneigung.

Das Verfahren ist eine projektbezogene Näherung mit homogener Spannungsverteilung im elastischen Halbraum und schichtweisen Dehnungen. Keine Rückkopplung der Setzungen in die FEM, keine Berechnung von Konsolidationszeit, Kriechen, gestuftem Grundwasserabsenkungsverlauf, flächigem Baugrubenaushub außerhalb der Sohlen oder Schichtgrenzen mit großen Steifigkeitssprüngen. Keine Gleichsetzung mit einer vollständigen [DIN 4019](https://www.dinmedia.de/de/norm/din-4019/231877538).

**UPL.** Für EN 1997-1 Gleichung 2.8 gilt Vdst,d ≤ Gstb,d + Rd. Wasserdruck γw h auf der ganzen Sohle, vollständiges Gewicht der teilweise gesättigten Überdeckung, Beton und ausschließlich abwärts wirkende ständige Basisreaktionen. Für jede Basislast werden alle Lager mit Momententransport summiert. Günstige veränderliche Lasten entfallen. Kein Zug, Querlast, Moment, gruppierter oder außergewöhnlicher Fall. Wasser bis Gelände. Positiver Rd nur für ein einzelnes Fundament mit separatem Bemessungsbeleg. Keine örtliche Ablöse- oder Kippprüfung.

**HYD.** Eigenständige gesättigte, vertikale, stationäre Wassersäule ab offenem Austritt auf Sohlhöhe. Der Durchfluss je Fläche beträgt ΔH / Σ(d/k). Daraus folgt je Schicht i = Fluss/k. Nach Gleichung 2.9b werden die gewichtete Strömungskraft γw i d und das gewichtete effektive Eigengewicht (γsat − γw)d an jeder Schichtgrenze kumuliert. Zusätzlich wird jede Schicht allein als konservative lokale Kontrolle ausgewiesen. Das Maximum beider Vergleiche steuert die Warnung. Keine räumliche Umströmung, Suffosion, innere Erosion, rückschreitende Erosion oder Filterbemessung. Die [JRC-Unterlagen zu UPL und HYD](https://eurocodes.jrc.ec.europa.eu/sites/default/files/2022-06/EN1997_6_Orr.pdf#page=6) erläutern beide Gleichgewichte.

**Nationale Grundlage.** Die erste Generation folgt der Ausgabenprüfung der Gründung mit [DIN 1054](https://www.dinmedia.de/de/norm/din-1054/335418422) beziehungsweise [ÖNORM B 1997-1-1](https://www.austrian-standards.at/de/shop/onorm-b-1997-1-1-2021-06-01~p2580312) und [ÖNORM B 1997-1-2](https://www.austrian-standards.at/de/shop/onorm-b-1997-1-2-2021-08-15~p2590174). Die Kataloge belegen Ausgaben. Faktoren, Grenzwerte, Modellwahl und Geltung sind projektspezifisch zu belegen. Beide über STRUCT_BAUGRUND_ORDNER erzeugbaren Beispiele sind ausschließlich synthetische Rechenproben.

## Änderungen und erneute Berechnung

Unter **Bemessung → Setzungen und Grundwasser** die aktuelle Gründung übernehmen. Die Bestätigung bezieht sich auf den Rechenlauf, die Fundamente und die eingegebenen Schichten und Wasserstände. Nach einer Änderung die Vorschau erneut prüfen und bestätigen. Der Bericht führt die Annahmen und die einzelnen Ergebnisse unter `groundDesign`.
