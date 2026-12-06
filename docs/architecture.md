# Architecture

```
log-vault   the app: screens, keys, editor (ratatui + tui-textarea)
lv-store    the encrypted database (SQLCipher)
lv-core     plain data types
```

The screen never freezes: database work runs on its own thread, and results come back to the app as messages.
