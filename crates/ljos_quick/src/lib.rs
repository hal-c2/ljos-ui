//! QtQuick for Ljós: `Item`, `Rectangle`, `Text`, anchors, `Row`/`Column`,
//! `MouseArea`, `TapHandler`, `Loader`, the attached `Accessible`, and
//! [`QuickScene`], which mirrors an item tree into an `ljos_render`
//! [`RenderTree`](ljos_render::RenderTree), runs the frame pipeline
//! (ARCHITECTURE §6) and keeps the accessibility tree (§14).
//!
//! Behaviour follows the documentation at doc.qt.io; this crate never sees
//! egui (the shell turns its input into [`PointerEvent`]s).

// Android has no native thread locals, and std's fallback for them turns a
// `const { }` initialiser into the same lazy function as any other, which
// this lint then reports. Every initialiser here is checked on Linux.
#![cfg_attr(
    target_os = "android",
    allow(
        clippy::missing_const_for_thread_local,
        reason = "a false report where thread locals are not native"
    )
)]

mod accessible;
mod anchors;
mod animation;
mod app_font;
mod application_palette;
mod backdrop;
mod blocks;
mod by_type;
pub use app_font::application_font_changed;
mod back;
mod canvas;
mod containment;
mod context_menu;
pub mod controller;
mod drag;
mod drop_area;
mod effects;
mod enter_key;
pub mod enums;
mod error_boundary;
mod first_read;
pub mod flickable;
mod flipable;
pub mod focus;
mod font_enums;
mod font_loader;
mod font_set;
mod grab;
mod gradient;
mod handlers;
mod image;
mod incubation;
mod input;
mod input_method;
mod item;
mod item_picture;
pub mod keys;
mod layer;
mod layouts;
mod live_input;
mod ljos_core;
mod ljos_layout;
pub mod ljos_ui;
pub mod loader;
mod long_press;
pub mod mcp;
mod metrics;
mod mirroring;
mod mouse_drag;
mod multi_touch;
mod named;
mod off_thread;
mod paint_item;
mod painted_item;
pub mod palette;
mod particles;
#[cfg(feature = "pdf")]
pub mod pdf;
mod pinch_area;
mod router;
pub mod task;
#[doc(hidden)]
pub use particles::{emitters_looked_at, particle_reads, particles_painted};
mod frame_times;
mod pointer_item;
mod pointer_portal;
pub use pointer_portal::{PointerPortal, register_pointer_portal};
mod positioners;
mod press_and_hold;
mod rectangle;
mod rectangular_shadow;
pub mod registration;
pub mod reload_state;
mod repeater;
mod reread;
pub mod roots;
mod safe_area;
mod scene;
mod shader_effect;
mod shapes;
mod sprites;
mod states;
mod system_palette;
mod system_prefs;
mod text;
pub mod text_input;
pub mod touch;
pub mod transform;
mod tree;
mod views;
mod wheel;
mod wheel_handler;
mod window_root;

