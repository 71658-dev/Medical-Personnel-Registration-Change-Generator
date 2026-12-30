//! 編輯申請類別／申請項目的視窗。

use super::*;

pub(crate) enum EditorMsg {
    Open(EditorKind),
    /// 取消, ✕, the backdrop and Escape. Asks first when there are unsaved
    /// edits; while that question is showing, it means "never mind".
    Close,
    KeepEditing,
    Discard,
    AddRow,
    UpdateLabel(usize, String),
    UpdateGroup(usize, u32),
    UpdateSubgroup(usize, String),
    UpdateHint(usize, String),
    MoveRow(usize, bool),
    AddGroup,
    RenameGroup(usize, String),
    MoveGroup(usize, bool),
    DeleteGroup(usize),
    DeleteRow(usize),
    ResetDefaults,
    Save,
}

/// Which list the editor sheet is working on.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum EditorKind {
    Categories,
    Items,
}

impl EditorKind {
    pub(crate) fn noun(self) -> &'static str {
        match self {
            EditorKind::Categories => "申請類別",
            EditorKind::Items => "申請項目",
        }
    }

    /// What this list's groups are called: 科別 (STEP 02's filter tabs) or
    /// 分類 (STEP 03's section headings).
    pub(crate) fn group_noun(self) -> &'static str {
        match self {
            EditorKind::Categories => "科別",
            EditorKind::Items => "分類",
        }
    }

    /// The 編輯 button that opens this sheet — where focus goes back to.
    pub(crate) fn edit_btn_id(self) -> &'static str {
        match self {
            EditorKind::Categories => "editCategoriesBtn",
            EditorKind::Items => "editItemsBtn",
        }
    }

    /// Counter unit for the group rows' "N 類 / N 項".
    pub(crate) fn row_unit(self) -> &'static str {
        match self {
            EditorKind::Categories => "類",
            EditorKind::Items => "項",
        }
    }
}

/// One editable row. `group` is the `EditorGroup::key` of the row's 科別 /
/// 分類 (0 = none).
#[derive(Clone, PartialEq)]
pub(crate) struct EditorRow {
    pub(crate) id: String,
    pub(crate) label: String,
    pub(crate) group: u32,
    // 子分類 (categories sheet only; always empty for items).
    pub(crate) subgroup: String,
    // 說明 (items sheet only; always empty for categories).
    pub(crate) hint: String,
}

/// One editable 科別 (categories sheet) or 分類 (items sheet). Rows point at
/// it by `key`, not by name, so renaming a group carries its rows along — and a half-typed
/// name that briefly matches another 科別 can't merge the two.
#[derive(Clone, PartialEq)]
pub(crate) struct EditorGroup {
    pub(crate) key: u32,
    pub(crate) name: String,
    // The live name this draft started from (None for one added this
    // session), so a rename can keep STEP 02's selected tab on it.
    pub(crate) original: Option<String>,
}

/// Which list `rendered` should focus the last input of.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum EditorFocus {
    Row,
    Group,
}

/// What a draft amounts to: rows as `[id, label, group name, 子分類,
/// 說明]`, plus the group order. Groups are compared by name because 恢復預設 hands out fresh
/// keys, and text is trimmed because saving trims it.
#[derive(PartialEq)]
struct DraftContent {
    rows: Vec<[String; 5]>,
    groups: Vec<String>,
}

/// A draft that passed `EditorState::validate`, trimmed and with group keys
/// resolved to names.
#[derive(Debug, PartialEq)]
pub(crate) struct ValidDraft {
    pub(crate) rows: Vec<ValidRow>,
    pub(crate) groups: Vec<String>,
}

#[derive(Debug, PartialEq)]
pub(crate) struct ValidRow {
    pub(crate) id: String,
    pub(crate) label: String,
    pub(crate) group: String,
    pub(crate) subgroup: String,
    // 說明 (items sheet only; always empty for categories).
    pub(crate) hint: String,
}

/// Draft state of the open editor sheet. Edits stay here until 儲存; leaving
/// any other way throws them away, after a confirmation if there are any.
pub(crate) struct EditorState {
    pub(crate) kind: EditorKind,
    pub(crate) rows: Vec<EditorRow>,
    // 科別 / 分類 in display order.
    pub(crate) groups: Vec<EditorGroup>,
    pub(crate) error: Option<String>,
    // Suffix for new rows' ids, so two rows added in the same millisecond
    // still get distinct ids.
    pub(crate) next_seq: u32,
    pub(crate) next_group_key: u32,
    // What the sheet was opened with, for `is_dirty`.
    original: DraftContent,
    // The 放棄修改 question is showing.
    confirm_close: bool,
    // What had focus when the question appeared, so 繼續編輯 resumes there.
    resume_focus: Option<web_sys::HtmlElement>,
}

