# mqttd, mqtt, and mqtt-mcp in one image without a shell. Build it from the
# repository root:
#
#   docker build -f observed-mqtt/deploy/Dockerfile --target runtime -t mqtt-history .

# The version must equal the channel in `rust-toolchain.toml`; a test compares
# them. Digests name multi-platform indexes (amd64 and arm64).
FROM docker.io/library/rust:1.98.1-slim-trixie@sha256:4cd829461bd5c4d511c32e269da9cb8929223b666519d8004e35fc8d1d771ab7 AS source
WORKDIR /src
ENV CARGO_PROFILE_RELEASE_STRIP=true
COPY . .

FROM source AS builder
# One build per program: a combined build would unify features and link the
# collector's database into the front ends.
RUN --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,target=/usr/local/cargo/git \
    --mount=type=cache,target=/src/target \
    set -eu; \
    install -d /out/usr/local/bin /out/usr/share/licenses/mqtt-history; \
    install -d -m 0700 /private/data /private/run/mqtt; \
    for package in observed-mqtt-daemon:mqttd observed-mqtt-cli:mqtt observed-mqtt-mcp:mqtt-mcp; do \
        cargo build --locked --release -p "${package%:*}" --bin "${package#*:}"; \
        install "target/release/${package#*:}" /out/usr/local/bin/; \
    done; \
    install -m 0644 LICENSE /out/usr/share/licenses/mqtt-history/LICENSE; \
    cargo tree --locked -p observed-mqtt-daemon -p observed-mqtt-cli -p observed-mqtt-mcp -e normal --prefix none --format '{p}|{l}' \
        | sort -u > /out/usr/share/licenses/mqtt-history/packages.txt; \
    grep -v ' (/src' /out/usr/share/licenses/mqtt-history/packages.txt | sed 's/^\([^ ]*\) v\([^ |]*\).*/\1-\2/' \
        | while read -r package; do \
            for file in /usr/local/cargo/registry/src/*/"$package"/*; do \
                case "${file##*/}" in LICEN[CS]E*|COPYING*|NOTICE*|COPYRIGHT*|UNLICENSE*) \
                    install -D -m 0644 "$file" "/out/usr/share/licenses/$package/${file##*/}" 2>/dev/null || true;; \
                esac; \
            done; \
        done

# The publisher and reader of the release checks. Never shipped.
FROM source AS load-builder
RUN --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,target=/usr/local/cargo/git \
    --mount=type=cache,target=/src/target \
    cargo build --locked --release -p observed-mqtt --features engine --example load \
    && install -D target/release/examples/load /out/usr/local/bin/load

FROM gcr.io/distroless/cc-debian13@sha256:d3060f1f46d2e4b2e11b5dfc1244df4402ec9f3e3cc2ecca5eae6bd1ee76890a AS base
# A new named volume copies the owner and mode of the directory it covers.
COPY --from=builder --chown=10001:10001 /private/ /
ENV MQTT_RUNTIME_DIR=/run/mqtt
USER 10001:10001
WORKDIR /

FROM base AS load
COPY --from=load-builder /out/ /
ENTRYPOINT ["/usr/local/bin/load"]

FROM base AS runtime
LABEL org.opencontainers.image.title="mqtt-history" \
      org.opencontainers.image.licenses="AGPL-3.0-only"
COPY --from=builder /out/ /
# Liveness, not readiness: restarting does not bring back an offline broker.
HEALTHCHECK --interval=30s --timeout=10s --start-period=30s --retries=3 \
    CMD ["/usr/local/bin/mqttd", "health", "--live"]
STOPSIGNAL SIGTERM
ENTRYPOINT ["/usr/local/bin/mqttd"]
CMD ["run", "--config", "/etc/mqtt/config.toml"]
