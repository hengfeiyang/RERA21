# RERA21 for Apple Silicon

This fork packages the native RA2 skirmish client for macOS arm64. It includes a mouse capture toggle, paced initial speed 4, a new application icon and [vehicle pathfinding changes](../../docs/vehicle-routes.md).

## Install

Open `RERA21-arm64.dmg` and drag `RERA21.app` to Applications. Eject the disk image and open the application from Applications. The build uses an ad hoc signature and has no Apple notarization. macOS may block a downloaded copy. Building from the reviewed source is an option.

Game files are separate from the MIT-licensed engine. Use files you own or have permission to use. If the launcher cannot find valid data, it offers two choices. Hold Option at launch to open this dialog again.

1. **Choose Folder or File** accepts a folder, any MIX file inside it, or a ZIP. Keep `ra2.mix`, `language.mix` and `multi.mix` in one folder. Local directories are used in place.
2. **Download from URL** accepts a trusted HTTPS link to a ZIP. The launcher never contacts a server automatically. The optional RA2WEB button opens the game's home page in your browser. There is no bundled game download URL.

ZIPs may be stored or deflated. Both the archive and the three extracted files together are limited to 1 GiB each. Only those three files are installed in a fresh folder under `~/Library/Application Support/RERA21/Packs`. The launcher checks their MIX indexes before remembering the folder. It never saves the URL or overwrites an existing pack.

An explicit `--assets DIR` takes priority. Otherwise the launcher checks `RERA21_ASSETS`, your saved folder, `~/Library/Application Support/RERA21/Assets`, then an `assets` directory next to the app. Offscreen runs never show dialogs or start downloads.

In a battle, push the pointer to a screen edge or corner to pan. Command-G toggles capture. Opening the Escape menu, holding Command or switching applications releases the pointer. Arrow keys and right-button dragging also work.

## Build

Run on an Apple Silicon Mac with Xcode Command Line Tools, Python 3 and Rust stable installed through rustup. From the repository root run

```sh
cargo +stable fetch --locked --target aarch64-apple-darwin
./tools/macos/package.sh
python3 tools/macos/tests/test_assets.py
(cd artifacts && shasum -a 256 -c RERA21-arm64.dmg.sha256)
```

The script creates `artifacts/RERA21.app` and `artifacts/RERA21-arm64.dmg`. It verifies the main architecture, dynamic dependencies, signature and disk image. The packaging step uses an explicit file list and needs no game data. `RedAlert2.png` is the master for this fork’s AI-generated rendition of the classic Red Alert 2 title. At 16 and 32 pixels, the icon uses the larger winged numeral from `RedAlert2-small.png`. This is an unofficial build.

## 中文说明

双击 DMG，将 RERA21 拖到「应用程序」。弹出镜像后从「应用程序」启动。此构建使用本地临时签名，未经 Apple 公证，其他 Mac 可能会拦截下载的应用。可按上面的命令从源码构建。

MIT 许可覆盖引擎代码，游戏资源由玩家另行提供。找不到有效资源时会出现两个选项。按住 Option 启动也可以重新选择。

1. **选择本地目录或文件**。可以选游戏目录、里面的任意 MIX 文件，或 ZIP 包。请将 `ra2.mix`、`language.mix` 和 `multi.mix` 放在同一目录。选择已有目录时直接读取原文件。
2. **从网上下载**。粘贴你有权使用的 HTTPS ZIP 直链。应用不保存地址，也不会自动联网。「打开 RA2WEB」会在浏览器中访问游戏首页。应用未内置原版游戏资源下载地址。

ZIP 支持存储和 Deflate 压缩。压缩包和解压后的三个文件总量各自不能超过 1 GiB。程序只将三个所需文件导入 `~/Library/Application Support/RERA21/Packs` 下的新目录，检查 MIX 索引成功后才记住目录，不覆盖已有资源。

在菜单选择「單人遊戲 → 遭遇戰 → 開始遊戲」。默认速度为 4 档。鼠标移到画面边缘滚动地图，四角可斜移。⌘G 开关鼠标锁定，Esc 打开菜单时释放。方向键或按住右键拖动也可以移动地图。
