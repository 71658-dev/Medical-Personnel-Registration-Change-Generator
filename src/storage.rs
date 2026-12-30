//! LocalStorage 的鍵值、載入與驗證。

use crate::data::{default_categories, default_item_hint, default_items, Category, Item, DEFAULT_CATEGORIES, DEFAULT_ITEMS};
use gloo_storage::{LocalStorage, Storage};
use std::collections::HashSet;

pub(crate) const STORAGE_CATEGORIES: &str = "medgen_categories";
pub(crate) const STORAGE_ITEMS: &str = "medgen_items";
/// 科別 (STEP 02's filter tabs) in tab order. Membership still comes from
/// each category's `group`; this key only adds an order the category list
/// alone can't express (see `normalize_groups`).
pub(crate) const STORAGE_GROUPS: &str = "medgen_groups";
/// 分類 (STEP 03's section headings) in display order — the items-side twin
/// of `STORAGE_GROUPS`, with the same absent-key-means-default contract.
pub(crate) const STORAGE_ITEM_GROUPS: &str = "medgen_item_groups";
/// Where an item lands when its saved 分類 is missing and it isn't a default.
pub(crate) const FALLBACK_ITEM_GROUP: &str = "其他";
/// 複製紀錄. Holds applicants' names, hence the same-day limit (`prune_history`).
pub(crate) const STORAGE_HISTORY: &str = "medgen_history";
/// 最近使用 used to have a key of its own; it is now read off 複製紀錄 so the
/// names live in one place only. Kept to delete what old versions left behind.
const STORAGE_LEGACY_NAMES: &str = "medgen_names";
pub(crate) const MAX_HISTORY_LEN: usize = 20;
pub(crate) const MAX_HISTORY_TEXT_CHARS: usize = 500;
pub(crate) const MAX_RECENT_NAMES: usize = 8;
/// Same as the name input's `maxlength`.
pub(crate) const MAX_NAME_CHARS: usize = 50;
const MS_PER_MINUTE: i128 = 60_000;
const MS_PER_DAY: i128 = 86_400_000;
/// Caps for both the editor and the load-time guard.
pub(crate) const MAX_LIST_LEN: usize = 100;
pub(crate) const MAX_LABEL_CHARS: usize = 30;
pub(crate) const MAX_GROUP_CHARS: usize = 10;
/// 申請項目的說明.
pub(crate) const MAX_HINT_CHARS: usize = 30;
/// Ids are ASCII (`custom_<ms>_<n>` at most), so this one counts bytes.
const MAX_ID_LEN: usize = 64;

pub(crate) fn load_categories() -> Vec<Category> {
    validate_categories(LocalStorage::get(STORAGE_CATEGORIES).unwrap_or_default())
}

/// Re-validates a saved 申請類別 list like the other stored keys: drops
/// blank/oversized/duplicate-id rows, caps the length, and falls back to the
/// defaults when nothing usable is left.
fn validate_categories(saved: Vec<Category>) -> Vec<Category> {
    let mut seen = HashSet::new();
    let list: Vec<Category> = saved
        .into_iter()
        .filter(|c| {
            !c.id.is_empty()
                && c.id.len() <= MAX_ID_LEN
                && !c.label.trim().is_empty()
                && c.label.chars().count() <= MAX_LABEL_CHARS
                && !c.group.trim().is_empty()
                && c.group.chars().count() <= MAX_GROUP_CHARS
                && seen.insert(c.id.clone())
        })
        .take(MAX_LIST_LEN)
        .map(|mut c| {
            // Saved before 子分類 existed (or a hand-edited bad value): take
            // the default's 子分類 by id, else none.
            let valid = c.subgroup.as_ref().is_some_and(|s| s.chars().count() <= MAX_GROUP_CHARS);
            if !valid {
                c.subgroup = Some(
                    DEFAULT_CATEGORIES.iter().find(|d| d.id == c.id).map_or("", |d| d.sub).to_string(),
                );
            }
            c
        })
        .collect();
    if list.is_empty() { default_categories() } else { list }
}

