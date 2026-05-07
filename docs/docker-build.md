# Docker Build Workflow

This workflow keeps the Linux build toolchain out of your host environment.

It supports two different outputs:

- raw release binaries copied to a host-shared folder
- packaged AppImage copied to a host-shared folder

In both cases the build happens inside Docker, not on the host.

## Important Limitation

This project does not currently produce a fully self-contained raw Linux executable.

The Rust crate depends on Tauri and Linux WebKitGTK libraries in `src-tauri/Cargo.toml`, so a plain `target/release/cc-switch` binary is not the right artifact to copy out and run directly on an arbitrary host.

Use the packaged AppImage instead when you need a more portable Linux desktop artifact.

## Build Raw Binaries To A Shared Host Folder

If you want the built executables directly in a shared folder on the host, use:

```bash
./scripts/docker-build-binaries.sh
```

That script copies the release binaries to:

```text
docker-out/bin/
```

You will get:

- `docker-out/bin/cc-switch`
- `docker-out/bin/cc-switch-cli`

The CLI binary is the simpler one to run directly on the host.

The GUI binary is still a raw Tauri Linux executable, so it may require host runtime libraries. If it fails with missing `.so` errors, that is expected for the raw binary path.

## Build The Image

From the repository root:

```bash
docker compose build tauri-builder
```

## Open A Shell In The Build Container

```bash
docker compose run --rm tauri-builder
```

Inside the container you can run the normal project commands.

## Install Dependencies In The Container

```bash
pnpm install --frozen-lockfile
```

The dependencies are stored in Docker volumes, not your host environment.

## Run Checks In The Container

Frontend:

```bash
pnpm typecheck
pnpm test:unit
```

Rust:

```bash
cargo fmt --check --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

## Build A Host-Runnable AppImage

```bash
pnpm tauri build --bundles appimage
```

When you run that command directly inside `docker compose run`, the bundle stays inside Docker's `cargo-target` volume.

For a host-runnable artifact, use:

```bash
./scripts/docker-build-appimage.sh
```

That script copies the generated AppImage out to:

```text
docker-out/appimage/
```

## Run The AppImage On The Host

From the host machine:

```bash
find docker-out/appimage -maxdepth 1 -type f -name '*.AppImage'
chmod +x docker-out/appimage/*.AppImage
./docker-out/appimage/*.AppImage
```

If your host does not support FUSE for AppImage mounting, run it with:

```bash
./docker-out/appimage/*.AppImage --appimage-extract-and-run
```

## One-Shot Build Command

You can do a Docker-only build without entering an interactive shell:

```bash
docker compose run --rm tauri-builder bash -lc 'pnpm install --frozen-lockfile && pnpm tauri build --bundles appimage'
```

Use the helper script when you want a host-visible artifact copied out automatically.

## Run Raw Binaries On The Host

From the host machine:

```bash
chmod +x docker-out/bin/cc-switch docker-out/bin/cc-switch-cli
./docker-out/bin/cc-switch-cli --help
./docker-out/bin/cc-switch
```

If `cc-switch` fails with missing shared libraries, switch back to the AppImage workflow.

## Proxied Network Workaround

If your environment injects an HTTPS proxy and Tauri fails while downloading AppImage helper tools with an error like:

```text
protocol: http response missing version
```

use the provided helper script instead of calling `pnpm tauri build` directly:

```bash
./scripts/docker-build-appimage.sh
```

What it does:

- downloads the GitHub release assets with host-side `curl --http1.1`
- serves them from a tiny local HTTP mirror on the host
- points Tauri bundler at that local mirror using `TAURI_BUNDLER_TOOLS_GITHUB_MIRROR_TEMPLATE`
- uses host networking for the Linux builder so the container can reach `127.0.0.1` directly
- clears proxy environment variables for the bundler process so local mirror requests are not routed back into the proxy

This avoids the broken GitHub-release downloader path inside the bundled Tauri CLI when a proxy interferes with HTTPS release downloads.

## What This Solves

- no Rust toolchain installed on the host
- no Node.js or pnpm installed on the host
- no GTK/WebKitGTK/Tauri build dependencies installed on the host
- reproducible AppImage builds, even in environments where direct GitHub release downloads are flaky behind a proxy
- getting raw built executables out through a host-shared folder without any packaging step

## What This Does Not Solve

- source-level GUI debugging is still better in a full desktop/devcontainer setup
- the raw Tauri binary is still not the portable artifact; use the AppImage
- host runtime still needs normal desktop capabilities such as X11 or Wayland