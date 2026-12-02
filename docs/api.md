# API reference

The `<webview>` element, its attributes, methods, DOM events and the Rust side of `tauri-plugin-cef-webview`.

- [Element lifecycle](#element-lifecycle)
- [Attributes](#attributes)
- [Methods](#methods)
- [Events](#events)
- [Rust API](#rust-api)
- [How it works](#how-it-works)
- [Limitations](#limitations)

## Element lifecycle

```html
<webview id="news" src="https://example.com/"></webview>
```

The element occupies its normal place in the document layout. The page itself is rendered by a native CEF child webview painted above the application page, positioned from the element's `getBoundingClientRect()`.

* The element API is installed at document start in every window by the plugin's initialization script. Elements are enhanced when parsed, when added to the DOM, and when created with `document.createElement('webview')`.
* Mounting calls the Rust `create` command with the label, URL and rect.
* A shared `requestAnimationFrame` loop pushes position changes caused by scroll, resize or layout.
* `ResizeObserver` re-runs the loop; `IntersectionObserver` hides the native webview when the element is off-screen or has zero size.
* Removing the element from the DOM closes the native webview and fires `destroyed`.

`label` is the native label (`id`, or a generated `cef-webview-<n>`), and `ready` resolves once the native webview exists.

Compatibility aliases: `navigate()` (`loadURL`), `eval()` (`executeJavaScript`), `openDevtools()` (`openDevTools`).

## Capability detection

The plugin detects the platform and its compiled capabilities once, at application startup, before any page script runs. The result is frozen: a running `<webview>` never re-probes or switches renderer mid-run.

* `window.__CEF_WEBVIEW_CAPABILITIES__` - the raw frozen matrix, injected as a document-start script.
* `element.capabilities` - the same object, `null` only when the plugin did not inject it.
* `element.detect()` - resolves the same object; it invokes the `capabilities` command once when injection was missing.

Each entry has `status` (`supported`, `degraded`, `unsupported`), `source` (`platform`, `runtime`, `build`, `config`) and a developer-facing `detail`. Detection tiers are checked in that order and the first tier that can answer wins; the frozen matrix is the single plan for the whole process.

The matrix covers the renderer mode (`native-child` or `offscreen`), multi-window and popup behaviour, zoom and visual zoom, DevTools, scripts, preload isolation, downloads, storage partitions, printing, capture, find-in-page, input routing, IPC and crash reporting.

`Config::offscreen` requires the `offscreen` feature. When it is set without that feature the frozen plan falls back to a native child view: the matrix marks the renderer `degraded`, the element warns once, and the webview still works. `preload` without the `preload` feature behaves the same way: it runs as an initialization script in the guest page's own world, the matrix marks it `degraded`, and the element warns once.

## Attributes

Read once, when the element is mounted. Unsupported attributes are read and ignored with a console warning.

| Attribute | Type | Behavior |
| --- | --- | --- |
| `src` | string | Navigates on write. Assigning the current value reloads. `data:` URLs are allowed. |
| `id` | string | Native webview label. Generated when omitted. |
| `js` | string | JavaScript evaluated before page scripts on every navigation. |
| `css` | string | Stylesheet applied on every navigation. |
| `useragent` | string | User agent for the first navigation. Use `setUserAgent` afterwards. |
| `preload` | string | Must be a `file:` URL. On CEF with the `preload` feature it runs in the isolated world `preload` before page scripts; otherwise before page scripts in the page's own world, with a console warning and `degraded` in the capability matrix. Never has Node APIs. |
| `allowpopups` | boolean | Allows `window.open` and `target="_blank"`; the popup becomes its own native webview. |
| `nodeintegration` | boolean | Accepted and ignored. CEF has no Node.js integration. |
| `nodeintegrationinsubframes` | boolean | Accepted and ignored. |
| `plugins` | boolean | Accepted and ignored. |
| `httpreferrer` | string | Accepted and ignored. |
| `disablewebsecurity` | boolean | Accepted and ignored. Immutable after attach. |
| `partition` | string | Accepted and ignored; immutable after attach. CEF sessions are process-wide, so per-element partitions are unsupported. |
| `webpreferences` | string | Accepted and ignored. |
| `enableblinkfeatures` | string | Accepted and ignored. |
| `disableblinkfeatures` | string | Accepted and ignored. |

`partition` and `disablewebsecurity` throw a `DOMException` when changed after attach.

With the `preload` feature, `preload` runs in the CEF isolated world `preload` of the guest frame rather than in the page's own world: it cannot read or set the page's globals, and page scripts cannot see its variables. That separation is the point of the feature, and it affects the guest frame only.

## Methods

### Navigation

| Method | Returns | Behavior |
| --- | --- | --- |
| `loadURL(url[, options])` | `Promise<void>` | Navigates. Resolves when the navigation is dispatched; rejects unsupported options. |
| `downloadURL(url[, options])` | `Promise<void>` | Starts a guest-side anchor download. `headers` is rejected and no download lifecycle events are emitted. |
| `getURL()` | `string` | Current top-level URL. |
| `getTitle()` | `string` | Current page title. |
| `isLoading()` | `boolean` | |
| `isLoadingMainFrame()` | `boolean` | |
| `isWaitingForResponse()` | `boolean` | |
| `stop()` | `void` | Stops the current navigation. |
| `reload()` | `void` | |
| `reloadIgnoringCache()` | `void` | |
| `canGoBack()` | `boolean` | |
| `canGoForward()` | `boolean` | |
| `canGoToOffset(offset)` | `boolean` | Sign-based: negative checks `canGoBack`, positive checks `canGoForward`. |
| `clearHistory()` | `void` | Unsupported: the call rejects in Rust and the element logs a warning; CEF has no clear-history seam. |
| `goBack()` | `void` | |
| `goForward()` | `void` | |
| `goToIndex(index)` | `void` | |
| `goToOffset(offset)` | `void` | |
| `isCrashed()` | `boolean` | Always `false`; CEF renderer termination is not surfaced (`crashReporting` is `unsupported`). |

`loadURL` options:

```ts
interface LoadURLOptions {
  httpReferrer?: string
  userAgent?: string
  extraHeaders?: string
  postData?: UploadData[]
  baseURLForDataURL?: string
}
```

All five `loadURL` options are rejected with an error: the CEF runtime exposes no per-navigation seam for referrers, user agents, headers, POST bodies or data-URL base URLs.

`downloadURL` options:

```ts
interface DownloadURLOptions {
  headers?: Record<string, string>
}
```

`headers` is unsupported: the element warns and downloads without them; direct Rust calls reject the option.

### User agent

| Method | Behavior |
| --- | --- |
| `setUserAgent(userAgent)` | Throws: the user agent is fixed at webview creation; set the `useragent` attribute instead. |
| `getUserAgent()` | Returns the user agent configured at creation. |

### Scripts and styles

| Method | Returns | Behavior |
| --- | --- | --- |
| `insertCSS(css)` | `Promise<string>` | Inserts a stylesheet and resolves with its key. |
| `removeInsertedCSS(key)` | `Promise<void>` | Removes a stylesheet by key. |
| `executeJavaScript(code[, userGesture])` | `Promise<any>` | Resolves with the value returned by the code; rejects when the code throws or returns a rejected promise. `userGesture` only focuses the guest; it does not grant Chromium user activation. |

### DevTools

| Method | Behavior |
| --- | --- |
| `openDevTools()` | Opens the CEF devtools window. |
| `closeDevTools()` | |
| `isDevToolsOpened()` | Local state; it follows the element's own open/close calls. |
| `isDevToolsFocused()` | Always `false` with a one-time warning; CEF does not report devtools focus. |
| `inspectElement(x, y)` | Opens devtools without selecting a node; target selection is unavailable. |
| `inspectSharedWorker()` | Unsupported: the call rejects and the element logs a warning. |
| `inspectServiceWorker()` | Unsupported: the call rejects and the element logs a warning. |

### Audio

| Method | Behavior |
| --- | --- |
| `setAudioMuted(muted)` | Mutes media elements in the guest. |
| `isAudioMuted()` | |
| `isCurrentlyAudible()` | |

### Editing

All editing methods run in the guest document and return `void`.

`undo()`, `redo()`, `cut()`, `copy()`, `centerSelection()`, `paste()`, `pasteAndMatchStyle()`, `delete()`, `selectAll()`, `unselect()`, `scrollToTop()`, `scrollToBottom()`, `adjustSelection(options)`, `replace(text)`, `replaceMisspelling(text)`, `insertText(text)`.

`adjustSelection` options: `{ start?: number, end?: number }`.

### Find in page

| Method | Returns | Behavior |
| --- | --- | --- |
| `findInPage(text[, options])` | `number` | Starts a search and returns a request id. Results arrive as `found-in-page`. |
| `stopFindInPage(action)` | `void` | Only `'clearSelection'` is implemented; other actions warn once. |

`findInPage` options: `{ forward?: boolean, findNext?: boolean, matchCase?: boolean }` (defaults: `true`, `false`, `false`).

### Printing

| Method | Returns | Behavior |
| --- | --- | --- |
| `print([options])` | `Promise<void>` | Opens the native print dialog. `options` is unsupported: the element warns and prints with defaults. |
| `printToPDF(options)` | `Promise<Uint8Array>` | Rejects: no PDF seam in the CEF runtime. |

`print` options mirror Electron (`silent`, `printBackground`, `deviceName`, `color`, `margins`, `landscape`, `scaleFactor`, `pagesPerSheet`, `collate`, `copies`, `pageRanges`, `duplexMode`, `dpi`, `header`, `footer`, `pageSize`, `usePrinterDefaultPageSize`), but CEF exposes no per-print seam: passing any of them warns once and prints with defaults.

### Input and IPC

| Method | Returns | Behavior |
| --- | --- | --- |
| `send(channel, ...args)` | `Promise<void>` | Delivers to the guest `ipcRenderer` shim. |
| `sendToFrame(frameId, channel, ...args)` | `Promise<void>` | Same, no frame targeting; the main frame receives it. |
| `sendInputEvent(event)` | `Promise<void>` | Off-screen renderer: native CEF input. Native child view: synthetic DOM events in the guest (`degraded`). |

### Capture

`capturePage([rect])` rejects: the CEF runtime exposes no screenshot seam.

### Zoom

| Method | Behavior |
| --- | --- |
| `setZoomFactor(factor)` | CEF zoom via `Webview::set_zoom`; applies to the guest and survives navigation. |
| `setZoomLevel(level[, scale])` | `factor = scale ** level`, default `scale` is `1.2`. |
| `getZoomFactor()` | |
| `getZoomLevel()` | |
| `setVisualZoomLevelLimits(min, max)` | Unsupported: resolves with a one-time warning; CEF has no pinch-zoom limit API. |
| `showDefinitionForSelection()` | Unsupported: the call rejects and the element logs a warning. |

### Misc

| Method | Returns |
| --- | --- |
| `getWebContentsId()` | `number` | Synthetic id assigned by the plugin; stable for the element's lifetime. |

## Events

Events are dispatched on the `<webview>` element. Payload fields are copied onto the event object. Event objects support `addEventListener`, `on<event>` properties, and `removeEventListener`.

| Event | Payload | Source |
| --- | --- | --- |
| `did-attach` | | native |
| `load-commit` | `url`, `isMainFrame` | native |
| `did-start-loading` | | native |
| `did-stop-loading` | | native |
| `did-finish-load` | | native |
| `did-frame-finish-load` | `isMainFrame` | native |
| `did-start-navigation` | `url`, `isInPlace`, `isMainFrame`, `frameProcessId`, `frameRoutingId` | native |
| `did-frame-navigate` | `url`, `httpResponseCode`, `httpStatusText`, `isMainFrame`, `frameProcessId`, `frameRoutingId` | native |
| `did-navigate` | `url` | native |
| `will-navigate` | `url` | native; cannot be prevented |
| `will-frame-navigate` | `url`, `isMainFrame`, `frameProcessId`, `frameRoutingId` | native; cannot be prevented |
| `page-title-updated` | `title`, `explicitSet` | native |
| `dom-ready` | | guest |
| `page-favicon-updated` | `favicons` | guest |
| `did-change-theme-color` | `themeColor` | guest |
| `update-target-url` | `url` | guest |
| `console-message` | `level`, `message`, `line`, `sourceId` | guest |
| `context-menu` | `params` | guest |
| `enter-html-full-screen` | | guest |
| `leave-html-full-screen` | | guest |
| `media-started-playing` | | guest |
| `media-paused` | | guest |
| `did-navigate-in-page` | `isMainFrame`, `url` | guest |
| `ipc-message` | `frameId`, `channel`, `args` | guest, from `ipcRenderer.sendToHost` |
| `new-window` | `url`, `frameName`, `disposition`, `options` | native, only when `allowpopups` is set |
| `found-in-page` | `result` | guest |
| `close` | | guest, from `window.close` |
| `destroyed` | | native |

`new-window` is emitted only when `allowpopups` is set. Its `options` carries `width`, `height`, `x` and `y` when the page requested them; `frameName` is always empty and `disposition` is always `'new-window'`.

Declared but not emitted, because the runtime exposes no seam: `did-fail-load`, `did-redirect-navigation`, `render-process-gone`, `devtools-open-url`, `devtools-search-query`, `devtools-opened`, `devtools-closed`, `devtools-focused`.

### `context-menu` params

`x`, `y`, `linkURL`, `linkText`, `pageURL`, `frameURL`, `srcURL`, `mediaType` (`'none' | 'image' | 'audio' | 'video' | 'canvas' | 'file' | 'plugin'`), `hasImageContents`, `isEditable`, `selectionText`, `titleText`, `altText`, `suggestedFilename`, `selectionRect` (`'x' | 'y' | 'width' | 'height'`), `selectionStartOffset`, `referrerPolicy` (`{ url, policy }`), `misspelledWord`, `dictionarySuggestions`, `frameCharset`, `formControlType`, `spellcheckEnabled`, `menuSourceType`, `mediaFlags` (`inError`, `isPaused`, `isMuted`, `hasAudio`, `isLooping`, `isControlsVisible`, `canToggleControls`, `canPrint`, `canSave`, `canShowPictureInPicture`, `isShowingPictureInPicture`, `canRotate`, `canLoop`), `editFlags` (`canUndo`, `canRedo`, `canCut`, `canCopy`, `canPaste`, `canDelete`, `canSelectAll`, `canEditRichly`).

### `ipc-message` shim

The guest runtime installs a `window.ipcRenderer` shim:

| Member | Behavior |
| --- | --- |
| `on(channel, listener)`, `once(...)`, `off(...)`, `removeListener(...)`, `removeAllListeners(...)` | Receives `send`/`sendToFrame` payloads. |
| `send(channel, ...args)` | Sends to the host as `ipc-message` with `frameId: 0`. |
| `sendToHost(channel, ...args)` | Alias of `send`. |
| `invoke(...)` | Rejects: no guest-to-host command channel. |

## Electron parity

| Electron `<webview>` capability | CEF plugin |
| --- | --- |
| Multiple `<webview>` elements | Supported; each element owns an independent child webview. |
| `allowpopups` / popups | Supported as CEF-owned native windows; the element emits `new-window` with `url` and popup size/position. `event.newGuest` and element-level control of the popup are unavailable (`degraded`). |
| `setZoomFactor`, `setZoomLevel`, getters | Supported through CEF zoom. |
| `setVisualZoomLevelLimits` | Unsupported; warns once. |
| `openDevTools`, `closeDevTools`, `isDevToolsOpened` | Supported. Focus reporting and node inspection are unavailable. |
| `insertCSS`, `removeInsertedCSS`, `executeJavaScript`, `js`/`css` attributes | Supported. `preload` only runs in the isolated world with the `preload` feature; otherwise it is `degraded` and warns. |
| `downloadURL` | Supported as a guest-side anchor download; `headers` is rejected and no download lifecycle events are exposed. |
| `partition` | Unsupported; CEF sessions are process-wide and the attribute is ignored with a warning. |
| `nodeintegration`, `nodeintegrationinsubframes`, `plugins`, `httpreferrer`, `disablewebsecurity`, `webpreferences`, `enableblinkfeatures`, `disableblinkfeatures` | Unsupported; read and ignored with a warning. |
| `printToPDF`, `capturePage`, `clearHistory`, `isCrashed`, `inspectSharedWorker`, `inspectServiceWorker`, `showDefinitionForSelection` | Unsupported; calls reject or warn instead of silently degrading. |

## Rust API

```rust
use tauri_plugin_cef_webview::CefWebviewExt;

#[tauri::command]
fn highlight(app: tauri::AppHandle) -> tauri::Result<()> {
  if let Some(webview) = app.cef_webviews().get("news") {
    webview.insert_css("body { outline: 2px solid red }")?;
    webview.eval("console.log('hello from Rust')")?;
  }
  Ok(())
}
```

`Registry::get` returns a handle with `label`, `inner`, `eval`, `insert_css`, `remove_inserted_css`, `navigate`, `reload`, `open_devtools`, `set_rect`, `set_visible` and `close`. `Registry::capabilities` returns the same frozen matrix the element sees.

Global scripts and styles for every embedded webview:

```rust
tauri_plugin_cef_webview::init_with(
  tauri_plugin_cef_webview::Config::default()
    .js("document.documentElement.dataset.embedded = 'true'")
    .css("body { font-family: system-ui; }"),
)
```

Events reach the frontend as native Tauri events named `cef-webview://event`:

```rust
use tauri::Listener;

app.listen("cef-webview://event", |event| {
  println!("{}", event.payload());
});
```

Payload shape: `{ label, event, args }`, where `event` is the DOM event name and `args` its payload array.

## Off-screen rendering

By default the child webview is a native window drawn above the page. Enable the
`offscreen` feature and the plugin renders the child into a canvas inside the
`<webview>` element instead, so host CSS (`z-index`, `transform`, clipping)
applies to it and page scrollbars can cover it.

```toml
# Cargo.toml
tauri-plugin-cef-webview = { version = "0.4", features = [ "offscreen" ] }
```

```rust
tauri::Builder::default()
  .runtime(tauri_plugin_cef_webview::cef_runtime())
  .plugin(tauri_plugin_cef_webview::init_with(
    tauri_plugin_cef_webview::Config::default().offscreen(true),
  ))
```

`cef_runtime()` is the CEF runtime with `windowless_rendering_enabled` set, which
CEF requires for off-screen browsers. The setting is global, so it must be in
place before the application starts; the plugin cannot enable it afterwards.

When `Config::offscreen(true)` is used in a build without the `offscreen`
feature, the plugin keeps working with native child views; the capability
matrix reports the renderer as `degraded` and the element warns once.

The element keeps the same API. Behind it:

* CEF paints BGRA frames on its UI thread; the plugin keeps the latest frame and
  a list of dirty rectangles.
* The host page polls `plugin:cef-webview|frame` at ~60 fps and `putImageData`s
  only what changed into a canvas that fills the element.
* Pointer, wheel, keyboard and IME events go back through `sendInputEvent` and
  the CEF browser host. A transparent textarea overlays the canvas to receive
  focus and native IME composition, and CEF's cursor changes are applied to it.

Trade-offs: off-screen browsers do not use accelerated compositing, so heavy
pages animate less smoothly than native child webviews, and browser popups
(`<select>`, context menus) are not drawn into the frame yet. Leave the setting
off for pages that need native-quality scrolling.

## How it works

* The plugin registers `element.js` as a Tauri initialization script, so it runs at document start before any page script, including in windows created from `tauri.conf.json`.
* The element talks to the plugin through Tauri IPC (`plugin:cef-webview|*` commands): `create`, `set_rect`, `set_visible`, `destroy`, `call`, `capabilities` and the per-operation commands.
* The plugin injects `guest.js` into every child webview. It reports events the CEF runtime does not surface, applies zoom, mute and editing, and provides the `ipcRenderer` shim.
* Guest events are batched into a `cef-webview://event/` custom-scheme navigation every 16ms. The plugin cancels that navigation in `on_navigation` and forwards the batch to the application page. The bridge is main-frame only.
* `js`/`css` from `Config` and from element attributes are registered as CEF initialization scripts, so they apply on every navigation without flashing.
* The plugin refuses to create a webview from a child webview, because the host element API is injected into children too.

## Limitations

* The native webview is drawn above the page. CSS `transform`, `opacity`, `border-radius`, `overflow: hidden` clipping and `z-index` stacking do not affect it. An element that must be covered cannot be placed over the webview. Enable the `offscreen` feature to render into the page instead.
* Position is synced on a best-effort basis; scrolling may show a few frames of lag.
* The `<webview>` tag name has no hyphen, so it cannot be registered with `customElements.define`. The plugin enhances the element in place: the DOM node stays `<webview>` and is not an instance of a custom element class.
* Only the CEF runtime (`tauri-runtime-cef`) is supported.
* Sandboxing, `partition`, Node.js integration and Blink/Chromium preferences are process-wide in CEF and cannot be configured per element.
* `did-fail-load` and crash reporting are unavailable: the runtime does not deliver load errors or renderer termination.

## TypeScript

`src/types.ts` mirrors the element API for TypeScript users:

```ts
import type { WebviewElement } from 'tauri-cef-webview'

const webview = document.querySelector('webview') as WebviewElement
await webview.loadURL('https://example.com/')
```

The package exports types only; the runtime is injected by the plugin.
