---
name: platform-dev-apple
description: Develop for iOS and macOS with Xcode, simctl, osxcross and QEMU macOS VMs.
version: 0.3.0
author: platform-dev-rs contributors
license: MIT
platforms: [macos, linux]
metadata:
  lobotomy:
    tags: [apple, ios, macos, xcode, simctl, swiftui, swift, codesign]
    related_skills: [platform-dev-android, platform-dev-linux, platform-dev-windows, platform-dev-all-hardware-release]
prerequisites:
  commands: [platform-dev]
---

# Apple Dev (iOS, macOS, Swift)

`platform-dev apple ...` checks for Xcode, drives the iOS Simulator through `xcrun simctl`, and
scaffolds SwiftUI/C projects. **Xcode, `xcodebuild`, `codesign` and the iOS Simulator only run on
macOS.** On Linux the CLI says so and exits 3 — it never pretends a simulator exists. Scaffolding
writes source files on any host; build them on a Mac or a macOS CI runner (`macos-latest`).

## Host check

```sh
platform-dev apple check          # host, xcode-select, xcodebuild, xcrun, simctl, swift, codesign
platform-dev apple check --json
platform-dev apple sim list       # Linux: exit 3 + "requires a macOS host with Xcode"
platform-dev apple sim list --json  # Linux: {"available": false, "host": "linux", "reason": ...}
```

## Simulator workflow (macOS)

```sh
platform-dev apple sim list --available
platform-dev apple sim boot "iPhone 15" --wait --open   # xcrun simctl boot <udid>; bootstatus -b; open -a Simulator
platform-dev apple sim screenshot /tmp/sim.png           # xcrun simctl io booted screenshot /tmp/sim.png
platform-dev apple sim install build/Build/Products/Debug-iphonesimulator/App.app --udid <udid>
platform-dev apple sim launch com.example.app --udid <udid>
platform-dev apple sim shutdown --udid <udid>            # omit --udid to shut down all
```

Raw equivalents, when scripting without the CLI:

```sh
xcrun simctl list devices available
xcrun simctl boot "<udid>"
xcrun simctl bootstatus "<udid>" -b
open -a Simulator
xcrun simctl io booted screenshot shot.png
xcrun simctl install booted App.app
xcrun simctl launch booted com.example.app
xcrun simctl shutdown all
```

## Building

```sh
# Xcode project
xcodebuild -project App.xcodeproj -scheme App -sdk iphonesimulator \
  -destination 'platform=iOS Simulator,name=iPhone 15' build
xcodebuild -project App.xcodeproj -scheme App -configuration Release archive

# Swift Package Manager
swift build && swift test
swift build -c release

# CocoaPods: open the .xcworkspace after installing pods, never the .xcodeproj
pod install
xcodebuild -workspace App.xcworkspace -scheme App -sdk iphonesimulator build
```

## Scaffolding (works on Linux)

```sh
platform-dev apple scaffold ios-swiftui MyApp --out ~/src/MyApp
platform-dev apple scaffold macos-swiftui MyApp --out ~/src/MyApp
platform-dev apple scaffold swift-cli mytool --out ~/src/mytool
platform-dev apple scaffold c mytool --out ~/src/mytool
```

- `ios-swiftui` writes `Package.swift` (`.iOS(.v17)`), SwiftUI `App.swift`/`ContentView.swift`
  under `Sources/<Name>Core/`, a `project.yml` for XcodeGen (bundle id `com.example.<name>`) and a
  `README.md`. On a Mac: `brew install xcodegen && xcodegen generate && xcodebuild -project
  <Name>.xcodeproj -scheme <Name> -destination 'platform=iOS Simulator,name=iPhone 15' build`.
- `macos-swiftui` and `swift-cli` write a SwiftPM executable package (`.macOS(.v13)`); `swift run`
  on macOS launches it. `c` writes `main.c` + `Makefile`.
- Existing files are never overwritten: a second scaffold into the same directory fails.

## macOS VM orchestrator (QEMU/KVM, honest)

`platform-dev apple vm` prepares a QEMU x86_64 macOS boot (q35 + KVM + Penryn CPU + Apple SMC +
OVMF + OpenCore) around files **you supply**. It downloads nothing (Apple's licence only allows
macOS virtualization on Apple-branded hardware, and macOS images are not redistributable) and
refuses to boot when OpenCore, OVMF, the OSK string or KVM is missing.

```sh
platform-dev apple vm create --name macos --image ~/apple/BaseSystem.img \
  --opencore ~/opencore/OpenCore.qcow2 --mem 8G --cpus 4 --disk 64G
platform-dev apple vm list [--json]
platform-dev apple vm run --name macos --install --osk "$PLATFORM_DEV_OSK" --dry-run
platform-dev apple vm run --name macos --osk "$PLATFORM_DEV_OSK" --headless
platform-dev apple vm screenshot --name macos --out mac.png
platform-dev apple vm stop --name macos [--force]
```

