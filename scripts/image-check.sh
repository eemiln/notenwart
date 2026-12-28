#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Starts an image for the first time, the way someone running deploy/compose.yaml does, and uses it: a library is set up and
# filled (scripts/rehearse.py), all of it is there after the containers were made anew, and again after a backup was
# restored where nothing was. The licences of everything in the image are looked for, too.
#
#   scripts/image-check.sh [IMAGE]
#
# IMAGE is an image of this checkout (default notenwart:local, from `docker build -t notenwart:local .`). Needs Docker with
# Compose, Python and openssl; publishes on 127.0.0.1:$HTTP_PORT (18176 unless set), and leaves nothing behind.
set -euo pipefail

image=${1:-notenwart:local}
root=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d)
port=${HTTP_PORT:-18176}
base="http://notenwart.localhost:$port"

compose() { docker compose -p notenwart-image-check --project-directory "$work" --env-file "$work/.env" "$@"; }
cleanup() {
    status=$?
    if [ "$status" != 0 ]; then compose logs --tail 50 >&2 || true; fi
    compose --profile backup down -v --remove-orphans >/dev/null 2>&1 || true
    # The backups are root's.
    docker run --rm -v "$work:/work" --entrypoint /bin/sh "$postgres" -c 'rm -rf /work/backups' >/dev/null 2>&1 || true
    rm -rf "$work"
}
step() { printf '== %s\n' "$*"; }
fail() { printf 'FAILED: %s\n' "$*" >&2; exit 1; }
rehearse() { "$root/scripts/rehearse.py" "$1" "$base" "$work/state.json"; }
postgres=$(sed -n 's/^ *image: &postgres //p' "$root/deploy/compose.yaml")
trap cleanup EXIT

cp "$root"/deploy/{compose.yaml,server.toml,postgres-init.sh,backup.sh,restore.sh,Caddyfile} "$work/"
chmod 755 "$work"
{
    echo "NOTENWART_IMAGE=$image"
    echo "NOTENWART_PORT=$port"
    # Another network than the compose file's own, so that the check does not collide with a server already running.
    echo "NOTENWART_SUBNET=172.31.77.0/24"
    echo "NOTENWART_PUBLIC_URL=$base"
    echo "KERNOID__HTTP__PUBLIC_SCHEME=http"
    echo "KERNOID__HTTP__PUBLIC_PORT=$port"
    echo "NOTENWART_MAIN_KEY=$(openssl rand -hex 32)"
    for name in POSTGRES_PASSWORD NOTENWART_OWNER_PASSWORD NOTENWART_DATABASE_PASSWORD; do
        echo "$name=$(openssl rand -hex 24)"
    done
} >"$work/.env"

step "the licences of what is in $image"
docker run --rm "$image" licenses >"$work/licences"
for name in "Rust's standard library" "Space Mono" svelte; do
    grep -qxF "$name" "$work/licences" || fail "the program does not print the licence of $name"
done
# The interface for the terminal is in it, and says what it lacks here.
{ docker run --rm "$image" tui --server https://music.example 2>&1 || true; } | grep -q "needs a terminal" ||
    fail "there is no notenwart tui"
container=$(docker create "$image")
docker export "$container" | tar -xf - -C "$work" usr/share/doc
docker rm "$container" >/dev/null
cmp "$root/LICENSE" "$work/usr/share/doc/notenwart/LICENSE"
for text in licenses.txt web-app-licenses.txt; do
    grep -q "WITHOUT WARRANT" "$work/usr/share/doc/notenwart/$text" || fail "$text has no licences in it"
done

step "$image starts, and a library is filled"
compose run --rm -T notenwart set-up --organisation "Stadtkapelle Beispiel" --administrator ada@band.example \
    --name "Ada Beispiel" >"$work/set-up.txt"
# Until the healthcheck of the image is content.
compose up -d --wait --wait-timeout 180
rehearse fill <"$work/set-up.txt"

step "the same after the containers were made anew"
compose down
compose up -d --wait --wait-timeout 180
rehearse compare

step "a backup while it runs"
compose run --rm -T backup /backup.sh --keys >"$work/keys.txt"
backup=$(compose run --rm -T backup /backup.sh)
backup=$(basename "$backup")
if compose run --rm -T backup /restore.sh "$backup" - <"$work/keys.txt"; then fail "it was restored over what is there"; fi
[ "$(docker inspect --format '{{.RestartCount}} {{.State.OOMKilled}}' "$(compose ps -q notenwart)")" = "0 false" ] \
    || fail "the server was started again"

step "the same after it was restored where nothing was"
compose down -v
if grep main_key "$work/keys.txt" | compose run --rm -T backup /restore.sh "$backup" -; then fail "it was restored without a key"; fi
compose run --rm -T backup /restore.sh "$backup" - <"$work/keys.txt"
compose up -d --wait --wait-timeout 180
rehearse compare

echo "$image: OK"