pub use accessible::{Accessible, AccessibleAttached};
pub use accessible::{AccessibleAction, AccessibleItem, register_accessible_item};
pub use accessible::{AccessibleDefaults, register_accessible_defaults};
pub use accessible::{AccessibleDescription, register_accessible_description};
pub use anchors::CATEGORY as ANCHORS_CATEGORY;
#[doc(hidden)]
pub use anchors::anchor_computes;
pub use animation::SpringAnimation;
pub use animation::{AnchorAnimation, ParentAnimation};
pub use animation::{
    Animation, AnimationController, AnimationPace, Behavior, BehaviorTarget, ColorAnimation,
    Easing, EasingGroup, FrameAnimation, NumberAnimation, ParallelAnimation, PauseAnimation,
    PropertyAction, PropertyAnimation, RotationAnimation, ScriptAction, SequentialAnimation,
    SmoothedAnimation, Way, animation_frame_period, animation_paces, between, curve_of, easing,
    frame_time_due, frames_only_while, running_animation_count, running_animations,
    set_animation_frame_period, start_animation, stop_animation,
};
pub use animation::{
    Passage, Transition, run_passage, run_passage_beside, run_transition, run_transition_to,
    stop_transition,
};
pub use animation::{QuaternionAnimation, Vector3dAnimation};
pub use application_palette::{ApplicationPalette, application_palette, set_application_palette};
pub use back::{Back, BackStep, deliver_back, wants_back};
pub use blocks::{Contribution, ShellLoader, Slot, contribution_mode, shell_status};
pub use containment::contains_point;
pub use context_menu::{ContextMenuHook, ContextMenuReason, register_context_menu};
pub use drag::{Drag, DragAttached, drag_attached, drag_type};
pub use drop_area::{
    DragActions, DragData, DragEvent, DropAction, DropActions, DropArea, DropAreaDrag,
    IGNORE_ACTION, PlatformDrag, PlatformDragKind, platform_drag, platform_drag_offered,
    platform_drag_target,
};
pub use error_boundary::{BoundaryFault, ErrorBoundary};
pub use flickable::Flickable;
pub use font_loader::{FontFamilies, FontLoader};
pub use frame_times::{FrameTimes, Woke};
pub use grab::{GrabRefused, ItemGrabResult, grab, grabbed_image};
pub use gradient::{Gradient, GradientPaint, GradientStop};
pub use handlers::{
    DragAxis, DragHandler, HoverHandler, PinchGesture, PinchHandler, PinchPhase, PointHandler,
    PointerHandler, grab_permission, grab_transition, snap_mode,
};
pub use image::{
    AnimatedImage, BorderImage, BorderImageBorder, Image, ImageBase, ImageKey, ImageLoad,
    ImagePaint, ImageReply, ImageStore, LoadError, Request as ImageRequest, data_url_bytes,
    decode_image_bytes, decode_texture_bytes, fill_mode, image_status, is_data_url, kept_pixels,
    requested_size, tile_mode,
};
pub use image::{
    ImageFallback, ImageTint, asked_source_size, register_image_fallback, register_image_tint,
    reload_image,
};
pub use image::{VectorImage, vector_fill_mode};
pub use incubation::{BASE_REFRESH_HZ, MIN_INCUBATION_BUDGET, incubation_budget};
pub use input::{HandlerPoint, WheelEventObject};
pub use input::{KeyEvent, KeyKind};
pub use input::{
    Modifiers, MouseArea, MouseButtons, MouseEvent, PointerEvent, PointerId, PointerKind,
    PointerSource, TapHandler, tap_handler_target,
};
pub use input::{ScrollPhase, WheelEvent};
pub use input_method::{InputMethod, set_on_screen_keyboard};
pub use item::{
    AnchorLine, AnchorProps, Anchors, Edge, Item, ItemLayer, WindowContained, WindowPosition,
    effective_margin, give_host_size, init_item, is_item, local_transform, map_from_scene,
    map_to_scene, on_screen, register_backdrop, register_window_contained,
    register_window_position, register_window_type, scene_transform, window_contained_changed,
};
pub use item_picture::{ItemPicture, PictureArea, item_picture};
pub use layer::{
    LayerFocus, LayerHooks, LayerInherit, LayerRegions, LayerShortcut, LayerTake, is_nested_window,
    layer_host, layer_of, layer_top, layer_top_of, set_layer, set_layer_focus, set_layer_hooks,
    set_layer_inherit, set_layer_regions, set_layer_shortcut, set_layer_take, tab_scope,
    window_item, window_of,
};
pub use layouts::{
    Arrangement, BoxColumn, BoxRow, ColumnLayout, GridLayout, Layout, LayoutAttached,
    LayoutItemProxy, LjosBox, LjosGrid, RowLayout, StackLayout, layout_runs,
};
pub use live_input::{
    Input, InputOrigin, InputWatch, PostInputError, WatchedInput, post_input, send_input,
    unwatch_input, watch_input,
};
pub use ljos_a11y::{
    Accent, ColorScheme, Contrast, DesktopSettings, GlassLook, HostPrefs, Role, SettingValue,
    SidebarSize, SystemColor, SystemPrefs,
};
pub use loader::Loader;
#[allow(deprecated)]
pub use metrics::{FontInfo, FontMetrics, TextMetrics};
pub use mirroring::{LayoutMirroring, LayoutMirroringAttached};
pub use multi_touch::{GestureEvent, MultiPointTouchArea, TouchPoint};
pub use paint_item::{ItemPaint, ReadPaint, register_paint_item, request_repaint};
pub use painted_item::PaintedItem;
pub use palette::{ColorGroup, Palette};
pub use pinch_area::{Pinch, PinchArea, PinchEvent};
pub use pointer_item::{
    HoverMove, PointerItem, follows_implicit_size, give_size, is_mirrored, place,
    register_hover_move, register_pointer_item, takes_pointer, takes_press,
};
pub use pointer_item::{PointerCondition, register_pointer_condition};
pub use positioners::{Column, Flow, Grid, Positioner, PositionerAttached, Row};
pub use rectangle::{Rectangle, RectangleBorder, RectanglePaint, to_rgba};
pub use repeater::Repeater;
pub use reread::{Reread, Rereads};
pub use router::{
    Delivery, Link, NavigateError, Outlet, Route, Router, RouterInfo, deliver_url, navigate_to,
    router_info, routers, set_link_handler,
};
pub use safe_area::{SafeArea, SafeAreaAttached, safe_area_insets, set_safe_area_insets};
pub use scene::{
    DOUBLE_CLICK_INTERVAL, DRAG_THRESHOLD, FrameOutput, INCUBATION_BUDGET, MAX_POLISH_PASSES,
    POLISH_CATEGORY, Picture, PictureMade, QuickScene, SCENE_CATEGORY, SceneMemory, TimerHook,
    incubating, register_picture_made, request_picture,
};
pub use shader_effect::{Capture, GridMesh, ShaderEffect, ShaderEffectSource, ShaderItem};
pub use shapes::{Shape, ShapePaint, ShapePath};
pub use states::{
    AnchorChanges, AnchorChangesAnchors, Binding, ParentChange, PropertyChanges, State,
    StateChangeScript, StateGroup, attach_stateless, defer_states, register_state_owner,
    start_states,
};
pub use system_palette::{SystemPalette, color_group};
pub use system_prefs::{
    AccessibilityHints, HeldPrefs, PRESS_AND_HOLD_INTERVAL, START_DRAG_DISTANCE, StyleHints,
    accent_color, color_scheme, contrast, font_scale, glass_look, glass_tint, hold_system_prefs,
    liquid_glass, press_and_hold_interval, reduced_motion, reduced_transparency,
    report_system_prefs, restore_system_prefs, screen_reader_active, screen_reader_told,
    set_screen_reader_from_platform, set_start_drag_distance, set_system_prefs, show_borders,
    sidebar_size, start_drag_distance, style_hints, system_prefs, update_system_prefs,
};
pub use text::{
    DEFAULT_PIXEL_SIZE, SharedTextEngine, Text, TextInputs, fixed_font_family, font_families,
    font_info, set_text_engine, set_text_engine_later, shown_text_style, text_engine,
    text_engine_in_use, text_style, texts_measured,
};
pub use text::{RichHandle, SelectionScope, TextLine};
pub use text_input::{
    AccessibleTextAction, Clipboard, DoubleValidator, ImeGeometry, ImeState, ImeText, IntValidator,
    PlatformTextInput, RegularExpressionValidator, TextEdit, TextEditor, TextInput,
    hold_cursor_blink,
};
pub use tree::{
    add_data, child_items, follow_data, list_put_before, own_resource, placed_by_parent, resources,
    set_parent_item, set_parent_item_before, sync_parent, take_from_data, unfollow_data,
};
pub use views::table::{CellBlock, CellSelector, cell_block_rect, select_by, set_cell_selector};
pub use views::{
    DelegateModel, DelegateModelAttached, DelegateModelGroup, ObjectModel, drive_delegate_model,
    model_of_object, object_model_changed, object_model_rows, tell_driven_place,
};
pub use views::{
    GridView, GridViewAttached, ItemView, ListView, ListViewAttached, TableView, TableViewAttached,
    TreeView, ViewAttached, ViewSection, ViewTransition, ViewTransitionAttached,
};
pub use views::{PathView, PathViewAttached, path_view};
pub use views::{
    view_delegate_leaving, view_index_of, view_item_at, view_keep_current, view_layout_passes,
    view_row_of,
};
pub use wheel_handler::WheelHandler;
pub use window_root::{
    WindowContentItem, WindowRootHooks, complete_window_root, ensure_window_root,
    register_window_root, window_of_root, window_root,
};

