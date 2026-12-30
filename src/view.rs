//! 主畫面。

use super::*;

/// Renders an option label with its parenthesised parts — 護理師(護士),
/// 執業(現歇業)登記, (科別)變更 — set smaller and gray, so the main word
/// scans first. Text content is unchanged (copy output uses the raw label).
pub(crate) fn label_with_parens(label: &str) -> Html {
    let mut parts: Vec<Html> = Vec::new();
    let mut buf = String::new();
    let mut in_paren = false;
    for ch in label.chars() {
        match ch {
            '(' | '（' if !in_paren => {
                if !buf.is_empty() {
                    parts.push(html! { {std::mem::take(&mut buf)} });
                }
                in_paren = true;
                buf.push(ch);
            }
            ')' | '）' if in_paren => {
                buf.push(ch);
                parts.push(html! { <span class="opt-paren">{std::mem::take(&mut buf)}</span> });
                in_paren = false;
            }
            _ => buf.push(ch),
        }
    }
    if !buf.is_empty() {
        parts.push(html! { {buf} });
    }
    html! { <>{for parts}</> }
}

/// What the clipboard holds relative to the form — shown in place of a
/// copy button, because a permanent button made people press it even
/// though auto-copy had already run.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum ClipStatus {
    /// Something is still missing; nothing will be copied yet.
    Incomplete,
    /// Complete, and an auto-copy is armed or being written.
    Pending,
    /// The clipboard holds exactly the current text.
    Copied,
    /// The browser refused the copy; a real button is offered.
    Failed,
    /// Complete, but the clipboard was last given something else (an entry
    /// picked from 複製紀錄) and nothing is about to change that.
    Other,
}

pub(crate) fn clip_icon(status: ClipStatus) -> Html {
    let body = match status {
        ClipStatus::Incomplete => html! { <circle cx="12" cy="12" r="8.5" stroke-dasharray="3 3"/> },
        ClipStatus::Pending => html! { <path d="M20 12a8 8 0 1 1-2.34-5.66M20 4v5h-5"/> },
        ClipStatus::Copied => html! { <path d="M5 13l4 4L19 7"/> },
        ClipStatus::Failed | ClipStatus::Other => html! { <><circle cx="12" cy="12" r="9"/><path d="M12 7.5v5.5M12 16.5h.01"/></> },
    };
    html! {
        <svg class="clip-icon" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            {body}
        </svg>
    }
}

