//! The design rules, once. A static lint (`ljos check`, `qml_lint`), the
//! runtime audit (`ljos audit`, `app_audit`, the BDD steps), the MCP design
//! tools and `docs/design/` all name a rule by the code in [`RULES`] and
//! read its limits from [`limits`], so a finding means the same thing in a
//! terminal, in an agent's answer and in the guideline it links to.
//!
//! A rule's severity is a promise about confidence, not about importance:
//! an `Error` is something the check can tell for certain is wrong for a
//! user, and it fails `ljos check` and `ljos audit`; a `Warning` is very
//! likely wrong and needs a reason to keep (`// ljos-allow(code): why`);
//! a `Hint` is advice.

use serde::Serialize;

pub mod color;
pub mod dtcg;
pub mod fixture;
pub mod limits;
pub mod module;
pub mod motion;
pub mod palette;
pub mod roles;
pub mod scale;
pub mod theme;
pub mod words;

/// How sure a check is that a finding hurts a user.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
    Hint,
}

/// Where a rule can be told: from the source alone, only from the running
/// scene, or from either (the source catches the plain cases early, the
/// scene the rest).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Check {
    Static,
    Runtime,
    Both,
}

/// What part of an interface a rule is about; also the guideline file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Area {
    A11y,
    Color,
    Text,
    Layout,
    Focus,
    Motion,
    Content,
    /// How the application runs: turns that freeze the window, faults,
    /// what failed to load, memory.
    Health,
    /// The rules about the checks themselves (an allow comment).
    Meta,
}

impl Area {
    /// The guideline page under `docs/design/`.
    pub const fn page(self) -> &'static str {
        match self {
            Area::A11y => "accessibility.md",
            Area::Color => "color.md",
            Area::Text => "typography.md",
            Area::Layout => "layout.md",
            Area::Focus => "interaction.md",
            Area::Motion => "motion.md",
            Area::Content => "content.md",
            Area::Health => "health.md",
            Area::Meta => "README.md",
        }
    }
}

/// One rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Rule {
    /// What a finding is tagged with: `[motion-ease-in-enter]`.
    pub code: &'static str,
    pub area: Area,
    pub severity: Severity,
    pub check: Check,
    /// What is wrong where the rule finds something.
    pub rule: &'static str,
    /// What to write so that it no longer is.
    pub fix: &'static str,
}

impl Rule {
    /// The guideline section: `docs/design/<page>#<code>`.
    pub fn guide(&self) -> String {
        format!("docs/design/{}#{}", self.area.page(), self.code)
    }
}

/// The rule with this code.
pub fn rule(code: &str) -> Option<&'static Rule> {
    RULES.iter().find(|r| r.code == code)
}

const fn r(
    code: &'static str,
    area: Area,
    severity: Severity,
    check: Check,
    rule: &'static str,
    fix: &'static str,
) -> Rule {
    Rule {
        code,
        area,
        severity,
        check,
        rule,
        fix,
    }
}

use Area::*;
use Check::*;
use Severity::*;

