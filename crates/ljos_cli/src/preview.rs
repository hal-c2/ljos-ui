//! `ljos run --tier device|panel`: a program for a device or a panel in a
//! window of the author's own machine.
//!
//! The program runs as the tier runs it: `ljos_bare_ui`'s types, screen and
//! renderer over a 16-bit picture, with the glyphs its build would bake,
//! held to what the tier has. The window shows that picture, a pixel of the
//! screen for each logical pixel, and gives the program what a device has:
//! the mouse is a finger, the wheel a knob and Escape a button. So the
//! preview shows how the text is drawn, how colours lose bits and what an
//! input does, not only that the files load.
//!
//! What it does not have is the Rust a build makes of the bindings and
//! handlers: they run in JavaScript here. The tier's check has already
//! refused what could not be made into Rust.

use std::cell::RefCell;
use std::fmt;
use std::path::Path;
use std::rc::Rc;

use anyhow::{Context as _, bail};
// Linked for the critical section of std that it gives `ljos_bare`.
use critical_section as _;
use ljos::build::tier::Tier;
use ljos::build::{Device, DevicePreview};
use ljos_bare::input::Contact;
use ljos_bare::{ButtonEvent, Input, LineDamage, Program as _, rgb888};
use ljos_bare_ui::Screen;
use ljos_engine::{Engine, LjosObject, MapSource, MetaRef, ObjectId, Value, Version};
use ljos_quick::flickable::{WHEEL_NOTCH_PIXELS, WheelItem, register_wheel_item};
use ljos_quick::keys::{KeyItem, key, register_key_item};
use ljos_quick::{
    Item, ItemPaint, KeyEvent, MouseButtons, PointerEvent, PointerItem, TextEngine, WheelEvent,
    register_paint_item, register_pointer_item, request_repaint,
};
use ljos_render::{DisplayListBuilder, DrawOp, ImageHandle, PixelRect, kurbo};
use ljos_runtime::TimerId;

/// The screen of a program whose root says no size, unless `--size` does.
const DEFAULT_SIZE: (u16, u16) = (480, 320);

/// Lines drawn at a time, as a device draws a few at a time.
const BAND_ROWS: u16 = 32;

/// `Ljos.Design`'s module, as its `qmldir` names it.
const DESIGN_URI: &str = "Ljos.Design";

/// A program compiled and checked for its tier, before any window.
pub struct Preview {
    files: DevicePreview,
    /// The entry's key.
    root: String,
    /// The address of the project's directory, for messages that name a
    /// file.
    base: String,
    /// `--size`.
    size: Option<(u16, u16)>,
    tier: Tier,
}

impl Preview {
    /// Compiles the project in `dir` whose entry is `root`, and holds it to
    /// `tier` as a build would. What the compiler warns of goes to `say`.
    pub fn compile(
        dir: &Path,
        root: &str,
        tier: Tier,
        size: Option<(f32, f32)>,
        mut say: impl FnMut(&str),
    ) -> anyhow::Result<Self> {
        let size = match size {
            Some((w, h)) => Some(
                pixels(f64::from(w), f64::from(h))
                    .with_context(|| format!("no screen is {w} by {h} pixels"))?,
            ),
            None => None,
        };
        let files = Device::of_package(dir)
            .with_root(root)
            .preview(&[dir], tier)?;
        for d in &files.diagnostics {
            say(&d.to_string());
        }
        for warning in &files.warnings {
            say(&format!("ljos: warning: {warning}"));
        }
        let dir = std::path::absolute(dir).unwrap_or_else(|_| dir.to_owned());
        Ok(Self {
            files,
            root: root.to_owned(),
            base: ljos_engine::file_url(&dir),
            size,
            tier,
        })
    }