impl EditorState {
    /// Builds a draft, giving each group a key and pointing rows at it.
    /// `rows` is `[id, label, group name, 子分類, 說明]`.
    pub(crate) fn build<'a>(kind: EditorKind, rows: impl Iterator<Item = [&'a str; 5]>, groups: &[String]) -> Self {
        let groups: Vec<EditorGroup> = groups
            .iter()
            .enumerate()
            .map(|(n, g)| EditorGroup { key: n as u32 + 1, name: g.clone(), original: Some(g.clone()) })
            .collect();
        let rows: Vec<EditorRow> = rows
            .map(|[id, label, group, sub, hint]| EditorRow {
                id: id.to_string(),
                label: label.to_string(),
                group: groups.iter().find(|g| g.name == group).map_or(0, |g| g.key),
                subgroup: sub.to_string(),
                hint: hint.to_string(),
            })
            .collect();
        let next_group_key = groups.len() as u32 + 1;
        EditorState {
            kind,
            original: draft_content(&rows, &groups),
            rows,
            groups,
            error: None,
            next_seq: 0,
            next_group_key,
            confirm_close: false,
            resume_focus: None,
        }
    }

    /// Whether closing now would lose anything. Compared by content rather
    /// than flagged per edit, so undoing an edit by hand makes it clean again.
    pub(crate) fn is_dirty(&self) -> bool {
        draft_content(&self.rows, &self.groups) != self.original
    }

    /// Checks the draft and resolves it into what would be saved, or returns
    /// the message to show. No browser access, so it is unit-testable.
    pub(crate) fn validate(&self) -> Result<ValidDraft, String> {
        let noun = self.kind.noun();

        if self.rows.is_empty() {
            return Err(format!("至少需要保留一個{}", noun));
        }

        // Groups first: rows are checked against the resolved names.
        let gn = self.kind.group_noun();
        let mut group_names: Vec<(u32, String)> = Vec::with_capacity(self.groups.len());
        for (n, g) in self.groups.iter().enumerate() {
            let name = g.name.trim().to_string();
            if name.is_empty() {
                return Err(format!("第 {} 個{}的名稱不可空白", n + 1, gn));
            }
            if name.chars().count() > MAX_GROUP_CHARS || name == "全部" {
                return Err(format!("{}「{}」無效（最多 {} 字，且不可為「全部」）", gn, name, MAX_GROUP_CHARS));
            }
            if group_names.iter().any(|(_, existing)| *existing == name) {
                return Err(format!("{}「{}」重複了", gn, name));
            }
            if !self.rows.iter().any(|r| r.group == g.key) {
                return Err(format!("{}「{}」沒有任何{}，請指派{}或刪除此{}", gn, name, noun, noun, gn));
            }
            group_names.push((g.key, name));
        }

        let mut labels: HashSet<String> = HashSet::new();
        let mut rows: Vec<ValidRow> = Vec::with_capacity(self.rows.len());
        for (n, row) in self.rows.iter().enumerate() {
            let label = row.label.trim().to_string();
            if label.is_empty() {
                return Err(format!("第 {} 列的名稱不可空白", n + 1));
            }
            if label.chars().count() > MAX_LABEL_CHARS {
                return Err(format!("「{}」超過 {} 個字", label, MAX_LABEL_CHARS));
            }
            if clean_parentheses(&label).is_empty() {
                return Err(format!("「{}」去掉括號後沒有文字，無法產生主旨", label));
            }
            if !labels.insert(label.clone()) {
                return Err(format!("「{}」重複了", label));
            }
            let group = match group_names.iter().find(|(key, _)| *key == row.group) {
                Some((_, name)) => name.clone(),
                None => return Err(format!("「{}」需要選擇{}", label, gn)),
            };
            let sub = row.subgroup.trim().to_string();
            if sub.chars().count() > MAX_GROUP_CHARS {
                return Err(format!("子分類「{}」超過 {} 個字", sub, MAX_GROUP_CHARS));
            }
            let hint = row.hint.trim().to_string();
            if hint.chars().count() > MAX_HINT_CHARS {
                return Err(format!("「{}」的說明超過 {} 個字", label, MAX_HINT_CHARS));
            }
            rows.push(ValidRow { id: row.id.clone(), label, group, subgroup: sub, hint });
        }

        Ok(ValidDraft { rows, groups: group_names.into_iter().map(|(_, name)| name).collect() })
    }

    pub(crate) fn for_categories(categories: &[Category], groups: &[String]) -> Self {
        let rows = categories.iter().map(|c| [c.id.as_str(), c.label.as_str(), c.group.as_str(), c.sub(), ""]);
        Self::build(EditorKind::Categories, rows, groups)
    }

    pub(crate) fn for_items(items: &[Item], groups: &[String]) -> Self {
        let rows = items.iter().map(|i| [i.id.as_str(), i.label.as_str(), i.group.as_str(), "", i.hint()]);
        Self::build(EditorKind::Items, rows, groups)
    }
}

fn draft_content(rows: &[EditorRow], groups: &[EditorGroup]) -> DraftContent {
    DraftContent {
        rows: rows
            .iter()
            .map(|r| {
                let group = groups.iter().find(|g| g.key == r.group).map_or("", |g| g.name.trim());
                [
                    r.id.clone(),
                    r.label.trim().to_string(),
                    group.to_string(),
                    r.subgroup.trim().to_string(),
                    r.hint.trim().to_string(),
                ]
            })
            .collect(),
        groups: groups.iter().map(|g| g.name.trim().to_string()).collect(),
    }
}

