# Sunskip Tennis

Build original, approachable 3D tennis for a 640×480 handheld. Read [README.md](README.md) for setup, controls, commands, and the release route.

- Run `./scripts/dev.sh test` before commits. Validate the desktop preview after visual changes. For releases run `./scripts/dev.sh package aarch64-unknown-linux-gnu wasm32-unknown-emscripten` and the gizlet-dev project checker on the artifacts.
- Check 640×480, 1024×768 and a wide window. Keep handheld meshes static, count triangles and draws, profile the same rally, and keep the HUD legible at native resolution.
- Keep the simulation deterministic. Use gizlet/device-input and respect the launcher mapping, `GIZLET_SWAP_AB`, `GIZLET_LANG` and `GIZLET_SAVE_DIR`. Use the guest bridge on the web.
- Preserve the Store identity, supported targets and compatible saves. Do not add a GitHub Store workflow. Release through the local hosted route only.
- Keep docs and asset notices current. No third-party characters, recordings, trademarks or unlicensed art.

Started with gizlet/skill at `620891b58513600d25195a23b2a15f5b5106b279`.
