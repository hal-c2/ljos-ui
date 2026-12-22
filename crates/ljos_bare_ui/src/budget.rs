//! What a device's offscreen pictures may hold together: a layer's picture
//! for what samples it, an effect's shadow and the source it changed, and
//! the buffers the scene makes them in. Their sizes are the program's, so
//! each one asks the [`PictureBudget`] before its memory is taken
//! ([`Room`]), with its size worked out in checked arithmetic and its
//! memory reserved fallibly. One past the budget, or past what the heap
//! has, is refused, and what wanted it draws without it: a fill its
//! colour, as the desktop's does for a layer with no texture, and an effect
//! its source as it is. Each refusal is warned once for its size.
//!
//! An owner's ask counts what it keeps while it makes the new pictures:
//! the picture a frame still draws until the new one replaces it, and the
//! work buffers it grows. It is credited only with memory it draws over or
//! lets go, so what is held never passes the budget, even for a moment.
//!
//! Nothing asks again on its own: a refused picture is asked for again
//! when what it is of changes, and the scene lets every refused one ask
//! again when the budget changes ([`crate::Scene::set_picture_budget`]). A
//! refusal asked again at the same size and budget is not warned again.

use alloc::format;
use alloc::rc::Rc;
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};

use ljos_engine::{Engine, LogLevel, ObjectId};

use crate::FxHashMap;

/// The category of a refusal's warning.
pub const CATEGORY: &str = "ljos.device.pictures";

/// The budget a scene starts with, in bytes: what the smartwatch's PSRAM
/// leaves pictures once the frame, the bands and the watch at its
/// high-water mark have theirs (docs/research/16-small-devices.md, E11).
pub const DEFAULT_PICTURE_BYTES: usize = 768 * 1024;

/// What holds pictures, and asks for them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Owner {
    /// The picture of an item whose layer is enabled.
    Layer(ObjectId),
    /// An effect's pictures.
    Effect(ObjectId),
    /// The buffers the scene's pictures are made in, shared by all of them.
    Work,
}

/// What an engine's offscreen pictures may hold together, and what they
/// hold.
#[derive(Debug)]
pub struct PictureBudget {
    limit: Cell<usize>,
    held: RefCell<FxHashMap<Owner, usize>>,
    /// Each owner's last refusal, its size and the budget it did not fit:
    /// warned once.
    refused: RefCell<FxHashMap<Owner, (usize, usize)>>,
}

impl Default for PictureBudget {
    fn default() -> Self {
        Self {
            limit: Cell::new(DEFAULT_PICTURE_BYTES),
            held: RefCell::default(),
            refused: RefCell::default(),
        }
    }
}

impl PictureBudget {
    /// The bytes pictures may hold together.
    pub fn limit(&self) -> usize {
        self.limit.get()
    }

    /// Sets the budget. The scene's [`crate::Scene::set_picture_budget`]
    /// also lets what was refused ask again.
    pub(crate) fn set_limit(&self, bytes: usize) {
        self.limit.set(bytes);
    }

    /// The bytes pictures hold now.
    pub fn held(&self) -> usize {
        self.held.borrow().values().sum()
    }

    /// How many owners' pictures were refused and are not drawn.
    pub fn refused(&self) -> usize {
        self.refused.borrow().len()
    }

    /// `owner` holds `bytes` now, and was `refused` what it last asked
    /// for, or not: a refusal it no longer has is forgotten, so the next
    /// one is warned again.
    pub(crate) fn settle(&self, owner: Owner, bytes: usize, refused: bool) {
        let mut held = self.held.borrow_mut();
        if bytes == 0 {
            held.remove(&owner);
        } else {
            held.insert(owner, bytes);
        }
        if !refused {
            self.refused.borrow_mut().remove(&owner);
        }
    }

    /// `owner` holds nothing any more, and asks for nothing.
    pub(crate) fn release(&self, owner: Owner) {
        self.held.borrow_mut().remove(&owner);
        self.refused.borrow_mut().remove(&owner);
    }

    /// Keeps only the owners `keep` says, holdings and refusals: what
    /// belonged to an item or an effect that is gone.
    pub(crate) fn retain(&self, mut keep: impl FnMut(Owner) -> bool) {
        self.held.borrow_mut().retain(|o, _| keep(*o));
        self.refused.borrow_mut().retain(|o, _| keep(*o));
    }

    /// What the owners other than `owner` hold.
    fn others(&self, owner: Owner) -> usize {
        self.held
            .borrow()
            .iter()
            .filter(|(o, _)| **o != owner)
            .map(|(_, b)| *b)
            .sum()
    }
}

