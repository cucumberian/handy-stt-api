#!/usr/bin/env bash
set -euo pipefail

MODELS_DIR="${1:-./models}"
mkdir -p "$MODELS_DIR"

download_model() {
    local model_id="$1"
    local url="$2"
    local expected_dir="$3"

    if [ -d "$MODELS_DIR/$expected_dir" ]; then
        echo "[OK] Model '$model_id' already exists, skipping."
        return 0
    fi

    echo ""
    echo "=========================================="
    echo "  Downloading model: $model_id"
    echo "=========================================="

    local archive_path
    archive_path=$(mktemp /tmp/model-XXXXXX.tar.gz)

    curl -L --progress-bar "$url" -o "$archive_path"

    echo ""
    echo "Extracting..."

    local extract_dir
    extract_dir=$(mktemp -d /tmp/extract-XXXXXX)
    tar xzf "$archive_path" -C "$extract_dir" 2>/dev/null
    rm -f "$archive_path"

    local extracted_dirs
    extracted_dirs=$(find "$extract_dir" -mindepth 1 -maxdepth 1 -type d | head -1)

    if [ -n "$extracted_dirs" ]; then
        mv "$extracted_dirs" "$MODELS_DIR/$expected_dir"
    else
        mv "$extract_dir"/* "$MODELS_DIR/$expected_dir"
    fi

    rm -rf "$extract_dir"

    echo "[OK] Model '$model_id' downloaded and extracted successfully."
}

echo "Checking models in: $MODELS_DIR"

PARAKEET_DIR="parakeet-tdt-0.6b-v3-int8"
GIGAAM_DIR="giga-am-v3-int8"

if [ ! -d "$MODELS_DIR/$PARAKEET_DIR" ] && [ ! -d "$MODELS_DIR/$GIGAAM_DIR" ]; then
    echo "No models found. Downloading..."
else
    echo "Some models already present."
fi

download_model \
    "Parakeet V3" \
    "https://blob.handy.computer/parakeet-v3-int8.tar.gz" \
    "$PARAKEET_DIR"

download_model \
    "GigaAM V3" \
    "https://blob.handy.computer/giga-am-v3-int8.tar.gz" \
    "$GIGAAM_DIR"

echo ""
echo "=========================================="
echo "  All models ready!"
echo "=========================================="
ls -la "$MODELS_DIR"
