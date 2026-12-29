use regex::Regex;
use std::collections::HashMap;
use std::sync::OnceLock;

struct Rule {
    prefix: &'static str,
    regex: Regex,
    en: &'static str,
    slot_for_group: &'static [usize],
}

static ENGLISH_MODE: OnceLock<bool> = OnceLock::new();
static EXACT_MAP: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
static RULES: OnceLock<Vec<Rule>> = OnceLock::new();

pub fn is_english() -> bool {
    *ENGLISH_MODE.get_or_init(|| {
        let xpn_lang = std::env::var("XPN_LANG").ok();
        let lc_all = std::env::var("LC_ALL").ok();
        let lc_messages = std::env::var("LC_MESSAGES").ok();
        let lang = std::env::var("LANG").ok();
        is_english_for(
            xpn_lang.as_deref(),
            lc_all.as_deref(),
            lc_messages.as_deref(),
            lang.as_deref(),
        )
    })
}

pub fn is_english_for(
    xpn_lang: Option<&str>,
    lc_all: Option<&str>,
    lc_messages: Option<&str>,
    lang: Option<&str>,
) -> bool {
    if let Some(raw) = xpn_lang.map(str::trim).filter(|v| !v.is_empty()) {
        let lower = raw.to_ascii_lowercase();
        if lower.starts_with("zh") {
            return false;
        }
        if lower.starts_with("en") {
            return true;
        }
    }
    for candidate in [lc_all, lc_messages, lang] {
        let Some(value) = candidate.map(str::trim).filter(|v| !v.is_empty()) else {
            continue;
        };
        let lower = value.to_ascii_lowercase();
        if lower.starts_with("zh") {
            return false;
        }
        return true;
    }
    true
}

pub fn loc(text: impl AsRef<str>) -> String {
    localize(text.as_ref())
}

pub fn localize(text: &str) -> String {
    if !is_english() {
        return text.to_string();
    }
    localize_english(text)
}

fn has_cjk(text: &str) -> bool {
    text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
}

fn exact_map() -> &'static HashMap<&'static str, &'static str> {
    EXACT_MAP.get_or_init(|| crate::i18n_catalog::EXACT.iter().copied().collect())
}

fn rules() -> &'static [Rule] {
    RULES
        .get_or_init(|| {
            crate::i18n_catalog::PATTERNS
                .iter()
                .map(|(prefix, pattern, en, sfg)| Rule {
                    prefix,
                    regex: Regex::new(pattern).expect("valid built-in i18n pattern"),
                    en,
                    slot_for_group: sfg,
                })
                .collect()
        })
        .as_slice()
}

fn localize_en_once(text: &str, depth: usize) -> Option<String> {
    if let Some(hit) = exact_map().get(text) {
        return Some((*hit).to_string());
    }
    for rule in rules() {
        if !rule.prefix.is_empty() && !text.starts_with(rule.prefix) {
            continue;
        }
        if let Some(caps) = rule.regex.captures(text) {
            let slot_count = rule
                .slot_for_group
                .iter()
                .max()
                .map(|max_slot| max_slot + 1)
                .unwrap_or(0);
            let mut out = rule.en.to_string();
            for slot in 0..slot_count {
                if let Some(pos) = rule.slot_for_group.iter().position(|s| *s == slot) {
                    if let Some(value) = caps.get(pos + 1) {
                        let raw = value.as_str();
                        let localized = if depth < 4 && has_cjk(raw) {
                            localize_en_inner(raw, depth + 1)
                        } else {
                            raw.to_string()
                        };
                        out = out.replace(&format!("{{{slot}}}"), &localized);
                    }
                }
            }
            return Some(out);
        }
    }
    None
}

fn localize_en_inner(text: &str, depth: usize) -> String {
    if !has_cjk(text) {
        return text.to_string();
    }
    if let Some(hit) = localize_en_once(text, depth) {
        return hit;
    }
    if text.contains('\n') {
        let mut changed = false;
        let lines: Vec<String> = text
            .split('\n')
            .map(|line| {
                let translated = localize_en_once(line, depth)
                    .unwrap_or_else(|| line.to_string());
                if translated != line {
                    changed = true;
                }
                translated
            })
            .collect();
        if changed {
            return lines.join("\n");
        }
    }
    text.to_string()
}

pub fn localize_english(text: &str) -> String {
    localize_en_inner(text, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_resolution_defaults_to_english_unless_chinese() {
        // Explicit XPN_LANG overrides locale
        assert!(is_english_for(Some("en"), Some("zh_CN.UTF-8"), None, Some("zh_CN.UTF-8")));
        assert!(!is_english_for(Some("zh"), Some("en_US.UTF-8"), None, Some("en_US.UTF-8")));
        // LC_ALL > LC_MESSAGES > LANG
        assert!(!is_english_for(None, Some("zh_CN.UTF-8"), None, Some("en_US.UTF-8")));
        assert!(!is_english_for(None, None, Some("zh_TW.UTF-8"), Some("en_US.UTF-8")));
        assert!(!is_english_for(None, None, None, Some("zh-Hans-CN")));
        assert!(!is_english_for(Some(""), None, None, Some("zh_CN.UTF-8")));
        assert!(is_english_for(None, Some("C.UTF-8"), Some("zh_CN.UTF-8"), Some("zh_CN.UTF-8")));
        // English, C/POSIX neutral, and unset locales all default to English
        assert!(is_english_for(None, None, None, Some("en_US.UTF-8")));
        assert!(is_english_for(None, None, None, Some("C.UTF-8")));
        assert!(is_english_for(None, None, None, Some("POSIX")));
        assert!(is_english_for(None, None, None, None));
    }

    #[test]
    fn pure_english_strings_pass_through() {
        assert_eq!(localize_english("xpn/4"), "xpn/4");
        assert_eq!(localize_english(""), "");
    }

    #[test]
    fn exact_catalog_message_is_translated() {
        let translated = localize_english("缺少子命令");
        assert_ne!(translated, "缺少子命令");
        assert!(!has_cjk(&translated));
    }

    #[test]
    fn parameterized_catalog_message_substitutes_slots() {
        let translated = localize_english("不支持将 / 作为 install_root，请使用专用安装根");
        assert_ne!(translated, "不支持将 / 作为 install_root，请使用专用安装根");
        assert!(!has_cjk(&translated));

        let dynamic = localize_english("未知命令: frobnicate");
        assert!(dynamic.contains("frobnicate"));
        assert!(!has_cjk(&dynamic));
    }
}
