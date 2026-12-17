#!/usr/bin/env bash
# Keep the original CLI while using the shared map builder, including inner-ring trains.
set -euo pipefail
cd "$(dirname "$0")"
exec uv run build_map.py "$@"
