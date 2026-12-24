//! 操作教學（聚光燈導覽）與自動示範。

use super::*;
use std::cell::RefCell;

/// Which part of the app a tour step spotlights. `Copy` resolves to a
/// different element per viewport (the desktop button lives in its own
/// result card; the mobile one lives in the sticky bottom bar) — every other
/// variant targets the same card on both.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum TourTarget {
    Name,
    Category,
    Items,
    Copy,
    Docs,
}

/// One stop on the guided tour. `target: None` means the step has no
/// spotlight (intro/outro) and renders as a centered panel instead.
pub(crate) struct TutorialStep {
    pub(crate) title: &'static str,
    pub(crate) body: &'static str,
    pub(crate) target: Option<TourTarget>,
}

impl TutorialStep {
    /// `id` of the element that gets the spotlight ring — also the scroll
    /// target and, for every variant but mobile `Copy`, the panel's host.
    pub(crate) fn target_id(&self, is_desktop: bool) -> Option<&'static str> {
        Some(match self.target? {
            TourTarget::Name => "nameCard",
            TourTarget::Category => "categoryCard",
            TourTarget::Items => "itemsCard",
            TourTarget::Copy => if is_desktop { "resultCard" } else { "mobileCopyBtn" },
            TourTarget::Docs => "docsCard",
        })
    }
}

pub(crate) const TUTORIAL_STEPS: &[TutorialStep] = &[
    TutorialStep {
        title: "歡迎使用執業異動文字產生器",
        body: "只要三個步驟——姓名、申請類別、申請項目——就能自動組成公文主旨並複製到剪貼簿。這份導覽只講核心流程，其他功能會在您用到時另外提示一次，隨時可按右上角 ✕ 或 Esc 跳過。",
        target: None,
    },
    TutorialStep {
        title: "1・輸入姓名",
        body: "在這裡輸入申請人姓名，欄位右側的 ✕ 可一鍵清空。",
        target: Some(TourTarget::Name),
    },
    TutorialStep {
        title: "2・選擇申請類別",
        body: "上方頁籤可依科別篩選，下方清單為單選；之後改選其他類別，已勾選的申請項目會保留。",
        target: Some(TourTarget::Category),
    },
    TutorialStep {
        title: "3・選擇申請項目",
        body: "申請項目可以複選，能一次勾選多種異動類型，例如同時辦理「機構變更」與「科別變更」。",
        target: Some(TourTarget::Items),
    },
    TutorialStep {
        title: "自動複製",
        body: "三個欄位都填好就會自動複製到剪貼簿，這裡會變成綠色並顯示已複製——直接到公文系統貼上即可，不用再按任何按鈕。之後改了選項，剪貼簿也會跟著更新。",
        target: Some(TourTarget::Copy),
    },
    TutorialStep {
        title: "應備文件檢核表",
        body: "根據所選的申請項目，這裡會自動列出對應的應備文件，可以逐項打勾核對進度。",
        target: Some(TourTarget::Docs),
    },
    TutorialStep {
        title: "核心流程介紹完了",
        body: "複製紀錄等功能，會在您第一次用到時另外提示一次；之後想重看導覽，按右上角「教學」按鈕即可。",
        target: None,
    },
];

/// Demo text typed into the name field during STEP 01 of the tour.
pub(crate) const TOUR_DEMO_NAME: &str = "王小明";
/// The two items auto-toggled during STEP 03 of the tour.
pub(crate) const TOUR_DEMO_ITEMS: [&str; 2] = ["register", "dept_change"];
/// The category auto-selected during STEP 02 of the tour.
pub(crate) const TOUR_DEMO_CATEGORY: &str = "physician";

pub(crate) enum TourMsg {
    Start,
    Next,
    Prev,
    Jump(usize),
    Skip,
    Finish,
    // `u32` on every demo message is the `demo_gen` it was scheduled under —
    // see `schedule_tour_demo` for why a stale one is a silent no-op.
    DemoTypeName(u32, usize),
    DemoSelectCategory(u32),
    DemoToggleItem(u32, usize),
    DemoPulseCopyOff(u32),
    DemoCheckDoc(u32, usize),
}

