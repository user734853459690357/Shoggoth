# PROTOTYPE: conversion reliability spike

Throwaway code for wayfinder ticket **Conversion reliability spike** (#6). It lives only on the `prototype/conversion-spike` branch and is never merged.

**Question:** where does backspace-then-retype Conversion break, and how much delay between injected events do real apps need? Does the Layout switch reach the focused window?

## Run

From WSL, in this folder:

```
cargo run
```

The console shows every keystroke the hook sees, with the word buffer rendered under both en and uk.

- Type a word in the wrong Layout, then press **F8** *before* Space. The spike converts it and prints what Windows accepted.
- **F9** cycles the delay between injected events: 0 → 2 → 5 → 10 → 20 ms.
- **Ctrl+C** in the console quits.

## Test sheet

For each app, type `ghbdsn` with en active (it should become `привіт`) and `руддщ` with uk active (it should become `hello`). Start at 0 ms and raise the delay until the result is correct.

| App | Correct at 0 ms? | Min delay that works | Layout switched? | Notes |
|---|---|---|---|---|
| Chrome / Edge (a text box) | | | | |
| VS Code or Slack (Electron) | | | | |
| Word or WordPad | | | | |
| Notepad | | | | |
| Windows Terminal | | | | |
| An elevated window (e.g. Notepad "Run as administrator") | | | | Does the hook log keys at all? |

Also check:

- [ ] With the spike running, edit `main.rs` and `cargo run` again: does it relink, or fail because the exe is locked?
- [ ] Did Microsoft Defender warn or quarantine the exe?
- [ ] `x86_64-w64-mingw32-objdump -p target/x86_64-pc-windows-gnu/debug/conversion-spike.exe | grep "DLL Name"` lists no `libgcc_s` or `libwinpthread`.
