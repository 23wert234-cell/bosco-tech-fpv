FROM rust:1.87-slim AS builder
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release --locked

FROM debian:bookworm-slim
COPY --from=builder /app/target/release/bosco-mp-server /usr/local/bin/bosco-mp-server
USER 65534:65534
EXPOSE 7777
CMD ["bosco-mp-server"]
