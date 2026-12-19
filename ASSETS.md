# Sunskip Tennis asset rights and credits

## LicenseRef-Sunskip-Assets

Copyright © 2026 idy. All rights reserved for the original game artwork, character and environment designs, illustrations, screenshots, music and sound effects. This includes the art and audio in `art/heads/`, `assets/heads/`, `assets/models/`, `assets/audio/` and `store/` and their corresponding designs, compositions and sounds generated from source.

You may build and play Sunskip Tennis for personal use. Reuse or redistribution of the original art or audio requires permission from the rights holder. Replace these materials with your own before distributing a derivative game unless you have permission.

The [MIT license](LICENSE) covers the source code, including the rendering and asset generation programs. Third-party materials keep their respective licenses.

## Sources

- The eight original players, their outfits, racquets, movement and the four island courts are built from project geometry. `scripts/build_models.py` runs in Blender 4.5 (`blender --background --python scripts/build_models.py`) and writes the rigged bodies and racquets in `assets/models/*.ssm`. The runtime skins and animates them in `src/mesh.rs`, `src/skin.vert` and `src/cast.rs`. The courts, crowd and effects come from `src/arena.rs` and `src/scene.rs`.
- The front and rear head illustrations in `art/heads` are original designs for Sunskip Tennis. Rin, Mio, Kai and Sora were created with OpenAI ImageGen using the creator's Windbell Isle head sheet as an art direction reference. Arashi, Gan, Shio and Sol were created with Google's Gemini image model (Nano Banana) using the first four sheets as the style reference. Each design has its own 3D profile, UV mapping and moving hair in `src/heads.rs`, and the game applies expressions using `src/expression.frag`. To bake each runtime texture with ImageMagick, use `magick art/heads/rin.png -resize 1024x512! -strip -depth 8 PNG24:assets/heads/rin.png` and repeat for the other seven players.
- The nine soundtrack loops (`title`, `menu`, `court_*`, `climax`, `minigame` and `victory`) were generated for this game with MiniMax Music 3.0, and the surface, net, focus, counter, block, squeak and crowd effects with ElevenLabs Sound Effects v2. The umpire calls (`ump_*`) and character lines (`v_*`) were synthesized with MiniMax Speech 2.6 from original scripts. All of these were produced through the Forge media service, then trimmed, loop-matched and mastered with FFmpeg into MP3 (music and voices) or WAV (effects).
- The remaining menu, racket, dash, point and result sounds (`accept`, `back`, `bounce`, `dash`, `hit`, `lob`, `lose`, `miss`, `move`, `perfect`, `point`, `slice`, `super` and `win`) are composed and synthesized by `scripts/compose.py`, which needs NumPy and SciPy.
- OpenAI ImageGen generated the Store cover and icon for this project from the original cast designs. The screenshots are captured from the running game. See `store/art.md` in the source tree.
- Build integration adapts the gizlet/skill Rust adapter and the gizlet/overeaten packaging example. Their MIT notices, raylib's zlib license and Gizlet device input's license are in `licenses/`. The package also includes dependency notices.

The handheld runtime uses Gizlet Sans. The bundled font fallback is a subset of `GizletSans-Bold.ttf` from `gizlet/rustcraft` at `cb8f6606ea46250332f037945ba84da9ab5295ee`, `assets/fonts/`, covering every glyph the game draws. See the bundled Atkinson, Noto and Phosphor notices.
