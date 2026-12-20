# Shoggoth

A Windows utility that notices words typed in the wrong keyboard layout and fixes them.

## Language

**Layout**:
A keyboard layout installed in Windows, such as English or Ukrainian.
_Avoid_: Language, keyboard, input method

**Language pack**:
The detection data for one **Layout**: its word list and letter statistics.
_Avoid_: Dictionary, model, language file

**Wrong-layout word**:
A word typed while the wrong **Layout** was active, e.g. `ghbdsn` instead of `привіт`.
_Avoid_: Typo, mistyped word, gibberish

**Candidate**:
One rendering of the typed keystrokes under one **Layout**.
_Avoid_: Guess, option, variant

**Conversion**:
Replacing a **Wrong-layout word** with the **Candidate** from the correct **Layout**.
_Avoid_: Switching, translation, correction

**Auto-conversion**:
A **Conversion** the app performs on its own when a word ends.
_Avoid_: Auto-switch, autocorrect

**Manual conversion**:
A **Conversion** the user triggers with a hotkey, applied to the last word or the selected text.
_Avoid_: Hotkey switch, force convert

**Revert**:
Undoing the last **Conversion**: the typed text and the previous **Layout** come back.
_Avoid_: Undo, rollback, cancel

**Never-convert list**:
Words the user doesn't want auto-converted; a word is added when the user **Reverts** its **Auto-conversion**.
_Avoid_: Exception list, blacklist, ignore list

**Excluded app**:
An application where Shoggoth is fully off: no **Auto-conversion** and no **Manual conversion**.
_Avoid_: Blacklisted app, ignored process

**Layout switch**:
Changing the active **Layout** without retyping anything; part of a **Conversion**, but also possible on its own.
_Avoid_: Conversion, toggle