thread_local! {
    /// The form as the demo (or the last folded-in edit) left it. Comparing
    /// against it is how `interrupt_demo` tells the user's own change from
    /// demo content that happens to be on screen. `None` until the tour has
    /// handled a message, and again once it closes.
    static LAST_SEEN: RefCell<Option<FormSnapshot>> = const { RefCell::new(None) };
}

/// Applies to `target` only what changed between `before` and `after`, so a
/// real edit made mid-tour is kept without dragging along the demo's name,
/// category or ticks around it.
fn fold_edit(target: &mut FormSnapshot, before: &FormSnapshot, after: &FormSnapshot) {
    if before.name != after.name {
        target.name = after.name.clone();
    }
    if before.category != after.category {
        target.category = after.category.clone();
        target.category_alt = after.category_alt;
    } else if before.category_alt != after.category_alt {
        // The switch belongs to the category on screen, so keep both.
        target.category = after.category.clone();
        target.category_alt = after.category_alt;
    }
    target.items.retain(|id| after.items.contains(id) || !before.items.contains(id));
    for id in &after.items {
        if !before.items.contains(id) && !target.items.contains(id) {
            target.items.push(id.clone());
        }
    }
    if before.group_tab != after.group_tab {
        target.group_tab = after.group_tab.clone();
    }
    target.checked_docs.retain(|code| after.checked_docs.contains(code) || !before.checked_docs.contains(code));
    target.checked_docs.extend(after.checked_docs.difference(&before.checked_docs));
}

impl App {
    pub(crate) fn update_tour(&mut self, ctx: &Context<Self>, msg: TourMsg) -> bool {
        let changed = self.handle_tour(ctx, msg);
        let seen = self.tutorial_step.is_some().then(|| self.snapshot());
        LAST_SEEN.with_borrow_mut(|s| *s = seen);
        changed
    }

    fn handle_tour(&mut self, ctx: &Context<Self>, msg: TourMsg) -> bool {
        match msg {
            TourMsg::Start => {
                self.tour_snapshot = Some(self.snapshot());
                self.tutorial_step = Some(0);
                self.tutorial_scrolled_step = None;
                self.schedule_tour_demo(ctx, 0);
                true
            }
            TourMsg::Next => {
                let Some(cur) = self.tutorial_step else { return false };
                match self.tutorial_next_index(cur) {
                    Some(next) => {
                        self.tutorial_step = Some(next);
                        self.tutorial_scrolled_step = None;
                        self.schedule_tour_demo(ctx, next);
                        true
                    }
                    // Enter/→ on the last step finishes, mirroring the panel's
                    // 完成 button (which sends Msg::Tour(TourMsg::Finish) itself, so
                    // this arm is only ever reached from the keyboard).
                    None => {
                        self.finish_tour(ctx);
                        true
                    }
                }
            }
            TourMsg::Prev => {
                let Some(cur) = self.tutorial_step else { return false };
                let Some(prev) = self.tutorial_prev_index(cur) else { return false };
                self.tutorial_step = Some(prev);
                self.tutorial_scrolled_step = None;
                self.schedule_tour_demo(ctx, prev);
                true
            }
            TourMsg::Jump(idx) => {
                if idx < TUTORIAL_STEPS.len() {
                    self.tutorial_step = Some(idx);
                    self.tutorial_scrolled_step = None;
                    self.schedule_tour_demo(ctx, idx);
                }
                true
            }
            TourMsg::Skip => {
                // The global Escape key sends this whether or not a tour is
                // open; with none there is nothing to restore or re-render.
                if self.tutorial_step.is_none() {
                    return false;
                }
                self.close_tour(ctx);
                true
            }
            TourMsg::Finish => {
                self.finish_tour(ctx);
                true
            }
            TourMsg::DemoTypeName(gen, chars_typed) => {
                if gen != self.demo_gen {
                    return false;
                }
                self.applicant_name = TOUR_DEMO_NAME.chars().take(chars_typed).collect();
                if chars_typed < TOUR_DEMO_NAME.chars().count() {
                    let link = ctx.link().clone();
                    Timeout::new(200, move || link.send_message(Msg::Tour(TourMsg::DemoTypeName(gen, chars_typed + 1)))).forget();
                }
                true
            }
            TourMsg::DemoSelectCategory(gen) => {
                if gen != self.demo_gen {
                    return false;
                }
                self.demo_select_category();
                true
            }
            TourMsg::DemoToggleItem(gen, which) => {
                if gen != self.demo_gen {
                    return false;
                }
                self.demo_tick_item(which);
                true
            }
            TourMsg::DemoPulseCopyOff(gen) => {
                if gen != self.demo_gen {
                    return false;
                }
                self.demo_copy_pulse = false;
                true
            }
            TourMsg::DemoCheckDoc(gen, which) => {
                if gen != self.demo_gen {
                    return false;
                }
                let docs = required_doc_codes(&self.selected_items, &self.selected_category);
                if let Some(&code) = docs.get(which) {
                    self.checked_docs.insert(code);
                }
                true
            }
        }
    }

