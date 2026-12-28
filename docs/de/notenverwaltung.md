---
title: Notenverwaltung
parent: Deutsch
nav_order: 4
permalink: /de/notenverwaltung/
lang: de
---

# Notenverwaltung

Die Notenverwaltung – und Admins – pflegt die Werke mit ihren PDFs und Stimmen, die Liste der Instrumente und das Papierarchiv.
Sie legt Ensembles an, ändert und löscht sie und bestimmt, wer sie leitet.

## Werke

*Bibliothek* zeigt alle Werke als Tabelle: nach einer Spalte sortieren, die Spalten wählen, nach Titel, Komponist oder
Schlagwort filtern. Das Gerät merkt sich, wie du es magst. Kreuze mehrere Werke an, um sie *Einem Ensemble geben …* oder zu
löschen.

![Die Bibliothek als Tabelle von Werken]({{ '/assets/screenshots/library-de.png' | relative_url }})

*Titel eines neuen Werks* und *Werk anlegen* legen eines an. Auf seiner Seite stehen unter *Details bearbeiten* Komponist,
Arrangeur, Texter, Verlag, Besetzung, Schwierigkeit, Dauer, Schlagwörter, der Standort im Archiv, die Werknummer, Quelle oder
Lizenz und Notizen. Namen und Schlagwörter, die es schon gibt, werden beim Tippen vorgeschlagen.

## PDFs und Stimmen

Ein Werk hat **Dateien** – die PDFs, wie sie hochgeladen wurden – und **Stimmen**, jede aus Seiten einer Datei.

1. **Hochladen:** PDFs auf die Seite des Werks ziehen oder auswählen, auch mehrere auf einmal. Dieselbe Datei nimmt ein Werk nur
   einmal. Eine Datei darf 200 MB haben, wenn euer Server nichts anderes sagt.
2. **Details aus dem PDF:** Die erste Datei eines Werks wird nach Titel, Komponist, Arrangeur und Verlag durchgesehen; *Details
   auslesen* tut es noch einmal. Was gefunden wurde, kannst du übernehmen oder verwerfen. Ersetzt wird nur, was du ankreuzt.
3. **Stimmen:** Eine Datei mit mehreren Stimmen wird aufgeteilt:
   - *Stimmen erkennen* liest den oberen Rand jeder Seite und schlägt die Stimmen vor – „2. Trompete in B“, „Direktion“. Eine
     Seite ohne Überschrift gehört zur Stimme davor. Prüfe die Vorschläge, nimm *Anpassen*, wo etwas nicht stimmt, und leg die
     angekreuzten auf einmal an.
   - Oder von Hand: Seiten anklicken, mit Umschalt einen Bereich, Instrument, Nummer und Bezeichnung angeben, *Stimme anlegen*.

   Eine Stimme ohne Instrument, etwa die Partitur, ist für die Leitung.

![Eine Datei mit mehreren Stimmen, und was darin erkannt wurde]({{ '/assets/screenshots/split-de.png' | relative_url }})

Auch Scans werden gelesen. Das braucht einige Sekunden je Seite, im Hintergrund; *Stimmen erkennen* sagt es, solange eine Datei
noch gelesen wird. Die Erkennung schlägt nur vor. Nutzt euer Server zusätzlich eine KI, steht es auf der Seite zum Importieren.

## Einen Ordner importieren

Um eine Sammlung zu übernehmen – etwa einen Ordner aus Google Drive: Rechtsklick, *Herunterladen* ergibt eine ZIP-Datei –, öffne
in der Bibliothek *Ordner importieren* und zieh eine ZIP-Datei, PDFs oder einen Ordner hinein.

- Jeder Ordner mit PDFs wird ein **Werk** mit seinem Namen; die Ordner darüber werden **Schlagwörter**.
- Ein PDF mit einem Instrument im Namen („Trompete 2.pdf“) wird diese Stimme, eines, das nach Partitur aussieht, eine Stimme ohne
  Instrument; alles andere wird nur hochgeladen und später auf der Seite des Werks aufgeteilt.
- *Aus dem Inhalt erkennen* liest auch die erste Seite jedes PDFs: Titel, Komponist, Arrangeur, Verlag und Stimme. Nennt der
  Dateiname die Stimme, gilt er.
- **Werke, die es schon gibt**, dem Titel nach, bleiben weg, bis du entscheidest: *Dateien zum vorhandenen Werk hinzufügen*
  oder *Eigenes Werk anlegen*.
- Du siehst alles, bevor etwas hochgeladen wird, und änderst Titel, Schlagwörter und Stimmen oder lässt etwas weg. Zu große
  Dateien und solche, die keine PDFs sind, werden als übersprungen aufgeführt.

Lass die Seite offen, bis der Import abgeschlossen ist. Danach steht dort, was es schon gab und was *Noch aufzuteilen* ist.

## Instrumente

*Instrumente* ist die Liste eurer Einrichtung, nach Familien. Benenne sie um, füge fehlende hinzu, mit Stimmung und weiteren Namen
(„Alto Sax, A-Sax“ – sie helfen, Dateinamen zu erkennen), und ordne die Familien. Sie beginnt als Kopie der Liste, die notenwart
mitbringt. Ein verwendetes Instrument lässt sich nicht löschen; **führe** ein doppeltes mit dem **zusammen**, das bleibt. Seine
Stimmen und Mitglieder ziehen um, seine Namen werden weitere Namen. Rückgängig machen lässt sich das nicht.

## Papierarchiv und Ausleihen

Wo ein Werk steht – „Schrank 3, Fach B“ –, steht in seinen Details. Gedruckte Noten verleihst du auf der Seite des Werks unter
*Papierarchiv*: was – den kompletten Satz oder eine Stimme –, wie viele Exemplare, an wen – jemanden aus der Bibliothek oder einen
beliebigen Namen – und bis wann; dann *Ausleihen*.

*Ausleihen*, in der Bibliothek, zeigt alles, was draußen ist, Überfälliges markiert. *Als zurückgegeben vermerken* nimmt eines
oder mehrere zurück. Ein Werk, von dem Noten verliehen sind, lässt sich erst löschen, wenn sie zurück sind. Wer etwas ausgeliehen
hat, sieht es unter *Meine Noten* und wird erinnert.

## Löschen

Was gelöscht wird, ist sofort aus der Bibliothek verschwunden, und nach 30 Tagen endgültig. Bis dahin kommen Admins und die
Notenverwaltung noch an die Dateien, aber nur über [die Schnittstelle von aktujo]({{ '/operations/' | relative_url }}#files),
nicht im Browser.
