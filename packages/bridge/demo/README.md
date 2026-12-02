# Bridge demo

A test harness for the bridge: one `health.ping` goes from a React page to
the Rust core and `health.pong` comes back, in the browser (Web Worker plus
WebAssembly) and in Tauri. With `?mock` the page replays the reference
conversation instead. It is plain on purpose. Remove it once the desktop
shell and the admin panel exist.

From the repository root, in order:

```sh
bun install
just wasm-bundle                              # browser build of the core
bun run --filter @heem/bridge demo:build      # the page, into demo/dist
bun run --filter @heem/bridge demo:check-browser
(cd packages/bridge/demo && cargo tauri build --debug --no-bundle)
bun run --filter @heem/bridge demo:check-tauri
```

The page reloads itself once after the first pong and pings again, so a
reload is covered. `demo:dev` serves the page for `vite dev` (port 5199). Both checks print what
they saw and exit 0 on success. The browser check needs Firefox, the Tauri
check needs `xvfb-run` and the WebKitGTK libraries.
