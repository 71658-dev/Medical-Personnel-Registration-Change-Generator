use gloo_storage::{LocalStorage, Storage};
use gloo_timers::callback::Timeout;
use std::collections::HashSet;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Event, KeyboardEvent, MouseEvent};
use yew::prelude::*;

mod data;
mod editor;
mod storage;
mod text;
mod tour;
mod view;

use data::*;
use editor::*;
use storage::*;
use text::*;
use tour::*;

/// How long the three fields must sit unchanged before the text is copied
/// automatically.
const AUTO_COPY_DELAY_MS: u32 = 600;
/// The same wait after a keystroke in the name field. Longer, because people
/// pause between the characters of a name and each pause would otherwise copy
/// a partial one; leaving the field or pressing Enter copies straight away.
const NAME_COPY_DELAY_MS: u32 = 1200;
/// How long a toast stays up; the 清除重填 toast stays longer so 復原 is
/// reachable. `.toast-bar` mirrors these as its countdown duration.
const TOAST_MS: u32 = 2800;
const UNDO_TOAST_MS: u32 = 6000;

#[derive(Clone, Debug, PartialEq)]
struct ToastState {
    message: String,
    is_error: bool,
    // Shows a 復原 button (only after 清除重填) and keeps the toast up longer.
    undo: bool,
}

// Auto-focus is desktop-only: on a phone it pops the virtual keyboard on load
// and again after every copy, shoving the sticky `.mobile-bar` up the screen.
// Queried as a media query rather than `inner_width` so it stays locked to the
// same 800px breakpoint `style.css` collapses the two-column layout at.
fn is_desktop_viewport() -> bool {
    web_sys::window()
        .and_then(|w| w.match_media("(min-width: 800px)").ok().flatten())
        .is_some_and(|mql| mql.matches())
}

/// Whether a key event belongs to the 注音/倉頡 composition in progress rather
/// than to the page: Enter there commits the composition, Escape cancels it.
/// 229 covers Safari, whose committing Enter arrives after `compositionend`
/// with `isComposing` already false.
fn is_ime_key(event: &KeyboardEvent) -> bool {
    event.is_composing() || event.key_code() == 229
}

/// Local wall-clock time as HH:MM, for the clipboard status.
fn local_hhmm() -> String {
    let now = js_sys::Date::new_0();
    format!("{:02}:{:02}", now.get_hours(), now.get_minutes())
}

/// The 申請人 a generated subject line is about.
fn case_name(text: &str) -> &str {
    text.split("申辦").next().unwrap_or("").trim()
}

/// Whether an edit of the name field starts another applicant's case, as
/// opposed to typing on or correcting the same name. `replaced` means the
/// whole field was overwritten in one go (select-all and type, paste, or a
/// picked 最近使用 name) rather than edited in place.
///
/// Adding or removing characters keeps the case wherever in the name it
/// happens, so backspacing a typo is safe. A replaced name is someone else
/// even when one name contains the other (王明 → 王明華); the exception is a
/// lone 王 being completed to 王小明, which is no full name to begin with.
fn is_new_applicant(old: &str, new: &str, replaced: bool) -> bool {
    fn contains_in_order(long: &str, short: &str) -> bool {
        let mut rest = long.chars();
        short.chars().all(|c| rest.any(|r| r == c))
    }
    let (old, new) = (old.trim(), new.trim());
    if old.is_empty() || old == new {
        return false;
    }
    if new.is_empty() {
        return true;
    }
    if replaced {
        return !(old.chars().count() == 1 && new.starts_with(old));
    }
    !(contains_in_order(old, new) || contains_in_order(new, old))
}

/// What auto-copy has recorded while one applicant's name was being edited,
/// so a pause halfway through (王小) doesn't leave its own 複製紀錄 entry.
/// Reset whenever a new case starts (see `App::begin_case`).
#[derive(Default)]
struct NameTrail {
    /// Text of the entry auto-copy last recorded in this edit.
    auto_text: Option<String>,
    /// An entry replaced while the name was being *shortened*. That is either
    /// a typo being fixed or a finished name being backspaced on the way to
    /// the next one, which only the following keystrokes tell apart — in the
    /// second case it is put back.
    shortened_from: Option<HistoryEntry>,
}

/// Puts a copy at the top of 複製紀錄, replacing the newest entry when it is
/// the same 申請人 or a partial name auto-copied during the same edit.
/// Returns whether an entry was replaced.
fn upsert_history(list: &mut Vec<HistoryEntry>, trail: &mut NameTrail, text: &str, now_ms: u64, auto: bool) -> bool {
    let name = case_name(text);
    let mut replaced = false;
    if let Some(newest) = list.first() {
        let previous = case_name(&newest.text);
        let shortened = previous.chars().count() > name.chars().count();
        let same_edit = auto
            && trail.auto_text.as_deref() == Some(newest.text.as_str())
            && !is_new_applicant(previous, name, false)
            // Backspaced to the surname alone: on the way to someone else.
            && !(shortened && name.chars().count() == 1);
        if previous == name || same_edit {
            let old = list.remove(0);
            if shortened {
                trail.shortened_from = Some(old);
            }
            replaced = true;
        }
    }
    if let Some(old) = trail.shortened_from.take_if(|old| is_new_applicant(case_name(&old.text), name, false)) {
        list.insert(0, old);
    }
    list.retain(|h| h.text != text);
    list.insert(0, HistoryEntry { text: text.to_string(), time: now_ms });
    trail.auto_text = auto.then(|| text.to_string());
    replaced
}