/// The 科別 in default tab order: first appearance in `DEFAULT_CATEGORIES`.
pub(crate) fn default_groups() -> Vec<String> {
    normalize_groups(Vec::new(), &category_group_names(&default_categories()))
}

/// The 分類 in default order: first appearance in `DEFAULT_ITEMS`.
pub(crate) fn default_item_groups() -> Vec<String> {
    normalize_groups(Vec::new(), &item_group_names(&default_items()))
}

pub(crate) fn category_group_names(categories: &[Category]) -> Vec<&str> {
    categories.iter().map(|c| c.group.as_str()).collect()
}

pub(crate) fn item_group_names(items: &[Item]) -> Vec<&str> {
    items.iter().map(|i| i.group.as_str()).collect()
}

/// Reconciles a group order (科別 or 分類) with the group names its rows
/// actually use (`used`, in row order): keeps the ordered names that are in
/// use (deduped), then appends any name a row uses that the order doesn't.
/// The tab bar / section list therefore never shows an empty group nor
/// misses one.
pub(crate) fn normalize_groups(order: Vec<String>, used: &[&str]) -> Vec<String> {
    let mut groups: Vec<String> = Vec::new();
    for g in order {
        if !groups.contains(&g) && used.contains(&g.as_str()) {
            groups.push(g);
        }
    }
    for g in used {
        if !groups.iter().any(|existing| existing == g) {
            groups.push(g.to_string());
        }
    }
    groups
}

/// Loads the 科別 order. An absent key means "default order", not "category
/// order" — `save_editor` deletes the key when the order equals the default,
/// which is only lossless if loading starts from that same default.
pub(crate) fn load_groups(categories: &[Category]) -> Vec<String> {
    let order = LocalStorage::get::<Vec<String>>(STORAGE_GROUPS).unwrap_or_else(|_| default_groups());
    normalize_groups(order, &category_group_names(categories))
}

/// Loads the 分類 order, on the same terms as `load_groups`.
pub(crate) fn load_item_groups(items: &[Item]) -> Vec<String> {
    let order = LocalStorage::get::<Vec<String>>(STORAGE_ITEM_GROUPS).unwrap_or_else(|_| default_item_groups());
    normalize_groups(order, &item_group_names(items))
}

pub(crate) fn load_items() -> Vec<Item> {
    validate_items(LocalStorage::get(STORAGE_ITEMS).unwrap_or_default())
}

