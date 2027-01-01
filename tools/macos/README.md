# RERA21 for Apple Silicon

This fork packages the native RA2 skirmish client for macOS arm64. It includes a mouse capture toggle, paced initial speed 4, a new application icon and [vehicle pathfinding changes](../../docs/vehicle-routes.md).

## Install

Open `RERA21-arm64.dmg` and drag `RERA21.app` to Applications. Eject the disk image and open the application from Applications. The build uses an ad hoc signature and has no Apple notarization. macOS may block a downloaded copy. Building from the reviewed source is an option.

The engine does not include game data. Use files you own or have permission to use. When no valid files are available, RERA21 draws the setup page inside the game window. Choose **Red Alert 2** or **Yuri’s Revenge** and select a source.

1. **Local files** accepts a game folder, a MIX file inside it or a ZIP. Drag and drop also works. **Use in place** keeps the original installation, including extra maps. **Import copy** copies the three listed MIX files to managed storage. ZIPs always use this mode.
2. **Download from URL** takes a direct HTTPS ZIP link. There is no built-in URL. Downloads only start on request. RERA21 remembers the local folder after validation and discards the link.
3. **Storage** lets you verify, reopen or remove a source. Unlinking only forgets a path. Removing an import requires confirmation and checks its receipt and contents. RERA21 treats older macOS packs as links to preserve custom maps.

Open **遊戲資源** in the main menu, hold Option when opening the application or use `--manage-assets` to revisit setup. The application defaults to RA2 on the first run. `--assets DIR` and `RERA21_ASSETS` take precedence over saved sources. The three MIX files must be in one folder. Stored and deflated ZIPs are supported. Both the archive and total extracted data are limited to 1 GiB each. New imports go under `~/.config/rera21/game-data/packs` or `$RERA21_CONFIG_DIR/game-data/packs`. Automated runs never open pickers, download, import or remove data.

In a battle, push the pointer to a screen edge or corner to pan. Command-G toggles capture. Opening the Escape menu, holding Command or switching applications releases the pointer. Arrow keys and right-button dragging also work.

## Build

Run on an Apple Silicon Mac with Xcode Command Line Tools, Python 3 and Rust stable installed through rustup. From the repository root run

```sh
cargo +stable fetch --locked --target aarch64-apple-darwin
./tools/macos/package.sh
python3 tools/macos/tests/test_assets.py
python3 tools/macos/tests/test_https.py
(cd artifacts && shasum -a 256 -c RERA21-arm64.dmg.sha256)
```

The script creates `artifacts/RERA21.app` and `artifacts/RERA21-arm64.dmg`. It verifies the main architecture, dynamic dependencies, signature and disk image. The packaging step uses an explicit file list and needs no game data. `RedAlert2.png` is the master for this fork’s AI-generated rendition of the classic Red Alert 2 title. At 16 and 32 pixels, the icon uses the larger winged numeral from `RedAlert2-small.png`. This is an unofficial build.

## 中文说明

双击 DMG，将 RERA21 拖到「应用程序」。弹出镜像后从「应用程序」启动。此构建使用本地临时签名，未经 Apple 公证，其他 Mac 可能会拦截下载的应用。可按上面的命令从源码构建。

游戏资源由玩家提供。找不到有效文件时，游戏窗口会显示资源设置页。先选择《红色警戒 2》或《尤里的复仇》，再选择来源。

1. **本地资源**可以选择或拖入文件夹、其中一个 MIX 文件或 ZIP 包。选择「直接使用」可保留自定义地图等附加文件。选择「导入副本」只复制页面列出的三个 MIX 文件。ZIP 始终按副本导入。
2. **从网址下载**接受你有权使用的 HTTPS ZIP 直链。应用没有内置下载地址，只在确认下载后联网。校验通过后记住本地目录，不保存网址。
3. **资源管理**可以重新校验、切换或移除资源。解除关联只会忘记目录。删除导入副本需要二次确认。旧版 macOS 资源按外部目录处理，保留原有文件和自定义地图。

主菜单选择「遊戲資源」，或按住 Option 启动，可重新进入设置页。三个 MIX 文件需要位于同一目录，ZIP 和解压后文件总量各限 1 GiB。新版默认将副本保存到 `~/.config/rera21/game-data/packs`。

在菜单选择「單人遊戲 → 遭遇戰 → 開始遊戲」。默认速度为 4 档。鼠标移到画面边缘滚动地图，四角可斜移。⌘G 开关鼠标锁定，Esc 打开菜单时释放。方向键或按住右键拖动也可以移动地图。
