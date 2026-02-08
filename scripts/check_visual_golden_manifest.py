#!/usr/bin/env python3
import json
import os
import sys


def fail(message):
    print(f"[visual-golden] {message}", file=sys.stderr)
    return 1


def main():
    if len(sys.argv) < 2:
        print("Usage: scripts/check_visual_golden_manifest.py <manifest.json>", file=sys.stderr)
        return 2

    manifest_path = os.path.abspath(sys.argv[1])
    with open(manifest_path, "r", encoding="utf-8") as f:
        manifest = json.load(f)

    root = os.path.dirname(os.path.dirname(manifest_path))
    if manifest.get("schema_version") != "2026.1":
        return fail("schema_version must be 2026.1")

    drawings = manifest.get("drawings") or {}
    for tier in ("small", "medium", "large"):
        entry = drawings.get(tier)
        if not entry:
            return fail(f"missing drawing tier: {tier}")
        scene_file = entry.get("scene_file")
        if not scene_file:
            return fail(f"missing scene_file for {tier}")
        abs_scene = os.path.join(root, scene_file)
        if not os.path.exists(abs_scene):
            return fail(f"scene_file not found: {scene_file}")

    seq = manifest.get("highlight_sequence") or {}
    for phase in ("dragging", "committed", "cleared"):
        if phase not in seq:
            return fail(f"missing highlight_sequence phase: {phase}")

    samples = manifest.get("text_samples") or []
    if len(samples) < 2:
        return fail("text_samples requires at least 2 entries")
    for sample in samples:
        scene = sample.get("scene_file")
        if not scene:
            return fail("text_samples entry missing scene_file")
        if not os.path.exists(os.path.join(root, scene)):
            return fail(f"text sample scene not found: {scene}")
        if not sample.get("text"):
            return fail("text_samples entry missing text")

    hatch_samples = manifest.get("hatch_samples") or []
    if len(hatch_samples) < 4:
        return fail("hatch_samples requires at least 4 entries")
    for sample in hatch_samples:
        scene = sample.get("scene_file")
        if not scene:
            return fail("hatch_samples entry missing scene_file")
        if not os.path.exists(os.path.join(root, scene)):
            return fail(f"hatch sample scene not found: {scene}")
        if not sample.get("snapshot_tag"):
            return fail("hatch_samples entry missing snapshot_tag")

    print(f"[visual-golden] manifest ok: {manifest_path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
