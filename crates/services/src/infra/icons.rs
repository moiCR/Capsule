use crate::infra::cache::BoundedCache;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, OnceLock};

const ICON_CACHE_CAPACITY: usize = 512;

static ACTIVE_THEMES: OnceLock<Vec<String>> = OnceLock::new();
static BASE_DIRS: OnceLock<Vec<PathBuf>> = OnceLock::new();
static ICON_CACHE: OnceLock<Mutex<BoundedCache<String, Option<PathBuf>>>> = OnceLock::new();

const THEME_SUBDIRS: &[&str] = &[
    "scalable/apps",
    "scalable/mimetypes",
    "scalable/places",
    "scalable/categories",
    "scalable/status",
    "64x64/apps",
    "64x64/mimetypes",
    "64x64/places",
    "48x48/apps",
    "48x48/mimetypes",
    "48x48/places",
    "128x128/apps",
    "128x128/mimetypes",
    "256x256/apps",
    "32x32/apps",
    "32x32/mimetypes",
    "24x24/apps",
    "22x22/apps",
    "16x16/apps",
    "apps/48",
    "apps/32",
    "mimetypes/48",
    "places/48",
    "apps/scalable",
];

fn icon_cache() -> &'static Mutex<BoundedCache<String, Option<PathBuf>>> {
    ICON_CACHE.get_or_init(|| Mutex::new(BoundedCache::new(ICON_CACHE_CAPACITY)))
}

fn push_unique_theme(themes: &mut Vec<String>, candidate: &str) {
    let trimmed = candidate.trim().trim_matches('\'').trim_matches('"');
    if !trimmed.is_empty() && !themes.iter().any(|t| t == trimmed) {
        themes.push(trimmed.to_string());
    }
}

fn detect_kde_icon_theme(home: &Path) -> Option<String> {
    let content = std::fs::read_to_string(home.join(".config/kdeglobals")).ok()?;
    let mut in_icons = false;
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_icons = trimmed == "[Icons]";
            continue;
        }
        if in_icons
            && let Some((k, v)) = trimmed.split_once('=')
            && k.trim() == "Theme"
        {
            let val = v.trim().trim_matches('\'').trim_matches('"');
            if !val.is_empty() {
                return Some(val.to_string());
            }
        }
    }
    None
}

fn detect_gtk_icon_theme(home: &Path) -> Option<String> {
    let content = std::fs::read_to_string(home.join(".config/gtk-3.0/settings.ini")).ok()?;
    for line in content.lines() {
        if let Some((k, v)) = line.split_once('=')
            && k.trim() == "gtk-icon-theme-name"
        {
            let val = v.trim().trim_matches('\'').trim_matches('"');
            if !val.is_empty() {
                return Some(val.to_string());
            }
        }
    }
    None
}

fn active_themes() -> &'static [String] {
    ACTIVE_THEMES.get_or_init(|| {
        let mut themes = Vec::new();

        if let Some(home) = dirs::home_dir() {
            if let Some(kde_theme) = detect_kde_icon_theme(&home) {
                push_unique_theme(&mut themes, &kde_theme);
            }
            if let Some(gtk_theme) = detect_gtk_icon_theme(&home) {
                push_unique_theme(&mut themes, &gtk_theme);
            }
        }

        if themes.is_empty()
            && let Ok(output) = Command::new("gsettings")
                .args(["get", "org.gnome.desktop.interface", "icon-theme"])
                .output()
            && output.status.success()
        {
            let val = String::from_utf8_lossy(&output.stdout);
            push_unique_theme(&mut themes, &val);
        }

        for fallback in ["breeze-dark", "breeze", "Adwaita"] {
            for base in ["/usr/share/icons", "/usr/local/share/icons"] {
                if Path::new(base).join(fallback).is_dir() {
                    push_unique_theme(&mut themes, fallback);
                    break;
                }
            }
        }

        push_unique_theme(&mut themes, "hicolor");
        themes
    })
}

fn push_unique_dir(dirs: &mut Vec<PathBuf>, dir: PathBuf) {
    if !dirs.contains(&dir) {
        dirs.push(dir);
    }
}

fn base_dirs() -> &'static [PathBuf] {
    BASE_DIRS.get_or_init(|| {
        let mut dirs = Vec::new();

        if let Some(home) = dirs::home_dir() {
            push_unique_dir(&mut dirs, home.join(".local/share/icons"));
            push_unique_dir(
                &mut dirs,
                home.join(".local/share/flatpak/exports/share/icons"),
            );
            push_unique_dir(&mut dirs, home.join(".local/share/snap/desktop/icons"));
        }

        if let Some(data) = dirs::data_dir() {
            push_unique_dir(&mut dirs, data.join("icons"));
            push_unique_dir(&mut dirs, data.join("flatpak/exports/share/icons"));
        }

        push_unique_dir(&mut dirs, PathBuf::from("/usr/local/share/icons"));
        push_unique_dir(&mut dirs, PathBuf::from("/usr/share/icons"));
        push_unique_dir(
            &mut dirs,
            PathBuf::from("/var/lib/flatpak/exports/share/icons"),
        );

        if let Ok(xdg_dirs) = std::env::var("XDG_DATA_DIRS") {
            for raw in xdg_dirs.split(':').filter(|s| !s.is_empty()) {
                let base = PathBuf::from(raw);
                push_unique_dir(&mut dirs, base.join("icons"));
                push_unique_dir(&mut dirs, base);
            }
        }

        push_unique_dir(&mut dirs, PathBuf::from("/usr/share/pixmaps"));
        dirs
    })
}

