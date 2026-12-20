# Research: building and running Shoggoth from WSL2 (issue #10)

Date: 2026-12-20. Context: Shoggoth is a Rust + `windows` crate, raw Win32 tray utility (WH_KEYBOARD_LL, ToUnicodeEx, SendInput, Shell_NotifyIconW). The developer works in WSL2 (Ubuntu 24.04) on the same Windows 11 machine.

Labels used below. **[doc]**: stated by the cited primary source. **[verified here]**: checked on this machine (Windows build 10.0.26200, Ubuntu 24.04.5, WSL2, interop enabled). **[inference]**: my reasoning, not yet checked; a spike should confirm it.

## TL;DR recommendation

- **Keep the repo on the Linux filesystem** (`/home/user/projects/shoggoth`) and **cross-compile with `x86_64-pc-windows-gnu`** (mingw-w64 from apt). This is a Tier 1 Rust target, it cross-compiles with no Microsoft licence question, and the `windows` crate needs no Windows SDK. Set `build.target` in `.cargo/config.toml`. Then `cargo run` / `cargo test` in WSL launch the `.exe` on Windows through WSL interop.
- Keep `cargo-xwin` + `x86_64-pc-windows-msvc` as a fallback. Use it when you need PDB debug symbols (WinDbg / Visual Studio) or MSVC-ABI parity. It downloads Microsoft's CRT/SDK under Microsoft's licence. A personal, individual project is the use the free Community licence covers.
- During development, build **debug builds as console-subsystem** so `eprintln!` shows up in the WSL terminal. Only release builds get `windows_subsystem = "windows"`. For logs that outlast the terminal, add `OutputDebugStringW` and DebugView / `dbgviewcli`.
- An exe launched from WSL runs **as the logged-in user, in the interactive console session, at Medium integrity**: the same as launching it from Explorer **[verified here]**. The hook and SendInput behave as they would for any normal app. That includes UIPI: elevated windows are out of reach.

## 1. Build options

### 1a. `x86_64-pc-windows-gnu` cross-compile from WSL (recommended)

