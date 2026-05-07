# CLI Development Notes

This document describes how to maintain the downstream `cc-switch-cli` work on top of the official CC Switch repository.

## Branch Model

- `main`: local mirror of the official upstream branch from `origin/main`
- `maint/cli`: downstream branch that carries the CLI and Docker workflow commits
- `personal/maint/cli`: published copy of the downstream branch in the personal repository

Keep `main` clean. Do not develop the CLI directly on `main`.

## Remotes

- `origin`: official repository
- `personal`: personal repository used to publish `maint/cli`

## Maintenance Loop

Use this loop whenever the official repository updates and the CLI branch needs to be rebased onto the new upstream state.

```bash
git fetch origin
git switch main
git reset --hard origin/main

git switch maint/cli
git rebase main

git push --force-with-lease personal maint/cli
```

Why this shape:

- `main` remains a clean upstream mirror.
- `maint/cli` stays as a small downstream patch stack on top of upstream.
- `--force-with-lease` is required after rebasing because the branch history is rewritten.

## Validation Loop

After rebasing `maint/cli`, run focused validation before pushing.

Host-side Rust validation may fail on machines that do not have the required Linux WebKit/GTK development libraries installed. In that case, use the Docker builder workflow.

### Docker Validation

```bash
HTTP_PROXY=http://child-prc.intel.com:913 \
HTTPS_PROXY=http://child-prc.intel.com:913 \
http_proxy=http://child-prc.intel.com:913 \
https_proxy=http://child-prc.intel.com:913 \
docker compose run --rm \
  -e HTTP_PROXY \
  -e HTTPS_PROXY \
  -e http_proxy \
  -e https_proxy \
  tauri-builder \
  bash -lc 'pnpm install --frozen-lockfile && cargo test --manifest-path src-tauri/Cargo.toml --test cli_template && cargo build --manifest-path src-tauri/Cargo.toml --bin cc-switch-cli'
```

### Raw Binary Build In Docker

```bash
HTTP_PROXY=http://child-prc.intel.com:913 \
HTTPS_PROXY=http://child-prc.intel.com:913 \
http_proxy=http://child-prc.intel.com:913 \
https_proxy=http://child-prc.intel.com:913 \
./scripts/docker-build-binaries.sh
```

## Proxy Requirement

When downloading from the Internet in this environment, set both lowercase and uppercase proxy variables:

```bash
export HTTP_PROXY=http://child-prc.intel.com:913
export HTTPS_PROXY=http://child-prc.intel.com:913
export http_proxy=http://child-prc.intel.com:913
export https_proxy=http://child-prc.intel.com:913
```

Apply these variables to `git`, `cargo`, `pnpm`, `curl`, and `docker compose` commands that may need network access.

## Local Artifacts

Do not commit local-generated or machine-specific artifacts such as:

- `.pnpm-store/`
- `docker-out/`
- `provider.yaml`
- local CLI config directories used only for testing

If these paths are present while preparing a rebase, stash or remove them first so `main` can be reset safely.

## Expected Conflict Areas

Most CLI-specific code is isolated and should remain low-conflict:

- `src-tauri/src/bin/cc-switch-cli.rs`
- `src-tauri/src/cli_template.rs`
- `src-tauri/tests/cli_template.rs`
- `docs/cli/README.md`

The files most likely to need conflict resolution during rebases are:

- `src-tauri/Cargo.toml`
- `src-tauri/Cargo.lock`
- `src-tauri/src/lib.rs`
- `src-tauri/src/services/provider/mod.rs`
- `README.md`

Resolve these by preserving upstream behavior first, then reapplying only the minimal CLI-specific additions.

## Publishing Rule

Push the downstream branch to the personal repository only:

```bash
git push --force-with-lease personal maint/cli
```

Do not push the local `main` branch to the personal repository as part of the CLI maintenance workflow.