/// The text engine's types, for hosts that configure fonts.
pub use ljos_text::{FaceInfo, TextEngine, TextStyle};

use ljos_engine::{Engine, Placement};

/// Registers module `QtQuick` (contract item 3), and the platform's
/// modules: every part of [`registration`] in its order. A build that
/// leaves parts out names the ones it keeps instead
/// (docs/ARCHITECTURE.md §5.5).
///
/// Also keeps `Item.parent`, `children` and `data` in step with the
/// engine's visual parent, whoever changes it.
pub fn register(engine: &Engine) {
    for part in registration::ALL {
        engine.register_part(part);
    }
    // The platform's modules (QtQuick.Dialogs, QtCore): its drawn dialogs
    // are items of this crate.
    ljos_platform::register(engine);
}

// What each part of `registration` registers. Each is one area of the
// crate's code, so that a program whose QML names nothing of it has none
// of its types' code linked in.

fn register_quick(engine: &Engine) {
    engine.register_module(ljos_engine::module!("QtQuick" 2.15 => [
        Item, Rectangle, Text, MouseArea, TapHandler, Row, Column, Loader, MouseEvent,
        Accessible, Repeater,
        FontMetrics, TextMetrics, FontInfo,
        Grid, Flow, Positioner, PaintedItem, LayoutMirroring, SafeArea,
        Image, BorderImage, AnimatedImage,
        Gradient, GradientStop,
        focus::FocusScope, focus::Window,
        keys::Keys, keys::KeyNavigation, keys::KeyEventObject, keys::Shortcut,
        keys::StandardKey,
        WheelEventObject, WheelHandler,
        PinchArea, Pinch, enter_key::EnterKey,
    ]));
    // A file that imports `QtQuick` has `Timer` and `QtObject` too.
    engine.register_import("QtQuick", "QtQml");
}