impl App {
    pub(crate) fn view_app(&self, ctx: &Context<Self>) -> Html {
        let (combined_text, is_complete) = self.generated_text(true);

        let has_any_input = !self.applicant_name.trim().is_empty()
            || self.selected_category.is_some()
            || !self.selected_items.is_empty();
        let show_result = is_complete || has_any_input;

        // Before anything is filled in, the preview shows the sentence's shape
        // with its blanks — （請輸入姓名）申辦（請選擇類別）（請選擇項目） — so a
        // first-time user sees what the tool will produce.
        let desktop_preview_text = &combined_text;
        let mobile_preview_text = &combined_text;

        // Step completion tags replace the old progress dots
        let is_name_filled = !self.applicant_name.trim().is_empty();
        let is_cat_selected = self.selected_category.is_some();
        let is_items_selected = !self.selected_items.is_empty();

        let name_tag_class = if is_name_filled { "tag tag-accent" } else { "tag tag-neutral" };
        let name_tag_label = if is_name_filled { "已填寫" } else { "待填寫" };
        let cat_tag_class = if is_cat_selected { "tag tag-accent" } else { "tag tag-neutral" };
        let cat_tag_label = if is_cat_selected { "已選擇" } else { "待選擇" };
        let items_tag_class = if is_items_selected { "tag tag-accent" } else { "tag tag-neutral" };
        let items_tag_label = if is_items_selected {
            format!("已選 {}", self.selected_items.len())
        } else {
            "待選擇".to_string()
        };

        // Tab list is the user-editable 科別 order (normalized against the
        // categories, so every tab has at least one option).
        let mut group_tabs = vec!["全部"];
        group_tabs.extend(self.groups.iter().map(String::as_str));

        let filtered_categories: Vec<&Category> = self
            .categories
            .iter()
            .filter(|cat| self.selected_group_tab == "全部" || cat.group == self.selected_group_tab)
            .collect();

        let suggestions = if self.name_suggestions_open { self.name_suggestions() } else { Vec::new() };
        let suggestions_visible = !suggestions.is_empty();
        let active_suggestion = self.active_suggestion.filter(|&i| i < suggestions.len());

        let conflict = item_conflict(&self.selected_items);

        let doc_codes = required_doc_codes(&self.selected_items, &self.selected_category);
        let docs_checked_count = doc_codes.iter().filter(|c| self.checked_docs.contains(c)).count();

        // ─── Tutorial spotlight ───
        // The current step's semantic target (if any) drives the
        // `.tutorial-target` ring on whichever card it names, and the nested
        // panel is rendered as that same card's last child (see the
        // `.tutorial-target` CSS comment for why that makes `position:
        // absolute` work with no JS measurement). `mobile_bar_lifted` counters
        // `.mobile-bar` being its own stacking context (`position: fixed` +
        // `z-index`), so its spotlighted button's raised z-index would
        // otherwise be capped within it.
        let is_desktop = is_desktop_viewport();
        let tour_idx = self.tutorial_step;
        let tour_kind: Option<TourTarget> = tour_idx.and_then(|i| TUTORIAL_STEPS.get(i)).and_then(|s| s.target);
        let is_name_target = tour_kind == Some(TourTarget::Name);
        let is_category_target = tour_kind == Some(TourTarget::Category);
        let is_items_target = tour_kind == Some(TourTarget::Items);
        let is_copy_target = tour_kind == Some(TourTarget::Copy);
        let is_docs_target = tour_kind == Some(TourTarget::Docs);
        let mobile_bar_lifted = is_copy_target && !is_desktop;

        // Held back until the auto-copy tip is dismissed: both would otherwise
        // appear on the very first copy, and two tips at once is one too many.
        let show_history_coach = !self.copy_history.is_empty() && tour_idx.is_none() && !self.history_coach_dismissed && self.autocopy_coach_dismissed;
        let (final_text, _) = self.generated_text(false);
        // During the tour nothing is really copied, but the Copy step should
        // still show what a finished form looks like — so a complete demo
        // form reads as Copied.
        let clip_status = if !is_complete {
            ClipStatus::Incomplete
        } else if tour_idx.is_some() {
            ClipStatus::Copied
        } else if self.auto_copy_failed.as_ref() == Some(&final_text) {
            ClipStatus::Failed
        } else if final_text == self.last_copied_text {
            ClipStatus::Copied
        } else if self.composing {
            // Nothing is armed until the composition ends.
            ClipStatus::Incomplete
        } else if self.auto_copy_timeout.is_some()
            || self.auto_copy_deferred
            || self.auto_copy_in_flight.as_ref() == Some(&final_text)
        {
            ClipStatus::Pending
        } else {
            ClipStatus::Other
        };
        let needs_copy_btn = matches!(clip_status, ClipStatus::Failed | ClipStatus::Other);
        let missing: Vec<&str> = {
            let mut m = Vec::new();
            if self.applicant_name.trim().is_empty() { m.push("姓名"); }
            if self.selected_category.is_none() { m.push("申請類別"); }
            if self.selected_items.is_empty() || m.is_empty() { m.push("申請項目"); }
            m
        };
        let clip_text: String = match clip_status {
            ClipStatus::Incomplete if is_complete => "姓名輸入完成後會自動複製".to_string(),
            ClipStatus::Incomplete if !has_any_input => "填完三項後會自動複製".to_string(),
            ClipStatus::Incomplete => format!("還差{}，填完會自動複製", missing.join("、")),
            ClipStatus::Pending => "正在複製…".to_string(),
            // The demo never copied anything, so there is no time to show.
            ClipStatus::Copied if tour_idx.is_some() => "已複製，可直接貼上".to_string(),
            ClipStatus::Copied if self.clipboard_updated => {
                format!("剪貼簿已更新（{}），可直接貼上", self.last_copied_at)
            }
            ClipStatus::Copied => format!("已於 {} 複製，可直接貼上", self.last_copied_at),
            ClipStatus::Failed => "瀏覽器未允許自動複製".to_string(),
            ClipStatus::Other => "剪貼簿目前是另一筆紀錄".to_string(),
        };
        let clip_class = match clip_status {
            ClipStatus::Incomplete => "clip-incomplete",
            ClipStatus::Pending => "clip-pending",
            ClipStatus::Copied => "clip-copied",
            ClipStatus::Failed => "clip-failed",
            ClipStatus::Other => "clip-other",
        };
        let is_copied = clip_status == ClipStatus::Copied;
        // First-run explanation of auto-copy, shown the first time it has
        // actually happened, so it points at a real green status.
        let show_autocopy_coach = is_copied && tour_idx.is_none() && !self.autocopy_coach_dismissed;

        html! {
            <div class="app-shell">
                // Decorative color field the glass surfaces blur (see
                // `.app-bg` in style.css).
                <div class="app-bg" aria-hidden="true">
                    <div class="app-bg-blob app-bg-blob-a"></div>
                    <div class="app-bg-blob app-bg-blob-b"></div>
                    <div class="app-bg-blob app-bg-blob-c"></div>
                </div>
                // ─── Header ───
                <header class="nav">
                    <h1 class="nav-brand">{"醫事人員執業異動文字產生器"}</h1>
                    <div class="nav-actions">
                        {if self.deferred_prompt.is_some() {
                            html! {
                                <button
                                    id="installBtn"
                                    class="btn btn-glass nav-pill-btn"
                                    onclick={ctx.link().callback(|_| Msg::TriggerInstall)}
                                    aria-label="安裝應用"
                                >
                                    <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">
                                        <path d="M21 15v4a2 2 0 01-2 2H5a2 2 0 01-2-2v-4"/>
                                        <polyline points="7 10 12 15 17 10"/>
                                        <line x1="12" y1="15" x2="12" y2="3"/>
                                    </svg>
                                    {"安裝"}
                                </button>
                            }
                        } else {
                            html! {}
                        }}
                        // The two record-keeping actions share one
                        // segmented glass capsule split by a hairline (see
                        // `.nav-group`) rather than reading as two unrelated
                        // pills; the capsule owns the surface, its members
                        // are transparent.
                        <div class="nav-group">
                            <div class="coach-anchor">
                                <button
                                    id="historyBtn"
                                    class="btn btn-icon nav-icon-btn history-btn"
                                    onclick={ctx.link().callback(|_| Msg::ToggleHistory)}
                                    // Spelled out because the label is hidden on
                                    // phones and the badge is a bare number.
                                    aria-label={if self.copy_history.is_empty() {
                                        "複製紀錄".to_string()
                                    } else {
                                        format!("複製紀錄 {} 筆", self.copy_history.len())
                                    }}
                                    aria-expanded={self.history_open.to_string()}
                                    aria-controls="historyCard"
                                >
                                    <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                                        <polyline points="12 8 12 12 14 14"/>
                                        <circle cx="12" cy="12" r="10"/>
                                    </svg>
                                    <span class="nav-btn-label">{"複製紀錄"}</span>
                                    {if !self.copy_history.is_empty() {
                                        html! { <span class="history-badge">{self.copy_history.len()}</span> }
                                    } else {
                                        html! {}
                                    }}
                                </button>
                                {if show_history_coach {
                                    html! {
                                        <div class="coach-mark coach-mark-history">
                                            <p class="coach-mark-text">{"點這裡可以看最近複製過的紀錄，點一下就能重新複製。"}</p>
                                            <button type="button" class="coach-mark-dismiss" onclick={ctx.link().callback(|_| Msg::DismissHistoryCoach)}>{"知道了"}</button>
                                        </div>
                                    }
                                } else {
                                    html! {}
                                }}
                            </div>
                            <div class="nav-group-divider"></div>
                            <button
                                id="resetBtn"
                                class="btn btn-icon nav-icon-btn nav-icon-btn-danger"
                                onclick={ctx.link().callback(|_| Msg::ResetAll)}
                                aria-label="清除重填"
                            >
                                <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                                    <path d="M3 12a9 9 0 019-9 9.75 9.75 0 016.74 2.74L21 8"/>
                                    <path d="M21 3v5h-5"/>
                                    <path d="M21 12a9 9 0 01-9 9 9.75 9.75 0 01-6.74-2.74L3 16"/>
                                    <path d="M3 21v-5h5"/>
                                </svg>
                                <span class="nav-btn-label">{"清除重填"}</span>
                            </button>
                        </div>
                        // Labelled rather than icon-only: the tour is opt-in
                        // after the first visit, and a bare "?" glyph reads as
                        // generic help. The label collapses back to an icon
                        // below 800px, where the nav has no room for it.
                        <button
                            id="tutorialReopenBtn"
                            class="btn btn-glass nav-pill-btn nav-tutorial-btn"
                            onclick={ctx.link().callback(|_| Msg::Tour(TourMsg::Start))}
                            title="重新查看操作教學"
                            aria-label="操作教學"
                        >
                            <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                                <circle cx="12" cy="12" r="10"/>
                                <path d="M9.09 9a3 3 0 015.83 1c0 2-3 2-3 4"/>
                                <line x1="12" y1="17" x2="12.01" y2="17"/>
                            </svg>
                            <span class="nav-btn-label">{"教學"}</span>
                        </button>
                    </div>
                </header>

                <main class="app-layout">
                    // ─── Input column ───
                    <div class="col-input">

                        // STEP 01 — name
                        <section id="nameCard" class={classes!("card", "anim-in", is_name_target.then_some("tutorial-target"))} aria-label="輸入申請人姓名">
                            <div class="card-head">
                                <h2 class="card-title"><span class="step-num" aria-hidden="true">{"1"}</span>{"申請人姓名"}</h2>
                                <span class={name_tag_class}>{name_tag_label}</span>
                            </div>
                            <div class="name-field">
                                <input
                                    type="text"
                                    id="applicantName"
                                    class="input name-input"
                                    placeholder="輸入姓名，例如：陳小明"
                                    autocomplete="off"
                                    maxlength="50"
                                    aria-label="申請人姓名"
                                    role="combobox"
                                    aria-autocomplete="list"
                                    aria-haspopup="listbox"
                                    aria-expanded={suggestions_visible.to_string()}
                                    aria-controls={suggestions_visible.then_some("nameSuggestions")}
                                    aria-activedescendant={active_suggestion.map(|i| format!("nameSuggestion{}", i))}
                                    ref={self.name_ref.clone()}
                                    value={self.applicant_name.clone()}
                                    oninput={ctx.link().callback(|e: InputEvent| {
                                        let input: web_sys::HtmlInputElement = e.target_unchecked_into();
                                        let value = input.value();
                                        Msg::UpdateName {
                                            composing: e.is_composing(),
                                            replaced: e.data().is_some_and(|data| data == value),
                                            value,
                                        }
                                    })}
                                    onkeydown={self.name_keydown(ctx, suggestions_visible, active_suggestion.map(|i| suggestions[i].clone()))}
                                    onfocus={ctx.link().callback(|_| Msg::ShowSuggestions)}
                                    onblur={ctx.link().callback(|_| Msg::NameBlur)}
                                />
                                {if is_name_filled {
                                    html! {
                                        // Keeping the focus in the field also keeps its
                                        // blur from copying the name being thrown away.
                                        <button
                                            type="button"
                                            class="name-clear"
                                            onmousedown={Callback::from(|e: MouseEvent| e.prevent_default())}
                                            onclick={ctx.link().callback(|_| Msg::ClearName)}
                                            aria-label="清除姓名"
                                        >
                                            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round">
                                                <path d="M18 6L6 18M6 6l12 12"/>
                                            </svg>
                                        </button>
                                    }
                                } else {
                                    html! {}
                                }}
                                {if suggestions_visible {
                                    html! {
                                        <div class="name-suggestions" id="nameSuggestions" role="listbox" aria-label="最近使用的姓名">
                                            {for suggestions.iter().enumerate().map(|(i, name)| {
                                                let picked = name.clone();
                                                let active = active_suggestion == Some(i);
                                                html! {
                                                    // Reached with ↑/↓ from the input (see
                                                    // name_keydown), never with Tab.
                                                    <button
                                                        type="button"
                                                        id={format!("nameSuggestion{}", i)}
                                                        role="option"
                                                        aria-selected={active.to_string()}
                                                        tabindex="-1"
                                                        class={classes!("name-suggestion-item", active.then_some("active"))}
                                                        onmousedown={Callback::from(|e: MouseEvent| e.prevent_default())}
                                                        onclick={ctx.link().callback(move |_| Msg::SelectSuggestion(picked.clone()))}
                                                    >
                                                        <span>{name}</span>
                                                        <span class="name-suggestion-hint">{"最近使用"}</span>
                                                    </button>
                                                }
                                            })}
                                        </div>
                                    }
                                } else {
                                    html! {}
                                }}
                            </div>
                            {if is_name_target { self.view_tour_panel(ctx, tour_idx.unwrap(), "tutorial-panel-below") } else { html! {} }}
                        </section>

                        // STEP 02 — category
                        <section id="categoryCard" class={classes!("card", "anim-in", "anim-in-2", is_category_target.then_some("tutorial-target"))} aria-label="選擇申請類別">
                            <div class="card-head">
                                <h2 class="card-title"><span class="step-num" aria-hidden="true">{"2"}</span>{"申請類別"}</h2>
                                <div class="tag-group">
                                    {self.view_title_switch(ctx)}
                                    {self.view_edit_btn(ctx, EditorKind::Categories)}
                                    <span class={cat_tag_class}>{cat_tag_label}</span>
                                </div>
                            </div>
                            <div class="tabs-scroll">
                                {for group_tabs.into_iter().map(|tab| {
                                    let tab_str = tab.to_string();
                                    let active = self.selected_group_tab == tab_str;
                                    html! {
                                        <button
                                            type="button"
                                            class={if active { "tab-btn active" } else { "tab-btn" }}
                                            aria-pressed={active.to_string()}
                                            onclick={ctx.link().callback(move |_| Msg::SelectTab(tab_str.clone()))}
                                        >
                                            {tab}
                                        </button>
                                    }
                                })}
                            </div>
                            // 「全部」shows every 科別 at once, so split it into one
                            // titled section per 科別 (same look as STEP 03's 分類)
                            // instead of one long undifferentiated grid. A specific
                            // tab already is a single 科別 and keeps the flat grid.
                            // One radio group: a single Tab stop (the chosen
                            // category, else the first shown) and arrow keys to
                            // move — see view_category_btn.
                            <div class="cat-radiogroup" role="radiogroup" aria-label="申請類別">
                            {if self.selected_group_tab == "全部" {
                                html! {
                                    <div class="items-groups cat-groups">
                                        {for self.groups.iter().map(|group| {
                                            let members: Vec<&Category> = filtered_categories.iter().copied().filter(|cat| &cat.group == group).collect();
                                            if members.is_empty() {
                                                return html! {};
                                            }
                                            html! {
                                                <div class="items-group" key={group.clone()}>
                                                    <div class="items-group-title">
                                                        {group.clone()}
                                                        <span class="cat-group-count">{members.len()}</span>
                                                    </div>
                                                    {self.view_category_cluster(ctx, &members)}
                                                </div>
                                            }
                                        })}
                                    </div>
                                }
                            } else {
                                self.view_category_cluster(ctx, &filtered_categories)
                            }}
                            </div>
                            {if is_category_target { self.view_tour_panel(ctx, tour_idx.unwrap(), "tutorial-panel-below") } else { html! {} }}
                        </section>

                        // STEP 03 — items
                        <section id="itemsCard" class={classes!("card", "anim-in", "anim-in-3", is_items_target.then_some("tutorial-target"))} aria-label="選擇申請項目">
                            <div class="card-head">
                                <h2 class="card-title"><span class="step-num" aria-hidden="true">{"3"}</span>{"申請項目"}</h2>
                                <div class="tag-group">
                                    {self.view_edit_btn(ctx, EditorKind::Items)}
                                    <span class={items_tag_class}>{items_tag_label}</span>
                                </div>
                            </div>
                            // A reminder only — copying goes ahead regardless.
                            {if let Some(message) = conflict {
                                html! { <div class="item-conflict" role="status">{message}</div> }
                            } else {
                                html! {}
                            }}
                            // Sections rather than STEP 02's filter tabs: this is a
                            // multi-select, and a tab would hide ticks made under
                            // another 分類.
                            <div class="items-groups">
                            {for self.item_groups.iter().map(|group| html! {
                            <div class="items-group" key={group.clone()}>
                            <div class="items-group-title">{group.clone()}</div>
                            <div class="items-grid">
                                {for self.items.iter().filter(|item| &item.group == group).map(|item| {
                                    let item_id = item.id.clone();
                                    let selected = self.selected_items.contains(&item_id);
                                    html! {
                                        <button
                                            type="button"
                                            class={if selected { "btn opt-btn item-btn selected" } else { "btn opt-btn item-btn" }}
                                            aria-pressed={if selected { "true" } else { "false" }}
                                            onclick={ctx.link().callback(move |_| Msg::ToggleItem(item_id.clone()))}
                                        >
                                            <span class="check-box">
                                                {if selected {
                                                    html! {
                                                        <svg width="9" height="9" viewBox="0 0 24 24" fill="none" stroke="var(--color-bg)" stroke-width="3.5" stroke-linecap="round" stroke-linejoin="round">
                                                            <path d="M5 13l4 4L19 7"/>
                                                        </svg>
                                                    }
                                                } else {
                                                    html! {}
                                                }}
                                            </span>
                                            <span class="item-text">
                                                <span class="item-label">{label_with_parens(&item.label)}</span>
                                                {if !item.hint().is_empty() {
                                                    // `title`: the wide layout cuts a long one off.
                                                    let hint = item.hint().to_string();
                                                    html! { <span class="item-hint" title={hint.clone()}>{hint}</span> }
                                                } else {
                                                    html! {}
                                                }}
                                            </span>
                                        </button>
                                    }
                                })}
                            </div>
                            </div>
                            })}
                            </div>
                            {if is_items_target { self.view_tour_panel(ctx, tour_idx.unwrap(), "tutorial-panel-above") } else { html! {} }}
                        </section>
                    </div>

                    // ─── Preview column ───
                    <div class={classes!("col-preview", "anim-in", "anim-in-4", ((is_copy_target && is_desktop) || is_docs_target).then_some("tutorial-lift"))}>

                        <section id="resultCard" class={classes!("card", (is_copy_target && is_desktop).then_some("tutorial-target"))} aria-label="產生結果">
                            <div class="card-head card-head-center">
                                // No status tag here: the status line below already
                                // says it, and the green preview shows it.
                                <h2 class="card-title">{"產生結果"}</h2>
                            </div>
                            <div class={classes!("preview-box", is_copied.then_some("copied"))}>
                                <p id="outputResult" class={classes!("preview-text", (!show_result).then_some("placeholder"))}>
                                    {desktop_preview_text}
                                </p>
                            </div>
                            <div class="copy-btn-anchor coach-anchor">
                                {if self.demo_copy_pulse { html! { <div class="copy-pulse-ring"></div> } } else { html! {} }}
                                <div id="clipStatus" class={classes!("clip-status", clip_class, (self.copied_morph && is_copied).then_some("bump"))} role="status" aria-live="polite">
                                    {clip_icon(clip_status)}
                                    <span class="clip-status-text">{clip_text.clone()}</span>
                                </div>
                                {match clip_status {
                                    ClipStatus::Copied if tour_idx.is_none() => html! {
                                        <button type="button" class="clip-recopy" onclick={ctx.link().callback(|_| Msg::CopyText)}>
                                            {"再複製一次"}
                                        </button>
                                    },
                                    ClipStatus::Failed | ClipStatus::Other => html! {
                                        <button
                                            class="btn btn-block btn-copy"
                                            id="desktopCopyBtn"
                                            onclick={ctx.link().callback(|_| Msg::CopyText)}
                                        >
                                            {"複製主旨"}
                                        </button>
                                    },
                                    _ => html! {},
                                }}
                                {if show_autocopy_coach {
                                    html! {
                                        <div class="coach-mark coach-mark-shortcut">
                                            <p class="coach-mark-text">{"填完三項就會自動複製到剪貼簿。看到這裡變成綠色，直接到公文系統貼上即可，不用再按按鈕。"}</p>
                                            <button type="button" class="coach-mark-dismiss" onclick={ctx.link().callback(|_| Msg::DismissAutoCopyCoach)}>{"知道了"}</button>
                                        </div>
                                    }
                                } else {
                                    html! {}
                                }}
                            </div>
                            {if is_copy_target && is_desktop { self.view_tour_panel(ctx, tour_idx.unwrap(), "tutorial-panel-below") } else { html! {} }}
                        </section>

                        // 應備文件檢核表 — derived from the selected 申請項目
                        <section id="docsCard" class={classes!("card", "docs-card", is_docs_target.then_some("tutorial-target"))} aria-label="應備文件檢核表">
                            <div class="card-head card-head-center">
                                <h2 class="card-title">{"應備文件檢核表"}</h2>
                                {if doc_codes.is_empty() {
                                    html! {}
                                } else {
                                    html! {
                                        <span class="docs-count">
                                            {format!("{} / {}", docs_checked_count, doc_codes.len())}
                                        </span>
                                    }
                                }}
                            </div>
                            {if doc_codes.is_empty() {
                                html! { <div class="docs-empty">{"選擇申請項目後，將自動列出應備文件"}</div> }
                            } else {
                                html! {
                                    <div class="docs-list">
                                        {for doc_codes.iter().map(|&code| {
                                            let checked = self.checked_docs.contains(&code);
                                            html! {
                                                <button
                                                    type="button"
                                                    class={if checked { "doc-item checked" } else { "doc-item" }}
                                                    aria-pressed={if checked { "true" } else { "false" }}
                                                    onclick={ctx.link().callback(move |_| Msg::ToggleDoc(code))}
                                                >
                                                    <span class="check-box">
                                                        {if checked {
                                                            html! {
                                                                <svg width="9" height="9" viewBox="0 0 24 24" fill="none" stroke="var(--color-bg)" stroke-width="3.5" stroke-linecap="round" stroke-linejoin="round">
                                                                    <path d="M5 13l4 4L19 7"/>
                                                                </svg>
                                                            }
                                                        } else {
                                                            html! {}
                                                        }}
                                                    </span>
                                                    <span class="doc-label">{doc_label(code)}</span>
                                                </button>
                                            }
                                        })}
                                    </div>
                                }
                            }}
                            {if is_docs_target { self.view_tour_panel(ctx, tour_idx.unwrap(), "tutorial-panel-above") } else { html! {} }}
                        </section>

                        <section
                            id="historyCard"
                            class={classes!("card", "history-card", self.history_open.then_some("history-open-mobile"))}
                            aria-label="複製紀錄"
                        >
                            // The whole strip stays clickable, chevron included.
                            // The button inside is what the keyboard reaches; it
                            // has no handler of its own because its click bubbles
                            // to the strip, and 清除 sits beside it, not in it.
                            <div class="history-header" onclick={ctx.link().callback(|_| Msg::ToggleHistory)}>
                                <button
                                    type="button"
                                    class="history-label history-toggle"
                                    aria-expanded={self.history_open.to_string()}
                                    aria-controls={self.history_open.then_some("historyList")}
                                >
                                    <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round">
                                        <polyline points="12 8 12 12 14 14"/>
                                        <circle cx="12" cy="12" r="10"/>
                                    </svg>
                                    {"複製紀錄"}
                                </button>
                                <div class="history-header-actions">
                                    {if !self.copy_history.is_empty() {
                                        html! {
                                            <button
                                                type="button"
                                                class="history-clear-btn"
                                                id="historyClearBtn"
                                                aria-label="清除複製紀錄"
                                                onclick={ctx.link().callback(|e: MouseEvent| {
                                                    e.stop_propagation();
                                                    Msg::ClearHistory
                                                })}
                                            >
                                                {"清除"}
                                            </button>
                                        }
                                    } else {
                                        html! {}
                                    }}
                                    <svg
                                        aria-hidden="true"
                                        width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"
                                        class={if self.history_open { "history-chevron open" } else { "history-chevron" }}
                                    >
                                        <polyline points="6 9 12 15 18 9"/>
                                    </svg>
                                </div>
                            </div>
                            {if self.history_open {
                                html! {
                                    <>
                                        <div class="hr" style="margin:0;"></div>
                                        <div class="history-list" id="historyList">
                                            {if self.copy_history.is_empty() {
                                                html! { <div class="history-empty">{"尚無複製紀錄"}</div> }
                                            } else {
                                                html! {
                                                    {for self.copy_history.iter().map(|entry| {
                                                        let txt = entry.text.clone();
                                                        html! {
                                                            <button
                                                                type="button"
                                                                class="history-item"
                                                                onclick={ctx.link().callback(move |_| Msg::CopyFromHistory(txt.clone()))}
                                                            >
                                                                {&entry.text}
                                                            </button>
                                                        }
                                                    })}
                                                }
                                            }}
                                        </div>
                                        <div class="history-note">{"紀錄只保留當天，隔日自動清除"}</div>
                                    </>
                                }
                            } else {
                                html! {}
                            }}
                        </section>
                    </div>
                </main>

                // ─── Sticky mobile bar (shown below 800px) ───
                <div class={classes!("mobile-bar", mobile_bar_lifted.then_some("tutorial-lift"))}>
                    // One block: what the clipboard holds, then the sentence
                    // itself. It gives way to a button only when auto-copy was
                    // refused or the clipboard holds another entry.
                    {if needs_copy_btn {
                        html! {
                            <>
                                <div id="mobilePreview" class="mobile-preview">{mobile_preview_text}</div>
                                <button
                                    class={classes!("btn", "btn-copy", "mobile-copy-btn", (is_copy_target && !is_desktop).then_some("tutorial-target"))}
                                    id="mobileCopyBtn"
                                    onclick={ctx.link().callback(|_| Msg::CopyText)}
                                >
                                    {"複製主旨"}
                                </button>
                            </>
                        }
                    } else {
                        html! {
                            <div
                                id="mobileCopyBtn"
                                class={classes!("mobile-clip-status", clip_class, (self.copied_morph && is_copied).then_some("bump"), (is_copy_target && !is_desktop).then_some("tutorial-target"))}
                                role="status"
                                aria-live="polite"
                            >
                                <span class="mobile-clip-line">
                                    {clip_icon(clip_status)}
                                    <span>{clip_text.clone()}</span>
                                </span>
                                <span class={classes!("mobile-clip-text", (!show_result).then_some("placeholder"))}>{mobile_preview_text}</span>
                            </div>
                        }
                    }}
                    {if is_copy_target && !is_desktop { self.view_tour_panel(ctx, tour_idx.unwrap(), "tutorial-panel-above tutorial-panel-mobile-copy") } else { html! {} }}
                </div>

                // ─── Toast ───
                {if let Some(ref t) = self.toast {
                    html! {
                        <div class="toast-wrap" id="toastEl" role={if t.is_error { "alert" } else { "status" }}>
                            <div class="toast-inner">
                                <svg class="toast-icon" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="var(--color-accent-700)" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round">
                                    {if t.is_error {
                                        html! { <path d="M6 18L18 6M6 6l12 12"/> }
                                    } else {
                                        html! { <path d="M5 13l4 4L19 7"/> }
                                    }}
                                </svg>
                                <span id="toastContent">{&t.message}</span>
                                {if t.undo {
                                    html! {
                                        <button type="button" class="toast-undo" onclick={ctx.link().callback(|_| Msg::UndoReset)}>
                                            {"復原"}
                                        </button>
                                    }
                                } else {
                                    html! {}
                                }}
                                <div class="toast-bar" style={format!("animation-duration: {}ms", if t.undo { UNDO_TOAST_MS } else { TOAST_MS })}></div>
                            </div>
                        </div>
                    }
                } else {
                    html! {}
                }}

                // ─── Tutorial overlay ───
                // Per-target panels are rendered inline next to their card
                // above; only the no-target (welcome/finish) steps use this
                // fixed, viewport-centered one.
                {if tour_idx.is_some() {
                    html! { <div class="tutorial-backdrop" onclick={ctx.link().callback(|_| Msg::Tour(TourMsg::Skip))}></div> }
                } else {
                    html! {}
                }}
                {if tour_kind.is_none() {
                    if let Some(idx) = tour_idx {
                        self.view_tour_panel(ctx, idx, "tutorial-panel-centered")
                    } else {
                        html! {}
                    }
                } else {
                    html! {}
                }}

                // ─── Option editor sheet ───
                {self.view_editor(ctx)}
            </div>
        }
    }

