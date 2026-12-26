//! API 22 Kit exports, object handles, ArkUI content and native libraries.
mod catalog;
use anyhow::{Context, Result, ensure};
pub use catalog::{KITS, VIEWS};
use maui_plugin::{Services, host::Adapter};
use serde::Deserialize;
pub use serde_json::{Value, json};
use std::{cell::Cell, rc::Rc};

/// The SDK interface for one MAUI application.
#[derive(Clone)]
pub struct Ohos {
    events: Rc<maui_plugin::host::EventReader>,
    host: Adapter,
    next: Rc<Cell<u64>>,
}
pub fn register(s: &mut Services) -> Result<(), &'static str> {
    let service = Ohos {
        events: Default::default(),
        host: s.adapter()?,
        next: Default::default(),
    };
    s.register(Rc::new(service)).map_err(|_| "duplicate Ohos")
}

fn encode(value: Value, next: &mut usize) -> Value {
    *next += 1;
    let id = *next;
    match value {
        Value::Object(map)
            if map.len() == 1 && map.get("$ohosView").is_some_and(Value::is_array) =>
        {
            let view = &map["$ohosView"];
            *next += 1;
            json!([
                "view",
                id,
                view[0],
                ["data", *next, view[1]],
                0,
                view[1].as_array().map_or(0, Vec::len)
            ])
        }
        Value::Object(map)
            if map.len() == 1 && map.get("$ohosMap").is_some_and(Value::is_array) =>
        {
            let pairs = map["$ohosMap"]
                .as_array()
                .unwrap()
                .iter()
                .map(|pair| json!([encode(pair[0].clone(), next), encode(pair[1].clone(), next)]))
                .collect::<Vec<_>>();
            json!(["map", id, pairs])
        }
        Value::Object(map) if map.len() == 1 && map.contains_key("$ohosBytes") => {
            json!(["data", id, map["$ohosBytes"]])
        }
        Value::Object(map)
            if map.len() == 1 && map.get("$ohosSet").is_some_and(Value::is_array) =>
        {
            json!([
                "set",
                id,
                map["$ohosSet"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .cloned()
                    .map(|v| encode(v, next))
                    .collect::<Vec<_>>()
            ])
        }
        Value::Array(array) => json!([
            "array",
            id,
            array
                .into_iter()
                .map(|v| encode(v, next))
                .collect::<Vec<_>>()
        ]),
        Value::Object(map) if map.len() == 1 && map.contains_key("$ohos") => map["$ohos"].clone(),
        Value::Object(map) => json!([
            "record",
            id,
            map.into_iter()
                .map(|(k, v)| (k, encode(v, next)))
                .collect::<serde_json::Map<_, _>>()
        ]),
        Value::Number(ref n)
            if n.as_i64()
                .is_some_and(|v| v.unsigned_abs() > 9_007_199_254_740_991)
                || n.as_u64().is_some_and(|v| v > 9_007_199_254_740_991) =>
        {
            json!(["bigint", n.to_string()])
        }
        v => v,
    }
}
fn unpack(value: Value) -> Value {
    match value[0].as_str() {
        Some("set") => Ohos::set(
            value[1]
                .as_array()
                .into_iter()
                .flatten()
                .cloned()
                .map(unpack)
                .collect(),
        ),
        Some("array") => Value::Array(
            value[1]
                .as_array()
                .into_iter()
                .flatten()
                .cloned()
                .map(unpack)
                .collect(),
        ),
        Some("record") => Value::Object(
            value[1]
                .as_object()
                .into_iter()
                .flat_map(|m| m.iter())
                .map(|(k, v)| (k.clone(), unpack(v.clone())))
                .collect(),
        ),
        Some("map") => json!({"$ohosMap":
            value[1]
                .as_array()
                .into_iter()
                .flatten()
                .map(|pair| json!([unpack(pair[0].clone()), unpack(pair[1].clone())]))
                .collect::<Vec<_>>()
        }),
        Some("buffer") if value[1] == "ArrayBuffer" => json!({"$ohosBytes":value[2]}),
        Some("buffer") => json!({"$ohosView":[value[1], value[2]]}),
        Some("undefined" | "bigint" | "date" | "handle") => wire(value),
        _ => value,
    }
}
fn wire(value: Value) -> Value {
    json!({"$ohos":value})
}
/// A handle or nested SDK namespace, bound to this app's Ability.
#[derive(Clone)]
pub struct Target {
    host: Adapter,
    path: Value,
}
#[derive(Debug, Deserialize)]
pub struct Event {
    #[serde(rename = "needsReply")]
    pub needs_reply: bool,
    pub sequence: u64,
    pub name: String,
    pub args: Vec<Value>,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CloseReason {
    Closed,
    Detached,
}
#[derive(Debug)]
pub struct Response {
    pub result: Value,
    pub mutations: Value,
    pub completion: Vec<Value>,
}
impl Ohos {
    pub async fn can_i_use(&self, name: &str) -> Result<bool> {
        Ok(self.host.call("canIUse", vec![json!(name)]).await?)
    }
    pub fn module(&self, name: &str) -> Target {
        Target {
            host: self.host.clone(),
            path: json!(["module", name, []]),
        }
    }
    pub fn kit(&self, name: &str) -> Result<Target> {
        let key = format!("@kit.{}", name.trim_start_matches("@kit."));
        ensure!(KITS.contains(&key.as_str()), "unknown Kit {name}");
        Ok(self.module(&key))
    }
    pub fn context(&self) -> Target {
        Target {
            host: self.host.clone(),
            path: json!(["context"]),
        }
    }
    pub fn host_value(&self, name: &str) -> Target {
        Target {
            host: self.host.clone(),
            path: json!(["host", name]),
        }
    }
    pub fn handle(&self, v: &Value) -> Result<Target> {
        ensure!(v["$ohos"][0] == "handle", "expected an object reference");
        Ok(Target {
            host: self.host.clone(),
            path: v["$ohos"].clone(),
        })
    }
    pub async fn device_brand(&self) -> Result<String> {
        Ok(serde_json::from_value(
            self.kit("BasicServicesKit")?
                .member("deviceInfo")
                .get("brand")
                .await?,
        )?)
    }
    pub async fn cache_files(&self) -> Result<Vec<String>> {
        let dir = self.context().get("cacheDir").await?;
        Ok(serde_json::from_value(
            self.kit("CoreFileKit")?
                .member("fileIo")
                .call("listFile", vec![dir])
                .await?,
        )?)
    }
    /// Pass raw bytes to an API taking an ArrayBuffer.
    pub fn buffer(bytes: &[u8]) -> Value {
        json!({"$ohosBytes":bytes})
    }
    pub fn set(values: Vec<Value>) -> Value {
        json!({"$ohosSet":values})
    }
    pub fn map(pairs: Vec<(Value, Value)>) -> Value {
        json!({"$ohosMap":pairs})
    }
    pub fn undefined() -> Value {
        wire(json!(["undefined"]))
    }
    pub fn date(unix_millis: i64) -> Value {
        wire(json!(["date", unix_millis]))
    }
    pub fn bigint(value: impl ToString) -> Value {
        wire(json!(["bigint", value.to_string()]))
    }
    pub fn bytes(bytes: &[u8]) -> Value {
        json!({"$ohosView":["Uint8Array",bytes]})
    }
    /// A one-shot SDK completion callback. Its arguments appear in Response::completion.
    pub fn completion() -> Value {
        wire(json!(["completion"]))
    }
    pub async fn buffer_writer(&self) -> Result<BufferWriter> {
        let raw = self.context().execute("bufferWriter", "", vec![]).await?;
        Ok(BufferWriter(self.handle(&raw.result)?))
    }
    pub fn callback(&self, name: &str, asynchronous: bool, default: Value) -> Value {
        wire(json!([
            "callback",
            name,
            if asynchronous { "async" } else { "sync" },
            encode(default, &mut 0)
        ]))
    }
    pub async fn next_event(&self) -> Result<Event> {
        let host = self.host.clone();
        let mut e: Event = serde_json::from_value(
            self.events
                .next(|| Box::pin(async move { host.call("next", vec![]).await }))
                .await?,
        )?;
        e.args = e.args.into_iter().map(unpack).collect();
        Ok(e)
    }
    pub async fn reply(&self, event: &Event, value: Value) -> Result<()> {
        ensure!(
            event.needs_reply,
            "Synchronous callbacks have already returned"
        );
        Ok(self
            .host
            .call("reply", vec![event.sequence.into(), encode(value, &mut 0)])
            .await?)
    }
    pub async fn forget(&self, name: &str) -> Result<()> {
        Ok(self.host.call("forget", vec![name.into()]).await?)
    }
    pub async fn view(&self, component: &str, options: Value) -> Result<Content> {
        let (module, name) = component
            .split_once('#')
            .context("use component/text#Text or another key from VIEWS")?;
        let view = self.module(module).member(name);
        let target = self.handle(&view.execute("view", "", vec![options]).await?.result)?;
        self.next.set(self.next.get() + 1);
        Ok(Content {
            target,
            id: self.next.get().to_string(),
            #[cfg(target_env = "ohos")]
            overlay: Default::default(),
        })
    }
    pub async fn text(&self, text: &str) -> Result<Content> {
        self.view("component/text#Text", json!({"args":[text]}))
            .await
    }
}
/// A native synchronous PCM callback. Data is queued ahead of the system callback.
pub struct BufferWriter(Target);
impl BufferWriter {
    pub fn argument(&self) -> Value {
        self.0.argument()
    }
    pub async fn enqueue(&self, packet: &[u8]) -> Result<()> {
        self.0
            .host
            .transfer("enqueue", vec![self.0.path.clone()], packet)
            .await?;
        Ok(())
    }
    pub async fn queued_bytes(&self) -> Result<usize> {
        Ok(serde_json::from_value(self.0.get("queuedBytes").await?)?)
    }
    pub async fn close(self) -> Result<()> {
        let closed = self.0.call("close", vec![]).await;
        self.0.release().await?;
        closed.map(|_| ())
    }
}
impl Target {
    pub fn member(&self, name: &str) -> Self {
        let mut path = self.path.clone();
        if path[0] == "module" {
            path[2].as_array_mut().unwrap().push(json!(name))
        } else {
            path = json!(["child", path, name]);
        }
        Self {
            host: self.host.clone(),
            path,
        }
    }
    pub fn argument(&self) -> Value {
        wire(self.path.clone())
    }
    pub async fn get(&self, key: &str) -> Result<Value> {
        Ok(self.execute("get", key, vec![]).await?.result)
    }
    pub async fn set(&self, key: &str, value: Value) -> Result<()> {
        self.execute("set", key, vec![value]).await?;
        Ok(())
    }
    pub async fn snapshot(&self) -> Result<Value> {
        Ok(self.execute("snapshot", "", vec![]).await?.result)
    }
    pub async fn call(&self, name: &str, params: Vec<Value>) -> Result<Value> {
        Ok(self.execute("call", name, params).await?.result)
    }
    pub async fn construct(&self, params: Vec<Value>) -> Result<Value> {
        Ok(self.execute("new", "", params).await?.result)
    }
    pub async fn execute(&self, op: &str, key: &str, params: Vec<Value>) -> Result<Response> {
        self.dispatch(op, key, params, Value::Null).await
    }
    /// Register a listener and retain its identity for automatic removal on forget or detach.
    pub async fn listen(
        &self,
        add: &str,
        remove: &str,
        params: Vec<Value>,
        listener: usize,
        removal_indices: &[usize],
    ) -> Result<Response> {
        ensure!(
            listener < params.len() && removal_indices.iter().all(|&i| i < params.len()),
            "Invalid listener argument"
        );
        self.dispatch(
            "call",
            add,
            params,
            json!([remove, removal_indices, listener]),
        )
        .await
    }
    pub async fn apply(&self, params: Vec<Value>) -> Result<Value> {
        Ok(self.execute("apply", "", params).await?.result)
    }
    pub async fn optional(&self, key: &str) -> Result<Value> {
        Ok(self.execute("optional", key, vec![]).await?.result)
    }
    async fn dispatch(
        &self,
        op: &str,
        key: &str,
        params: Vec<Value>,
        registration: Value,
    ) -> Result<Response> {
        let mut next = 0;
        let arguments = params
            .into_iter()
            .map(|v| encode(v, &mut next))
            .collect::<Vec<_>>();
        let response: Value = self
            .host
            .call(
                "dispatch",
                vec![json!([op, self.path, key, arguments, registration])],
            )
            .await?;
        Ok(Response {
            result: unpack(response[0].clone()),
            mutations: response[1].clone(),
            completion: response[2]
                .as_array()
                .into_iter()
                .flatten()
                .cloned()
                .map(unpack)
                .collect(),
        })
    }
    pub async fn release(self) -> Result<()> {
        if self.path[0] == "handle" {
            self.host
                .call::<()>("release", vec![json!([self.path[1], self.path[2]])])
                .await?;
        }
        Ok(())
    }
}
pub struct Content {
    target: Target,
    id: String,
    #[cfg(target_env = "ohos")]
    overlay: std::cell::OnceCell<maui::NativeOverlay>,
}
impl Content {
    pub fn argument(&self) -> Value {
        self.target.argument()
    }
    pub async fn open_page(&self) -> Result<Page> {
        self.target
            .host
            .call::<()>("open", vec![json!(self.id), self.target.path.clone()])
            .await?;
        Ok(Page {
            host: self.target.host.clone(),
            id: self.id.clone(),
        })
    }
    /// Embeds this ArkUI component in the bounds allocated by MAUI.
    /// The view hides automatically when removed from the layout.
    #[cfg(target_env = "ohos")]
    pub fn element(&self) -> impl maui::IntoElement + use<> {
        self.overlay
            .get_or_init(|| {
                let target = self.target.clone();
                let id = self.id.clone();
                maui::NativeOverlay::new(move |placement| {
                    let target = target.clone();
                    let id = id.clone();
                    async move {
                        if let Some(p) = placement {
                            let _ = target
                                .host
                                .call::<()>(
                                    "place",
                                    vec![
                                        json!(id),
                                        target.path,
                                        json!(p.frame()),
                                        json!(p.local_clip()),
                                        json!(p.layer),
                                    ],
                                )
                                .await;
                        } else {
                            let _ = target.host.call::<()>("hide", vec![json!(id)]).await;
                        }
                    }
                })
            })
            .clone()
    }
    pub async fn place(&self, rect: [f32; 4]) -> Result<()> {
        ensure!(
            rect.iter().all(|n| n.is_finite()) && rect[2] >= 0. && rect[3] >= 0.,
            "invalid bounds"
        );
        Ok(self
            .target
            .host
            .call(
                "place",
                vec![json!(self.id), self.target.path.clone(), json!(rect)],
            )
            .await?)
    }
    pub async fn hide(&self) -> Result<()> {
        #[cfg(target_env = "ohos")]
        if let Some(overlay) = self.overlay.get() {
            overlay.hide();
        }
        Ok(self.target.host.call("hide", vec![json!(self.id)]).await?)
    }
    pub async fn dispose(self) -> Result<()> {
        self.hide().await?;
        self.target.release().await
    }
}
pub struct Page {
    host: Adapter,
    id: String,
}
impl Page {
    pub async fn close(&self) -> Result<()> {
        Ok(self.host.call("close", vec![json!(self.id)]).await?)
    }
    pub async fn closed(self) -> Result<CloseReason> {
        Ok(self.host.call("closed", vec![json!(self.id)]).await?)
    }
}

#[cfg(target_env = "ohos")]
pub mod native {
    //! Use the ABI of the target SDK for every native function, including variadic APIs.
    pub use libloading::{Library, Symbol};
    #[link(name = "deviceinfo_ndk.z")]
    unsafe extern "C" {
        fn OH_GetSdkApiVersion() -> i32;
    }
    pub fn sdk_version() -> i32 {
        // SAFETY: the NDK version accessor has no preconditions.
        unsafe { OH_GetSdkApiVersion() }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_sdk_value_kinds() {
        for (received, expected) in [
            (json!(["map", [[1, "a"]]]), json!(["map", 1, [[1, "a"]]])),
            (json!(["set", ["a", "b"]]), json!(["set", 1, ["a", "b"]])),
            (
                json!(["buffer", "Uint8Array", [1, 2]]),
                json!(["view", 1, "Uint8Array", ["data", 2, [1, 2]], 0, 2]),
            ),
            (json!(["undefined"]), json!(["undefined"])),
            (json!(["date", 20]), json!(["date", 20])),
            (
                json!(["bigint", "9007199254740993"]),
                json!(["bigint", "9007199254740993"]),
            ),
        ] {
            assert_eq!(encode(unpack(received), &mut 0), expected);
        }
    }
    #[test]
    fn catalog_and_arguments() {
        assert_eq!(KITS.len(), 97);
        assert!(VIEWS.contains(&"component/text#Text"));
        assert_eq!(
            encode(json!(i64::MAX), &mut 0),
            json!(["bigint", i64::MAX.to_string()])
        );
        assert_eq!(
            unpack(json!(["record",{"items":["array",[1,2]]}])),
            json!({"items":[1,2]})
        );
    }
}

/// Bindings generated from the selected OpenHarmony SDK for this target ABI.
#[cfg(all(target_env = "ohos", feature = "ndk-bindings"))]
#[allow(
    non_upper_case_globals,
    non_camel_case_types,
    non_snake_case,
    unsafe_op_in_unsafe_fn,
    clippy::all
)]
pub mod ndk {
    include!(concat!(env!("OUT_DIR"), "/ndk.rs"));
}
