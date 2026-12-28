---
title: Looking after the library
parent: User guide
nav_order: 4
permalink: /guide/library/
---

# Looking after the library

The library staff, and admins, keep the works with their PDFs and parts, the list of instruments and the paper archive. They
make, change and delete every ensemble and say who leads it.

## Works

*Library* lists every work as a table: sort it by a column, choose the columns, filter by title, composer or tag. The device
remembers how you like it. Tick several works to *Give to ensemble …* or delete them.

![The library as a table of works]({{ '/assets/screenshots/library-en.png' | relative_url }})

*Title of a new work* and *Add work* make one. On its page *Edit details* has the composer, arranger, lyricist, publisher,
instrumentation, difficulty, duration, tags, the place in the archive, the number at the rights society, the source or
licence, and notes. Names and tags the library has already are suggested while you type.

## PDFs and parts

A work has **files** – the PDFs as they were uploaded – and **parts**, each made of pages of a file.

1. **Upload:** drop PDFs onto the page of the work, or choose them, several at once if you like. A work takes the same file
   only once. A file may have 200 MB, unless your server says otherwise.
2. **Details from the PDF:** the first file of a work is read for its title, composer, arranger and publisher; *Read details*
   does it again. What was found is offered to take over or discard. Nothing is replaced unless you tick it.
3. **Parts:** a file with several parts is split:
   - *Recognise parts* reads the top of every page and proposes the parts – "2. Trompete in B", "Direktion". A page without
     a heading belongs to the part before it. Check the proposals, *Adjust* what is wrong, and create the ticked ones at once.
   - Or by hand: click the pages, with Shift for a range, say instrument, number and label, and *Create part*.

   A part without an instrument, such as the full score, is for the leaders.

![A file with several parts, and what was recognised in it]({{ '/assets/screenshots/split-en.png' | relative_url }})

Scans are read too. That takes the server some seconds a page, in the background; *Recognise parts* says so while a file is
still being read. Recognition only proposes. If your server also uses an AI, the page to import says so.

## Importing a folder

To bring in a collection – a folder in Google Drive, for example: right-click, *Download* gives a ZIP – open *Import a folder*
in the library and drop a ZIP, PDFs or a folder there.

- Each folder with PDFs becomes a **work** of that name; the folders above it become **tags**.
- A PDF whose name says an instrument ("Trompete 2.pdf") becomes that part; one that looks like a score becomes a part without
  an instrument; everything else is only uploaded, and split later on the page of the work.
- *Recognise from contents* also reads the first page of each PDF: title, composer, arranger, publisher and part. If the name
  of the file says the part, that counts.
- **Works that are there already**, by their title, are left out until you decide: *Add the files to the existing work* or
  *Create a separate work*.
- You see everything before anything is uploaded, and change titles, tags and parts, or leave things out. Files that are too
  large, or no PDFs, are listed as skipped.

Keep the page open until the import is finished. Afterwards it lists what was there already, and what is *Still to split*.

## Instruments

*Instruments* is your organisation's own list, in families. Rename them, add missing ones with their key and other names
("Alto Sax, A-Sax" – they help to recognise file names), and order the families. It begins as a copy of the list notenwart
has built in. An instrument in use cannot be deleted; **merge** one that is there twice into the one that stays. Its parts and
members move over, and its names become other names. That cannot be undone.

## Paper archive and loans

Where a work is kept – "cabinet 3, shelf B" – is in its details. To lend printed parts, go to *Paper archive* on the page of
the work: what – the complete set or one part –, how many copies, to whom – someone in the library or any name –, and until
when; then *Lend*.

*Loans*, in the library, lists what is out, with what is late marked. *Mark as returned* takes back one or several. A work whose
printed parts are lent cannot be deleted before they are back. Whoever borrowed something sees it under *My music* and is
reminded.

## Deleting

What is deleted is gone from the library at once, and for good after 30 days. Until then an admin or the library staff can
still get the files back, but only through [the API of aktujo]({{ '/operations/' | relative_url }}#files), not in the
browser.
