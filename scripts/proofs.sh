#!/usr/bin/env bash
# Verus over twig's ops algebra, as it is: crates/twig/src/ast/ops/algebra.rs,
# run as a crate root of its own, since it names nothing else in twig.
#
# The prover is $VERUS if set, else the `verus` on PATH (Nix's, which brings
# its own toolchain), else the release pinned below, fetched once into the
# per-user cache that diaryx and historica keep theirs in; that one needs
# rustup, for the Rust it was built against, and on a Nix system, which has no
# loader where the release looks for one, patchelf and gcc.
#
# The pin is moved by hand, with the proofs re-run in the same commit: a
# proof one release accepts the next may refuse.
set -euo pipefail

VERSION=0.2026.11.29.f823b28

cd "$(dirname "$0")/.."
root=crates/twig/src/ast/ops/algebra.rs
proof=crates/twig/src/ast/ops/algebra_proof.rs

# Each of these has Verus take something on trust.
if grep -nE '\b(assume|admit)\(|external_body|assume_specification|\baxiom\b|verifier::external' "$root" "$proof"; then
  echo "proofs: the lines above are taken on trust, not proved" >&2
  exit 1
fi

verus=${VERUS:-$(command -v verus || true)}
if [ -z "$verus" ]; then
  case "$(uname -s)-$(uname -m)" in
    Linux-x86_64) platform=x86-linux ;;
    Linux-aarch64) platform=arm64-linux ;;
    Darwin-arm64) platform=arm64-macos ;;
    Darwin-x86_64) platform=x86-macos ;;
    *)
      echo "proofs: Verus publishes no release for this platform; put a \`verus\` on PATH or set VERUS" >&2
      exit 1
      ;;
  esac
  cache=${XDG_CACHE_HOME:-$HOME/.cache}/verus/$VERSION
  verus=$cache/verus-$platform/verus
  if [ ! -x "$verus" ]; then
    echo "fetching Verus $VERSION for $platform into $cache"
    mkdir -p "$cache"
    # Unpacked beside its place and moved in, so an interrupted fetch leaves
    # nothing that looks whole.
    partial=$(mktemp -d "$cache/partial.XXXXXX")
    trap 'rm -rf "$partial"' EXIT
    curl --fail --location --silent --show-error --output "$partial/verus.zip" \
      "https://github.com/verus-lang/verus/releases/download/release/$VERSION/verus-$VERSION-$platform.zip"
    unzip -q "$partial/verus.zip" -d "$partial"
    if ! "$partial/verus-$platform/z3" --version >/dev/null 2>&1; then
      loader=$(patchelf --print-interpreter "$(command -v patchelf)")
      libs=$(dirname "$(gcc -print-file-name=libstdc++.so.6)")
      for binary in verus rust_verify z3; do
        patchelf --set-interpreter "$loader" --add-rpath "$libs" "$partial/verus-$platform/$binary"
      done
    fi
    mv "$partial/verus-$platform" "$cache/"
  fi
  toolchain=$(sed -nE 's/.*"toolchain": "([0-9.]+).*/\1/p' "$(dirname "$verus")/version.json")
  rustup toolchain install "$toolchain" --profile minimal --no-self-update
  export RUSTUP_TOOLCHAIN=$toolchain
fi

[[ $("$verus" --version) == *"$VERSION"* ]] ||
  echo "note: the proofs were last checked with Verus $VERSION; this is another release" >&2
"$verus" --crate-type=lib --edition=2024 "$root"
