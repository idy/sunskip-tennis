# Sunskip Tennis credits

The original game assets are part of Sunskip Tennis and distributed with the game under the project LICENSE.

- The four original players, their outfits, rackets, movement and the island court are built from project geometry in `src/cast.rs`, `src/heads.rs`, `src/mesh.rs`, `src/scene.rs` and `src/arena.rs`. The expressions in `assets/faces` are baked from the project's vector drawings by `node scripts/faces.mjs` with librsvg.
- The original title and match themes, synthetic cheers, racket, crowd, result and menu sounds in `assets/audio` are composed and synthesized by `scripts/compose.py`. Regeneration needs NumPy, SciPy and FFmpeg with libvorbis. The runtime plays the rendered files.
- OpenAI ImageGen generated the Store cover and icon for this project from the original cast designs. The creator includes them in the game and Store listing under the project LICENSE. The screenshots are captured from the running game. See `store/art.md` in the source tree.
- Build integration adapts the gizlet/skill Rust adapter and the gizlet/overeaten packaging example. Their MIT notices, raylib's zlib license and Gizlet device input's license are in `licenses/`. The package also includes dependency notices.

The handheld runtime uses Gizlet Sans. The bundled font fallback comes from `gizlet/rustcraft` at `7631b29df5639ed30fbceb65a2e4ead0fcdf49c5`, `assets/fonts/`. See the bundled Atkinson, Noto and Phosphor notices.
