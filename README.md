# Sunskip Tennis · 闪拍网球

An offline 3D arcade tennis game for Gizlet OS. Play a short singles match against the CPU or take a favorite through three rounds of the island cup. Four original athletes, assisted footwork, timed shots and a charged smash make it approachable on a D-pad. A round takes a few minutes. The first release ships for handhelds and in the Gizlet web player. It has no online multiplayer.

## Build

Use Rust 1.88+ with Cargo, Clang, CMake, pkg-config, Python 3.11+ (`PYTHON` overrides the interpreter), and raylib 6.0 host prerequisites. On macOS install Xcode Command Line Tools and Homebrew's cmake, pkg-config, python, zig and squashfs packages. Linux desktops need X11 and OpenGL development headers. Desktop builds compile raylib. For ARM64, add `aarch64-unknown-linux-gnu` with rustup, install Zig and set `GIZLET_RAYLIB_LIB` to the Gizlet OS Runtime 1 ARM64 raylib directory. For the browser install Emscripten, source `emsdk_env.sh` and add `wasm32-unknown-emscripten`.

- `./scripts/dev.sh run --release` opens the native preview.
- `./scripts/dev.sh build --release` builds the native executable.
- `./scripts/dev.sh test` checks game logic without a display.
- `./scripts/dev.sh package aarch64-unknown-linux-gnu wasm32-unknown-emscripten` builds both Store artifacts under `dist/`.

`src/main.rs` runs the game. `gizlet.toml` describes the Store listing and packages. Use gizlet/skill's hosted publishing script on the local computer to publish a checked build and explicitly promote that build to stable. Git pushes only preserve source.

## Play

Use the D-pad or left stick to move and aim. A serves and drives, B slices, X lobs and R1 dashes. Start pauses. Select switches between English and Simplified Chinese. A confirms and B goes back. Default keyboard equivalents are arrows/WASD, Enter/Space/K, J/Backspace, I, E, P and O respectively.

See [LICENSE](LICENSE) and [ASSETS.md](ASSETS.md) for rights and credits.