// Helper to copy text asynchronously using JS Clipboard API
async fn copy_to_clipboard_async(text: String) -> Result<(), JsValue> {
    let window = web_sys::window().ok_or_else(|| JsValue::from_str("No window available"))?;
    let navigator = window.navigator();
    // Absent outside a secure context (plain http on a LAN address), where
    // calling into it would throw past `?` and never settle the copy.
    if !js_sys::Reflect::has(&navigator, &JsValue::from_str("clipboard"))? {
        return Err(JsValue::from_str("Clipboard API unavailable"));
    }
    let clipboard = navigator.clipboard();
    let promise = clipboard.write_text(&text);
    JsFuture::from(promise).await?;
    Ok(())
}

/// Arrow keys / Home / End inside STEP 02's radio group: move focus to the
/// neighbouring category and select it, like a native radio group. Works
/// on the rendered buttons (DOM order = display order) and selects through
/// a real `click()`, so it reuses the button's own SelectCategory handler.
fn move_category_focus(e: KeyboardEvent) {
    let key = e.key();
    let step: i32 = match key.as_str() {
        "ArrowRight" | "ArrowDown" => 1,
        "ArrowLeft" | "ArrowUp" => -1,
        "Home" | "End" => 0,
        _ => return,
    };
    e.prevent_default();
    // The window listener treats ←/→ as tour navigation; keep them here.
    e.stop_propagation();
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else { return };
    let Ok(list) = doc.query_selector_all("#categoryCard [role=radio]") else { return };
    let len = list.length() as i32;
    if len == 0 {
        return;
    }
    let current = e.target().and_then(|t| t.dyn_into::<web_sys::Node>().ok());
    let idx = (0..len)
        .find(|&k| list.get(k as u32).as_ref() == current.as_ref())
        .unwrap_or(0);
    let next = match key.as_str() {
        "Home" => 0,
        "End" => len - 1,
        _ => (idx + step).rem_euclid(len),
    };
    if let Some(el) = list.get(next as u32).and_then(|n| n.dyn_into::<web_sys::HtmlElement>().ok()) {
        let _ = el.focus();
        el.click();
    }
}

enum Msg {
    UpdateName {
        value: String,
        // An IME composition is in progress, so `value` holds raw 注音.
        composing: bool,
        // The inserted text is the entire field — see `is_new_applicant`.
        replaced: bool,
    },
    CompositionStart,
    CompositionEnd,
    NameBlur,
    NameEnter,
    ClearName,
    SelectCategory(String),
    SetCategoryAlt(bool),
    ToggleItem(String),
    SelectTab(String),
    ToggleDoc(u8),
    CopyText,
    CopySuccess(String),
    CopyError {
        // The form's own text when that is what failed to copy.
        form_text: Option<String>,
        // An auto-copy was waiting and has to be armed again.
        rearm: bool,
    },
    AutoCopy,
    AutoCopySuccess(String),
    AutoCopyFailed(String),
    CopyFromHistory(String),
    ToggleHistory,
    ClearHistory,
    ResetAll,
    UndoReset,
    HideSuggestions,
    ShowSuggestions,
    // Moves the keyboard highlight in the 最近使用 list, opening it if needed.
    MoveSuggestion(i32),
    SelectSuggestion(String),
    HideToast,
    ResetMorph,
    TriggerInstall,
    InstallPromptAvailable(JsValue),
    AppInstalled,
    Tour(TourMsg),
    DismissHistoryCoach,
    DismissAutoCopyCoach,
    Editor(EditorMsg),
}

/// Snapshot of the three form fields (plus the incidental filter/checklist
/// state) taken the moment the tour opens, so a demo that types/selects its
/// way through the fields can be undone verbatim on skip/finish rather than
/// hard-clearing whatever the user had already filled in. Any *real* edit the
/// user makes while the tour is running is written straight into the
/// snapshot too (see the Update* handlers), so a manual edit always survives
/// tour close instead of being reverted along with the demo's.
#[derive(Clone, Default)]
struct FormSnapshot {
    name: String,
    category: Option<String>,
    category_alt: bool,
    items: Vec<String>,
    group_tab: String,
    checked_docs: HashSet<u8>,
}