/// One owner's ask for its pictures, made anew each time it makes them: what
/// it takes replaces what it held, so it may have what the others leave,
/// less what it keeps while it makes them ([`Room::hold`]).
pub(crate) struct Room<'a> {
    engine: &'a Engine,
    budget: Rc<PictureBudget>,
    owner: Owner,
    /// What asks, for the warning: the type or property.
    what: &'static str,
    left: usize,
    refused: bool,
}

impl<'a> Room<'a> {
    pub(crate) fn new(engine: &'a Engine, owner: Owner, what: &'static str) -> Room<'a> {
        let budget = engine.extension::<PictureBudget>();
        let left = budget.limit().saturating_sub(budget.others(owner));
        Room {
            engine,
            budget,
            owner,
            what,
            left,
            refused: false,
        }
    }

    /// Whether something it asked for was refused.
    pub(crate) fn is_refused(&self) -> bool {
        self.refused
    }

    /// `width` by `height` zeroed pixels of `per` bytes each, when they
    /// fit; None, warned, when they do not.
    pub(crate) fn pixels(&mut self, width: usize, height: usize, per: usize) -> Option<Vec<u8>> {
        let mut out = Vec::new();
        self.fill(&mut out, width, height, per)?;
        Some(out)
    }

    /// Makes `buffer` `width` by `height` zeroed pixels of `per` values,
    /// counting only the memory it does not have yet: a buffer kept from one
    /// picture to the next. None, warned, when that does not fit.
    pub(crate) fn fill<T: Copy + Default>(
        &mut self,
        buffer: &mut Vec<T>,
        width: usize,
        height: usize,
        per: usize,
    ) -> Option<()> {
        let size = size_of::<T>();
        let Some((len, bytes)) = width
            .checked_mul(height)
            .and_then(|n| n.checked_mul(per))
            .and_then(|n| Some((n, n.checked_mul(size)?)))
        else {
            return self.refuse(width, height, usize::MAX);
        };
        let more = bytes.saturating_sub(buffer.capacity().saturating_mul(size));
        if more > self.left {
            return self.refuse(width, height, bytes);
        }
        buffer.clear();
        if buffer.try_reserve_exact(len).is_err() {
            return self.refuse(width, height, bytes);
        }
        buffer.resize(len, T::default());
        self.left -= more;
        Some(())
    }

    /// Counts `bytes` of a `width` by `height` picture the owner keeps
    /// while it makes the new ones, which they cannot have: what a frame
    /// still draws. None, warned, when they do not fit.
    pub(crate) fn hold(&mut self, width: usize, height: usize, bytes: usize) -> Option<()> {
        if bytes > self.left {
            return self.refuse(width, height, bytes);
        }
        self.left -= bytes;
        Some(())
    }

    /// Whether `bytes` more, for a `width` by `height` picture that
    /// something else makes, fit: within what is left of the budget and
    /// what the heap can give now. `None` for `bytes` is a size past
    /// counting. None, warned, when they do not fit.
    pub(crate) fn admit(
        &mut self,
        width: usize,
        height: usize,
        bytes: Option<usize>,
    ) -> Option<()> {
        let Some(bytes) = bytes else {
            return self.refuse(width, height, usize::MAX);
        };
        if bytes > self.left {
            return self.refuse(width, height, bytes);
        }
        let mut probe: Vec<u8> = Vec::new();
        if probe.try_reserve_exact(bytes).is_err() {
            return self.refuse(width, height, bytes);
        }
        self.left -= bytes;
        Some(())
    }

    /// Records the refusal, warning once for each size: the first of an
    /// ask's, as what it asks for after that is not drawn anyway. A size
    /// past counting is `usize::MAX` bytes.
    pub(crate) fn refuse<T>(&mut self, width: usize, height: usize, bytes: usize) -> Option<T> {
        if self.refused {
            return None;
        }
        self.refused = true;
        let limit = self.budget.limit();
        let before = self
            .budget
            .refused
            .borrow_mut()
            .insert(self.owner, (bytes, limit));
        if before != Some((bytes, limit)) {
            let size = if bytes == usize::MAX {
                "more bytes than there are".into()
            } else {
                format!("{bytes} bytes")
            };
            self.engine.log(
                LogLevel::Warning,
                CATEGORY,
                format!(
                    "{}: a picture of {width}×{height} ({size}) does not fit the {limit} bytes \
                     pictures may hold, with {} held by others; drawn without it",
                    self.what,
                    self.budget.others(self.owner),
                ),
            );
        }
        None
    }
}
