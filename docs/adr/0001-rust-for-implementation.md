# Rust for the implementation, despite a JS-native owner

Shoggoth is written in Rust using Microsoft's `windows` crate, with no GUI crate and no async runtime, even though its owner knows JS and the code is LLM-assisted. Windows silently removes a low-level keyboard hook whose callback is too slow (`LowLevelHooksTimeout`), and the app should be a small tray binary. Rust has no garbage collector that could pause the hook and produces a binary of under 1 MB. Its Win32 code is also mostly direct API calls that LLMs write well.

## Considered Options

- **C# / .NET**: closest to JS and easiest to review, with a near-free WinForms tray. Rejected because GC pauses risk the hook timeout, and a self-contained exe is 3–15 MB.
- **C++**: same size and speed as Rust, but memory bugs in a process that sees every keystroke are the worst kind.
- **Node / Electron**: the event loop eventually trips the hook timeout.
