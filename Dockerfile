# Two stages: compile in a full Rust image, run in a small Debian image.

# ---- build ----
FROM rust:1-bookworm AS build
WORKDIR /src
# Only the API crate is needed; docs/ is not part of the image.
COPY api/ ./
# events-core is fetched from GitHub (the git dependency in Cargo.toml).
RUN cargo build --release --locked

# ---- run ----
FROM debian:bookworm-slim
# CA certificates for HTTPS calls to RPC providers.
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
# Do not run as root.
RUN useradd --system --uid 10001 events
USER events
COPY --from=build /src/target/release/events-api /usr/local/bin/events-api
ENV HOST=0.0.0.0 PORT=8080
EXPOSE 8080
CMD ["events-api"]