    fn demo_select_category(&mut self) {
        // The user may have deleted or never had 醫師 — fall back to
        // whatever comes first so the demo still has something to pick.
        let cat = self
            .categories
            .iter()
            .find(|c| c.id == TOUR_DEMO_CATEGORY)
            .or_else(|| self.categories.first());
        let Some(id) = cat.map(|c| c.id.clone()) else { return };
        if self.selected_category.as_ref() != Some(&id) {
            self.category_alt = false;
            self.selected_category = Some(id);
        }
    }

    fn demo_tick_item(&mut self, which: usize) {
        if let Some(id) = self.tour_demo_item_ids().into_iter().nth(which) {
            if !self.selected_items.contains(&id) {
                self.selected_items.push(id);
            }
        }
    }

    /// Fills in what the steps before `target` would have demonstrated, for
    /// whichever of them were jumped over by a dot or left too quickly —
    /// 自動複製 and 應備文件 describe a complete form.
    fn fill_skipped_demo(&mut self, target: TourTarget) {
        if target == TourTarget::Name {
            return;
        }
        // A half-typed 王小明 is the demo cut short; the same text typed by
        // the user has been folded into the snapshot.
        let cut_short = TOUR_DEMO_NAME.starts_with(&self.applicant_name)
            && self.tour_snapshot.as_ref().is_some_and(|s| s.name != self.applicant_name);
        if self.applicant_name.trim().is_empty() || cut_short {
            self.applicant_name = TOUR_DEMO_NAME.to_string();
        }
        if target == TourTarget::Category {
            return;
        }
        if self.selected_category.is_none() {
            self.demo_select_category();
        }
        if target != TourTarget::Items && self.selected_items.is_empty() {
            for which in 0..TOUR_DEMO_ITEMS.len() {
                self.demo_tick_item(which);
            }
        }
    }