struct App {
    // User-editable option lists (see `Category`/`Item`).
    categories: Vec<Category>,
    // 科別 in tab order, always normalized against `categories`.
    groups: Vec<String>,
    items: Vec<Item>,
    // 分類 in STEP 03 section order, always normalized against `items`.
    item_groups: Vec<String>,
    editor: Option<EditorState>,
    // Set by EditorAddRow/EditorAddGroup so `rendered` focuses (and scrolls
    // to) the new row.
    editor_focus_last: Option<EditorFocus>,
    applicant_name: String,
    // The name as of the last edit that wasn't mid-composition: what the next
    // edit is compared with to tell a correction from a new applicant.
    committed_name: String,
    composing: bool,
    name_trail: NameTrail,
    selected_category: Option<String>,
    selected_items: Vec<String>,
    selected_group_tab: String,
    // The selected category is used under its alternative title (護士 for
    // 護理師(護士)). Reset whenever the category changes.
    category_alt: bool,
    // Ticked 應備文件, by document code. Session-only and deliberately not
    // persisted — it tracks one visit to the counter, not a standing list.
    checked_docs: HashSet<u8>,
    copy_history: Vec<HistoryEntry>,
    history_open: bool,
    toast: Option<ToastState>,
    name_suggestions_open: bool,
    // Keyboard highlight within `name_suggestions()`.
    active_suggestion: Option<usize>,
    copied_morph: bool,
    // None = tutorial not running. Set to Some(0) on first visit (unless
    // medgen_tutorial_seen is already true) or by the "?" reopen button.
    tutorial_step: Option<usize>,
    tutorial_seen: bool,
    // Which step's target has already been scrolled into view, so `rendered`
    // only scrolls once per step change rather than on every re-render.
    tutorial_scrolled_step: Option<usize>,
    // Taken when the tour opens (`Some`), restored and cleared on skip/finish.
    tour_snapshot: Option<FormSnapshot>,
    // What 清除重填 wiped, kept until its toast goes away so 復原 can put it
    // back — the header button sits right next to 複製紀錄 and is easy to hit.
    reset_undo: Option<FormSnapshot>,
    // Bumped on every step change and on every real (non-demo) field edit;
    // each scheduled demo message carries the generation it was scheduled
    // under and is a no-op if that no longer matches, which is how a step
    // change or a manual edit cancels in-flight demo timers without needing
    // to track and drop a `Timeout` handle per tick.
    demo_gen: u32,
    demo_copy_pulse: bool,
    // "Seen once" coach marks for the two features the tour no longer walks
    // through step-by-step — shown the first time they'd actually be useful
    // (history has an entry / the form is complete) rather than during the
    // tour, and persisted so dismissing one is permanent.
    history_coach_dismissed: bool,
    autocopy_coach_dismissed: bool,
    name_ref: NodeRef,
    // Set when something should hand focus back to the name input on the next
    // render (see `rendered`); first render focuses unconditionally.
    focus_name_pending: bool,
    // Programmatic focus fires a `focus` event just like a click would; this
    // swallows the resulting ShowSuggestions so the 最近使用 dropdown only
    // opens when the user actually reaches for the field.
    suppress_focus_suggestions: bool,
    // What the clipboard currently holds, so an auto-copy never repeats itself
    // and never fights a manual copy of the same text.
    last_copied_text: String,
    // When that was (HH:MM). The page can't see later copies made elsewhere,
    // so the status says when it copied instead of claiming "still there".
    last_copied_at: String,
    // The text whose automatic copy the browser refused (it wants a user
    // gesture). While it still matches the form, the status offers a real
    // 複製主旨 button — the only time a copy button is shown at all.
    auto_copy_failed: Option<String>,
    // Text handed to the clipboard by auto-copy, still awaiting the outcome.
    auto_copy_in_flight: Option<String>,
    // Auto-copy came due while the editor sheet was open; runs once it closes.
    auto_copy_deferred: bool,
    // The latest copy replaced an earlier one for the same 申請人, so the
    // status reads 剪貼簿已更新 rather than 已複製.
    clipboard_updated: bool,
    toast_timeout: Option<Timeout>,
    morph_timeout: Option<Timeout>,
    suggestions_timeout: Option<Timeout>,
    auto_copy_timeout: Option<Timeout>,
    deferred_prompt: Option<JsValue>,
    // Yew has no oncomposition* attributes; attached to the name input itself.
    composition_start_listener: Closure<dyn FnMut(Event)>,
    composition_end_listener: Closure<dyn FnMut(Event)>,
    _keydown_listener: Option<Closure<dyn FnMut(KeyboardEvent)>>,
    _before_install_listener: Option<Closure<dyn FnMut(Event)>>,
    _app_installed_listener: Option<Closure<dyn FnMut(Event)>>,
}

impl Component for App {
    type Message = Msg;
    type Properties = ();

    fn create(ctx: &Context<Self>) -> Self {
        // Load configurations from LocalStorage
        let copy_history = load_history(js_sys::Date::now() as u64);

        let tutorial_seen: bool = LocalStorage::get::<bool>("medgen_tutorial_seen").unwrap_or(false);
        let history_coach_dismissed: bool = LocalStorage::get::<bool>("medgen_history_coach_seen").unwrap_or(false);
        let autocopy_coach_dismissed: bool = LocalStorage::get::<bool>("medgen_autocopy_coach_seen").unwrap_or(false);

        // Keydown shortcut setup: Ctrl/Cmd + Enter copies; Escape closes the
        // tour; ←/→/Enter step through it. The closure can't read component
        // state, so the tour keys are sent unconditionally — every Tutorial*
        // handler no-ops (and returns `false`, so no re-render) when no tour
        // is running, which keeps plain Enter and the arrow keys inert during
        // ordinary use of the form.
        let link = ctx.link().clone();
        let keydown_closure = Closure::wrap(Box::new(move |event: KeyboardEvent| {
            if is_ime_key(&event) {
                return;
            }
            if (event.ctrl_key() || event.meta_key()) && event.key() == "Enter" {
                event.prevent_default();
                link.send_message(Msg::CopyText);
            } else if event.key() == "Escape" {
                // Both idempotent; at most one of the two is ever open.
                link.send_message(Msg::Editor(EditorMsg::Close));
                link.send_message(Msg::Tour(TourMsg::Skip));
            } else if let Some(msg) = tour_key(&event) {
                link.send_message(Msg::Tour(msg));
            }
        }) as Box<dyn FnMut(KeyboardEvent)>);

        if let Some(window) = web_sys::window() {
            let _ = window.add_event_listener_with_callback(
                "keydown",
                keydown_closure.as_ref().unchecked_ref(),
            );
        }

        // PWA listener setup
        let link = ctx.link().clone();
        let before_install_closure = Closure::wrap(Box::new(move |e: Event| {
            e.prevent_default();
            link.send_message(Msg::InstallPromptAvailable(e.into()));
        }) as Box<dyn FnMut(Event)>);

        if let Some(window) = web_sys::window() {
            let _ = window.add_event_listener_with_callback(
                "beforeinstallprompt",
                before_install_closure.as_ref().unchecked_ref(),
            );
        }

        let link = ctx.link().clone();
        let app_installed_closure = Closure::wrap(Box::new(move |_e: Event| {
            link.send_message(Msg::AppInstalled);
        }) as Box<dyn FnMut(Event)>);

        if let Some(window) = web_sys::window() {
            let _ = window.add_event_listener_with_callback(
                "appinstalled",
                app_installed_closure.as_ref().unchecked_ref(),
            );
        }

        let link = ctx.link().clone();
        let composition_start_listener = Closure::wrap(Box::new(move |_: Event| {
            link.send_message(Msg::CompositionStart);
        }) as Box<dyn FnMut(Event)>);
        let link = ctx.link().clone();
        let composition_end_listener = Closure::wrap(Box::new(move |_: Event| {
            link.send_message(Msg::CompositionEnd);
        }) as Box<dyn FnMut(Event)>);

        let categories = load_categories();
        let items = load_items();
        Self {
            groups: load_groups(&categories),
            categories,
            item_groups: load_item_groups(&items),
            items,
            editor: None,
            editor_focus_last: None,
            applicant_name: String::new(),
            committed_name: String::new(),
            composing: false,
            name_trail: NameTrail::default(),
            selected_category: None,
            selected_items: Vec::new(),
            selected_group_tab: "全部".to_string(),
            category_alt: false,
            checked_docs: HashSet::new(),
            copy_history,
            history_open: false,
            toast: None,
            name_suggestions_open: false,
            active_suggestion: None,
            copied_morph: false,
            tutorial_step: if tutorial_seen { None } else { Some(0) },
            tutorial_seen,
            tutorial_scrolled_step: None,
            // The auto-launched first-visit tour opens over a guaranteed-blank
            // form, so every field here is the blank value — except
            // `group_tab`, whose blank value is "全部", not `String::default()`'s
            // "". Restoring an empty string on `close_tour` matched no tab and
            // no category's `group`, silently emptying STEP 02's grid for
            // every first-time visitor who skipped or finished the tour.
            reset_undo: None,
            tour_snapshot: if tutorial_seen {
                None
            } else {
                Some(FormSnapshot {
                    group_tab: "全部".to_string(),
                    ..Default::default()
                })
            },
            demo_gen: 0,
            demo_copy_pulse: false,
            history_coach_dismissed,
            autocopy_coach_dismissed,
            name_ref: NodeRef::default(),
            focus_name_pending: false,
            suppress_focus_suggestions: false,
            last_copied_text: String::new(),
            last_copied_at: String::new(),
            auto_copy_failed: None,
            auto_copy_in_flight: None,
            auto_copy_deferred: false,
            clipboard_updated: false,
            toast_timeout: None,
            morph_timeout: None,
            suggestions_timeout: None,
            auto_copy_timeout: None,
            deferred_prompt: None,
            composition_start_listener,
            composition_end_listener,
            _keydown_listener: Some(keydown_closure),
            _before_install_listener: Some(before_install_closure),
            _app_installed_listener: Some(app_installed_closure),
        }
    }