Facts:
- Tier 1 with host tools. It "support[s] cross-compilation and avoid[s] MSVC licensing issues". Reference toolchain: Binutils 2.44, GCC 14.2, mingw-w64 12.0.0, MSVCRT as the default C runtime. "Older Binutils versions may not work properly." The page also notes the target has no maintainers and may be demoted in future. https://doc.rust-lang.org/rustc/platform-support/windows-gnu.html **[doc]**
- Ubuntu 24.04 apt candidates are older than that reference: `gcc-mingw-w64-x86-64` 13.2.0, `binutils-mingw-w64-x86-64` 2.41.90, `mingw-w64-x86-64-dev` 11.0.1 **[verified here, `apt-cache policy`]**. That is probably fine for pure Rust plus `windows`, but it is a known risk. If linking misbehaves, the next move is a newer mingw (for example an llvm-mingw tarball) or cargo-xwin.
- The `windows` crate (0.101.0, MSRV 1.85, edition 2024) depends on `windows-core` → `windows-link`. The `link!` macro there emits `#[link(..., kind = "raw-dylib", modifiers = "+verbatim")]`, so **no Windows import libraries or SDK are needed** for Win32 calls. https://docs.rs/crate/windows/latest/source/Cargo.toml.orig, https://raw.githubusercontent.com/microsoft/windows-rs/master/crates/libs/core/Cargo.toml, https://raw.githubusercontent.com/microsoft/windows-rs/master/crates/libs/link/src/lib.rs **[doc]**
- On `-gnu`, rustc builds raw-dylib import stubs with **dlltool**. The binutils-mingw-w64 package supplies `x86_64-w64-mingw32-dlltool`. `-Cdlltool=<path>` overrides it (stabilised in rust-lang/rust#109677). https://rust.googlesource.com/rust/+/HEAD/tests/run-make/raw-dylib-cross-compilation/rmake.rs, https://github.com/rust-lang/rust/pull/109677 **[doc]**

Setup (in WSL, user-level except the apt line):
```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh   # rustup in ~/.cargo
rustup target add x86_64-pc-windows-gnu
sudo apt install gcc-mingw-w64-x86-64      # pulls binutils-mingw-w64 (linker, windres, dlltool)
```
`.cargo/config.toml` in the repo:
```toml
[build]
target = "x86_64-pc-windows-gnu"
```
On a non-Windows host the default linker for this target is `x86_64-w64-mingw32-gcc`, so no `linker =` line should be needed **[inference]**. With `build.target` set, rust-analyzer also analyses the code with `cfg(windows)` active.

Gotchas:
- **DLL dependencies.** Check `x86_64-w64-mingw32-objdump -p target/.../shoggoth.exe | grep DLL`. Expect only system DLLs (kernel32, user32, msvcrt, ...). If `libgcc_s_seh-1.dll` or `libwinpthread-1.dll` appears, the exe will not start on a clean machine. Ubuntu ships both `-win32` and `-posix` thread-model gcc variants. **[inference, verify in spike]**
- **No PDB.** gnu builds carry DWARF debug info. WinDbg and Visual Studio cannot symbolicate DWARF. Use the msvc route if you need a Windows debugger.
- **Size.** I did not measure this (no Rust toolchain on this machine). Expect a few hundred KB for release builds. Use `strip = true`, `opt-level = "z"`, `lto = true`, `panic = "abort"` and `codegen-units = 1` in `[profile.release]` if size matters.

### 1b. `x86_64-pc-windows-msvc` via `cargo-xwin` from WSL (fallback)

Facts:
- cargo-xwin cross-compiles to the MSVC target. It downloads the Microsoft CRT and Windows SDK through `xwin` (or uses windows-msvc-sysroot). It needs clang installed, and `llvm-tools` if any dependency has assembly. Install it with `cargo install --locked cargo-xwin`, then build with `cargo xwin build --target x86_64-pc-windows-msvc`. Useful variables: `XWIN_CACHE_DIR`, `XWIN_ARCH`, `XWIN_VERSION` (default 17), `XWIN_INCLUDE_DEBUG_LIBS`/`_SYMBOLS`. https://github.com/rust-cross/cargo-xwin **[doc]**
- cargo-xwin runs binaries under Wine by default. On WSL you skip Wine with `CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUNNER="/usr/bin/env" cargo xwin run ...` (same README) **[doc]**.
- **Licence.** cargo-xwin itself is MIT. Its README states: "By using this software you are consented to accept the license at https://go.microsoft.com/fwlink/?LinkId=2086102". That link redirects to https://visualstudio.microsoft.com/license-terms/mlt031519/, titled "Microsoft Visual Studio 2019 Remote Debugger, Stand-alone Profiler, Intellitrace, Snapshot Debugger, other Debuggers and Build Tools". xwin itself asks you to accept the licence (`--accept-license` / `XWIN_ACCEPT_LICENSE=1`). https://github.com/Jake-Shadle/xwin **[doc]**
  - The full terms are a .docx linked from that page, and I could not read them. Microsoft's own guidance is that Build Tools are "licensed as a supplement to Visual Studio". rustup's docs say "Visual Studio Community is free for individuals, academic use, and open source", while "the Build Tools-only download requires an existing license for Community, Professional, or Enterprise". https://rust-lang.github.io/rustup/installation/windows-msvc.html, https://www.microsoft.com/licensing/guidance/Visual-Studio **[doc]**
  - So a single developer building a personal tool falls inside free Community-eligible use. Running the files on Linux through xwin is a grey area that Microsoft has not addressed, as far as I found. **[inference]**
- The default MSVC target links the CRT dynamically (`VCRUNTIME140.dll`). Add `-C target-feature=+crt-static` (in `[target.x86_64-pc-windows-msvc] rustflags`, array form, per the cargo-xwin caveat) so the exe does not depend on the VC++ redistributable **[inference]**.
- Extra apt packages: `clang` and `lld` (Ubuntu 24.04 candidate: 18) **[verified here, apt-cache]**. Expect a large one-time CRT/SDK download, cached.
- What you gain: PDB debug info, which WinDbg and Visual Studio can use, and the ABI that rustup recommends "for most purposes" https://rust-lang.github.io/rustup/installation/windows.html **[doc]**.

### 1c. Native build on Windows

- **rustup + MSVC Build Tools.** rustup-init can install VS Community automatically. The minimum is the "MSVC v143 build tools" plus a Windows 11 SDK; the doc's WinGet command currently pins the Windows 11 SDK (28000). This is a multi-GB install. https://rust-lang.github.io/rustup/installation/windows-msvc.html **[doc]**
- **`x86_64-pc-windows-gnullvm` natively.** Tier 2 with host tools. It uses UCRT and LLVM. "For pure Rust programs with the host toolchain, no C toolchain is needed": install the `rust-mingw` component and set `rust-lld` as the linker. https://doc.rust-lang.org/rustc/platform-support/windows-gnullvm.html **[doc]** This is the lightest native-Windows option, with no Visual Studio. Cross-compiling gnullvm from Linux needs an LLVM mingw toolchain (llvm-mingw), which apt does not ship.
- **Downside for this developer.** Both mean a second Rust toolchain on the Windows side. Either the repo moves to the Windows filesystem, or Windows `cargo.exe` builds a repo across `\\wsl.localhost`, the slow cross-OS path Microsoft advises against (section 3). Only worth it if cross-compiling hits a wall.

### Resources, icon and manifest (all routes)

- **embed-resource** (3.0.12) is a build-script library that compiles a `.rc` file and links it in. For `*-pc-windows-gnu` it uses `*-w64-mingw32-windres` by default. For `*-pc-windows-msvc` it uses `llvm-rc`, preprocessed with the `cc`-configured C compiler. `RC_$TARGET` / `RC` override the choice. It supports non-Windows hosts. Use `.manifest_required()` when the manifest matters. https://docs.rs/embed-resource/latest/embed_resource/, https://github.com/nabijaczleweli/rust-embed-resource **[doc]**
- **winres** is unmaintained: the winresource README says it "no longer works on Rust 1.61 or higher". Its fork **winresource** supports a mingw cross-build. Warning from that README: in `build.rs`, check `CARGO_CFG_TARGET_OS == "windows"`, not `cfg!(target_os)`, because build scripts run on the host (Linux). The same applies to any build-script logic here. https://github.com/BenjaminRi/winresource, https://github.com/mxre/winres **[doc]**
- Recommendation: use **embed-resource with one `.rc`** that declares the icon (`1 ICON "shoggoth.ico"`) and the manifest (`1 24 "shoggoth.manifest"`).
- **Manifest content.** Microsoft "recommend[s] that you specify the default process DPI awareness via a manifest setting" over the API. Use `<dpiAwareness>PerMonitorV2</dpiAwareness>` with `<dpiAware>true</dpiAware>` as a fallback. https://learn.microsoft.com/en-us/windows/win32/hidpi/setting-the-default-dpi-awareness-for-a-process **[doc]** Add the Common Controls v6 dependency only if you use themed controls or TaskDialog. A tray icon plus a popup menu does not need it **[inference]**. Leave out `uiAccess` (section 2).
- **`#![windows_subsystem = "windows"]`** runs the exe "detached from any existing console". It applies only at the crate root and is ignored on non-Windows targets. https://doc.rust-lang.org/reference/runtime.html **[doc]** Suggested form: `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]`.

## 2. Running and debugging the .exe from WSL2

### Launching

- WSL runs Windows binaries directly (`./target/x86_64-pc-windows-gnu/debug/shoggoth.exe`). Per Microsoft, such a binary keeps the working directory "for the most part", has "the same permission rights as the WSL process", runs "as the active Windows user", and appears in Task Manager "as if directly executed from the CMD prompt". Pipes and redirects work. https://learn.microsoft.com/en-us/windows/wsl/filesystems **[doc]**
- Because of that binfmt interop, `cargo run` and `cargo test` with `build.target = x86_64-pc-windows-gnu` execute the `.exe` on Windows with no runner configured **[inference from the above; standard behaviour]**.
- **An exe stored on the Linux filesystem runs fine.** I copied `whoami.exe` into a Linux path and ran it **[verified here]**. Its working directory shows as `\\wsl.localhost\Ubuntu\...`. `cmd.exe` cannot use a UNC working directory ("UNC paths are not supported. Defaulting to Windows directory") **[verified here]**. So Shoggoth should not rely on its current directory. Resolve paths from `GetModuleFileNameW` or `%LOCALAPPDATA%`.
- `\\wsl.localhost` paths only resolve while the distro is running (WSL troubleshooting docs). For autostart (a Run key or the Startup folder), **copy the release exe to the Windows filesystem**, for example `/mnt/c/Users/<you>/AppData/Local/Programs/Shoggoth/`. Never point autostart at a `\\wsl$` path **[inference]**.
- To stop a windowless exe, use `taskkill.exe /IM shoggoth.exe /F` from WSL. Ctrl+C in the terminal may not reach a GUI-subsystem process **[inference]**.

### Session, desktop, integrity level (does the hook work?)

- **[verified here]** A process launched from WSL interop reported `Mandatory Label\Medium Mandatory Level`, groups `INTERACTIVE` and `CONSOLE LOGON`, session ID 4 (the same session as `explorer.exe`), and `UserInteractive = True`. So it is in the user's interactive session and default desktop, like an Explorer-launched app. A global WH_KEYBOARD_LL hook and SendInput therefore behave as they would for a normal app.
- WH_KEYBOARD_LL rules **[doc]** https://learn.microsoft.com/en-us/windows/win32/winmsg/lowlevelkeyboardproc:
  - The installing thread must run a message loop.
  - The callback must return within `LowLevelHooksTimeout`, which is capped at 1000 ms on Windows 10 1709+. If it times out, "the hook is silently removed without being called. There is no way for the application to know". Recommended pattern: hand work off to a worker thread and return at once. That matches the two-thread plan.
  - **This matters for debugging.** Never set a breakpoint on the hook thread. The pause exceeds the timeout, and Windows silently removes the hook. Debug with logs, or break only on the worker thread.
- UIPI **[doc]**: "SendInput ... is subject to UIPI. Applications are permitted to inject input only into applications that are at an equal or lesser integrity level." When UIPI blocks the call, "neither GetLastError nor the return value will indicate the failure". https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendinput
  - So Shoggoth at Medium cannot correct text typed into elevated windows (admin terminal, Task Manager, UAC prompts).
  - Getting past that needs `uiAccess="true"`, which also requires Authenticode signing, installation in a secure location such as Program Files, and is meant only for assistive technology. https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-securityoverview **[doc]** Out of scope for a personal tool.
  - Whether the LL hook even *sees* keystrokes aimed at elevated windows is not stated in the pages above. Test it in the spike.
- If the WSL terminal itself was started "as administrator", the exe inherits that elevation ("same permission rights as the WSL process"). Then it would *reach* elevated windows but behave unlike normal use. Develop from a non-elevated terminal.

### Logging and debugging

1. **Console output in debug builds.** A console-subsystem exe launched from WSL writes its stdout/stderr straight into the WSL terminal: `whoami.exe` output appeared in-line, with no new console window **[verified here]**. With the `cfg_attr` pattern above, `cargo run` in WSL gives live `eprintln!` logs.
2. **Release builds (subsystem = windows).** The process has no console. Launched from Explorer or autostart there is nowhere for stderr to go. Whether WSL interop still wires stderr into a GUI-subsystem exe is untested **[open question]**. Do not rely on it.
3. **OutputDebugStringW + DebugView.** DebugView captures Win32 `OutputDebugString` as a standard user; admin is only needed for kernel capture. v5.02 adds a CLI, `dbgviewcli.exe`, with bounded capture (`--duration`, `--max-lines`, `--wait-for`, `--process-filter shoggoth.exe`, `--format csv`). It can be run from WSL through interop and piped into Linux tools. https://learn.microsoft.com/en-us/sysinternals/downloads/debugview **[doc]**
4. **Log file.** Append to `%LOCALAPPDATA%\Shoggoth\shoggoth.log`. This works in every launch mode, and you can `tail -f` it from WSL via `/mnt/c/...`.
5. **Debugger.** Attaching WinDbg or Visual Studio is only useful with PDBs, which means the msvc build (cargo-xwin). gnu builds have DWARF only. Remember the hook-timeout rule above.

## 3. Repo location: Linux filesystem vs `/mnt/c`

- Microsoft: "For the fastest performance speed, store your files in the WSL file system if you are working in a Linux command line". WSL 2 is worse than WSL 1 at "performance across OS file systems". https://learn.microsoft.com/en-us/windows/wsl/filesystems, https://learn.microsoft.com/en-us/windows/wsl/compare-versions **[doc]**
- Every build step (cargo, rustc, linker, git, editor via WSL) runs in Linux, and only the final exe runs on Windows. **Keep the repo on the Linux filesystem**, where it already is.
- Windows runs the exe straight from `\\wsl.localhost` without trouble **[verified here]**.
- `/mnt/c` only makes sense if Windows-side tools build the repo (option 1c).
- One exception: for an installed copy or autostart, copy the release exe to `C:` (section 2).

## 4. Recommended setup

1. In WSL, install rustup (user-level): `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`.
2. `rustup target add x86_64-pc-windows-gnu`.
3. `sudo apt install gcc-mingw-w64-x86-64`.
4. In the repo, add `.cargo/config.toml` with `[build] target = "x86_64-pc-windows-gnu"`.
5. In `main.rs`, add `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]`.
6. Add `build.rs` with `embed-resource` compiling `shoggoth.rc`, which pulls in the icon plus a PerMonitorV2 manifest. Use `.manifest_required()`.
7. Run `cargo run`. The exe starts on Windows and logs go to the terminal. Stop it with `taskkill.exe /IM shoggoth.exe /F`.
8. Run `x86_64-w64-mingw32-objdump -p <exe> | grep 'DLL Name'` once to confirm there are no mingw runtime DLLs.
9. Optional: put DebugView / `dbgviewcli.exe` on the Windows PATH for `OutputDebugString` logs.
10. Fallback if gnu linking or debugging hurts: `sudo apt install clang lld`, `cargo install --locked cargo-xwin`, `rustup target add x86_64-pc-windows-msvc`, then `cargo xwin build --target x86_64-pc-windows-msvc` with the `/usr/bin/env` runner and `+crt-static`.

## Open questions for later tickets (for example "Conversion reliability spike")

- **Throwaway hook prototype.** Steps 1–4 are enough. A single-file `main.rs` that installs WH_KEYBOARD_LL plus a `GetMessageW` loop and prints from a console-subsystem debug build is the fastest loop: `cargo run` from WSL, type in Notepad, watch the terminal. Expect the first build to take a while while it compiles `windows` with the needed features. `windows-sys` compiles faster if build time matters for throwaways.
- Confirm that Ubuntu 24.04's older mingw-w64 (binutils 2.41, mingw 11) links `windows` 0.101 with raw-dylib cleanly, and that the exe has no `libgcc_s`/`libwinpthread` DLL imports.
- Does the LL hook receive keystrokes when an elevated window has focus? SendInput into it is documented to fail silently.
- Does a GUI-subsystem exe launched from WSL still deliver stderr to the terminal?
- Can cargo relink the exe on the Linux filesystem while the old copy is still running from `\\wsl.localhost`? Windows locks running images on NTFS, but over the 9P share it may differ. If not, kill the exe before rebuilding.
- Microsoft Defender may treat an unsigned exe that combines a global keyboard hook with SendInput as suspicious (keylogger heuristics). Watch for quarantines. Possibly add a Defender exclusion for the install folder.
- Read the full Build Tools licence (.docx at https://visualstudio.microsoft.com/license-terms/mlt031519/) before relying on cargo-xwin.