    /// The two items STEP 03's demo ticks: `TOUR_DEMO_ITEMS` where they still
    /// exist, topped up from the front of the (user-editable) list otherwise.
    pub(crate) fn tour_demo_item_ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = TOUR_DEMO_ITEMS
            .iter()
            .filter(|id| self.items.iter().any(|i| i.id == **id))
            .map(|id| id.to_string())
            .collect();
        for item in &self.items {
            if ids.len() >= TOUR_DEMO_ITEMS.len() {
                break;
            }
            if !ids.contains(&item.id) {
                ids.push(item.id.clone());
            }
        }
        ids
    }

    pub(crate) fn tutorial_next_index(&self, from: usize) -> Option<usize> {
        (from + 1 < TUTORIAL_STEPS.len()).then_some(from + 1)
    }

    pub(crate) fn tutorial_prev_index(&self, from: usize) -> Option<usize> {
        (from > 0).then_some(from - 1)
    }

    /// Cancels whatever demo tick is in flight (by invalidating `demo_gen`,
    /// see the enum's doc comment on the `Demo*` messages) and, if the tour
    /// is open, folds the just-made real edit — and only that, see
    /// `fold_edit` — into `tour_snapshot` so it survives `close_tour`'s
    /// restore while the demo's own writes are reverted. Called from every handler that lets the
    /// user genuinely edit a field, tour or not — a no-op outside the tour
    /// since there's nothing scheduled and no snapshot to update.
    pub(crate) fn interrupt_demo(&mut self) {
        self.demo_gen = self.demo_gen.wrapping_add(1);
        self.demo_copy_pulse = false;
        let now = self.snapshot();
        if let Some(snap) = self.tour_snapshot.as_mut() {
            // Nothing seen yet means the form is still as it was on opening.
            let before = LAST_SEEN.take().unwrap_or_else(|| snap.clone());
            fold_edit(snap, &before, &now);
            LAST_SEEN.set(Some(now));
        }
    }

    /// Ends the tour (skip or finish) and restores whatever was in the three
    /// fields before it opened — see the `FormSnapshot` doc comment for why
    /// that's preferable to the imported design's own hard-clear-to-blank.
    pub(crate) fn close_tour(&mut self, ctx: &Context<Self>) {
        self.demo_gen = self.demo_gen.wrapping_add(1);
        self.demo_copy_pulse = false;
        self.tutorial_step = None;
        self.tutorial_seen = true;
        let _ = LocalStorage::set("medgen_tutorial_seen", true);
        if let Some(snap) = self.tour_snapshot.take() {
            self.restore(snap);
        }
        // The panel takes keyboard focus down with it. The name field is
        // where work starts, so go there (`rendered` skips phones) — but not
        // out from under someone already using the page.
        let on_page = active_element().is_some_and(|el| {
            el.tag_name() != "BODY" && matches!(el.closest(TOUR_PANEL), Ok(None))
        });
        if !on_page {
            self.focus_name_pending = true;
        }
        self.schedule_auto_copy(ctx);
    }

    /// `close_tour` plus the sign-off toast — the "reached the end" ending, as
    /// opposed to the silent one `Msg::Tour(TourMsg::Skip)` takes. Shared by the
    /// panel's 完成 button and by Enter/→ on the last step.
    pub(crate) fn finish_tour(&mut self, ctx: &Context<Self>) {
        self.close_tour(ctx);
        self.show_toast(ctx, "教學結束，祝使用順利！", false);
    }

    /// Kicks off the new step's "watch it happen" demo. Bumps `demo_gen`
    /// first (invalidating any tick still scheduled from the previous step),
    /// then, for steps that have one, schedules the demo under the new
    /// generation — each fired `Demo*` message re-checks the generation it
    /// was scheduled under and silently no-ops if a later step change or a
    /// real user edit has since moved on, which is what lets a fire-and-forget
    /// `Timeout` (see `gloo_timers`) stand in for a cancellable one here.
    pub(crate) fn schedule_tour_demo(&mut self, ctx: &Context<Self>, idx: usize) {
        self.demo_gen = self.demo_gen.wrapping_add(1);
        self.demo_copy_pulse = false;
        let gen = self.demo_gen;
        let Some(step) = TUTORIAL_STEPS.get(idx) else { return };
        if let Some(target) = step.target {
            self.fill_skipped_demo(target);
        }
        let link = ctx.link().clone();
        match step.target {
            None => {}
            Some(TourTarget::Name) => {
                self.applicant_name.clear();
                Timeout::new(400, move || link.send_message(Msg::Tour(TourMsg::DemoTypeName(gen, 1)))).forget();
            }
            Some(TourTarget::Category) => {
                Timeout::new(500, move || link.send_message(Msg::Tour(TourMsg::DemoSelectCategory(gen)))).forget();
            }
            Some(TourTarget::Items) => {
                let link2 = link.clone();
                Timeout::new(500, move || link2.send_message(Msg::Tour(TourMsg::DemoToggleItem(gen, 0)))).forget();
                Timeout::new(1200, move || link.send_message(Msg::Tour(TourMsg::DemoToggleItem(gen, 1)))).forget();
            }
            Some(TourTarget::Copy) => {
                self.demo_copy_pulse = true;
                Timeout::new(1800, move || link.send_message(Msg::Tour(TourMsg::DemoPulseCopyOff(gen)))).forget();
            }
            Some(TourTarget::Docs) => {
                let link2 = link.clone();
                Timeout::new(500, move || link2.send_message(Msg::Tour(TourMsg::DemoCheckDoc(gen, 0)))).forget();
                Timeout::new(1200, move || link.send_message(Msg::Tour(TourMsg::DemoCheckDoc(gen, 1)))).forget();
            }
        }
    }

    /// Renders one tour panel: the shared card (progress, close, title, body,
    /// step dots, prev/next-or-finish) wrapped in `placement_class`, which
    /// picks its position — `tutorial-panel-centered` (fixed, viewport-
    /// centered, used for the no-target intro/outro steps) or
    /// `tutorial-panel-below`/`-above` (absolute, nested inside the
    /// spotlighted card itself so it needs no JS positioning at all).
    ///
    /// Only the centered steps are modal. During an anchored one the
    /// spotlighted fields are meant to be used, so calling it `aria-modal`
    /// would hide them from screen readers and trapping Tab would lock
    /// keyboard users out of them.
    pub(crate) fn view_tour_panel(&self, ctx: &Context<Self>, idx: usize, placement_class: &'static str) -> Html {
        let Some(step) = TUTORIAL_STEPS.get(idx) else { return html! {} };
        let total = TUTORIAL_STEPS.len();
        let is_first = idx == 0;
        let is_last = idx == total - 1;
        let is_modal = step.target.is_none();
        let next_label = if is_first { "開始導覽" } else { "下一步" };

        html! {
            <div
                class={classes!("tutorial-panel", placement_class)}
                role="dialog"
                aria-modal={is_modal.then_some("true")}
                aria-label="操作教學"
                aria-describedby="tutorialTitle tutorialBody"
                tabindex="-1"
                onkeydown={Callback::from(move |e: KeyboardEvent| {
                    if is_modal {
                        contain_tab(&e, TOUR_PANEL);
                    }
                })}
            >
                <TourPanelFocus step={idx} modal={is_modal} />
                <div class="tutorial-panel-head">
                    <span class="tutorial-progress">{format!("{} / {}", idx + 1, total)}</span>
                    <button
                        type="button"
                        class="tutorial-close"
                        onclick={ctx.link().callback(|_| Msg::Tour(TourMsg::Skip))}
                        aria-label="跳過教學"
                    >
                        {icon_close()}
                    </button>
                </div>
                <div id="tutorialTitle" class="tutorial-title">{step.title}</div>
                <p id="tutorialBody" class="tutorial-body">{step.body}</p>
                {if step.target.is_some() {
                    html! { <p class="tutorial-note">{"畫面正在自動示範這個步驟，示範內容會在教學結束後還原。"}</p> }
                } else {
                    html! {}
                }}
                <div class="tutorial-dots">
                    {for (0..total).map(|i| {
                        let active = i == idx;
                        html! {
                            <button
                                type="button"
                                class={if active { "tutorial-dot active" } else { "tutorial-dot" }}
                                aria-label={format!("跳到步驟 {} / {}", i + 1, total)}
                                aria-current={active.then_some("step")}
                                onclick={ctx.link().callback(move |_| Msg::Tour(TourMsg::Jump(i)))}
                            ></button>
                        }
                    })}
                </div>
                <div class="tutorial-controls">
                    {if is_first {
                        html! { <div class="tutorial-controls-spacer"></div> }
                    } else {
                        html! {
                            <button type="button" class="btn btn-secondary" onclick={ctx.link().callback(|_| Msg::Tour(TourMsg::Prev))}>
                                {"上一步"}
                            </button>
                        }
                    }}
                    {if is_last {
                        html! {
                            <button type="button" class="btn btn-primary" onclick={ctx.link().callback(|_| Msg::Tour(TourMsg::Finish))}>
                                {"完成"}
                            </button>
                        }
                    } else {
                        html! {
                            <button type="button" class="btn btn-primary" onclick={ctx.link().callback(|_| Msg::Tour(TourMsg::Next))}>
                                {next_label}
                            </button>
                        }
                    }}
                </div>
                // Hidden below 800px in style.css — a phone has no arrow keys.
                <div class="tutorial-keyhint">{"← → 鍵切換・Enter 下一步・Esc 跳過"}</div>
            </div>
        }
    }
}

