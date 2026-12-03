# ProVdesk desktop builds

Modified from RustDesk by WanPulse SAS on 2026-10-06 (ProVdesk branding and
WebSocket transport) and on 2026-12-03 (silent Windows installation). The original
copyright notices and AGPL-3.0 license in LICENCE are retained; the license and
its warranty disclaimer apply to this modified version.

Public source: https://github.com/wanpulse-sas/provdesk
The ProVdesk About page offers this source link.

Current client builds register and accept only provdesk://. The shared rustdesk://
registration described in the historical notes below has been removed.

## Windows portable elevation

ProVdesk requires installation for normal use. Portable SYSTEM elevation is
not available, and the `impersonate_system` dependency is excluded. The installed
Windows service and administrator elevation for installation remain unchanged.

## Network configuration

WebSocket is enforced by the ProVdesk build. ID/rendezvous server, relay server,
API URL and server public key are configured normally at runtime; this build
contains no embedded values for those settings. Domain endpoints use secure
WebSocket (`wss://`) even when the API URL is empty.

## Silent Windows installation

Run `ProVdesk.exe --silent-install`. The branded EXE skips desktop, Start Menu,
Startup tray and installation-directory uninstall shortcuts. Windows Installed
apps continues to invoke the installed executable with `--uninstall` through
the uninstall registry entry.

The portable launcher waits for the silent installer and returns its exit code.
It checks the extracted EXE and `librustdesk.dll` against the package manifest
before launch. After installation, the installer checks both files against the
extracted copies. It also checks the install directory and the ProVdesk release
version recorded by Windows. With `--install-service`, it checks that the
ProVdesk service is registered. The Flutter runner has its own build number.
Failures before the installer starts and nonzero installer exits are recorded in
`%LOCALAPPDATA%\ProVdesk-installer.log` under the account that ran the package.

The [Windows VM smoke test](ci/tests/Test-SilentInstallOnDisposableVm.ps1)
checks a clean installation and an upgrade using real EXE packages. Its help
includes the prerequisites and commands for both runs.

## Fresh device identity

When neither a plain nor an encrypted previous ID exists, ProVdesk creates a
15-character random ID: an ASCII letter followed by 14 ASCII letters or digits.
Installed Windows clients share the service identity with `--get-id`. Inventory
running as SYSTEM can initialize it while the service is stopped. The first
writer saves the ID before returning it; concurrent readers reuse that ID.
If the service identity is inaccessible, the command reports an error.
Existing IDs and key pairs are preserved. There is no post-registration rename.

A fresh identity can use two replacement IDs if initial registration returns
UUID_MISMATCH or NOT_SUPPORT. The same key pair is retained. An optional counter
in the identity configuration survives restarts and configuration import; after
two retries the final candidate is retained. Successful registration removes the
counter, and explicit ID changes cancel recovery. Existing registration paths
outside this fresh-identity flow retain their previous behavior. NOT_SUPPORT is
a generic rejection, so exhausting retries requires checking server policy or
identity records. Other rejection codes do not trigger this recovery.

The implementation is carried by the existing hbb_common customization patch
and the client rendezvous response handler. Public-server fallback stays disabled.
Regression tests cover fresh-ID eligibility and format, the two-retry limit with
key preservation and counter serialization, and recovery ending on success.

## Reproduce the Windows build

Clone the published ProVdesk source commit with `git clone --recurse-submodules`.
Use the upstream Windows build prerequisites (Rust/MSVC, Flutter, Python and
vcpkg): https://rustdesk.com/docs/en/dev/build/windows/
Install flutter_rust_bridge_codegen 1.80.1 (with its uuid feature) and
cargo-expand 1.0.95, as required by the upstream bridge workflow. The build
script regenerates the ignored bridge files before compiling.
Keep Cargo.lock and flutter/pubspec.lock from the same source commit.
Run from the repository root:

```powershell
./scripts/windows/build-rustdesk-appname.ps1
```

The script applies scripts/windows/provdesk-hbb-common.patch to the pinned
upstream submodule, enforces WebSocket, and produces the standalone
artifacts/ProVdesk/ProVdesk.exe together with LICENCE and this notice.
`-SkipPortablePack` instead produces a folder bundle; distribute the entire
folder, including its DLLs and data. The script preserves the caller's build
environment and restores Runner.rc after building.

## Signed Windows CI build

Sources and CI are versioned together. Bitbucket builds its selected checkout
commit on the Windows runner using the WanPulse SAS signing framework.
See [the English CI guide](ci/README.md) or
[the French CI guide](ci/README.fr.md) for tool versions, runner configuration,
required variables and detailed checks.

A push to Bitbucket `master` automatically starts the build and signing pipeline, followed
by synchronization of the verified commit to GitHub `master`, GitHub release publication
and SMB backup. Push all branches only to Bitbucket; CI updates only GitHub `master`
without force. Working branches remain exclusively on Bitbucket.
The same step can be started
manually as `provdesk-build-sign-package` on any branch. Only `master` publishes;
other branches retain signed Bitbucket artifacts without GitHub or SMB publication.
There is no publication parameter. GitHub and SMB preflight checks run only on `master`.

