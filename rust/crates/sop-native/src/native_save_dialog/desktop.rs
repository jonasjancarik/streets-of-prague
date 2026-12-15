//! Direct desktop helpers. No shell, user-supplied script, implicit
//! destination, clipboard access, or file writes. Filename output is bounded.
use super::{Error, Lang, Purpose};

#[cfg(not(windows))]
use super::PathBuf;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Helper {
    Zenity,
    Kdialog,
    Apple,
}
impl Helper {
    fn program(self) -> &'static str {
        match self {
            Self::Zenity => "/usr/bin/zenity",
            Self::Kdialog => "/usr/bin/kdialog",
            Self::Apple => "/usr/bin/osascript",
        }
    }

    fn args(self, lang: Lang, purpose: Purpose) -> Vec<String> {
        let open = purpose == Purpose::Import;
        let title = purpose.title(lang);
        let name = purpose.name();
        let pattern = if purpose == Purpose::Picture {
            "*.png"
        } else {
            "*.json"
        };
        match self {
            Self::Zenity => {
                let mut args = vec![
                    "--file-selection".into(),
                    format!("--title={title}"),
                    format!("--file-filter={pattern}"),
                ];
                if !open {
                    args.extend(["--save".into(), format!("--filename={name}")]);
                }
                args
            }
            Self::Kdialog => vec![
                "--title".into(),
                title.into(),
                if open {
                    "--getopenfilename"
                } else {
                    "--getsavefilename"
                }
                .into(),
                if open { "." } else { name }.into(),
                pattern.into(),
            ],
            Self::Apple => {
                // Both strings come exclusively from the closed Purpose
                // table. Never interpolate a path or any text from the user.
                let dialog = if open {
                    format!("choose file with prompt \"{title}\" of type {{\"public.json\"}}")
                } else {
                    format!("choose file name with prompt \"{title}\" default name \"{name}\"")
                };
                vec![
                    "-e".into(),
                    format!(
                        "try\nreturn POSIX path of ({dialog})\non error number -128\nreturn \"\"\nend try"
                    ),
                ]
            }
        }
    }
}

const LIMIT: usize = 32768;
fn selected(helper: Helper, code: Option<i32>, output: &[u8]) -> Result<Option<&str>, Error> {
    if code == Some(1) && helper != Helper::Apple && output.is_empty() {
        return Ok(None);
    }
    if code != Some(0) {
        return Err(Error::Native(code.unwrap_or(-1) as u32));
    }
    if output.len() > LIMIT {
        return Err(Error::InvalidSelection);
    }
    let file = std::str::from_utf8(output)
        .map_err(|_| Error::InvalidSelection)?
        .strip_suffix('\n')
        .ok_or(Error::InvalidSelection)?;
    if file.is_empty() && helper == Helper::Apple {
        return Ok(None);
    }
    if !file.starts_with('/') || file.ends_with('/') || file.contains(['\n', '\r', '\0']) {
        return Err(Error::InvalidSelection);
    }
    Ok(Some(file))
}

#[cfg(not(windows))]
pub(super) fn choose(lang: Lang, purpose: Purpose) -> Result<Option<PathBuf>, Error> {
    use std::{
        io::Read,
        process::{Command, Stdio},
    };
    let helpers: &[Helper] = if cfg!(target_os = "macos") {
        &[Helper::Apple]
    } else if cfg!(target_os = "linux") {
        &[Helper::Zenity, Helper::Kdialog]
    } else {
        &[]
    };
    for &helper in helpers {
        let mut child = match Command::new(helper.program())
            .args(helper.args(lang, purpose))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(child) => child,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => return Err(Error::Unavailable),
        };
        let mut output = Vec::new();
        let read = child
            .stdout
            .take()
            .unwrap()
            .take(LIMIT as u64 + 1)
            .read_to_end(&mut output);
        let status = child.wait().map_err(|_| Error::Unavailable)?;
        read.map_err(|_| Error::InvalidSelection)?;
        return selected(helper, status.code(), &output).map(|p| p.map(PathBuf::from));
    }
    Err(Error::Unavailable)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_single_absolute_path_and_distinct_cancel() {
        for h in [Helper::Apple, Helper::Zenity, Helper::Kdialog] {
            let path = "/home/Praha/česká & 2.json";
            assert_eq!(
                selected(h, Some(0), format!("{path}\n").as_bytes()),
                Ok(Some(path))
            );
            for bad in [
                "",
                "relative\n",
                "/one\n/two\n",
                "/one\0\n",
                "/truncated",
                "/folder/\n",
            ] {
                assert_eq!(
                    selected(h, Some(0), bad.as_bytes()),
                    Err(Error::InvalidSelection)
                );
            }
            assert!(selected(h, Some(0), &vec![b'a'; LIMIT + 1]).is_err());
            assert!(selected(h, None, b"").is_err());
            if h == Helper::Apple {
                assert_eq!(selected(h, Some(0), b"\n"), Ok(None));
                assert!(selected(h, Some(1), b"").is_err());
            } else {
                assert_eq!(selected(h, Some(1), b""), Ok(None));
            }
        }
    }
    #[test]
    fn three_fixed_helpers_four_operations_two_languages() {
        for h in [Helper::Apple, Helper::Zenity, Helper::Kdialog] {
            assert!(h.program().starts_with("/usr/bin/"));
            for lang in [Lang::En, Lang::Cs] {
                for p in [
                    Purpose::Import,
                    Purpose::Export,
                    Purpose::Picture,
                    Purpose::Feedback,
                ] {
                    let args = h.args(lang, p).join(" ");
                    assert!(args.contains(p.title(lang)));
                    if p == Purpose::Import {
                        assert!(!args.contains("streets-of-prague-") && !args.contains("--save"));
                    } else {
                        assert!(args.contains(p.name()));
                    }
                }
            }
        }
    }
}
