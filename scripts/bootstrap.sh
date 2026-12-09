#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
if ! command -v rustup >/dev/null 2>&1; then
  curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs |
    sh -s -- -y --profile minimal --default-toolchain none
fi
rust_version="$(awk -F '"' '/^channel = / {print $2}' rust-toolchain.toml)"
trunk_version="$(awk -F '"' '/^trunk-version = / {sub(/^=/, "", $2); print $2}' Trunk.toml)"
rustup toolchain install "$rust_version" --profile minimal --component rustfmt,clippy --target wasm32-unknown-unknown
if [[ "$(trunk --version 2>/dev/null || true)" != "trunk $trunk_version" ]]; then
  case "$(uname -m)" in
    aarch64|arm64) arch=aarch64 ;;
    x86_64) arch=x86_64 ;;
    *) echo "Unsupported Trunk architecture" >&2; exit 1 ;;
  esac
  case "$(uname -s)" in
    Darwin) platform=apple-darwin ;;
    Linux) platform=unknown-linux-gnu ;;
    *) echo "Unsupported Trunk platform" >&2; exit 1 ;;
  esac
  archive="trunk-$arch-$platform.tar.gz"
  url="https://github.com/trunk-rs/trunk/releases/download/v$trunk_version/$archive"
  scratch="$(mktemp -d)"
  trap 'rm -rf "$scratch"' EXIT
  curl -fsSL --retry 3 "$url" -o "$scratch/$archive"
  curl -fsSL --retry 3 "$url.sha256" -o "$scratch/hash"
  [[ "$(awk '{print $1}' "$scratch/hash")" == "$(shasum -a 256 "$scratch/$archive" | awk '{print $1}')" ]]
  tar xzf "$scratch/$archive" -C "$scratch" trunk
  install -m 755 "$scratch/trunk" "$HOME/.cargo/bin/trunk"
fi
trunk --version