The GitHub release contains `ProVdesk-<version>-windows-x86_64.exe`, its `.sha256`
and `build.json`. Renaming preserves the signed executable bytes.
Its tag, `provdesk-<major>.<minor>.<patch>.<build>`, points to the exact built commit.
The pipeline verifies the signed installer and uploaded asset hashes before
publishing the draft release; it then publishes the same installer to SMB.

CI signs the payload EXE and DLLs before packaging, preserves and verifies valid
third-party signatures and catalog-covered driver files, then signs the final
self-extracting installer. Embedded files are checked against the signed payload.
Artifacts include `out/ProVdesk.exe`, its SHA-256, `build.json`, signature reports
and the signed payload archive. Verify signatures, hashes and the source commit,
then test installation and runtime behavior in a VM before distribution.
This CI covers Windows x64; it does not build the macOS packages described below.

## Before distributing binaries

Publish the exact matching modified source commit/tag to the public fork,
including this notice, the build script, the submodule patch and lockfiles.
Keep that source available without charge and provide its matching release link
alongside the binary. Update the About source URL to the matching release tag
when publishing a release. A local review build must not be represented as a
published-source release before those changes are publicly accessible.

Upstream source baseline: fada664df7a294d1d1a9ca3e7cd3637069122f17 (official RustDesk 1.5.0 tag).
Pinned hbb_common submodule: 229b904508364c8997aad0fb5af57effac859f60.
Review build toolchain: Rust 1.91.1, Flutter 3.24.5, Python 3.13, MSVC x64.


## Review scope and regression surface

- src/common.rs, build.rs: enforce only WebSocket when the build flag is enabled;
  rebuild when that flag changes. Server addresses and keys remain configurable.
- src/core_main.rs and src/flutter_ffi.rs: apply the WebSocket override after loading
  custom settings, before normal Windows application initialization.
- src/service.rs: the existing macOS service hook also applies these settings
  if a build enables the flag; this Windows build does not use that path.
- libs/hbb_common/build.rs and src/config.rs (tracked parent patch): choose the
  compile-time application name early enough for configuration/service paths.
- libs/hbb_common/src/websocket.rs (tracked parent patch): select secure
  WebSocket for domain endpoints in ProVdesk builds without requiring an API URL;
  ordinary builds and IP endpoint handling retain their existing behavior.
- src/platform/windows.rs: retain the existing ProVdesk installer naming and
  publisher changes.
- flutter/windows/runner/Runner.rc and libs/portable/build.rs: brand the Windows
  runner and standalone packer while retaining upstream copyright.
- flutter/lib/desktop/pages/desktop_setting_page.dart: add a ProVdesk-only source
  link in About; upstream notices and default RustDesk UI remain present.
- src/bridge_generated*.rs and flutter/lib/generated_bridge*.dart: regenerate
  the upstream bindings with flutter_rust_bridge_codegen 1.80.1 so the current
  cursor event is available to Flutter and the Windows build compiles. These
  generated files are included in the release source archive.
- scripts/windows/build-rustdesk-appname.ps1: configure the build, apply the
  pinned submodule patch and package the renamed executable with its notices.

The pre-existing flutter/pubspec.lock changes were preserved. No changes to
ManagerCore, AgentUbuntu or the server are part of this build preparation.

## Reproduce the macOS operator installer

> Availability: `scripts/macos/build-provdesk.py` and
> `.github/workflows/provdesk-macos.yml` are absent from this checkout.
> The instructions below are retained for reference and cannot currently be run
> as written. Their dual-scheme registration also needs reconciliation with the
> ProVdesk-only launch protocol described below before distributing a package.

The manual **ProVdesk macOS installers** workflow
(`.github/workflows/provdesk-macos.yml`) builds native Apple silicon and Intel
review packages using the same ProVdesk source and network build flags.
On a Mac with the build prerequisites, run:

    python3 scripts/macos/build-provdesk.py

Output: `artifacts/ProVdesk-macos/ProVdesk-macos-arm64.pkg` or
`ProVdesk-macos-x86_64.pkg`, plus checksum and notices.
Both require macOS 12.3 or later and install `/Applications/ProVdesk.app`.
The package registers rustdesk:// for standard-client compatibility and retains
provdesk:// for older links.
This is an operator installation: it does not silently provision macOS
Accessibility/Screen Recording permissions or install a remote-host daemon.

The script leaves existing source paths/build behavior intact. It stages and
brands a copy of the built macOS bundle and restores temporary deployment-target
edits. It reuses the pinned hbb_common patch rather than introducing a second
transport implementation. Do not build concurrently in the same checkout.

By default the app is ad-hoc signed and the package is unsigned, intended only
for review. For distribution, use the script's `--sign-identity`,
`--installer-identity` and `--notary-profile` options with an already configured
Apple Developer keychain. Successful notarization and installation must be
verified on macOS before release.