    /// Keyboard side of the 最近使用 list: ↑/↓ move the highlight (focus stays
    /// in the input), Enter takes it, Escape closes the list. Keys the list
    /// uses stop here so the window listener doesn't also step the tour or
    /// close the editor with them; everything else travels on.
    fn name_keydown(&self, ctx: &Context<Self>, list_open: bool, active_name: Option<String>) -> Callback<KeyboardEvent> {
        ctx.link().batch_callback(move |e: KeyboardEvent| {
            if is_ime_key(&e) || e.ctrl_key() || e.meta_key() || e.alt_key() {
                return None;
            }
            let (msg, consumed) = match e.key().as_str() {
                "ArrowDown" => (Msg::MoveSuggestion(1), true),
                "ArrowUp" => (Msg::MoveSuggestion(-1), true),
                "Escape" if list_open => (Msg::HideSuggestions, true),
                "Enter" => match &active_name {
                    Some(name) => (Msg::SelectSuggestion(name.clone()), true),
                    None => (Msg::NameEnter, false),
                },
                _ => return None,
            };
            if consumed {
                e.prevent_default();
                e.stop_propagation();
            }
            Some(msg)
        })
    }

    /// One 科別's categories, split under their 子分類 sub-headings in
    /// first-appearance order. Rows without a 子分類 go last under 其他; a
    /// 科別 with no 子分類 at all stays one plain grid.
    pub(crate) fn view_category_cluster(&self, ctx: &Context<Self>, members: &[&Category]) -> Html {
        let mut subs: Vec<&str> = Vec::new();
        for cat in members {
            let t = cat.sub().trim();
            if !t.is_empty() && !subs.contains(&t) {
                subs.push(t);
            }
        }
        if subs.is_empty() {
            return html! {
                <div class="cat-grid">
                    {for members.iter().map(|cat| self.view_category_btn(ctx, cat))}
                </div>
            };
        }
        let has_untitled = members.iter().any(|c| c.sub().trim().is_empty());
        let sections: Vec<(&str, &str)> = subs
            .into_iter()
            .map(|t| (t, t))
            .chain(has_untitled.then_some(("", FALLBACK_ITEM_GROUP)))
            .collect();
        html! {
            <div class="cat-subs">
                {for sections.into_iter().map(|(key, title)| html! {
                    <div class="cat-sub" key={title.to_string()}>
                        <div class="cat-sub-title">{title}</div>
                        <div class="cat-grid">
                            {for members.iter().filter(|c| c.sub().trim() == key).map(|cat| self.view_category_btn(ctx, cat))}
                        </div>
                    </div>
                })}
            </div>
        }
    }