    fn update(&mut self, ctx: &Context<Self>, msg: Self::Message) -> bool {
        match msg {
            Msg::UpdateName { value, composing, replaced } => {
                self.applicant_name = value;
                self.composing = composing;
                self.active_suggestion = None;
                if composing {
                    // Overtyping a selected name: the old one is gone already,
                    // whatever the composition turns into.
                    if replaced && !self.committed_name.is_empty() {
                        self.committed_name.clear();
                        self.begin_case();
                    }
                    // Half-composed 注音 must not reach the clipboard.
                    self.auto_copy_timeout = None;
                } else {
                    self.commit_name(replaced);
                }
                self.interrupt_demo();
                if !composing {
                    self.schedule_auto_copy_after(ctx, NAME_COPY_DELAY_MS);
                }
                true
            }
            Msg::CompositionStart => {
                self.composing = true;
                self.auto_copy_timeout = None;
                true
            }
            Msg::CompositionEnd => {
                if !self.composing {
                    return false;
                }
                self.composing = false;
                // The final text may arrive without an input event of its own.
                if let Some(input) = self.name_ref.cast::<web_sys::HtmlInputElement>() {
                    self.applicant_name = input.value();
                }
                self.commit_name(false);
                self.interrupt_demo();
                self.schedule_auto_copy_after(ctx, NAME_COPY_DELAY_MS);
                true
            }
            Msg::NameBlur => {
                // Delayed so a press on a suggestion lands before the list goes.
                let link = ctx.link().clone();
                self.suggestions_timeout = Some(Timeout::new(150, move || {
                    link.send_message(Msg::HideSuggestions);
                }));
                // Only what is already due: leaving the field must not take the
                // clipboard back from an entry just copied out of 複製紀錄.
                if self.auto_copy_timeout.is_some() {
                    self.start_auto_copy(ctx);
                }
                true
            }
            Msg::NameEnter => {
                self.name_suggestions_open = false;
                self.active_suggestion = None;
                self.start_auto_copy(ctx);
                true
            }
            Msg::ClearName => {
                self.applicant_name.clear();
                self.composing = false;
                self.commit_name(true);
                self.interrupt_demo();
                self.schedule_auto_copy(ctx);
                true
            }
            Msg::SelectCategory(cat_id) => {
                if self.selected_category.as_ref() != Some(&cat_id) {
                    self.category_alt = false;
                }
                // The ticked items stay: they don't depend on the category, and
                // arrowing through the radio group selects as it goes.
                self.selected_category = Some(cat_id);
                self.interrupt_demo();
                self.schedule_auto_copy(ctx);
                true
            }
            Msg::SetCategoryAlt(alt) => {
                if self.category_alt == alt {
                    return false;
                }
                self.category_alt = alt;
                self.interrupt_demo();
                self.schedule_auto_copy(ctx);
                true
            }
            Msg::ToggleItem(item_id) => {
                if let Some(pos) = self.selected_items.iter().position(|x| x == &item_id) {
                    self.selected_items.remove(pos);
                } else {
                    self.selected_items.push(item_id);
                }
                self.interrupt_demo();
                self.schedule_auto_copy(ctx);
                true
            }
            Msg::SelectTab(tab) => {
                self.selected_group_tab = tab;
                self.interrupt_demo();
                true
            }
            Msg::ToggleDoc(code) => {
                if !self.checked_docs.remove(&code) {
                    self.checked_docs.insert(code);
                }
                self.interrupt_demo();
                true
            }
            Msg::CopyText => {
                // The tour still owns the fields — allowing typing/selecting
                // during it is the point (see the module doc for `FormSnapshot`)
                // — but a real clipboard write of whatever the demo currently
                // has on screen (or of the user's still-mid-edit real data)
                // isn't something either side asked for, so this stays inert
                // for the duration of the tour.
                if self.tutorial_step.is_some() || self.editor.is_some() {
                    return false;
                }
                // Perform checks
                let missing = if self.composing {
                    Some("姓名尚未輸入完成")
                } else if self.applicant_name.trim().is_empty() {
                    Some("請先輸入申請人姓名")
                } else if self.selected_category.is_none() {
                    Some("請先選擇申請類別")
                } else if self.selected_items.is_empty() {
                    Some("請至少選擇一個申請項目")
                } else {
                    None
                };
                if let Some(message) = missing {
                    self.show_toast(ctx, message, true);
                    return true;
                }

                // This copy stands in for whatever auto-copy was about to do.
                self.auto_copy_timeout = None;
                let (text, _) = self.generated_text(false);
                let link = ctx.link().clone();
                wasm_bindgen_futures::spawn_local(async move {
                    match copy_to_clipboard_async(text.clone()).await {
                        Ok(_) => link.send_message(Msg::CopySuccess(text)),
                        Err(_) => link.send_message(Msg::CopyError { form_text: Some(text), rearm: false }),
                    }
                });
                true
            }
            Msg::CopySuccess(text) => {
                self.clipboard_updated = false;
                self.auto_copy_failed = None;
                self.record_copy(&text, false);
                self.show_toast(ctx, format!("已複製：{}", text), false);

                // Hand focus back so the next 申請人 can be typed straight away
                self.focus_name_pending = true;

                self.bump_status(ctx);

                true
            }
            Msg::CopyError { form_text, rearm } => {
                self.show_toast(ctx, "複製失敗，請手動選取複製", true);
                if form_text.is_some() {
                    self.auto_copy_failed = form_text;
                }
                if rearm {
                    self.schedule_auto_copy(ctx);
                }
                true
            }
            Msg::AutoCopy => {
                self.start_auto_copy(ctx);
                true
            }
            Msg::AutoCopySuccess(text) => {
                if self.auto_copy_in_flight.as_ref() == Some(&text) {
                    self.auto_copy_in_flight = None;
                }
                self.auto_copy_failed = None;
                let previous = std::mem::take(&mut self.last_copied_text);
                // Recorded like a manual copy, but as an upsert per case (see
                // upsert_history) so ticking items one by one leaves one entry.
                let replaced = self.record_copy(&text, true);
                // An earlier copy for the same case means this one revises it —
                // say 已更新, not 已複製 again.
                self.clipboard_updated =
                    !previous.is_empty() && previous != text && (replaced || case_name(&previous) == case_name(&text));
                // No toast: the result card's status turns green and stays
                // that way, which is what stops people pressing a button
                // "just to be sure". The bump is the only motion.
                self.bump_status(ctx);
                true
            }
            Msg::AutoCopyFailed(text) => {
                if self.auto_copy_in_flight.as_ref() == Some(&text) {
                    self.auto_copy_in_flight = None;
                }
                self.auto_copy_failed = Some(text);
                true
            }
            Msg::CopyFromHistory(text) => {
                // Or a pending auto-copy would overwrite the entry right away.
                let rearm = self.auto_copy_timeout.take().is_some();
                let link = ctx.link().clone();
                wasm_bindgen_futures::spawn_local(async move {
                    match copy_to_clipboard_async(text.clone()).await {
                        Ok(_) => link.send_message(Msg::CopySuccess(text)),
                        Err(_) => link.send_message(Msg::CopyError { form_text: None, rearm }),
                    }
                });
                true
            }
            Msg::ToggleHistory => {
                self.history_open = !self.history_open;
                if self.history_open {
                    self.drop_expired_history();
                }
                true
            }
            Msg::ClearHistory => {
                // 最近使用 is derived from this list, so it empties along with it.
                self.copy_history.clear();
                self.name_trail = NameTrail::default();
                self.name_suggestions_open = false;
                clear_history();
                self.show_toast(ctx, "已清除複製紀錄與最近使用姓名", false);
                true
            }
            Msg::ResetAll => {
                let had_input = !self.applicant_name.trim().is_empty()
                    || self.selected_category.is_some()
                    || !self.selected_items.is_empty()
                    || !self.checked_docs.is_empty();
                self.reset_undo = had_input.then(|| self.snapshot());
                self.restore(FormSnapshot { group_tab: "全部".to_string(), ..Default::default() });
                self.interrupt_demo();
                self.schedule_auto_copy(ctx);
                self.show_toast(ctx, "已清除所有選擇", false);
                if had_input {
                    if let Some(toast) = self.toast.as_mut() {
                        toast.undo = true;
                    }
                    self.schedule_toast_clear_after(ctx, UNDO_TOAST_MS);
                }
                true
            }
            Msg::UndoReset => {
                let Some(snap) = self.reset_undo.take() else { return false };
                self.restore(snap);
                self.interrupt_demo();
                self.schedule_auto_copy(ctx);
                self.show_toast(ctx, "已復原", false);
                true
            }
            Msg::ShowSuggestions => {
                if self.suppress_focus_suggestions {
                    self.suppress_focus_suggestions = false;
                    return false;
                }
                self.drop_expired_history();
                // Focus came straight back: the pending hide is out of date.
                self.suggestions_timeout = None;
                self.name_suggestions_open = true;
                self.active_suggestion = None;
                true
            }
            Msg::HideSuggestions => {
                self.name_suggestions_open = false;
                self.active_suggestion = None;
                true
            }
            Msg::MoveSuggestion(step) => {
                let len = self.name_suggestions().len();
                if len == 0 {
                    return false;
                }
                let next = match self.active_suggestion.filter(|_| self.name_suggestions_open) {
                    Some(i) => (i as i32 + step).rem_euclid(len as i32) as usize,
                    None if step < 0 => len - 1,
                    None => 0,
                };
                self.name_suggestions_open = true;
                self.active_suggestion = Some(next);
                true
            }
            Msg::SelectSuggestion(name) => {
                self.name_suggestions_open = false;
                self.active_suggestion = None;
                self.applicant_name = name;
                self.composing = false;
                self.commit_name(true);
                self.interrupt_demo();
                self.schedule_auto_copy(ctx);
                true
            }
            Msg::HideToast => {
                self.toast = None;
                // The 復原 window closes with its toast.
                self.reset_undo = None;
                true
            }
            Msg::ResetMorph => {
                self.copied_morph = false;
                true
            }
            Msg::TriggerInstall => {
                if let Some(ref prompt_ev) = self.deferred_prompt {
                    let _ = js_sys::Reflect::get(prompt_ev, &JsValue::from_str("prompt"))
                        .and_then(|func| {
                            if func.is_function() {
                                let func_obj = func.dyn_into::<js_sys::Function>()?;
                                let _ = func_obj.call0(prompt_ev);
                            }
                            Ok(JsValue::UNDEFINED)
                        });
                    self.deferred_prompt = None;
                }
                true
            }
            Msg::InstallPromptAvailable(ev) => {
                self.deferred_prompt = Some(ev);
                true
            }
            Msg::AppInstalled => {
                self.deferred_prompt = None;
                self.show_toast(ctx, "感謝安裝！現在可以從桌面開啟", false);
                true
            }
            Msg::Tour(msg) => self.update_tour(ctx, msg),
            Msg::DismissHistoryCoach => {
                self.history_coach_dismissed = true;
                let _ = LocalStorage::set("medgen_history_coach_seen", true);
                true
            }
            Msg::DismissAutoCopyCoach => {
                self.autocopy_coach_dismissed = true;
                let _ = LocalStorage::set("medgen_autocopy_coach_seen", true);
                true
            }
            Msg::Editor(msg) => {
                let changed = self.update_editor(ctx, msg);
                if self.editor.is_none() && std::mem::take(&mut self.auto_copy_deferred) {
                    self.schedule_auto_copy(ctx);
                    return true;
                }
                changed
            }
        }
    }