fn register_layouts(engine: &Engine) {
    engine.register_module(ljos_engine::module!("QtQuick.Layouts" 1.15 => [
        Layout, RowLayout, ColumnLayout, GridLayout, StackLayout, LayoutItemProxy,
    ]));
    layouts::register(engine);
}

fn register_multi_touch(engine: &Engine) {
    multi_touch::register(engine);
}

fn register_basics(engine: &Engine) {
    mirroring::register(engine);
    safe_area::register(engine);
    positioners::register(engine);
}

fn register_input(engine: &Engine) {
    accessible::register(engine);
    system_prefs::register(engine);
    input_method::register(engine);
}

fn register_animation(engine: &Engine) {
    animation::register(engine);
}

fn register_states(engine: &Engine) {
    states::register(engine);
}

fn register_font_enums(engine: &Engine) {
    font_enums::register(engine);
}

fn register_ljos_core(engine: &Engine) {
    ljos_core::register(engine);
}

fn register_ljos_layout(engine: &Engine) {
    ljos_layout::register(engine);
}

fn register_scene(engine: &Engine) {
    // What a scene shows of an item goes with it, and a child made in
    // slices is shown once it is whole.
    engine.on_destroyed(scene::destroyed);
    engine.on_destroyed(item::windows_destroyed);
    engine.on_destroyed(anchors::destroyed);
    engine.on_destroyed(views::delegate_groups::destroyed);
    engine.on_incubated(scene::incubated);
    // Idempotent, so registering twice does no harm.
    engine.on_visual_parent_changed(|e, obj, parent| {
        // Hidden with its new parent first, as in Qt: an item that shows
        // itself only while it has visible children would otherwise count
        // one that it hides, and show both. The engine calls this in a
        // batch, so handlers run after both.
        scene::reparented(e, obj);
        if let Err(err) = tree::sync_parent(e, obj, parent) {
            e.log(
                ljos_engine::LogLevel::Warning,
                scene::SCENE_CATEGORY,
                format!("cannot follow a reparent: {err}"),
            );
        }
    });
    // An object made under an item goes in it only when it is an item
    // itself, as its visual child, and in no property of the item's own:
    // not in a default property a component declares, nor in `resources`.
    // As Qt's `createObject` and `Qt.createQmlObject` do.
    engine.on_placed_under(|e, made, parent| {
        if !item::is_item(e, parent) {
            // A default `data` (a Window's, a 3D Node's) is how the parent
            // takes its children. Any other default is a list of its own,
            // as a `Path`'s elements or a `Menu`'s entries are: the object
            // is only owned by it until something puts it in the list.
            let takes_children = e
                .default_property(parent)
                .ok()
                .and_then(|p| Some(e.meta_of(parent)?.property(p)?.name.as_str() == "data"))
                .unwrap_or(false);
            return match item::is_item(e, made) {
                // A window has its items in its content, whatever its
                // default property is.
                true if takes_children || item::is_window(e, parent) => Placement::Default,
                true => Placement::OutOfScene,
                false if takes_children => Placement::Default,
                false => Placement::Placed,
            };
        }
        // The item's own `data`, which a Loader also hears of.
        if item::is_item(e, made)
            && let Err(err) = tree::add_data(e, parent, made)
        {
            e.log(
                ljos_engine::LogLevel::Warning,
                scene::SCENE_CATEGORY,
                format!("cannot place a made item: {err}"),
            );
        }
        Placement::Placed
    });
    // After the listener above: focus reads the lists it keeps.
    focus::register(engine);
    window_root::register(engine);
    keys::register(engine);
}

