# Windows 7 SP1 x64 compatibility

BananaV has an opt-in Windows 7 build profile. It is deliberately separate
from the normal Windows build so Windows 10 and newer keep their existing
graphics selection and DPI behavior.

## Build profile

The `windows7` feature:

- starts the interface and video compositor with Vulkan, without attempting
  DirectX 12;
- falls back to OpenGL if Vulkan cannot start (video compositing then uses
  the CPU);
- obtains system DPI through GDI instead of importing
  `GetDpiForMonitor` from Shcore, which is not available on Windows 7.

Build the app with the Windows 7 Rust target:

```powershell
rustup toolchain install nightly --component rust-src
cargo +nightly -Z build-std=std,panic_unwind build -p bananav --target x86_64-win7-windows-msvc --features windows7
```

This target is Tier 3 and Rust does not distribute its standard library as a
prebuilt component. The `build-std` step therefore builds the standard
library locally. A compatible MSVC C/C++ linker and Windows SDK are required.
See the [Rust target notes](https://doc.rust-lang.org/rustc/platform-support/win7-windows-msvc.html).

## Installer

The Inno Setup script now requires Windows 7 SP1 or newer (`MinVersion=6.1sp1`) instead of rejecting everything older than Windows 10.

## Current validation status

This profile is an implementation starting point, not a claim of complete
Windows 7 compatibility. It still needs a successful build, a launch test on
Windows 7 SP1 x64, and functional tests for project editing, media decode,
audio, effects/plugins, and export. Vulkan availability depends on the
installed graphics driver; OpenGL is the fallback.