The added workflow is manual only and uploads artifacts; it does not create a
release. No new Rust, Flutter or existing Windows runtime path is changed by
this build preparation.


## Shared URI scheme (2026-10-29)

This section describes the shared-scheme behavior superseded by the
ProVdesk-only launch protocol documented below.

ProVdesk now uses rustdesk:// as its primary launch URI while retaining the
ProVdesk application, service and configuration names. The Windows installer
registers the shared scheme alongside its existing provdesk:// registration.
The macOS packaging script registers both schemes. Existing provdesk:// launch
links remain accepted by the desktop client.

Installing both RustDesk and ProVdesk can change the OS-selected handler for
rustdesk://. ProVdesk's Windows uninstaller removes that registration only while
it points at its own installed executable; it does not restore an older handler.

Regression surface: src/common.rs selects the shared URI prefix for ProVdesk
only; src/platform/windows.rs registers/removes the compatibility handler;
flutter/lib/common.dart and flutter/lib/models/model.dart accept legacy links;
flutter/lib/desktop/pages/desktop_home_page.dart keeps upstream-update prompts
disabled for ProVdesk after the URI prefix is shared;
scripts/macos/build-provdesk.py declares both bundle URL schemes.
Other product names retain their original URI prefixes. No submodule revision,
remote session protocol, server address, key, or WebSocket policy changes.

## Windows UI customization (2026-11-05)

The connection-state display and accepted URI schemes described here are
superseded by the configured-server and ProVdesk-only sections below.

ProVdesk shows only the left home panel, expanded to fill the window, including
its connection status. Both incoming and outgoing connections remain enabled;
outgoing sessions can still be launched through rustdesk://, provdesk:// and
the existing command-line options. Settings remain accessible.

On Windows, an uninstalled main-window launch opens the installation page
instead of the home page, regardless of the executable name. The installer
hides Run without install. These are Flutter UI changes only; no Rust mode,
transport, service, installer engine or command-line behavior is changed.
The existing single-EXE packer still bundles the installer payload.

Regression surface: flutter/lib/main.dart selects the installer before starting
the normal main UI when ProVdesk is not installed; desktop_home_page.dart hides
the right panel and retains status on the left; install_page.dart hides the
portable-run action. Other application names keep their existing UI.

Build with the Windows script; its standalone output is
artifacts/ProVdesk/ProVdesk.exe. For a signed delivery, use the Windows CI
pipeline above and publish the matching sources with the binary.

## Configured-server review (2026-11-05)

ProVdesk hides the home connection-state row. Without an explicitly configured
ID server it neither selects the built-in public rendezvous servers nor reuses
cached rendezvous addresses; a configured custom server is used normally. The
implicit public API fallback is also disabled. Incoming and outgoing modes are
unchanged, including explicitly supplied server addresses in connection links.
The project is presented as ProVdesk by WanPulse SAS. The Windows publisher and
EXE company metadata remain WanPulse, as in proVconnect. The signer
shown by Windows after signing depends on the signing certificate.

Regression surface: desktop_home_page.dart hides status for ProVdesk only; the
existing hbb_common config patch bypasses cached/public defaults for ProVdesk
only; src/common.rs bypasses its implicit public API URL for ProVdesk only; the
Windows build script and Runner.rc set publisher/company metadata. No submodule
commit revision, connection mode, configured endpoint or protocol changes are included.

## Windows installation directory (2026-11-06)

Fresh ProVdesk installations now default to the WanPulse subfolder beneath
the existing Program Files directory: C:\Program Files\WanPulse\ProVdesk
on 64-bit Windows. The existing ProgramFiles and 32-bit directory selection
remain in effect. A registered InstallLocation still takes precedence, so
existing installations and custom installation paths remain recognized.

Regression surface: src/platform/windows.rs adds the publisher folder only
when computing ProVdesk's default installation path. Registry-based path
lookup, service/configuration names and other application names are unchanged.

## ProVdesk-only launch protocol (2026-11-09)

The client uses provdesk:// exclusively. Windows installation no longer
registers rustdesk://; on upgrade it removes an old rustdesk:// registration
only if its command still points at this ProVdesk installation. A handler
owned by another application is preserved. Existing ProVdesk configuration,
service names, connection modes and installation directory are unchanged.

Regression surface: src/common.rs selects the product-specific URI prefix;
src/platform/windows.rs replaces shared-protocol registration with the existing
owned-registration cleanup; flutter/lib/common.dart accepts only the product
prefix and rejects other schemes for ProVdesk.

This build first produces an unpacked payload for signing. Sign its EXE and DLLs
before packaging, then sign the final self-extracting installer. Do not rebuild
the client after signing the payload, because that would replace signed files.

## Windows remote printing

Remote printing is not available. The Windows packages omit the printer adapter
and RustDesk printer driver; both sending and receiving remote print jobs are
disabled. Installation and updates retain removal of an existing ProVdesk printer
queue, but never install or reinstall it. Existing driver removal uses Windows
printer APIs and does not require shipping the old driver DLLs.