impl App {
    pub(crate) fn update_editor(&mut self, ctx: &Context<Self>, msg: EditorMsg) -> bool {
        match msg {
            EditorMsg::Open(kind) => {
                // The tour owns the screen while it runs (and restores a form
                // snapshot keyed on these lists' ids when it closes).
                if self.tutorial_step.is_some() {
                    return false;
                }
                self.open_editor(kind);
                self.name_suggestions_open = false;
                // The sheet itself, not its first field: that would pop the
                // keyboard on a phone.
                focus_later(vec![EDITOR_SHEET.to_string()]);
                true
            }
            EditorMsg::Close => {
                // Sent on every Escape, so usually there is nothing to close.
                let Some(editor) = self.editor.as_mut() else { return false };
                if editor.confirm_close {
                    return self.update_editor(ctx, EditorMsg::KeepEditing);
                }
                if !editor.is_dirty() {
                    return self.update_editor(ctx, EditorMsg::Discard);
                }
                editor.confirm_close = true;
                editor.resume_focus = active_element().filter(|el| matches!(el.closest(EDITOR_SHEET), Ok(Some(_))));
                focus_later(vec!["#editorKeepBtn".to_string()]);
                true
            }
            EditorMsg::KeepEditing => {
                let Some(editor) = self.editor.as_mut() else { return false };
                editor.confirm_close = false;
                let resume = editor.resume_focus.take();
                // Delayed: the fields are `inert` until the next render.
                Timeout::new(0, move || match resume {
                    Some(el) if el.is_connected() => {
                        let _ = el.focus();
                    }
                    _ => focus_first(&[EDITOR_SHEET.to_string()]),
                })
                .forget();
                true
            }
            EditorMsg::Discard => {
                let Some(editor) = self.editor.take() else { return false };
                focus_later(vec![format!("#{}", editor.kind.edit_btn_id())]);
                true
            }
            EditorMsg::AddRow => {
                let tab = self.selected_group_tab.clone();
                let Some(editor) = self.editor.as_mut() else { return false };
                if editor.rows.len() >= MAX_LIST_LEN {
                    editor.error = Some(format!("最多只能有 {} 個{}", MAX_LIST_LEN, editor.kind.noun()));
                    return true;
                }
                // New categories land in the tab the user is looking at;
                // otherwise (and for items) in the last row's group — the
                // likeliest intent either way.
                let tab_group = if editor.kind == EditorKind::Categories {
                    editor.groups.iter().find(|g| g.original.as_deref() == Some(tab.as_str())).map(|g| g.key)
                } else {
                    None
                };
                let group = tab_group
                    .or_else(|| editor.rows.last().map(|r| r.group))
                    .filter(|key| editor.groups.iter().any(|g| g.key == *key))
                    .or_else(|| editor.groups.first().map(|g| g.key))
                    .unwrap_or(0);
                editor.next_seq += 1;
                editor.rows.push(EditorRow {
                    id: format!("custom_{}_{}", js_sys::Date::now() as u64, editor.next_seq),
                    label: String::new(),
                    group,
                    subgroup: String::new(),
                    hint: String::new(),
                });
                editor.error = None;
                self.editor_focus_last = Some(EditorFocus::Row);
                true
            }
            EditorMsg::AddGroup => {
                let Some(editor) = self.editor.as_mut() else { return false };
                if editor.groups.len() >= MAX_LIST_LEN {
                    editor.error = Some(format!("最多只能有 {} 個{}", MAX_LIST_LEN, editor.kind.group_noun()));
                    return true;
                }
                editor.groups.push(EditorGroup { key: editor.next_group_key, name: String::new(), original: None });
                editor.next_group_key += 1;
                editor.error = None;
                self.editor_focus_last = Some(EditorFocus::Group);
                true
            }
            EditorMsg::RenameGroup(idx, value) => {
                let Some(editor) = self.editor.as_mut() else { return false };
                if let Some(group) = editor.groups.get_mut(idx) {
                    group.name = value;
                }
                editor.error = None;
                true
            }
            EditorMsg::MoveGroup(idx, up) => {
                let Some(editor) = self.editor.as_mut() else { return false };
                let target = if up { idx.checked_sub(1) } else { Some(idx + 1) };
                match target {
                    Some(t) if t < editor.groups.len() && idx < editor.groups.len() => {
                        editor.groups.swap(idx, t);
                        focus_after_move("groups", t, up);
                        true
                    }
                    _ => false,
                }
            }
            EditorMsg::DeleteGroup(idx) => {
                let Some(editor) = self.editor.as_mut() else { return false };
                let Some(group) = editor.groups.get(idx) else { return false };
                // Deleting a group never deletes or silently re-files its
                // rows — the user moves or removes them first.
                let used = editor.rows.iter().filter(|r| r.group == group.key).count();
                if used > 0 {
                    let gn = editor.kind.group_noun();
                    let name = if group.name.trim().is_empty() { format!("此{}", gn) } else { group.name.trim().to_string() };
                    editor.error = Some(format!(
                        "「{}」還有 {} 個{}，請先改到其他{}或刪除",
                        name,
                        used,
                        editor.kind.noun(),
                        gn
                    ));
                } else {
                    editor.groups.remove(idx);
                    editor.error = None;
                    focus_after_delete("groups", idx);
                }
                true
            }
            EditorMsg::UpdateLabel(idx, value) => {
                let Some(editor) = self.editor.as_mut() else { return false };
                if let Some(row) = editor.rows.get_mut(idx) {
                    row.label = value;
                }
                editor.error = None;
                true
            }
            EditorMsg::UpdateSubgroup(idx, value) => {
                let Some(editor) = self.editor.as_mut() else { return false };
                if let Some(row) = editor.rows.get_mut(idx) {
                    row.subgroup = value;
                }
                editor.error = None;
                true
            }
            EditorMsg::UpdateHint(idx, value) => {
                let Some(editor) = self.editor.as_mut() else { return false };
                if let Some(row) = editor.rows.get_mut(idx) {
                    row.hint = value;
                }
                editor.error = None;
                true
            }
            EditorMsg::UpdateGroup(idx, value) => {
                let Some(editor) = self.editor.as_mut() else { return false };
                if let Some(row) = editor.rows.get_mut(idx) {
                    row.group = value;
                }
                editor.error = None;
                true
            }
            EditorMsg::MoveRow(idx, up) => {
                let Some(editor) = self.editor.as_mut() else { return false };
                let target = if up { idx.checked_sub(1) } else { Some(idx + 1) };
                match target {
                    Some(t) if t < editor.rows.len() && idx < editor.rows.len() => {
                        editor.rows.swap(idx, t);
                        focus_after_move("rows", t, up);
                        true
                    }
                    _ => false,
                }
            }
            EditorMsg::DeleteRow(idx) => {
                let Some(editor) = self.editor.as_mut() else { return false };
                if idx < editor.rows.len() {
                    editor.rows.remove(idx);
                    focus_after_delete("rows", idx);
                }
                editor.error = None;
                true
            }
            EditorMsg::ResetDefaults => {
                let Some(editor) = self.editor.as_mut() else { return false };
                let (mut fresh, live_groups) = match editor.kind {
                    EditorKind::Categories => {
                        (EditorState::for_categories(&default_categories(), &default_groups()), &self.groups)
                    }
                    EditorKind::Items => {
                        (EditorState::for_items(&default_items(), &default_item_groups()), &self.item_groups)
                    }
                };
                // A default group only "was" a live one if the live list has it.
                for g in &mut fresh.groups {
                    if !live_groups.contains(&g.name) {
                        g.original = None;
                    }
                }
                fresh.next_seq = editor.next_seq;
                // Still the same session: 恢復預設 is itself an unsaved edit.
                std::mem::swap(&mut fresh.original, &mut editor.original);
                *editor = fresh;
                true
            }
            EditorMsg::Save => {
                match self.save_editor(ctx) {
                    Ok(kind) => {
                        self.show_toast(ctx, format!("已儲存{}", kind.noun()), false);
                    }
                    Err(message) => {
                        if let Some(editor) = self.editor.as_mut() {
                            editor.error = Some(message);
                        }
                    }
                }
                true
            }
        }
    }