    /// Loads the program and puts its screen into an item of `engine`,
    /// which is as large.
    pub fn show(self, engine: &Engine) -> anyhow::Result<ObjectId> {
        let device = Engine::new();
        // One clock: a deadline of the program is a deadline of the window.
        device.set_clock(engine.clock());
        ljos_bare_ui::register(&device);
        // A device reads its glyphs from flash, for as long as it runs.
        let glyphs: &'static [u8] = Vec::leak(self.files.glyphs);
        ljos_bare_ui::text::set_glyphs(&device, glyphs)
            .map_err(|e| anyhow::anyhow!("the glyphs: {e:?}"))?;
        let (mut design, mut types) = (MapSource::new(), Vec::new());
        for (key, file) in self.files.design {
            types.push(key.clone());
            design.insert(key, file);
        }
        // Before its types: one is refused whose file no library has.
        device.add_component_library(design);
        for key in types {
            device
                .register_file_type(DESIGN_URI, Version::new(1, 0), &key)
                .context(DESIGN_URI)?;
        }
        let mut main = MapSource::new().with_base_url(self.base);
        for (key, file) in self.files.main {
            main.insert(key, file);
        }
        device.set_component_source(main);
        let made = device.create_from_url(&self.root, None, Vec::new());
        tell_log(engine, &device);
        let root = made?;

        let own = |name| device.read_by_name(root, name).to_number();
        let (width, height) = match self.size {
            Some(size) => size,
            None => {
                let (w, h) = (own("width"), own("height"));
                if w > 0.0 && h > 0.0 {
                    pixels(w, h).with_context(|| format!("no screen is {w} by {h} pixels"))?
                } else {
                    DEFAULT_SIZE
                }
            }
        };
        crate::stderr::line(&format!(
            "ljos: the \"{}\" tier on a screen of {width} by {height} pixels; the mouse is a \
             finger, the wheel a knob and Escape a button",
            self.tier
        ));
        ljos_bare_ui::fit(&device, root, width, height).context("placing the root")?;
        let screen = Screen::new(device, root, glyphs, width, height, engine.now())?;
        show(engine, screen)
    }
}

/// A size in whole pixels, if a screen can have it.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn pixels(width: f64, height: f64) -> Option<(u16, u16)> {
    let side = |v: f64| {
        let v = v.ceil();
        (1.0..=f64::from(u16::MAX)).contains(&v).then_some(v as u16)
    };
    Some((side(width)?, side(height)?))
}

/// The item that shows `screen`, made in `engine`.
fn show(engine: &Engine, screen: Screen) -> anyhow::Result<ObjectId> {
    register(engine);
    let (width, height) = screen.size();
    let shown = Shown::new(screen)?;
    let me = engine.create_native(
        DeviceScreen {
            shown: Some(Rc::new(RefCell::new(shown))),
            ..DeviceScreen::default()
        },
        None,
    )?;
    for (name, value) in [
        ("width", Value::Real(width.into())),
        ("height", Value::Real(height.into())),
        // The one item there is has the keys from the start.
        ("focus", Value::Bool(true)),
    ] {
        engine.write_by_name(me, name, value)?;
    }
    // The first picture, and the wake for what comes after it.
    turn(engine, me, None);
    Ok(me)
}

fn register(engine: &Engine) {
    engine.register_module(ljos_engine::module!("Ljos.DevicePreview" 1.0 => [DeviceScreen]));
    let meta = || MetaRef::Static(<DeviceScreen as ljos_engine::LjosType>::static_meta());
    register_paint_item(engine, meta(), read);
    register_pointer_item(
        engine,
        meta(),
        PointerItem {
            press,
            moved,
            // Any button's: the scene ends an item's press with it, as Qt
            // does, so the left one's own release would not come here.
            release: |e, me, _, _| lift(e, me),
            cancel: lift,
            // A finger is nowhere until it touches.
            hover: |_, _, _| {},
        },
    );
    register_wheel_item(engine, meta(), WheelItem { wheel });
    register_key_item(
        engine,
        meta(),
        KeyItem {
            shortcut_override: |_, _, ev| ev.key == key::ESCAPE,
            press: |e, me, ev| button(e, me, ev, ButtonEvent::Press(0)),
            release: |e, me, ev| button(e, me, ev, ButtonEvent::Release(0)),
        },
    );
}

