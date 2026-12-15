//! The parts `QtQuick`, `Ljos.Ui` and the crate's other modules are
//! registered in (docs/ARCHITECTURE.md §5.5,
//! docs/research/14-tree-shaking.md §3). [`crate::register`] registers
//! [`ALL`], in this order; a shaken build registers the ones its QML
//! reaches, in the same order, and leaves the code of the rest out.
//!
//! A part is one area of the crate's code. The ones every program has,
//! whatever it names, are `always`: the object tree and the scene's
//! listeners, text, input and focus, animations and states, and what is
//! too small to be worth leaving out. A part `needs` another when what it
//! registers works only with the other's hooks: a view is a `Flickable`
//! and is flicked by its hooks, and `Ljos.Ui`'s names for a module's
//! types are those types, painted and driven by the module's part.

use ljos_engine::Part;

use crate::ljos_ui;

/// `QtQuick`'s items, and what a file that imports it has of `QtQml`.
pub static QUICK: Part = Part::new("quick::QUICK", super::register_quick).always();
/// `QtQuick.Layouts`, and how an arranged item tells its layout.
pub static LAYOUTS: Part = Part::new("quick::LAYOUTS", super::register_layouts);
pub static MULTI_TOUCH: Part = Part::new("quick::MULTI_TOUCH", super::register_multi_touch);
/// Mirroring, the safe area and the positioners.
pub static BASICS: Part = Part::new("quick::BASICS", super::register_basics).always();
/// Accessibility, the system's preferences and the input method.
pub static INPUT: Part = Part::new("quick::INPUT", super::register_input).always();
pub static ANIMATION: Part = Part::new("quick::ANIMATION", super::register_animation).always();
pub static STATES: Part = Part::new("quick::STATES", super::register_states).always();
pub static FONT_ENUMS: Part = Part::new("quick::FONT_ENUMS", super::register_font_enums).always();

/// The types of `Ljos.Ui` every program has.
pub static LJOS_UI: Part = Part::new("quick::LJOS_UI", ljos_ui::register).always();
pub static LJOS_UI_SHAPES: Part =
    Part::new("quick::LJOS_UI_SHAPES", ljos_ui::register_shapes).needs(&["quick::SHAPES"]);
pub static LJOS_UI_VIEWS: Part = Part::new("quick::LJOS_UI_VIEWS", ljos_ui::register_views)
    .needs(&["quick::FLICKABLE", "quick::VIEWS"]);
pub static LJOS_UI_TEXT_INPUT: Part =
    Part::new("quick::LJOS_UI_TEXT_INPUT", ljos_ui::register_text_input)
        .needs(&["quick::TEXT_INPUT"]);
pub static LJOS_UI_CANVAS: Part =
    Part::new("quick::LJOS_UI_CANVAS", ljos_ui::register_canvas).needs(&["quick::CANVAS"]);
pub static LJOS_UI_EFFECTS: Part =
    Part::new("quick::LJOS_UI_EFFECTS", ljos_ui::register_effects).needs(&["quick::EFFECTS"]);
pub static LJOS_UI_VECTOR_IMAGE: Part = Part::new(
    "quick::LJOS_UI_VECTOR_IMAGE",
    ljos_ui::register_vector_image,
)
.needs(&["quick::VECTOR_IMAGE"]);
/// `ShaderItem`, what a shader file's type is, and `Capture`.
pub static LJOS_UI_SHADER_EFFECT: Part = Part::new(
    "quick::LJOS_UI_SHADER_EFFECT",
    ljos_ui::register_shader_effect,
)
.needs(&["quick::SHADER_EFFECT"]);
/// The gestures: `Tap`, `Hover`, `Drag`, `Pointer`, `Pinch`, `Wheel` and
/// `DragSource`.
pub static LJOS_UI_HANDLERS: Part =
    Part::new("quick::LJOS_UI_HANDLERS", ljos_ui::register_handlers)
        .needs(&["quick::HANDLERS", "quick::DRAG"]);
pub static LJOS_UI_DROP: Part =
    Part::new("quick::LJOS_UI_DROP", ljos_ui::register_drop_area).needs(&["quick::DROP_AREA"]);
pub static LJOS_UI_FLIPABLE: Part =
    Part::new("quick::LJOS_UI_FLIPABLE", ljos_ui::register_flipable).needs(&["quick::FLIPABLE"]);
pub static LJOS_UI_SPRITES: Part =
    Part::new("quick::LJOS_UI_SPRITES", ljos_ui::register_sprites).needs(&["quick::SPRITES"]);
pub static LJOS_UI_MULTI_TOUCH: Part =
    Part::new("quick::LJOS_UI_MULTI_TOUCH", ljos_ui::register_multi_touch)
        .needs(&["quick::MULTI_TOUCH"]);

/// `Ljos.Core`: `Object`, `Timer`, `Task` and the rest of what a file of
/// Ljós's API has besides items.
pub static LJOS_CORE: Part = Part::new("quick::LJOS_CORE", super::register_ljos_core);
/// `Ljos.Layout`, whose arrangements are `QtQuick.Layouts`' own.
pub static LJOS_LAYOUT: Part =
    Part::new("quick::LJOS_LAYOUT", super::register_ljos_layout).needs(&["quick::LAYOUTS"]);
/// What a scene does with an item: its parent, its children, focus and
/// keys.
pub static SCENE: Part = Part::new("quick::SCENE", super::register_scene).always();
pub static FLICKABLE: Part = Part::new("quick::FLICKABLE", super::register_flickable);
/// The views, their models and what they attach to a delegate.
pub static VIEWS: Part =
    Part::new("quick::VIEWS", super::register_views).needs(&["quick::FLICKABLE"]);