    /// Opens the editor sheet with a draft copy of the chosen list.
    pub(crate) fn open_editor(&mut self, kind: EditorKind) {
        self.editor = Some(match kind {
            EditorKind::Categories => EditorState::for_categories(&self.categories, &self.groups),
            EditorKind::Items => EditorState::for_items(&self.items, &self.item_groups),
        });
    }

    /// Validates the draft and, if it passes, makes it the live list:
    /// persists it (or clears the key when it matches the defaults, so later
    /// changes to the built-in tables still reach this browser), then drops
    /// any selection that pointed at a deleted row. Returns the error message
    /// on failure, leaving everything untouched.
    pub(crate) fn save_editor(&mut self, ctx: &Context<Self>) -> Result<EditorKind, String> {
        let Some(editor) = self.editor.as_ref() else { return Err(String::new()) };
        let kind = editor.kind;
        let ValidDraft { rows, groups } = editor.validate()?;

        match kind {
            EditorKind::Categories => {
                // Follow a renamed 科別 with the selected tab before the
                // generic "tab no longer exists" fallback below.
                if let Some(g) = editor
                    .groups
                    .iter()
                    .find(|g| g.original.as_deref() == Some(self.selected_group_tab.as_str()))
                {
                    self.selected_group_tab = g.name.trim().to_string();
                }
                self.categories = rows
                    .into_iter()
                    .map(|r| Category { id: r.id, label: r.label, group: r.group, subgroup: Some(r.subgroup) })
                    .collect();
                self.groups = groups;
                if self.categories == default_categories() {
                    LocalStorage::delete(STORAGE_CATEGORIES);
                } else {
                    let _ = LocalStorage::set(STORAGE_CATEGORIES, &self.categories);
                }
                if self.groups == default_groups() {
                    LocalStorage::delete(STORAGE_GROUPS);
                } else {
                    let _ = LocalStorage::set(STORAGE_GROUPS, &self.groups);
                }
                if let Some(cat_id) = &self.selected_category {
                    if !self.categories.iter().any(|c| &c.id == cat_id) {
                        self.selected_category = None;
                    }
                }
                if self.selected_group_tab != "全部" && !self.groups.contains(&self.selected_group_tab) {
                    self.selected_group_tab = "全部".to_string();
                }
            }
            EditorKind::Items => {
                self.items = rows
                    .into_iter()
                    .map(|r| Item { id: r.id, label: r.label, group: r.group, hint: Some(r.hint) })
                    .collect();
                self.item_groups = groups;
                if self.items == default_items() {
                    LocalStorage::delete(STORAGE_ITEMS);
                } else {
                    let _ = LocalStorage::set(STORAGE_ITEMS, &self.items);
                }
                if self.item_groups == default_item_groups() {
                    LocalStorage::delete(STORAGE_ITEM_GROUPS);
                } else {
                    let _ = LocalStorage::set(STORAGE_ITEM_GROUPS, &self.item_groups);
                }
                let items = &self.items;
                self.selected_items.retain(|id| items.iter().any(|i| &i.id == id));
            }
        }

        self.editor = None;
        focus_later(vec![format!("#{}", kind.edit_btn_id())]);
        // A relabel changes the generated text even with the same selections.
        self.schedule_auto_copy(ctx);
        Ok(kind)
    }

