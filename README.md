# Shoggoth

A Windows utility that notices words typed in the wrong keyboard Layout and fixes them. See `GLOSSARY.md` for the vocabulary and issue #11 for the v1 spec.

## Develop (from WSL2)

Setup, once (see issue #10):

```
rustup target add x86_64-pc-windows-gnu
sudo apt install gcc-mingw-w64-x86-64 build-essential
```

`build-essential` is needed for every build: the `windows` crate's proc macros compile and run on Linux.

- `cargo run`: builds for Windows and starts `shoggoth.exe` on the Windows host. Debug logs print in this terminal, and Ctrl+C quits.
- `cargo t`: runs every test on Linux, without Windows.
- `cargo test`: runs the same tests as Windows exes, through WSL interop.

## Repo map

- `engine/`: the Engine, a Windows-free core that takes input events and returns actions. All behaviour is tested here, with fake ports.
- `src/`: the thin Win32 shell (keyboard hook, `ToUnicodeEx` renderer, injector, tray, single instance, worker thread). Checked by hand.