/// The 申請項目 counterpart of `validate_categories`.
fn validate_items(saved: Vec<Item>) -> Vec<Item> {
    let mut seen = HashSet::new();
    let list: Vec<Item> = saved
        .into_iter()
        .filter(|i| {
            !i.id.is_empty()
                && i.id.len() <= MAX_ID_LEN
                && !i.label.trim().is_empty()
                && i.label.chars().count() <= MAX_LABEL_CHARS
                && seen.insert(i.id.clone())
        })
        .take(MAX_LIST_LEN)
        .map(|mut i| {
            // A list saved before 分類 existed (or a hand-edited bad value):
            // re-file a default item under its default 分類, anything else
            // under 其他, rather than dropping a customised list.
            if i.group.trim().is_empty() || i.group.chars().count() > MAX_GROUP_CHARS {
                i.group = DEFAULT_ITEMS
                    .iter()
                    .find(|d| d.id == i.id)
                    .map_or(FALLBACK_ITEM_GROUP, |d| d.group)
                    .to_string();
            }
            // Likewise for a list saved before 說明 was editable.
            if !i.hint.as_ref().is_some_and(|h| h.chars().count() <= MAX_HINT_CHARS) {
                i.hint = Some(default_item_hint(&i.id).to_string());
            }
            i
        })
        .collect();
    if list.is_empty() { default_items() } else { list }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub(crate) struct HistoryEntry {
    pub(crate) text: String,
    pub(crate) time: u64,
}

/// 載入複製紀錄（驗證後），`now_ms` 為目前時間。Writes the pruned list back:
/// dropping expired names only from memory would leave them on the shared PC's
/// disk until the next copy.
pub(crate) fn load_history(now_ms: u64) -> Vec<HistoryEntry> {
    drop_legacy_names();
    let Ok(mut list) = LocalStorage::get::<Vec<HistoryEntry>>(STORAGE_HISTORY) else {
        // Absent, or unreadable: the latter may still contain names, and
        // nothing else would ever clean it up.
        LocalStorage::delete(STORAGE_HISTORY);
        return Vec::new();
    };
    // `|| is_empty` so a stored `[]` from an older version goes too.
    if prune_history(&mut list, now_ms) || list.is_empty() {
        save_history(&list);
    }
    list
}

/// 移除非當日、空白、過長或超出筆數上限的紀錄。回傳是否有變動。
/// 紀錄含申請人姓名，又存放在共用電腦上，故只保留到當天結束。
pub(crate) fn prune_history(list: &mut Vec<HistoryEntry>, now_ms: u64) -> bool {
    prune_history_with(list, now_ms, timezone_offset_minutes)
}

/// The browser's UTC offset at `ms`, in `Date.getTimezoneOffset` terms:
/// minutes to add to local time to get UTC, so UTC+8 is -480. Looked up per
/// timestamp because it changes with daylight saving.
fn timezone_offset_minutes(ms: u64) -> i32 {
    js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(ms as f64)).get_timezone_offset() as i32
}

/// `prune_history` without the browser, for tests.
fn prune_history_with(list: &mut Vec<HistoryEntry>, now_ms: u64, offset_at: impl Fn(u64) -> i32) -> bool {
    let before = list.len();
    let today = local_day(now_ms, offset_at(now_ms));
    list.retain(|e| {
        !e.text.trim().is_empty()
            && e.text.chars().count() <= MAX_HISTORY_TEXT_CHARS
            && local_day(e.time, offset_at(e.time)) == today
    });
    list.truncate(MAX_HISTORY_LEN);
    list.len() != before
}

/// Number of the local calendar day `ms` falls on. `i128` because the stored
/// time is unchecked input and any `u64` has to fit.
fn local_day(ms: u64, offset_minutes: i32) -> i128 {
    (i128::from(ms) - i128::from(offset_minutes) * MS_PER_MINUTE).div_euclid(MS_PER_DAY)
}

pub(crate) fn save_history(list: &[HistoryEntry]) {
    if list.is_empty() {
        LocalStorage::delete(STORAGE_HISTORY);
    } else {
        let _ = LocalStorage::set(STORAGE_HISTORY, list);
    }
}

/// 刪除所有含姓名的鍵。
pub(crate) fn clear_history() {
    LocalStorage::delete(STORAGE_HISTORY);
    drop_legacy_names();
}

/// 刪除舊版另存的「最近使用」姓名（現由複製紀錄推得）。
pub(crate) fn drop_legacy_names() {
    LocalStorage::delete(STORAGE_LEGACY_NAMES);
}