    /// The small pencil capsule in STEP 02/03's head that opens the editor.
    /// Disabled while the tour runs (`Msg::Editor(EditorMsg::Open)` is inert then anyway).
    pub(crate) fn view_edit_btn(&self, ctx: &Context<Self>, kind: EditorKind) -> Html {
        let label = format!("編輯{}", kind.noun());
        html! {
            <button
                type="button"
                id={kind.edit_btn_id()}
                class="edit-btn"
                title={label.clone()}
                aria-label={label}
                disabled={self.tutorial_step.is_some()}
                onclick={ctx.link().callback(move |_| Msg::Editor(EditorMsg::Open(kind)))}
            >
                <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round">
                    <path d="M12 20h9"/>
                    <path d="M16.5 3.5a2.12 2.12 0 013 3L7 19l-4 1 1-4z"/>
                </svg>
                {"編輯"}
            </button>
        }
    }

    /// The add/edit/delete/reorder sheet for whichever list `self.editor`
    /// holds a draft of. Rendered at the app-shell level (like the centered
    /// tour panel) so its backdrop-filter has the page to sample.
    pub(crate) fn view_editor(&self, ctx: &Context<Self>) -> Html {
        let Some(editor) = self.editor.as_ref() else { return html! {} };
        let kind = editor.kind;
        let noun = kind.noun();
        let is_categories = kind == EditorKind::Categories;
        let gn = kind.group_noun();
        let unit = kind.row_unit();
        let confirming = editor.confirm_close;
        // Behind the question nothing else in the sheet can be reached.
        let inert = confirming.then_some("");
        let last = editor.rows.len().saturating_sub(1);
        let last_group = editor.groups.len().saturating_sub(1);
        let group_display = |g: &EditorGroup| -> String {
            let name = g.name.trim();
            if name.is_empty() { format!("（未命名{}）", gn) } else { name.to_string() }
        };

        html! {
            <>
                <div class="editor-backdrop" onclick={ctx.link().callback(|_| Msg::Editor(EditorMsg::Close))}></div>
                <div
                    class="editor-sheet"
                    role="dialog"
                    aria-modal="true"
                    aria-label={format!("編輯{}", noun)}
                    tabindex="-1"
                    onkeydown={Callback::from(editor_keydown)}
                >
                    <div class="editor-head" inert={inert}>
                        <div>
                            <div class="card-kicker">{"自訂選項"}</div>
                            <div class="card-title">{format!("編輯{}", noun)}</div>
                        </div>
                        <button
                            type="button"
                            class="tutorial-close"
                            onclick={ctx.link().callback(|_| Msg::Editor(EditorMsg::Close))}
                            aria-label="關閉"
                        >
                            {icon_close()}
                        </button>
                    </div>
                    <p class="editor-hint">
                        {"按「儲存」後生效，只保存在這個瀏覽器。括號內的文字不會出現在產生結果，例如「護理師(護士)」會產生「護理師」。"}
                        {if is_categories {
                            "科別即上方的篩選頁籤，改名時其下的類別會一併跟著。"
                        } else {
                            "分類即申請項目的分組標題，改名時其下的項目會一併跟著。說明是選項下方的小字，可留白，建議 12 字以內。自行新增的項目不會自動列出應備文件。"
                        }}
                    </p>
                    <div class="editor-body" inert={inert}>
                    <section class="editor-section">
                        <div class="editor-section-title">{gn}</div>
                        <div class="editor-list editor-groups">
                            {for editor.groups.iter().enumerate().map(|(idx, group)| {
                                let used = editor.rows.iter().filter(|r| r.group == group.key).count();
                                html! {
                                    <div class="editor-row" key={format!("g{}", group.key)}>
                                        <div class="editor-fields">
                                            <input
                                                type="text"
                                                class="input editor-input"
                                                placeholder={format!("{}名稱", gn)}
                                                aria-label={format!("第 {} 個{}名稱", idx + 1, gn)}
                                                maxlength={MAX_GROUP_CHARS.to_string()}
                                                value={group.name.clone()}
                                                oninput={ctx.link().callback(move |e: InputEvent| {
                                                    let input: web_sys::HtmlInputElement = e.target_unchecked_into();
                                                    Msg::Editor(EditorMsg::RenameGroup(idx, input.value()))
                                                })}
                                            />
                                        </div>
                                        <span class="editor-count">{format!("{} {}", used, unit)}</span>
                                        <div class="editor-row-actions">
                                            <button
                                                type="button"
                                                class="editor-icon-btn"
                                                aria-label={format!("{}上移", gn)}
                                                disabled={idx == 0}
                                                onclick={ctx.link().callback(move |_| Msg::Editor(EditorMsg::MoveGroup(idx, true)))}
                                            >
                                                {icon_up()}
                                            </button>
                                            <button
                                                type="button"
                                                class="editor-icon-btn"
                                                aria-label={format!("{}下移", gn)}
                                                disabled={idx == last_group}
                                                onclick={ctx.link().callback(move |_| Msg::Editor(EditorMsg::MoveGroup(idx, false)))}
                                            >
                                                {icon_down()}
                                            </button>
                                            <button
                                                type="button"
                                                class="editor-icon-btn editor-icon-btn-danger"
                                                aria-label={format!("刪除{}", gn)}
                                                title={if used > 0 {
                                                    format!("請先把此{}的{}改到其他{}或刪除", gn, noun, gn)
                                                } else {
                                                    format!("刪除{}", gn)
                                                }}
                                                onclick={ctx.link().callback(move |_| Msg::Editor(EditorMsg::DeleteGroup(idx)))}
                                            >
                                                {icon_trash()}
                                            </button>
                                        </div>
                                    </div>
                                }
                            })}
                        </div>
                        <button type="button" class="btn btn-secondary editor-add" onclick={ctx.link().callback(|_| Msg::Editor(EditorMsg::AddGroup))}>
                            {icon_plus()}
                            {format!("新增{}", gn)}
                        </button>
                    </section>
                    <section class="editor-section">
                    <div class="editor-section-title">{noun}</div>
                    {if editor.kind == EditorKind::Categories {
                        // Suggestions for the 子分類 field: the names already
                        // in this draft, so siblings are one pick away and a
                        // typo doesn't quietly start a new sub-heading.
                        let mut subs: Vec<&str> = Vec::new();
                        for r in &editor.rows {
                            let t = r.subgroup.trim();
                            if !t.is_empty() && !subs.contains(&t) {
                                subs.push(t);
                            }
                        }
                        html! {
                            <datalist id="editorSubgroups">
                                {for subs.into_iter().map(|t| html! { <option value={t.to_string()} /> })}
                            </datalist>
                        }
                    } else {
                        html! {}
                    }}
                    <div class={if is_categories { "editor-list editor-rows" } else { "editor-list editor-rows editor-rows-hinted" }}>
                        {for editor.rows.iter().enumerate().map(|(idx, row)| {
                            html! {
                                <div class="editor-row" key={row.id.clone()}>
                                    <div class="editor-fields">
                                        <input
                                            type="text"
                                            class="input editor-input"
                                            placeholder={format!("{}名稱", noun)}
                                            aria-label={format!("第 {} 列名稱", idx + 1)}
                                            maxlength={MAX_LABEL_CHARS.to_string()}
                                            value={row.label.clone()}
                                            oninput={ctx.link().callback(move |e: InputEvent| {
                                                let input: web_sys::HtmlInputElement = e.target_unchecked_into();
                                                Msg::Editor(EditorMsg::UpdateLabel(idx, input.value()))
                                            })}
                                        />
                                        {{
                                            let current = row.group;
                                            html! {
                                                <select
                                                    class="input editor-input editor-group-input"
                                                    aria-label={format!("第 {} 列{}", idx + 1, gn)}
                                                    onchange={ctx.link().callback(move |e: Event| {
                                                        let select: web_sys::HtmlSelectElement = e.target_unchecked_into();
                                                        Msg::Editor(EditorMsg::UpdateGroup(idx, select.value().parse().unwrap_or(0)))
                                                    })}
                                                >
                                                    {if editor.groups.iter().all(|g| g.key != current) {
                                                        html! { <option value="0" selected=true disabled=true>{format!("選擇{}", gn)}</option> }
                                                    } else {
                                                        html! {}
                                                    }}
                                                    {for editor.groups.iter().map(|g| html! {
                                                        <option value={g.key.to_string()} selected={g.key == current}>
                                                            {group_display(g)}
                                                        </option>
                                                    })}
                                                </select>
                                            }
                                        }}
                                        {if editor.kind == EditorKind::Categories {
                                            html! {
                                                <input
                                                    type="text"
                                                    class="input editor-input editor-sub-input"
                                                    placeholder="子分類"
                                                    list="editorSubgroups"
                                                    aria-label={format!("第 {} 列子分類", idx + 1)}
                                                    maxlength={MAX_GROUP_CHARS.to_string()}
                                                    value={row.subgroup.clone()}
                                                    oninput={ctx.link().callback(move |e: InputEvent| {
                                                        let input: web_sys::HtmlInputElement = e.target_unchecked_into();
                                                        Msg::Editor(EditorMsg::UpdateSubgroup(idx, input.value()))
                                                    })}
                                                />
                                            }
                                        } else {
                                            html! {
                                                <input
                                                    type="text"
                                                    class="input editor-input editor-hint-input"
                                                    placeholder="說明（可留白）"
                                                    aria-label={format!("第 {} 列說明", idx + 1)}
                                                    maxlength={MAX_HINT_CHARS.to_string()}
                                                    value={row.hint.clone()}
                                                    oninput={ctx.link().callback(move |e: InputEvent| {
                                                        let input: web_sys::HtmlInputElement = e.target_unchecked_into();
                                                        Msg::Editor(EditorMsg::UpdateHint(idx, input.value()))
                                                    })}
                                                />
                                            }
                                        }}
                                    </div>
                                    <div class="editor-row-actions">
                                        <button
                                            type="button"
                                            class="editor-icon-btn"
                                            aria-label="上移"
                                            disabled={idx == 0}
                                            onclick={ctx.link().callback(move |_| Msg::Editor(EditorMsg::MoveRow(idx, true)))}
                                        >
                                            {icon_up()}
                                        </button>
                                        <button
                                            type="button"
                                            class="editor-icon-btn"
                                            aria-label="下移"
                                            disabled={idx == last}
                                            onclick={ctx.link().callback(move |_| Msg::Editor(EditorMsg::MoveRow(idx, false)))}
                                        >
                                            {icon_down()}
                                        </button>
                                        <button
                                            type="button"
                                            class="editor-icon-btn editor-icon-btn-danger"
                                            aria-label="刪除"
                                            onclick={ctx.link().callback(move |_| Msg::Editor(EditorMsg::DeleteRow(idx)))}
                                        >
                                            {icon_trash()}
                                        </button>
                                    </div>
                                </div>
                            }
                        })}
                        {if editor.rows.is_empty() {
                            html! { <div class="docs-empty">{format!("目前沒有{}", noun)}</div> }
                        } else {
                            html! {}
                        }}
                    </div>
                    <button type="button" class="btn btn-secondary editor-add" onclick={ctx.link().callback(|_| Msg::Editor(EditorMsg::AddRow))}>
                        {icon_plus()}
                        {format!("新增{}", noun)}
                    </button>
                    </section>
                    </div>
                    {if let Some(err) = &editor.error {
                        html! { <p class="editor-error" role="alert">{err}</p> }
                    } else {
                        html! {}
                    }}
                    {if confirming {
                        html! {
                            <div key="confirm" class="editor-confirm" role="alertdialog" aria-modal="true" aria-labelledby="editorConfirmText">
                                <p id="editorConfirmText" class="editor-confirm-text">{"有尚未儲存的修改，要放棄嗎？"}</p>
                                <div class="editor-confirm-actions">
                                    <button
                                        type="button"
                                        id="editorDiscardBtn"
                                        class="btn btn-secondary editor-discard"
                                        onclick={ctx.link().callback(|_| Msg::Editor(EditorMsg::Discard))}
                                    >
                                        {"放棄修改"}
                                    </button>
                                    <button
                                        type="button"
                                        id="editorKeepBtn"
                                        class="btn btn-primary"
                                        onclick={ctx.link().callback(|_| Msg::Editor(EditorMsg::KeepEditing))}
                                    >
                                        {"繼續編輯"}
                                    </button>
                                </div>
                            </div>
                        }
                    } else {
                        html! {
                            <div key="foot" class="editor-foot">
                                <button type="button" class="btn editor-reset" onclick={ctx.link().callback(|_| Msg::Editor(EditorMsg::ResetDefaults))}>
                                    {"恢復預設"}
                                </button>
                                <div class="editor-foot-spacer"></div>
                                <button type="button" class="btn btn-secondary" onclick={ctx.link().callback(|_| Msg::Editor(EditorMsg::Close))}>
                                    {"取消"}
                                </button>
                                <button type="button" class="btn btn-primary" onclick={ctx.link().callback(|_| Msg::Editor(EditorMsg::Save))}>
                                    {"儲存"}
                                </button>
                            </div>
                        }
                    }}
                </div>
            </>
        }
    }
}

