use std::collections::{HashMap, HashSet};
use serde::{Deserialize, Serialize};

/// Shared autocomplete candidate with an optional secondary detail badge (e.g., usage count).
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutocompleteOption {
    pub value: String,
    pub detail: Option<String>,
}

/// Aggregated keyword frequency entry for Smart Album autocomplete menus.
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeywordCount {
    pub keyword: String,
    pub count: u32,
}

/// Splits a raw keyword string on `,` and `;`, trimming whitespace and skipping empty tokens.
pub fn split_keyword_tokens(raw: &str) -> Vec<&str> {
    raw.split([',', ';'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect()
}

/// Counts distinct photos containing each keyword (case-insensitive per photo), chooses the most
/// frequent display casing (ascending lexicographical tie-break), and sorts by count descending
/// then case-insensitive ascending.
pub fn aggregate_keyword_counts<'a, I>(keyword_fields: I) -> Vec<KeywordCount>
where
    I: IntoIterator<Item = &'a str>,
{
    let mut counts_by_key: HashMap<String, u32> = HashMap::new();
    let mut variants_by_key: HashMap<String, HashMap<String, u32>> = HashMap::new();

    for raw in keyword_fields {
        let mut seen_in_photo: HashSet<String> = HashSet::new();
        for token in split_keyword_tokens(raw) {
            let key = token.to_lowercase();
            *variants_by_key
                .entry(key.clone())
                .or_default()
                .entry(token.to_string())
                .or_insert(0) += 1;
            if seen_in_photo.insert(key.clone()) {
                *counts_by_key.entry(key).or_insert(0) += 1;
            }
        }
    }

    let mut out: Vec<KeywordCount> = counts_by_key
        .into_iter()
        .filter_map(|(key, count)| {
            let variants = variants_by_key.get(&key)?;
            let preferred = variants
                .iter()
                .max_by(|(a_str, a_cnt), (b_str, b_cnt)| {
                    a_cnt.cmp(b_cnt).then_with(|| b_str.cmp(a_str))
                })?
                .0
                .clone();
            Some(KeywordCount {
                keyword: preferred,
                count,
            })
        })
        .collect();

    out.sort_by(|a, b| {
        b.count
            .cmp(&a.count)
            .then_with(|| a.keyword.to_lowercase().cmp(&b.keyword.to_lowercase()))
    });
    out
}

/// Ranks autocomplete options with prefix matches before substring matches (preserving relative
/// order inside each bucket), optional exact-match exclusion, and a hard result limit.
pub fn rank_autocomplete_options(
    options: &[AutocompleteOption],
    query: &str,
    limit: usize,
    exclude_exact: bool,
) -> Vec<AutocompleteOption> {
    if limit == 0 {
        return Vec::new();
    }
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return options.iter().take(limit).cloned().collect();
    }
    let lowered = trimmed.to_lowercase();
    let mut prefix: Vec<AutocompleteOption> = Vec::new();
    let mut substring: Vec<AutocompleteOption> = Vec::new();

    for opt in options {
        let candidate = opt.value.to_lowercase();
        if exclude_exact && candidate == lowered {
            continue;
        }
        if candidate.starts_with(&lowered) {
            prefix.push(opt.clone());
        } else if candidate.contains(&lowered) {
            substring.push(opt.clone());
        }
    }

    prefix.extend(substring);
    prefix.truncate(limit);
    prefix
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_keyword_tokens_handles_commas_semicolons_and_whitespace() {
        assert_eq!(
            split_keyword_tokens(" street , Kyoto;  night;; , "),
            vec!["street", "Kyoto", "night"]
        );
        assert!(split_keyword_tokens(" , ; ").is_empty());
    }

    #[test]
    fn aggregate_keyword_counts_dedups_per_photo_and_picks_frequent_casing() {
        let counts = aggregate_keyword_counts([
            "Street, kyoto, street",
            "Kyoto; night",
            "kyoto, portrait",
            "Night",
        ]);
        assert_eq!(
            counts,
            vec![
                KeywordCount {
                    keyword: "kyoto".to_string(),
                    count: 3,
                },
                KeywordCount {
                    keyword: "Night".to_string(),
                    count: 2,
                },
                KeywordCount {
                    keyword: "portrait".to_string(),
                    count: 1,
                },
                KeywordCount {
                    keyword: "Street".to_string(),
                    count: 1,
                },
            ]
        );
    }

    #[test]
    fn rank_autocomplete_options_orders_prefix_before_substring_and_respects_flags() {
        let opts = vec![
            AutocompleteOption {
                value: "Apple Leica".to_string(),
                detail: None,
            },
            AutocompleteOption {
                value: "Leica".to_string(),
                detail: None,
            },
            AutocompleteOption {
                value: "Leica M11".to_string(),
                detail: Some("4".to_string()),
            },
            AutocompleteOption {
                value: "Old Leica Q".to_string(),
                detail: None,
            },
        ];

        let with_exact = rank_autocomplete_options(&opts, " leica ", 10, false);
        assert_eq!(
            with_exact.iter().map(|o| o.value.as_str()).collect::<Vec<_>>(),
            vec!["Leica", "Leica M11", "Apple Leica", "Old Leica Q"]
        );

        let no_exact = rank_autocomplete_options(&opts, "leica", 2, true);
        assert_eq!(
            no_exact.iter().map(|o| o.value.as_str()).collect::<Vec<_>>(),
            vec!["Leica M11", "Apple Leica"]
        );

        assert_eq!(rank_autocomplete_options(&opts, "   ", 2, false).len(), 2);
        assert!(rank_autocomplete_options(&opts, "leica", 0, false).is_empty());
    }
}
