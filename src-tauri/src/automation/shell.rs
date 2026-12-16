//! macOS shell integration. Only append a static user-local entry, never source a profile.
use anyhow::{Context, Result, ensure};
use std::{ffi::OsStr, fs, io::Write, path::Path};

pub(super) fn register(home: &Path, bin: &Path, shell: &str, path: &OsStr) -> Result<()> {
    if std::env::split_paths(path).any(|part| part == bin) {
        return Ok(());
    }
    let (profile, entry) = if shell.ends_with("/fish") {
        (
            home.join(".config/fish/conf.d/ruxhop.fish"),
            r#"fish_add_path --append "$HOME/.local/bin""#,
        )
    } else {
        let profile = if shell.ends_with("/bash") {
            [".bash_profile", ".bash_login", ".profile"]
                .into_iter()
                .find(|name| home.join(name).is_file())
                .unwrap_or(".bash_profile")
        } else {
            ".zprofile"
        };
        (
            home.join(profile),
            r#"case ":$PATH:" in *":$HOME/.local/bin:"*) ;; *) export PATH="${PATH:+$PATH:}$HOME/.local/bin" ;; esac"#,
        )
    };
    match profile.symlink_metadata() {
        Ok(m) => {
            ensure!(m.is_file(), "path");
            let content = fs::read_to_string(&profile)?;
            if content.lines().map(str::trim).any(|line| {
                line == entry
                    || line == r#"export PATH="$PATH:$HOME/.local/bin""#
                    || line == r#"export PATH="$HOME/.local/bin:$PATH""#
                    || line == r#"fish_add_path "$HOME/.local/bin""#
            }) {
                return Ok(());
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    fs::create_dir_all(profile.parent().context("path")?)?;
    let mut file = fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(profile)?;
    file.write_all(format!("\n# RuxHop\n{entry}\n").as_bytes())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mac_profiles_keep_existing_lines_and_register_once() {
        for (shell, file) in [
            ("/bin/zsh", ".zprofile"),
            ("/bin/bash", ".profile"),
            ("/opt/homebrew/bin/fish", ".config/fish/conf.d/ruxhop.fish"),
        ] {
            let dir = tempfile::tempdir().unwrap();
            let home = dir.path();
            let bin = home.join(".local/bin");
            let profile = home.join(file);
            register(home, &bin, shell, bin.as_os_str()).unwrap();
            assert!(!profile.exists());
            fs::create_dir_all(profile.parent().unwrap()).unwrap();
            fs::write(&profile, "# personal profile").unwrap();
            for _ in 0..2 {
                register(home, &bin, shell, OsStr::new("")).unwrap();
            }
            let content = fs::read_to_string(&profile).unwrap();
            assert!(content.starts_with("# personal profile\n"));
            assert!(content.contains("$HOME/.local/bin"));
            assert_eq!(content.matches("# RuxHop").count(), 1);
            assert_eq!(content.contains("fish_add_path"), shell.ends_with("fish"));
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn mac_login_profiles_find_the_bundled_cli_without_duplicating_path() {
        if super::super::CLI.is_empty() {
            return;
        }
        for (shell, profile) in [("/bin/zsh", ".zprofile"), ("/bin/bash", ".bash_profile")] {
            let dir = tempfile::tempdir().unwrap();
            let home = dir.path().join("test home");
            let exe = home.join(".local/bin/ruxhop");
            let base = "/usr/bin:/bin";
            super::super::deploy(&exe, super::super::CLI, |bin| {
                register(&home, bin, shell, OsStr::new(base))
            })
            .unwrap();
            let output = std::process::Command::new(shell)
                .env("HOME", &home)
                .env("PROFILE", profile)
                .env("PATH", base)
                .args([
                    "-c",
                    r#"
                    set -e
                    . "$HOME/$PROFILE"
                    first="$PATH"
                    . "$HOME/$PROFILE"
                    test "$PATH" = "$first"
                    test "$(command -v ruxhop)" = "$HOME/.local/bin/ruxhop"
                    ruxhop --version
                "#,
                ])
                .output()
                .unwrap();
            assert!(output.status.success(), "{shell}: {output:?}");
            assert_eq!(
                String::from_utf8_lossy(&output.stdout).trim(),
                format!("ruxhop {}", env!("CARGO_PKG_VERSION"))
            );
        }
    }

    #[test]
    fn existing_desktop_entry_is_preserved() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let profile = home.join(".zprofile");
        let old = "export PATH=\"$HOME/.local/bin:$PATH\"\n";
        fs::write(&profile, old).unwrap();
        register(home, &home.join(".local/bin"), "/bin/zsh", OsStr::new("")).unwrap();
        assert_eq!(fs::read_to_string(profile).unwrap(), old);
    }
}
