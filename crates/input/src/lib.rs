use std::collections::BTreeMap;

use gpui::{App, KeyBinding, actions};
use ui::{
    Activate, Backspace, BackspaceToStart, BackspaceWord, CHART_CONTEXT, CONTROL_CONTEXT, Copy,
    Cut, Delete, DeleteToEnd, DeleteWord, Deselect, Dismiss, End, FORM_CONTEXT, Home,
    INPUT_CONTEXT, Left, MENU_CONTEXT, MoveRowDown, MoveRowUp, NextField, PageDown, PageUp, Paste,
    PreviousField, Remove, Right, SLIDER_CONTEXT, SelectAll, SelectAllRows, SelectEnd, SelectFirst,
    SelectHome, SelectLast, SelectLeft, SelectNext, SelectPrevious, SelectRight, SelectWordLeft,
    SelectWordRight, ShowCharacterPalette, Space, Submit, TABLE_CONTEXT, WordLeft, WordRight,
};

mod shortcuts;
mod throttle;

pub use shortcuts::{
    SUMMON, Section, Shortcut, SystemKey, assign, clear, keystroke_of, reset, shortcut, shortcuts,
    shown, types,
};
pub use throttle::Throttle;

actions!(
    sonora,
    [
        Quit,
        SignOut,
        Refresh,
        TogglePlayback,
        SongPrevious,
        SongNext,
        VolumeUp,
        VolumeDown,
        SeekBack,
        SeekForward,
        ToggleShuffle,
        ToggleRepeat,
        CycleRepeat,
        NavigateBack,
        NavigateForward,
        OpenFilter,
        OpenSearch,
        OpenSettings,
        OpenMiniPlayer,
        ShowMainWindow,
        OpenHome,
        OpenHistory,
        OpenSongs,
        OpenAlbums,
        OpenArtists,
        OpenPlaylists,
        OpenRadio,
        ToggleFullscreen,
        ToggleQueue,
        ToggleLyrics,
        ToggleSidebar,
        TogglePowerbar,
        PowerbarDetails,
        PowerbarQueue,
        SearchQueue,
        ShowMembers,
        ToggleMembers,
        ToggleComments,
        ToggleFriends,
        ToggleNowPlaying,
        MoveItemBack,
        MoveItemOn,
        MoveItemUp,
        MoveItemDown,
        CloseWindow,
        MinimizeWindow,
        ZoomWindow,
        ToggleWindowFullscreen,
        Hide,
        HideOthers,
        ShowAll,
        IncreaseFontSize,
        DecreaseFontSize,
        ResetFontSize,
        Undo,
        Redo,
        ZoomIn,
        ZoomOut,
        ZoomReset,
        HoldRecord
    ]
);

pub const WORKSPACE_CONTEXT: &str = "Workspace";
/// The context of the cover viewer, open above an album, playlist or artist page.
pub const COVER_VIEWER_CONTEXT: &str = "CoverViewer";
pub const SEARCH_CONTEXT: &str = "Search";
pub const HOLD_CONTEXT: &str = "Hold";
pub const POWERBAR_CONTEXT: &str = "Powerbar";
/// The context of an open list of checkboxes, where Space ticks the row under the cursor and
/// Enter keeps what is ticked.
pub const CHECKLIST_CONTEXT: &str = "Checklist";
/// The context of the open page filter, the field `/` drops into. The keys a single-line field
/// has no use for walk the list the page shows, so what the query narrowed can be picked and
/// played without the query being left behind.
pub const FILTER_CONTEXT: &str = "Filter";
pub const KNOB_CONTEXT: &str = "Knob";
pub const TURNTABLE_CONTEXT: &str = "Turntable";
pub const PANELS_CONTEXT: &str = "Panels";
pub const PANEL_ITEMS_CONTEXT: &str = "PanelItems";

