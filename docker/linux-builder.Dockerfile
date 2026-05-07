FROM ubuntu:22.04

ARG DEBIAN_FRONTEND=noninteractive
ARG PNPM_VERSION=10.12.3
ARG NODE_MAJOR=20

ENV TZ=Etc/UTC \
    CARGO_HOME=/usr/local/cargo \
    RUSTUP_HOME=/usr/local/rustup \
    PATH=/usr/local/cargo/bin:/usr/local/bin:/usr/bin:/bin

RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        ca-certificates \
        curl \
        gnupg \
        software-properties-common \
        build-essential \
        pkg-config \
        git \
        xz-utils \
        file \
        patchelf \
        python3 \
        libssl-dev \
        rpm \
        xdg-utils \
        libgtk-3-dev \
        librsvg2-dev \
        libayatana-appindicator3-dev \
        libwebkit2gtk-4.1-dev \
        libjavascriptcoregtk-4.1-dev \
        libsoup-3.0-dev \
        libxdo-dev \
    && curl -fsSL https://deb.nodesource.com/setup_${NODE_MAJOR}.x | bash - \
    && apt-get install -y --no-install-recommends nodejs \
    && curl https://sh.rustup.rs -sSf | sh -s -- -y --profile minimal --default-toolchain stable \
    && corepack enable \
    && corepack prepare pnpm@${PNPM_VERSION} --activate \
    && rustup component add rustfmt clippy \
    && apt-get clean \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /workspace

CMD ["bash"]