- You provide: an Apple recovery/installer image (for example a BaseSystem image converted to
  raw/qcow2), an OpenCore boot image (qcow2, as built by docker-osx / osx-KVM), and Apple's SMC
  OSK string (`--osk` or `$PLATFORM_DEV_OSK`, taken from your own Apple hardware/docker-osx).
  OVMF is auto-detected in `/usr/share/OVMF` (`ovmf` package) and the vars template is copied
  per VM; override with `--ovmf-code`/`--ovmf-vars` at create.
- `run` argv: `-machine q35 -accel kvm -cpu Penryn,kvm=on,vendor=GenuineIntel,+invtsc,vmware-cpuid-freq=on`,
  `-device isa-applesmc,osk=...`, OVMF pflash drives, OpenCore on `ide.0`, qcow2 target disk,
  optional `--install` image on `ide.2`, virtio NIC, USB tablet/keyboard, VNC headless display and
  a QMP socket. macOS under TCG is not practical, so a real run requires `/dev/kvm`.
- `screenshot`/`stop` use the same QMP client as the Windows VM (screendump PNG, system_powerdown
  then SIGTERM/SIGKILL). Metadata lives in `~/vms/macos/<name>/` (`PLATFORM_DEV_MACOS_VM_DIR`
  overrides the root).
- This is an unsupported-on-Linux orchestrator for x86_64 macOS; `apple sim` remains macOS-only
  and exits 3 on Linux.

## Cross-compiling for macOS with osxcross

`platform-dev apple cross` drives `cargo build --target <triple>` with osxcross's clang wrappers
when an osxcross tree and an Apple SDK are already present. It does not build or download osxcross
or Apple SDKs.

```sh
platform-dev apple cross --dir . --release --dry-run
platform-dev apple cross --dir . --release --osxcross ~/osxcross \
  --sdk ~/osxcross/SDK/MacOSX14.0.sdk
rustup target add x86_64-apple-darwin        # or aarch64-apple-darwin
```

- Probe order for osxcross: `--osxcross DIR`, `$OSXCROSS_ROOT`, `$OSXCROSS`, `~/osxcross` (needs
  `bin/` and `SDK/`); SDK: `--sdk DIR` or newest `MacOSX*.sdk` under `<osxcross>/SDK`.
- Env it sets: `PATH=<osxcross>/bin:...`, `OSXCROSS_ROOT`, `SDKROOT`,
  `CC_<triple_with_underscores>` / `CXX_<triple_with_underscores>` (`o64-clang`/`o64-clang++` for
  x86_64, `oa64-clang`/`oa64-clang++` for arm64) and
  `CARGO_TARGET_<TRIPLE_UPPER>_LINKER`.
- Missing osxcross exits 1 with the clone/build steps (you supply the Apple SDK from Xcode).

## Signing and distribution

```sh
security find-identity -v -p codesigning          # list signing identities
codesign --verify --deep --strict --verbose=2 App.app
codesign --force --deep --sign - App.app          # ad-hoc (local testing)
codesign --force --deep --options runtime --sign "Developer ID Application: ..." App.app
xcrun notarytool submit App.zip --keychain-profile <profile> --wait
```

For iOS devices an Apple Developer team and provisioning profile are required; the simulator needs
none. `codesign` is macOS-only.

## Pitfalls

- **Linux cannot run Xcode or the iOS Simulator.** There is no cross-toolchain for iOS on Linux;
  QEMU cannot legally or practically emulate macOS/iOS on non-Apple hardware (Apple's licence
  restricts macOS virtualization to Apple hardware, and there is no GPU/accelerometer stack).
  Use a real Mac, a Mac in the cloud, or a macOS CI runner for builds, simulator runs and signing.
  `apple vm` only orchestrates x86_64 macOS on QEMU/KVM with your own Apple image/OpenCore/OSK;
  it is not an iOS simulator and does not change that licence.
- **`simctl boot` errors when the device is already booted** ("Unable to boot device in current
  state: Booted"); shut it down first or ignore that specific error.
- **Headless CI**: boot with `xcrun simctl boot <udid>` and wait with `bootstatus -b`; skip
  `open -a Simulator` (no window server on headless runners).
- **CocoaPods vs SPM**: after `pod install`, always build/open the `.xcworkspace`; opening the
  `.xcodeproj` loses the pods.
- **Xcode command line tools alone are not enough for simulators**: install full Xcode and run
  `sudo xcode-select -s /Applications/Xcode.app`, accept the licence (`sudo xcodebuild -license accept`).
- **`simctl` needs a simulator runtime**: Xcode > Settings > Platforms, or `xcodebuild -downloadPlatform iOS`.
- **Info.plist**: for SwiftUI apps built with XcodeGen the scaffold sets
  `GENERATE_INFOPLIST_FILE: YES` and `INFOPLIST_KEY_UILaunchScreen_Generation: YES`; a missing
  launch screen key makes the app letterbox on modern iPhones.

## Verify

```sh
platform-dev apple check --json
xcrun simctl list devices available | head
xcrun simctl io booted screenshot /tmp/sim.png && file /tmp/sim.png
```

## Related

- `platform-dev skill print android` for the Android emulator and adb workflow.
- `platform-dev skill print windows` for Windows cross-builds and Wine.
