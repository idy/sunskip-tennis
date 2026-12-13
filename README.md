# Sunskip Tennis · 闪拍网球

[Play online](https://gizlet.io/play/gizlet.io/idy/sunskip-tennis) · [Gizlet Store](https://gizlet.io/idy/sunskip-tennis) · [MIT source code](LICENSE) · [Art and audio rights](ASSETS.md)

![Rin returns a shot on the island court](store/smash.png)

An offline 3D arcade tennis game for Gizlet OS. Play a short singles match against the CPU or take a favorite through three rounds of the island cup. Four original athletes, assisted footwork, timed shots and a charged smash make it approachable on a D-pad. A round takes a few minutes. The first release ships for handhelds and in the Gizlet web player. It has no online multiplayer.

## Build

Use Rust 1.88+ with Cargo, Clang, CMake, pkg-config, Python 3.11+ (`PYTHON` overrides the interpreter), and raylib 6.0 host prerequisites. On macOS install Xcode Command Line Tools and Homebrew's cmake, pkg-config, python, zig and squashfs packages. Linux desktops need X11 and OpenGL development headers. Desktop builds compile raylib. For ARM64, add `aarch64-unknown-linux-gnu` with rustup, install Zig and set `GIZLET_RAYLIB_LIB` to the Gizlet OS Runtime 1 ARM64 raylib directory. For the browser install Emscripten, source `emsdk_env.sh` and add `wasm32-unknown-emscripten`.

- `./scripts/dev.sh run --release` opens the native preview.
- `./scripts/dev.sh build --release` builds the native executable.
- `./scripts/dev.sh test` checks game logic without a display.
- `./scripts/dev.sh package aarch64-unknown-linux-gnu wasm32-unknown-emscripten` builds both Store artifacts under `dist/`.

`src/main.rs` runs the game. `gizlet.toml` describes the Store listing and packages.

The four character turnarounds in `art/heads` map to the front and rear surfaces of the animated head meshes in `src/heads.rs`. The shared facial shader in `src/expression.frag` handles blinking, reactions to a shot and the result of a point. The handheld and web builds include only the optimized atlases in `assets/heads`.

## GitHub Actions and Store releases

[Gizlet CI and hosted builds](https://github.com/idy/sunskip-tennis/actions/workflows/hosted-ci.yml) builds the ARM64 handheld and WebAssembly packages and runs the Rust and browser tests. Pull requests and manual runs produce artifacts for inspection. Pushes to `main` also send the tested packages to `gizlet.io/idy/sunskip-tennis` through the shared Gizlet hosted build workflow. GitHub supplies a short-lived OIDC identity to the upload job. The Store binds this repository to the existing game through the [publish console](https://gizlet.io/publish).

The Store numbers each development build using the base version in `gizlet.toml`. After verifying that a ready build came from the intended commit, the publisher can promote that specific build to stable in the console or with `gizlet-publish.py stable --build N` from [gizlet/skill](https://github.com/gizlet/skill). A tag alone does not change the stable channel for this hosted game.

## Play

Use the D-pad or left stick to move and aim. A serves and drives, B slices, X lobs and R1 dashes. Start pauses. Select switches between English and Simplified Chinese. A confirms and B goes back. Default keyboard equivalents are arrows/WASD, Enter/Space/K, J/Backspace, I, E, P and O respectively.

## License

The source code, including the asset generation scripts, is available under the [MIT License](LICENSE). The original game artwork, character designs, music and sound effects remain under copyright with all rights reserved. See [ASSETS.md](ASSETS.md) for asset permissions and third-party credits.

## Reproduce a rally

Run the following from the project root. The native capture and benchmark tools use a fixed seed and synthetic controller inputs. The capture mode uses the game renderer at 640×480, 1024×768 and 1280×720. It skips save writes and defaults to silent operation.

```sh
GIZLET_LANG=zh-CN SUNSKIP_CAPTURE=target/captures SUNSKIP_POSES=1 ./scripts/dev.sh run --release
SUNSKIP_LITE=1 SUNSKIP_AUDIO=1 SUNSKIP_BENCH=2400 target/release/sunskip-tennis
```

The handheld profile draws 3D into 448×336 during rallies on a 4:3 screen and uses 640×480 for menus. The HUD uses the output resolution. Geometry is uploaded once and animated with transforms. The capture and benchmark runs check a budget of 35 indexed mesh draws and 22,000 3D triangles. These counts exclude HUD and compositor commands. Frame timing includes presentation and is specific to the machine running the test.

The 3D vertex shader in `src/project.vert` keeps positions and the projection matrix at high precision on OpenGL ES. Each camera uses its own near plane so that the depth buffer can separate overlapping surfaces. Run `SUNSKIP_LITE=1 SUNSKIP_CAPTURE=target/lite ./scripts/dev.sh run --release` to check 24 poses of the animated home menu at 640×480. The check samples the center of Rin’s white skirt for dark blue pixels from the underlying shorts.

For browser tests, install Node.js, run `npm ci --prefix web` and `web/node_modules/.bin/playwright install chromium`, then run `./scripts/dev.sh test-web` after packaging. This plays through Quick Play standalone and in a sandboxed player using the Gizlet guest SDK. Use `./scripts/dev.sh test-web --serve` for interactive testing.

## Controls and progress

Hold a shot button to charge, steer the shot, then release just before contact for a perfect return. A full meter turns the next drive into a Sun Smash. Slice and lob preserve a full meter. Turning off camera effects also disables vibration. The game stores language, preferences, cups and the longest rally in `GIZLET_SAVE_DIR/career.v1` or the player's storage on the web.
