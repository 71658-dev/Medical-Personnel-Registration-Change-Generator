//! 申請類別、申請項目與應備文件的預設資料表。

pub(crate) struct CategoryDef {
    pub(crate) id: &'static str,
    pub(crate) label: &'static str,
    pub(crate) group: &'static str,
    // 子分類 inside the 科別 — STEP 02's sub-headings (empty = none).
    pub(crate) sub: &'static str,
}

pub(crate) const DEFAULT_CATEGORIES: &[CategoryDef] = &[
    CategoryDef { id: "physician", label: "醫師", group: "醫政科", sub: "醫師類" },
    CategoryDef { id: "tcm_physician", label: "中醫師", group: "醫政科", sub: "醫師類" },
    CategoryDef { id: "dentist", label: "牙醫師", group: "醫政科", sub: "醫師類" },
    CategoryDef { id: "nurse", label: "護理師(護士)", group: "醫政科", sub: "護理助產" },
    CategoryDef { id: "midwife", label: "助產師(士)", group: "醫政科", sub: "護理助產" },
    CategoryDef { id: "pharmacist", label: "藥師", group: "食藥科", sub: "藥事" },
    CategoryDef { id: "assistant_pharmacist", label: "藥劑生", group: "食藥科", sub: "藥事" },
    CategoryDef { id: "medical_technologist", label: "醫事檢驗師(生)", group: "醫政科", sub: "醫事技術" },
    CategoryDef { id: "medical_radiation", label: "醫事放射師(士)", group: "醫政科", sub: "醫事技術" },
    CategoryDef { id: "dental_technologist", label: "牙體技術師(生)", group: "醫政科", sub: "醫事技術" },
    CategoryDef { id: "optometrist", label: "驗光師(生)", group: "醫政科", sub: "醫事技術" },
    CategoryDef { id: "physical_therapist", label: "物理治療師(生)", group: "醫政科", sub: "治療類" },
    CategoryDef { id: "occupational_therapist", label: "職能治療師(生)", group: "醫政科", sub: "治療類" },
    CategoryDef { id: "speech_therapist", label: "語言治療師", group: "醫政科", sub: "治療類" },
    CategoryDef { id: "audiologist", label: "聽力師", group: "醫政科", sub: "治療類" },
    CategoryDef { id: "respiratory_therapist", label: "呼吸治療師", group: "醫政科", sub: "治療類" },
    CategoryDef { id: "clinical_psychologist", label: "臨床心理師", group: "心健科", sub: "心理師" },
    CategoryDef { id: "counseling_psychologist", label: "諮商心理師", group: "心健科", sub: "心理師" },
    CategoryDef { id: "nutritionist", label: "營養師", group: "食藥科", sub: "營養" },
];

pub(crate) struct ItemDef {
    pub(crate) id: &'static str,
    pub(crate) label: &'static str,
    pub(crate) group: &'static str,
}

pub(crate) const DEFAULT_ITEMS: &[ItemDef] = &[
    ItemDef { id: "register", label: "執業(現歇業)登記", group: "執業登記" },
    ItemDef { id: "suspend", label: "停業登記", group: "執業登記" },
    ItemDef { id: "resume", label: "復業(現停業)登記", group: "執業登記" },
    ItemDef { id: "cessation", label: "歇業(離職)登記", group: "執業登記" },
    ItemDef { id: "dept_change", label: "(科別)變更", group: "變更登記" },
    ItemDef { id: "name_change", label: "(姓名)變更", group: "變更登記" },
    ItemDef { id: "inst_change", label: "機構變更", group: "變更登記" },
    ItemDef { id: "cat_change", label: "類別變更", group: "變更登記" },
    ItemDef { id: "lost_reissue", label: "遺失補發", group: "執照補換發" },
    ItemDef { id: "damage_reissue", label: "損壞補發", group: "執照補換發" },
    ItemDef { id: "renew", label: "到期換發", group: "執照補換發" },
    ItemDef { id: "seniority_cert", label: "年資證明", group: "證明文件" },
];

/// One-line "when to pick this" hints under STEP 03's options, for people
/// who don't yet know which 申請項目 fits. Only defaults: the live text is
/// `Item::hint`, editable in the 編輯 sheet. Keep each short enough to fit one line in the two-column grid (≈14 characters).
pub(crate) const ITEM_HINTS: &[(&str, &str)] = &[
    ("register", "首次執業，或歇業後再執業"),
    ("suspend", "暫時不執業，日後回原機構"),
    ("resume", "停業結束，回原機構執業"),
    ("cessation", "離職、不再於該機構執業"),
    ("dept_change", "執業科別改變"),
    ("name_change", "申請人改名"),
    ("inst_change", "市內換到另一家機構"),
    ("cat_change", "如護士改為護理師"),
    ("lost_reissue", "執業執照遺失"),
    ("damage_reissue", "執業執照損壞"),
    ("renew", "應更新日前 6 個月內申請"),
];