    pub(crate) fn view_category_btn(&self, ctx: &Context<Self>, cat: &Category) -> Html {
        let cat_id = cat.id.clone();
        let selected = self.selected_category.as_ref() == Some(&cat_id);
        let is_tab_stop = self.category_tab_stop().as_deref() == Some(cat.id.as_str());
        html! {
            <button
                type="button"
                role="radio"
                aria-checked={if selected { "true" } else { "false" }}
                tabindex={if is_tab_stop { "0" } else { "-1" }}
                class={if selected { "btn opt-btn selected" } else { "btn opt-btn" }}
                onclick={ctx.link().callback(move |_| Msg::SelectCategory(cat_id.clone()))}
                onkeydown={Callback::from(move_category_focus)}
            >
                <span>{label_with_parens(&cat.label)}</span>
            </button>
        }
    }

    /// The categories in the order STEP 02 currently shows them: per 科別
    /// (「全部」) or the one tab, each split by 子分類 in first-appearance
    /// order with blank 子分類 last — mirroring view_category_cluster.
    pub(crate) fn visible_categories_in_order(&self) -> Vec<&Category> {
        fn by_cluster(members: Vec<&Category>) -> Vec<&Category> {
            let mut subs: Vec<&str> = Vec::new();
            for c in &members {
                let t = c.sub().trim();
                if !t.is_empty() && !subs.contains(&t) {
                    subs.push(t);
                }
            }
            if subs.is_empty() {
                return members;
            }
            let mut out: Vec<&Category> = Vec::new();
            for sub in subs.iter().copied().chain(std::iter::once("")) {
                out.extend(members.iter().copied().filter(|c| c.sub().trim() == sub));
            }
            out
        }
        if self.selected_group_tab == "全部" {
            self.groups
                .iter()
                .flat_map(|g| by_cluster(self.categories.iter().filter(|c| &c.group == g).collect()))
                .collect()
        } else {
            by_cluster(self.categories.iter().filter(|c| c.group == self.selected_group_tab).collect())
        }
    }

