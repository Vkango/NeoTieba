# Stage 1: Build Vue PWA static frontend
FROM node:22-slim AS web-builder
WORKDIR /app
RUN corepack enable && corepack prepare pnpm@11.1.2 --activate
COPY package.json pnpm-lock.yaml pnpm-workspace.yaml ./
RUN pnpm install --frozen-lockfile
COPY index.html vite.config.js tsconfig.json tsconfig.node.json app-icon.png ./
COPY public ./public
COPY src ./src
RUN pnpm build:pwa

# Stage 2: Build neotieba-server Rust binary
FROM rust:1-bookworm AS server-builder
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends pkg-config libssl-dev && rm -rf /var/lib/apt/lists/*
COPY src-tauri/Cargo.toml src-tauri/Cargo.lock* ./src-tauri/
COPY src-tauri/crates ./src-tauri/crates
COPY src-tauri/src ./src-tauri/src
COPY src-tauri/build.rs src-tauri/tauri.conf.json ./src-tauri/
COPY src-tauri/icons ./src-tauri/icons
RUN cargo build --release --manifest-path src-tauri/Cargo.toml -p neotieba-server

# Stage 3: Minimal runtime image
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates libssl3 && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=server-builder /app/src-tauri/target/release/neotieba-server /usr/local/bin/neotieba-server
COPY --from=web-builder /app/dist /app/web
COPY src-tauri/crates/neotieba-server/config.example.toml /app/config.example.toml

ENV NEOTIEBA_HOST=0.0.0.0 \
    NEOTIEBA_PORT=8080 \
    NEOTIEBA_DATA_DIR=/data \
    NEOTIEBA_STATIC_DIR=/app/web \
    NEOTIEBA_CORS_ORIGINS=https://tieba.vkango.top

VOLUME ["/data"]
EXPOSE 8080

CMD ["neotieba-server"]
