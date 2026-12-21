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
- avoids the Windows 8-only `CoIncrementMTAUsage` import. The Windows 7
  build keeps COM's multithreaded apartment alive with a dedicated,
  initialized background thread instead, preserving the process-wide COM
  lifetime needed by shell and media components.
- avoids CPAL 0.18's Windows 8+ asynchronous default-endpoint activation;
  audio opens a concrete enumerated WASAPI endpoint instead, using the
  Windows 7-compatible `IMMDevice::Activate` path. When no device is chosen,
  the first enumerated endpoint is used as the fallback (the enumeration
  order is supplied by the audio backend, so users can choose another device
  in Preferences if it is not the desired default).

## Build and package

The repository's **Packages** GitHub Actions workflow has a dedicated
**Windows 7 x64 compatibility build** job. From the repository page, open
**Actions → Packages → Run workflow** and choose **windows**. The job builds
BananaV for `x86_64-win7-windows-msvc` with the `windows7` feature and
uploads a `BananaV-windows7-x64` build artifact and a separate
`BananaV-windows7-x64-installer` artifact. The normal Windows installer
continues to require Windows 10; only the separate Windows 7 installer
accepts Windows 7 SP1. This keeps the required nightly Rust toolchain and
standard-library build on GitHub's runner; nothing needs to be installed on
the Windows 7 test PC.

Rust does not distribute a prebuilt standard library for this Tier 3 target,
so the job uses nightly `build-std`. A compatible MSVC linker and Windows
SDK are still required on the build runner. See the
[Rust target notes](https://doc.rust-lang.org/rustc/platform-support/win7-windows-msvc.html).

## Installer

The Inno Setup script keeps the normal installer at Windows 10 (`MinVersion=10.0`) and sets `MinVersion=6.1sp1` only when building the dedicated Windows 7 installer. This avoids accidentally advertising the regular Windows executable as Windows 7-compatible.

## Current validation status

The GitHub Actions job is a compile-and-package check, not a Windows 7 runtime test. The installer and executable must still be launched on Windows 7 SP1 x64 and exercised with real media, audio devices, plug-ins, and export. Vulkan availability depends on the installed graphics driver; OpenGL is the fallback.
