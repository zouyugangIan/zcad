# Hy-CAD Product Overview

Hy-CAD is a cloud-first CAD (Computer-Aided Design) system built in Rust, targeting both web browsers (via WebAssembly) and native desktop platforms.

## Core Value Proposition

- Browser-based DXF file viewing and editing without installation
- GPU-accelerated rendering via WebGPU/WGPU
- Cross-platform support (Windows, macOS, Linux, Web)
- Modular architecture supporting plugins and extensions

## Target Use Cases

- View and navigate large DXF files (up to 50MB, 100K+ entities)
- Basic CAD editing operations (draw, select, move, delete)
- Layer management and visibility control
- Export to DXF/SVG formats

## Current Development Phase

Phase 2 (Editing Features) - Core viewing functionality complete, working on:
- Command system with undo/redo
- Drawing tools (line, circle, arc, polygon, spline, hatch)
- Selection and transformation operations
- Dimension and annotation support

## Key Differentiators

- Rust + WebAssembly for near-native browser performance
- WebGPU for modern GPU acceleration
- Streaming/progressive loading for large files
- No server-side processing required for viewing

##所有的功能实现要求达到不低于Autocad2022桌面版本以上的效果，这是强需求

##所有的算法要考虑本省效率以及gpu加成后多线程运行下的效率，高效好用是最高优先级

##修改完善新的功能时，尽量不破坏老的功能，除非需要重构。重构前必须做出细致完整的考虑！！!