/// A device's screen in a window.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Ljos.DevicePreview", name = "DeviceScreen", extends = Item)]
pub struct DeviceScreen {
    #[ljos(base)]
    pub item: Item,
    /// Out of the store while the program runs: its handlers may take as
    /// long as they like, and the window's engine is not theirs.
    #[ljos(skip)]
    shown: Option<Rc<RefCell<Shown>>>,
    /// The wake for the program's next deadline.
    #[ljos(skip)]
    deadline: Option<TimerId>,
}

/// The program, and its picture as the window draws it.
struct Shown {
    screen: Screen,
    /// None only while the next one is made of it.
    picture: Option<ImageHandle>,
    /// A band as the device draws it.
    band: Vec<u16>,
    finger: Contact,
    /// How far the wheel turned past its last notch.
    turned: f64,
}

impl fmt::Debug for Shown {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Shown")
            .field("size", &self.screen.size())
            .finish_non_exhaustive()
    }
}

impl Shown {
    fn new(screen: Screen) -> anyhow::Result<Self> {
        let (width, height) = screen.size();
        let black = [0, 0, 0, 255].repeat(usize::from(width) * usize::from(height));
        Ok(Self {
            screen,
            picture: Some(ImageHandle::from_premultiplied(
                width.into(),
                height.into(),
                black,
            )?),
            band: vec![0; usize::from(width) * usize::from(BAND_ROWS.min(height))],
            finger: Contact::new(),
            turned: 0.0,
        })
    }

    /// Draws what changed; whether anything did.
    fn draw(&mut self) -> bool {
        let mut damage = LineDamage::new();
        self.screen.damage(&mut damage);
        let (width, height) = self.screen.size();
        let bands: Vec<_> = damage.bands(height, BAND_ROWS).collect();
        if bands.is_empty() {
            return false;
        }
        let Some(picture) = self.picture.take() else {
            return false;
        };
        let rects: Vec<PixelRect> = bands
            .iter()
            .map(|band| PixelRect {
                x: 0,
                y: band.top.into(),
                width: width.into(),
                height: band.rows.into(),
            })
            .collect();
        let row = usize::from(width);
        let (screen, buffer) = (&mut self.screen, &mut self.band);
        self.picture = Some(picture.successor(&rects, |bytes| {
            let (out, _) = bytes.as_chunks_mut::<4>();
            for band in bands {
                let drawn = &mut buffer[..row * usize::from(band.rows)];
                screen.draw(band, width, drawn);
                let at = row * usize::from(band.top);
                for (to, &from) in out[at..].iter_mut().zip(drawn.iter()) {
                    let [r, g, b] = rgb888(from);
                    *to = [r, g, b, 255];
                }
            }
        }));
        true
    }

    /// The pixel of the screen `at` is over, or the nearest one.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn pixel(&self, at: kurbo::Point) -> (u16, u16) {
        let (width, height) = self.screen.size();
        let side = |v: f64, end: u16| v.clamp(0.0, f64::from(end - 1)) as u16;
        (side(at.x, width), side(at.y, height))
    }
}