fn icon(stroke_width: &'static str, shape: Html) -> Html {
    html! {
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width={stroke_width} stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            {shape}
        </svg>
    }
}

fn icon_up() -> Html {
    icon("2.4", html! { <polyline points="18 15 12 9 6 15"/> })
}

fn icon_down() -> Html {
    icon("2.4", html! { <polyline points="6 9 12 15 18 9"/> })
}

fn icon_trash() -> Html {
    icon("2.2", html! {
        <>
            <polyline points="3 6 5 6 21 6"/>
            <path d="M19 6l-1 14a2 2 0 01-2 2H8a2 2 0 01-2-2L5 6"/>
            <path d="M10 11v6M14 11v6"/>
            <path d="M9 6V4a1 1 0 011-1h4a1 1 0 011 1v2"/>
        </>
    })
}

fn icon_plus() -> Html {
    icon("2.6", html! { <path d="M12 5v14M5 12h14"/> })
}

pub(crate) fn icon_close() -> Html {
    icon("2.4", html! { <path d="M18 6L6 18M6 6l12 12"/> })
}

const EDITOR_SHEET: &str = ".editor-sheet";

/// Keys inside the sheet stay inside it, except the Escape that the window
/// listener turns into `EditorMsg::Close`. An Escape that only cancels an IME
/// composition is kept too — it must not close the sheet — and so are the
/// repeats of a held Escape, which would toggle the question on and off.
fn editor_keydown(e: KeyboardEvent) {
    if e.key() != "Escape" || e.is_composing() || e.repeat() {
        e.stop_propagation();
    }
    contain_tab(&e, EDITOR_SHEET);
}

