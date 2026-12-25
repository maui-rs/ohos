# OHOS

English · [简体中文](https://github.com/maui-rs/ohos/blob/main/README-ZH.md)

Call HarmonyOS kits and embed ArkUI content in [MAUI](https://maui.rs). `ohos` is a standalone HarmonyOS plugin. For portable permission requests, see [permission_handler](https://github.com/maui-rs/permission_handler).

## Getting started

Run this command in your MAUI project directory.

```sh
maui add ohos
```

For a multiplatform app, use `maui add --platforms ohos ohos` to add the dependency only to HarmonyOS builds. Guard the calling code with `#[cfg(target_env = "ohos")]`.

## Usage

Use `cx.service` in a MAUI view to obtain the plugin service. The snippet uses the application context `cx`.

```rust
use ohos::Ohos;

let sdk = cx.service::<Ohos>().expect("ohos");
let device = sdk.kit("BasicServicesKit")?.member("deviceInfo");
let brand = device.get("brand").await?;
let content = sdk.text("Hello from ArkUI").await?;
let page = content.open_page().await?;
let result = page.closed().await;
content.dispose().await?;
println!("{brand} — {:?}", result?);
```

Use `listen` for paired registration and removal, and `completion` for callback-based asynchronous methods. Check `Event::needs_reply` before replying. Synchronous callbacks return the configured default immediately and release their queue entry when read. `undefined`, BigInt, Date, Map, Set and typed buffers preserve their native representation across calls.

## Platforms and configuration

This plugin supports HarmonyOS API 22 and later.

Use `KITS` and `VIEWS` to discover the bundled names. Call `can_i_use` for device capabilities. `context` gives access to the current UIAbilityContext. Use `member`, `get`, `set`, `call` and `construct` for SDK objects. Pass a handle with `argument` and release it after use.

`callback` registers a named callback. Consume `next_event`, reply to asynchronous calls with `reply`, then call `forget`. `view` builds ArkUI content. Use `place` and `hide` for an embedded view or `open_page` for a full-screen page.

Use the DevEco Studio SDK. Declare permissions in the app's module.json5. Check the target API level before calling newer APIs. The `native` module exposes the SDK version and dynamic library types for NDK calls.

### Call native C APIs

`ohos::native::sdk_version()` returns the current API level. Enable `ndk-bindings` to generate `ohos::ndk` declarations for the target architecture using the DevEco Studio SDK and libclang. The defaults cover device information, logging and file I/O. Set `OHOS_NDK_HEADERS` and `OHOS_NDK_LIBS` to select other headers and libraries, separated by commas.

```sh
OHOS_NDK_HEADERS=deviceinfo.h OHOS_NDK_LIBS=deviceinfo_ndk.z maui build ohos
```

Add `content.element()` to a MAUI layout to resize embedded ArkUI components with the available space.
