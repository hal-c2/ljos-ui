//! A whole program on a panel: an engine with a root item, its [`Scene`],
//! the tile renderer and the program's time, as the [`Program`] a
//! bare-metal host runs.
//!
//! A host makes the engine, registers the types ([`crate::register`]) and
//! the glyphs ([`crate::text::set_glyphs`]), loads the program's files and
//! creates its root; [`Screen`] does the rest. Each turn is driven by what
//! happened: input goes to the items under it ([`crate::input::deliver`]),
//! a due deadline steps the timers and animations
//! ([`crate::animation::step`]), and a frame is composed only when
//! something it shows changed. A still program names no deadline, so the
//! host sleeps until input arrives.

use ljos_bare::{Band, Input, LineDamage, Program};
use ljos_engine::{Engine, EngineError, ObjectId, Value, WriteKind};
use ljos_glyphs::FormatError;
use ljos_render::{TileRenderer, TileStats};
use ljos_runtime::Time;
use thiserror::Error;

use crate::scene::{Scene, SceneError};
use crate::text::BakedGlyphs;

/// Why a [`Screen`] could not be made.
#[derive(Debug, Error)]
pub enum ScreenError {
    #[error("the scene: {0}")]
    Scene(#[from] SceneError),
    #[error("the glyphs: {0:?}")]
    Glyphs(FormatError),
}

/// What the last band drawn cost, for a host that reports it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Drawn {
    /// Bands drawn since the screen was made.
    pub bands: u64,
    /// Bands a draw refused (a band outside the panel).
    pub refused: u64,
    /// The last band's renderer counts.
    pub last: TileStats,
}

/// A program's root item shown on a panel `width` by `height`.
pub struct Screen {
    engine: Engine,
    root: ObjectId,
    scene: Scene,
    renderer: TileRenderer<BakedGlyphs>,
    width: u16,
    height: u16,
    wake: Option<Time>,
    drawn: Drawn,
}

impl core::fmt::Debug for Screen {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Screen")
            .field("root", &self.root)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("wake", &self.wake)
            .finish_non_exhaustive()
    }
}

impl Screen {
    /// Shows `root` of `engine` on a panel `width` by `height`, drawing text
    /// from `glyphs` (the blob [`crate::text::set_glyphs`] was given), and
    /// brings its time to `now`: what is due at start runs before the first
    /// frame.
    pub fn new(
        engine: Engine,
        root: ObjectId,
        glyphs: &'static [u8],
        width: u16,
        height: u16,
        now: Time,
    ) -> Result<Self, ScreenError> {
        let renderer = TileRenderer::new(BakedGlyphs::new(glyphs).map_err(ScreenError::Glyphs)?);
        let scene = Scene::new(&engine, root, crate::kinds(), width, height)?;
        let wake = crate::animation::step(&engine, now);
        Ok(Self {
            engine,
            root,
            scene,
            renderer,
            width,
            height,
            wake,
            drawn: Drawn::default(),
        })
    }

    /// The engine the program runs in.
    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    /// The root item.
    pub fn root(&self) -> ObjectId {
        self.root
    }

    /// The scene shown.
    pub fn scene(&self) -> &Scene {
        &self.scene
    }

    /// The panel's size.
    pub fn size(&self) -> (u16, u16) {
        (self.width, self.height)
    }

    /// What drawing has cost so far.
    pub fn drawn(&self) -> Drawn {
        self.drawn
    }

    /// Sets the bytes the scene's offscreen pictures may hold together:
    /// what the board's memory leaves them once the frame and the bands
    /// have theirs ([`Scene::set_picture_budget`]).
    pub fn set_picture_budget(&mut self, bytes: usize) {
        self.scene.set_picture_budget(bytes);
    }
}

/// Gives `root` its place on a panel `width` by `height`, before a
/// [`Screen`] shows it: a root with no width or height of its own gets the
/// panel's, and one that has its own keeps it and sits in the middle. A
/// round panel a little larger than a face shows it whole, with the same
/// margin all round; a smaller one shows its middle. An `x` or `y` the root
/// has says where it is in a window, and there is none here. A `Behavior` on
/// any of them animates none of this: the place is worked out from the size
/// the root has at once.
pub fn fit(engine: &Engine, root: ObjectId, width: u16, height: u16) -> Result<(), EngineError> {
    let sides = [("width", "x", width), ("height", "y", height)];
    let give = |name, value| {
        let property = engine.property_index(root, name)?;
        engine.write_internal(root, property, Value::Real(value), WriteKind::Imperative)
    };
    for (side, _, panel) in sides {
        if engine.read_by_name(root, side).to_number() > 0.0 {
            continue;
        }
        give(side, panel.into())?;
    }
    // After both sizes, and each place whatever it reads as: one bound to a
    // size or to the other place would follow it away again.
    for (side, place, panel) in sides {
        let size = engine.read_by_name(root, side).to_number();
        // Whole pixels: a root between two would be drawn soft.
        let margin = libm::trunc((f64::from(panel) - size) / 2.0);
        give(place, margin)?;
    }
    Ok(())
}

impl Program for Screen {
    fn input(&mut self, now: Time, input: Input) {
        // Handlers may start animations or timers; their first frame is
        // due at once, so the time is brought to `now` again.
        crate::input::deliver(&self.engine, self.root, input);
        self.wake = crate::animation::step(&self.engine, now);
    }

    fn advance(&mut self, now: Time) {
        self.wake = crate::animation::step(&self.engine, now);
    }

    fn next_deadline(&self) -> Option<Time> {
        self.wake
    }

    fn damage(&mut self, damage: &mut LineDamage) {
        for r in self.scene.frame_with(&mut self.renderer) {
            // A rectangle reaching past the panel is cut to it: the
            // panel's lines are all a host draws.
            let top = r.y.min(u32::from(self.height));
            let bottom = r.y.saturating_add(r.height).min(u32::from(self.height));
            if bottom > top {
                damage.add(top as u16, (bottom - top) as u16);
            }
        }
    }

    fn draw(&mut self, band: Band, width: u16, pixels: &mut [u16]) {
        debug_assert_eq!(width, self.width, "a band is a whole panel's width");
        match self
            .scene
            .draw(&mut self.renderer, band.top, band.rows, pixels)
        {
            Ok(stats) => {
                self.drawn.bands += 1;
                self.drawn.last = stats;
            }
            Err(_) => self.drawn.refused += 1,
        }
    }
}
