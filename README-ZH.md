# OHOS

[English](https://github.com/maui-rs/ohos/blob/main/README.md) · 简体中文

在 [MAUI](https://maui.rs) 中调用鸿蒙系统 Kit、嵌入 ArkUI 组件和打开原生页面。`ohos` 是独立的鸿蒙插件。跨平台权限申请请使用 [permission_handler](https://github.com/maui-rs/permission_handler)。

## 开始使用

在 MAUI 项目目录下运行以下命令：

```sh
maui add ohos
```

跨平台项目可运行 `maui add --platforms ohos ohos`，仅在鸿蒙目标上引入此包。调用代码使用 `#[cfg(target_env = "ohos")]` 限定目标。

## 用法

在视图中通过 `cx.service` 取得插件服务。以下代码使用 MAUI 的应用上下文 `cx`。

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

成对注册和移除监听器可使用 `listen`，异步完成回调可使用 `completion`。回复事件前检查 `Event::needs_reply`。同步回调立即返回预设值，事件被读取后释放队列位置。传递 `undefined`、BigInt、Date、Map、Set 和类型化缓冲区时会保留原生类型。

## 平台与配置

支持鸿蒙 API 22 及以上版本。

可通过 `KITS` 和 `VIEWS` 查询已接入的模块和组件名称。`can_i_use` 用于检查设备能力，`context` 可访问当前 UIAbilityContext。通过 `member`、`get`、`set`、`call` 和 `construct` 操作 SDK 对象。传递对象时使用 `argument`，用完后释放句柄。

用 `callback` 注册命名回调，`next_event` 接收事件，`reply` 回复异步调用，`forget` 移除回调。使用 `view` 创建 ArkUI 内容，`place` 和 `hide` 控制嵌入位置及显示状态，`open_page` 打开全屏页面。

需要 DevEco Studio SDK。请在应用的 module.json5 中声明所需权限，并在使用较新接口前检查系统 API 级别。`native` 模块提供 SDK 版本查询和 NDK 动态库类型。

### 调用原生 C 接口

`ohos::native::sdk_version()` 返回当前系统的 API 级别。启用 `ndk-bindings` 功能后，构建脚本使用 DevEco Studio 的 SDK 和 libclang 按目标架构生成 `ohos::ndk` 声明，默认包括设备信息、日志和文件操作。使用 `OHOS_NDK_HEADERS` 和 `OHOS_NDK_LIBS` 可按需指定头文件和链接库，多个值用逗号分隔。

```sh
OHOS_NDK_HEADERS=deviceinfo.h OHOS_NDK_LIBS=deviceinfo_ndk.z maui build ohos
```

在 MAUI 视图中可以将 `content.element()` 放入布局，让组件随可用区域调整大小。
