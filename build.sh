#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

TARGET="wasm32-wasip2"
RAW_WASM="target/${TARGET}/release/switch_llm.wasm"
COMPONENT_WASM="${SCRIPT_DIR}/switch-llm.wasm"
CORE_COPY="${SCRIPT_DIR}/switch-llm.core.wasm"

cargo build --release --target "$TARGET"
cp "$RAW_WASM" "$CORE_COPY"

if command -v wasm-tools >/dev/null 2>&1; then
  # Newer Rust toolchains can emit WASI Preview 2 components directly.
  # If input is already a component, skip wrapping.
  if wasm-tools component wit "$CORE_COPY" >/dev/null 2>&1; then
    cp "$CORE_COPY" "$COMPONENT_WASM"
  else
    wasm-tools component new "$CORE_COPY" -o "$COMPONENT_WASM"
  fi
  wasm-tools strip "$COMPONENT_WASM" -o "$COMPONENT_WASM"
  wasm-tools validate "$COMPONENT_WASM"
else
  echo "warning: wasm-tools not found; copying core wasm as switch-llm.wasm" >&2
  cp "$CORE_COPY" "$COMPONENT_WASM"
fi

tar -czf "${SCRIPT_DIR}/switch-llm.tar.gz" \
  -C "$SCRIPT_DIR" \
  switch-llm.wasm \
  switch-llm.capabilities.json

echo "Built artifacts:"
echo "  ${COMPONENT_WASM}"
echo "  ${SCRIPT_DIR}/switch-llm.capabilities.json"
echo "  ${SCRIPT_DIR}/switch-llm.tar.gz"
