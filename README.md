<img src="assets/skydive-linux.svg" width="72" alt="">

# Skydive Linux

Tell your Linux desktop what to do, by voice or by typing. Skydive sees the screen, clicks, types and answers, and it stops the moment you touch the mouse.

Written in Rust. Made for KDE Plasma on Wayland. [Türkçe](docs/TR.md)

![The bar](docs/bar.png)

## What it does

- **One shortcut.** Tap `Ctrl+Alt+Space` for the bar, hold it to speak and let go to send. While Skydive works, the same key stops it.
- **Simple things at once.** Opening an app or a site, searching, media keys, volume, windows and sums need no model and no key.
- **The rest with the model you choose.** OpenRouter, OpenAI, Anthropic, Google, Ollama or any compatible address. It gets the screen and the names and places of the buttons on it.
- **Your voice stays here.** Whisper large-v3-turbo runs on the GPU through Vulkan. It is loaded when you speak and let go after five idle minutes.
- **You are in charge.** It asks before it deletes, sends, pays or runs a command. Touching the mouse, the keyboard or `Esc` stops it.
- **Three ways of working.** Do it, show me where to press, or only say what you would do.
- **MCP.** `skydive-linux --mcp` gives the same eyes and hands to other AI tools.

| Asking first | Showing where to press |
| --- | --- |
| ![A question before a risky step](docs/confirmation.png) | ![A frame around the place to press](docs/guide.png) |

![Settings](docs/settings.png)

## Install

On Debian 13 or newer, with the package that `./tools/build-deb` makes:

```sh
sudo apt install ./dist/skydive-linux_0.4.0_amd64.deb
```

Start **Skydive Linux** from the menu. The first time it opens Settings, where you either choose **Continue with ChatGPT** and use the plan you already pay for, without a key, or paste the key of another provider. Both are kept in the keyring of the system.

### With a plan you already have

| Plan | What to install | How to sign in |
| --- | --- | --- |
| ChatGPT Plus, Pro | nothing | the button in Settings |
| Claude Pro, Max | [Claude Code](https://code.claude.com/docs) | `claude auth login` |
| GitHub Copilot | [Copilot CLI](https://docs.github.com/copilot/how-tos/copilot-cli) | `copilot login` |
| Kimi | [Kimi Code](https://www.kimi.com/code) | `kimi login` |
| SuperGrok | Grok CLI | `grok login` |
| Mistral Le Chat | Mistral Vibe | `vibe` |
| Qwen | Qwen Code | `qwen` |
| GLM Coding Plan, MiniMax and others | [OpenCode](https://opencode.ai) | `opencode auth login` |

Apart from ChatGPT, Skydive runs the program of who sells the plan, with your own sign-in, and gives it the screen, the mouse and the keyboard. Any other program that speaks the [Agent Client Protocol](https://agentclientprotocol.com) works too: choose **Another program** and write its command. Tried so far: Claude Code and OpenCode. The others are written from their documentation.

Google AI Pro and Ultra are not in the list: Google does not allow their use from other apps. Gemini works with an API key. Whether your plan covers this kind of use is between you and who sells it, and their terms change.

For Skydive to notice your mouse and keyboard, your user must be able to read `/dev/input` (`sudo usermod -aG input $USER`, then sign in again). Any program you run can then read them too. Without it, `Esc` and the shortcut still stop it.

## Build

```sh
sudo apt install build-essential cmake ninja-build git curl glslc libvulkan-dev libgtk-3-dev libwebkit2gtk-4.1-dev libatspi2.0-dev desktop-file-utils
./tools/setup-voice    # whisper.cpp and the speech model, about 550 MB
cargo test --release
cargo build --release
./tools/install-user   # or ./tools/build-deb
```

## How it works

| | |
| --- | --- |
| `src/ui.rs` | The state of the bar, the pill, the answer and Settings. The pages in `ui/` only draw it. |
| `src/agent.rs` | The loop: look, act, look again. Also what is asked first. |
| `src/fast.rs` | What is certain enough to do without a model. |
| `src/chatgpt.rs` | Sign in with ChatGPT, and the requests that go to the plan. |
| `src/outside.rs` | Runs the program of a plan, and gives it the tools over MCP. |
| `src/desktop/` | The hands and the eyes: KWin on Plasma, the desktop portals or X11 elsewhere. |
| `src/access.rs` | The names and places of the buttons, through AT-SPI. |
| `src/voice.rs` | The microphone and Whisper. |
| `src/person.rs` | Notices the person. It learns that a key was pressed, never which one, apart from `Esc`. |

On Plasma, Skydive needs no permission window: KWin grants the input and screenshot interfaces to the program named in the installed desktop file.

## Privacy

What you ask and a picture of the screen go to your provider, only when you ask for something the computer cannot do by itself. Password fields that a program marks as such are blacked out, and Skydive does not type in them. The conversation is kept in memory only. See [SECURITY.md](SECURITY.md).

## State

Tested on Debian 13 with KDE Plasma 6.3 on Wayland. The portal and X11 paths for other desktops are there but have seen much less use.

## Credits

The look of the bar, the pill and the settings, the way of working with KWin and the pointer pictures come from [Versailles](https://github.com/graseeel/Versailles). Everything else that is not ours is in [NOTICE](NOTICE). Independent project, not affiliated with OpenAI or Skydive. [Apache-2.0](LICENSE)
