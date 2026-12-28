FROM ubuntu:latest

WORKDIR /app

RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/*

# VERSION pins an exact CLI release (e.g. 3.0.0); blank uses the latest release.
ARG VERSION=""
ARG TARGETARCH
RUN set -eu; \
    if [ -n "$VERSION" ]; then \
      archive="dotenvx-${VERSION}-linux-${TARGETARCH}.tar.gz"; \
      base="https://github.com/dotenvx/dotenvx/releases/download/v${VERSION}"; \
    else \
      archive="dotenvx-linux-${TARGETARCH}.tar.gz"; \
      base="https://github.com/dotenvx/dotenvx/releases/latest/download"; \
    fi; \
    cd /tmp; \
    curl -fsSLO "$base/$archive"; \
    curl -fsSLO "$base/$archive.sha256"; \
    sha256sum -c "$archive.sha256"; \
    tar -xzf "$archive" -C /usr/local/bin; \
    rm -f "$archive" "$archive.sha256"; \
    chmod +x /usr/local/bin/dotenvx; \
    ln -s dotenvx /usr/local/bin/dx; \
    dx --version

ENTRYPOINT ["/usr/local/bin/dotenvx"]
