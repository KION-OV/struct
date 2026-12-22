
# EC8 im räumlichen Gesamtmodell

## Ablauf

In den [EC8-Grundlagen](Erdbeben.md) Erdbeben und Vertikalanteil aktivieren. Standort, Boden, Bedeutung, Landesgeltung, Massen, Geschosse, horizontales Spektrum, Dämpfung und Torsion bleiben dort gemeinsam gepflegt. Bei erforderlicher Vertikalkomponente den räumlichen Dialog verwenden. Hier die zusätzliche Z-Gefährdung, Verfahrensbelege, qd,Z und Kombination, P-Δ-Entscheidung, Regelmäßigkeit und Duktilität ergänzen. Einträge der Grundmaske werden in den gemeinsamen Prüfschlüssel aufgenommen. Die horizontale Einzelrechnung muss dafür nicht bestätigt sein.

Die Vorschau lässt sich abbrechen. Bei fehlenden Bezugsformen zuerst mit 0 die Massenanteile je Form ansehen. Anschließend die maßgebenden horizontalen Grundformen ab 1 in der Grundmaske eintragen. Prüfen, ob sie auch für den Duktilitätsansatz gelten. Berichtsindizes von Knoten, Elementen und Tabellen beginnen bei 0. Die Bestätigung bindet Eingaben an den Modellstand. Sie erteilt keine Freigabe. Die Ausgabe trennt Blockaden, Überschreitungen und offene Nachweise.

## Massen und Anregung

Die vorhandene inverse Blockiteration erfasst die drei Translationen aller beweglichen Massenknoten einschließlich vertikaler Schwingungen. Keine zusätzliche ebenenweise Z-Ersatzrechnung. Die statisch verbleibenden Freiheitsgrade des gemeinsamen FEM-Netzes bleiben wirksam. Die modale Einheitslast ist Mφ. Aus ihrer Komponentensumme folgt Γ je Richtung, bei Einheitsmodalmasse ist Γ² die effektive Masse. Die rekonstruierte Eigenform wird nochmals mit φᵀMφ geprüft. Der Löser behält seine Grenzen für Genauigkeit und Modellgröße. Das räumliche Modul verlangt pro Achse mindestens 95 % als rechnerische Absicherung gegen eine ausgelassene Form mit mehr als 5 % Anteil. Das ist eine konservative Programmgrenze. Reichen 64 Formen für die vertikale Massenabdeckung nicht aus, bleibt der Lauf gesperrt.

Für Z entweder endgültige Sd-Werte in m/s² ab T = 0 eintragen oder bei 5 % Dämpfung das vierteilige Bemessungsspektrum mit S = 1, av,R, γI, eigener Plateaukonstante C, qZ von 1 bis 1,5, eigenen TB, TC, TD und β vorgeben. Die Multiplikatoren zu av,R γI lauten

- bis TB linear von 2/3 auf C/qZ
- bis TC konstant C/qZ
- bis TD max(β, C/qZ · TC/T)
- bis 4 s max(β, C/qZ · TC TD/T²).

