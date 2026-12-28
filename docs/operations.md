---
title: Running a server
nav_order: 4
permalink: /operations/
---

# Running a server

This version is for trying out and development: much of 0.1.0 is still missing in it, and there is no ready
image, Compose file or backup script for it. They come with 0.2.0 ([RFC 0001]({{ '/rfc/0001/' | relative_url }})).
{: .fs-5 .fw-300 }

## What it needs

- PostgreSQL 18, with a database and two roles: one that owns the tables, and one the server works as, which
  owns nothing.
- A folder for the originals, or storage that speaks S3.
- For anything but one's own computer: HTTPS, by a certificate in the settings or a reverse proxy in front.

```sql
CREATE ROLE notenwart LOGIN PASSWORD '…';
CREATE ROLE notenwart_server LOGIN PASSWORD '…';
CREATE DATABASE notenwart OWNER notenwart;
```

## Settings

One file, `notenwart.toml` in the current folder or where `--config` or `NOTENWART_CONFIG` says.
[`deploy/notenwart.toml`](https://github.com/notenwart/notenwart/blob/main/deploy/notenwart.toml) is one to start from.
They are aktujo's settings, with kernoid's under `[kernoid]` and notenwart's own under `[notenwart]`. The tables of aktujo are
in the schema `aktujo`, kernoid's in `kernoid`, notenwart's in `notenwart`.

| notenwart's own | What | Without it |
|---|---|---|
| `notenwart.largest_upload` | the largest PDF in MiB, at most 256 | 200 |
| `notenwart.ai` | an AI that looks at first pages, see [below](#an-ai-for-first-pages) | none |

Variables of the environment win over the file: `NOTENWART__LARGEST_UPLOAD=50`.

## Setting up

```sh
notenwart set-up --organisation "Town Band" --administrator anna@example.org
notenwart serve
```

`set-up` makes the organisation and its administrator and prints a link, valid once and for a day, where they choose a
password. `serve` makes or updates the tables and runs the server. The administrator signs in at `/notenwart/`, gives the
library a name and a language, and is its first admin.

## Roles

| Role | What it is for |
|---|---|
| `admin` | everything in the library: people and their roles too |
| `library` | looks after works, files, parts, instruments and every ensemble; sees the people |
| `leader` | looks after the members and works of the ensembles they lead, and sees these works with every part and file |
| `member` | sees their own ensembles, what these play, and of it the parts for what they play themselves |

The roles are notenwart's. An admin makes **accounts** for new people, and a new link to choose a password for whoever has
not used theirs yet. A link for someone who has signed in before takes the right to manage the accounts of the organisation
in kernoid – an administrator has it.

People are added one by one or from a CSV file. notenwart sends no mail: whoever adds people hands them their link.
Taking someone out of the library leaves their account in place; that one is deleted in kernoid.

- A **request to erase** an account is refused while the person has printed parts on loan or is the library's only admin.
- An administrator who **deletes** a deactivated account is not stopped by either. Look first: give someone else the role
  `admin`, or the library has none.

## Files

A PDF may have at most 200 MiB, or what `notenwart.largest_upload` says; a proxy in front has to let that through. **What is deleted stays for
30 days:** when a work, a file or a part is deleted, its documents go into the bin of the library's space in aktujo, and a
night after the 30 days they are gone for good. An admin or someone with the role `library` finds them there, and can take
them out or delete them at once, through aktujo's API.

**Who sees what** is brought in step in the space by a job after every change, at the start and every hour. If a library is
out of step for longer, the log says "the sharing of a library is not in step" and why.

Lists are sent uncompressed: with thousands of works let the proxy compress `application/json`.

## Recognition

The server reads the text of every PDF, and of scans the picture of each page – in the background, in processes of their
own. That takes a processor for some seconds a page: after a large import of scans, hours. "Recognise parts" waits until its
file was read.

### An AI for first pages

An AI can look at first pages as well; it also reads clef, key and time signature. It is off unless the settings
name one:

```toml
[notenwart.ai]
provider = "anthropic"    # or "openai": anyone with chat completions as OpenAI has them, also on your own computer
key = "…"                 # better in the environment: NOTENWART__AI__KEY
# url = "http://localhost:11434/v1"
# model = "…"             # needed for "openai"
# pictures = false        # only the text of the page, not its picture
```

**The text and the picture of first pages then leave your server** for whom you chose, whenever the staff has one
recognised or uploads the first file of a work. Whether you may send them there – sheet music is under copyright, and names
may be on it – is for you to settle. Anthropic keeps what is sent to the model that is asked by default for 30 days; take
another with `model` if that is too long.

## Backup

A backup needs all of these, taken together:

1. the PostgreSQL database, all schemas
2. the originals
3. `encryption.main_key` from the settings
4. aktujo's `key_file`

Without the two keys the rest cannot be read. **OPEN:** restoring has not been tried with this version.