/// One turn of the program, as `ljos_bare::Host` gives it one: the input
/// if there is one, the time, and a picture of what changed.
fn turn(engine: &Engine, me: ObjectId, input: Option<Input>) {
    let Some(shown) = shown(engine, me) else {
        return;
    };
    let now = engine.now();
    let (drew, next) = {
        let mut shown = shown.borrow_mut();
        if let Some(input) = input {
            shown.screen.input(now, input);
        }
        shown.screen.advance(now);
        let drew = shown.draw();
        tell_log(engine, shown.screen.engine());
        (drew, shown.screen.next_deadline())
    };
    if drew {
        request_repaint(engine, me);
    }
    let old = engine
        .untrack(|| engine.with_mut(me, |s: &mut DeviceScreen| s.deadline.take()))
        .ok()
        .flatten();
    if let Some(old) = old {
        engine.cancel_call(old);
    }
    // None: the window sleeps, as the device would.
    if let Some(at) = next {
        let id = engine.call_at(at, move |e| {
            let _ = e.untrack(|| e.with_mut(me, |s: &mut DeviceScreen| s.deadline = None));
            turn(e, me, None);
        });
        let _ =
            engine.untrack(|| engine.with_mut(me, |s: &mut DeviceScreen| s.deadline = Some(id)));
    }
}

fn shown(engine: &Engine, me: ObjectId) -> Option<Rc<RefCell<Shown>>> {
    engine
        .untrack(|| engine.with(me, |s: &DeviceScreen| s.shown.clone()))
        .ok()
        .flatten()
}

/// What the program logged goes where the window's own log goes: to the
/// terminal, and to the inspector when there is one.
fn tell_log(engine: &Engine, device: &Engine) {
    for entry in device.take_log() {
        engine.log(entry.level, &entry.category, entry.message);
    }
}

fn touch(
    engine: &Engine,
    me: ObjectId,
    sample: impl FnOnce(&Shown) -> Option<(u16, u16)>,
) -> Option<()> {
    let shown = shown(engine, me)?;
    let event = {
        let mut shown = shown.borrow_mut();
        let at = sample(&shown);
        shown.finger.update(at)?
    };
    turn(engine, me, Some(Input::Touch(event)));
    Some(())
}

fn press(engine: &Engine, me: ObjectId, ev: &PointerEvent, at: kurbo::Point) -> bool {
    if ev.button != Some(MouseButtons::LEFT) {
        return false;
    }
    touch(engine, me, |shown| Some(shown.pixel(at)));
    true
}

fn moved(engine: &Engine, me: ObjectId, _: &PointerEvent, at: kurbo::Point) {
    touch(engine, me, |shown| {
        shown.finger.is_down().then(|| shown.pixel(at))
    });
}

fn lift(engine: &Engine, me: ObjectId) {
    touch(engine, me, |_| None);
}

/// A notch away from the person is a detent anticlockwise, as a knob that
/// scrolls the same way turns.
fn wheel(engine: &Engine, me: ObjectId, ev: &WheelEvent, _: kurbo::Point) -> bool {
    let Some(shown) = shown(engine, me) else {
        return false;
    };
    let notches = if ev.angle_delta.y == 0.0 {
        ev.pixel_delta.y / WHEEL_NOTCH_PIXELS
    } else {
        ev.angle_delta.y / WheelEvent::NOTCH
    };
    let detents = {
        let mut shown = shown.borrow_mut();
        shown.turned -= notches;
        let whole = shown.turned.trunc();
        shown.turned -= whole;
        #[allow(clippy::cast_possible_truncation)]
        let detents = whole as i16;
        detents
    };
    if detents != 0 {
        turn(engine, me, Some(Input::Button(ButtonEvent::Turn(detents))));
    }
    true
}

fn button(engine: &Engine, me: ObjectId, ev: &KeyEvent, event: ButtonEvent) -> bool {
    if ev.key != key::ESCAPE {
        return false;
    }
    // A button held down says so once.
    if !ev.auto_repeat {
        turn(engine, me, Some(Input::Button(event)));
    }
    true
}

#[derive(Debug)]
struct Picture(ImageHandle);

impl ItemPaint for Picture {
    fn paint(&self, _: kurbo::Size, _: &mut TextEngine, out: &mut DisplayListBuilder) {
        let all = self.0.rect();
        out.push(DrawOp::Image {
            image: self.0.clone(),
            src: all,
            dst: all,
            tile: None,
            mirror: [false, false],
            // What the device draws, not a blur of it.
            smooth: false,
            opacity: 1.0,
            tint: None,
        });
    }
}

