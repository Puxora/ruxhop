//! Register only in the current user's environment. Never expand variables in the saved value.
use anyhow::{Context, Result, ensure};
use std::path::Path;

fn append_bin(value: &str, folder: &str, expandable: bool) -> Result<Option<String>> {
    ensure!(!folder.is_empty() && !folder.contains(';'), "path");
    let folder = normalize(folder, false);
    if value
        .split(';')
        .any(|part| normalize(part, expandable).eq_ignore_ascii_case(&folder))
    {
        return Ok(None);
    }
    let separator = if value.is_empty() || value.ends_with(';') {
        ""
    } else {
        ";"
    };
    let new = format!("{value}{separator}{folder}");
    ensure!(new.encode_utf16().count() < 32767, "path");
    Ok(Some(new))
}

fn normalize(item: &str, expandable: bool) -> String {
    let mut s = item.trim().trim_matches('"').to_string();
    if expandable
        && let Some((name, suffix)) = s.strip_prefix('%').and_then(|v| v.split_once('%'))
        && let Ok(base) = std::env::var(name)
    {
        s = format!("{base}{suffix}");
    }
    s.replace('/', "\\").trim_end_matches('\\').to_owned()
}

pub(super) fn register(bin: &Path) -> Result<()> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE,
    };
    use winreg::{
        RegKey, RegValue,
        enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_EXPAND_SZ, REG_SZ},
    };
    let root = RegKey::predef(HKEY_CURRENT_USER);
    let key = root.open_subkey_with_flags("Environment", KEY_READ)?;
    let (value, kind) = match key.get_raw_value("Path") {
        Ok(v) => {
            ensure!(
                matches!(v.vtype, REG_EXPAND_SZ | REG_SZ) && v.bytes.len() % 2 == 0,
                "path"
            );
            let wide = v
                .bytes
                .as_chunks::<2>()
                .0
                .iter()
                .copied()
                .map(u16::from_le_bytes)
                .collect::<Vec<_>>();
            (
                String::from_utf16(&wide)?.trim_end_matches('\0').to_owned(),
                v.vtype,
            )
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (String::new(), REG_EXPAND_SZ),
        Err(e) => return Err(e.into()),
    };
    let folder = bin.to_str().context("file")?;
    let Some(path) = append_bin(&value, folder, kind == REG_EXPAND_SZ)? else {
        return Ok(());
    };
    let key = root.open_subkey_with_flags("Environment", KEY_WRITE)?;
    let bytes = path
        .encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect();
    key.set_raw_value("Path", &RegValue { bytes, vtype: kind })?;
    let msg = "Environment\0".encode_utf16().collect::<Vec<_>>();
    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            0,
            msg.as_ptr() as isize,
            SMTO_ABORTIFHUNG,
            1000,
            std::ptr::null_mut(),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registration_is_idempotent_and_keeps_raw_user_path() {
        let bin = r"C:\Users\用户 Name\RuxHop\bin";
        let before = r"%USERPROFILE%\Other;D:\bin;";
        let after = append_bin(before, bin, true).unwrap().unwrap();
        assert_eq!(after, format!("{before}{bin}"));
        for value in [
            after.as_str(),
            r#" "c:/Users/用户 Name/RuxHop/BIN/" ;D:\bin"#,
        ] {
            assert_eq!(append_bin(value, bin, true).unwrap(), None);
        }
        assert_eq!(append_bin("", bin, false).unwrap().as_deref(), Some(bin));
        assert!(append_bin("", "D:\\bad;folder", true).is_err());
        let root = std::env::var("SystemRoot").unwrap();
        let expanded = format!(r"{root}\RuxHop\bin");
        assert_eq!(
            append_bin(r"%SystemRoot%\RuxHop\bin", &expanded, true).unwrap(),
            None
        );
    }
}