/// Every rule. The order is the order of the guidelines.
pub const RULES: &[Rule] = &[
    // Accessibility: the rules `ljos check` and the audit had before this
    // table; their codes do not change.
    r(
        "a11y-unnamed-interactive",
        A11y,
        Error,
        Both,
        "Something reacts to a click, a tap or a key and has no accessible name.",
        "Set `Accessible.name` (and `Accessible.role` on a plain item), or `Accessible.ignored: true` if it is decoration.",
    ),
    r(
        "a11y-unnamed-icon-button",
        A11y,
        Error,
        Both,
        "A button shows only an icon and has no `text`, `action` or accessible name.",
        "Give it `text` with `display: AbstractButton.IconOnly`, or `Accessible.name`.",
    ),
    r(
        "a11y-unnamed-image",
        A11y,
        Warning,
        Both,
        "An image is neither named nor left out of the accessibility tree.",
        "Set `Accessible.name`, or `Accessible.ignored: true` if it is decoration.",
    ),
    r(
        "a11y-duplicate-name",
        A11y,
        Warning,
        Runtime,
        "Two actionable siblings have the same accessible name.",
        "Name each by what it does (`Retry upload`, not `Retry`).",
    ),
    r(
        "a11y-ambiguous-name",
        A11y,
        Warning,
        Runtime,
        "Two actionable items in one window share a name but do different things.",
        "Name each by what it acts on (`More options for Commit`).",
    ),
    r(
        "a11y-icon-button-no-tooltip",
        A11y,
        Warning,
        Both,
        "A button shows only an icon and has no tooltip, so a sighted user cannot learn what it does.",
        "Set `ToolTip.text` (and `ToolTip.visible: hovered`), using the same words as its name.",
    ),
    r(
        "a11y-target-size",
        A11y,
        Error,
        Runtime,
        "A pointer target is smaller than the minimum for the platform and has no spacing to make up for it.",
        "Grow the target (not the drawing): `implicitWidth`/`implicitHeight`, padding, or a larger `MouseArea` around the visual.",
    ),
    r(
        "a11y-tab-trap",
        A11y,
        Error,
        Runtime,
        "Tab walks into a part of the interface and cannot leave it.",
        "Let Tab and Shift+Tab leave the part; a modal popup keeps focus but closes on Escape.",
    ),
    r(
        "a11y-tab-unreachable",
        A11y,
        Error,
        Runtime,
        "Something the pointer can operate is never reached by Tab.",
        "Use a control, or set `activeFocusOnTab: true` and handle `Keys.onReturnPressed`/`onSpacePressed`.",
    ),
    r(
        "a11y-set-size",
        A11y,
        Warning,
        Runtime,
        "A row of a virtualised list does not tell its position in the list.",
        "Use a view's delegate; it tells `position_in_set` and `size_of_set` itself.",
    ),
    r(
        "a11y-hidden-exposed",
        A11y,
        Error,
        Runtime,
        "An item the user cannot see (hidden by opacity, size or clipping) is still in the accessibility tree.",
        "Hide it with `visible: false`, or set `Accessible.ignored` while it cannot be seen.",
    ),
    r(
        "a11y-current-unmarked",
        A11y,
        Warning,
        Runtime,
        "The current or selected item of a list, menu or combo box popup looks like the others.",
        "Mark it with a check, an indicator or a highlight with 3:1 against its neighbours, and set `highlighted` or `checked` so it is exposed.",
    ),
    r(
        "a11y-name-mismatch",
        A11y,
        Warning,
        Both,
        "A control's accessible name does not contain the text it shows, so someone who speaks what they see cannot reach it (WCAG 2.2 2.5.3).",
        "Start `Accessible.name` with the visible text, or leave it unset so the control names itself from its `text`.",
    ),
    r(
        "a11y-ignored-focusable",
        A11y,
        Error,
        Both,
        "An item left out of the accessibility tree (`Accessible.ignored: true`) takes keyboard focus or holds a control, so focus lands where a screen reader says nothing.",
        "Set `Accessible.ignored` only on decoration; leave it off anything a user can operate and off what holds it.",
    ),
    r(
        "a11y-nested-interactive",
        A11y,
        Warning,
        Both,
        "A control sits inside another item that also reacts to a click or a key, so the pointer, Tab and a screen reader disagree about which one acts.",
        "Put the two side by side, or make the outer one a plain container with no handler of its own.",
    ),
    r(
        "a11y-unnamed-dialog",
        A11y,
        Warning,
        Both,
        "A dialog or modal popup has no title and no accessible name, so a screen reader announces only that a dialog opened.",
        "Set `title` on a `Dialog`, or `Accessible.name` on a `Popup`, saying what it is for.",
    ),
    r(
        "a11y-placeholder-label",
        A11y,
        Warning,
        Static,
        "A text field is told apart only by its placeholder, which is gone as soon as one types (WCAG 2.2 3.3.2).",
        "Name it: `Accessible.name`, or a `Label` beside it with the same words.",
    ),
    r(
        "a11y-live-status",
        A11y,
        Hint,
        Runtime,
        "A text the application calls a status, toast or error changes and is not marked as a status, so a screen reader never says it changed.",
        "Set `Accessible.role: Accessible.StatusBar`, or `Accessible.AlertMessage` for what must be heard at once.",
    ),
    // Colour.
    r(
        "color-text-contrast",
        Color,
        Error,
        Both,
        "Text does not stand out enough from what is behind it (WCAG 2.2 1.4.3), in at least one colour scheme or contrast setting.",
        "Take text and surface from one palette or token pair made for each other (`palette.text` on `palette.base`), never a tint of the surface.",
    ),
    r(
        "color-nontext-contrast",
        Color,
        Warning,
        Runtime,
        "A boundary, icon, focus ring or state indicator a user needs stands out less than 3:1 from what is next to it (WCAG 2.2 1.4.11).",
        "Use the palette's border or `mid` roles for edges and the text colour for icons.",
    ),
    r(
        "color-state-only",
        Color,
        Warning,
        Runtime,
        "A control's states (on and off, selected or not) differ only by hue or tint, or do not differ at all.",
        "Change shape, fill, an icon or weight as well, and say the state in its accessible name or state.",
    ),
    r(
        "color-literal",
        Color,
        Hint,
        Static,
        "A colour is written as a literal in a component rather than taken from the palette or a theme.",
        "Read `palette.*`, the style's attached colours, or a theme singleton, so dark mode and high contrast follow.",
    ),
    r(
        "color-scheme-ignored",
        Color,
        Warning,
        Static,
        "A component draws its own surfaces with fixed colours and no binding to the palette or colour scheme, so one scheme will be unreadable.",
        "Bind colours to `palette.*` or to `Application.styleHints.colorScheme`.",
    ),
    r(
        "color-translucent-surface",
        Color,
        Warning,
        Runtime,
        "A popup, menu or dialog lets the content behind it show through enough to compete with its own text.",
        "Make the surface opaque (alpha at least the limit), or put a blur behind it.",
    ),
    r(
        "color-surface-merge",
        Color,
        Warning,
        Runtime,
        "A floating or adjacent surface is drawn in nearly the colour behind it, with no border or shadow, so its edge cannot be seen.",
        "Raise it a step on the surface scale, or give it a border or a shadow.",
    ),
    r(
        "color-semantic-hue",
        Color,
        Hint,
        Runtime,
        "A control or message that says it destroys, failed or succeeded is drawn in the hue that means the opposite: a destructive action in green, a success in red.",
        "Draw destructive actions and errors in the error colour and successes in the success colour, and say it in words too.",
    ),
    r(
        "color-accent-weight",
        Color,
        Hint,
        Runtime,
        "The accent colour covers more than the limit's share of the window, or more than one button on one surface is highlighted, so nothing stands out.",
        "Keep the accent for the one most important action and for state; draw the rest on the surface colours.",
    ),
    // Text.
    r(
        "text-clipped",
        Text,
        Error,
        Runtime,
        "Text is cut off, by its parent's clip, a sibling or the window edge, without eliding or wrapping, at some font scale or window size.",
        "Let the text wrap (`wrapMode`) or elide (`elide`, and keep the full text reachable), and let its container grow with `implicitHeight`.",
    ),
    r(
        "text-elided-hidden",
        Text,
        Warning,
        Runtime,
        "Text is elided and the full text is nowhere a user can get it.",
        "Show the full text in a `ToolTip` while elided (`truncated`), or in `Accessible.description`.",
    ),
    r(
        "text-unbounded-dynamic",
        Text,
        Warning,
        Static,
        "Text from a binding sits in a box of bounded width with neither `elide` nor `wrapMode`.",
        "Set `elide: Text.ElideRight` (and a tooltip), or `wrapMode: Text.Wrap`.",
    ),
    r(
        "text-raw-markup",
        Text,
        Warning,
        Runtime,
        "Plain text shows markup or an internal envelope as characters (backticks, `**`, `<tag …>`).",
        "Render it as rich text or Markdown (`textFormat`), or strip the markup before showing it.",
    ),
    r(
        "text-font-literal",
        Text,
        Hint,
        Static,
        "A text item sets `font.family` to a literal, so it stops following the application's font.",
        "Leave `font.family` unset to inherit it, or bind it to the theme's font.",
    ),
    r(
        "text-too-small",
        Text,
        Warning,
        Both,
        "Text is drawn smaller than the smallest size any platform allows for reading.",
        "Use a step of the type scale at or above the limit; set secondary text apart by weight or a muted text colour that still passes contrast, not by size.",
    ),
    r(
        "text-line-length",
        Text,
        Hint,
        Runtime,
        "A paragraph's lines run longer than 80 characters, so the eye loses its place going back to the next line.",
        "Bound the text's width (a maximum width, a column, margins) so lines hold 45 to 75 characters.",
    ),
    // Layout.
    r(
        "layout-offscreen",
        Layout,
        Error,
        Runtime,
        "Something a user can operate lies partly or wholly outside the window, at some window size or font scale, and nothing scrolls it into view.",
        "Give the layout minimum sizes, let it wrap or scroll, or move the control into an overflow menu when space runs out.",
    ),
    r(
        "layout-occluded",
        Layout,
        Error,
        Runtime,
        "Something a user can operate is covered by another item drawn above it.",
        "Place the covering item (a toast, a banner, a popup) where it covers nothing it does not own, or move it out of the way.",
    ),
    r(
        "layout-overlap",
        Layout,
        Warning,
        Runtime,
        "Two pieces of text or two controls that are not meant to stack are drawn over each other.",
        "Let a layout place them rather than anchors or fixed positions that ignore each other's size.",
    ),
    r(
        "layout-under-minimum",
        Layout,
        Warning,
        Runtime,
        "An item is laid out smaller than its own minimum or implicit size, so its content slides or squeezes.",
        "Give the window or the parent layout a minimum size that adds up, or collapse the part when it no longer fits.",
    ),
    r(
        "layout-fill-crushed",
        Layout,
        Warning,
        Runtime,
        "An item that fills a row or column is laid out smaller than what it holds needs, while a sibling that does not fill keeps its preferred size.",
        "Give the filling item a `Layout.minimumWidth` (or height), or cap the sibling with `Layout.maximumWidth` (or height).",
    ),
    r(
        "layout-content-overflow",
        Layout,
        Warning,
        Runtime,
        "A control's content runs past the box its padding leaves, so it is drawn off-centre on the control's background.",
        "Set the control's padding so the content fits, or let its size follow its implicit size.",
    ),
    r(
        "layout-popup-fit",
        Layout,
        Warning,
        Runtime,
        "A popup or dialog is much larger than what it holds, or too small to show it.",
        "Size it from its content (`implicitWidth`/`implicitHeight`), with a maximum and a scroll, not a fixed size.",
    ),
    r(
        "layout-fixed-size",
        Layout,
        Warning,
        Static,
        "A popup, dialog or pane with content that changes has a literal width and height.",
        "Bind its size to its content's implicit size, within a maximum.",
    ),
    r(
        "layout-unscrolled",
        Layout,
        Warning,
        Static,
        "Content that grows with what it holds (a text area, wrapping text from a binding, a column of repeated rows) has a fixed height and nothing scrolls it, so what does not fit is cut off or drawn over what lies below.",
        "Put it in a `ScrollView` (a `TextArea` as its only child) or a `Flickable`, or let its height follow its content (`contentHeight`, `implicitHeight`) within a maximum that scrolls; for text, set `maximumLineCount` and `elide`.",
    ),
    r(
        "layout-misaligned",
        Layout,
        Hint,
        Runtime,
        "Controls in one column start a few pixels apart, or controls of one kind in a form have different widths.",
        "Put them in one layout and let it align them; give controls of a kind one width.",
    ),
    r(
        "layout-anchors-in-layout",
        Layout,
        Error,
        Static,
        "An item directly inside a layout sets anchors, which the layout overrides.",
        "Use `Layout.*` properties, or wrap the item in a plain `Item`.",
    ),
    r(
        "layout-spacing-scale",
        Layout,
        Hint,
        Static,
        "A spacing, margin or padding is not on the spacing scale.",
        "Use a step of the scale (multiples of the base unit).",
    ),
    r(
        "layout-shift",
        Layout,
        Warning,
        Runtime,
        "Content moves after it is shown: a load, a click or a new status line pushes what is under the pointer.",
        "Reserve the space up front with a placeholder of the final size, or show the change in an overlay.",
    ),
    r(
        "layout-stacked-scrims",
        Layout,
        Warning,
        Runtime,
        "Two dimming overlays are open at once over the same content.",
        "Close the first before opening the second, or let only the topmost popup dim.",
    ),
    r(
        "layout-wrap-separator",
        Layout,
        Hint,
        Runtime,
        "A wrapping row begins or ends a line with a separator.",
        "Wrap whole groups with their separator between them, or hide a separator that lands at a line's edge.",
    ),
    r(
        "layout-menu-ungrouped",
        Layout,
        Hint,
        Both,
        "A menu holds many items and no separator or submenu.",
        "Group related items with `MenuSeparator` and move rare ones into a submenu.",
    ),
    r(
        "layout-resize-handle",
        Layout,
        Warning,
        Runtime,
        "An edge the user can drag to resize draws nothing and does not change on hover.",
        "Draw a line or grip with 3:1 against its neighbours, give it a hover state and the resize cursor.",
    ),
    r(
        "layout-window-controls",
        Layout,
        Warning,
        Runtime,
        "A frameless window shows no close control, or its window controls are not at the window's top corner.",
        "Put the window controls in the window's own title bar at its top corner, on every page.",
    ),
    r(
        "layout-nested-radius",
        Layout,
        Hint,
        Static,
        "A rectangle that fills another has a larger corner radius than the one it sits in, so the corners do not follow each other.",
        "Make the inner radius the outer one less the gap between them (never below 0).",
    ),
    r(
        "layout-reflow",
        Layout,
        Warning,
        Runtime,
        "At 320 px wide, a view of text is wider and taller than itself, so reading it needs scrolling in two directions.",
        "Let the content take the view's width and wrap; scroll one way only.",
    ),
    // Focus and interaction.
    r(
        "focus-indicator-missing",
        Focus,
        Error,
        Runtime,
        "A control that takes keyboard focus looks the same with and without it (WCAG 2.2 2.4.7).",
        "Draw `visualFocus` (a ring or a fill change) in the control's background.",
    ),
    r(
        "focus-order",
        Focus,
        Warning,
        Runtime,
        "Tab moves against the reading order (back up the window, or across columns and back).",
        "Order the items in the file as they are read, or set `KeyNavigation.tab`.",
    ),
    r(
        "focus-popup-stranded",
        Focus,
        Warning,
        Runtime,
        "A modal popup or dialog is open with keyboard focus outside it, or Escape does not close it.",
        "Give it `focus: true` and a `closePolicy` with `Popup.CloseOnEscape`.",
    ),
    r(
        "focus-pointer-only",
        Focus,
        Warning,
        Static,
        "An action is bound to a pointer handler on a plain item, with no key handler, so a keyboard cannot do it.",
        "Use a control (`Button`, `ItemDelegate`), or add `activeFocusOnTab`, `Keys` handlers and `Accessible.onPressAction`.",
    ),
    r(
        "focus-hover-only",
        Focus,
        Warning,
        Static,
        "Something is shown only while the pointer hovers, so touch and keyboard users never see it.",
        "Show it on `hovered || activeFocus` (or `visualFocus`), and make its action reachable another way.",
    ),
    r(
        "focus-escape-dismiss",
        Focus,
        Warning,
        Runtime,
        "A popup, dialog or overlay page that can be closed does not close on Escape wherever focus is inside it.",
        "Keep `Popup.CloseOnEscape` in `closePolicy`, or handle Escape on the page's root item.",
    ),
    r(
        "focus-shortcut-under-modal",
        Focus,
        Warning,
        Runtime,
        "A shortcut of the application acts behind an open modal popup.",
        "Disable the shortcut while a modal popup is open, or move it into the popup.",
    ),
    r(
        "focus-destructive-undo",
        Focus,
        Hint,
        Static,
        "A button or menu item that deletes, removes or discards does it at once, with neither a confirmation nor an undo.",
        "Ask first in a dialog, or do it and offer `Undo` for a while.",
    ),
    r(
        "focus-arrow-keys",
        Focus,
        Hint,
        Runtime,
        "A list, grid, tab bar or radio group takes a Tab stop per item instead of one stop with the arrow keys inside it (WAI-ARIA composite widgets).",
        "Make the group one Tab stop (`activeFocusOnTab: false` on its items) and move inside it with the arrow keys.",
    ),
    // Motion.
    r(
        "motion-ease-in-enter",
        Motion,
        Error,
        Both,
        "Something appears or responds with an ease-in curve: it starts slow, so the interface feels late.",
        "Use an ease-out curve for anything entering or answering the user; keep ease-in for exits only.",
    ),
    r(
        "motion-default-easing",
        Motion,
        Warning,
        Static,
        "An animation moves, scales or fades with no easing, which is linear: a mechanical start and stop.",
        "Set `easing.type` (ease-out to enter, in-out to move on screen) or use the motion tokens.",
    ),
    r(
        "motion-duration",
        Motion,
        Warning,
        Both,
        "An interface animation is longer than its kind allows, or so short it reads as a flicker.",
        "Use the duration for its kind and frequency (the motion tokens), or 0 for something done many times a day.",
    ),
    r(
        "motion-scale-from-zero",
        Motion,
        Error,
        Both,
        "Something grows from scale 0, which looks like it comes from nowhere.",
        "Start at a scale near 1 together with an opacity fade.",
    ),
    r(
        "motion-bounce",
        Motion,
        Warning,
        Static,
        "A control or panel moves with a bounce, elastic or back curve.",
        "Use ease-out or a critically damped spring; keep bounce for rare, celebratory moments.",
    ),
    r(
        "motion-layout-property",
        Motion,
        Warning,
        Static,
        "An animation changes a size or anchor margin, which lays the interface out again every frame.",
        "Animate `scale`, `opacity` or a transform, and set the size once; a disclosure animates its height in a `Behavior` on an item that clips.",
    ),
    r(
        "motion-exit-slower",
        Motion,
        Warning,
        Static,
        "Something leaves as slowly as or more slowly than it came.",
        "Make exits shorter than entrances.",
    ),
    r(
        "motion-stagger",
        Motion,
        Warning,
        Both,
        "Items of a group start one after another with too long a step, or the last waits too long.",
        "Keep each step and the whole stagger within the limits.",
    ),
    r(
        "motion-frequent",
        Motion,
        Warning,
        Both,
        "Something done many times a day (selection, tab switch, focus, a shortcut) animates for longer than the limit.",
        "Make it instant, or keep it within the limit for frequent actions.",
    ),
    r(
        "motion-timer-driven",
        Motion,
        Warning,
        Static,
        "A repeating `Timer` moves or fades something by hand, past reduced motion and the animation clock.",
        "Use an animation or `Behavior`; they honour reduced motion and stop when done.",
    ),
    r(
        "motion-reduced-ignored",
        Motion,
        Hint,
        Both,
        "An endless animation moves something and never reads `Qt.styleHints.accessibility.motionPreference`: on Qt it keeps moving for someone who asked for less motion.",
        "Gate it, or animate opacity instead.",
    ),
    r(
        "motion-dropped-frames",
        Motion,
        Hint,
        Runtime,
        "An animation dropped frames while it ran.",
        "Profile with `app_frames`; animate cheap properties and avoid relayout while it runs.",
    ),
    r(
        "motion-flash",
        Motion,
        Error,
        Static,
        "Something flashes more than three times a second (WCAG 2.2 2.3.1): a fast repeating `Timer` that toggles it, or a looping animation of opacity, visibility or colour with a short pass.",
        "Slow it to at most three flashes a second, fade instead of toggling, or stop it.",
    ),
    r(
        "motion-endless",
        Motion,
        Warning,
        Static,
        "An animation or `Timer` that never ends changes what is on screen and nothing can pause or stop it (WCAG 2.2 2.2.2).",
        "Bind `running` to the state it shows (busy, visible, motion preference), or stop it after a few seconds.",
    ),
    r(
        "motion-origin",
        Motion,
        Hint,
        Static,
        "A popup scales in from its centre, not from the control that opened it.",
        "Set `transformOrigin` toward that control, or fade instead of scaling.",
    ),
    r(
        "motion-theme-switch",
        Motion,
        Hint,
        Runtime,
        "Switching between light and dark animates colour for longer than the limit, or flashes a colour that is neither theme's on the way.",
        "Switch colours instantly, or within the limit for frequent actions, straight from the old colour to the new.",
    ),
    // Content.
    r(
        "content-inconsistent-words",
        Content,
        Hint,
        Runtime,
        "One window names the same action two ways (`Retry` and `Try again`).",
        "Pick one word for one action across the interface.",
    ),
    r(
        "content-raw-identifier",
        Content,
        Warning,
        Runtime,
        "Visible text shows an internal identifier: a UUID, an absolute path, a hash or an object dump.",
        "Show the human name (title, file name, relative path); offer the identifier through a copy action or tooltip.",
    ),
    r(
        "content-repeated-text",
        Content,
        Hint,
        Runtime,
        "Two text items side by side say the same thing.",
        "Say it once, and use the second line for what the first does not say.",
    ),
    r(
        "content-empty-state",
        Content,
        Warning,
        Runtime,
        "A list or view with no rows shows nothing in their place, or only bare headings.",
        "Show a placeholder that says why it is empty and what to do, and a loading state while it loads.",
    ),
    r(
        "content-identical-rows",
        Content,
        Hint,
        Runtime,
        "Several rows of one list carry the same label, so they cannot be told apart.",
        "Label each row by what it is or did (its name, argument or result), not by its kind.",
    ),
    r(
        "content-duplicate-control",
        Content,
        Warning,
        Static,
        "Two controls in one view edit the same property.",
        "Keep one; if both places need it, show the value in one and the control in the other.",
    ),
    r(
        "content-disabled-no-reason",
        Content,
        Hint,
        Runtime,
        "A disabled control or menu item gives no reason.",
        "Say why in a tooltip or beside it, or leave out what cannot apply here.",
    ),
    r(
        "content-vague-action",
        Content,
        Hint,
        Static,
        "A button says `OK`, `Yes`, `Continue` or the like where a verb and its object fit.",
        "Say what it does: `Save draft`, `Delete 3 files`.",
    ),
    r(
        "content-menu-ellipsis",
        Content,
        Hint,
        Static,
        "A menu item that opens a dialog to ask for more does not end with an ellipsis.",
        "End its text with `…` (`Rename…`); an item that acts at once has none.",
    ), // The checks themselves.
    r(
        "lint-allow-without-reason",
        Meta,
        Error,
        Static,
        "An `ljos-allow` comment keeps a finding and does not say why.",
        "Write the reason after the code: `// ljos-allow(code): why this is right here`.",
    ),
    // Health: how the application runs while it is audited, read off what
    // the engine recorded (`ljos_engine::TurnRecord`, its faults, its
    // script heap) rather than off what it shows.
    r(
        "health-turn-over-budget",
        Health,
        Error,
        Runtime,
        "One turn of the UI thread ran so much script that the window froze while it ran.",
        "Do the work once rather than in every delegate, on what changed rather than on all of it, or in pieces (`Qt.callLater`, a `WorkerScript`, the host).",
    ),
    r(
        "health-turn-slow",
        Health,
        Hint,
        Runtime,
        "A turn of the UI thread took longer than its budget on this machine's clock.",
        "Profile with `app_frames`; what no script counts (layout, many items made at once) is often the cost.",
    ),
    r(
        "health-fault",
        Health,
        Error,
        Runtime,
        "The application faulted while it ran: a script threw, ran out of memory, was interrupted, or the engine failed.",
        "Fix the fault at the place it names; a handler that can meet missing data checks for it.",
    ),
    r(
        "health-loader-failed",
        Health,
        Error,
        Runtime,
        "A `Loader` failed to make its item, or is active with nothing made.",
        "Fix the component the Loader names (the fault it gave is in the log), or turn the Loader off when it has nothing to load.",
    ),
    r(
        "health-heap-headroom",
        Health,
        Error,
        Runtime,
        "The script heap holds so much after a collection that little is left before its cap.",
        "Keep large values out of script (in a model, in the host), and drop what is no longer shown.",
    ),
    r(
        "health-heap-growth",
        Health,
        Error,
        Runtime,
        "The script heap grows after every collection while the application runs: it leaks.",
        "Find what is kept on each update (a list appended to, a closure per publish, a connection per delegate) and let it go.",
    ),
    r(
        "health-never-settles",
        Health,
        Warning,
        Runtime,
        "With nothing animating and nothing to do, the scene asks for frame after frame.",
        "Find the binding or handler that changes something every frame, and stop it when it has nothing to show.",
    ),
    r(
        "lint-allow-unused",
        Meta,
        Hint,
        Static,
        "An `ljos-allow` comment keeps nothing: no finding of its code is where it applies.",
        "Remove it, or move it to the line of the finding, the line above, or the first line of the object.",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_unique_kebab_case_and_start_with_their_area() {
        let mut seen = std::collections::HashSet::new();
        for rule in RULES {
            assert!(seen.insert(rule.code), "{} twice", rule.code);
            assert!(
                rule.code
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
                "{} is not kebab-case",
                rule.code
            );
            let prefix = match rule.area {
                A11y => "a11y-",
                Color => "color-",
                Text => "text-",
                Layout => "layout-",
                Focus => "focus-",
                Motion => "motion-",
                Content => "content-",
                Health => "health-",
                Meta => "lint-",
            };
            assert!(
                rule.code.starts_with(prefix),
                "{} is not {prefix}",
                rule.code
            );
        }
    }

    #[test]
    fn a_rule_is_found_by_its_code() {
        let r = rule("motion-ease-in-enter").unwrap();
        assert_eq!(r.severity, Error);
        assert_eq!(r.guide(), "docs/design/motion.md#motion-ease-in-enter");
        assert!(rule("no-such-rule").is_none());
    }
}
