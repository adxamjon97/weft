# Weft in a container: check, fmt, test, render, docs, mcp. No window, no GPU.
#   docker build -f docker/Dockerfile -t weft .
#   docker run --rm -u "$(id -u):$(id -g)" -v "$PWD:/app" weft test
#   docker run --rm -i -u "$(id -u):$(id -g)" -v "$PWD:/app" weft mcp   (MCP server for AI agents)
# Runs as a non-root user (65532) by default; -u with your ids keeps files written to /app yours.

FROM rust:1-alpine AS build
RUN apk add --no-cache musl-dev
WORKDIR /src
COPY . .
# Static musl binary, headless: no winit/wgpu, SVG and raster images included.
# Cargo registry and target/ are cached between builds (BuildKit), so a code edit
# does not re-download and rebuild every dependency.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p weft-ui-cli --no-default-features \
    && strip target/release/weft && cp target/release/weft /weft

FROM scratch
COPY --from=build /weft /weft
WORKDIR /app
USER 65532:65532
ENTRYPOINT ["/weft"]
CMD ["--help"]
