<p align="center">
  <picture>
    <source srcset="docs/assets/notenwart-lockup-on-dark.svg" media="(prefers-color-scheme: dark)">
    <img src="docs/assets/notenwart-lockup-on-light.svg" alt="notenwart" width="420">
  </picture>
</p>

# notenwart

Self-hosted sheet music library for choirs, orchestras, bands and music schools.

> **Status: being rebuilt.** This branch puts notenwart on [kernoid](https://github.com/kernoid/kernoid) (accounts,
> sign-in) and [aktujo](https://github.com/aktujo/aktujo) (documents). So far the library staff keeps people, works,
> PDFs and the parts cut from them, instruments and ensembles in it, and everyone opens and downloads the parts for what
> they play. Folders and ZIPs are imported, with what the pages say recognised. There is no viewer to play from yet, and there are no programmes, loans or recordings. What is missing and in which order it comes is in
> [RFC 0001](docs/rfc/0001-on-kernoid-and-aktujo.md). To use notenwart today, take
> [version 0.1.0](https://github.com/notenwart/notenwart/tree/v0.1.0). There is no way yet to move its data over.

A project of [falkOSS](https://falkoss.org).

## Trying it

notenwart is one program; it needs PostgreSQL 18. Build it as described in
[Contributing](docs/contributing.md), then:

```sh
cp deploy/notenwart.toml notenwart.toml   # fill in the database, the paths and the key
notenwart set-up --organisation "Town Band" --administrator anna@example.org
notenwart serve
```

`set-up` prints a link where the administrator chooses a password. Then open <http://notenwart.localhost:18080/notenwart/> and set
up the library. More in [Running a server](docs/operations.md).

## What is where

| Path | What |
|---|---|
| `crates/notenwart-core/` | The domain without I/O: roles, built-in instruments, the import of people, works and parts, PDF pages |
| `crates/notenwart-store/` | notenwart's own tables in PostgreSQL and every SQL query on them |
| `crates/notenwart-service/` | Every command and query, with the caller's role checked |
| `crates/notenwart-api/` | The HTTP API under `/notenwart/api/v1` |
| `crates/notenwart-web/` | The built web app, in the binary |
| `crates/notenwart/` | The program: `serve`, `set-up`, `openapi` |
| `web/` | The web app's source (Vite, Svelte 5, TypeScript) |
| `api/openapi.json` | The description of the API, written by `notenwart openapi` – **MIT-licensed**, the base for every client |
| `docs/` | The documentation, with the design decisions in `docs/rfc/` |

## The name

```
NOTEN + WART → notenwart
```

*Noten* is German for sheet music, and a *Wart* is a keeper – as in *Torwart*, the goalkeeper. In German orchestras and
bands the *Notenwart* is the member who looks after the sheet music: keeps the library, hands out the parts and
collects them again. Few people outside music know the word, and even inside the job happens in the background – until
a part is missing. Say *NOH-ten-vart*.

## Licence

notenwart is free software under the [GNU AGPL-3.0-or-later](LICENSE). The API description in `api/` is under the
[MIT licence](api/LICENSE), so clients can be written under any licence. The name and logo are not covered by these
licences.

Operators are responsible for the rights to the sheet music they upload and share; notenwart only provides the
software.

Contributions are welcome under the [Developer Certificate of Origin](https://developercertificate.org/): sign off
every commit (`git commit -s`).
