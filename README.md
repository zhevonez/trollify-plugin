# 🎃 Trollify Plugin

> First player trolling plugin for **[Pumpkin MC](https://github.com/Pumpkin-MC/Pumpkin)** built on **WASM Plugin API v0.2** (`wasm32-wasip3`, Async ABI).

> Works on official Pumpkin Nightly builds (post-#4877) from v0.5.0!

> Fully AI-generated (code, docs & architecture).

---

## 🚀 Features
- ⚡ **Pure WebAssembly (WASM Preview 3)**: Fast, sandboxed and safe.
- 🪟 **Interactive GUI Menu (`/troll <player>`)**: Live target info card (HP, ping, world, gamemode, coordinates), quick language switcher, Cleanse button, and **28 troll actions**.
- ⌨️ **CLI Execution**: Run any troll directly from chat or server console via `/troll <player> <action>`.
- 📊 **Persistent Statistics**: Tracks trolling counts per target, admin, and action (`/trollify top`).
- 🌐 **Multi-language Support (i18n)**: 5 languages included out of the box (`en_us`, `ru_ru`, `de_de`, `es_es`, `zh_cn`) with automatic client locale detection (`auto`) and per-player overrides (`/trollify lang`).
- 🛡️ **Granular Permissions & Protection**: Namespaced permission nodes.

<p align="center">
  <img src="assets/preview040.webp" alt="Trollify Demo" width="750" /><br>
  <sub><em>(Demo recorded on v0.4.0)</em></sub>
</p>

---

## 📦 Quick Installation
1. Go to **[Releases](../../releases)** and download the latest `Trollify-*.wasm`.
2. Place the `.wasm` file into your server's `plugins/` directory.
3. Grant sandbox permissions using **either** method below:

   ### Method A: Interactive Prompt *(Recommended)*
   Just start your server. On the first run, Pumpkin will ask you in the console:
   ```text
   Plugin "Trollify" (0.4.0) requests the following permissions:
     - fs.read.data: Allows the plugin to read files within its own data folder.
     - fs.write.data: Allows the plugin to write (and read) files within its own data folder.
     - http.outbound: Allows the plugin to make outbound HTTP requests (through `wasi:http`)

   Do you want to allow these permissions and load the plugin? [y/N]: y
   ```
   Type **`y`** and press **Enter**. Pumpkin will remember your decision.

   ### Method B: Pre-configure `pumpkin.toml` *(For Docker / Headless servers)*
   If you don't have interactive console input, add this to your `pumpkin.toml` before starting:
   ```toml
   [plugins.overrides.Trollify]
   allowed_permissions = ["fs.read.data", "fs.write.data", "http.outbound"]
   ```
4. Start / restart your Pumpkin server.

---

## ⚙️ Requirements & Permissions
The plugin runs inside the Pumpkin WASM sandbox. To allow saving player configs and reading custom translations, grant file access in your server's `pumpkin.toml`:

```toml
[plugins.overrides.Trollify]
allowed_permissions = ["fs.read.data", "fs.write.data"]
```
*(Note: The server must be built with the `plugin-v0_2` feature - [check this out](https://github.com/zhevonez/Pumpkin-plugin-v0_2)).*

---

## 🎮 Commands & Permissions

### Commands
| Command | Permission | Description |
|---|---|---|
| `/troll <player>` | `Trollify:use` | Open the trolling GUI for an online player |
| `/troll <player> <action>` | `Trollify:use` | Execute a specific troll action directly (supports console) |
| `/trollify [about]` | `Trollify:about` | Display plugin info and version |
| `/trollify help` | `Trollify:about` | Show command help |
| `/trollify top` | `Trollify:about` | View trolling statistics & leaderboard |
| `/trollify lang [code\|auto\|reset]` | `Trollify:about` | View or change your personal language |
| `/trollify defaultlang <code\|auto>` | `Trollify:admin` | Set global default language (Admin) |
| `/trollify checkupdate` | `Trollify:admin` | Check for plugin updates on GitHub (Admin) |

### Permission Nodes
| Node | Default | Description |
|---|---|---|
| `Trollify:about` | `Allow` | Info, help, stats, and personal language settings |
| `Trollify:use` | `OP (Level 2)` | Access `/troll` command and GUI |
| `Trollify:admin` | `OP (Level 3)` | Admin commands (`defaultlang`, `checkupdate`), includes `use` & `about`, bypasses `exempt` |
| `Trollify:exempt` | `OP (Level 4)` | Protects a player from being trolled by non-admins |

---

## 🌐 Custom Translations (i18n)
Built-in translations are embedded in the plugin binary and extracted on first startup into `<data_folder>/lang/`:
```text
lang/
├── de_de.json
├── en_us.json
├── es_es.json
├── ru_ru.json
└── zh_cn.json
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

> [!WARNING]
> **This project is entirely AI-generated.**
>
> All of the source code, architecture, documentation, and other project components were generated by artificial intelligence (AI).

---

## 📄 License
This project is licensed under the [MIT License](LICENSE).
