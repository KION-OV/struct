# Blechträger

Die Seite berechnet die örtliche Tragfähigkeit gerader, doppelt symmetrischer I/H-Träger aus einem einheitlichen Baustahl. Grundlage sind der bestätigte Stahlstab, sein tatsächliches Profil und alle regulären STR-Kombinationen des linearen Gebäudemodells.

## Eingabe

1. Im Gebäudemodell einen gewalzten oder geschweißten Stahlträger mit passender Steifigkeit, Material, Lagerung, Gelenken und Lasten anlegen. Einwirkungsmodell für Deutschland oder Österreich festlegen und den Gesamtlauf durchführen.
2. Unter **Stahlbau** Werkstoff, Dickenbereich und nationale Parameter prüfen. Den Stab mit den tatsächlichen Kombinationen bestätigen. Der Blechträger übernimmt Geometrie, Streckgrenze, Zugfestigkeit, γM0, γM1, η, Land und Bundesland aus dieser Eingabe.
3. Unter **Blechträger** den Stab übernehmen. Ausgabe und Einführung im Projekt, nationale Festlegungen, wirksame Länge Le und Momentenbereich für die Schubverzerrung belegen. Bei mehreren Bereichen den ungünstigsten Wert wählen oder die Anwendbarkeit eines gemeinsamen Ansatzes dokumentieren.
4. An beiden Enden die Anordnung der Quersteifen und den verfügbaren Überstand erfassen. Ein Paar besteht aus zwei symmetrischen Blechen links und rechts des Stegs. Ein starrer Endpfosten besteht aus zwei solchen Paaren. Das äußere Paar steht im Überstand. Die erste und letzte Auflagerachse des Stabmodells bilden die Grenzen des gerechneten Trägers.
5. Innere Steifen mit der Station ab A, freier Breite je Blech, Dicke und Knicklängenfaktor anlegen. Die Steifen müssen beidseitig zentrisch und spaltfrei an die Gurte anschließen, ohne Ausschnitte und an beiden Enden seitlich gehalten sein. Die Schweißnähte an Steg und Gurten einschließlich Mindestdicke, βw, γM2 und Fundstelle dokumentieren.
6. Unter **Örtliche Lasteinleitung** eine Regellänge oder abweichende Lastplatten hinterlegen. Die Funktion **Druckstellen aus allen STR-Fällen ergänzen** liest die Stellen aus dem Freischnitt ein und behält vorhandene Längen. Folgt eine Lastplatte der Trägerneigung nicht, setzt das Programm ss = 0. Die Lage der Kontaktflächen und die Kraftrichtung prüfen.
7. Eingaben bestätigen und rechnen. Die maßgebende Kombination öffnet sich zuerst. Ein Klick auf das Feldschema zeigt den gewählten Bereich. Unterhalb stehen die gleichzeitigen Kräfte, örtlichen Einleitungsnachweise und Steifenprüfungen. Die Skizze kennzeichnet die wirksamen Blechbereiche bei Biegung um die starke Achse farblich. Die Pfeile geben die belastete Seite an.
8. Alle offenen Punkte zusammen mit den Nachweisen für den Gesamtstab und das Gebäude beurteilen. Änderungen am Stahlstab oder am Modell erfordern eine erneute Bestätigung.

## Berechnung

### Schnittgrößen und Laststellen

Für jede STR-Kombination liefert der Freischnitt sechs zusammengehörige Komponenten in lokalen Achsen. N ist bei Zug positiv. Erfasst werden beide Elementufer, eingetragene Stationen, Nullstellen der Querkräfte, Beulfeldgrenzen und die in Abschnitt 4.6 bezeichneten Zwischenstellen. Innerhalb eines Elements werden die Kraftverläufe linear und die Biegemomente quadratisch fortgesetzt. Bei Bedarf werden Intervalle unterteilt. Der Bericht weist die konservative Intervallgrenze getrennt von gleichzeitig wirkenden Schnittgrößen aus.

Die Last am Knoten folgt aus Fz = Vz links − Vz rechts. Am freien Ende zählt das fehlende Ufer mit null. Die auf den Träger gesetzten Punktlasten werden zusätzlich aus der jeweiligen Kombination mit ihren Faktoren ermittelt. Die Differenz zur Schnittkraftänderung ist der Anteil aus Anschluss oder Lager. So lassen sich gleiche Gegenkräfte an beiden Gurten selbst bei einem Sprung von null erkennen. Der Nutzer bestätigt die Annahme eines Druckkontakts. Negatives Fz wirkt von oben, positives Fz von unten.

