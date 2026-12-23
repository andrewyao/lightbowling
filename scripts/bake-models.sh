#!/usr/bin/env bash
# Models and paints crates/art/assets/models.bin: the pin, the balls, and the
# bowler's hand. The file is committed, so this only needs running to change
# them. Needs Blender.

set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
blender -b --factory-startup --python-exit-code 1 -P "$ROOT/scripts/bake_models.py" -- \
  "${1:-$ROOT/crates/art/assets/models.bin}"