    fn rendered(&mut self, _ctx: &Context<Self>, first_render: bool) {
        if first_render {
            if let Some(input) = self.name_ref.cast::<web_sys::HtmlInputElement>() {
                for (event, listener) in [
                    ("compositionstart", &self.composition_start_listener),
                    ("compositionend", &self.composition_end_listener),
                ] {
                    let _ = input.add_event_listener_with_callback(event, listener.as_ref().unchecked_ref());
                }
            }
        }

        if let Some(focus) = self.editor_focus_last.take() {
            let selector = match focus {
                EditorFocus::Row => ".editor-rows .editor-row:last-child .editor-input",
                EditorFocus::Group => ".editor-groups .editor-row:last-child .editor-input",
            };
            if let Some(input) = web_sys::window()
                .and_then(|w| w.document())
                .and_then(|d| d.query_selector(selector).ok().flatten())
                .and_then(|el| el.dyn_into::<web_sys::HtmlInputElement>().ok())
            {
                // Focusing scrolls the overflowed list to the new row too.
                let _ = input.focus();
            }
        }

        if let Some(idx) = self.tutorial_step {
            if self.tutorial_scrolled_step != Some(idx) {
                self.tutorial_scrolled_step = Some(idx);
                let target_id = TUTORIAL_STEPS
                    .get(idx)
                    .and_then(|step| step.target_id(is_desktop_viewport()));
                if let Some(id) = target_id {
                    if let Some(el) = web_sys::window()
                        .and_then(|w| w.document())
                        .and_then(|d| d.get_element_by_id(id))
                    {
                        let opts = web_sys::ScrollIntoViewOptions::new();
                        opts.set_behavior(web_sys::ScrollBehavior::Smooth);
                        // Centered rather than Start: the panel now renders as
                        // part of the target (nested below/above it), so it
                        // extends past the target's own box and Start could
                        // leave it hanging off the bottom of the viewport.
                        opts.set_block(web_sys::ScrollLogicalPosition::Center);
                        el.scroll_into_view_with_scroll_into_view_options(&opts);
                    }
                }
            }
        }

        if !first_render && !self.focus_name_pending {
            return;
        }
        self.focus_name_pending = false;

        // Fields stay interactive during the tour, but grabbing real keyboard
        // focus out from under whatever the user is looking at just because
        // this happens to be the first render (the tour can auto-launch on
        // that very frame) would still be rude — the demo drives the name
        // field's value directly without needing focus.
        if self.tutorial_step.is_some() || !is_desktop_viewport() {
            return;
        }

        if let Some(input) = self.name_ref.cast::<web_sys::HtmlInputElement>() {
            // `focus()` on the already-focused element fires no event, so only
            // arm the suppression when one is actually coming — otherwise the
            // flag would go stale and eat the user's next real focus.
            let node: &web_sys::Node = input.as_ref();
            let already_focused = web_sys::window()
                .and_then(|w| w.document())
                .and_then(|d| d.active_element())
                .is_some_and(|el| el.is_same_node(Some(node)));

            if !already_focused {
                self.suppress_focus_suggestions = true;
                let _ = input.focus();
            }
        }
    }