Die Kraft an einer Quersteife geht direkt in deren Nachweis ein. Im freien Feld ermittelt das Programm die Lasteinleitung über den Gurt nach Abschnitt 6. Gleichgerichtete Lasten mit einem Abstand der äußeren Lastachsen unter hw werden zusätzlich als Gruppe geprüft. Bei Gegenlasten, die sich nur teilweise ausgleichen, bleibt die örtliche Lastaufteilung offen. Verteilte Lasten bestimmen den Schnittgrößenverlauf. Zusätzliche örtliche Kontaktzonen aus Linienlasten müssen im Modell als eigene Einleitungen beschrieben werden.

### Wirksame Breiten und Schubverzerrung

Die Berechnung verwendet die getrennten Querschnittswerte für zentrischen Druck sowie reine Biegung um beide Hauptachsen nach 4.3. Für Druck bleibt die Schwerelinie des doppelt symmetrischen Querschnitts erhalten. Bei Biegung werden die Verschiebung der Nulllinie und der Steiner-Anteil aus den herausgerechneten Streifen berücksichtigt. Die Walzradien bleiben in den Bruttowerten. Die Schweißnähte erhöhen die tragende Querschnittsfläche nicht.

Für die Druckgurte gilt Tabelle 4.2. Die freien Plattenbreiten enden am Walzradius oder am rechnerischen Stegrand. Unter schwacher Biegung ist der freie Rand der stärker gedrückte Rand. Die Stegverteilung nach Tabelle 4.1 beruht auf den bereits wirksamen Gurten und dem vollen Steg. Für kurze Felder untersucht die Rechnung zusätzlich das knickstabähnliche Verhalten nach 4.4(6) und 4.5.4. Sie verwendet den ungünstigsten Ansatz der Felder ohne Erhöhung gegenüber dem Langplattenwert.

Die Schubverzerrung folgt Tabelle 3.1 und dem GZT-Ansatz nach 3.3, Gleichung (3.5). Der wirksame Flanschanteil wird auf beiden Gurten erfasst. Der Grenzwert ρlim betrifft die Steifigkeit im globalen Modell. Wird er erreicht oder unterschritten, bleibt der mögliche Einfluss auf den globalen Lauf ausdrücklich offen. Die örtliche Rechnung ändert die Steifigkeit der FEM nicht.

### Schub, Biegung und Normalkraft

Für jedes Feld ergeben sich kτ nach A.3, τcr, λw und χw nach Tabelle 5.1. Die äußeren Felder verwenden bei einem einzelnen Steifenpaar die Kurve für verformbare Endsteifen. Für einen starren Endpfosten werden beide Paare, der Abstand und die Mindestfläche geprüft. Das Fehlen einer erforderlichen Auflagersteife wird ausdrücklich ausgewiesen. Zwischensteifen sind nur bei erfüllten Steifigkeits- und Tragfähigkeitsbedingungen als Feldbegrenzungen verwendbar.

Der optionale Gurtbeitrag nach 5.4 wird nur bei verfügbarer Biegetragfähigkeit der Gurte und geeigneten Feldrändern angesetzt. Die Summe ist durch (5.1) begrenzt. Die Schubinteraktion nach 7.1 verwendet den Stegwiderstand Vbw,Rd. Mf,Rd und Mpl,Rd werden bei Normalkraft reduziert. Für die plastische Bezugstragfähigkeit werden der kleinere wirksame Gurt auf beiden Seiten, der volle Steg und die Normalkraftreduktion nach EN 1993-1-1 (6.36) mit dem ungünstigeren wirksamen Axialwiderstand angesetzt. Bei einem vollständig unter Druck stehenden Steg wird der Sonderfall mit verschwindendem Gurtanteil untersucht. Zusätzlich gelten die elastischen wirksamen Querschnittswerte aus 4.6. Abschnitt 8 prüft das Ausknicken des Druckgurts in den Steg für die elastische Momententragfähigkeit.

Bei zusätzlichem Vy, Mt oder Mz erscheint eine offene räumliche Interaktion. Der ergänzende Ansatz über die ungünstige Schubspannungsüberlagerung und beide Widerstandsmomente liefert einen Prüfwert für die betrachtete Ebene.

### Örtliche Krafteinleitung

Für die drei Einleitungsarten aus Bild 6.1 werden kF, Fcr, m1, m2, die Ausbreitungslänge, λF, χF, Leff und FRd berechnet. Zuerst wird λF ohne den zweiten Ausbreitungsanteil bestimmt. Erst oberhalb von 0,5 wird m2 zugeschaltet. Für Typ c am freien Ende gilt die kleinste Ausbreitungslänge aus (6.10), (6.11) und (6.12). Der Randabstand wird von der äußeren Kontaktkante zum physischen Trägerende einschließlich Überstand gemessen.