const TOUR_PANEL: &str = ".tutorial-panel";

#[derive(Properties, PartialEq)]
struct TourPanelFocusProps {
    step: usize,
    modal: bool,
}

/// Renders nothing; moves focus to the panel it sits in whenever a step is
/// shown. A component rather than a call in `update_tour` because the panel
/// is re-mounted in a different card on most steps, and the auto-launched
/// first visit opens it without any message at all.
#[function_component]
fn TourPanelFocus(props: &TourPanelFocusProps) -> Html {
    use_effect_with((props.step, props.modal), |&(_, modal)| {
        // Someone typing in a spotlighted field keeps their caret; a modal
        // step covers the fields, so there it takes focus regardless.
        let typing = active_element().is_some_and(|el| is_form_field(&el));
        if modal || !typing {
            if let Some(panel) = find_element(TOUR_PANEL) {
                focus_without_scroll(&panel);
            }
        }
    });
    html! {}
}

/// A plain `focus()` would jump the page and cut off the smooth scroll that
/// `rendered` starts for the same step. Called through `Reflect` because
/// web-sys gates the options argument behind a feature nothing else needs.
fn focus_without_scroll(el: &web_sys::HtmlElement) {
    let opts = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&opts, &"preventScroll".into(), &JsValue::TRUE);
    let focus = js_sys::Reflect::get(el, &"focus".into()).and_then(|f| f.dyn_into::<js_sys::Function>());
    if let Ok(focus) = focus {
        let _ = focus.call1(el, &opts);
    }
}

