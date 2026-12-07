use gpui::{AssetSource, Result, SharedString};
use rust_embed::RustEmbed;
use std::borrow::Cow;

#[derive(RustEmbed)]
#[folder = "icons"]
pub struct Assets;

#[derive(RustEmbed)]
#[folder = "fonts"]
#[include = "Geist-Regular.ttf"]
#[include = "Geist-Medium.ttf"]
#[include = "Geist-SemiBold.ttf"]
#[include = "Geist-Bold.ttf"]
pub struct UiFontAssets;

#[derive(RustEmbed)]
#[folder = "fonts"]
#[include = "NotoColorEmoji.ttf"]
pub struct EmojiFontAssets;

pub fn load_ui_fonts() -> Vec<Cow<'static, [u8]>> {
    let mut fonts = Vec::new();
    for file in UiFontAssets::iter() {
        if let Some(f) = UiFontAssets::get(file.as_ref()) {
            fonts.push(f.data);
        }
    }
    fonts
}

pub fn load_emoji_font() -> Option<Cow<'static, [u8]>> {
    EmojiFontAssets::get("NotoColorEmoji.ttf").map(|f| f.data)
}

pub fn load_fonts() -> Vec<Cow<'static, [u8]>> {
    load_ui_fonts()
}

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path.is_empty() {
            return Ok(None);
        }

        let key = path.strip_prefix("icons/").unwrap_or(path);
        let key = key.strip_prefix("./").unwrap_or(key);
        let key = key.strip_prefix("/").unwrap_or(key);

        if let Some(file) = Self::get(key).or_else(|| Self::get(path)) {
            return Ok(Some(file.data));
        }

        gpui_component_assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut items: Vec<SharedString> = Self::iter()
            .filter_map(|p| p.starts_with(path).then(|| p.into()))
            .collect();
        if let Ok(extra) = gpui_component_assets::Assets.list(path) {
            for item in extra {
                if !items.contains(&item) {
                    items.push(item);
                }
            }
        }
        Ok(items)
    }
}