#[derive(Debug)]
struct Nothing;

impl ItemPaint for Nothing {
    fn paint(&self, _: kurbo::Size, _: &mut TextEngine, _: &mut DisplayListBuilder) {}
}

fn read(engine: &Engine, me: ObjectId) -> Rc<dyn ItemPaint> {
    match shown(engine, me).and_then(|shown| shown.borrow().picture.clone()) {
        Some(picture) => Rc::new(Picture(picture)),
        None => Rc::new(Nothing),
    }
}

/// Refuses `--tier` with an option the preview does not follow, rather than
/// leaving it out without a word.
pub fn refuse(tier: Tier, options: &[(&str, bool)]) -> anyhow::Result<()> {
    if let Some((option, _)) = options.iter().find(|(_, given)| *given) {
        bail!("{option} does not go with --tier {tier}: the preview of that tier has none");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use ljos_quick::QuickScene;
    use ljos_runtime::{Time, VirtualClock};

    use super::*;

    const BLINK: &str = "import Ljos.Ui\n\
        Rectangle {\n\
          id: root\n\
          property bool lit: false\n\
          width: 40; height: 20\n\
          focus: true\n\
          fill: lit ? \"#ff0000\" : \"#0000ff\"\n\
          Keys.onEscapePressed: root.lit = !root.lit\n\
          Timer { interval: 1000; running: true; onTriggered: root.lit = true }\n\
        }\n";

    fn engine() -> (Engine, Arc<VirtualClock>) {
        let clock = Arc::new(VirtualClock::new());
        let engine = Engine::new();
        ljos_quick::register(&engine);
        engine.set_clock(Rc::new(clock.clone()));
        (engine, clock)
    }

    fn preview(text: &str, size: Option<(f32, f32)>) -> anyhow::Result<Preview> {
        let dir = tempfile::tempdir()?;
        std::fs::write(dir.path().join("Main.ljos"), text)?;
        Preview::compile(dir.path(), "Main", Tier::Panel, size, |_| {})
    }

    fn picture(engine: &Engine, me: ObjectId) -> ImageHandle {
        let shown = shown(engine, me).expect("the screen");
        let picture = shown.borrow().picture.clone();
        picture.expect("a picture")
    }

    fn first_pixel(engine: &Engine, me: ObjectId) -> [u8; 4] {
        picture(engine, me).data()[..4]
            .try_into()
            .expect("four bytes")
    }

    #[test]
    fn the_window_wakes_when_the_program_would_and_no_more() {
        let (engine, clock) = engine();
        let me = preview(BLINK, None).unwrap().show(&engine).unwrap();
        assert_eq!(first_pixel(&engine, me), [0, 0, 255, 255]);
        let before = picture(&engine, me).id();

        clock.set(Time::from_millis(1000));
        turn(&engine, me, None);
        assert_eq!(first_pixel(&engine, me), [255, 0, 0, 255]);
        let lit = picture(&engine, me).id();
        assert_ne!(before, lit);

        // Its one timer has run: nothing is left to wake for, and a turn
        // that changes nothing makes no picture.
        let waits = engine.with(me, |s: &DeviceScreen| s.deadline.is_some());
        assert!(!waits.unwrap());
        clock.set(Time::from_millis(2000));
        turn(&engine, me, None);
        assert_eq!(picture(&engine, me).id(), lit);
    }

    #[test]
    fn a_program_has_the_design_modules_types() {
        let text = "import Ljos.Ui\nimport Ljos.Design\n\
            Rectangle { width: Spacing.md; height: 20; fill: \"#0000ff\" }\n";
        let (engine, _clock) = engine();
        let me = preview(text, None).unwrap().show(&engine).unwrap();
        assert_eq!(picture(&engine, me).width(), 16);
        assert_eq!(first_pixel(&engine, me), [0, 0, 255, 255]);
    }

    #[test]
    fn a_button_is_escape_to_the_program() {
        let (engine, _clock) = engine();
        let me = preview(BLINK, None).unwrap().show(&engine).unwrap();
        turn(&engine, me, Some(Input::Button(ButtonEvent::Press(0))));
        assert_eq!(first_pixel(&engine, me), [255, 0, 0, 255]);
    }

    /// The window's scene with the screen at its corner, so what a test
    /// sends comes the way a window's input does.
    fn window(engine: &Engine, me: ObjectId) -> QuickScene {
        let mut scene = QuickScene::new(kurbo::Size::new(100.0, 40.0));
        scene.set_root(engine, me).unwrap();
        scene.frame(engine, Time::ZERO);
        scene
    }

    /// A red box a finger drags over blue.
    const BOX: &str = "import Ljos.Ui\n\
        Rectangle {\n\
          width: 100; height: 20\n\
          fill: \"#0000ff\"\n\
          Rectangle { width: 20; height: 20; fill: \"#ff0000\"; Drag {} }\n\
        }\n";

    /// The first pixel of the box in the top line.
    fn box_at(engine: &Engine, me: ObjectId) -> Option<usize> {
        let pixels = picture(engine, me).data();
        let (line, _) = pixels[..4 * 100].as_chunks::<4>();
        line.iter().position(|pixel| *pixel == [255, 0, 0, 255])
    }

    #[test]
    fn a_finger_drags_while_the_left_button_is_down() {
        let (engine, _clock) = engine();
        let me = preview(BOX, None).unwrap().show(&engine).unwrap();
        let mut window = window(&engine, me);
        let left = || box_at(&engine, me);
        let moved = |x, held| PointerEvent::moved(x, 10.0, held, Time::ZERO);
        assert_eq!(left(), Some(0));

        // No finger is down, so nothing drags.
        window.pointer_event(&engine, &moved(5.0, MouseButtons::empty()));
        window.pointer_event(&engine, &moved(35.0, MouseButtons::empty()));
        assert_eq!(left(), Some(0));

        window.pointer_event(&engine, &PointerEvent::press(5.0, 10.0, Time::ZERO));
        window.pointer_event(&engine, &moved(35.0, MouseButtons::LEFT));
        assert_eq!(left(), Some(30));
        // Part of a pixel is the pixel it is in, and past the edge is the
        // last one.
        window.pointer_event(&engine, &moved(45.9, MouseButtons::LEFT));
        assert_eq!(left(), Some(40));
        window.pointer_event(&engine, &moved(-50.0, MouseButtons::LEFT));
        assert_eq!(left(), Some(0));
        window.pointer_event(&engine, &moved(25.0, MouseButtons::LEFT));
        window.pointer_event(&engine, &PointerEvent::release(25.0, 10.0, Time::ZERO));
        window.pointer_event(&engine, &moved(65.0, MouseButtons::empty()));
        assert_eq!(left(), Some(20));
    }

    /// As a press ends in the window itself: the left button's own release
    /// is not sent to the item after another one's.
    #[test]
    fn the_finger_lifts_when_any_button_does() {
        let (engine, _clock) = engine();
        let me = preview(BOX, None).unwrap().show(&engine).unwrap();
        let mut window = window(&engine, me);
        let moved = |x| PointerEvent::moved(x, 10.0, MouseButtons::LEFT, Time::ZERO);
        window.pointer_event(&engine, &PointerEvent::press(5.0, 10.0, Time::ZERO));
        window.pointer_event(&engine, &moved(35.0));
        let right = PointerEvent {
            button: Some(MouseButtons::RIGHT),
            buttons: MouseButtons::LEFT,
            ..PointerEvent::release(35.0, 10.0, Time::ZERO)
        };
        window.pointer_event(&engine, &right);
        window.pointer_event(&engine, &moved(65.0));
        assert_eq!(box_at(&engine, me), Some(30));
        // It touches again where the left button is pressed again.
        window.pointer_event(&engine, &PointerEvent::release(65.0, 10.0, Time::ZERO));
        window.pointer_event(&engine, &PointerEvent::press(35.0, 10.0, Time::ZERO));
        window.pointer_event(&engine, &moved(55.0));
        assert_eq!(box_at(&engine, me), Some(50));
    }

    #[test]
    fn the_wheel_turns_the_crown_a_whole_detent_at_a_time() {
        let text = "import Ljos.Ui\n\
            Rectangle {\n\
              id: root\n\
              property int turned: 0\n\
              width: 40; height: 20\n\
              Wheel {\n\
                onWheel: (event: WheelEvent) => {\n\
                  root.turned += Math.round(-event.angleDelta.y / 120)\n\
                }\n\
              }\n\
            }\n";
        let (engine, _clock) = engine();
        let me = preview(text, None).unwrap().show(&engine).unwrap();
        let mut window = window(&engine, me);
        let turned = || {
            let shown = shown(&engine, me).expect("the screen");
            let shown = shown.borrow();
            let turned = shown
                .screen
                .engine()
                .read_by_name(shown.screen.root(), "turned");
            turned.as_number()
        };
        let notches = |y| WheelEvent::notches(5.0, 5.0, 0.0, y, Time::ZERO);
        let pixels = |y| WheelEvent::pixels(5.0, 5.0, 0.0, y, Time::ZERO);
        // Towards the person is clockwise, and what is left of a detent
        // waits for the rest of it.
        for (event, total) in [
            (notches(-1.0), 1.0),
            (notches(0.5), 1.0),
            (notches(0.5), 0.0),
            (notches(-2.5), 2.0),
            (notches(-0.5), 3.0),
            (pixels(WHEEL_NOTCH_PIXELS / 2.0), 3.0),
            (pixels(WHEEL_NOTCH_PIXELS / 2.0), 2.0),
        ] {
            assert!(window.wheel_event(&engine, &event));
            assert_eq!(turned(), Some(total), "after {event:?}");
        }
    }

    #[test]
    fn the_screen_is_as_large_as_asked_for_or_as_the_root() {
        for (size, width) in [(None, 40), (Some((320.0, 240.0)), 320)] {
            let (engine, _clock) = engine();
            let me = preview(BLINK, size).unwrap().show(&engine).unwrap();
            assert_eq!(picture(&engine, me).width(), width);
        }
        let none = "import Ljos.Ui\nItem {}\n";
        let (engine, _clock) = engine();
        let me = preview(none, None).unwrap().show(&engine).unwrap();
        assert_eq!(picture(&engine, me).width(), u32::from(DEFAULT_SIZE.0));
        assert!(preview(BLINK, Some((70_000.0, 10.0))).is_err());
    }

    #[test]
    fn a_root_smaller_than_the_screen_sits_in_its_middle() {
        let (engine, clock) = engine();
        let me = preview(BLINK, Some((80.0, 20.0)))
            .unwrap()
            .show(&engine)
            .unwrap();
        clock.set(Time::from_millis(1000));
        turn(&engine, me, None);
        let pixels = picture(&engine, me).data();
        let pixel = |x: usize| &pixels[x * 4..x * 4 + 3];
        for (x, lit) in [(0, false), (19, false), (20, true), (59, true), (60, false)] {
            assert_eq!(pixel(x) == [255, 0, 0], lit, "pixel {x}: {:?}", pixel(x));
        }
    }

    #[test]
    fn an_option_the_preview_has_not_is_refused_by_name() {
        refuse(Tier::Panel, &[("--watch", false)]).unwrap();
        let why = refuse(Tier::Panel, &[("--watch", false), ("--theme", true)])
            .unwrap_err()
            .to_string();
        assert!(
            why.contains("--theme") && why.contains("--tier panel"),
            "{why}"
        );
    }
}