    fn view(&self, ctx: &Context<Self>) -> Html {
        self.view_app(ctx)
    }
}

impl App {
    /// 顯示一則提示並排程自動關閉。
    fn show_toast(&mut self, ctx: &Context<Self>, message: impl Into<String>, is_error: bool) {
        self.toast = Some(ToastState { message: message.into(), is_error, undo: false });
        self.schedule_toast_clear(ctx);
    }

    /// 目前表單的完整快照。
    fn snapshot(&self) -> FormSnapshot {
        FormSnapshot {
            name: self.applicant_name.clone(),
            category: self.selected_category.clone(),
            category_alt: self.category_alt,
            items: self.selected_items.clone(),
            group_tab: self.selected_group_tab.clone(),
            checked_docs: self.checked_docs.clone(),
        }
    }

    fn restore(&mut self, snap: FormSnapshot) {
        self.committed_name = snap.name.trim().to_string();
        self.name_trail = NameTrail::default();
        self.applicant_name = snap.name;
        self.selected_category = snap.category;
        self.category_alt = snap.category_alt;
        self.selected_items = snap.items;
        self.selected_group_tab = snap.group_tab;
        self.checked_docs = snap.checked_docs;
    }

    /// 以目前表單產生主旨；見 get_generated_text。
    fn generated_text(&self, placeholder_mode: bool) -> (String, bool) {
        get_generated_text(
            &self.applicant_name,
            &self.selected_category,
            &self.selected_items,
            &self.categories,
            &self.items,
            placeholder_mode,
            self.category_alt,
        )
    }