    /// The one category button reachable with Tab: the selected one if it's
    /// on screen, otherwise the first shown.
    pub(crate) fn category_tab_stop(&self) -> Option<String> {
        let visible = self.visible_categories_in_order();
        self.selected_category
            .as_ref()
            .filter(|id| visible.iter().any(|c| &&c.id == id))
            .cloned()
            .or_else(|| visible.first().map(|c| c.id.clone()))
    }

    /// 稱謂 switch for a selected category that names two titles (護理師 /
    /// 護士): picks which one the subject line uses. Hidden otherwise.
    pub(crate) fn view_title_switch(&self, ctx: &Context<Self>) -> Html {
        let Some((main, alt)) = self
            .selected_category
            .as_ref()
            .and_then(|id| self.categories.iter().find(|c| &c.id == id))
            .and_then(|c| title_variants(&c.label))
        else {
            return html! {};
        };
        let option = |label: String, is_alt: bool| {
            let on = self.category_alt == is_alt;
            html! {
                <button
                    type="button"
                    role="radio"
                    aria-checked={if on { "true" } else { "false" }}
                    class={classes!("title-switch-btn", on.then_some("active"))}
                    onclick={ctx.link().callback(move |_| Msg::SetCategoryAlt(is_alt))}
                >
                    {label}
                </button>
            }
        };
        html! {
            <div class="title-switch" role="radiogroup" aria-label="主旨使用的稱謂">
                <span class="title-switch-label">{"稱謂"}</span>
                {option(main, false)}
                {option(alt, true)}
            </div>
        }
    }
}
