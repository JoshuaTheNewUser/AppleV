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

## Build and package

The repository's **Packages** GitHub Actions workflow has a dedicated
**Windows 7 x64 compatibility build** job. From the repository page, open
**Actions → Packages → Run workflow** and choose **windows**. The job builds
BananaV for `x86_64-win7-windows-msvc` with the `windows7` feature and
uploads a `BananaV-windows7-x64` artifact. This keeps the required nightly
Rust toolchain and standard-library build on GitHub's runner; nothing needs
to be installed on the Windows 7 test PC.

Rust does not distribute a prebuilt standard library for this Tier 3 target,
so the job uses nightly `build-std`. A compatible MSVC linker and Windows
SDK are still required on the build runner. See the
[Rust target notes](https://doc.rust-lang.org/rustc/platform-support/win7-windows-msvc.html).

## Installer

The Inno Setup script now requires Windows 7 SP1 or newer (`MinVersion=6.1sp1`) instead of rejecting everything older than Windows 10.

## Current validation status

The GitHub Actions job is a compile-and-package check, not a Windows 7 runtime test. The artifact must still be launched on Windows 7 SP1 x64 and exercised with real media, audio devices, plug-ins, and export.

This profile is an implementation starting point, not a claim of complete
Windows 7 compatibility. It still needs a successful build, a launch test on
Windows 7 SP1 x64, and functional tests for project editing, media decode,
audio, effects/plugins, and export. Vulkan availability depends on the
installed graphics driver; OpenGL is the fallback.
