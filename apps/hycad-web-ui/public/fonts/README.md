# Legacy Font Directory

No font file should be copied here manually.

- The canonical UI uses pinned Fontsource variable-font packages. The cloud
  shell sync task resolves their CSS, copies only referenced WOFF2 assets into
  the generated build tree, and keeps all URLs same-origin; no developer or
  release job copies fonts by hand.
- CAD canvas fonts are declared by
  `hycad-core/assets/fonts/CAD_Compat_2026.json`, integrity-checked by
  `hycad-core/build.rs`, and embedded in the WASM/native renderer.
- Document- or user-specific OpenType fonts use the runtime registration API.

This empty directory remains temporarily for compatibility with older release
packaging scripts.