pub static TEXT_INPUT: Part = Part::new("quick::TEXT_INPUT", super::register_text_input);
pub static TEXT: Part = Part::new("quick::TEXT", super::register_text).always();
/// Module `Ljos`: the router, `ErrorBoundary` and `Back`.
pub static LJOS: Part = Part::new("quick::LJOS", super::register_ljos);
/// `QtQuick.Pdf`, in a build with the `pdf` feature; nothing otherwise.
pub static PDF: Part = Part::new("quick::PDF", super::register_pdf);
pub static LOADER: Part = Part::new("quick::LOADER", super::register_loader).always();
/// `Ljos.Blocks`.
pub static BLOCKS: Part = Part::new("quick::BLOCKS", super::register_blocks);
/// `Ljos.Mcp`: the tools and resources an application offers agents.
pub static MCP: Part = Part::new("quick::MCP", super::register_mcp);
/// `QtQuick.Shapes`, and the elements of a `Path`.
pub static SHAPES: Part = Part::new("quick::SHAPES", super::register_shapes);
/// An item's transforms.
pub static TRANSFORM: Part = Part::new("quick::TRANSFORM", super::register_transform).always();
pub static FLIPABLE: Part = Part::new("quick::FLIPABLE", super::register_flipable);
/// `Canvas`, and its 2D context in the script engine.
pub static CANVAS: Part = Part::new("quick::CANVAS", super::register_canvas);
/// `QtQuick.Effects`.
pub static EFFECTS: Part = Part::new("quick::EFFECTS", super::register_effects);
pub static VECTOR_IMAGE: Part = Part::new("quick::VECTOR_IMAGE", super::register_vector_image);
pub static SHADER_EFFECT: Part = Part::new("quick::SHADER_EFFECT", super::register_shader_effect);
pub static PARTICLES: Part = Part::new("quick::PARTICLES", super::register_particles);
pub static SPRITES: Part = Part::new("quick::SPRITES", super::register_sprites);
/// The pointer handlers besides `TapHandler` and `WheelHandler`, which
/// `QUICK` has.
pub static HANDLERS: Part = Part::new("quick::HANDLERS", super::register_handlers);
/// The attached `Drag`.
pub static DRAG: Part = Part::new("quick::DRAG", super::register_drag);
/// What `grabToImage` gives, which every item has.
pub static GRAB: Part = Part::new("quick::GRAB", super::register_grab).always();
/// `DropArea`, and what the platform's drags from other programs reach.
pub static DROP_AREA: Part = Part::new("quick::DROP_AREA", super::register_drop_area);
/// `FontLoader`, `SystemPalette`, `Palette` and `Qt.fontFamilies`.
pub static FONTS: Part = Part::new("quick::FONTS", super::register_fonts).always();

/// Every part, in the order [`crate::register`] registers them.
pub static ALL: &[&Part] = &[
    &QUICK,
    &LAYOUTS,
    &MULTI_TOUCH,
    &BASICS,
    &INPUT,
    &ANIMATION,
    &STATES,
    &FONT_ENUMS,
    &LJOS_UI,
    &LJOS_UI_SHAPES,
    &LJOS_UI_VIEWS,
    &LJOS_UI_TEXT_INPUT,
    &LJOS_UI_CANVAS,
    &LJOS_UI_EFFECTS,
    &LJOS_UI_VECTOR_IMAGE,
    &LJOS_UI_SHADER_EFFECT,
    &LJOS_UI_HANDLERS,
    &LJOS_UI_DROP,
    &LJOS_UI_FLIPABLE,
    &LJOS_UI_SPRITES,
    &LJOS_UI_MULTI_TOUCH,
    &LJOS_CORE,
    &LJOS_LAYOUT,
    &SCENE,
    &FLICKABLE,
    &VIEWS,
    &TEXT_INPUT,
    &TEXT,
    &LJOS,
    &PDF,
    &LOADER,
    &BLOCKS,
    &MCP,
    &SHAPES,
    &TRANSFORM,
    &FLIPABLE,
    &CANVAS,
    &EFFECTS,
    &VECTOR_IMAGE,
    &SHADER_EFFECT,
    &PARTICLES,
    &SPRITES,
    &HANDLERS,
    &DRAG,
    &GRAB,
    &DROP_AREA,
    &FONTS,
];

#[cfg(test)]
mod tests {
    use ljos_engine::Engine;

    use super::*;

    #[test]
    fn every_part_is_named_by_its_static_and_needs_only_parts_there_are() {
        let names: Vec<&str> = ALL.iter().map(|p| p.name).collect();
        for (i, name) in names.iter().enumerate() {
            assert!(name.starts_with("quick::"), "{name}");
            assert!(!names[..i].contains(name), "{name} twice");
        }
        for part in ALL {
            for need in part.needs {
                assert!(
                    names.contains(need),
                    "{} needs {need}, not a part",
                    part.name
                );
            }
        }
    }

    #[test]
    fn register_registers_every_part_in_its_order() {
        let engine = Engine::new();
        crate::register(&engine);
        let registered: Vec<&str> = engine
            .registered_parts()
            .iter()
            .map(|p| p.name)
            .filter(|n| n.starts_with("quick::"))
            .collect();
        let all: Vec<&str> = ALL.iter().map(|p| p.name).collect();
        assert_eq!(registered, all);
        // Every type of `Ljos.Ui` is some part's, so a build can keep it.
        for ty in engine.registered_types() {
            if ty.module == ljos_ui::MODULE {
                assert!(!ty.owners.is_empty(), "Ljos.Ui.{} is no part's", ty.name);
            }
        }
    }
}
