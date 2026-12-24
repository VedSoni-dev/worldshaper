# Windows 10/11 x64 build

macOS stays the main platform. The Windows build is cross-compiled on the Mac and **has never been started on
Windows**: no Windows machine was available, and Wine was not an option (the Homebrew cask is disabled for failing
Gatekeeper, and this Mac has no Rosetta). Everything below is "compiles and links", not "plays".

## Build

    rustup target add x86_64-pc-windows-gnu      # once
    brew install mingw-w64                       # once (1.4 GB)
    scripts/windows-build.sh                     # -> dist/Worldshaper-windows-x64.zip

`--release` uses the quicker profile, `--keep` keeps `target/windows-x64` (the build folder is deleted otherwise).
The icon pictures come from the Mac binary (`worldshaper icon`), which the script builds when it is missing or too old to draw them.
`WS_SRC=<dir>` builds a copy of the sources instead of this tree.
The zip holds `Worldshaper.exe` (icon, version info, manifest, no console window) and `README.txt`.
The main thread gets an 8 MB stack like on macOS (`--stack`; the Windows default is 1 MB).
The script fails if the .exe needs a DLL Windows does not ship, is not a window program, or has no resources.

To check a crate for Windows while working: `scripts/windows-cargo.sh check --release -p ws-save`. It goes through
`cargo-lock.sh` but uses its own target dir, so it never blocks the Mac build.

Toolchain: `x86_64-pc-windows-gnu` with mingw-w64 gcc as linker and C compiler (zstd's C code, ring's assembly).
Chosen over cargo-xwin/MSVC because it is one `brew install` and needs no Microsoft SDK download. wgpu, cpal
(WASAPI), winit, zstd and ureq/rustls all build with it.

## What differs from the Mac

| Mac | Windows | Where |
|---|---|---|
| Metal | Vulkan first, DirectX 12 second (`WGPU_BACKEND=dx12` or `vulkan` forces one) | root `Cargo.toml` wgpu features, `ws-render/src/gpu.rs` |
| CoreText, SF Pro / New York / SF Mono | fontdue over Segoe UI / Georgia / Consolas from `C:\Windows\Fonts` | `ws-ui/src/text_portable.rs` |
| CoreGraphics icon paths | software path rasteriser | same file, `Painter` |
| Keychain | Credential Manager, generic credential "Worldshaper AI key" | `ws-ai/src/platform_windows.rs` |
| process group + killpg | job object (also ends the helpers if the game crashes) | same |
| `/opt/homebrew/bin`, `~/.nvm` ... | `%APPDATA%\npm`, `%LOCALAPPDATA%\Programs\Ollama`, `%ProgramFiles%\nodejs` ...; `.exe` then `.cmd` | same |
| pthread QoS | `SetThreadPriority` (normal / below normal / lowest) | `ws-app`, `ws-save`, `ws-ai` `platform_windows.rs` |
| thermal state | none: always "nominal" (Windows has no public call) | `ws-app/src/platform_windows.rs` |
| low power mode, battery | `GetSystemPowerStatus` | same |
| NSOpenPanel / NSSavePanel | `GetOpenFileNameW` / `GetSaveFileNameW` | same |
| Finder reveal | `explorer.exe` | same |
| NSPasteboard | `CF_UNICODETEXT` clipboard | same |
| open-file delegate hook | not needed, Explorer passes the file as an argument | same |
| SIGTERM / SIGINT | console control handler | same |
| `~/Library/Application Support/Worldshaper` | `%APPDATA%\Worldshaper` | `ws-save/src/platform_windows.rs` |
| Trash | Recycle Bin (`SHFileOperationW`, `FOF_ALLOWUNDO`) | same |
| `F_FULLFSYNC` / `F_BARRIERFSYNC` | `FlushFileBuffers` for both | same |
| `flock` | `LockFileEx` through `File::try_lock` | same |
| `clonefile` | plain copy | same |
| pread / pwrite | `fsx::FileExt` over `seek_read` / `seek_write` | same |
| "this Mac", "Finder", "Trash", "Keychain" in the interface | `ws_ui::os_str!("mac words", "windows words")` | `ws-ui/src/os.rs` |

