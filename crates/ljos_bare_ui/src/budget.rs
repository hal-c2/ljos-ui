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
//! work buffers it grows. A picture an owner lets go while something else
//! still holds it, the last frame or a display list not painted again yet,
//! is counted for everyone until that lets it go too
//! ([`PictureBudget::leave_image`]). An owner is credited only with memory
//! it draws over or that is freed, and a picture made again in the memory
//! of the one before is counted in full, so what is held never passes the
//! budget, even for a moment.
//!
//! A refused picture is asked for again when what it is of changes, when
//! the budget changes ([`crate::Scene::set_picture_budget`]), and once in
//! the frame that frees what the last frame held, since that may be what
//! it did not fit beside. A refusal asked again at the same size and budget
//! is not warned again.

use alloc::format;
use alloc::rc::Rc;
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};

use ljos_engine::{Engine, LogLevel, ObjectId};
use ljos_render::{CoverageImage, ImageHandle};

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
    /// Pictures their owners let go that something else still holds.
    leaving: RefCell<Vec<Leaving>>,
    /// The bytes of those freed since [`Self::take_freed`] last asked.
    freed: Cell<usize>,
}

/// A picture an owner let go, kept only to see when nothing else holds it.
#[derive(Debug)]
enum Leaving {
    Image(ImageHandle),
    Coverage(CoverageImage),
}

impl Leaving {
    /// Whether something besides this holds it.
    fn held_elsewhere(&self) -> bool {
        match self {
            Self::Image(i) => i.holders() > 1,
            Self::Coverage(c) => c.holders() > 1,
        }
    }

    fn bytes(&self) -> usize {
        match self {
            Self::Image(i) => i.byte_len(),
            Self::Coverage(c) => c.byte_len(),
        }
    }

    fn is_image(&self, image: &ImageHandle) -> bool {
        matches!(self, Self::Image(i) if i.id() == image.id())
    }

    fn is_coverage(&self, coverage: &CoverageImage) -> bool {
        matches!(self, Self::Coverage(c) if c == coverage)
    }
}

impl Default for PictureBudget {
    fn default() -> Self {
        Self {
            limit: Cell::new(DEFAULT_PICTURE_BYTES),
            held: RefCell::default(),
            refused: RefCell::default(),
            leaving: RefCell::default(),
            freed: Cell::new(0),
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

    /// The bytes pictures hold now: those their owners keep, and those
    /// they let go that something still draws, the last frame until the
    /// next one replaces it.
    pub fn held(&self) -> usize {
        self.held.borrow().values().sum::<usize>() + self.leaving()
    }

    /// How many owners' pictures were refused and are not drawn.
    pub fn refused(&self) -> usize {
        self.refused.borrow().len()
    }

    /// Each owner refused, with the size and the budget it did not fit: the
    /// same after a frame composed again as before it when that gained
    /// nothing.
    pub(crate) fn refusals(&self) -> FxHashMap<Owner, (usize, usize)> {
        self.refused.borrow().clone()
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

    /// What the owners other than `owner` hold, and what is let go but
    /// still held.
    fn others(&self, owner: Owner) -> usize {
        self.held
            .borrow()
            .iter()
            .filter(|(o, _)| **o != owner)
            .map(|(_, b)| *b)
            .sum::<usize>()
            + self.leaving()
    }

    /// An owner lets `image` go: while something else holds it, a frame
    /// or a display list, its bytes are still counted.
    pub(crate) fn leave_image(&self, image: ImageHandle) {
        if image.holders() > 1 {
            let mut leaving = self.leaving.borrow_mut();
            if !leaving.iter().any(|l| l.is_image(&image)) {
                leaving.push(Leaving::Image(image));
            }
        }
    }

    /// [`Self::leave_image`], for a coverage picture.
    pub(crate) fn leave_coverage(&self, coverage: CoverageImage) {
        if coverage.holders() > 1 {
            let mut leaving = self.leaving.borrow_mut();
            if !leaving.iter().any(|l| l.is_coverage(&coverage)) {
                leaving.push(Leaving::Coverage(coverage));
            }
        }
    }

    /// Frees what was let go that nothing else holds any more. The bytes
    /// freed.
    pub(crate) fn prune(&self) -> usize {
        let mut freed = 0;
        self.leaving.borrow_mut().retain(|l| {
            let keep = l.held_elsewhere();
            if !keep {
                freed += l.bytes();
            }
            keep
        });
        self.freed.set(self.freed.get().saturating_add(freed));
        freed
    }

    /// The bytes freed by pictures let go since this last asked, so a
    /// picture refused beside them may ask again.
    pub(crate) fn take_freed(&self) -> usize {
        self.prune();
        self.freed.replace(0)
    }

    /// The bytes let go that something still holds.
    fn leaving(&self) -> usize {
        self.prune();
        self.leaving.borrow().iter().map(Leaving::bytes).sum()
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
        self.picture(Vec::new(), width, height, per)
    }

    /// `width` by `height` zeroed pixels of `per` values for a picture the
    /// owner keeps, counted in full. They are made in `reuse`, the memory
    /// of the owner's picture before, which its count no longer holds
    /// ([`Room::new`]), only when that is exactly their size: memory kept
    /// larger than what is counted would hold more than the budget says,
    /// and memory grown in place holds the old and the new at once. Any
    /// other `reuse` is let go before they are taken. None, warned, when
    /// they do not fit.
    pub(crate) fn picture<T: Copy + Default>(
        &mut self,
        reuse: Vec<T>,
        width: usize,
        height: usize,
        per: usize,
    ) -> Option<Vec<T>> {
        let size = size_of::<T>();
        let Some((len, bytes)) = width
            .checked_mul(height)
            .and_then(|n| n.checked_mul(per))
            .and_then(|n| Some((n, n.checked_mul(size)?)))
        else {
            return self.refuse(width, height, usize::MAX);
        };
        let mut out = match reuse.capacity() == len {
            true => reuse,
            false => {
                // Now, not as this returns: the new memory is taken below.
                drop(reuse);
                Vec::new()
            }
        };
        if bytes > self.left {
            return self.refuse(width, height, bytes);
        }
        if out.capacity() < len && out.try_reserve_exact(len).is_err() {
            return self.refuse(width, height, bytes);
        }
        out.clear();
        out.resize(len, T::default());
        self.left -= bytes;
        Some(out)
    }

    /// Makes `buffer` `width` by `height` zeroed pixels of `per` values,
    /// counting only the memory it does not have yet: a work buffer kept
    /// from one picture to the next, counted by what it holds. One that
    /// grows is let go before the larger is taken, so the two are never
    /// held at once. None, warned, when that does not fit.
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
        if buffer.capacity() < len {
            *buffer = Vec::new();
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
