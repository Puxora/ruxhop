use anyhow::{Context, Result, ensure};
use jni::{
    Env, EnvUnowned, JValue,
    errors::{LogErrorAndDefault, Result as JniResult},
    jni_sig, jni_str,
    objects::{JByteArray, JObject, JString},
    sys::{jlong, jstring},
};
use ruxhop_client::oauth::BrowserLogin;
use ruxhop_core::mobile::{Mobile, ruxhop_call, ruxhop_close, ruxhop_free};
use ruxhop_core::{CenterProxy, Engine};
use serde_json::{Value, json};
use std::{
    ffi::{CStr, CString},
    panic::{AssertUnwindSafe, catch_unwind},
    sync::Arc,
};
use tokio::runtime::Runtime;
use zeroize::Zeroizing;

struct Client {
    engine: *mut Mobile,
    browser: BrowserLogin,
    runtime: Runtime,
}

impl Drop for Client {
    fn drop(&mut self) {
        // Kotlin holds an exclusive lock while closing this handle.
        unsafe { ruxhop_close(self.engine) };
    }
}

impl Client {
    fn call(&self, command: &str) -> Result<String> {
        let command = CString::new(command)?;
        let result = unsafe { ruxhop_call(self.engine, command.as_ptr()) };
        ensure!(!result.is_null(), "failed");
        let value = unsafe { CStr::from_ptr(result).to_string_lossy().into_owned() };
        unsafe { ruxhop_free(result) };
        Ok(value)
    }

    fn authorize(&self, command: &str) -> Result<Value> {
        let args: Value = serde_json::from_str(command)?;
        let field = |key: &str| args[key].as_str().context("invalid");
        match field("op")? {
            "options" => self.runtime.block_on(self.browser.options(field("url")?)),
            "begin" => {
                let id = field("id")?;
                self.runtime.block_on(self.browser.begin(
                    id,
                    field("url")?,
                    field("provider")?,
                    None,
                ))?;
                Ok(json!({"url": self.browser.url(id)?.as_str()}))
            }
            "wait" => self.runtime.block_on(self.browser.wait(field("id")?)),
            "cancel" => {
                self.browser.cancel(field("id")?);
                Ok(json!({}))
            }
            _ => anyhow::bail!("invalid"),
        }
    }
}

fn center_proxy(env: &mut Env<'_>, bridge: &JObject<'_>) -> JniResult<CenterProxy> {
    let vm = env.get_java_vm()?;
    let bridge = env.new_global_ref(bridge)?;
    Ok(Arc::new(move |origin| {
        vm.attach_current_thread(|env| -> JniResult<Option<String>> {
            let origin = env.new_string(origin)?;
            let value = env
                .call_method(
                    &bridge,
                    jni_str!("centerProxy"),
                    jni_sig!((origin: JString) -> JString),
                    &[JValue::Object(&origin)],
                )?
                .l()?;
            if value.is_null() {
                return Ok(None);
            }
            Ok(Some(env.cast_local::<JString>(value)?.try_to_string(env)?))
        })
        .ok()
        .flatten()
    }))
}

fn response(env: &mut Env<'_>, result: Result<String>) -> JniResult<jstring> {
    let reply = result.unwrap_or_else(|error| {
        json!({"code": 1, "message": Engine::public_error(&error), "data": {}}).to_string()
    });
    env.new_string(reply).map(JString::into_raw)
}

#[cfg(target_os = "android")]
fn initialize_android_dns(env: &Env<'_>, context: &JObject<'_>) -> JniResult<()> {
    use jni::refs::Global;
    use std::sync::OnceLock;

    static DNS_CONTEXT: OnceLock<Global<JObject<'static>>> = OnceLock::new();
    if DNS_CONTEXT.get().is_none() {
        let vm = env.get_java_vm()?;
        let context = env.new_global_ref(context)?;
        DNS_CONTEXT.get_or_init(|| {
            // SAFETY: The JVM and the retained application context live for the entire process.
            unsafe {
                iroh::dns::install_android_jni_context(
                    vm.get_raw().cast(),
                    context.as_raw().cast(),
                );
            }
            context
        });
    }
    Ok(())
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_ruxhop_android_core_NativeBridge_open<'local>(
    mut unowned: EnvUnowned<'local>,
    bridge: JObject<'local>,
    _context: JObject<'local>,
    key: JByteArray<'local>,
    config: JString<'local>,
) -> jlong {
    unowned
        .with_env(|env| -> JniResult<jlong> {
            #[cfg(target_os = "android")]
            {
                initialize_android_dns(env, &_context)?;
                rustls_platform_verifier::android::init_with_env(env, _context)?;
            }

            let handle = (|| -> Result<jlong> {
                let secret = Zeroizing::new(env.convert_byte_array(&key)?);
                ensure!(secret.len() == 32, "invalid");
                let config = config.try_to_string(env)?;
                let proxy = center_proxy(env, &bridge)?;
                let runtime = tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(1)
                    .enable_all()
                    .build()?;
                let engine = Mobile::open(
                    secret.as_slice().try_into()?,
                    config.as_bytes(),
                    Some(proxy.clone()),
                )?;
                let client = Client {
                    engine: Box::into_raw(Box::new(engine)),
                    browser: BrowserLogin::with_proxy(proxy),
                    runtime,
                };
                Ok(Box::into_raw(Box::new(client)) as jlong)
            })();
            Ok(handle.unwrap_or_default())
        })
        .resolve::<LogErrorAndDefault>()
}

fn invoke<'local>(
    mut unowned: EnvUnowned<'local>,
    handle: jlong,
    command: JString<'local>,
    execute: impl FnOnce(&Client, &str) -> Result<String>,
) -> jstring {
    unowned
        .with_env(|env| {
            let result = catch_unwind(AssertUnwindSafe(|| {
                ensure!(handle != 0, "failed");
                let command = command.try_to_string(env)?;
                // The caller holds a shared lock for the duration of every command.
                execute(unsafe { &*(handle as *const Client) }, &command)
            }))
            .unwrap_or_else(|_| Err(anyhow::anyhow!("failed")));
            response(env, result)
        })
        .resolve::<LogErrorAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_ruxhop_android_core_NativeBridge_call<'local>(
    env: EnvUnowned<'local>,
    _this: JObject<'local>,
    handle: jlong,
    command: JString<'local>,
) -> jstring {
    invoke(env, handle, command, Client::call)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_ruxhop_android_core_NativeBridge_oauth<'local>(
    env: EnvUnowned<'local>,
    _this: JObject<'local>,
    handle: jlong,
    command: JString<'local>,
) -> jstring {
    invoke(env, handle, command, |client, command| {
        let data = client.authorize(command)?;
        Ok(json!({"code": 0, "message": "", "data": data}).to_string())
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_ruxhop_android_core_NativeBridge_close(
    _env: EnvUnowned<'_>,
    _this: JObject<'_>,
    handle: jlong,
) {
    if handle != 0 {
        let _ = catch_unwind(AssertUnwindSafe(|| unsafe {
            drop(Box::from_raw(handle as *mut Client));
        }));
    }
}