/// The built-in hint for a default item; empty when it has none.
pub(crate) fn default_item_hint(id: &str) -> &'static str {
    ITEM_HINTS.iter().find(|(k, _)| *k == id).map_or("", |(_, h)| *h)
}

/// Runtime 申請類別 — the user can add/edit/delete these (see the editor
/// sheet), so the live list is owned by `App` and persisted under
/// `STORAGE_CATEGORIES`; `DEFAULT_CATEGORIES` only seeds it. `id` is the
/// stable identity (`ITEM_CONDITIONAL_DOC_CODES` and the tour demo key on it),
/// so relabelling a default keeps its document rules.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub(crate) struct Category {
    pub(crate) id: String,
    pub(crate) label: String,
    pub(crate) group: String,
    /// 子分類 — STEP 02's sub-heading within the 科別. `None` only for lists
    /// saved before 子分類 existed, which `load_categories` back-fills from
    /// the defaults; `Some("")` is a deliberate "no 子分類".
    #[serde(default)]
    pub(crate) subgroup: Option<String>,
}

impl Category {
    pub(crate) fn sub(&self) -> &str {
        self.subgroup.as_deref().unwrap_or("")
    }
}

/// Runtime 申請項目 — same arrangement as `Category`; `ITEM_DOC_CODES` keys on
/// `id`, so a user-added item simply has no item-specific 應備文件. `group`
/// is the 分類 STEP 03 lists it under; lists saved before 分類 existed have
/// none, which `load_items` back-fills (`#[serde(default)]` lets them parse).
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub(crate) struct Item {
    pub(crate) id: String,
    pub(crate) label: String,
    #[serde(default)]
    pub(crate) group: String,
    /// 說明 — the line under the option. `None` only for lists saved before it
    /// was editable, which `load_items` back-fills from `ITEM_HINTS`;
    /// `Some("")` is a deliberate "no 說明".
    #[serde(default)]
    pub(crate) hint: Option<String>,
}

impl Item {
    pub(crate) fn hint(&self) -> &str {
        self.hint.as_deref().unwrap_or("")
    }
}

pub(crate) fn default_categories() -> Vec<Category> {
    DEFAULT_CATEGORIES
        .iter()
        .map(|c| Category {
            id: c.id.to_string(),
            label: c.label.to_string(),
            group: c.group.to_string(),
            subgroup: Some(c.sub.to_string()),
        })
        .collect()
}

pub(crate) fn default_items() -> Vec<Item> {
    DEFAULT_ITEMS
        .iter()
        .map(|i| Item {
            id: i.id.to_string(),
            label: i.label.to_string(),
            group: i.group.to_string(),
            hint: Some(default_item_hint(i.id).to_string()),
        })
        .collect()
}

/// 應備文件 master list. The numeric `code` is the stable identity — the
/// per-item tables below reference documents by code, and `checked_docs`
/// stores codes, so relabelling a document never loses a tick.
pub(crate) struct DocumentRow {
    pub(crate) code: u8,
    pub(crate) label: &'static str,
}

pub(crate) const DOCUMENTS: &[DocumentRow] = &[
    DocumentRow { code: 1, label: "公會證明文件(執業、換照、變更、歇業、停業、復業)" },
    DocumentRow { code: 2, label: "證書及專科證書正本(影本)" },
    DocumentRow { code: 3, label: "新服務機構在職證明" },
    DocumentRow { code: 4, label: "服務機構停業、復業證明" },
    DocumentRow { code: 5, label: "服務機構登記變更證明" },
    DocumentRow { code: 6, label: "服務機構離職證明" },
    DocumentRow { code: 7, label: "身分證正本(影本)" },
    DocumentRow { code: 8, label: "原執業執照" },
    DocumentRow { code: 9, label: "執業執照遺失切結書" },
    DocumentRow { code: 10, label: "規費300元" },
    DocumentRow { code: 11, label: "照片1吋2張(近照三個月)" },
    DocumentRow { code: 12, label: "繼續教育學分證明" },
    DocumentRow { code: 13, label: "委託書、被委託人身分證影本(非本人辦理)" },
];

/// Required for every 申請項目, appended once any item is selected.
pub(crate) const BASE_DOC_CODES: &[u8] = &[13];

pub(crate) struct ItemDocs {
    pub(crate) item_id: &'static str,
    pub(crate) codes: &'static [u8],
}

