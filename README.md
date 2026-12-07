# BlossomEngine

A minimal C and raylib 3D scene: a 64 × 64 grid of one-unit cells, a cube at the center, and a fixed camera looking at the scene. Close the window or press Escape to quit.

## Build and run (Linux x86-64)

The repository includes the prebuilt raylib 5.5 static library and header; no raylib source checkout or network access is needed to build. On Debian/Ubuntu, install the compiler and system dependencies first:

```sh
sudo apt-get install build-essential libx11-dev libgl1-mesa-dev
make
./build/blossomengine
```

A working X11 display with OpenGL support is required to run it (Wayland desktops can use XWayland). `make clean` removes the executable. The included library is for **Linux x86-64** only. The GitHub Actions workflow builds and smoke-tests it on Linux x64 and uploads the executable as an artifact.

## Third-party library

`vendor/raylib` contains the raylib 5.5 Linux amd64 prebuilt static library and matching header from the [official raylib release](https://github.com/raysan5/raylib/releases/tag/5.5), distributed via [`@cosmic-ts/raylib-linux-x64` 5.5.0-cosmic.1](https://www.npmjs.com/package/@cosmic-ts/raylib-linux-x64/v/5.5.0-cosmic.1). raylib is licensed under the zlib/libpng license; see `vendor/raylib/LICENSE`.