Die Prüfung verbindet die örtliche Pressung mit der gleichzeitigen Biegung und Normalkraft nach 7.2. Bei Belastung des Zugflansches kommt das elastische Fließkriterium mit lokaler Druckspannung am Stegrand hinzu. In Deutschland wird die ergänzende Interaktion nach NCI zu Abschnitt 7, Gleichung NA.7, berücksichtigt. Bei Gegenlasten, Gruppen oder einer Querkraft unter dem halben Lastbetrag entfällt für den jeweiligen Schnitt die günstige Entlastung des Schubanteils.

### Schweißnähte und Quersteifen

Bei geschweißten Profilen wird der Schubfluss zwischen Steg und Gurt nach 9.3.5 mit der Tragfähigkeit von zwei durchlaufenden Kehlnähten verglichen. Die Scherfestigkeit folgt dem vereinfachten Verfahren nach EN 1993-1-8, 4.5.3.3. Für Steifen wird die axiale Kraft über vier Längsnähte mit einer am Anfang und Ende um die Nahtdicke gekürzten Länge übertragen. Die Mindestdicke und der Korrelationsbeiwert sind mit dem verwendeten Zusatzwerkstoff und den nationalen Regeln zu bestätigen. Zusätzliche Verbindungsdetails erfordern einen eigenen Nachweis.

