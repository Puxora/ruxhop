//! Synchronous C bridge, called from a dedicated Swift actor. Each handle owns its runtime.
use crate::{Disk, Engine};
use anyhow::{Context, Result, ensure};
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
}
#[derive(Deserialize)]
struct Options {
    dir: PathBuf,
    inbox: PathBuf,
    internet: bool,
    roster: Option<Group>,
}
impl Mobile {
    fn open(key: [u8; 32], config: &[u8]) -> Result<Self> {
        let opts: Options = serde_json::from_slice(config)?;
        if let Some(g) = opts.roster {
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
        Ok(Self { runtime, engine })
    }
    fn call(&self, input: &[u8]) -> Result<Value> {
        let args: Value = serde_json::from_slice(input)?;
        match args["op"].as_str() {
            #[cfg(not(target_os = "ios"))]
            Some("center") => self
                .runtime
                .block_on(self.engine.directory_action(args["request"].clone())),
            Some("send") => {
                let value = |k: &str| args[k].as_str().context("file");
                let path = Path::new(value("path")?);
                let name = value("name")?;
                self.runtime
                    .block_on(self.engine.send(value("id")?, path, name))?;
                Ok(self.engine.view())
            }
            Some("roster") => Ok(json!({"roster":self.engine.lock().disk.group})),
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