pub(crate) const ITEM_DOC_CODES: &[ItemDocs] = &[
    ItemDocs { item_id: "register", codes: &[1, 2, 3, 7, 10, 11] },
    ItemDocs { item_id: "suspend", codes: &[2, 4, 7, 8] },
    ItemDocs { item_id: "resume", codes: &[2, 4, 7, 8] },
    ItemDocs { item_id: "cessation", codes: &[1, 2, 6, 7, 8] },
    ItemDocs { item_id: "dept_change", codes: &[1, 2, 5, 7, 8, 10, 11] },
    ItemDocs { item_id: "name_change", codes: &[1, 2, 5, 7, 8, 10, 11] },
    ItemDocs { item_id: "inst_change", codes: &[1, 2, 3, 6, 7, 8, 10, 11] },
    ItemDocs { item_id: "cat_change", codes: &[1, 2, 5, 7, 8, 10, 11] },
    ItemDocs { item_id: "lost_reissue", codes: &[2, 7, 9, 10, 11] },
    ItemDocs { item_id: "damage_reissue", codes: &[2, 7, 8, 10, 11] },
    ItemDocs { item_id: "renew", codes: &[1, 2, 7, 8, 10, 11, 12] },
    ItemDocs { item_id: "seniority_cert", codes: &[2, 7] },
];

/// Documents an item only needs for certain 申請類別.
pub(crate) struct ConditionalDoc {
    pub(crate) item_id: &'static str,
    pub(crate) categories: &'static [&'static str],
    pub(crate) code: u8,
}

// 停業辦理人為護理師(護士)或醫師時，需另附公會證明文件(1)。
pub(crate) const ITEM_CONDITIONAL_DOC_CODES: &[ConditionalDoc] = &[ConditionalDoc {
    item_id: "suspend",
    categories: &["nurse", "physician"],
    code: 1,
}];

/// The 應備文件 for the current selection: the union of every selected item's
/// documents (plus any 類別-conditional extras and the always-required base
/// set), sorted by code so the checklist order stays stable no matter which
/// order the items were ticked in. Empty until at least one item is selected.
pub(crate) fn required_doc_codes(selected_items: &[String], category_id: &Option<String>) -> Vec<u8> {
    if selected_items.is_empty() {
        return Vec::new();
    }

    let mut codes: Vec<u8> = Vec::new();
    fn push(codes: &mut Vec<u8>, code: u8) {
        if !codes.contains(&code) {
            codes.push(code);
        }
    }

    for item_id in selected_items {
        if let Some(entry) = ITEM_DOC_CODES.iter().find(|e| e.item_id == item_id) {
            for &code in entry.codes {
                push(&mut codes, code);
            }
        }
        for cond in ITEM_CONDITIONAL_DOC_CODES.iter().filter(|c| c.item_id == item_id) {
            let matches_category = category_id
                .as_ref()
                .is_some_and(|cat| cond.categories.contains(&cat.as_str()));
            if matches_category {
                push(&mut codes, cond.code);
            }
        }
    }
    for &code in BASE_DOC_CODES {
        push(&mut codes, code);
    }

    codes.sort_unstable();
    codes
}

pub(crate) fn doc_label(code: u8) -> &'static str {
    DOCUMENTS
        .iter()
        .find(|d| d.code == code)
        .map_or("", |d| d.label)
}

