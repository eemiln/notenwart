# SPDX-License-Identifier: AGPL-3.0-or-later
# One image: the server with the web app built in. OPEN: how it is run – Compose, backup and restore – comes with 0.2.0
# (docs/rfc/0001-on-kernoid-and-aktujo.md, phase 6); this file has not been built since the rebuild.

FROM rust:1-bookworm AS wasm
WORKDIR /src
# rust-toolchain.toml pins the toolchain; rustup in the image fetches it.
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY crates crates
COPY scripts/build-wasm.sh scripts/
RUN mkdir -p web/src/lib && scripts/build-wasm.sh

FROM node:26-bookworm-slim AS web
RUN npm install -g pnpm@12.13.0
WORKDIR /src
COPY web/package.json web/pnpm-lock.yaml web/pnpm-workspace.yaml web/
RUN cd web && pnpm install --frozen-lockfile
COPY web web
COPY --from=wasm /src/web/src/lib/pdf.wasm.gz web/src/lib/
RUN cd web && pnpm build

FROM rust:1-bookworm AS server
RUN apt-get update && apt-get install -y --no-install-recommends cmake
WORKDIR /src
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY crates crates
COPY --from=web /src/crates/notenwart-web/web crates/notenwart-web/web
# The queries are checked against crates/notenwart-store/.sqlx, not a live database.
ENV SQLX_OFFLINE=true
RUN cargo build --release --locked

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 notenwart \
    && install -d -o notenwart -g notenwart /var/lib/notenwart
COPY --from=server /src/target/release/notenwart /usr/local/bin/notenwart
USER notenwart
WORKDIR /var/lib/notenwart
VOLUME /var/lib/notenwart
ENTRYPOINT ["notenwart"]
CMD ["serve", "--config", "/etc/notenwart/notenwart.toml"]