/// Keeps Tab / Shift+Tab cycling within the dialog matching `root`. Only the
/// two edges need handling; in between the browser's own order is right.
pub(crate) fn contain_tab(e: &KeyboardEvent, root: &str) {
    if e.key() != "Tab" {
        return;
    }
    let Some(root) = find_element(root) else { return };
    let Ok(list) = root.query_selector_all(
        "a[href], button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled)",
    ) else {
        return;
    };
    let stops: Vec<web_sys::HtmlElement> = (0..list.length())
        .filter_map(|n| list.get(n)?.dyn_into::<web_sys::HtmlElement>().ok())
        .filter(|el| matches!(el.closest("[inert]"), Ok(None)))
        .collect();
    let (Some(first), Some(last)) = (stops.first(), stops.last()) else {
        e.prevent_default();
        return;
    };
    let active = active_element();
    let at_root = active.as_ref() == Some(&root);
    let wrap_to = if e.shift_key() {
        (at_root || active.as_ref() == Some(first)).then_some(last)
    } else {
        (active.as_ref() == Some(last)).then_some(first)
    };
    if let Some(el) = wrap_to {
        e.prevent_default();
        let _ = el.focus();
    }
}

pub(crate) fn active_element() -> Option<web_sys::HtmlElement> {
    web_sys::window()?.document()?.active_element()?.dyn_into().ok()
}

pub(crate) fn find_element(selector: &str) -> Option<web_sys::HtmlElement> {
    web_sys::window()?.document()?.query_selector(selector).ok()??.dyn_into().ok()
}

/// Focuses the first of `selectors` that exists.
fn focus_first(selectors: &[String]) {
    if let Some(el) = selectors.iter().find_map(|s| find_element(s)) {
        let _ = el.focus();
    }
}

