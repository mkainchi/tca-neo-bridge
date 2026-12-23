# Contributing

Thanks for helping. The project has two release lines:

| Line | Branch | For |
| --- | --- | --- |
| **TCA-NEO bridge** (stable) | `main` | TCA Sidestick Airbus + TCA Quadrant Eng 1&2. Tested on that hardware. |
| **Any-TM-HOTAS experimental bridge** | `release/any-tm-hotas-experimental-bridge` | Any other Thrustmaster HOTAS. Untested by the maintainer, who owns only the TCA Airbus pair. |

## Ways to help

- **Test reports (most wanted).** If you own a T.16000M, TWCS, Warthog, T.Flight Hotas, TCA Boeing or another Thrustmaster controller, follow the [guide for players](https://github.com/mkainchi/tca-neo-bridge/blob/release/any-tm-hotas-experimental-bridge/docs/EXPERIMENTAL-ANY-HOTAS.md) and open a [HOTAS test report](https://github.com/mkainchi/tca-neo-bridge/issues/new?template=hotas-test-report.yml) with the output of `neo-daemon.exe --probe`.
- **Default mappings.** If you found settings that work well for your model (axis sources, inversions, button mapping), attach your `config.json` (in `%LOCALAPPDATA%\any-tm-hotas-bridge`) to your report, or propose it as a pull request.
- **Code.** Fix bugs, add support for a device the generic path misreads, or improve the configuration app.
- **Diagrams.** Draw an SVG of your controller with numbered callouts, like `config-app/assets/device/sidestick-right.svg`. Draw it yourself and never copy vendor artwork.

## Development setup

Follow [docs/BUILDING.md](docs/BUILDING.md) (Rust stable and nightly, cargo-llvm-cov, Node.js, and the WDK for the driver). Before every pull request, run from the repository root:

```powershell
./scripts/check.ps1
```

It runs clippy with warnings as errors and enforces **100% coverage**: Rust lines, functions and regions (stable), and Rust branches (nightly). A pull request that lowers coverage, adds coverage exclusions or relaxes a threshold won’t be merged. Code that talks to Windows goes through the function-pointer tables in `daemon/src` (`HidApi`, `DeviceApi`, …) so tests can replace it with the fakes in `daemon/tests/common/mod.rs`.

## Where pull requests go

- **Stable fixes** (TCA behaviour, driver, HidHide, tray, security) → `main`. They are cherry-picked into the experimental branch.
- **HOTAS support** (new devices, the generic HID path, per-model defaults, the multi-device page) → `release/any-tm-hotas-experimental-bridge`.
- **New models** → the experimental branch too. Add an entry in `daemon/src/models.rs`, which exists only on that branch (product id, stable model id, display name), a test built from the reporter’s `--probe` data (layout and a decoded sample), and a row in the players’ guide. Only add a product id seen in a probe report or a public device list.

## Rules the code keeps

- Never log, display or send device instance paths or serial numbers. `--probe` output and logs must stay free of them.
- No proprietary source code (including decompiled or leaked code), and no vendor software, firmware, SDK or artwork, in the repository or in builds. Use trademarks only to name the hardware.
- Nothing leaves the PC. Don’t add telemetry or any network access beyond the loopback address, which the configuration API and head tracking use.
- Never publish AI session links or assistant attribution in pull requests, issues, comments or commit messages. Session links are sensitive. Coding agents follow [AGENTS.md](AGENTS.md).
- Commit messages follow [Conventional Commits](https://www.conventionalcommits.org/) (`feat(hid): …`, `fix(tray): …`, `docs: …`).
- Keep player-facing text plain and short. Say what to do, not why the code does it.

By contributing you agree that your work is published under the project’s [MIT licence](LICENSE).
