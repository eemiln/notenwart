#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-or-later
# Restores a backup of backup.sh into an empty place: a database without tables and a folder without originals. It never
# replaces anything; where something is, it stops and says so. The server must not run.
#
#   restore.sh BACKUP KEYS    BACKUP: a folder made by backup.sh, or its name below NOTENWART_BACKUPS;
#                             KEYS: the file `backup.sh --keys` printed, or - to read it from standard input
#
# With compose.yaml, NOTENWART_PUBLIC_URL and NOTENWART_MAIN_KEY in .env as they were, and no volumes yet:
#
#   docker compose run --rm -T backup /restore.sh notenwart-2027-01-31T020000Z - < keys.txt
#   docker compose up -d
#
# Without containers: the variables are those of backup.sh; NOTENWART_FILES_OWNER, if set (user:group), gets the files.
set -eu
umask 077

fail() { echo "restore: $*" >&2; exit 1; }
need() { eval "[ -n \"\${$1:-}\" ]" || fail "$1 is not set: $2"; }
sum() { if command -v sha256sum >/dev/null; then sha256sum "$@"; else shasum -a 256 "$@"; fi; }
is_key() { printf '%s\n' "$1" | grep -Eqx '[0-9a-fA-F]{64}'; }
lower() { printf %s "$1" | tr 'A-F' 'a-f'; }
fingerprint() { printf 'notenwart backup %s %s' "$1" "$(lower "$2")" | sum | cut -c1-16; }
# The value of `name = value` in what is read.
value() { sed -n "s/^$1 = *//p" | tr -d '[:space:]'; }

[ $# = 2 ] || { echo "usage: restore.sh BACKUP KEYS" >&2; exit 2; }
backup=$1
[ -d "$backup" ] || backup=${NOTENWART_BACKUPS:-backups}/$1
[ -d "$backup" ] || fail "there is no backup $1"
for file in backup.txt database.dump originals.tar originals-later.tar SHA256SUMS; do
    [ -f "$backup/$file" ] || fail "$backup is not a whole backup: $file is missing"
done
[ "$(value format <"$backup/backup.txt")" = 1 ] || fail "$backup was made by a newer backup.sh: take its restore.sh"
(cd "$backup" && sum -c SHA256SUMS >/dev/null 2>&1) || fail "$backup is damaged: its files are not those in SHA256SUMS"

# The keys: given, those of this backup, and the main key the one the server will start with.
if [ "$2" = - ]; then keys=$(cat); else
    [ -r "$2" ] || fail "there is no file of keys $2: without both keys nobody can read a backup"
    keys=$(cat "$2")
fi
main_key=$(printf '%s\n' "$keys" | value main_key)
file_key=$(printf '%s\n' "$keys" | value key_file)
for name in main_key key_file; do
    if [ "$name" = main_key ]; then key=$main_key; else key=$file_key; fi
    [ -n "$key" ] || fail "the key $name is missing in what \`backup.sh --keys\` printed: without it nobody can read a backup"
    is_key "$key" || fail "the key $name is not 64 hexadecimal digits"
    [ "$(fingerprint "$name" "$key")" = "$(value "$name" <"$backup/backup.txt")" ] \
        || fail "the key $name is not the one this backup was made with"
done
need KERNOID__ENCRYPTION__MAIN_KEY "the main_key in the server's settings has to be the one of the backup (NOTENWART_MAIN_KEY in .env)"
[ "$(lower "$KERNOID__ENCRYPTION__MAIN_KEY")" = "$(lower "$main_key")" ] \
    || fail "the server's settings have another main_key than the backup: put that of the keys there (NOTENWART_MAIN_KEY in .env)"

need NOTENWART_ORIGINALS "the folder for the originals"
need NOTENWART_KEY_FILE "the key_file of the server's settings"
need PGDATABASE "the name of the database"

# Nothing may be here yet.
if [ -d "$NOTENWART_ORIGINALS" ] && [ -n "$(find "$NOTENWART_ORIGINALS" -type f | head -n 1)" ]; then
    fail "there are originals in $NOTENWART_ORIGINALS already: a backup is restored into an empty place only"
fi
had_key=
if [ -s "$NOTENWART_KEY_FILE" ]; then
    had_key=yes
    [ "$(lower "$(tr -d '[:space:]' <"$NOTENWART_KEY_FILE")")" = "$(lower "$file_key")" ] \
        || fail "there is another key in $NOTENWART_KEY_FILE already: a backup is restored into an empty place only"
fi
tables=$(psql -X --no-password -v ON_ERROR_STOP=1 -Atc "SELECT count(*) FROM pg_class c JOIN pg_namespace n
    ON n.oid = c.relnamespace WHERE c.relkind IN ('r', 'p', 'v', 'm', 'S') AND n.nspname !~ '^pg_'
    AND n.nspname <> 'information_schema'") || fail "the database does not answer"
[ "$tables" = 0 ] \
    || fail "there are tables in the database $PGDATABASE already: a backup is restored into an empty place only"

# If anything fails from here on, what was made goes again, so that a second try finds the place empty.
made_folder=
[ -d "$NOTENWART_ORIGINALS" ] || { mkdir -p "$NOTENWART_ORIGINALS"; made_folder=yes; }
undo() {
    find "$NOTENWART_ORIGINALS" -mindepth 1 -delete
    [ -z "$made_folder" ] || rmdir "$NOTENWART_ORIGINALS"
    [ -n "$had_key" ] || rm -f "$NOTENWART_KEY_FILE"
}
trap undo EXIT
trap 'exit 1' HUP INT TERM

echo "the originals …"
# The later ones last: what is in both is newer there.
for archive in originals.tar originals-later.tar; do
    tar -C "$NOTENWART_ORIGINALS" -xf "$backup/$archive" || fail "$archive cannot be unpacked"
done
if [ -z "$had_key" ]; then
    mkdir -p "$(dirname "$NOTENWART_KEY_FILE")"
    printf '%s\n' "$file_key" >"$NOTENWART_KEY_FILE"
fi
if [ -n "${NOTENWART_FILES_OWNER:-}" ]; then
    chown -R "$NOTENWART_FILES_OWNER" "$NOTENWART_ORIGINALS" "$NOTENWART_KEY_FILE"
fi

echo "the database …"
# All of it or nothing. The tables belong to whoever restores them; the server's role gets its rights at the start.
pg_restore --no-password --dbname "$PGDATABASE" --single-transaction --exit-on-error --no-owner --no-privileges \
    "$backup/database.dump" || fail "the database cannot be restored; nothing was"
trap - EXIT
echo "restored: start the server – the first time it may wait a minute for the one that was backed up –, sign in and open a part"
