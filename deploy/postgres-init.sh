#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-or-later
# Runs once, when PostgreSQL creates its data directory: the owner of the tables, who brings them up to date when the
# server starts, and the role the server works as, which gets its rights then. The superuser is for administration only.
# The passwords are quoted by psql (:'name').
set -eu
psql -v ON_ERROR_STOP=1 --username postgres --dbname postgres \
    -v owner_password="$NOTENWART_OWNER_PASSWORD" -v password="$NOTENWART_DATABASE_PASSWORD" <<'SQL'
CREATE ROLE notenwart_owner LOGIN PASSWORD :'owner_password';
CREATE ROLE notenwart_server LOGIN PASSWORD :'password';
CREATE DATABASE notenwart OWNER notenwart_owner;
REVOKE ALL ON DATABASE notenwart FROM PUBLIC;
GRANT CONNECT ON DATABASE notenwart TO notenwart_server;
SQL