/// `focus_first` once the pending render is in the DOM: Yew renders in a
/// microtask, which always runs before a zero-delay timer.
fn focus_later(selectors: Vec<String>) {
    Timeout::new(0, move || focus_first(&selectors)).forget();
}

/// Reordering re-inserts the row and may disable the pressed arrow, both of
/// which drop focus to `<body>`, outside the Tab containment. Follow the
/// moved row so the same arrow can be pressed again.
fn focus_after_move(list: &str, idx: usize, up: bool) {
    let row = format!(".editor-{} .editor-row:nth-child({}) .editor-icon-btn", list, idx + 1);
    let pressed = if up { 1 } else { 2 };
    focus_later(vec![
        format!("{}:nth-child({}):not(:disabled)", row, pressed),
        format!("{}:not(:disabled)", row),
        EDITOR_SHEET.to_string(),
    ]);
}

/// Same for deleting: go to the row that took the deleted one's place.
fn focus_after_delete(list: &str, idx: usize) {
    let row = format!(".editor-{} .editor-row", list);
    focus_later(vec![
        format!("{}:nth-child({}) .editor-icon-btn-danger", row, idx + 1),
        format!("{}:last-child .editor-icon-btn-danger", row),
        EDITOR_SHEET.to_string(),
    ]);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft() -> EditorState {
        let groups = vec!["醫政科".to_string(), "食藥科".to_string()];
        let rows = [
            ["a", "醫師", "醫政科", "醫師類", ""],
            ["b", "護理師(護士)", "醫政科", "", ""],
            ["c", "藥師", "食藥科", "藥事", ""],
        ];
        EditorState::build(EditorKind::Categories, rows.into_iter(), &groups)
    }

    fn error_after(edit: impl FnOnce(&mut EditorState)) -> String {
        let mut d = draft();
        edit(&mut d);
        d.validate().expect_err("draft should be rejected")
    }

    #[test]
    fn valid_draft_is_trimmed_and_resolved() {
        let mut d = draft();
        d.rows[0].label = "  主治醫師 ".to_string();
        d.groups[0].name = " 醫事科 ".to_string();
        let ok = d.validate().unwrap();
        assert_eq!(ok.groups, ["醫事科", "食藥科"]);
        assert_eq!(ok.rows.len(), 3);
        assert_eq!(
            ok.rows[0],
            ValidRow {
                id: "a".into(),
                label: "主治醫師".into(),
                group: "醫事科".into(),
                subgroup: "醫師類".into(),
                hint: "".into(),
            }
        );
    }

    #[test]
    fn default_lists_are_valid() {
        assert!(EditorState::for_categories(&default_categories(), &default_groups()).validate().is_ok());
        assert!(EditorState::for_items(&default_items(), &default_item_groups()).validate().is_ok());
    }

    #[test]
    fn rejects_bad_rows() {
        assert!(error_after(|d| d.rows[1].label = "  ".into()).contains("第 2 列"));
        assert!(error_after(|d| d.rows[1].label = " 醫師 ".into()).contains("重複"));
        assert!(error_after(|d| d.rows[1].label = "字".repeat(MAX_LABEL_CHARS + 1)).contains("超過"));
        assert!(error_after(|d| d.rows[1].label = "(備註)".into()).contains("去掉括號"));
        assert!(error_after(|d| d.rows[1].subgroup = "字".repeat(MAX_GROUP_CHARS + 1)).contains("子分類"));
        assert!(error_after(|d| d.rows[1].hint = "字".repeat(MAX_HINT_CHARS + 1)).contains("說明"));
        assert!(error_after(|d| d.rows[1].group = 0).contains("需要選擇科別"));
        assert!(error_after(|d| d.rows.clear()).contains("至少"));
    }

    #[test]
    fn rejects_bad_groups() {
        assert!(error_after(|d| d.groups[0].name = " ".into()).contains("第 1 個科別"));
        assert!(error_after(|d| d.groups[0].name = "全部".into()).contains("無效"));
        assert!(error_after(|d| d.groups[0].name = "字".repeat(MAX_GROUP_CHARS + 1)).contains("無效"));
        assert!(error_after(|d| d.groups[1].name = "醫政科".into()).contains("重複"));
        assert!(error_after(|d| d.rows[2].group = 1).contains("沒有任何"));
    }

    #[test]
    fn dirty_only_while_the_content_differs() {
        let mut d = draft();
        assert!(!d.is_dirty());

        d.rows[0].label.push('長');
        assert!(d.is_dirty());
        d.rows[0].label = "醫師 ".into();
        assert!(!d.is_dirty(), "saving would trim the space away");

        d.rows[0].hint = "說明".into();
        assert!(d.is_dirty());
        d.rows[0].hint = " ".into();
        assert!(!d.is_dirty());

        d.rows.swap(0, 1);
        assert!(d.is_dirty());
        d.rows.swap(0, 1);
        d.groups.swap(0, 1);
        assert!(d.is_dirty());
        d.groups.swap(0, 1);
        assert!(!d.is_dirty());

        d.rows[0].group = 2;
        assert!(d.is_dirty());
        d.rows[0].group = 1;
        d.rows.pop();
        assert!(d.is_dirty());
    }

    #[test]
    fn dirty_check_ignores_group_keys() {
        // 恢復預設 on an untouched default list rebuilds the same content
        // under new keys.
        let mut d = draft();
        for g in &mut d.groups {
            g.key += 10;
        }
        for r in &mut d.rows {
            r.group += 10;
        }
        assert!(!d.is_dirty());
    }
}
