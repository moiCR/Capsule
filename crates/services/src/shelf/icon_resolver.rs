use std::path::{Path, PathBuf};
use std::process::Command;

fn get_icon_names_for_path(path: &Path, is_dir: bool) -> Vec<String> {
    if is_dir {
        return vec!["folder".to_string(), "inode-directory".to_string()];
    }

    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_lowercase();

    match file_name.as_str() {
        "makefile" => return vec!["text-x-makefile".to_string(), "text-x-generic".to_string()],
        "dockerfile" => {
            return vec![
                "text-x-dockerfile".to_string(),
                "text-x-generic".to_string(),
            ];
        }
        "cargo.toml" => return vec!["application-toml".to_string(), "text-x-generic".to_string()],
        "license" | "licence" | "copying" => {
            return vec!["text-plain".to_string(), "text-x-generic".to_string()];
        }
        _ => {}
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    match ext.as_str() {
        "md" | "markdown" => vec![
            "text-markdown".to_string(),
            "x-office-document".to_string(),
            "text-x-generic".to_string(),
        ],
        "rs" => vec![
            "text-rust".to_string(),
            "text-x-rust".to_string(),
            "text-x-generic".to_string(),
        ],
        "py" | "pyw" => vec![
            "text-x-python".to_string(),
            "text-x-python3".to_string(),
            "text-x-generic".to_string(),
        ],
        "c" | "h" => vec![
            "text-x-csrc".to_string(),
            "text-x-c".to_string(),
            "text-x-generic".to_string(),
        ],
        "cpp" | "cxx" | "cc" | "hpp" | "hxx" => vec![
            "text-x-c++src".to_string(),
            "text-x-c++".to_string(),
            "text-x-generic".to_string(),
        ],
        "js" | "mjs" | "cjs" => vec![
            "application-javascript".to_string(),
            "text-javascript".to_string(),
            "text-x-script".to_string(),
        ],
        "ts" | "mts" | "cts" => vec![
            "application-typescript".to_string(),
            "text-typescript".to_string(),
            "text-x-script".to_string(),
        ],
        "jsx" | "tsx" => vec![
            "text-jsx".to_string(),
            "text-tsx".to_string(),
            "application-javascript".to_string(),
            "text-x-script".to_string(),
        ],
        "json" => vec![
            "application-json".to_string(),
            "text-x-script".to_string(),
            "text-x-generic".to_string(),
        ],
        "toml" => vec!["application-toml".to_string(), "text-x-generic".to_string()],
        "yaml" | "yml" => vec![
            "application-yaml".to_string(),
            "application-x-yaml".to_string(),
            "text-x-generic".to_string(),
        ],
        "xml" => vec![
            "application-xml".to_string(),
            "text-xml".to_string(),
            "text-x-generic".to_string(),
        ],
        "html" | "htm" => vec!["text-html".to_string(), "text-x-generic".to_string()],
        "css" | "scss" | "sass" | "less" => {
            vec!["text-css".to_string(), "text-x-generic".to_string()]
        }
        "sh" | "bash" | "zsh" | "fish" => vec![
            "text-x-shellscript".to_string(),
            "text-x-script".to_string(),
            "application-x-executable".to_string(),
        ],
        "txt" | "log" | "conf" | "cfg" | "ini" => {
            vec!["text-plain".to_string(), "text-x-generic".to_string()]
        }
        "pdf" => vec![
            "application-pdf".to_string(),
            "x-office-document".to_string(),
        ],
        "doc" | "docx" | "odt" | "rtf" => vec![
            "application-msword".to_string(),
            "x-office-document".to_string(),
            "x-office-document-template".to_string(),
        ],
        "xls" | "xlsx" | "ods" | "csv" => vec![
            "application-vnd.ms-excel".to_string(),
            "x-office-spreadsheet".to_string(),
        ],
        "ppt" | "pptx" | "odp" => vec![
            "application-vnd.ms-powerpoint".to_string(),
            "x-office-presentation".to_string(),
        ],
        "zip" | "tar" | "gz" | "bz2" | "xz" | "7z" | "rar" | "zst" => vec![
            "application-zip".to_string(),
            "package-x-generic".to_string(),
            "application-x-archive".to_string(),
        ],
        "deb" | "rpm" | "pkg" => vec!["package-x-generic".to_string()],
        "mp3" | "wav" | "flac" | "ogg" | "m4a" | "aac" | "opus" => {
            vec!["audio-mpeg".to_string(), "audio-x-generic".to_string()]
        }
        "mp4" | "mkv" | "avi" | "mov" | "webm" | "flv" | "wmv" => {
            vec!["video-mp4".to_string(), "video-x-generic".to_string()]
        }
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp" | "ico" | "tiff" => {
            vec!["image-x-generic".to_string()]
        }
        "iso" | "img" => vec!["application-x-cd-image".to_string()],
        "exe" | "bin" | "appimage" => vec!["application-x-executable".to_string()],
        "ttf" | "otf" | "woff" | "woff2" => vec!["font-x-generic".to_string()],
        _ => {
            if path.exists() {
                if let Ok(output) = Command::new("gio")
                    .args(["info", "-a", "standard::icon"])
                    .arg(path)
                    .output()
                {
                    if output.status.success() {
                        let text = String::from_utf8_lossy(&output.stdout);
                        for line in text.lines() {
                            if let Some(rest) = line.trim().strip_prefix("standard::icon:") {
                                let mut names = Vec::new();
                                for item in rest.split(',') {
                                    let trimmed = item.trim();
                                    if !trimmed.is_empty() && !trimmed.ends_with("-symbolic") {
                                        names.push(trimmed.to_string());
                                    }
                                }
                                if !names.is_empty() {
                                    names.push("text-x-generic".to_string());
                                    names.push("application-x-generic".to_string());
                                    return names;
                                }
                            }
                        }
                    }
                }
            }
            vec![
                "text-x-generic".to_string(),
                "application-x-generic".to_string(),
            ]
        }
    }
}

pub fn resolve_file_icon(path: &Path, is_dir: bool) -> Option<PathBuf> {
    let candidates = get_icon_names_for_path(path, is_dir);
    if let Some(found) = crate::infra::icons::resolve_icon_candidates(&candidates) {
        return Some(found);
    }

    let fallbacks = if is_dir {
        ["folder", "inode-directory"]
    } else {
        ["text-x-generic", "application-x-generic"]
    };
    for name in fallbacks {
        if let Some(found) = crate::infra::icons::resolve_icon(name) {
            return Some(found);
        }
    }
    if !is_dir {
        return crate::infra::icons::resolve_icon("x-office-document");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_folder_icon() {
        let path = PathBuf::from("/usr");
        let icon = resolve_file_icon(&path, true);
        assert!(icon.is_some());
        let icon_path = icon.unwrap();
        assert!(icon_path.exists());
    }

    #[test]
    fn test_resolve_markdown_icon() {
        let path = PathBuf::from("/home/moi/pro/Capsule/README.md");
        let icon = resolve_file_icon(&path, false);
        assert!(icon.is_some());
        let icon_path = icon.unwrap();
        assert!(icon_path.exists());
    }

    #[test]
    fn test_resolve_rust_icon() {
        let path = PathBuf::from("/home/moi/pro/Capsule/crates/app/src/main.rs");
        let icon = resolve_file_icon(&path, false);
        assert!(icon.is_some());
        let icon_path = icon.unwrap();
        assert!(icon_path.exists());
    }
}
