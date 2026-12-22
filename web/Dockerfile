# The browser version with its web server. Build from the repository:
#   docker build -f web/Dockerfile -t bosco-web .
FROM rust:1-slim-trixie AS build
RUN rustup target add wasm32-unknown-unknown \
 && apt-get update \
 && apt-get install -y --no-install-recommends binaryen ffmpeg python3 \
 && rm -rf /var/lib/apt/lists/*
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY vendor-mq vendor-mq
COPY vendor-miniquad vendor-miniquad
COPY vendor-qnds vendor-qnds
COPY assets assets
COPY data data
COPY src src
COPY web web
# server/ holds the protocol the game shares with the server
COPY server server
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/target \
    CARGO_TARGET_DIR=/target web/build.sh /dist

FROM nginxinc/nginx-unprivileged:alpine
COPY web/nginx.conf /etc/nginx/nginx.conf
COPY --from=build /dist /usr/share/nginx/html
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=3s CMD wget -qO- http://127.0.0.1:8080/healthz || exit 1
