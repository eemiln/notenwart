#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-or-later
# Backs up a notenwart while it runs: the database and the originals, as they belong together. Not the two keys, without
# which nobody can read a backup – print them once and keep them somewhere else.
#
#   backup.sh           makes NOTENWART_BACKUPS/notenwart-<UTC time>/ and prints its path
#   backup.sh --keys    prints the two keys, for a password manager or a sheet of paper in a safe
#
# With compose.yaml: `docker compose run --rm -T backup /backup.sh`, and `… /backup.sh --keys > keys.txt`. Without
# containers it takes pg_dump of the server's PostgreSQL and these variables:
#
#   PGHOST, PGPORT, PGDATABASE, PGUSER, PGPASSWORD   the database, as the owner of its tables
#   NOTENWART_ORIGINALS                              the folder `path` in [kernoid.blob]
#   NOTENWART_KEY_FILE                               the `key_file` of the settings
#   KERNOID__ENCRYPTION__MAIN_KEY                    the `main_key` in [kernoid.encryption]
#   NOTENWART_BACKUPS                                where backups go (default: ./backups)
#
# restore.sh is the way back. Originals in S3 are backed up with the tools of the storage, after the database.
set -eu
umask 077

fail() { echo "backup: $*" >&2; exit 1; }
need() { eval "[ -n \"\${$1:-}\" ]" || fail "$1 is not set: $2"; }
sum() { if command -v sha256sum >/dev/null; then sha256sum "$@"; else shasum -a 256 "$@"; fi; }
is_key() { printf '%s\n' "$1" | grep -Eqx '[0-9a-fA-F]{64}'; }
# Tells two keys apart without giving anything away about them: they are 32 random bytes.
fingerprint() { printf 'notenwart backup %s %s' "$1" "$(printf %s "$2" | tr 'A-F' 'a-f')" | sum | cut -c1-16; }

need KERNOID__ENCRYPTION__MAIN_KEY "the main_key of the server's settings"
need NOTENWART_KEY_FILE "the key_file of the server's settings"
main_key=$KERNOID__ENCRYPTION__MAIN_KEY
is_key "$main_key" || fail "KERNOID__ENCRYPTION__MAIN_KEY is not 64 hexadecimal digits"
[ -r "$NOTENWART_KEY_FILE" ] || fail "there is no key in $NOTENWART_KEY_FILE: was the server started before?"
file_key=$(tr -d '[:space:]' <"$NOTENWART_KEY_FILE")
is_key "$file_key" || fail "$NOTENWART_KEY_FILE does not hold 64 hexadecimal digits"

case "${1:-}" in
--keys)
    echo "# The keys of a notenwart. With them and a backup anyone reads everything in it: keep them apart from the backups."
    echo "main_key = $main_key"
    echo "key_file = $file_key"
    exit 0
    ;;
'') ;;
*) echo "usage: backup.sh [--keys]" >&2; exit 2 ;;
esac

need NOTENWART_ORIGINALS "the folder of the originals"
need PGDATABASE "the name of the database"
[ -d "$NOTENWART_ORIGINALS" ] || fail "there is no folder $NOTENWART_ORIGINALS"
backups=${NOTENWART_BACKUPS:-backups}
mkdir -p "$backups"
backups=$(cd "$backups" && pwd)
name=notenwart-$(date -u +%Y-%m-%dT%H%M%SZ)
[ ! -e "$backups/$name" ] || fail "$backups/$name is there already"
# What is unfinished has another name, and goes if anything fails.
work=$backups/.$name.unfinished
mkdir "$work"
trap 'rm -rf "$work"' EXIT
trap 'exit 1' HUP INT TERM

# An original is written before the database knows of it, and removed only after the database has forgotten it. So the
# originals are taken twice: all of them before the database, and after it those that came since. Whatever the database
# refers to is in one of the two. Files never change once they have their name; the list of who was erased does, and is
# taken again.
listed() { (cd "$NOTENWART_ORIGINALS" && find . -name .unfinished -prune -o -type f -print) | sort; }
packed() { # ARCHIVE LIST: false if a file of the list went away meanwhile
    : >"$work/tar.txt"
    # BusyBox's tar refuses to pack nothing; this is an archive with nothing in it.
    [ -s "$2" ] || { head -c 1024 /dev/zero >"$work/$1"; return; }
    tar -C "$NOTENWART_ORIGINALS" -cf "$work/$1" -T "$2" 2>"$work/tar.txt"
}

tries=0
while :; do
    touch "$work/since"
    listed >"$work/first"
    packed originals.tar "$work/first" && break
    tries=$((tries + 1))
    [ "$tries" -lt 5 ] || { cat "$work/tar.txt" >&2; fail "the originals cannot be read"; }
done

pg_dump --format=custom --no-password --file "$work/database.dump" || fail "the database cannot be read"

listed >"$work/second"
{
    comm -13 "$work/first" "$work/second"
    (cd "$NOTENWART_ORIGINALS" && find . -name .unfinished -prune -o -type f -newer "$work/since" -print)
} | sort -u >"$work/later"
packed originals-later.tar "$work/later" \
    || { cat "$work/tar.txt" >&2; fail "originals went away during the backup: run it again"; }

cat >"$work/backup.txt" <<END
format = 1
made = $(date -u +%Y-%m-%dT%H:%M:%SZ)
main_key = $(fingerprint main_key "$main_key")
key_file = $(fingerprint key_file "$file_key")
END
rm "$work/first" "$work/second" "$work/later" "$work/since" "$work/tar.txt"
(cd "$work" && sum backup.txt database.dump originals.tar originals-later.tar >SHA256SUMS)
sync
mv "$work" "$backups/$name"
trap - EXIT
echo "$backups/$name"
