# RustyPub

<img src="assets/rustypub.png" alt="RustyPub's wooden sign with a crescent moon and beer tankard" width="96">

[Package builds](.github/workflows/packages.yml) · [MIT License](LICENSE)

A Rust desktop editor for the Endless Online community. Edit item, NPC, spell, and class PUB files with in-game graphics previews.

## Requirements

Rust and Cargo are required to build RustyPub from source.

| Platform | Build requirements |
| --- | --- |
| Linux | GTK 3 and WebKitGTK 4.1 development packages. On Ubuntu, install `libgtk-3-dev` and `libwebkit2gtk-4.1-dev`. |
| Windows | Rust MSVC toolchain and the Windows SDK resource compiler (`rc.exe`) on PATH. |
| macOS | Apple developer tools. The universal DMG also requires the `aarch64-apple-darwin` and `x86_64-apple-darwin` Rust targets. |

## Available Commands

Run these commands from the RustyPub repository root.

| Command | Description |
| --- | --- |
| `cargo fetch --locked` | Download the locked dependencies |
| `cargo run --locked` | Build and launch the editor in development mode |
| `cargo test --locked` | Run the editor tests |
| `cargo fmt --all` | Format the Rust source |
| `cargo build --release --locked` | Build an optimized executable for the host platform |
| `./packaging/linux-appimage.sh` | Build a Linux AppImage |
| `cargo build --release --locked --target x86_64-pc-windows-msvc` | Build the standalone Windows x64 executable |
| `./packaging/macos-dmg.sh` | Build a universal macOS DMG |

## Writing Code

After cloning the repository, run `cargo run --locked` to open the editor. Run the command again after changing the source.

## Packaging for Desktop

Run the **Build RustyPub packages** workflow manually or push a `v*` tag. The workflow attaches the Linux x64 AppImage, Windows x64 executable, and universal macOS DMG to the run. [Package build workflow](.github/workflows/packages.yml)

- **Linux.** Put `appimagetool` on PATH or set `APPIMAGETOOL` to its executable path before running the packaging script. The AppImage is written to `dist/`. Make it executable and launch it on a system with GTK 3 and WebKitGTK 4.1 installed. [AppImage packaging tool](https://github.com/AppImage/appimagetool) · [Running AppImages without FUSE](https://docs.appimage.org/user-guide/troubleshooting/fuse.html)
- **Windows.** The release command writes `target/x86_64-pc-windows-msvc/release/rustypub.exe`. The executable includes the WebView2 loader and C runtime. Install the Microsoft Edge WebView2 Runtime to render the interface. [WebView2 runtime documentation](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution)
- **macOS.** Run the packaging script on a Mac. It writes an ad-hoc-signed universal DMG to `dist/`. Open the DMG and drag RustyPub into Applications.

## License

RustyPub is released under the [MIT License](LICENSE).