    /// Takes the name field's current value as final (not mid-composition) and
    /// starts a new case if it now names somebody else.
    fn commit_name(&mut self, replaced: bool) {
        let new = self.applicant_name.trim().to_string();
        let old = std::mem::replace(&mut self.committed_name, new);
        if is_new_applicant(&old, &self.committed_name, replaced) {
            self.begin_case();
        }
    }

    /// Another applicant is at the counter: the 應備文件 ticked for the last
    /// one say nothing about this one's papers, and their 複製紀錄 entry is
    /// final.
    fn begin_case(&mut self) {
        self.checked_docs.clear();
        self.name_trail = NameTrail::default();
    }

    /// 最近使用 names offered under the name field for what is typed so far.
    fn name_suggestions(&self) -> Vec<String> {
        let typed = self.applicant_name.trim();
        recent_names(&self.copy_history)
            .into_iter()
            .filter(|name| typed.is_empty() || (name.contains(typed) && name != typed))
            .collect()
    }

    /// Records are kept for the day only; a page left open overnight has to
    /// drop yesterday's itself.
    fn drop_expired_history(&mut self) {
        if prune_history(&mut self.copy_history, js_sys::Date::now() as u64) {
            save_history(&self.copy_history);
        }
    }

    /// Arm (or re-arm) the debounced auto-copy after any edit to the three
    /// fields. Dropping the previous `Timeout` cancels it, so the copy only
    /// runs once the user has stopped for `AUTO_COPY_DELAY_MS` — otherwise
    /// every ticked item would land on the clipboard in turn.
    fn schedule_auto_copy(&mut self, ctx: &Context<Self>) {
        self.schedule_auto_copy_after(ctx, AUTO_COPY_DELAY_MS);
    }

    fn schedule_auto_copy_after(&mut self, ctx: &Context<Self>, ms: u32) {
        self.auto_copy_timeout = None;
        // `compositionend` arms it again.
        if self.tutorial_step.is_some() || self.composing {
            return;
        }

        let (text, is_complete) = self.generated_text(false);
        if !is_complete || text == self.last_copied_text {
            return;
        }

        let link = ctx.link().clone();
        self.auto_copy_timeout = Some(Timeout::new(ms, move || {
            link.send_message(Msg::AutoCopy);
        }));
    }

    /// Copies the finished text now, ending any debounce.
    fn start_auto_copy(&mut self, ctx: &Context<Self>) {
        self.auto_copy_timeout = None;
        // Same rule as Msg::CopyText: nothing reaches the clipboard while the
        // tour owns the fields. close_tour re-arms this.
        if self.tutorial_step.is_some() || self.composing {
            return;
        }
        // Re-check: the debounce may have been armed before a later edit made
        // the form incomplete again.
        let (text, is_complete) = self.generated_text(false);
        if !is_complete || text == self.last_copied_text || self.auto_copy_in_flight.as_ref() == Some(&text) {
            return;
        }
        if self.editor.is_some() {
            self.auto_copy_deferred = true;
            return;
        }

        self.auto_copy_in_flight = Some(text.clone());
        let link = ctx.link().clone();
        wasm_bindgen_futures::spawn_local(async move {
            // No error toast — browsers that require a user gesture reject
            // this every time, and a toast per edit would be noise. Instead
            // the status turns amber and offers a 複製主旨 button (see
            // AutoCopyFailed).
            match copy_to_clipboard_async(text.clone()).await {
                Ok(_) => link.send_message(Msg::AutoCopySuccess(text)),
                Err(_) => link.send_message(Msg::AutoCopyFailed(text)),
            }
        });
    }

    /// Notes what the clipboard now holds and writes it into 複製紀錄 (which
    /// 最近使用 is read from). Both copy paths call this. The name is read off
    /// the text, not the form: a re-copy from 複製紀錄 lands here too and may
    /// belong to someone else. Returns whether it replaced the newest entry.
    fn record_copy(&mut self, text: &str, auto: bool) -> bool {
        self.last_copied_text = text.to_string();
        self.last_copied_at = local_hhmm();
        let name = case_name(text);
        if name.is_empty() {
            return false;
        }
        // The form may have moved on to someone else while the browser was
        // writing; that copy then isn't part of the current name edit.
        let same_case = !is_new_applicant(name, &self.committed_name, false);
        let now = js_sys::Date::now() as u64;
        let replaced = upsert_history(&mut self.copy_history, &mut self.name_trail, text, now, auto && same_case);
        prune_history(&mut self.copy_history, now);
        save_history(&self.copy_history);
        replaced
    }