fn probe_candidate_in_dir(dir: &Path, candidate: &str) -> Option<PathBuf> {
    for ext in ["svg", "png"] {
        let path = dir.join(format!("{candidate}.{ext}"));
        if path.is_file() {
            return Some(path);
        }
    }
    None
}

fn icon_name_variants(name: &str) -> Vec<String> {
    let clean = name
        .strip_suffix(".png")
        .or_else(|| name.strip_suffix(".svg"))
        .or_else(|| name.strip_suffix(".xpm"))
        .unwrap_or(name);

    let mut variants = Vec::new();
    if !clean.is_empty() {
        variants.push(clean.to_string());
    }
    if let Some(short) = clean.rsplit('.').next()
        && short != clean
        && !short.is_empty()
    {
        variants.push(short.to_string());
    }
    let hyphenated = clean.to_lowercase().replace(' ', "-");
    if !hyphenated.is_empty() && !variants.iter().any(|v| v == &hyphenated) {
        variants.push(hyphenated);
    }
    variants
}

pub fn resolve_icon_in_roots(name: &str, roots: &[PathBuf], themes: &[String]) -> Option<PathBuf> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return None;
    }

    let direct = Path::new(trimmed);
    if direct.is_absolute()
        && direct.is_file()
        && direct.extension().and_then(|e| e.to_str()) != Some("xpm")
    {
        return Some(direct.to_path_buf());
    }

    let variants = icon_name_variants(trimmed);
    if variants.is_empty() {
        return None;
    }

    for theme in themes {
        for base in roots {
            let theme_root = base.join(theme);
            if !theme_root.is_dir() {
                continue;
            }
            for subdir in THEME_SUBDIRS {
                let dir = theme_root.join(subdir);
                if !dir.is_dir() {
                    continue;
                }
                for variant in &variants {
                    if let Some(found) = probe_candidate_in_dir(&dir, variant) {
                        return Some(found);
                    }
                }
            }
        }
    }

    for base in roots {
        if !base.is_dir() {
            continue;
        }
        for variant in &variants {
            if let Some(found) = probe_candidate_in_dir(base, variant) {
                return Some(found);
            }
        }
    }

    None
}

pub fn resolve_icon(name: &str) -> Option<PathBuf> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return None;
    }

    let direct = Path::new(trimmed);
    if direct.is_absolute()
        && direct.is_file()
        && direct.extension().and_then(|e| e.to_str()) != Some("xpm")
    {
        return Some(direct.to_path_buf());
    }

    if let Ok(mut guard) = icon_cache().lock()
        && let Some(cached) = guard.get(&trimmed.to_string())
    {
        return cached.clone();
    }

    let resolved = resolve_icon_in_roots(trimmed, base_dirs(), active_themes());

    if let Ok(mut guard) = icon_cache().lock() {
        guard.insert(trimmed.to_string(), resolved.clone());
    }

    resolved
}

pub fn resolve_icon_with_extra_dir(name: &str, extra_dir: Option<&Path>) -> Option<PathBuf> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return None;
    }

    let direct = Path::new(trimmed);
    if direct.is_absolute()
        && direct.is_file()
        && direct.extension().and_then(|e| e.to_str()) != Some("xpm")
    {
        return Some(direct.to_path_buf());
    }

    if let Some(dir) = extra_dir
        && dir.is_dir()
    {
        for variant in icon_name_variants(trimmed) {
            if let Some(found) = probe_candidate_in_dir(dir, &variant) {
                return Some(found);
            }
        }
        let extra_roots = [dir.to_path_buf()];
        if let Some(found) = resolve_icon_in_roots(trimmed, &extra_roots, active_themes()) {
            return Some(found);
        }
    }

    resolve_icon(trimmed)
}

pub fn resolve_icon_candidates(names: &[String]) -> Option<PathBuf> {
    for name in names {
        if let Some(found) = resolve_icon(name) {
            return Some(found);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn resolves_reverse_dns_and_extra_dir_icons_without_full_scan() -> anyhow::Result<()> {
        let root = std::env::temp_dir().join(format!(
            "capsule-infra-icons-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        let icon_root = root.join("share/icons");
        let icon_dir = icon_root.join("hicolor/64x64/apps");
        std::fs::create_dir_all(&icon_dir)?;

        let target = root.join("deployed.png");
        std::fs::write(&target, b"fixture")?;
        let exported = icon_dir.join("org.example.Flatpak.png");
        symlink(&target, &exported)?;

        let themes = vec!["hicolor".to_string()];
        let roots = vec![icon_root];
        assert_eq!(
            resolve_icon_in_roots("org.example.Flatpak", &roots, &themes),
            Some(exported)
        );

        let extra = root.join("custom_tray");
        std::fs::create_dir_all(&extra)?;
        let custom_svg = extra.join("tray-test.svg");
        std::fs::write(&custom_svg, b"<svg/>")?;
        assert_eq!(
            resolve_icon_with_extra_dir("tray-test", Some(&extra)),
            Some(custom_svg)
        );

        std::fs::remove_dir_all(root)?;
        Ok(())
    }
}