/// Every key binding, in precedence order: GPUI prefers the deepest matching context and,
/// within one, the binding registered last, so the macOS set at the end overrides the shared one.
/// The shortcuts come before the shared set so that a key the page takes for a list, such as
/// Up and Down, keeps the list's binding when both match. Once the list lets the key go, GPUI
/// tries the next binding, which is how the arrow keys reach the volume and seek shortcuts.
/// `overrides` holds the keys the user chose for shortcuts under Settings, Keybinds, by
/// shortcut id. A shortcut missing from it keeps its defaults, and an empty list unbinds it.
pub fn bindings(overrides: &BTreeMap<String, Vec<String>>, cx: &App) -> Vec<KeyBinding> {
    let mut bindings = shortcuts::bindings(overrides, cx);
    bindings.extend(shared());
    if cfg!(target_os = "macos") {
        bindings.extend(macos());
    }
    bindings
}

/// Where the keys walk the list a page shows: on the page itself, away from any text field,
/// menu, form, table or search of its own, each of which answers them first.
fn browsing() -> String {
    format!(
        "{WORKSPACE_CONTEXT} && !{INPUT_CONTEXT} && !{MENU_CONTEXT} && !{FORM_CONTEXT} && !{TABLE_CONTEXT} && !{SEARCH_CONTEXT} && !{HOLD_CONTEXT}"
    )
}

