use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

pub const AUTOSTART_FLAG: &str = "--autostart";
pub const SEND_FLAG: &str = "--send";

pub fn parse_cli_args<I, S>(args: I) -> (bool, Vec<PathBuf>)
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut autostart = false;
    let mut paths = Vec::new();
    let mut iter = args.into_iter().skip(1);
    while let Some(arg) = iter.next() {
        let text = arg.as_ref();
        if text == AUTOSTART_FLAG {
            autostart = true;
        } else if text == SEND_FLAG
            && let Some(target) = iter.next()
        {
            let candidate = PathBuf::from(target.as_ref());
            if candidate.exists() && !paths.contains(&candidate) {
                paths.push(candidate);
            }
        }
    }
    (autostart, paths)
}

fn current_exe_string() -> Result<String> {
    let exe = std::env::current_exe().context("exe")?;
    let raw = exe.to_string_lossy();
    let clean = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
    Ok(clean.to_owned())
}

pub fn can_context_menu() -> bool {
    cfg!(windows)
}

#[cfg(windows)]
mod platform {
    use super::{AUTOSTART_FLAG, SEND_FLAG, current_exe_string};
    use anyhow::{Context, Result, bail};
    use std::{ffi::OsStr, iter::once, os::windows::ffi::OsStrExt, ptr};
    use windows_sys::Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS},
        System::Registry::{
            HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, KEY_WRITE, REG_OPTION_NON_VOLATILE,
            REG_SZ, RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegDeleteValueW, RegOpenKeyExW,
            RegQueryValueExW, RegSetValueExW,
        },
    };

    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const RUN_VALUE: &str = "RuxHop";
    const DEFAULT_SEND_LABEL: &str = "Send with RuxHop";
    const CTX_FILE_KEY: &str = r"Software\Classes\*\shell\RuxHopSend";
    const CTX_DIR_KEY: &str = r"Software\Classes\Directory\shell\RuxHopSend";

    struct RegKey(HKEY);

    impl Drop for RegKey {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    RegCloseKey(self.0);
                }
            }
        }
    }

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(once(0)).collect()
    }

    fn open_key(subkey: &str, access: u32) -> Option<RegKey> {
        let wide = to_wide(subkey);
        let mut hkey: HKEY = ptr::null_mut();
        let status = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, wide.as_ptr(), 0, access, &mut hkey) };
        if status == ERROR_SUCCESS {
            Some(RegKey(hkey))
        } else {
            None
        }
    }

    fn create_key(subkey: &str) -> Result<RegKey> {
        let wide = to_wide(subkey);
        let mut hkey: HKEY = ptr::null_mut();
        let status = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                wide.as_ptr(),
                0,
                ptr::null_mut(),
                REG_OPTION_NON_VOLATILE,
                KEY_WRITE | KEY_QUERY_VALUE,
                ptr::null(),
                &mut hkey,
                ptr::null_mut(),
            )
        };
        if status != ERROR_SUCCESS {
            bail!("save");
        }
        Ok(RegKey(hkey))
    }

    fn read_sz(key: &RegKey, value_name: &str) -> Option<String> {
        let wide_name = to_wide(value_name);
        let mut reg_type: u32 = 0;
        let mut byte_len: u32 = 0;
        let status = unsafe {
            RegQueryValueExW(
                key.0,
                wide_name.as_ptr(),
                ptr::null_mut(),
                &mut reg_type,
                ptr::null_mut(),
                &mut byte_len,
            )
        };
        if status != ERROR_SUCCESS || reg_type != REG_SZ || byte_len == 0 {
            return None;
        }
        let mut buf = vec![0u16; (byte_len as usize).div_ceil(2)];
        let status = unsafe {
            RegQueryValueExW(
                key.0,
                wide_name.as_ptr(),
                ptr::null_mut(),
                &mut reg_type,
                buf.as_mut_ptr() as *mut u8,
                &mut byte_len,
            )
        };
        if status != ERROR_SUCCESS {
            return None;
        }
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..end]))
    }

    fn write_sz(key: &RegKey, value_name: &str, value: &str) -> Result<()> {
        let wide_name = to_wide(value_name);
        let wide_val = to_wide(value);
        let status = unsafe {
            RegSetValueExW(
                key.0,
                wide_name.as_ptr(),
                0,
                REG_SZ,
                wide_val.as_ptr() as *const u8,
                (wide_val.len() * 2) as u32,
            )
        };
        if status != ERROR_SUCCESS {
            bail!("save");
        }
        Ok(())
    }

    fn delete_tree(subkey: &str) -> Result<()> {
        let wide = to_wide(subkey);
        let status = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide.as_ptr()) };
        if status != ERROR_SUCCESS && status != ERROR_FILE_NOT_FOUND {
            bail!("save");
        }
        Ok(())
    }

    pub fn autostart_enabled() -> bool {
        open_key(RUN_KEY, KEY_QUERY_VALUE)
            .and_then(|key| read_sz(&key, RUN_VALUE))
            .is_some_and(|v| !v.trim().is_empty())
    }

    pub fn set_autostart(enabled: bool) -> Result<()> {
        if enabled {
            let exe = current_exe_string()?;
            let cmd = format!("\"{exe}\" {AUTOSTART_FLAG}");
            let key = create_key(RUN_KEY)?;
            write_sz(&key, RUN_VALUE, &cmd)?;
        } else if let Some(key) = open_key(RUN_KEY, KEY_SET_VALUE) {
            let wide_name = to_wide(RUN_VALUE);
            let status = unsafe { RegDeleteValueW(key.0, wide_name.as_ptr()) };
            if status != ERROR_SUCCESS && status != ERROR_FILE_NOT_FOUND {
                bail!("save");
            }
        }
        Ok(())
    }

    pub fn context_menu_enabled() -> bool {
        let cmd_key = format!(r"{CTX_FILE_KEY}\command");
        open_key(&cmd_key, KEY_QUERY_VALUE)
            .and_then(|key| read_sz(&key, ""))
            .is_some_and(|v| !v.trim().is_empty())
    }

    pub fn set_context_menu(enabled: bool, label: &str) -> Result<()> {
        if !enabled {
            delete_tree(CTX_FILE_KEY)?;
            delete_tree(CTX_DIR_KEY)?;
            return Ok(());
        }
        let exe = current_exe_string()?;
        let icon = format!("\"{exe}\",0");
        let command = format!("\"{exe}\" {SEND_FLAG} \"%1\"");
        let clean_label = if label.trim().is_empty() {
            DEFAULT_SEND_LABEL
        } else {
            label.trim()
        };
        for root_path in [CTX_FILE_KEY, CTX_DIR_KEY] {
            let root = create_key(root_path).context("save")?;
            write_sz(&root, "", clean_label)?;
            write_sz(&root, "Icon", &icon)?;
            let cmd_path = format!(r"{root_path}\command");
            let cmd = create_key(&cmd_path).context("save")?;
            write_sz(&cmd, "", &command)?;
        }
        Ok(())
    }

    pub fn refresh_paths_if_enabled(default_label: &str) {
        if autostart_enabled() {
            let _ = set_autostart(true);
        }
        if context_menu_enabled() {
            let existing_label = open_key(CTX_FILE_KEY, KEY_QUERY_VALUE)
                .and_then(|k| read_sz(&k, ""))
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| default_label.to_owned());
            let _ = set_context_menu(true, &existing_label);
        }
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::{AUTOSTART_FLAG, current_exe_string};
    use anyhow::{Context, Result};
    use std::{fs, path::PathBuf};

    fn plist_path() -> Result<PathBuf> {
        let home = directories::BaseDirs::new()
            .context("home")?
            .home_dir()
            .to_path_buf();
        Ok(home
            .join("Library")
            .join("LaunchAgents")
            .join("app.ruxhop.desktop.plist"))
    }

    pub fn autostart_enabled() -> bool {
        plist_path().is_ok_and(|p| p.exists())
    }

    pub fn set_autostart(enabled: bool) -> Result<()> {
        let path = plist_path()?;
        if enabled {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            let exe = current_exe_string()?;
            let content = format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>app.ruxhop.desktop</string>
    <key>ProgramArguments</key>
    <array>
        <string>{exe}</string>
        <string>{AUTOSTART_FLAG}</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
</dict>
</plist>
"#
            );
            fs::write(path, content)?;
        } else if path.exists() {
            fs::remove_file(path)?;
        }
        Ok(())
    }

    pub fn context_menu_enabled() -> bool {
        false
    }

    pub fn set_context_menu(_enabled: bool, _label: &str) -> Result<()> {
        Ok(())
    }

    pub fn refresh_paths_if_enabled(_default_label: &str) {
        if autostart_enabled() {
            let _ = set_autostart(true);
        }
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod platform {
    use super::{AUTOSTART_FLAG, current_exe_string};
    use anyhow::{Context, Result};
    use std::{fs, path::PathBuf};

    fn desktop_entry_path() -> Result<PathBuf> {
        let config = directories::BaseDirs::new()
            .context("home")?
            .config_dir()
            .to_path_buf();
        Ok(config.join("autostart").join("ruxhop.desktop"))
    }

    pub fn autostart_enabled() -> bool {
        desktop_entry_path().is_ok_and(|p| p.exists())
    }

    pub fn set_autostart(enabled: bool) -> Result<()> {
        let path = desktop_entry_path()?;
        if enabled {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            let exe = current_exe_string()?;
            let content = format!(
                "[Desktop Entry]\nType=Application\nName=RuxHop\nExec=\"{exe}\" {AUTOSTART_FLAG}\nX-GNOME-Autostart-enabled=true\n"
            );
            fs::write(path, content)?;
        } else if path.exists() {
            fs::remove_file(path)?;
        }
        Ok(())
    }

    pub fn context_menu_enabled() -> bool {
        false
    }

    pub fn set_context_menu(_enabled: bool, _label: &str) -> Result<()> {
        Ok(())
    }

    pub fn refresh_paths_if_enabled(_default_label: &str) {
        if autostart_enabled() {
            let _ = set_autostart(true);
        }
    }
}

pub use platform::{
    autostart_enabled, context_menu_enabled, refresh_paths_if_enabled, set_autostart,
    set_context_menu,
};

pub fn has_valid_path(paths: &[PathBuf], candidate: &Path) -> bool {
    paths.iter().any(|p| p == candidate)
}
