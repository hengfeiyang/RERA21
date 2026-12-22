# RERA21 for Apple Silicon

This fork packages the native RA2 skirmish client for macOS arm64. It includes a mouse capture toggle, paced initial speed 4, a new application icon and [vehicle pathfinding changes](../../docs/vehicle-routes.md).

## Install

Open `RERA21-arm64.dmg` and drag `RERA21.app` to Applications. Eject the disk image and open the application from Applications. The build uses an ad hoc signature and has no Apple notarization. macOS may block a downloaded copy. Building from the reviewed source is an option.

On first run, select a directory containing your own readable `ra2.mix`, `language.mix` and `multi.mix`. These game files are separate from the MIT-licensed engine. Hold Option while launching to choose a different directory. The launcher remembers only the selected path. Its search order is a single directory in `RERA21_ASSETS`, your saved choice, `~/Library/Application Support/RERA21/Assets`, then an `assets` directory next to the app. An explicit `--assets` argument takes priority.

In a battle, push the pointer to a screen edge or corner to pan. Command-G toggles capture. Opening the Escape menu, holding Command or switching applications releases the pointer. Arrow keys and right-button dragging also work.

## Build

Run on an Apple Silicon Mac with Xcode Command Line Tools, Python 3 and Rust stable installed through rustup. From the repository root run

```sh
cargo +stable fetch --locked --target aarch64-apple-darwin
./tools/macos/package.sh
(cd artifacts && shasum -a 256 -c RERA21-arm64.dmg.sha256)
```

The script creates `artifacts/RERA21.app` and `artifacts/RERA21-arm64.dmg`. It verifies the main architecture, dynamic dependencies, signature and disk image. The packaging step uses an explicit file list and needs no game data. `RedAlert2.png` is the master for this fork’s AI-generated rendition of the classic Red Alert 2 title. At 16 and 32 pixels, the icon uses the larger winged numeral from `RedAlert2-small.png`. This is an unofficial build.

## 中文说明

双击 DMG，将 RERA21 拖到「应用程序」。弹出镜像后从「应用程序」启动。此构建使用本地临时签名，未经 Apple 公证，其他 Mac 可能会拦截下载的应用。可按上面的命令从源码构建。

首次运行时选择你有权使用的资源目录，需包含 ra2.mix、language.mix 和 multi.mix。程序只记住目录位置。按住 Option 启动可以重新选择。MIT 许可覆盖引擎代码，游戏资源由玩家另行提供。

在菜单选择「單人遊戲 → 遭遇戰 → 開始遊戲」。默认速度为 4 档。鼠标移到画面边缘滚动地图，四角可斜移。⌘G 开关鼠标锁定，Esc 打开菜单时释放。方向键或按住右键拖动也可以移动地图。
