FROM public.ecr.aws/docker/library/rust:1.100.1-bookworm AS builder
WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY crates crates
COPY migrations migrations
RUN cargo build -p finanzas-server --release --locked

FROM public.ecr.aws/docker/library/debian:bookworm-slim
ARG VERSION
RUN test -n "$VERSION" || { \
    echo "Falta la versión de la imagen: construye con --build-arg VERSION=<versión> (docker compose build la pone)." >&2; \
    exit 1; }
LABEL org.opencontainers.image.version=$VERSION
COPY --from=builder /build/target/release/finanzas-server /usr/local/bin/
USER 10001:10001
ENV FINANZAS_BIND=0.0.0.0:5080
EXPOSE 5080
ENTRYPOINT ["finanzas-server"]