/// 最近使用的姓名，由複製紀錄推得（新到舊、不重複、最多 8 個）。
pub(crate) fn recent_names(list: &[HistoryEntry]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for e in list {
        // No 申辦 means the text isn't one of ours, so it names nobody.
        let Some((name, _)) = e.text.split_once("申辦") else { continue };
        let name = name.trim();
        if !name.is_empty() && name.chars().count() <= MAX_NAME_CHARS && !names.iter().any(|n| n == name) {
            names.push(name.to_string());
        }
    }
    names.truncate(MAX_RECENT_NAMES);
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    const TAIPEI: i32 = -480;
    /// 2026-11-10 00:00 in Taipei (2026-11-09 16:00 UTC).
    const MIDNIGHT: u64 = 1_794_240_000_000;
    const HOUR: u64 = 3_600_000;

    fn entry(text: &str, time: u64) -> HistoryEntry {
        HistoryEntry { text: text.to_string(), time }
    }

    fn category(id: &str, label: &str, group: &str, subgroup: Option<&str>) -> Category {
        Category {
            id: id.to_string(),
            label: label.to_string(),
            group: group.to_string(),
            subgroup: subgroup.map(str::to_string),
        }
    }

    fn item(id: &str, label: &str, group: &str) -> Item {
        Item { id: id.to_string(), label: label.to_string(), group: group.to_string(), hint: Some(String::new()) }
    }

    fn strings(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    // ---- 複製紀錄

    /// Prunes one entry copied at `time` as of `now`, both in Taipei.
    fn survives(time: u64, now: u64) -> bool {
        let mut list = vec![entry("王小明申辦醫師到期換發", time)];
        let changed = prune_history_with(&mut list, now, |_| TAIPEI);
        assert_eq!(changed, list.is_empty());
        !list.is_empty()
    }

    #[test]
    fn local_day_turns_at_taipei_midnight() {
        assert_eq!(local_day(MIDNIGHT - 1, TAIPEI) + 1, local_day(MIDNIGHT, TAIPEI));
        assert_eq!(local_day(MIDNIGHT, TAIPEI), local_day(MIDNIGHT + 24 * HOUR - 1, TAIPEI));
        // In UTC the same instant is mid-afternoon, so nothing turns.
        assert_eq!(local_day(MIDNIGHT - 1, 0), local_day(MIDNIGHT, 0));
    }

    #[test]
    fn history_lasts_until_local_midnight() {
        assert!(survives(MIDNIGHT, MIDNIGHT + 24 * HOUR - 1));
        assert!(!survives(MIDNIGHT - 1, MIDNIGHT));
        // 07:59 and 08:01 are one local day though they straddle UTC's.
        assert!(survives(MIDNIGHT + 8 * HOUR - 60_000, MIDNIGHT + 8 * HOUR + 60_000));
        // The same clock time a day later is another day.
        assert!(!survives(MIDNIGHT + 9 * HOUR, MIDNIGHT + 33 * HOUR));
    }

    #[test]
    fn history_from_the_future_goes_only_when_on_another_day() {
        assert!(survives(MIDNIGHT + 2 * HOUR, MIDNIGHT + HOUR));
        assert!(!survives(MIDNIGHT + 25 * HOUR, MIDNIGHT + HOUR));
        assert!(!survives(u64::MAX, MIDNIGHT));
    }

    #[test]
    fn history_uses_the_offset_of_each_timestamp() {
        // Clocks go back between the two (UTC-4 → UTC-5): 00:30 local before
        // the change and 23:30 after it are the same day. Judging both by the
        // later offset would put the first at 23:30 the day before.
        let change = 1_793_512_800_000; // 2026-11-01 06:00 UTC, New York
        let offset = |ms: u64| if ms < change { 240 } else { 300 };
        let early = change - 90 * 60_000; // 04:30 UTC = 00:30 local
        let late = change + 22 * HOUR + 30 * 60_000; // next day 04:30 UTC = 23:30 local
        let mut list = vec![entry("王小明申辦醫師到期換發", early)];
        assert!(!prune_history_with(&mut list, late, offset));
        assert!(prune_history_with(&mut list, late, |_| 300));
    }

    #[test]
    fn prune_drops_blank_and_oversized_text_by_characters() {
        let longest = "字".repeat(MAX_HISTORY_TEXT_CHARS);
        let mut list = vec![
            entry("", MIDNIGHT),
            entry(" \u{3000}", MIDNIGHT),
            entry(&"字".repeat(MAX_HISTORY_TEXT_CHARS + 1), MIDNIGHT),
            entry(&longest, MIDNIGHT),
        ];
        assert!(prune_history_with(&mut list, MIDNIGHT, |_| TAIPEI));
        assert_eq!(list, vec![entry(&longest, MIDNIGHT)]);
        assert!(!prune_history_with(&mut list, MIDNIGHT, |_| TAIPEI));
    }

    #[test]
    fn prune_keeps_the_newest_entries_up_to_the_cap() {
        let full: Vec<_> = (0..MAX_HISTORY_LEN + 5).map(|n| entry(&format!("{n}"), MIDNIGHT)).collect();
        let mut list = full.clone();
        assert!(prune_history_with(&mut list, MIDNIGHT, |_| TAIPEI));
        assert_eq!(list, full[..MAX_HISTORY_LEN]);
    }

    #[test]
    fn recent_names_are_deduped_newest_first_and_capped() {
        let list = [
            entry("王小明申辦醫師到期換發", 3),
            entry("李大華申辦藥師遺失補發", 2),
            entry("王小明申辦醫師停業登記", 1),
            entry("申辦醫師停業登記", 1),
            entry("不是主旨的文字", 1),
        ];
        assert_eq!(recent_names(&list), strings(&["王小明", "李大華"]));

        let many: Vec<_> = (0..12).map(|n| entry(&format!("申請人{n}申辦醫師到期換發"), 1)).collect();
        let names = recent_names(&many);
        assert_eq!(names.len(), MAX_RECENT_NAMES);
        assert_eq!(names[0], "申請人0");
    }

    #[test]
    fn recent_names_measure_characters_not_bytes() {
        // 20 characters are 60 bytes, which the old byte limit of 50 dropped.
        let long = "名".repeat(20);
        let too_long = "名".repeat(MAX_NAME_CHARS + 1);
        let list = [entry(&format!("{long}申辦醫師到期換發"), 1), entry(&format!("{too_long}申辦醫師到期換發"), 1)];
        assert_eq!(recent_names(&list), vec![long]);
    }

    // ---- 科別／分類

    #[test]
    fn normalize_groups_keeps_order_drops_unused_appends_missing() {
        let order = strings(&["乙", "空", "乙", "甲"]);
        assert_eq!(normalize_groups(order, &["甲", "丙", "乙", "丙"]), strings(&["乙", "甲", "丙"]));
        assert_eq!(normalize_groups(Vec::new(), &["乙", "甲", "乙"]), strings(&["乙", "甲"]));
        assert!(normalize_groups(strings(&["甲"]), &[]).is_empty());
    }

    #[test]
    fn default_group_orders() {
        assert_eq!(default_groups(), strings(&["醫政科", "食藥科", "心健科"]));
        assert_eq!(default_item_groups(), strings(&["執業登記", "變更登記", "執照補換發", "證明文件"]));
    }

    // ---- 清單驗證

    #[test]
    fn defaults_pass_validation_unchanged() {
        assert_eq!(validate_categories(default_categories()), default_categories());
        assert_eq!(validate_items(default_items()), default_items());
    }

    #[test]
    fn unusable_lists_fall_back_to_defaults() {
        assert_eq!(validate_categories(Vec::new()), default_categories());
        assert_eq!(validate_categories(vec![category("a", " ", "科", None)]), default_categories());
        assert_eq!(validate_items(Vec::new()), default_items());
        assert_eq!(validate_items(vec![item("", "項目", "類")]), default_items());
    }

    #[test]
    fn category_validation_drops_bad_rows() {
        let longest = "字".repeat(MAX_LABEL_CHARS);
        let saved = vec![
            category("ok", &longest, "科", Some("")),
            category("ok", "重複的 id", "科", Some("")),
            category("", "沒有 id", "科", Some("")),
            category(&"x".repeat(MAX_ID_LEN + 1), "id 過長", "科", Some("")),
            category("blank", "  ", "科", Some("")),
            category("long", &"字".repeat(MAX_LABEL_CHARS + 1), "科", Some("")),
            category("nogroup", "沒有科別", " ", Some("")),
            category("longgroup", "科別過長", &"科".repeat(MAX_GROUP_CHARS + 1), Some("")),
        ];
        assert_eq!(validate_categories(saved), vec![category("ok", &longest, "科", Some(""))]);
    }

    #[test]
    fn a_rejected_row_does_not_claim_its_id() {
        let saved = vec![item("a", "", "類"), item("a", "項目", "類")];
        assert_eq!(validate_items(saved), vec![item("a", "項目", "類")]);
    }

    #[test]
    fn category_subgroup_is_back_filled_only_when_absent_or_invalid() {
        let saved = vec![
            category("nurse", "護理師", "醫政科", None),
            category("physician", "醫師", "醫政科", Some("")),
            category("custom_1_1", "自訂", "醫政科", None),
            category("dentist", "牙醫師", "醫政科", Some(&"長".repeat(MAX_GROUP_CHARS + 1))),
        ];
        let subs: Vec<_> = validate_categories(saved).into_iter().map(|c| c.subgroup).collect();
        assert_eq!(subs, [Some("護理助產"), Some(""), Some(""), Some("醫師類")].map(|s| s.map(str::to_string)));
    }

    #[test]
    fn item_group_is_back_filled() {
        let saved = vec![
            item("renew", "到期換發", ""),
            item("custom_1_1", "自訂", ""),
            item("suspend", "停業", &"長".repeat(MAX_GROUP_CHARS + 1)),
            item("resume", "復業", "自訂分類"),
        ];
        let groups: Vec<_> = validate_items(saved).into_iter().map(|i| i.group).collect();
        assert_eq!(groups, strings(&["執照補換發", FALLBACK_ITEM_GROUP, "執業登記", "自訂分類"]));
    }

    #[test]
    fn item_hint_is_back_filled_only_when_absent_or_invalid() {
        let with_hint = |id: &str, hint: Option<&str>| Item { hint: hint.map(str::to_string), ..item(id, id, "類") };
        let saved = vec![
            with_hint("name_change", None),
            with_hint("suspend", Some("")),
            with_hint("resume", Some("自訂說明")),
            with_hint("custom_1_1", None),
            with_hint("lost_reissue", Some(&"長".repeat(MAX_HINT_CHARS + 1))),
        ];
        let items = validate_items(saved);
        let hints: Vec<_> = items.iter().map(Item::hint).collect();
        assert_eq!(hints, ["申請人改名", "", "自訂說明", "", "執業執照遺失"]);
    }

    #[test]
    fn lists_are_capped() {
        let n = MAX_LIST_LEN + 1;
        let categories = (0..n).map(|n| category(&format!("c{n}"), "類別", "科", None)).collect();
        let items = (0..n).map(|n| item(&format!("i{n}"), "項目", "類")).collect();
        assert_eq!(validate_categories(categories).len(), MAX_LIST_LEN);
        assert_eq!(validate_items(items).len(), MAX_LIST_LEN);
    }

    #[test]
    fn rows_saved_by_older_versions_still_parse() {
        use serde::de::value::{Error, MapDeserializer};
        use serde::Deserialize;

        // Field by field rather than from JSON text: serde_json isn't a
        // dependency, and what matters is the fields' `#[serde(default)]`.
        let row = [("id", "nurse"), ("label", "護理師"), ("group", "醫政科")];
        let c = Category::deserialize(MapDeserializer::<_, Error>::new(row.into_iter())).unwrap();
        assert_eq!(c.subgroup, None);
        assert_eq!(validate_categories(vec![c])[0].sub(), "護理助產");

        let row = [("id", "renew"), ("label", "到期換發")];
        let i = Item::deserialize(MapDeserializer::<_, Error>::new(row.into_iter())).unwrap();
        assert_eq!(i.hint, None);
        let i = &validate_items(vec![i])[0];
        assert_eq!(i.group, "執照補換發");
        assert_eq!(i.hint(), default_item_hint("renew"));
    }
}