Die Parameter des elastischen Vertikalspektrums dürfen nicht ungeprüft als Werte des Bemessungsspektrums verwendet werden. Außerhalb der Kurve wird nicht extrapoliert. Die [JRC-Beispiele zur Gebäudeauslegung](https://eurocodes.jrc.ec.europa.eu/sites/default/files/2022-06/EC8_Seismic_Design_of_Buildings-Worked_examples-main_only.pdf#page=35) unterscheiden die vertikale Gefährdung und eigene Eckperioden. Für [DIN EN 1998-1/NA:2023-11](https://www.dinmedia.de/de/norm/din-en-1998-1-na/368322990) und [ÖNORM B 1998-1:2017-07-01](https://www.austrian-standards.at/de/shop/onorm-b-1998-1-2017-07-01~p2314984) sind landesspezifische Parameter und Geltung projektbezogen mit Ausgabe und Abschnitt einzutragen. Die Kataloge belegen Ausgaben. Die Beispielwerte sind frei gewählte Rechenproben.

Die Antwort jeder Eigenform wird mit Γ Sd der jeweiligen Anregung gewichtet. Die CQC-Regel arbeitet mit vorzeichenrichtigen Einzelwerten und gemeinsamer Dämpfung. Bei Verschiebungen wirken qd und qd,Z je Anregungsrichtung. Die statischen zufälligen Torsionspaare der horizontalen Berechnung werden betragsmäßig je Richtung ergänzt. Z enthält die dynamische räumliche Kopplung. Die drei Richtungsbeträge werden mittels SRSS oder mit einer Leitrichtung und zwei belegten Nebenanteilen kombiniert. Dazu werden alle drei Leitrichtungen und ungünstige Vorzeichen je Skalar berücksichtigt. Jedes Intervall bezieht sich ausschließlich auf seine Ergebnisgröße um den Bezugszustand G + ψ₂ Q. Minima und Maxima sind keine gleichzeitigen Schnittgrößen für Bauteilnachweise oder die Bewehrungsplanung.

## Geschosse und P-Δ

Dynamische Massen beruhen auf G + φ ψ₂ Q. Die statischen Gewichtskräfte werden mit derselben räumlichen Lastverteilung und φ = 1 neu bilanziert. Ptot summiert das Geschossband und alle darüber liegenden Bänder. Die ruhende Basismasse geht nur in den Gesamtgewichtsabgleich ein. Die modale Geschossquerkraft wird aus den horizontalen Erregerkräften am und über dem Geschoss vor CQC gebildet. Die zusätzlichen Torsionspaare sind resultierendenfrei.

Die massengewichteten Deckendifferenzen werden vor der modalen Überlagerung ermittelt. Neben der mittleren Drift werden Massenknoten mit gleichen XY-Koordinaten verglichen. Über der Basis gilt die feste Bezugsebene. Fehlende Deckungsgleichheit erscheint unter unpairedNodes. Die Kontrolle umfasst keine nicht modellierten Fassadenpunkte.

Nach [JRC zu EN 1998-1, 4.4.2.2](https://eurocodes.jrc.ec.europa.eu/sites/default/files/2022-06/EC8_Seismic_Design_of_Buildings-Worked_examples-main_only.pdf#page=162) wird θ = Ptot dr / (Vtot h) geprüft. Das Programm verwendet den größeren Wert aus direkter Richtung und ergänzendem Vergleich der räumlichen Hüllen. Bis 0,10 bleibt der Faktor 1. Über 0,10 bis 0,20 kann nach ausdrücklicher fachlicher Wahl der größte Faktor 1/(1−θ) für alle seismischen Anteile angesetzt werden. Darüber sperrt die vereinfachte Rechnung und fordert eine genauere Analyse. Über 0,30 ist die Stabilitätsgrenze verletzt. Die reduzierte Drift ν dr/h wird mit dem projektspezifischen Grenzwert verglichen. Keine nichtlineare Zeitverlaufsberechnung.

## Regelmäßigkeit und Duktilität

Drei statische Lasten pro Geschoss erzeugen Einheitskräfte in X und Y sowie ein Einheitsmoment im Massenzentrum. Die reziproke 3×3-Nachgiebigkeit liefert den Querabstand |Cθd/Cθθ| sowie r² = Cdd/Cθθ − (Cθd/Cθθ)². Die Prüfung umfasst Schlankheit bis 4, Abstand bis 0,3 r und r mindestens gleich dem Massenträgheitsradius. Sie folgt dem [JRC-Beispiel zur Grundrissregelmäßigkeit](https://eurocodes.jrc.ec.europa.eu/sites/default/files/2022-06/EC8_Seismic_Design_of_Buildings-Worked_examples-main_only.pdf#page=49). Die Werte sind bei flexiblen Decken oder verteilten Zwischenmassen nur Indikatoren. Symmetrie, Kompaktheit, steife Scheiben und vertikale Stetigkeit benötigen zusätzlich eine Projektbeurteilung. Die Anwendung trifft keine automatische Systemklassifikation.

Für dissipative Bereiche von Stahlbetontragwerken DCM/DCH wird die [Grundanforderung an die Krümmungsduktilität](https://eurocodes.jrc.ec.europa.eu/sites/default/files/2022-06/Fardis_2008.pdf#page=9) je Richtung als 1 + 2(q₀ − 1) max(1, TC/T₁) ausgewertet. Das vorhandene Minimum ist zu belegen. Systemabhängige Anpassungen von q₀, Material-, Detail-, Umschnürungs- und Kapazitätsregeln bleiben separat. Die zulässige Grenze für qH muss alle maßgebenden Abminderungen berücksichtigen. Keine Freigabe bei offenem Detailstand.

## Bericht

Bei aktivem Vertikalanteil enthält `seismicDesign` das Schema `kionov.ec8-spatial/1`. Die räumliche Rechnung verwendet dieselben Projekt- und Massendaten wie die horizontale. Fehlen die Angaben für Z, weist der Bericht die Sperre aus. Bei einem Wechsel auf eine rein horizontale Berechnung bleiben die XYZ-Eingaben bis zum gezielten Entfernen im Projekt gespeichert.
