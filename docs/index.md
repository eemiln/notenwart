---
title: Home
nav_order: 1
permalink: /
---

<img src="{{ '/assets/notenwart-mark-on-light.svg' | relative_url }}" alt="" width="96" height="96">

# notenwart documentation

notenwart is to be the sheet music library that a choir, orchestra, band or music school runs itself.
{: .fs-5 .fw-300 }

**Status: being rebuilt** on kernoid and aktujo. In this version the library staff keeps people, works, PDFs, parts,
instruments and ensembles, and everyone opens and downloads the parts for what they play.
[RFC 0001]({{ '/rfc/0001/' | relative_url }}) lists what is missing. The last version with
everything is [0.1.0](https://github.com/notenwart/notenwart/tree/v0.1.0), with its documentation in `docs/` there.

| Page | What it covers |
|---|---|
| [Running a server]({{ '/operations/' | relative_url }}) | settings, setting up, roles, what a backup needs |
| [API]({{ '/api/' | relative_url }}) | the HTTP API and its OpenAPI description |
| [Contributing]({{ '/contributing/' | relative_url }}) | build, test and the rules of the repository |
| [Design]({{ '/rfc/' | relative_url }}) | the decisions, one RFC each |
| [Changelog]({{ '/changelog/' | relative_url }}) | what changed in each version |

Source code: [notenwart/notenwart](https://github.com/notenwart/notenwart) (AGPL-3.0-or-later; the API description in
`api/` is MIT).

notenwart is software only. **Whoever runs a server is responsible for the rights to the sheet music** uploaded and
shared on it; notenwart offers neutral tools and enforces nothing.
