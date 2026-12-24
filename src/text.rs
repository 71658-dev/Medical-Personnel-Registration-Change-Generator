//! 公文主旨的文字產生。

use crate::data::{Category, Item};

const OPEN_PARENS: [char; 2] = ['(', '（'];
const CLOSE_PARENS: [char; 2] = [')', '）'];

/// Drops the parenthesised parts of a label. The exception is a *leading*
/// (科別) or (姓名), which says what is being changed rather than annotating
/// it: (科別)變更 → 科別變更. Only those brackets go; the rest of the label is
/// cleaned as usual, so an edited (科別)新增 doesn't come out as 科別變更.
pub(crate) fn clean_parentheses(text: &str) -> String {
    let text = text.trim();
    for subject in ["科別", "姓名"] {
        let rest = text
            .strip_prefix(OPEN_PARENS)
            .and_then(|t| t.strip_prefix(subject))
            .and_then(|t| t.strip_prefix(CLOSE_PARENS));
        if let Some(rest) = rest {
            return format!("{}{}", subject, strip_parenthesised(rest));
        }
    }
    strip_parenthesised(text)
}

/// An unclosed bracket swallows the rest of the text; a stray closing one is
/// kept as it is. Trimmed, so a space before the bracket never ends up in the
/// middle of the sentence.
fn strip_parenthesised(text: &str) -> String {
    let mut result = String::new();
    let mut depth = 0;
    for c in text.chars() {
        if OPEN_PARENS.contains(&c) {
            depth += 1;
        } else if CLOSE_PARENS.contains(&c) && depth > 0 {
            depth -= 1;
        } else if depth == 0 {
            result.push(c);
        }
    }
    result.trim().to_string()
}

/// A category label that names two titles — 護理師(護士), 助產師(士),
/// 醫事檢驗師(生) — split into (primary, alternative). A one-character
/// parenthesis replaces the last character (助產師(士) → 助產士); a longer
/// one is the whole alternative title (護理師(護士) → 護士). `None` for a
/// label without a trailing parenthesis, or with more than that one pair:
/// nested or repeated brackets don't say which part is the other title.
pub(crate) fn title_variants(label: &str) -> Option<(String, String)> {
    let label = label.trim();
    let open = label.rfind(OPEN_PARENS)?;
    let inner_and_close = &label[open..];
    let close_len = inner_and_close.chars().last().filter(|c| CLOSE_PARENS.contains(c))?.len_utf8();
    let open_len = inner_and_close.chars().next()?.len_utf8();
    let main = label[..open].trim().to_string();
    let inner = label[open + open_len..label.len() - close_len].trim().to_string();
    let has_paren = |s: &str| s.contains(OPEN_PARENS) || s.contains(CLOSE_PARENS);
    if main.is_empty() || inner.is_empty() || has_paren(&main) || has_paren(&inner) {
        return None;
    }
    let alt = if inner.chars().count() == 1 {
        let mut m: Vec<char> = main.chars().collect();
        m.pop();
        m.into_iter().collect::<String>() + &inner
    } else {
        inner
    };
    (alt != main).then_some((main, alt))
}

