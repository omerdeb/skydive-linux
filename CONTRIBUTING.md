# Contributing to Skydive Linux

Thank you for contributing to Skydive Linux. All pull requests target the `main` branch.

## Before You Contribute (Star Requirement)

Before claiming an issue or opening a pull request, please **star this repository** on GitHub.

1. **Star the repository** using the ⭐ **Star** button at the top right.
2. **Claim an issue:** Comment `/claim` (with a short note on your plan) on an unassigned issue. The bot checks stargazers before acknowledging your claim.
3. **Open your PR:** External pull requests are automatically checked by [`.github/workflows/star-check.yml`](.github/workflows/star-check.yml) (`star-check`). Unstarred external PRs are automatically labeled `needs-star` and temporarily closed. As soon as you star the repository, the PR is **reopened automatically within seconds** and `star-check` turns green (you can also comment `/check-star` on the PR to re-verify immediately).

## Pick a Task by Skill

| Area | Good for | Open Issues |
| --- | --- | --- |
| **Rust core, CLI & tests** | Instant local commands, parsing, config, audio ducking, redaction, unit tests | [`area:core`](https://github.com/omerdeb/skydive-linux/issues?q=is%3Aissue+is%3Aopen+label%3Aarea%3Acore) · [`area:voice`](https://github.com/omerdeb/skydive-linux/issues?q=is%3Aissue+is%3Aopen+label%3Aarea%3Avoice) · [`area:tests`](https://github.com/omerdeb/skydive-linux/issues?q=is%3Aissue+is%3Aopen+label%3Aarea%3Atests) |
| **Desktop / Wayland testing** | Testing real sessions on Hyprland, COSMIC, Budgie, LXQt, or keymap/input edge cases | [`area:desktop`](https://github.com/omerdeb/skydive-linux/issues?q=is%3Aissue+is%3Aopen+label%3Aarea%3Adesktop) · [`accessibility`](https://github.com/omerdeb/skydive-linux/issues?q=is%3Aissue+is%3Aopen+label%3Aaccessibility) |
| **Packaging, Nix, systemd & ARM64** | CI workflows, Nix flake, systemd unit, distros, and ARM64 builds | [`area:ci`](https://github.com/omerdeb/skydive-linux/issues?q=is%3Aissue+is%3Aopen+label%3Aarea%3Aci) |
| **Docs, MCP & translations** | MCP tooling, guides, contributor ergonomics, and localized READMEs | [`area:docs`](https://github.com/omerdeb/skydive-linux/issues?q=is%3Aissue+is%3Aopen+label%3Aarea%3Adocs) · [`area:mcp`](https://github.com/omerdeb/skydive-linux/issues?q=is%3Aissue+is%3Aopen+label%3Aarea%3Amcp) |

New here? Start with [`good first issue`](https://github.com/omerdeb/skydive-linux/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22) or [`help wanted`](https://github.com/omerdeb/skydive-linux/issues?q=is%3Aissue+is%3Aopen+label%3A%22help+wanted%22).

## Your First PR in 5 Minutes (Headless `cargo test` — No KDE/GPU Needed)

Most [`good first issue`](https://github.com/omerdeb/skydive-linux/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22) tasks test or improve pure Rust logic (command parsing, key mapping, audio ducking heuristics, secret redaction, MCP JSON-RPC, config handling, or packaging/docs) and run **100% headless** — you do **not** need KDE Plasma, a Wayland compositor, X11, a Vulkan GPU, or the 550 MB speech model.

### Option A: 1-Click GitHub Codespaces (Zero Local Setup)

[![Open in GitHub Codespaces](https://github.com/codespaces/badge.svg)](https://codespaces.new/omerdeb/skydive-linux)

This uses [`.devcontainer/devcontainer.json`](.devcontainer/devcontainer.json) (`rust:trixie`) to install all headless build dependencies and run `./tools/setup-voice --libs-only` automatically. Once the container finishes starting, run:

```sh
cargo test --locked
```

### Option B: Local Headless Setup (No 550 MB Model Download)

Debian/Ubuntu example (see [`.github/workflows/test.yml`](.github/workflows/test.yml) for the exact CI dependencies):

```sh
sudo apt install build-essential cmake ninja-build pkg-config git curl glslc glslang-tools \
  libvulkan-dev libgtk-3-dev libwebkit2gtk-4.1-dev libatspi2.0-dev \
  libxkbcommon0 libgtk-layer-shell0 libwayland-dev desktop-file-utils
./tools/setup-voice --libs-only
cargo test --locked
```

`build.rs` links against the static `whisper.cpp` libraries built into `build/whisper/`. Passing `--libs-only` skips downloading the 550 MB `.runtime/ggml-large-v3-turbo-q5_0.bin` model, and existing libraries are reused unless you pass `--force`.

Run tests for a single module with:

```sh
cargo test --bin skydive-linux hearing::tests
```

When you are ready, open a focused PR targeting `main` and include `Fixes #<number>` in the description.

### Running the Graphical AT-SPI Integration Test (Optional)

The integration test in `tests/desktop.rs` is marked `#[ignore]` and runs in an isolated `Xvfb` + `dbus-run-session` environment in CI:

```sh
env GDK_BACKEND=x11 XDG_SESSION_TYPE=x11 SKYDIVE_ISOLATED=1 \
  xvfb-run -a dbus-run-session -- cargo test --locked --release --test desktop -- --ignored
```

## Repository Architecture

Skydive Linux is a native Rust binary crate (`Cargo.toml` / `src/main.rs`) paired with lightweight WebKitGTK UI pages (`ui/`) and shell packaging scripts (`tools/`):

- **Core assistant & CLI (`src/`):**
  - `src/main.rs`: Entry point and CLI flags (`--mcp`, `--doctor`, `--plan`, `--wav`, `--demo`, `--settings`, `--version`).
  - `src/agent.rs`: Observe → act → observe loop, per-category approval rules, pace, and persistent instructions.
  - `src/fast.rs` & `src/commands.rs`: Instant local command planner (apps, sites, search, media, window management, arithmetic) that executes without calling an LLM.
  - `src/config.rs` & `src/secrets.rs`: TOML config loading/saving, provider presets, model capability detection, and Secret Service keyring access.
  - `src/decide.rs`: Optional second look at a step by a decision model (System One API); it can only add questions.
  - `src/redact.rs`: Redacts API keys, Bearer tokens, and URL credentials from logs/errors.
  - `src/llm.rs`, `src/chatgpt.rs`, `src/outside.rs`: OpenAI/Anthropic/OpenRouter/Google/Ollama clients, ChatGPT plan auth, and external ACP/MCP plan runners (Claude Code, Copilot, OpenCode, etc.).
  - `src/access.rs`, `src/at.rs`, `src/person.rs`, `src/theme.rs`: AT-SPI accessibility clicks/text entry, human input pause detection (`/dev/input`), and freedesktop portal theme watching.
  - `src/ui.rs`, `src/shell.rs`, `src/overlay.rs`, `src/tray.rs`: GTK layer-shell positioning, KWin background blur, pointer/highlight overlay, tray icon, and WebKitGTK bridge (`ui/`).
- **Desktop backends (`src/desktop/`):**
  - `src/desktop/mod.rs`: `DesktopController` facade selecting KWin, `plain` (X11 or wlroots), or the portal (GNOME).
  - `src/desktop/kwin.rs`, `src/desktop/kwin.js`, `src/desktop/wayland.rs`, `src/desktop/plain.rs`, `src/desktop/x11.rs`, `src/desktop/wlr.rs`, `src/desktop/hand.rs`, `src/desktop/clipboard.rs`: Compositor screenshot and input backends.
  - `src/desktop/keys.rs`, `src/desktop/keymap.rs`, `src/desktop/shortcuts.rs`: Evdev keycodes, X11 keysyms, xkbcommon layout stroke lookup, and Qt/KGlobalAccel shortcut parsing.
- **Voice & audio (`src/voice.rs`, `src/hearing.rs`, `src/tts.rs`, `src/sound.rs`):**
  - `src/voice.rs` & `src/ffi.rs`: Local `whisper.cpp` Vulkan/CPU FFI, 80 Hz high-pass filter, silence trimming, PCM normalization, and WAV encoding/decoding.
  - `src/hearing.rs`: Fuzzy wake-word matching (`after_name`), spoken stop/confirm/cancel recognition (`said`), and Whisper hallucination filtering (`is_noise`).
  - `src/sound.rs`: Speaker-aware audio ducking via `pactl` JSON (ignores headsets, muted/suspended sinks, and dummy speech-dispatcher streams).
  - `src/tts.rs`: Non-blocking Piper ONNX / `spd-say` speech output.
- **MCP server (`src/mcp.rs`):**
  - Minimal stdio JSON-RPC 2.0 server (`skydive-linux --mcp`) exposing `observe_screen`, `desktop_act`, `task_status`, and `stop_task`.
- **Tests, tools & docs:**
  - `tests/desktop.rs`: Isolated Xvfb/AT-SPI integration fixture.
  - `tests/session KIND COMMAND`: A private desktop (Xfce's, MATE's, Cinnamon's, i3, Sway, KWin, GNOME in a container…) to run a command in. `tests/every-desktop` uses the hands and eyes there, `tests/states` what the cloud and the arrow show, `tests/whole-program` the whole program with a played model:

    ```sh
    tests/session xfwm4 tests/every-desktop "$PWD/target/debug/skydive-linux" x11
    tests/session xfwm4 tests/whole-program "$PWD/target/debug/skydive-linux"
    ```
  - `tools/`: Voice setup (`setup-voice`, supporting `--libs-only` and `--force`), user install (`install-user`), packaging (`build-deb`, `build-rpm`, `build-tar`, all of them with `build-all` in the container of `packaging/build.Dockerfile`), and asset generators.
  - `docs/`: Documentation, localized README (`docs/TR.md`), and demo media.

## Pull Request Standards

- **Star requirement:** External pull requests must come from an account that has starred this repository ([`.github/workflows/star-check.yml`](.github/workflows/star-check.yml)). Unstarred PRs are labeled `needs-star` and temporarily closed until you star the repo (reopened automatically, or via `/check-star`).
- **Target branch:** Open all pull requests against `main`.
- **Single focused topic:** Keep each PR scoped to one bug fix, test suite, feature, or documentation improvement.
- **Tests required:** Add or update headless unit tests in `src/` for behavioral changes and confirm `cargo test --locked` passes.
- **Commit style:** Use clear conventional prefixes (`fix:`, `feat:`, `test:`, `docs:`, `chore:`) and reference the issue (`Fixes #123`).
- **Privacy & security:** Never include personal paths, tokens, or screenshots with credentials. Do not disclose security vulnerabilities in public issues or PRs — follow [`SECURITY.md`](SECURITY.md).