fn is_form_field(el: &web_sys::Element) -> bool {
    matches!(el.closest("input, textarea, select"), Ok(Some(_)))
}

/// What a key was pressed on, as far as the tour shortcuts care.
#[derive(Clone, Copy, PartialEq, Eq)]
enum KeyTarget {
    /// Text and select fields use Enter and the arrows themselves.
    Field,
    /// Enter already clicks a focused button or link.
    Control,
    Page,
}

/// 把全域鍵盤事件轉成教學操作；回傳 None 表示教學不處理這個按鍵。
pub(crate) fn tour_key(event: &KeyboardEvent) -> Option<TourMsg> {
    if event.is_composing() || event.ctrl_key() || event.meta_key() || event.alt_key() || event.shift_key() {
        return None;
    }
    let target = match event.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()) {
        Some(el) if is_form_field(&el) => KeyTarget::Field,
        Some(el) if matches!(el.closest("button, a, summary"), Ok(Some(_))) => KeyTarget::Control,
        _ => KeyTarget::Page,
    };
    tour_action(&event.key(), target, event.repeat())
}

fn tour_action(key: &str, target: KeyTarget, repeat: bool) -> Option<TourMsg> {
    match (key, target) {
        (_, KeyTarget::Field) | ("Enter", KeyTarget::Control) => None,
        // Each step hands focus to its panel, so an Enter held a moment too
        // long on 下一步 would go on repeating there and skip steps.
        ("Enter", KeyTarget::Page) if repeat => None,
        ("ArrowRight" | "Enter", _) => Some(TourMsg::Next),
        ("ArrowLeft", _) => Some(TourMsg::Prev),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enter_is_left_to_the_focused_control() {
        assert!(tour_action("Enter", KeyTarget::Control, false).is_none());
        assert!(tour_action("Enter", KeyTarget::Field, false).is_none());
        assert!(tour_action("Enter", KeyTarget::Page, true).is_none());
        assert!(matches!(tour_action("Enter", KeyTarget::Page, false), Some(TourMsg::Next)));
    }

    #[test]
    fn arrows_step_except_in_fields() {
        assert!(matches!(tour_action("ArrowLeft", KeyTarget::Control, false), Some(TourMsg::Prev)));
        assert!(matches!(tour_action("ArrowRight", KeyTarget::Page, false), Some(TourMsg::Next)));
        assert!(tour_action("ArrowLeft", KeyTarget::Field, false).is_none());
        assert!(tour_action("a", KeyTarget::Page, false).is_none());
    }

    #[test]
    fn folding_an_edit_leaves_demo_content_out() {
        let mut own = FormSnapshot { name: "林大同".into(), items: vec!["own".into()], ..Default::default() };
        let demo = FormSnapshot {
            name: TOUR_DEMO_NAME.into(),
            category: Some(TOUR_DEMO_CATEGORY.into()),
            items: vec!["own".into(), "register".into()],
            checked_docs: HashSet::from([1]),
            ..Default::default()
        };
        let mut edited = demo.clone();
        edited.items.push("extra".into());
        edited.checked_docs.insert(2);

        fold_edit(&mut own, &demo, &edited);
        assert_eq!(own.name, "林大同");
        assert_eq!(own.category, None);
        assert_eq!(own.items, ["own", "extra"]);
        assert_eq!(own.checked_docs, HashSet::from([2]));

        // Unticking one's own item sticks; unticking the demo's is a no-op.
        let mut unticked = edited.clone();
        unticked.items.retain(|i| i == "extra");
        fold_edit(&mut own, &edited, &unticked);
        assert_eq!(own.items, ["extra"]);
    }
}
