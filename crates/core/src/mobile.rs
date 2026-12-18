//! Synchronous C bridge, used by the native mobile clients. Each handle owns its runtime.
use crate::{Disk, Engine, directory::Directory};
use anyhow::{Context, Result, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD as B64};
use ruxhop_wire::Group;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    ffi::{CStr, CString, c_char},
    path::{Path, PathBuf},
    ptr,
    sync::Arc,
};
use tokio::runtime::Runtime;
use zeroize::Zeroizing;

pub struct Mobile {
    runtime: Runtime,
    engine: Arc<Engine>,
    send_slots: tokio::sync::Semaphore,
}
#[derive(Deserialize)]
struct Options {
    dir: PathBuf,
    inbox: PathBuf,
    internet: bool,
    roster: Option<Group>,
    center: Option<Directory>,
    #[serde(default)]
    share: bool,
}
impl Mobile {
    fn open(key: [u8; 32], config: &[u8]) -> Result<Self> {
        let opts: Options = serde_json::from_slice(config)?;
        // The extension has its own container. Never resurrect an old account
        // or merge local membership into a server-issued directory.
        if opts.share {
            ensure!(opts.center.is_some() ^ opts.roster.is_some(), "unknown");
        }
        if let Some(center) = opts.center {
            ensure!(opts.roster.is_none(), "invalid");
            center.check(&iroh::SecretKey::from_bytes(&key).public().to_string())?;
            std::fs::create_dir_all(&opts.dir)?;
            Disk {
                center: Some(center),
                ..Default::default()
            }
            .save(&opts.dir)?;
        } else if let Some(g) = opts.roster {
            g.check(&g.owner)?;
            ensure!(
                g.member(&iroh::SecretKey::from_bytes(&key).public().to_string())
                    .is_some(),
                "unknown"
            );
            std::fs::create_dir_all(&opts.dir)?;
            Disk {
                group: Some(g),
                ..Default::default()
            }
            .save(&opts.dir)?;
        }
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()?;
        let engine = runtime.block_on(Engine::open(key, opts.dir, opts.inbox, opts.internet))?;
        if opts.share && engine.lock().disk.center.is_some() {
            // Recheck revocation before exposing recipients to the share sheet.
            // A disconnected extension may only use a still-valid directory.
            if let Err(err) = runtime.block_on(engine.directory_action(json!({"op":"list"})))
                && (err.to_string() != "centerOffline" || !engine.lock().authorized())
            {
                runtime.block_on(engine.close());
                return Err(err);
            }
        }
        Ok(Self {
            runtime,
            engine,
            send_slots: tokio::sync::Semaphore::new(3),
        })
    }
    fn call(&self, input: &[u8]) -> Result<Value> {
        let args: Value = serde_json::from_slice(input)?;
        match args["op"].as_str() {
            Some("center") => self
                .runtime
                .block_on(self.engine.directory_action(args["request"].clone())),
            Some("clipboardSend") => {
                let kind = args["kind"].as_str().context("invalid")?;
                let bytes = match kind {
                    "text/plain" => args["text"]
                        .as_str()
                        .context("invalid")?
                        .as_bytes()
                        .to_vec(),
                    "image/png" => {
                        let data = args["data"].as_str().context("invalid")?;
                        ensure!(
                            data.len() as u64 <= ruxhop_wire::MAX_CLIPBOARD_IMAGE * 4 / 3 + 4,
                            "limit"
                        );
                        B64.decode(data)?
                    }
                    _ => anyhow::bail!("invalid"),
                };
                let dim = |k: &str| args[k].as_u64().and_then(|n| u32::try_from(n).ok());
                let _guard = self.runtime.enter();
                self.engine
                    .broadcast_clipboard(kind, bytes, dim("width"), dim("height"), None)?;
                Ok(self.engine.view())
            }
            Some("clipboardImage") => {
                let entry = self.runtime.block_on(
                    self.engine
                        .fetch_clipboard_entry(args["id"].as_str().context("invalid")?),
                )?;
                ensure!(entry.kind == "image/png", "invalid");
                Ok(json!({"data":B64.encode(entry.data.context("missing")?)}))
            }
            Some("send") => {
                let value = |k: &str| args[k].as_str().context("file");
                let path = Path::new(value("path")?);
                let name = value("name")?;
                let batch = args
                    .get("batch")
                    .map(|v| serde_json::from_value(v.clone()))
                    .transpose()?;
                let _slot = self.runtime.block_on(self.send_slots.acquire())?;
                self.runtime.block_on(self.engine.send_with_batch(
                    value("id")?,
                    path,
                    name,
                    Some(path),
                    batch,
                ))?;
                Ok(self.engine.view())
            }
            Some("roster") => {
                let state = self.engine.lock();
                Ok(if !state.authorized() {
                    json!({})
                } else if let Some(center) = &state.disk.center {
                    json!({"center":center})
                } else {
                    json!({"roster":state.disk.group})
                })
            }
            _ => {
                let _guard = self.runtime.enter();
                self.engine.action(args)
            }
        }
    }
}
/// # Safety
/// key points to 32 readable bytes. config is NUL-terminated UTF-8 JSON.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ruxhop_open(key: *const u8, config: *const c_char) -> *mut Mobile {
    if key.is_null() || config.is_null() {
        return ptr::null_mut();
    }
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let secret = Zeroizing::new(unsafe { *key.cast::<[u8; 32]>() });
        let input = unsafe { CStr::from_ptr(config) }.to_bytes();
        match Mobile::open(*secret, input) {
            Ok(m) => Box::into_raw(Box::new(m)),
            Err(_) => ptr::null_mut(),
        }
    }))
    .unwrap_or(ptr::null_mut())
}
/// # Safety
/// handle must be live. command must be NUL-terminated. Free result once with ruxhop_free.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ruxhop_call(handle: *mut Mobile, command: *const c_char) -> *mut c_char {
    if handle.is_null() || command.is_null() {
        return ptr::null_mut();
    }
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let app = unsafe { &*handle };
        let result = app.call(unsafe { CStr::from_ptr(command) }.to_bytes());
        let value = match result {
            Ok(value) => json!({"code":0,"message":"","data":value}),
            Err(e) => json!({"code":1,"message":Engine::public_error(&e),"data":{}}),
        };
        CString::new(value.to_string()).unwrap().into_raw()
    }))
    .unwrap_or(ptr::null_mut())
}
/// # Safety
/// string is null or a result of ruxhop_call, not previously freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ruxhop_free(string: *mut c_char) {
    if !string.is_null() {
        drop(unsafe { CString::from_raw(string) })
    }
}
/// # Safety
/// No other operation may use this handle during or after shutdown.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ruxhop_close(handle: *mut Mobile) {
    if handle.is_null() {
        return;
    }
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let app = unsafe { Box::from_raw(handle) };
        app.runtime.block_on(app.engine.close());
    }));
}
#[test]
fn bridge_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let config = CString::new(
        json!({"dir":dir.path(),"inbox":dir.path().join("inbox"),"internet":false}).to_string(),
    )
    .unwrap();
    let key = crate::new_secret();
    unsafe {
        let h = ruxhop_open(key.as_ptr(), config.as_ptr());
        assert!(!h.is_null());
        for cmd in [
            c"{\"op\":\"create\",\"name\":\"phone\",\"kind\":\"phone\"}",
            c"{\"op\":\"invite\"}",
            c"{\"op\":\"roster\"}",
        ] {
            let result = ruxhop_call(h, cmd.as_ptr());
            assert!(!result.is_null());
            let v: Value = serde_json::from_slice(CStr::from_ptr(result).to_bytes()).unwrap();
            ruxhop_free(result);
            assert_eq!(v["code"], 0);
        }
        ruxhop_close(h);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{now, token};

    #[test]
    fn account_share_snapshot_and_local_sign_out_do_not_mix() {
        let key = crate::new_secret();
        let root = tempfile::tempdir().unwrap();
        let options = json!({"dir":root.path().join("main"),"inbox":root.path().join("files"),"internet":false});
        let phone = Mobile::open(key, options.to_string().as_bytes()).unwrap();
        phone
            .call(br#"{"op":"create","name":"Local","kind":"phone"}"#)
            .unwrap();
        let local = phone.call(br#"{"op":"roster"}"#).unwrap()["roster"].clone();
        let id = phone.engine.id();
        let desk = iroh::SecretKey::from_bytes(&crate::new_secret())
            .public()
            .to_string();
        let directory = json!({
            "account":"test","url":"http://127.0.0.1:0","registration":token(),"expires":now()+180,
            "members":[{"name":"iPhone","kind":"phone","id":id,"last":now(),"until":0},
                       {"name":"Desktop","kind":"desktop","id":desk,"last":now(),"until":0}]
        });
        phone
            .engine
            .update_directory(serde_json::from_value(directory).unwrap())
            .unwrap();
        let saved = phone.call(br#"{"op":"roster"}"#).unwrap();
        assert!(saved.get("roster").is_none());
        assert_eq!(saved["center"]["account"], "test");
        let mut config = json!({"dir":root.path().join("share"),"inbox":root.path().join("inbox"),
                             "share":true,"internet":false,"center":saved["center"]});
        let open = |value: &Value, secret| Mobile::open(secret, value.to_string().as_bytes());
        let extension = open(&config, key).unwrap();
        let view = extension.call(br#"{"op":"view"}"#).unwrap();
        assert_eq!(view["devices"][0]["id"], desk);
        assert_eq!(view["center"]["disconnected"], true);
        extension.runtime.block_on(extension.engine.close());
        assert!(open(&config, crate::new_secret()).is_err());
        config["roster"] = local.clone();
        assert!(open(&config, key).is_err());
        config["roster"] = Value::Null;
        config["center"]["expires"] = json!(now() - 1);
        assert!(open(&config, key).is_err());
        phone.engine.block_directory();
        assert_eq!(phone.call(br#"{"op":"roster"}"#).unwrap(), json!({}));
        phone
            .call(br#"{"op":"center","request":{"op":"leave"}}"#)
            .unwrap();
        assert_eq!(phone.call(br#"{"op":"roster"}"#).unwrap()["roster"], local);
        phone.runtime.block_on(phone.engine.close());
    }

    #[test]
    fn explicit_phone_clipboard_text_and_image_roundtrip() {
        let root = tempfile::tempdir().unwrap();
        let config = json!({"dir":root.path(),"inbox":root.path().join("files"),"internet":false});
        let phone = Mobile::open(crate::new_secret(), config.to_string().as_bytes()).unwrap();
        phone
            .call(br#"{"op":"create","name":"Local","kind":"phone"}"#)
            .unwrap();
        let view = phone
            .call(br#"{"op":"clipboardSend","kind":"text/plain","text":"sample"}"#)
            .unwrap();
        assert_eq!(view["clipboard"][0]["text"], "sample");
        let data = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jRZkAAAAASUVORK5CYII=";
        let command =
            json!({"op":"clipboardSend","kind":"image/png","width":1,"height":1,"data":data});
        let image = phone.call(command.to_string().as_bytes()).unwrap();
        let item = image["clipboard"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["hasImage"] == true)
            .unwrap();
        let get = json!({"op":"clipboardImage","id":item["id"]});
        assert_eq!(
            phone.call(get.to_string().as_bytes()).unwrap()["data"],
            data
        );
        phone.runtime.block_on(phone.engine.close());
    }
}
