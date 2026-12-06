fn strip_derivative_suffix(stem: &str) -> Option<String> {
    let lower = stem.to_lowercase();

    // 1. Explicit keyword suffixes
    let keyword_suffixes = [
        "-edited", "_edited", "-edit", "_edit",
        "-export", "_export", "-exported", "_exported",
        "-proof", "_proof", "-original", "_original",
        "-enhanced", "_enhanced", "-hdr", "_hdr",
        "-panorama", "_panorama", "-pano", "_pano",
    ];
    for s in &keyword_suffixes {
        if lower.ends_with(s) && lower.len() > s.len() {
            return Some(lower[..lower.len() - s.len()].to_string());
        }
    }

    // 2. Parenthesized duplicate counters: " (1)", " (2)", "(1)", etc.
    if let Some(pos) = lower.rfind('(') {
        if lower.ends_with(')') {
            let inner = &lower[pos + 1..lower.len() - 1];
            if !inner.is_empty() && inner.chars().all(|c| c.is_ascii_digit()) {
                let trimmed = lower[..pos].trim_end();
                if !trimmed.is_empty() {
                    return Some(trimmed.to_string());
                }
            }
        }
    }

    // 3. Hyphen collision counters: "-1", "-2", "-99" (Lightroom & macOS collision)
    if let Some(hyphen_idx) = lower.rfind('-') {
        let after_hyphen = &lower[hyphen_idx + 1..];
        if !after_hyphen.is_empty()
            && after_hyphen.len() <= 3
            && after_hyphen.chars().all(|c| c.is_ascii_digit())
            && hyphen_idx >= 3
        {
            return Some(lower[..hyphen_idx].to_string());
        }
    }

    // 4. Version tokens: "_v1", "_v2", "-v1", etc.
    let version_prefixes = ["_v", "-v"];
    for vp in &version_prefixes {
        if let Some(idx) = lower.rfind(vp) {
            let after = &lower[idx + vp.len()..];
            if !after.is_empty() && after.chars().all(|c| c.is_ascii_digit()) && idx >= 3 {
                return Some(lower[..idx].to_string());
            }
        }
    }

    // 5. Underscore collision counter (e.g. "IMG_1234_1" where base "IMG_1234" has at least 5 chars and contains digits)
    if let Some(under_idx) = lower.rfind('_') {
        let after = &lower[under_idx + 1..];
        let before = &lower[..under_idx];
        if !after.is_empty()
            && after.len() <= 2
            && after.chars().all(|c| c.is_ascii_digit())
            && before.len() >= 5
            && before.chars().any(|c| c.is_ascii_digit())
        {
            return Some(before.to_string());
        }
    }

    None
}

pub fn normalize_stem(stem: &str) -> String {
    let mut current = stem.trim().to_lowercase();
    for _ in 0..6 {
        if let Some(stripped) = strip_derivative_suffix(&current) {
            current = stripped;
        } else {
            break;
        }
    }
    current
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_stem_basic() {
        assert_eq!(normalize_stem("IMG_1234_edited-1"), "img_1234");
        assert_eq!(normalize_stem("PHOTO (2)"), "photo");
    }
}