fn register_flickable(engine: &Engine) {
    flickable::register(engine);
}

fn register_views(engine: &Engine) {
    views::register(engine);
}

fn register_text_input(engine: &Engine) {
    text_input::register(engine);
}

fn register_text(engine: &Engine) {
    text::register(engine);
}

// Module `Ljos`, and Loader and ErrorBoundary as UI boundaries.
fn register_ljos(engine: &Engine) {
    error_boundary::register(engine);
    back::register(engine);
    router::register(engine);
}

fn register_pdf(engine: &Engine) {
    #[cfg(feature = "pdf")]
    pdf::register(engine);
    #[cfg(not(feature = "pdf"))]
    let _ = engine;
}

fn register_loader(engine: &Engine) {
    loader::register(engine);
}

// Module `Ljos.Blocks`, and ShellLoader as a UI boundary.
fn register_blocks(engine: &Engine) {
    blocks::register(engine);
}

fn register_mcp(engine: &Engine) {
    mcp::register(engine);
}

fn register_shapes(engine: &Engine) {
    shapes::register(engine);
}

fn register_transform(engine: &Engine) {
    transform::register(engine);
}

fn register_flipable(engine: &Engine) {
    flipable::register(engine);
}

fn register_canvas(engine: &Engine) {
    canvas::register(engine);
}

fn register_effects(engine: &Engine) {
    effects::register(engine);
}

fn register_vector_image(engine: &Engine) {
    engine.register_module(ljos_engine::module!("QtQuick.VectorImage" 1.0 => [VectorImage]));
}

fn register_shader_effect(engine: &Engine) {
    shader_effect::register(engine);
}

fn register_particles(engine: &Engine) {
    particles::register(engine);
}

fn register_sprites(engine: &Engine) {
    sprites::register(engine);
}

fn register_handlers(engine: &Engine) {
    handlers::register(engine);
}

fn register_drag(engine: &Engine) {
    drag::register(engine);
}

fn register_grab(engine: &Engine) {
    grab::register(engine);
}

fn register_drop_area(engine: &Engine) {
    drop_area::register(engine);
}

// FontLoader, SystemPalette, a Palette to give whole, and Qt.fontFamilies.
fn register_fonts(engine: &Engine) {
    engine.register_module(ljos_engine::module!("QtQuick" 2.15 => [
        FontLoader, SystemPalette, Palette,
    ]));
    ljos_ui::register_fonts(engine);
    font_loader::register(engine);
}
