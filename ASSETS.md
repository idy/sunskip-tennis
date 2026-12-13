# Sunskip Tennis asset rights and credits

## LicenseRef-Sunskip-Assets

Copyright © 2026 idy. All rights reserved for the original game artwork, character and environment designs, illustrations, screenshots, music and sound effects. This includes the art and audio in `assets/faces/`, `assets/audio/` and `store/` and their corresponding designs, compositions and sounds generated from source.

You may build and play Sunskip Tennis for personal use. Reuse or redistribution of the original art or audio requires permission from the rights holder. Replace these materials with your own before distributing a derivative game unless you have permission.

The [MIT license](LICENSE) covers the source code, including the rendering and asset generation programs. Third-party materials keep their respective licenses.

## Sources

- The four original players, their outfits, rackets, movement and the island court are built from project geometry in `src/cast.rs`, `src/heads.rs`, `src/mesh.rs`, `src/scene.rs` and `src/arena.rs`. The expressions in `assets/faces` are baked from the project's vector drawings by `node scripts/faces.mjs` with librsvg.
- The original title and match themes, synthetic cheers, racket, crowd, result and menu sounds in `assets/audio` are composed and synthesized by `scripts/compose.py`. Regeneration needs NumPy, SciPy and FFmpeg with libvorbis. The runtime plays the rendered files.
- OpenAI ImageGen generated the Store cover and icon for this project from the original cast designs. The screenshots are captured from the running game. See `store/art.md` in the source tree.
- Build integration adapts the gizlet/skill Rust adapter and the gizlet/overeaten packaging example. Their MIT notices, raylib's zlib license and Gizlet device input's license are in `licenses/`. The package also includes dependency notices.

The handheld runtime uses Gizlet Sans. The bundled font fallback comes from `gizlet/rustcraft` at `7631b29df5639ed30fbceb65a2e4ead0fcdf49c5`, `assets/fonts/`. See the bundled Atkinson, Noto and Phosphor notices.
