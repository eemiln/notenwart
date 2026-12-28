---
title: API
nav_order: 6
permalink: /api/
---

# API

The web app uses a JSON API under `/notenwart/api/v1`. It is described in the server's code and written out as
[`api/openapi.json`](https://github.com/notenwart/notenwart/blob/main/api/openapi.json) (OpenAPI). Unlike the rest of
notenwart the description is under the **MIT licence**, so clients can be written and generated from it under any licence.

The accounts, sessions and documents are not in it: a notenwart answers kernoid's API under `/v1` and aktujo's under
`/aktujo/api/v1` as well, each with its own description.

## Conventions

- **Signing in** is kernoid's: a session cookie from the page at `/login/account`. A request without a session gets 401.
- **Changes** over the cookie need the header `kernoid-csrf: 1` and come from the server's own origin.
- **Roles** decide what a request may do: `admin`, `library`, `leader`, `member`. What a person may not see is left out by
  the server; a client never has to filter.
- **JSON** with `snake_case` fields; ids are UUIDs, times RFC 3339.
- **Errors** come as `{"code": "<code>", "error": "<text>"}` with the HTTP status. Go by the code; the text is for people
  and in English.

## What there is

| Request | What | Who |
|---|---|---|
| `GET /status` | who is signed in, and where the library stands | everyone with an account |
| `POST /library` | sets up the library | administrators of the organisation |
| `GET /people` | the people with role and ensembles | `admin`, `library` |
| `POST /people`, `PATCH` and `DELETE /people/{account}` | adds, gives a role, takes out | `admin` |
| `POST /people/{account}/link` | a link to choose a password | `admin` who may manage accounts |
| `POST /people/import` | many people from a table; `trial` only checks | `admin` |
| `GET /instruments` | the instruments | everyone in the library |
| `POST /instruments`, `PUT` and `DELETE /instruments/{instrument}`, `POST …/merge` | adds, changes, deletes, folds one into another | `admin`, `library` |
| `/instrument-families` | the same for the families | reading everyone, else `admin`, `library` |
| `GET /works`, `/works/{work}` | search with `q`, `tag` and `limit`; a work with files and parts | `admin`, `library`; `leader` for the works of ensembles they lead |
| `GET /works/suggestions` | what was written about works before | `admin`, `library` |
| `POST /works`, `PUT` and `DELETE /works/{work}` | adds, writes anew, deletes a work | `admin`, `library` |
| `POST /works/{work}/sources?name=…` | uploads a PDF, which is the body | `admin`, `library` |
| `POST /recognition` | what the first page of a PDF says, which is the body; nothing is kept | `admin`, `library` |
| `GET /sources/{source}/recognition` | the same for an uploaded file | `admin`, `library` |
| `GET /sources/{source}/proposals` | the parts in it, by the tops of its pages; 409 `not_read` while it is being read | `admin`, `library` |
| `GET /sources/{source}/file`, `…/pages/{page}` | the PDF, a picture of a page | whoever sees its work |
| `DELETE /sources/{source}` | deletes it with its parts | `admin`, `library` |
| `POST /works/{work}/parts`, `PATCH` and `DELETE /parts/{part}` | cuts, changes, deletes a part | `admin`, `library` |
| `GET /music` | one's own ensembles with the works and parts one sees there | everyone in the library |
| `GET /parts/{part}/file` | the PDF of a part; right after a change it may answer 409 `not_ready` for a moment | whoever sees it |
| `GET /ensembles`, `/ensembles/{ensemble}` | the ensembles with members and works; all for `admin` and `library`, else one's own | everyone in the library |
| `POST /ensembles`, `DELETE /ensembles/{ensemble}` | adds, deletes one | `admin`, `library` |
| `PUT /ensembles/{ensemble}`, `…/candidates`, `…/members/{account}`, `…/works` | name, people to add, members, works | `admin`, `library`, whoever leads it |
| `GET /ensembles/{ensemble}/grants`, `PUT` and `DELETE …/{account}/{part}` | single parts for one member | `admin`, `library`, whoever leads it |
| `POST /ensembles/{ensemble}/programmes`, `PUT` and `DELETE /programmes/{programme}`, `PUT …/items` | concerts and what is played | `admin`, `library`, whoever leads it |
| `GET /programmes/{programme}` | one with its order | `admin`, `library`, whoever is in the ensemble |
| `GET /parts/{part}/markings`, `PUT …`, `GET /parts/{part}/marked` | what is written on it, writing for oneself, the PDF with it | whoever sees the part |
| `PUT /parts/{part}/markings/{ensemble}` | writing for everyone who plays it there | `admin`, `library`, whoever leads it |
| `GET /works/{work}/recordings`, `/recordings/{recording}/file` | the recordings, one with `Range` | whoever sees a part of the work |
| `POST /works/{work}/recordings`, `PATCH` and `DELETE /recordings/{recording}` | adds, changes, deletes one | `admin`, `library`, whoever leads an ensemble that plays the work |
| `GET /loans`, `/works/{work}/loans`, `POST …`, `PUT` and `DELETE /loans/{loan}` | printed parts lent | `admin`, `library` |
| `GET /music/loans` | what one has to bring back oneself | everyone in the library |
| `GET` and `POST /ensembles/{ensemble}/guest-links`, `DELETE /guest-links/{link}` | links for people without an account | `admin`, `library`, whoever leads it |
| `GET /guest`, `/guest/parts/{part}/file` | what a link shows; its secret comes in a header | whoever has the link |
| `GET /library/logo`, `/ensembles/{ensemble}/logo` | the logos | everyone in the library; the staff and whoever is in it |
| `PUT` and `DELETE` of them, `PUT /ensembles/{ensemble}/look` | sets them, a symbol and a colour | `admin` for the library's; else `admin`, `library`, whoever leads it |
| `PATCH /library` | changes the library | `admin` |
| `POST /people/changes` | many people at once, all or none | `admin`, `library`; roles and who is in the library `admin` alone |
| `GET /system`, `PUT /system/steps/{step}`, `POST /system/notice` | version, steps of setting up, a notice to oneself | `admin` |

The description has every field. Until 1.0 the API may change with every
minor version; the [changelog]({{ '/changelog/' | relative_url }}) says how.
