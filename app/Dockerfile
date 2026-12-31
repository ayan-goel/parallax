# Build from the repository root. The API uses the existing CLI only for
# verifier-generated formal models, never to compile customer repositories.
FROM rust:1.88-bookworm AS verifier
WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY crates crates
COPY examples examples
RUN cargo build --locked --release -p parallax-cli

FROM node:24-bookworm-slim AS deps
WORKDIR /srv
COPY app/package.json app/package-lock.json ./
RUN npm ci --ignore-scripts --omit=dev --no-audit --no-fund

FROM node:24-bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends z3 ca-certificates && rm -rf /var/lib/apt/lists/*
WORKDIR /srv
COPY --from=verifier /build/target/release/parallax /usr/local/bin/parallax
COPY --from=deps /srv/node_modules ./node_modules
COPY app/package.json ./
COPY app/engine engine
COPY app/server server
ENV NODE_ENV=production HOST=0.0.0.0 DATA_DIR=/data PARALLAX_BIN=/usr/local/bin/parallax
RUN mkdir /data && chown node:node /data
USER node
RUN parallax doctor
CMD ["node", "server/main.ts"]