/// The fixed bindings every platform gets: quitting, equalizer undo, lists, menus, search, forms
/// and text editing. Both `cmd-` and `ctrl-` are registered for each shortcut.
fn shared() -> Vec<KeyBinding> {
    let editing = Some(INPUT_CONTEXT);
    let away_from_text = format!("{WORKSPACE_CONTEXT} && !{INPUT_CONTEXT}");
    let table = Some(TABLE_CONTEXT);
    let form = Some(FORM_CONTEXT);
    let menu = Some(MENU_CONTEXT);
    let search = Some(SEARCH_CONTEXT);
    let filter = Some(FILTER_CONTEXT);
    let chart = Some(CHART_CONTEXT);
    let browsing = browsing();
    let results = format!("{SEARCH_CONTEXT} && !{INPUT_CONTEXT}");
    let typing = format!("{SEARCH_CONTEXT} > {INPUT_CONTEXT}");
    let arranging =
        format!("{PANELS_CONTEXT} && !{INPUT_CONTEXT} && !{MENU_CONTEXT} && !{FORM_CONTEXT}");

    vec![
        KeyBinding::new("down", SelectNext, table),
        KeyBinding::new("up", SelectPrevious, table),
        KeyBinding::new("shift-down", SelectNext, table),
        KeyBinding::new("shift-up", SelectPrevious, table),
        KeyBinding::new("pagedown", PageDown, table),
        KeyBinding::new("pageup", PageUp, table),
        KeyBinding::new("shift-pagedown", PageDown, table),
        KeyBinding::new("shift-pageup", PageUp, table),
        KeyBinding::new("home", SelectFirst, table),
        KeyBinding::new("end", SelectLast, table),
        KeyBinding::new("shift-home", SelectFirst, table),
        KeyBinding::new("shift-end", SelectLast, table),
        KeyBinding::new("cmd-a", SelectAllRows, table),
        KeyBinding::new("ctrl-a", SelectAllRows, table),
        KeyBinding::new("enter", Activate, table),
        KeyBinding::new("delete", Remove, table),
        KeyBinding::new("escape", Deselect, table),
        KeyBinding::new("alt-up", MoveRowUp, table),
        KeyBinding::new("alt-down", MoveRowDown, table),
        KeyBinding::new("down", SelectNext, Some(&browsing)),
        KeyBinding::new("up", SelectPrevious, Some(&browsing)),
        KeyBinding::new("shift-down", SelectNext, Some(&browsing)),
        KeyBinding::new("shift-up", SelectPrevious, Some(&browsing)),
        KeyBinding::new("pagedown", PageDown, Some(&browsing)),
        KeyBinding::new("pageup", PageUp, Some(&browsing)),
        KeyBinding::new("shift-pagedown", PageDown, Some(&browsing)),
        KeyBinding::new("shift-pageup", PageUp, Some(&browsing)),
        KeyBinding::new("home", SelectFirst, Some(&browsing)),
        KeyBinding::new("end", SelectLast, Some(&browsing)),
        KeyBinding::new("shift-home", SelectFirst, Some(&browsing)),
        KeyBinding::new("shift-end", SelectLast, Some(&browsing)),
        KeyBinding::new("cmd-a", SelectAllRows, Some(&browsing)),
        KeyBinding::new("ctrl-a", SelectAllRows, Some(&browsing)),
        KeyBinding::new("enter", Activate, Some(&browsing)),
        KeyBinding::new("delete", Remove, Some(&browsing)),
        KeyBinding::new("escape", Deselect, Some(&browsing)),
        KeyBinding::new("tab", NextField, Some(&browsing)),
        KeyBinding::new("shift-tab", PreviousField, Some(&browsing)),
        KeyBinding::new("left", SelectPrevious, chart),
        KeyBinding::new("right", SelectNext, chart),
        KeyBinding::new("home", SelectFirst, chart),
        KeyBinding::new("end", SelectLast, chart),
        KeyBinding::new("enter", Activate, chart),
        KeyBinding::new("down", SelectNext, filter),
        KeyBinding::new("up", SelectPrevious, filter),
        KeyBinding::new("shift-down", SelectNext, filter),
        KeyBinding::new("shift-up", SelectPrevious, filter),
        KeyBinding::new("pagedown", PageDown, filter),
        KeyBinding::new("pageup", PageUp, filter),
        KeyBinding::new("shift-pagedown", PageDown, filter),
        KeyBinding::new("shift-pageup", PageUp, filter),
        KeyBinding::new("enter", Activate, filter),
        KeyBinding::new("down", SelectNext, search),
        KeyBinding::new("up", SelectPrevious, search),
        KeyBinding::new("left", SelectLeft, Some(&results)),
        KeyBinding::new("right", SelectRight, Some(&results)),
        KeyBinding::new("enter", Activate, Some(&results)),
        KeyBinding::new("shift-enter", SearchQueue, Some(&results)),
        KeyBinding::new("escape", Deselect, Some(&results)),
        KeyBinding::new("enter", Submit, Some(&typing)),
        KeyBinding::new("shift-enter", SearchQueue, Some(&typing)),
        KeyBinding::new("down", SelectNext, menu),
        KeyBinding::new("up", SelectPrevious, menu),
        KeyBinding::new("tab", SelectNext, menu),
        KeyBinding::new("shift-tab", SelectPrevious, menu),
        KeyBinding::new("enter", Submit, menu),
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("ctrl-q", Quit, None),
        KeyBinding::new("down", SelectNext, Some(POWERBAR_CONTEXT)),
        KeyBinding::new("up", SelectPrevious, Some(POWERBAR_CONTEXT)),
        KeyBinding::new("enter", Submit, Some(POWERBAR_CONTEXT)),
        KeyBinding::new("shift-enter", PowerbarQueue, Some(POWERBAR_CONTEXT)),
        KeyBinding::new("ctrl-enter", PowerbarDetails, Some(POWERBAR_CONTEXT)),
        KeyBinding::new("cmd-enter", PowerbarDetails, Some(POWERBAR_CONTEXT)),
        KeyBinding::new("cmd-z", Undo, Some(&away_from_text)),
        KeyBinding::new("ctrl-z", Undo, Some(&away_from_text)),
        KeyBinding::new("shift-cmd-z", Redo, Some(&away_from_text)),
        KeyBinding::new("shift-ctrl-z", Redo, Some(&away_from_text)),
        KeyBinding::new("ctrl-y", Redo, Some(&away_from_text)),
        KeyBinding::new("escape", Dismiss, Some(WORKSPACE_CONTEXT)),
        KeyBinding::new("backspace", Backspace, editing),
        KeyBinding::new("ctrl-backspace", BackspaceWord, editing),
        KeyBinding::new("delete", Delete, editing),
        KeyBinding::new("ctrl-delete", DeleteWord, editing),
        KeyBinding::new("left", Left, editing),
        KeyBinding::new("right", Right, editing),
        KeyBinding::new("ctrl-left", WordLeft, editing),
        KeyBinding::new("ctrl-right", WordRight, editing),
        KeyBinding::new("shift-left", SelectLeft, editing),
        KeyBinding::new("shift-right", SelectRight, editing),
        KeyBinding::new("shift-ctrl-left", SelectWordLeft, editing),
        KeyBinding::new("shift-ctrl-right", SelectWordRight, editing),
        KeyBinding::new("home", Home, editing),
        KeyBinding::new("end", End, editing),
        KeyBinding::new("cmd-left", Home, editing),
        KeyBinding::new("cmd-right", End, editing),
        KeyBinding::new("shift-home", SelectHome, editing),
        KeyBinding::new("shift-end", SelectEnd, editing),
        KeyBinding::new("shift-cmd-left", SelectHome, editing),
        KeyBinding::new("shift-cmd-right", SelectEnd, editing),
        KeyBinding::new("cmd-a", SelectAll, editing),
        KeyBinding::new("ctrl-a", SelectAll, editing),
        KeyBinding::new("cmd-v", Paste, editing),
        KeyBinding::new("ctrl-v", Paste, editing),
        KeyBinding::new("cmd-c", Copy, editing),
        KeyBinding::new("ctrl-c", Copy, editing),
        KeyBinding::new("cmd-x", Cut, editing),
        KeyBinding::new("ctrl-x", Cut, editing),
        KeyBinding::new("ctrl-cmd-space", ShowCharacterPalette, editing),
        KeyBinding::new("space", Space, editing),
        KeyBinding::new("escape", Dismiss, editing),
        KeyBinding::new("enter", Submit, form),
        KeyBinding::new("escape", Dismiss, form),
        KeyBinding::new("tab", NextField, form),
        KeyBinding::new("shift-tab", PreviousField, form),
        KeyBinding::new("space", Activate, Some(CHECKLIST_CONTEXT)),
        KeyBinding::new("enter", Submit, Some(CHECKLIST_CONTEXT)),
        KeyBinding::new("left", SelectLeft, Some(KNOB_CONTEXT)),
        KeyBinding::new("down", SelectLeft, Some(KNOB_CONTEXT)),
        KeyBinding::new("right", SelectRight, Some(KNOB_CONTEXT)),
        KeyBinding::new("up", SelectRight, Some(KNOB_CONTEXT)),
        KeyBinding::new("home", SelectFirst, Some(KNOB_CONTEXT)),
        KeyBinding::new("left", SelectLeft, Some(SLIDER_CONTEXT)),
        KeyBinding::new("down", SelectLeft, Some(SLIDER_CONTEXT)),
        KeyBinding::new("right", SelectRight, Some(SLIDER_CONTEXT)),
        KeyBinding::new("up", SelectRight, Some(SLIDER_CONTEXT)),
        KeyBinding::new("home", SelectFirst, Some(SLIDER_CONTEXT)),
        KeyBinding::new("end", SelectLast, Some(SLIDER_CONTEXT)),
        KeyBinding::new("space", gpui::NoAction {}, Some(CONTROL_CONTEXT)),
        KeyBinding::new("enter", gpui::NoAction {}, Some(CONTROL_CONTEXT)),
        KeyBinding::new("space", gpui::NoAction {}, Some(HOLD_CONTEXT)),
        KeyBinding::new("enter", gpui::NoAction {}, Some(HOLD_CONTEXT)),
        KeyBinding::new("space", HoldRecord, Some(TURNTABLE_CONTEXT)),
        KeyBinding::new("enter", HoldRecord, Some(TURNTABLE_CONTEXT)),
        KeyBinding::new("left", SelectLeft, Some(TURNTABLE_CONTEXT)),
        KeyBinding::new("right", SelectRight, Some(TURNTABLE_CONTEXT)),
        KeyBinding::new("space", gpui::NoAction {}, Some(&arranging)),
        KeyBinding::new("enter", gpui::NoAction {}, Some(&arranging)),
        KeyBinding::new("left", SelectLeft, Some(PANEL_ITEMS_CONTEXT)),
        KeyBinding::new("right", SelectRight, Some(PANEL_ITEMS_CONTEXT)),
        KeyBinding::new("up", SelectPrevious, Some(PANEL_ITEMS_CONTEXT)),
        KeyBinding::new("down", SelectNext, Some(PANEL_ITEMS_CONTEXT)),
        KeyBinding::new("home", SelectFirst, Some(PANEL_ITEMS_CONTEXT)),
        KeyBinding::new("end", SelectLast, Some(PANEL_ITEMS_CONTEXT)),
        KeyBinding::new("delete", Remove, Some(&arranging)),
        KeyBinding::new("backspace", Remove, Some(&arranging)),
        KeyBinding::new("alt-left", MoveItemBack, Some(PANEL_ITEMS_CONTEXT)),
        KeyBinding::new("alt-right", MoveItemOn, Some(PANEL_ITEMS_CONTEXT)),
        KeyBinding::new("alt-up", MoveItemUp, Some(PANEL_ITEMS_CONTEXT)),
        KeyBinding::new("alt-down", MoveItemDown, Some(PANEL_ITEMS_CONTEXT)),
        KeyBinding::new("+", ZoomIn, Some(COVER_VIEWER_CONTEXT)),
        KeyBinding::new("=", ZoomIn, Some(COVER_VIEWER_CONTEXT)),
        KeyBinding::new("-", ZoomOut, Some(COVER_VIEWER_CONTEXT)),
        KeyBinding::new("0", ZoomReset, Some(COVER_VIEWER_CONTEXT)),
    ]
}

