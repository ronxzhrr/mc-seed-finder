#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
out="${1:-target/release/monument-quads-cuda}"
mkdir -p "$(dirname "$out")"
if ! command -v nvcc >/dev/null 2>&1; then
    echo "nvcc not found; install the NVIDIA CUDA Toolkit first" >&2
    exit 2
fi
arch="${CUDA_ARCH:-}"
if [[ -z "$arch" ]]; then
    if command -v nvidia-smi >/dev/null 2>&1; then
        cap="$(nvidia-smi --query-gpu=compute_cap --format=csv,noheader | head -n1 | tr -d '.[:space:]')"
        if [[ -n "$cap" ]]; then
            arch="sm_${cap}"
        fi
    fi
fi
arch="${arch:-native}"
nvcc -O3 -arch="$arch" --fmad=false tools/cuda/monument_quads.cu -o "$out"
echo "Built $out (arch=$arch)"