pub(crate) fn get_generated_text(
    name: &str,
    category_id: &Option<String>,
    selected_items: &[String],
    categories: &[Category],
    items: &[Item],
    placeholder_mode: bool,
    // Use the label's alternative title (護士 rather than 護理師) — see
    // title_variants and App.category_alt.
    category_alt: bool,
) -> (String, bool) {
    let name_trimmed = name.trim();
    let display_name = if name_trimmed.is_empty() {
        if placeholder_mode { "（請輸入姓名）" } else { "" }
    } else {
        name_trimmed
    };

    let category_label = category_id
        .as_ref()
        .and_then(|cat_id| categories.iter().find(|c| &c.id == cat_id))
        .map(|cat| match (category_alt, title_variants(&cat.label)) {
            (true, Some((_, alt))) => alt,
            _ => clean_parentheses(&cat.label),
        })
        .filter(|s| !s.is_empty());
    let has_category = category_label.is_some();
    let cleaned_category = category_label.unwrap_or_else(|| {
        if placeholder_mode { "（請選擇類別）".to_string() } else { "".to_string() }
    });

    // Walks the item list, not the selection: the same ticks must always give
    // the same sentence, whatever order they were clicked in.
    let cleaned_items_list: Vec<String> = items
        .iter()
        .filter(|item| selected_items.contains(&item.id))
        .map(|item| clean_parentheses(&item.label))
        .filter(|s| !s.is_empty())
        .collect();

    let items_text = if cleaned_items_list.is_empty() {
        if placeholder_mode { "（請選擇項目）".to_string() } else { "".to_string() }
    } else {
        cleaned_items_list.join("、")
    };

    // Judged on what actually resolved, not on the raw selections: a label
    // that cleans down to nothing (e.g. a user-entered "(備註)") must not
    // count as a filled field.
    let is_complete = !name_trimmed.is_empty() && has_category && !cleaned_items_list.is_empty();

    let text = format!("{}申辦{}{}", display_name, cleaned_category, items_text);
    (text, is_complete)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{default_categories, default_items, DEFAULT_CATEGORIES};

    /// `get_generated_text` over the default lists.
    fn generate(name: &str, category: Option<&str>, items: &[&str], placeholder: bool, alt: bool) -> (String, bool) {
        generate_with(name, category, items, &default_categories(), &default_items(), placeholder, alt)
    }

    fn generate_with(
        name: &str,
        category: Option<&str>,
        selected: &[&str],
        categories: &[Category],
        items: &[Item],
        placeholder: bool,
        alt: bool,
    ) -> (String, bool) {
        let selected: Vec<String> = selected.iter().map(|s| s.to_string()).collect();
        get_generated_text(name, &category.map(str::to_string), &selected, categories, items, placeholder, alt)
    }

    fn pair(a: &str, b: &str) -> Option<(String, String)> {
        Some((a.to_string(), b.to_string()))
    }

    #[test]
    fn clean_parentheses_strips_half_and_full_width() {
        assert_eq!(clean_parentheses("護理師(護士)"), "護理師");
        assert_eq!(clean_parentheses("護理師（護士）"), "護理師");
        assert_eq!(clean_parentheses("執業(現歇業)登記"), "執業登記");
        assert_eq!(clean_parentheses("護理師（護士)"), "護理師");
        assert_eq!(clean_parentheses("醫師"), "醫師");
        assert_eq!(clean_parentheses(""), "");
    }

    #[test]
    fn clean_parentheses_keeps_the_subject_of_a_change() {
        assert_eq!(clean_parentheses("(科別)變更"), "科別變更");
        assert_eq!(clean_parentheses("（科別）變更"), "科別變更");
        assert_eq!(clean_parentheses("(姓名)變更"), "姓名變更");
        assert_eq!(clean_parentheses("（姓名）變更"), "姓名變更");
    }

    #[test]
    fn clean_parentheses_does_not_rewrite_other_labels_as_a_change() {
        assert_eq!(clean_parentheses("(科別)新增"), "科別新增");
        assert_eq!(clean_parentheses("(姓名)變更(改名)"), "姓名變更");
        assert_eq!(clean_parentheses("專科(科別)登記"), "專科登記");
    }

    #[test]
    fn clean_parentheses_handles_nested_and_unbalanced() {
        assert_eq!(clean_parentheses("甲(乙(丙)丁)戊"), "甲戊");
        assert_eq!(clean_parentheses("護理師(護士"), "護理師");
        assert_eq!(clean_parentheses("護理師)護士"), "護理師)護士");
        assert_eq!(clean_parentheses("(備註)"), "");
    }

    #[test]
    fn clean_parentheses_leaves_no_stray_spaces() {
        assert_eq!(clean_parentheses(" 護理師 (護士) "), "護理師");
        assert_eq!(clean_parentheses("(備註) (其他)"), "");
    }

    #[test]
    fn title_variants_splits_both_styles() {
        assert_eq!(title_variants("護理師(護士)"), pair("護理師", "護士"));
        assert_eq!(title_variants("助產師(士)"), pair("助產師", "助產士"));
        assert_eq!(title_variants("助產師（士）"), pair("助產師", "助產士"));
    }

    #[test]
    fn title_variants_of_every_default_label() {
        let got: Vec<_> = DEFAULT_CATEGORIES.iter().filter_map(|c| title_variants(c.label)).collect();
        let expected: Vec<_> = [
            ("護理師", "護士"),
            ("助產師", "助產士"),
            ("醫事檢驗師", "醫事檢驗生"),
            ("醫事放射師", "醫事放射士"),
            ("牙體技術師", "牙體技術生"),
            ("驗光師", "驗光生"),
            ("物理治療師", "物理治療生"),
            ("職能治療師", "職能治療生"),
        ]
        .iter()
        .filter_map(|(a, b)| pair(a, b))
        .collect();
        assert_eq!(got, expected);
    }

    #[test]
    fn title_variants_primary_matches_the_cleaned_label() {
        for c in DEFAULT_CATEGORIES {
            if let Some((primary, _)) = title_variants(c.label) {
                assert_eq!(primary, clean_parentheses(c.label));
            }
        }
    }

    #[test]
    fn title_variants_rejects_labels_naming_one_title() {
        for label in ["醫師", "", "護理師(護士", "護理師護士)", "護理師()", "(護士)", "(科別)變更", "甲師(師)"] {
            assert_eq!(title_variants(label), None, "{label}");
        }
        // Used to come out as 「護理師(護士」/「一)」 and 「藥師(甲)」/「乙」.
        for label in ["護理師(護士(一))", "藥師(甲)(乙)"] {
            assert_eq!(title_variants(label), None, "{label}");
        }
    }

    #[test]
    fn generates_a_complete_sentence() {
        assert_eq!(
            generate("王小明", Some("nurse"), &["dept_change"], false, false),
            ("王小明申辦護理師科別變更".to_string(), true)
        );
    }

    #[test]
    fn generates_with_the_alternative_title() {
        assert_eq!(generate("王小明", Some("nurse"), &["renew"], false, true).0, "王小明申辦護士到期換發");
        // A one-title label has no alternative to switch to.
        assert_eq!(generate("王小明", Some("physician"), &["renew"], false, true).0, "王小明申辦醫師到期換發");
    }

    #[test]
    fn items_follow_the_list_not_the_clicks() {
        let expected = "王小明申辦醫師停業登記、機構變更";
        assert_eq!(generate("王小明", Some("physician"), &["inst_change", "suspend"], false, false).0, expected);
        assert_eq!(generate("王小明", Some("physician"), &["suspend", "inst_change"], false, false).0, expected);

        // …and the list is the live one, which the user can reorder.
        let mut items = default_items();
        items.reverse();
        assert_eq!(
            generate_with("王小明", Some("physician"), &["suspend", "inst_change"], &default_categories(), &items, false, false).0,
            "王小明申辦醫師機構變更、停業登記"
        );
    }

    #[test]
    fn missing_fields_are_placeholders_only_in_the_preview() {
        assert_eq!(
            generate("", None, &[], true, false),
            ("（請輸入姓名）申辦（請選擇類別）（請選擇項目）".to_string(), false)
        );
        assert_eq!(generate("", None, &[], false, false), ("申辦".to_string(), false));
        assert_eq!(
            generate("王小明", Some("physician"), &[], true, false),
            ("王小明申辦醫師（請選擇項目）".to_string(), false)
        );
    }

    #[test]
    fn whitespace_name_is_missing_and_padding_is_trimmed() {
        assert_eq!(
            generate(" \u{3000} ", Some("physician"), &["renew"], true, false),
            ("（請輸入姓名）申辦醫師到期換發".to_string(), false)
        );
        assert_eq!(generate("  王小明 ", Some("physician"), &["renew"], false, false).0, "王小明申辦醫師到期換發");
    }

    #[test]
    fn unknown_ids_do_not_count_as_filled() {
        assert_eq!(
            generate("王小明", Some("gone"), &["renew"], true, false),
            ("王小明申辦（請選擇類別）到期換發".to_string(), false)
        );
        assert_eq!(
            generate("王小明", Some("physician"), &["gone"], true, false),
            ("王小明申辦醫師（請選擇項目）".to_string(), false)
        );
        // A stale id next to a live one is simply skipped.
        assert_eq!(
            generate("王小明", Some("physician"), &["gone", "renew"], false, false),
            ("王小明申辦醫師到期換發".to_string(), true)
        );
    }

    #[test]
    fn labels_that_clean_to_nothing_do_not_count_as_filled() {
        let mut categories = default_categories();
        let mut items = default_items();
        categories[0].label = "(備註)".to_string();
        items[0].label = "( 備註 ) ".to_string();
        let (category, item) = (categories[0].id.clone(), items[0].id.clone());
        assert_eq!(
            generate_with("王小明", Some(&category), &["renew"], &categories, &items, true, false),
            ("王小明申辦（請選擇類別）到期換發".to_string(), false)
        );
        assert_eq!(
            generate_with("王小明", Some("nurse"), &[&item], &categories, &items, true, false),
            ("王小明申辦護理師（請選擇項目）".to_string(), false)
        );
    }
}
