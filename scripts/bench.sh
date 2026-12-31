#!/usr/bin/env bash
set -euo pipefail

# Reproducible benchmark script for Latch:
# - Machine specs (OS, arch, CPU, rustc)
# - Release binary / macOS bundle size
# - Core pure-Rust micro-benchmarks (`cargo bench --bench core_bench`)
# - Optional live `--demo` RSS & idle CPU sampling (pass `--with-runtime`)

WITH_RUNTIME=0
if [[ "${1:-}" == "--with-runtime" ]]; then
  WITH_RUNTIME=1
fi

OS_NAME="$(uname -s)"
OS_ARCH="$(uname -m)"
RUSTC_VER="$(rustc --version)"
CPU_INFO="unknown"
if [[ "$OS_NAME" == "Darwin" ]]; then
  CPU_INFO="$(sysctl -n machdep.cpu.brand_string 2>/dev/null || echo "Apple Silicon")"
elif [[ -f /proc/cpuinfo ]]; then
  CPU_INFO="$(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2- | xargs || echo "unknown")"
fi

echo "## Latch Benchmark Report"
echo
echo "- **Date (UTC):** $(date -u '+%Y-%m-%d %H:%M:%S UTC')"
echo "- **OS / Arch:** ${OS_NAME} (${OS_ARCH})"
echo "- **CPU:** ${CPU_INFO}"
echo "- **Compiler:** \`${RUSTC_VER}\`"
echo

echo "### Build Size"
echo
if [[ ! -f "target/release/latch" ]]; then
  echo "_Building release binary..._"
  cargo build --release --quiet
fi

BIN_BYTES="$(wc -c < target/release/latch | tr -d ' ')"
BIN_MB="$(awk "BEGIN { printf \"%.2f\", ${BIN_BYTES} / 1048576 }")"
echo "| Artifact | Size |"
echo "| :--- | ---: |"
echo "| \`target/release/latch\` | ${BIN_MB} MB (${BIN_BYTES} bytes) |"

if [[ -d "target/release/Latch.app" ]]; then
  APP_SIZE="$(du -sh target/release/Latch.app | awk '{print $1}')"
  echo "| \`target/release/Latch.app\` | ${APP_SIZE} |"
fi
echo

if [[ "$WITH_RUNTIME" -eq 1 ]]; then
  echo "### Runtime Footprint (\`--demo\`, 3s settle)"
  echo
  ./target/release/latch --demo >/dev/null 2>&1 &
  APP_PID=$!
  sleep 3
  if kill -0 "$APP_PID" 2>/dev/null; then
    RSS_KB="$(ps -o rss= -p "$APP_PID" | tr -d ' ')"
    CPU_PCT="$(ps -o %cpu= -p "$APP_PID" | tr -d ' ')"
    RSS_MB="$(awk "BEGIN { printf \"%.1f\", ${RSS_KB} / 1024 }")"
    echo "| Metric | Value |"
    echo "| :--- | ---: |"
    echo "| Idle RSS (memory) | ${RSS_MB} MB |"
    echo "| Idle CPU | ${CPU_PCT}% |"
    kill "$APP_PID" 2>/dev/null || true
    wait "$APP_PID" 2>/dev/null || true
  else
    echo "_Could not keep GUI process alive in this environment (headless?)._"
  fi
  echo
fi

cargo bench --bench core_bench --quiet
