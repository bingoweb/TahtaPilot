# Built by Fly's remote builder: fly deploy (infra/fly-edge/README.md).
FROM rust:1.100-slim-trixie AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src src
RUN cargo build --release --locked

FROM gcr.io/distroless/cc-debian13
COPY --from=build /src/target/release/tahtapilot-fly-edge /tahtapilot-fly-edge
ENV PORT=8080
EXPOSE 8080
USER nonroot
ENTRYPOINT ["/tahtapilot-fly-edge"]