/// Two 申請項目 that contradict each other, and the reminder to show.
pub(crate) struct ItemConflict {
    pub(crate) items: [&'static str; 2],
    pub(crate) message: &'static str,
}

/// Only pairs whose own meaning rules the other out. Deliberately *not* here:
/// 歇業＋執業 (leaving one 機構 and joining another on the same visit is what
/// 機構變更 amounts to) and 復業＋歇業 (someone on 停業 who then leaves may
/// file both back to back). A false alarm on a legitimate case teaches people
/// to ignore the reminder, so leave out any pair that is merely unusual.
pub(crate) const ITEM_CONFLICTS: &[ItemConflict] = &[
    ItemConflict { items: ["suspend", "resume"], message: "停業與復業通常不會同時申辦，請再確認" },
    ItemConflict { items: ["suspend", "cessation"], message: "停業與歇業通常擇一申辦，請再確認" },
    ItemConflict { items: ["register", "suspend"], message: "執業與停業通常不會同時申辦，請再確認" },
    ItemConflict { items: ["lost_reissue", "damage_reissue"], message: "遺失補發與損壞補發請擇一申辦" },
];

/// 已選項目彼此矛盾（例如同時選停業與復業）時的提醒文字；沒有衝突則為 None。
/// 同時有多組衝突時只回傳表中的第一組，一次提醒一件事。
pub(crate) fn item_conflict(selected_items: &[String]) -> Option<&'static str> {
    let selected = |id: &str| selected_items.iter().any(|s| s == id);
    ITEM_CONFLICTS
        .iter()
        .find(|c| c.items.iter().all(|id| selected(id)))
        .map(|c| c.message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn docs(items: &[&str], category: Option<&str>) -> Vec<u8> {
        required_doc_codes(&ids(items), &category.map(str::to_string))
    }

    #[test]
    fn required_docs_empty_without_items() {
        assert!(docs(&[], Some("physician")).is_empty());
    }

    #[test]
    fn required_docs_single_item_adds_base() {
        assert_eq!(docs(&["seniority_cert"], None), vec![2, 7, 13]);
    }

    #[test]
    fn required_docs_are_a_sorted_union_without_duplicates() {
        let expected = vec![1, 2, 3, 6, 7, 8, 9, 10, 11, 13];
        assert_eq!(docs(&["lost_reissue", "inst_change"], None), expected);
        // The checklist must not reshuffle with the order of ticking.
        assert_eq!(docs(&["inst_change", "lost_reissue"], None), expected);
    }

    #[test]
    fn suspend_needs_guild_document_for_nurse_and_physician_only() {
        for c in DEFAULT_CATEGORIES {
            let expected = c.id == "nurse" || c.id == "physician";
            assert_eq!(docs(&["suspend"], Some(c.id)).contains(&1), expected, "{}", c.id);
        }
        assert!(!docs(&["suspend"], None).contains(&1));
        // The condition belongs to 停業, not to the 類別 as such.
        assert!(!docs(&["resume"], Some("nurse")).contains(&1));
    }

    #[test]
    fn unknown_item_needs_only_the_base_set() {
        assert_eq!(docs(&["custom_1_1"], Some("nurse")), BASE_DOC_CODES.to_vec());
    }

    #[test]
    fn table_ids_and_codes_are_unique() {
        let categories: HashSet<_> = DEFAULT_CATEGORIES.iter().map(|c| c.id).collect();
        let items: HashSet<_> = DEFAULT_ITEMS.iter().map(|i| i.id).collect();
        let codes: HashSet<_> = DOCUMENTS.iter().map(|d| d.code).collect();
        assert_eq!(categories.len(), DEFAULT_CATEGORIES.len());
        assert_eq!(items.len(), DEFAULT_ITEMS.len());
        assert_eq!(codes.len(), DOCUMENTS.len());
    }

    #[test]
    fn every_referenced_id_and_code_exists() {
        // The tables are joined by string id at run time, where a typo would
        // just silently drop a document, hint or reminder.
        let item = |id: &str| DEFAULT_ITEMS.iter().any(|i| i.id == id);
        let category = |id: &str| DEFAULT_CATEGORIES.iter().any(|c| c.id == id);
        let doc = |code: u8| !doc_label(code).is_empty();

        for e in ITEM_DOC_CODES {
            assert!(item(e.item_id), "{}", e.item_id);
            assert!(e.codes.iter().all(|&c| doc(c)), "{}", e.item_id);
        }
        for c in ITEM_CONDITIONAL_DOC_CODES {
            assert!(item(c.item_id), "{}", c.item_id);
            assert!(c.categories.iter().all(|id| category(id)), "{}", c.item_id);
            assert!(doc(c.code), "{}", c.code);
        }
        for (id, hint) in ITEM_HINTS {
            assert!(item(id), "{id}");
            assert_eq!(default_item_hint(id), *hint);
            assert!(hint.chars().count() <= crate::storage::MAX_HINT_CHARS, "{id}");
        }
        for c in ITEM_CONFLICTS {
            assert!(c.items.iter().all(|id| item(id)), "{:?}", c.items);
            assert_ne!(c.items[0], c.items[1]);
        }
        assert!(BASE_DOC_CODES.iter().all(|&c| doc(c)));
        // …and no default item is missing its 應備文件.
        for i in DEFAULT_ITEMS {
            assert!(ITEM_DOC_CODES.iter().any(|e| e.item_id == i.id), "{}", i.id);
        }
    }

    #[test]
    fn conflicts_are_found_in_either_order_and_among_others() {
        for c in ITEM_CONFLICTS {
            let [a, b] = c.items;
            assert_eq!(item_conflict(&ids(&[a, b])), Some(c.message));
            assert_eq!(item_conflict(&ids(&[b, "name_change", a])), Some(c.message));
            assert_eq!(item_conflict(&ids(&[a])), None);
            assert_eq!(item_conflict(&ids(&[b])), None);
        }
    }

    #[test]
    fn legitimate_combinations_are_not_flagged() {
        for combo in [
            &[][..],
            &["cessation", "register"],
            &["resume", "cessation"],
            &["inst_change", "suspend"],
            &["name_change", "renew"],
            &["custom_1_1", "suspend"],
        ] {
            assert_eq!(item_conflict(&ids(combo)), None, "{combo:?}");
        }
    }
}
