FROM rust:1.87-slim AS builder
WORKDIR /app
COPY Cargo.toml ./
COPY src ./src
RUN cargo build --release

FROM debian:bookworm-slim
COPY --from=builder /app/target/release/bosco-mp-server /usr/local/bin/bosco-mp-server
EXPOSE 7777/udp
CMD ["bosco-mp-server"]
