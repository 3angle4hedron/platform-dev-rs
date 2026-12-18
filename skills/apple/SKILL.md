---
name: platform-dev-apple
description: Develop for iOS and macOS with Xcode, simctl, SwiftUI, SPM, CocoaPods and codesign.
version: 0.1.0
author: platform-dev-rs contributors
license: MIT
platforms: [macos, linux]
metadata:
  hermes:
    tags: [apple, ios, macos, xcode, simctl, swiftui, swift, codesign]
    related_skills: [platform-dev-android, platform-dev-linux, platform-dev-windows]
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