/// What a Mac user expects on top of the shared set: the standard window and application
/// shortcuts, and the Cocoa text-field conventions, `alt` for words, `cmd` for the line and the
/// Emacs control keys.
fn macos() -> Vec<KeyBinding> {
    let editing = Some(INPUT_CONTEXT);
    let table = Some(TABLE_CONTEXT);
    let browsing = browsing();

    vec![
        KeyBinding::new("cmd-w", CloseWindow, None),
        KeyBinding::new("cmd-m", MinimizeWindow, None),
        KeyBinding::new("cmd-h", Hide, None),
        KeyBinding::new("alt-cmd-h", HideOthers, None),
        KeyBinding::new("alt-left", WordLeft, editing),
        KeyBinding::new("alt-right", WordRight, editing),
        KeyBinding::new("shift-alt-left", SelectWordLeft, editing),
        KeyBinding::new("shift-alt-right", SelectWordRight, editing),
        KeyBinding::new("alt-backspace", BackspaceWord, editing),
        KeyBinding::new("alt-delete", DeleteWord, editing),
        KeyBinding::new("cmd-backspace", BackspaceToStart, editing),
        KeyBinding::new("cmd-delete", DeleteToEnd, editing),
        KeyBinding::new("cmd-up", Home, editing),
        KeyBinding::new("cmd-down", End, editing),
        KeyBinding::new("shift-cmd-up", SelectHome, editing),
        KeyBinding::new("shift-cmd-down", SelectEnd, editing),
        KeyBinding::new("cmd-up", SelectFirst, table),
        KeyBinding::new("cmd-down", SelectLast, table),
        KeyBinding::new("shift-cmd-up", SelectFirst, table),
        KeyBinding::new("shift-cmd-down", SelectLast, table),
        KeyBinding::new("cmd-up", SelectFirst, Some(&browsing)),
        KeyBinding::new("cmd-down", SelectLast, Some(&browsing)),
        KeyBinding::new("shift-cmd-up", SelectFirst, Some(&browsing)),
        KeyBinding::new("shift-cmd-down", SelectLast, Some(&browsing)),
        KeyBinding::new("ctrl-a", Home, editing),
        KeyBinding::new("ctrl-e", End, editing),
        KeyBinding::new("ctrl-b", Left, editing),
        KeyBinding::new("ctrl-f", Right, editing),
        KeyBinding::new("ctrl-h", Backspace, editing),
        KeyBinding::new("ctrl-d", Delete, editing),
        KeyBinding::new("ctrl-k", DeleteToEnd, editing),
    ]
}