    /// Brief bounce on the clipboard status after any successful copy.
    fn bump_status(&mut self, ctx: &Context<Self>) {
        self.copied_morph = true;
        let link = ctx.link().clone();
        self.morph_timeout = Some(Timeout::new(1600, move || {
            link.send_message(Msg::ResetMorph);
        }));
    }

    fn schedule_toast_clear(&mut self, ctx: &Context<Self>) {
        self.schedule_toast_clear_after(ctx, TOAST_MS);
    }

    fn schedule_toast_clear_after(&mut self, ctx: &Context<Self>, ms: u32) {
        let link = ctx.link().clone();
        self.toast_timeout = Some(Timeout::new(ms, move || {
            link.send_message(Msg::HideToast);
        }));
    }
}

fn main() {
    yew::Renderer::<App>::new().render();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_on_and_backspacing_keep_the_case() {
        for (old, new) in [
            ("", "王"),
            ("王", "王小明"),
            ("王小明", "王小"),
            ("王小明", "王小明"),
            // A character removed from, then put into, the middle.
            ("王曉明", "王明"),
            ("王明", "王小明"),
            ("王小明", " 王小明 "),
        ] {
            assert!(!is_new_applicant(old, new, false), "{old} -> {new}");
        }
    }

    #[test]
    fn clearing_or_switching_the_name_starts_a_new_case() {
        assert!(is_new_applicant("王小明", "", false));
        assert!(is_new_applicant("王小明", "  ", false));
        assert!(is_new_applicant("王小明", "李大華", false));
        assert!(is_new_applicant("王小明", "王大華", false));
    }

    #[test]
    fn overwriting_the_whole_name_starts_a_new_case() {
        assert!(is_new_applicant("王明", "王明華", true));
        assert!(is_new_applicant("王小明", "王明", true));
        // Completing a lone surname, or nothing at all, does not.
        assert!(!is_new_applicant("王", "王小明", true));
        assert!(!is_new_applicant("", "王小明", true));
        assert!(!is_new_applicant("王小明", "王小明", true));
        assert!(is_new_applicant("王", "李大華", true));
    }

    fn line(name: &str) -> String {
        format!("{name}申辦護理師執業登記")
    }

    /// Records `names` as auto-copies within one name edit.
    fn auto_copies(list: &mut Vec<HistoryEntry>, trail: &mut NameTrail, names: &[&str]) {
        for name in names {
            upsert_history(list, trail, &line(name), 0, true);
        }
    }

    fn names(list: &[HistoryEntry]) -> Vec<&str> {
        list.iter().map(|e| case_name(&e.text)).collect()
    }

    #[test]
    fn pausing_mid_name_leaves_one_entry() {
        let (mut list, mut trail) = (Vec::new(), NameTrail::default());
        auto_copies(&mut list, &mut trail, &["王", "王小", "王小明"]);
        assert_eq!(names(&list), ["王小明"]);
        auto_copies(&mut list, &mut trail, &["王小明明", "王小明"]);
        assert_eq!(names(&list), ["王小明"]);
    }

    #[test]
    fn another_applicant_with_a_longer_name_is_kept_apart() {
        let (mut list, mut trail) = (Vec::new(), NameTrail::default());
        auto_copies(&mut list, &mut trail, &["王明"]);
        trail = NameTrail::default(); // 清除重填
        auto_copies(&mut list, &mut trail, &["王明華"]);
        assert_eq!(names(&list), ["王明華", "王明"]);
    }

    #[test]
    fn a_manual_copy_is_never_taken_for_a_partial_name() {
        let (mut list, mut trail) = (Vec::new(), NameTrail::default());
        upsert_history(&mut list, &mut trail, &line("王明"), 0, false);
        auto_copies(&mut list, &mut trail, &["王明華"]);
        assert_eq!(names(&list), ["王明華", "王明"]);
    }

    #[test]
    fn backspacing_on_to_the_next_applicant_keeps_the_finished_entry() {
        let (mut list, mut trail) = (Vec::new(), NameTrail::default());
        auto_copies(&mut list, &mut trail, &["陳大文", "陳", "陳小華"]);
        assert_eq!(names(&list), ["陳小華", "陳大文"]);

        let (mut list, mut trail) = (Vec::new(), NameTrail::default());
        auto_copies(&mut list, &mut trail, &["歐陽大文", "歐陽", "歐陽小華"]);
        assert_eq!(names(&list), ["歐陽小華", "歐陽大文"]);
    }

    #[test]
    fn revising_the_same_applicant_replaces_the_entry() {
        let (mut list, mut trail) = (Vec::new(), NameTrail::default());
        assert!(!upsert_history(&mut list, &mut trail, &line("李四"), 0, true));
        assert!(upsert_history(&mut list, &mut trail, "李四申辦護理師停業", 1, true));
        assert_eq!(list, [HistoryEntry { text: "李四申辦護理師停業".to_string(), time: 1 }]);
    }

    #[test]
    fn recopying_an_older_entry_moves_it_to_the_top() {
        let (mut list, mut trail) = (Vec::new(), NameTrail::default());
        for name in ["甲一", "乙二"] {
            upsert_history(&mut list, &mut trail, &line(name), 0, false);
        }
        upsert_history(&mut list, &mut trail, &line("甲一"), 0, false);
        assert_eq!(names(&list), ["甲一", "乙二"]);
    }
}
