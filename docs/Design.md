# KIONOV.struct · Design

[Zurück zur Anwendung](../README.md) · [Produktanforderungen](Produkt.md) · [App-Standard](../KIONOV-Design/Standard.md)

Für die lokale Galerie nach dem Klonen [Design.html](Design.html) im Browser öffnen. Mit Pfeil links und rechts durch die Ansichten gehen. Esc führt zum Start. Ein Klick ins Bild öffnet die Originalgröße.

## Aus der laufenden Anwendung

Diese Bilder stammen aus dem Windows-Build. Die Größen bezeichnen logische Fenstermaße. Je nach Skalierung des Bildschirms hat die PNG-Datei mehr Pixel.

### Arbeitsplatz

Fenster mit Projekt, Fachinhalt, Auswahl und KI-Agent.

![Arbeitsplatz](Arbeitsplatz.png)

### Berechnetes Gesamtsystem

Gekoppelte FEM-Rechnung am Prüfbau P27. Verschiebungen des FE-04-Laufs in mm.

![Berechnetes Gesamtsystem](Ergebnis.png)

### 1280 × 720

Der Arbeitsbereich mit kurzer Fensterhöhe. Die Fachinhalte sind scrollbar.

![1280 × 720](Kompakt.png)

### 720 × 620

Die Bereiche öffnen über ein Menü. Auswahl und KI-Agent liegen unter Details.

![720 × 620](Schmal.png)

### Grat-Modus

Darstellungsmodus ohne zweite KIONOV-Wortmarke, unter Windows gestartet.

![Grat-Modus](Grat.png)

## Geplante Arbeitsabläufe

Die folgenden Ansichten sind Designvorlagen für die weitere Entwicklung. Daten und dargestellte Agentenaktionen sind Beispiele.

### Gesamt-FEM

Räumliches Finite-Elemente-Modell des ganzen Schulbaus mit zwei Geschossen, Dach, farbigen Verschiebungen und markiertem Maximum.

![Gesamt-FEM](Bilder/KIONOV.struct.webp)

### Systemvorschlag

Vorschlag für das Tragwerk · Ich habe die Achsen von Stützen und Trägern abgeleitet und die Decken als Schalen angesetzt. Bitte prüfe die beiden aussteifenden Wände und die Lagerung am Fuß.

![Systemvorschlag](Bilder/KIONOV.struct-system.webp)

### FE-Netz

Gesamtes FE-Netz · Ich habe die Bauteile über gemeinsame Knoten verbunden. Beide Geschosse und das Dach liegen im selben FE-System. Die Prüfungen zum Netz stehen im Protokoll.

![FE-Netz](Bilder/KIONOV.struct-netz.webp)

### Netzvergleich

Gleichgewicht und Netz · Die globalen Kräfte und Momente gleichen sich aus. Das Maximum wächst von 0,349 auf 0,375 mm. Ich habe die betroffenen Felder markiert. Die Netzprüfung bleibt offen.

![Netzvergleich](Bilder/KIONOV.struct-kontrolle.webp)

### Bauteilergebnis

Unterzug im Gesamtmodell · Ich habe die sieben Knoten von UZ-04 aus dem gelösten Gesamtmodell gelesen. Die Feldmitte liegt 0,110 mm unter ihrer Ausgangslage. Die Kopplung im Testmodell bleibt erhalten.

![Bauteilergebnis](Bilder/KIONOV.struct-bauteil.webp)

### Referenzträger

Einfeldträger · Referenz · Ich habe B als Variante gerechnet. Das maximale Feldmoment steigt von 81 auf 90 kNm. Die beiden Auflagerkräfte betragen jeweils 60 kN.

![Referenzträger](Bilder/KIONOV.struct-referenz.webp)

### Stabwerk in 3D

Stabwerk prüfen · Ich habe zwei Stabenden mit 12 mm Abstand gefunden und die Stelle markiert. Sollen die Enden verbunden werden oder bleibt die Fuge bestehen?

![Stabwerk in 3D](Bilder/KIONOV.struct-modell.webp)

### Flächenlasten

Lasten auf der Decke · Ich habe die Last auf 24 m² im Feld 02 angesetzt. Das ergibt 72 kN nach unten. Eigengewicht und Nachbarfelder bleiben unverändert.

![Flächenlasten](Bilder/KIONOV.struct-lasten.webp)

### Platte mit Öffnung

Platte mit Öffnung · Ich habe den Rand von D-17 feiner unterteilt und S-02 daneben gelegt. Vergleiche den Schnitt mit dem vorigen Netz, bevor du den Verlauf bewertest.

![Platte mit Öffnung](Bilder/KIONOV.struct-platte.webp)

### Verformung

Verformte Struktur · Ich habe die Verschiebung 120-fach dargestellt. Am Dachknoten rechts beträgt sie im Beispiel 18 mm. Die gestrichelte Linie zeigt die Ausgangslage.

![Verformung](Bilder/KIONOV.struct-form.webp)

### Rechenweg

Rechenweg für R-01 · Ich habe die beiden Auflagerkräfte und das Feldmoment mit ihrem Ansatz ins Blatt gesetzt. Das Eigengewicht ist im Testfall ausgeschaltet.

![Rechenweg](Bilder/KIONOV.struct-bericht.webp)
