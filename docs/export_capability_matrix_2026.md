# ZCAD Export Capability Matrix (2026)

> Last updated: 2026-02-20  
> Scope: `hycad-app-cloud/src/export_manager.rs`  
> Contract type: Runtime-export behavior + structured failure semantics

## 1. Entity Coverage Matrix

Legend:
- `NATIVE`: exported as native format entity
- `APPROX`: exported with documented approximation strategy
- `ERR`: rejected with structured error (never silent skip)

| Entity Type | DXF | SVG | PDF | PNG | Notes |
| --- | --- | --- | --- | --- | --- |
| Line | NATIVE | NATIVE | NATIVE | NATIVE | Straight segment |
| Circle | NATIVE | NATIVE | APPROX | APPROX | PDF/PNG arc tessellation |
| Arc | NATIVE | NATIVE | APPROX | APPROX | Direction preserved |
| Polyline | NATIVE | NATIVE | NATIVE | NATIVE | Closed/open semantics preserved |
| Ellipse | NATIVE | NATIVE | APPROX | APPROX | Arc tessellation fallback |
| Text | NATIVE | NATIVE | NATIVE | APPROX | PNG uses visible block-text fallback |
| Point | NATIVE | NATIVE | NATIVE | NATIVE | Small marker glyph |
| Spline | NATIVE | APPROX | APPROX | APPROX | NURBS/B-spline sampled polyline |
| Hatch | APPROX | APPROX | APPROX | APPROX | Boundary + fill approximation |
| Dimension | NATIVE | APPROX | APPROX | APPROX | Geometry + label fallback |
| Insert | NATIVE | APPROX | APPROX | APPROX | Block placeholder + attributes |
| ConstructionLine | NATIVE | APPROX | APPROX | APPROX | Clipped/infinite-line strategy |
| Ray | NATIVE | APPROX | APPROX | APPROX | Semi-infinite clipped strategy |
| Solid | NATIVE | NATIVE | NATIVE | NATIVE | Filled polygon |
| Leader | NATIVE | APPROX | APPROX | APPROX | Polyline + arrowhead fallback |

## 2. Structured Failure Contract

When export cannot proceed for one or more entities (for example: invalid spline inputs), exporter must return:

```json
{
  "error": "export_failed",
  "format": "dxf|svg|pdf|png",
  "failed_entities": [
    {
      "entity_id": "<uuid>",
      "entity_type": "<EntityVariant>",
      "reason": "<machine-readable reason>"
    }
  ]
}
```

Rules:
- No silent skip for plan-scoped entities.
- Multiple entity failures are aggregated in one error payload.
- Partial data is not emitted on hard contract failure.

## 3. Validation Gates

Minimum validation per format:
- DXF: output must include `SECTION/ENTITIES` and entity payload records.
- SVG: valid XML root `<svg>` with deterministic layer grouping.
- PDF: valid `%PDF-1.4` document with non-empty drawing stream.
- PNG: decodable RGBA image with non-empty raster payload.

## 4. Regression Set

Regression suite for this contract:
- `hycad-app-cloud::export_manager` entity coverage tests.
- `hycad-app-cloud::export_manager` structured error tests.
- `hycad-app-cloud::export_manager` PDF/PNG format validity tests.