The Win32 calls are declared by hand in each `platform_windows.rs` (`extern "system"` plus a size assertion per
struct), the way the Mac side declares CoreText by hand, so no dependency was added. `objc2*` and
`security-framework` are under `[target.'cfg(target_os = "macos")'.dependencies]` in the crates that use them.

## Rules for code that must build on both

- `ws-app/src/platform.rs` and `platform_windows.rs` have the same public functions. A function added to one must
  be added to the other, or the Windows build stops with "cannot find function".
- `TextStyle::spec` exists in `text.rs` and `text_portable.rs`. The Mac test `styles_match_the_mac_module` fails
  when they differ.
- No `std::os::unix`, `libc::` call or `/absolute/unix/path` outside a `#[cfg(unix)]` or `#[cfg(target_os = "macos")]`.
  For positioned file I/O use `crate::fsx::FileExt`.
- Windows cannot rename a folder while a file inside it is open, and cannot copy a file that is byte-range locked.
  `store.rs::migrate` drops both world locks for its folder swap on Windows and locks again; `clone_dir` skips
  `world.lock`; `region.rs::rewrite` closes its handle before replacing the file. Keep to that when touching folders.
- Player-facing words that name the OS go through `os_str!`.

## Looking at the Windows text on the Mac

    scripts/cargo-lock.sh run --release -p ws-ui --example shots --features ws-ui/portable-text -- /tmp/shots 1

draws every screen with the fontdue text path and the software icons (with Arial, Georgia and Courier New from the
Mac standing in for the Windows files). Compared by eye with the CoreText screens on 2026-12-23: same layout, icons
match. `cargo test -p ws-ui text_portable` runs the rasteriser tests on the Mac (disc and ring areas within 3 %, round
and butt caps, an arc joined to a line).

## Known gaps

- Untested on real hardware: first start, GPU backends, audio device, file dialogs, Recycle Bin, Credential
  Manager, agent processes (`npx.cmd` under a job object) and DPI scaling have only been compiled.
- Text: pair kerning only (no ligatures, no Arabic/Indic shaping), whole-pixel glyph positions, no colour emoji
  (outline emoji from Segoe UI Emoji), no medium weight (Segoe UI has none: medium draws as regular). The first
  Chinese/Japanese/Korean character loads a 15-20 MB font, which is a visible hitch once.
- DirectX 12 uses the FXC shader compiler that ships with Windows (the DXC static library needs MSVC). It is slow
  on first start and has not been tried with these shaders. Vulkan is tried first for that reason.
- No thermal reading, so "Ease off when hot" only reacts to frame times. Performance and efficiency cores are not
  told apart; all physical cores count as performance cores.
- Claude and ChatGPT agents: when the player's `claude` or `codex` is an npm `.cmd` wrapper and not an `.exe`, the
  adapter may refuse to start it (Node does not spawn `.cmd` files without a shell). `.exe` is looked for first.
  `ollama serve` has no gentle stop on Windows: its job is ended at once where the Mac sends SIGTERM first.
- `.world` and `.wscreation` are not registered with Explorer (that needs an installer or registry keys). Dragging
  a file onto the .exe works, as does Import in the game. Icons 2 and 3 in the .exe are the document icons, ready
  for an installer.
- The .exe is not code-signed, so SmartScreen warns on first start.
- A second copy started by Explorer for a double-clicked file opens a second window instead of handing the file to
  the running game.
- From a terminal the game prints to it, but `cmd.exe` does not wait for window programs: use
  `start /wait Worldshaper.exe bench` when the exit code or the order of output matters.
- `ws-save` and `ws-ai` tests use Unix calls and Python; they are Mac-only.
