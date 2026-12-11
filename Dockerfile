FROM rust:1.83-slim AS builder
WORKDIR /app
COPY Cargo.toml ./
COPY schema ./schema
COPY src ./src
RUN cargo build --release

FROM debian:bookworm-slim
RUN useradd -r -u 10001 caselock
COPY --from=builder /app/target/release/caselock /usr/local/bin/caselock
ENV CASELOCK_ADDR=0.0.0.0:8080
EXPOSE 8080
USER caselock
HEALTHCHECK --interval=15s --timeout=3s CMD ["/bin/sh", "-c", "exec 3<>/dev/tcp/127.0.0.1/8080 || exit 1"]
ENTRYPOINT ["/usr/local/bin/caselock"]