#[cfg(test)]
mod tests {
    use gpui::{KeyContext, Keymap, Keystroke, TestAppContext};

    use super::*;

    #[gpui::test]
    fn the_panels_page_keeps_its_keys_and_leaves_undo_to_the_workspace(cx: &mut TestAppContext) {
        let keymap = Keymap::new(cx.update(|cx| bindings(&BTreeMap::new(), cx)));
        let first = |key: &'static str, contexts: &[&'static str]| {
            let stack: Vec<KeyContext> = contexts
                .iter()
                .map(|context| KeyContext::parse(context).unwrap())
                .collect();
            let (found, _) = keymap.bindings_for_input(&[Keystroke::parse(key).unwrap()], &stack);
            found
                .first()
                .map(|binding| binding.action().name().to_owned())
        };
        let name = |action: &dyn gpui::Action| Some(action.name().to_owned());
        let page = [WORKSPACE_CONTEXT, PANELS_CONTEXT];
        let bar = [WORKSPACE_CONTEXT, PANELS_CONTEXT, PANEL_ITEMS_CONTEXT];
        let menu = [WORKSPACE_CONTEXT, PANELS_CONTEXT, MENU_CONTEXT];
        let field = [
            WORKSPACE_CONTEXT,
            PANELS_CONTEXT,
            FORM_CONTEXT,
            INPUT_CONTEXT,
        ];
        for stack in [&page[..], &bar[..]] {
            for key in ["space", "enter"] {
                assert_eq!(first(key, stack), None, "{key}");
            }
            assert_eq!(first("ctrl-z", stack), name(&Undo));
            assert_eq!(first("ctrl-shift-z", stack), name(&Redo));
            assert_eq!(first("tab", stack), name(&NextField));
            assert_eq!(first("delete", stack), name(&Remove));
        }
        assert_eq!(first("ctrl-z", &[WORKSPACE_CONTEXT]), name(&Undo));
        assert_eq!(first("left", &bar), name(&SelectLeft));
        assert_eq!(first("down", &bar), name(&SelectNext));
        assert_eq!(first("alt-left", &bar), name(&MoveItemBack));
        assert_eq!(first("alt-right", &bar), name(&MoveItemOn));
        assert_eq!(first("alt-up", &bar), name(&MoveItemUp));
        assert_eq!(first("alt-down", &bar), name(&MoveItemDown));
        assert_eq!(first("alt-left", &page), name(&NavigateBack));
        assert_eq!(first("enter", &menu), name(&Submit));
        assert_eq!(first("down", &menu), name(&SelectNext));
        assert_eq!(first("delete", &field), name(&Delete));
        assert_eq!(first("space", &field), name(&Space));
        assert_eq!(first("ctrl-z", &field), None);
    }

    #[gpui::test]
    fn space_holds_the_record_there_and_pauses_everywhere_else(cx: &mut TestAppContext) {
        let keymap = Keymap::new(cx.update(|cx| bindings(&BTreeMap::new(), cx)));
        let first = |key: &'static str, contexts: &[&'static str]| {
            let stack: Vec<KeyContext> = contexts
                .iter()
                .map(|context| KeyContext::parse(context).unwrap())
                .collect();
            let (found, _) = keymap.bindings_for_input(&[Keystroke::parse(key).unwrap()], &stack);
            found
                .first()
                .map(|binding| binding.action().name().to_owned())
        };
        let record = [WORKSPACE_CONTEXT, TURNTABLE_CONTEXT];
        let name = |action: &dyn gpui::Action| Some(action.name().to_owned());
        assert_eq!(first("space", &record), name(&HoldRecord));
        assert_eq!(first("enter", &record), name(&HoldRecord));
        assert_eq!(first("left", &record), name(&SelectLeft));
        assert_eq!(first("right", &record), name(&SelectRight));
        assert_eq!(first("ctrl-right", &record), name(&SongNext));
        let control = [WORKSPACE_CONTEXT, CONTROL_CONTEXT];
        for key in ["space", "enter"] {
            assert_eq!(first(key, &control), None, "{key} presses the control");
        }
        assert_eq!(first("tab", &control), name(&NextField));
        let slider = [WORKSPACE_CONTEXT, SLIDER_CONTEXT];
        assert_eq!(first("left", &slider), name(&SelectLeft));
        assert_eq!(first("end", &slider), name(&SelectLast));
        assert_eq!(first("tab", &slider), name(&NextField));
        for key in ["space", "enter"] {
            assert_ne!(
                first(key, &[WORKSPACE_CONTEXT, HOLD_CONTEXT]),
                name(&TogglePlayback),
                "{key}"
            );
        }
        for contexts in [&[WORKSPACE_CONTEXT][..], &[WORKSPACE_CONTEXT, KNOB_CONTEXT]] {
            assert_eq!(first("space", contexts), name(&TogglePlayback));
        }
    }
}
