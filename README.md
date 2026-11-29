# 🎃 Trollify Plugin

> First player trolling plugin for **[Pumpkin MC](https://github.com/Pumpkin-MC/Pumpkin)** built on **WASM Plugin API v0.2** (`wasm32-wasip3`, Async ABI).

---

## 🚀 Features
- ⚡ **Pure WebAssembly (WASM Preview 3)**: Fast, sandboxed and safe.
- 🪟 **Interactive GUI Menu**: 9 troll actions accessible via `/troll <player>`.
  - Sky Launch, Fake Creeper, Slap & Shake, Movement Freeze, Blind & Dizzy, Levitation, Spin 180°, Drop Item, Screamer.
- 🌐 **Multi-language Support (i18n)**: English (`en_us`) and Russian (`ru_ru`) included out of the box with per-player language settings (`/trollify lang`).
- 🛡️ **Granular Permissions**: Based on Pumpkin's namespaced permission nodes.

<p align="center">
  <img src="assets/preview.webp" alt="Trollify Demo" width="750" /><br>
  <sub><em>(Demo recorded on v0.1.0)</em></sub>
</p>

---

## 📦 Quick Installation
1. Go to **[Releases](../../releases)** and download the latest `trollify_plugin.wasm`.
2. Place the `.wasm` file into your server's `plugins/` directory.
3. Grant sandbox permissions in `pumpkin.toml` (see below).
4. Start / restart your Pumpkin server.

---

## ⚙️ Requirements & Permissions
The plugin runs inside the Pumpkin WASM sandbox. To allow saving player configs and reading custom translations, grant file access in your server's `pumpkin.toml`:

```toml
[plugins.Trollify]
permissions = ["fs.read.data", "fs.write.data"]
```
*(Note: The server must be built with the `plugin-v0_2` feature).*

---

## 🎮 Commands & Permissions

| Command | Permission | Description |
|---|---|---|
| `/troll <player>` | `Trollify:use` | Open the trolling GUI for an online player |
| `/trollify [about]` | `Trollify:about` | Display plugin info and version |
| `/trollify help` | `Trollify:about` | Show command help |
| `/trollify lang <code\|auto\|reset>` | `Trollify:about` | Change your personal language |
| `/trollify defaultlang <code>` | `Trollify:admin` | Set global default language (Admin) |
| `/trollify checkupdate` | `Trollify:admin` | Check for updates (Admin) |

---

## 🌐 Custom Translations (i18n)
All language files are located in the `lang/` directory in the plugin root:
```text
lang/
├── en_us.json
└── ru_ru.json
```
- To create your own translation, create a new `<locale_code>.json` inside `lang/` following the existing format.
- Players can switch their personal language at any time with `/trollify lang <code>`.

---

## 🛠️ Building from Source

```bash
# Add WASI Preview 3 target
rustup target add wasm32-wasip3

# Build optimized WebAssembly component
cargo build --release
```
The compiled artifact will be located at:
`target/wasm32-wasip3/release/trollify_plugin.wasm`

---

## 🤝 Contributing & Feedback

Contributions, translations, and suggestions are always welcome!

- 🐛 **Found a bug?** Open an [Issue](../../issues).
- 🎭 **Want to add a new troll action or feature?** Submit a [Pull Request](../../pulls).
- 🌐 **Missing your language?** Add a `<locale>.json` into the `lang/` directory and send a PR!

---

## 📄 License
This project is licensed under the [MIT License](LICENSE).
