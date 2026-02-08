#!/usr/bin/env python3
import math
import sys


def usage():
    print(
        "Usage: scripts/generate_synthetic_dxf.py <entity_count> <output.dxf>",
        file=sys.stderr,
    )


def write_pair(f, code, value):
    f.write(f"{code}\n{value}\n")


def main():
    if len(sys.argv) != 3:
        usage()
        return 2

    try:
        entity_count = int(sys.argv[1])
    except ValueError:
        usage()
        return 2

    if entity_count < 1:
        print("entity_count must be >= 1", file=sys.stderr)
        return 2

    output = sys.argv[2]

    # Build a compact R12-like DXF with many lines distributed on a grid.
    grid = max(1, int(math.sqrt(entity_count)))

    with open(output, "w", encoding="ascii", newline="\n") as f:
        write_pair(f, 0, "SECTION")
        write_pair(f, 2, "HEADER")
        write_pair(f, 0, "ENDSEC")

        write_pair(f, 0, "SECTION")
        write_pair(f, 2, "TABLES")
        write_pair(f, 0, "ENDSEC")

        write_pair(f, 0, "SECTION")
        write_pair(f, 2, "ENTITIES")

        for i in range(entity_count):
            x = float(i % grid)
            y = float(i // grid)
            write_pair(f, 0, "LINE")
            write_pair(f, 8, f"L{i % 16}")
            write_pair(f, 10, x)
            write_pair(f, 20, y)
            write_pair(f, 11, x + 0.9)
            write_pair(f, 21, y + 0.4)

        write_pair(f, 0, "ENDSEC")
        write_pair(f, 0, "EOF")

    print(f"[synthetic-dxf] generated {entity_count} entities -> {output}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