Für den Korrelationsbeiwert gilt als Untergrenze der zum Nennstahl gehörende Wert nach Tabelle 4.1. Die abweichenden Werte für S420 und S460 werden nur bei ausdrücklich belegter Anwendung des [deutschen Anhangs von 2010](https://www.niedersachsen.de/download/80828/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37j.pdf#page=157) zugelassen. Der Schweißnahtansatz setzt γM2 mindestens 1,25 voraus.

Der Steifenquerschnitt berücksichtigt je angrenzender Seite einen begrenzten Stegstreifen. Zwei benachbarte Steifen erhalten höchstens die halbe Feldbreite je Seite. Das Programm prüft Mindestträgheitsmoment, Breite der freien Blechkante, Drillknicken, Kontaktpressung, Steifenquerschnitt, Schweißnähte und Knicken aus der Stegebene mit Knicklinie c. Die Normalkraft der Steife setzt sich aus der Knotenkraft und ungünstigen Schubanteilen der Nachbarfelder zusammen. Die gelenkig gelagerte, sinusförmig vorverformte Quersteife wird zusätzlich nach 9.2.1 untersucht. Die Abtriebskräfte erhöhen die maßgebende Druckkraft für den Biegeanteil. Bei Erreichen der elastischen Verzweigung bleiben Verformung und Spannung offen.

## Ausgaben und Quellen

| Grundlage | Verwendung |
|---|---|
| [EN 1993-1-5 im amtlichen Anlagenband 37i](https://www.niedersachsen.de/download/80810/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37i.pdf) | Abschnitte 2 bis 9 und A.3 der ersten Generation. Die Änderungen und nationalen Regeln sind gesondert zu beachten. |
| [EN 1993-1-1 im amtlichen Anlagenband 37h](https://www.niedersachsen.de/download/80808/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37h.pdf) | Klassifizierung, elastischer Spannungsnachweis, Normalkraftreduktion und Knicklinie c. |
| [EN 1993-1-8 im amtlichen Anlagenband 37j](https://www.niedersachsen.de/download/80828/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37j.pdf#page=54) | Durchlaufende Kehlnähte und vereinfachte Scherfestigkeit. |
| [DIN EN 1993-1-5:2019-10](https://www.dinmedia.de/de/norm/din-en-1993-1-5/310508188) und [DIN EN 1993-1-5/NA:2018-11](https://www.dinmedia.de/de/norm/din-en-1993-1-5-na/294818801) | Ausgabenzuordnung und Änderungshinweise. Die deutsche Referenzrechnung wurde zusätzlich gegen die vorhandenen Ausgaben DIN EN 1993-1-5:2017-07 und DIN EN 1993-1-5/NA:2016-04 geprüft. |
| [ÖNORM EN 1993-1-5:2020-01-15](https://www.austrian-standards.at/de/shop/onorm-en-1993-1-5-2020-01-15~p2507361) und [ÖNORM B 1993-1-5:2008-05-01](https://www.austrian-standards.at/de/shop/onorm-b-1993-1-5-2008-05-01~p1654159) | Ausgabenzuordnung. Der vollständige österreichische Anhang war öffentlich nicht einsehbar. Nationale Parameter, abweichende Interaktionen und Anwendbarkeit müssen im Projekt belegt werden. |

In Deutschland gelten für den hinterlegten Hochbauansatz bis S460 η = 1,2 und ρlim = 0,5. Für Österreich kommen η, γM0 und γM1 aus der bestätigten Stabbemessung. ρlim wird gesondert eingegeben. Die ergänzende deutsche Gleichung NA.7 wird ausschließlich bei deutscher Zuordnung verwendet. Die neueren deutschen Ausgaben mit [NA:2026-04](https://www.dinmedia.de/de/norm/din-en-1993-1-5-na/399086660) sind nicht Teil dieses Rechenwegs.

## Geltungsbereich

Die Berechnung setzt einen geraden, gleichförmigen, ungelochten Träger mit rechteckigen Stegfeldern, seitlich gehaltenen Gurten und zentrischen Druckeinleitungen voraus. Sie ist auf Hochbau mit statischen Lasten, einem Werkstoff, mindestens 3 mm dicken Blechen und symmetrischen Quersteifen begrenzt. Längssteifen, Hybrid- und Kastenträger, Brücken, schiefe Felder, exzentrische oder einseitige Steifen, Ermüdung, Brand, lokale Anschlussdetails und globale Stabilität benötigen eigene Verfahren. Für die Kombination eines Kontakts mit unabhängigen Querbeanspruchungen der Steife ist ein eigener Lastpfad nachzuweisen. Das Modul erteilt keine Freigabe.

Der Bericht `kionov.plate-girder/1` führt pro Träger die Eingabe, die vollständigen Kombinationen mit Faktoren, die Schnittgrößen, Berechnungswerte und offenen Punkte. Fehlende oder veraltete Zuordnungen erhalten ein Feld `blocked`. Die Ausnutzung beschreibt die gerechneten Kriterien. Die fachliche Prüfung bleibt auch unterhalb von 1 offen.

## Rechenkontrolle

Die beiden gespeicherten Prüfstände enthalten einen 6 m langen Träger mit 900 mm Höhe, 300 mm Flanschbreite und 6 mm Stegdicke. Eine Quersteife bei 3 m teilt den Steg in zwei Felder. Beide Beispiele sind als synthetisch gekennzeichnet.

Im deutschen Beispiel beträgt die Flanschdicke 16 mm. Mit 3 000 mm Feldlänge, 868 mm lichter Steghöhe, E = 210 GPa, fy = 355 MPa und γM1 = 1,1 ergeben sich die folgenden unabhängigen Kontrollwerte.

| Größe | Wert |
|---|---:|
| Schubbeulwert kτ | 5,674855 |
| Kritische Schubspannung | 51,4653 MPa |
| Bezogener Schlankheitsgrad λw | 1,996046 |
| Abminderungsfaktor bei starrem Endpfosten | 0,508151 |
| Steganteil Vbw,Rd | 493,1048 kN |
| Widerstand FRd an einer einzelnen Druckstelle mit ss = 140 mm | 254,1204 kN |

Bei der Kombination mit Lastfaktor 1,35 ergeben sich aus dem statischen Gleichgewicht die Auflagerkräfte 210,6 und 153,9 kN. Links der ersten Punktlast wirken gleichzeitig N = −162 kN, Vz = −156,6 kN und My = −367,2 kNm. Die Differenz zur rechten Querkraft ergibt −121,5 kN. Gemeinsam mit der zweiten Last bei 2,4 m beträgt die örtliche Gruppenlast 202,5 kN.

Im österreichischen Beispiel ist der Flansch mit 10 mm Dicke ebenfalls schlank. Bei 4 m wirken zusätzlich zwei gleich große Gegenkräfte an den beiden Gurten. Die Querkräfte ergeben dort keinen Sprung. Die Zuordnung der ursprünglichen Lasten erfasst dennoch je 47,25 kN für die Prüfung nach Typ b.

Die Tests prüfen außerdem die Interaktion bei hohem Schub, einen vollständig gedrückten Steg, Typ c am freien Ende, das Versagen einer zu weichen Quersteife sowie ungültige Zuordnungen. Der optionale Prüfexport über `STRUCT_BLECH_ORDNER` legt `Blech-DE.json` und `Blech-AT.json` ohne Überschreiben in einem vorhandenen absoluten Zielordner an und liest die Dateien erneut ein.
