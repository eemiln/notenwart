# Changelog

Every user-visible change gets a line under `## [Unreleased]`; a release turns
that section into the version's.

## [Unreleased]

## [0.1.6] – 2026-12-07

- Monitoring tokens: an admin makes a token on the system page for a monitoring tool (a status page, a dashboard tile).
  With `Authorization: Bearer nwm_…` the tool reads `GET /api/monitoring` – the version and the organisation's counts of
  people, ensembles, works, parts, recordings and stored bytes – and nothing else: a token is no sign-in and sees no
  person. The token is shown once, only its hash is stored, and an admin revokes it at once (up to 20 working tokens).

## [0.1.5] – 2026-12-07

- Email texts are no longer in the code: the server takes them from the same language files as the web app (`web/src/lib/i18n/de.ts`, `pl.ts`; the build also writes them as `locales/*.json`, which the binary embeds), and the code holds only the English texts. A text without a translation stays English. Polish emails (`NOTENWART_LANGUAGE=pl`) use the Polish plural forms (1, 2–4, 5+) in their subjects. A test checks that every email text has a German and a Polish entry.

## [0.1.4] – 2026-12-04

- Parts open on browsers without `Promise.withResolvers` (before Chrome 119, Safari 17.4, Firefox 121 – for example
  Chrome 109, the last one for Windows 7 and 8): the error "Promise.withResolvers is not a function" is gone. Even
  pdf.js's legacy build does not polyfill it, so the app does, on the page and in pdf.js's worker.

## [0.1.3] – 2026-11-29

- Concert history: taking a work away from an ensemble no longer removes it from the ensemble's programmes (they show
  it as *not in the ensemble*, with one button to give the works back). Programmes dated in the past go to an
  *Archive* of the ensemble, and *Repeat* (`POST /api/programs/{id}/duplicate`) copies one with works, order, breaks
  and notes under a new name and date; works the ensemble no longer has come back to it.

## [0.1.2] – 2026-11-28

- Offline start is fast: the app learns once (first request, 5 s at most) that the network is down and stops asking it
  at every tap, instead of every request waiting 15 s or more; a background probe notices when it is back.

## [0.1.1] – 2026-11-28

- Polish: the web app and the emails (`NOTENWART_LANGUAGE=pl`) can be set to Polish.
- Page turners that fake vertical swipes work in the viewer: swipe up turns back, swipe down forward (left and
  right button).
- The web app is built with Vite and Svelte, without SvelteKit; the server is a workspace of crates (core, store,
  app, API, terminal interface) with the API description generated from the code (`api/openapi.json`).
- Strict Content-Security-Policy for the web app.
- `notenwart tui`: a console in the terminal for the server's operator – server facts and setup checklist, people
  (search, invite, role, delete), ensembles and works – with keyboard and mouse.
- Scans with JPEG 2000 or JBIG2 images show their pages: pdf.js gets its image decoders, standard fonts and
  character maps from the app itself (also offline).
- Parts show on older browsers too: pdf.js is loaded as its legacy build, which brings polyfills for newer JavaScript
  functions. Before, the viewer stayed black where one was missing (for example Firefox 139 on an e-ink tablet).

## [0.1.0] – 2026-10-29

First public release.

- Library: works with details (composer, arranger, lyricist, publisher, work number, duration, tags, place in the
  paper archive), PDF upload to S3-compatible storage or a local directory, splitting PDFs into parts; search and
  tables with sorting, columns, filters and bulk actions.
- Import a whole folder of sheet music (a Google Drive download as ZIP, a ZIP or a folder), with "Recognise from
  contents" reading title, composer, arranger, publisher and part from the first page of each PDF – digital ones
  and scans (OCR); "Recognise parts" splits a PDF with all parts. Operators can add an external AI (Anthropic or any
  OpenAI-compatible API, also local); it is off unless configured.
- People and roles (admin, librarian, leader, member): sign-in with password, one-time links or single sign-on
  (OpenID Connect), invitations, import from a CSV, avatars.
- Ensembles with members, their instruments and part numbers, and works; "My music" lists one's parts; single
  parts for one member; each organisation's own instrument catalogue.
- Full-screen viewer with half-page turns, two pages side by side and page-turner pedals; parts kept on the device
  for playing offline; personal annotations and shared markings by leaders; printing with annotations.
- Programmes with start time, venue, breaks, durations and a printable running order; set list for the GEMA (or
  another performing rights society) as print and CSV.
- Paper archive: loans of printed parts with due dates and reminders.
- Recordings for works and parts, played in the viewer slower or faster, with A–B repeat.
- Guest links for substitutes, notifications in the app and by email, a system page with a setup checklist.
- Data protection: data export per person, deletion record, selecting former members.
- The web app speaks German and English; emails follow `NOTENWART_LANGUAGE`.
- Running a server: container image `ghcr.io/notenwart/notenwart`, `deploy/compose.yaml` with optional Caddy for
  HTTPS, backup and restore scripts; documentation site for notenwart.dev with a user guide in English and German.
