//! The loop on a device with no operating system, against a fake clock.
//!
//! These are Rust tests, not scenarios in `features/`: the runner drives a
//! desktop engine through a shell, and what is checked here (when a
//! sleeping core wakes, which lines reach the panel's bus) happens below
//! anything a shell shows. The memory gate (`mise run check:memory`,
//! features/tooling/check-memory.feature) runs the same loop over a real
//! engine.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use ljos_bare::testing::{Bench, Cause, Wake};
use ljos_bare::{
    Band, ButtonEvent, Display, Full, Host, HostError, Input, LineDamage, Mailbox, Message, Phase,
    Program, Seams, Source, TouchEvent, Wait,
};
use ljos_runtime::Time;

const WIDTH: u16 = 32;
const HEIGHT: u16 = 24;
const BACKGROUND: u16 = 0x0000;
const MARK: u16 = 0xF800;
const BAR: u16 = 0x07E0;
const TICK: u16 = 0x001F;

fn ms(ms: u64) -> Time {
    Time::from_millis(ms)
}

/// A program with one-shot timers at set times, a mark drawn where the
/// panel is touched, and a bar a button toggles. Each draws on its own
/// lines, so what a change damages is known.
#[derive(Default)]
struct Toy {
    timers: VecDeque<Time>,
    ticks: u32,
    /// The lines of the touch mark: four from where the finger is down.
    mark: Option<u16>,
    bar: bool,
    pending: LineDamage,
    started: bool,
    inputs: Vec<Input>,
    messages: Vec<u32>,
}

impl Toy {
    fn with_timers(times: &[u64]) -> Self {
        Self {
            timers: times.iter().map(|&t| ms(t)).collect(),
            ..Self::default()
        }
    }
}

impl Program for Toy {
    fn message(&mut self, _now: Time, message: u32) {
        self.messages.push(message);
    }

    fn input(&mut self, _now: Time, input: Input) {
        self.inputs.push(input);
        match input {
            Input::Touch(TouchEvent { phase, y, .. }) => {
                if let Some(old) = self.mark {
                    self.pending.add(old, 4);
                }
                self.mark = (phase != Phase::Up).then_some(y.min(HEIGHT - 4));
                if let Some(new) = self.mark {
                    self.pending.add(new, 4);
                }
            }
            Input::Button(ButtonEvent::Press(_)) => {
                self.bar = !self.bar;
                self.pending.add(HEIGHT - 2, 2);
            }
            Input::Button(_) => {}
        }
    }

    fn advance(&mut self, now: Time) {
        while self.timers.front().is_some_and(|&t| t <= now) {
            self.timers.pop_front();
            self.ticks += 1;
            self.pending.add(0, 1);
        }
    }

    fn next_deadline(&self) -> Option<Time> {
        self.timers.front().copied()
    }

    fn damage(&mut self, damage: &mut LineDamage) {
        if !self.started {
            self.started = true;
            damage.add_all(HEIGHT);
        }
        for &(top, end) in self.pending.ranges() {
            damage.add(top, end - top);
        }
        self.pending.clear();
    }

    fn draw(&mut self, band: Band, width: u16, pixels: &mut [u16]) {
        for (i, row) in pixels.chunks_mut(usize::from(width)).enumerate() {
            let y = band.top + i as u16;
            let colour = match y {
                0 if self.ticks % 2 == 1 => TICK,
                y if self.mark.is_some_and(|m| (m..m + 4).contains(&y)) => MARK,
                y if self.bar && y >= HEIGHT - 2 => BAR,
                _ => BACKGROUND,
            };
            row.fill(colour);
        }
    }
}

/// Runs `program` on `bench` until the stretch ends; returns the host's
/// stats.
fn run(bench: &Bench, program: &mut Toy, band_rows: u16) -> ljos_bare::HostStats {
    with_mailbox(|mailbox| {
        let mut display = bench.display();
        let mut timer = bench.timer();
        let mut wait = bench.wait(mailbox);
        let mut touch = bench.touch();
        let mut buttons = bench.buttons();
        let mut buffer = vec![0u16; usize::from(WIDTH) * usize::from(band_rows)];
        let mut host = Host::new(
            Seams {
                display: &mut display,
                timer: &mut timer,
                wait: &mut wait,
                touch: Some(&mut touch),
                buttons: Some(&mut buttons),
            },
            mailbox,
            &mut buffer,
        )
        .expect("a host");
        while !bench.done() {
            host.step(program);
        }
        host.stats()
    })
}

/// A mailbox of its own for each run: tests run on threads side by side.
fn with_mailbox<R>(f: impl FnOnce(&Mailbox<8>) -> R) -> R {
    let mailbox = Mailbox::<8>::new();
    f(&mailbox)
}

#[test]
fn an_idle_program_sleeps_through_until_its_one_timer_or_input() {
    let bench = Bench::new(WIDTH, HEIGHT, ms(10_000));
    bench.tap_at(ms(3_000), Duration::from_millis(50), 4, 8);
    let mut toy = Toy::with_timers(&[1_000, 5_000]);
    let stats = run(&bench, &mut toy, 8);

    assert_eq!(
        bench.wakes(),
        [
            Wake {
                at: ms(1_000),
                cause: Cause::Alarm
            },
            Wake {
                at: ms(3_000),
                cause: Cause::Input
            },
            Wake {
                at: ms(3_050),
                cause: Cause::Input
            },
            Wake {
                at: ms(5_000),
                cause: Cause::Alarm
            },
            Wake {
                at: ms(10_000),
                cause: Cause::End
            },
        ],
        "ten seconds with two timers and a tap wake the core five times",
    );
    assert_eq!(stats.timer_wakes, 2);
    assert_eq!(stats.input_wakes, 2);
    assert_eq!(stats.empty_wakes, 0, "no wake without a cause: {stats:?}");
    assert_eq!(toy.ticks, 2);
    // The alarm is armed only for what the program asked, never a period.
    assert_eq!(
        bench.armings(),
        [
            Some(ms(1_000)),
            Some(ms(5_000)),
            Some(ms(5_000)),
            Some(ms(5_000)),
            None
        ]
    );
}

#[test]
fn with_nothing_scheduled_an_hour_passes_in_one_sleep() {
    let bench = Bench::new(WIDTH, HEIGHT, ms(3_600_000));
    let mut toy = Toy::default();
    let stats = run(&bench, &mut toy, 8);
    assert_eq!(
        bench.wakes(),
        [Wake {
            at: ms(3_600_000),
            cause: Cause::End
        }]
    );
    assert_eq!(bench.armings(), [None], "no alarm is armed");
    // The first frame, then nothing.
    assert_eq!(stats.frames, 1);
}

/// A sleep that ends because something sent the program a message while
/// the core slept: another core, or an interrupt handler, puts each of
/// `sends` in the mailbox, one per sleep.
struct MessageWhileAsleep<'m> {
    mailbox: &'m Mailbox<8>,
    sends: VecDeque<u32>,
}

impl Wait for MessageWhileAsleep<'_> {
    fn wait(&mut self, ready: &dyn Fn() -> bool) {
        let value = self
            .sends
            .pop_front()
            .expect("no more sleeps were scripted");
        self.mailbox.send(Message::App(value)).expect("room");
        assert!(ready(), "a message in the mailbox ends the sleep");
    }
}

#[test]
fn a_message_sent_while_asleep_wakes_the_core_and_reaches_the_program() {
    let bench = Bench::new(WIDTH, HEIGHT, ms(10_000));
    let mut toy = Toy::default();
    let stats = with_mailbox(|mailbox| {
        let mut display = bench.display();
        let mut timer = bench.timer();
        let mut wait = MessageWhileAsleep {
            mailbox,
            sends: VecDeque::from([42, 43]),
        };
        let mut buffer = vec![0u16; usize::from(WIDTH) * 8];
        let mut host = Host::new(
            Seams {
                display: &mut display,
                timer: &mut timer,
                wait: &mut wait,
                touch: None,
                buttons: None,
            },
            mailbox,
            &mut buffer,
        )
        .expect("a host");
        // The first step draws the first frame and sleeps until 42 comes;
        // the second hands 42 over and sleeps until 43.
        host.step(&mut toy);
        host.step(&mut toy);
        host.stats()
    });
    assert_eq!(toy.messages, [42]);
    assert_eq!(stats.wakes, 2);
    assert_eq!(stats.message_wakes, 1, "{stats:?}");
    assert_eq!(
        (stats.input_wakes, stats.timer_wakes, stats.empty_wakes),
        (0, 0, 0),
        "a message's wake is counted as nothing else: {stats:?}",
    );
}

#[test]
fn a_touch_and_a_button_change_what_the_next_frame_shows() {
    let bench = Bench::new(WIDTH, HEIGHT, ms(1_000)).keeping_pixels();
    bench.input_at(
        ms(100),
        Input::Touch(TouchEvent {
            phase: Phase::Down,
            x: 5,
            y: 10,
        }),
    );
    bench.press_at(ms(200), Duration::from_millis(30), 1);
    let mut toy = Toy::default();
    with_mailbox(|mailbox| {
        let mut display = bench.display();
        let mut timer = bench.timer();
        let mut wait = bench.wait(mailbox);
        let mut touch = bench.touch();
        let mut buttons = bench.buttons();
        let mut buffer = vec![0u16; usize::from(WIDTH) * 8];
        let mut host = Host::new(
            Seams {
                display: &mut display,
                timer: &mut timer,
                wait: &mut wait,
                touch: Some(&mut touch),
                buttons: Some(&mut buttons),
            },
            mailbox,
            &mut buffer,
        )
        .expect("a host");

        // The first frame, then asleep until the touch.
        host.step(&mut toy);
        assert_eq!(bench.pixel(5, 10), Some(BACKGROUND));
        assert_eq!(bench.now(), ms(100));
        // The touch's turn draws it.
        host.step(&mut toy);
        assert_eq!(bench.pixel(5, 10), Some(MARK));
        assert_eq!(bench.pixel(5, HEIGHT - 1), Some(BACKGROUND));
        assert_eq!(bench.now(), ms(200));
        // The press's turn draws the bar.
        host.step(&mut toy);
        assert_eq!(bench.pixel(5, HEIGHT - 1), Some(BAR));
        assert_eq!(bench.pixel(5, 10), Some(MARK), "the mark stays");
    });
    assert_eq!(
        toy.inputs[..2],
        [
            Input::Touch(TouchEvent {
                phase: Phase::Down,
                x: 5,
                y: 10
            }),
            Input::Button(ButtonEvent::Press(1)),
        ]
    );
}

#[test]
fn two_devices_with_input_at_once_both_reach_a_one_slot_mailbox() {
    // A device's interrupt may fire only once for its input, so its news
    // is never refused: both reach the program, and nothing was refused.
    let bench = Bench::new(WIDTH, HEIGHT, ms(1_000));
    let touch = Input::Touch(TouchEvent {
        phase: Phase::Down,
        x: 5,
        y: 10,
    });
    let press = Input::Button(ButtonEvent::Press(1));
    bench.input_at(ms(100), touch);
    bench.input_at(ms(100), press);
    let mailbox = Mailbox::<1>::new();
    let mut toy = Toy::default();
    let mut display = bench.display();
    let mut timer = bench.timer();
    let mut wait = bench.wait(&mailbox);
    let mut touch_panel = bench.touch();
    let mut buttons = bench.buttons();
    let mut buffer = vec![0u16; usize::from(WIDTH) * 8];
    let mut host = Host::new(
        Seams {
            display: &mut display,
            timer: &mut timer,
            wait: &mut wait,
            touch: Some(&mut touch_panel),
            buttons: Some(&mut buttons),
        },
        &mailbox,
        &mut buffer,
    )
    .expect("a host");
    while !bench.done() {
        host.step(&mut toy);
    }
    assert_eq!(toy.inputs, [touch, press]);
    assert_eq!(mailbox.refused(), 0);
}

/// Damages the line under the panel's last, once, and nothing it shows.
#[derive(Default)]
struct BelowThePanel {
    told: bool,
}

impl Program for BelowThePanel {
    fn input(&mut self, _now: Time, _input: Input) {}

    fn advance(&mut self, _now: Time) {}

    fn next_deadline(&self) -> Option<Time> {
        None
    }

    fn damage(&mut self, damage: &mut LineDamage) {
        if !std::mem::replace(&mut self.told, true) {
            damage.add(HEIGHT, 1);
        }
    }

    fn draw(&mut self, band: Band, _width: u16, _pixels: &mut [u16]) {
        panic!("nothing the panel shows changed, yet {band:?} was drawn");
    }
}

#[test]
fn damage_below_the_panel_sends_nothing_and_is_no_frame() {
    let bench = Bench::new(WIDTH, HEIGHT, ms(1));
    let mailbox = Mailbox::<1>::new();
    let mut display = bench.display();
    let mut timer = bench.timer();
    let mut wait = bench.wait(&mailbox);
    let mut buffer = vec![0u16; usize::from(WIDTH) * 8];
    let mut host = Host::new(
        Seams {
            display: &mut display,
            timer: &mut timer,
            wait: &mut wait,
            touch: None,
            buttons: None,
        },
        &mailbox,
        &mut buffer,
    )
    .expect("a host");
    let turn = host.turn(&mut BelowThePanel::default());
    assert!(!turn.framed, "{turn:?}");
    assert_eq!(bench.take_flushed(), []);
    assert_eq!(host.stats().frames, 0, "{:?}", host.stats());
}

/// A display that counts the lines it is given and the frames it is told
/// are whole.
#[derive(Debug, Default)]
struct Whole {
    lines: u16,
    /// The lines there were at each frame's end.
    shown: Vec<u16>,
}

impl Display for Whole {
    fn size(&self) -> (u16, u16) {
        (WIDTH, HEIGHT)
    }

    fn flush(&mut self, band: Band, _pixels: &[u16]) {
        self.lines += band.rows;
    }

    fn shown(&mut self) {
        self.shown.push(self.lines);
    }
}

#[test]
fn a_display_is_told_when_a_frame_is_whole_and_only_then() {
    let bench = Bench::new(WIDTH, HEIGHT, ms(1_000));
    let mailbox = Mailbox::<1>::new();
    let mut display = Whole::default();
    let mut timer = bench.timer();
    let mut wait = bench.wait(&mailbox);
    let mut buffer = vec![0u16; usize::from(WIDTH) * 8];
    let mut host = Host::new(
        Seams {
            display: &mut display,
            timer: &mut timer,
            wait: &mut wait,
            touch: None,
            buttons: None,
        },
        &mailbox,
        &mut buffer,
    )
    .expect("a host");
    let mut toy = Toy::with_timers(&[500]);
    // The whole panel, in three bands; a turn with nothing to send; a line.
    assert!(host.turn(&mut toy).framed);
    assert!(!host.turn(&mut toy).framed);
    toy.pending.add(3, 1);
    assert!(host.turn(&mut toy).framed);
    assert_eq!(display.shown, [HEIGHT, HEIGHT + 1]);
}

/// The loop is asked before it sleeps: a caller that has what it wanted is
/// not left waiting for an input that never comes.
#[test]
fn a_loop_that_ends_does_not_sleep_first() {
    let bench = Bench::new(WIDTH, HEIGHT, ms(1_000));
    let mailbox = Mailbox::<1>::new();
    let mut display = bench.display();
    let mut timer = bench.timer();
    let mut wait = bench.wait(&mailbox);
    let mut buffer = vec![0u16; usize::from(WIDTH) * 8];
    let mut host = Host::new(
        Seams {
            display: &mut display,
            timer: &mut timer,
            wait: &mut wait,
            touch: None,
            buttons: None,
        },
        &mailbox,
        &mut buffer,
    )
    .expect("a host");
    let mut toy = Toy::with_timers(&[500]);
    host.run_while(&mut toy, |stats| stats.frames < 1);
    assert_eq!((host.stats().frames, host.stats().wakes), (1, 0));
    // The timer's frame is the second, one wake later.
    host.run_while(&mut toy, |stats| stats.frames < 2);
    assert_eq!((host.stats().frames, host.stats().wakes), (2, 1));
    assert_eq!(toy.ticks, 1);
}

#[test]
fn a_frame_sends_only_the_lines_that_changed() {
    let bench = Bench::new(WIDTH, HEIGHT, ms(1_000)).keeping_pixels();
    bench.tap_at(ms(100), Duration::from_millis(100), 4, 10);
    let mut toy = Toy::with_timers(&[500]);
    with_mailbox(|mailbox| {
        let mut display = bench.display();
        let mut timer = bench.timer();
        let mut wait = bench.wait(mailbox);
        let mut touch = bench.touch();
        let mut buffer = vec![0u16; usize::from(WIDTH) * 8];
        let mut host = Host::new(
            Seams {
                display: &mut display,
                timer: &mut timer,
                wait: &mut wait,
                touch: Some(&mut touch),
                buttons: None,
            },
            mailbox,
            &mut buffer,
        )
        .expect("a host");
        assert_eq!(host.band_rows(), 8);

        // The first frame is the whole panel, in bands the buffer holds.
        host.step(&mut toy);
        assert_eq!(
            bench.take_flushed(),
            [
                Band { top: 0, rows: 8 },
                Band { top: 8, rows: 8 },
                Band { top: 16, rows: 8 },
            ]
        );
        // The finger down: the mark's four lines and nothing else.
        host.step(&mut toy);
        assert_eq!(bench.take_flushed(), [Band { top: 10, rows: 4 }]);
        // The finger up: the same lines, cleared.
        host.step(&mut toy);
        assert_eq!(bench.take_flushed(), [Band { top: 10, rows: 4 }]);
        assert_eq!(bench.pixel(0, 11), Some(BACKGROUND));
        // The timer: its one line.
        host.step(&mut toy);
        assert_eq!(bench.take_flushed(), [Band { top: 0, rows: 1 }]);
        assert_eq!(bench.pixel(0, 0), Some(TICK));
        let stats = host.stats();
        assert_eq!(stats.frames, 4);
        assert_eq!(stats.lines, 24 + 4 + 4 + 1);
    });
}

#[test]
fn a_host_refuses_a_buffer_that_cannot_hold_a_line() {
    let bench = Bench::new(WIDTH, HEIGHT, ms(1));
    let mailbox = Mailbox::<1>::new();
    let mut display = bench.display();
    let mut timer = bench.timer();
    let mut wait = bench.wait(&mailbox);
    let mut buffer = vec![0u16; usize::from(WIDTH) - 1];
    let err = Host::new(
        Seams {
            display: &mut display,
            timer: &mut timer,
            wait: &mut wait,
            touch: None,
            buttons: None,
        },
        &mailbox,
        &mut buffer,
    )
    .expect_err("31 pixels hold no line of 32");
    assert_eq!(
        err,
        HostError::BufferTooSmall {
            pixels: 31,
            width: WIDTH
        }
    );
}

#[test]
fn the_mailbox_refuses_past_its_capacity_and_hands_the_message_back() {
    let mailbox = Mailbox::<2>::new();
    assert_eq!(mailbox.capacity(), 2);
    mailbox.send(Message::App(1)).expect("room");
    mailbox.send(Message::App(2)).expect("room");
    assert_eq!(
        mailbox.send(Message::App(3)),
        Err(Full(Message::App(3))),
        "a full mailbox hands the message back"
    );
    assert_eq!(mailbox.refused(), 1);
    assert_eq!(mailbox.pop(), Some(Message::App(1)));
    assert_eq!(mailbox.pop(), Some(Message::App(2)));
    assert_eq!(mailbox.pop(), None);
    assert!(mailbox.is_empty());
}

/// The waker's calls: this test's alone.
static WAKES: AtomicU32 = AtomicU32::new(0);

#[test]
fn each_message_the_mailbox_takes_wakes_the_loop_and_one_refused_does_not() {
    let mailbox = Mailbox::<2>::new();
    mailbox.set_waker(|| {
        WAKES.fetch_add(1, Ordering::SeqCst);
    });
    let wakes = || WAKES.load(Ordering::SeqCst);
    mailbox.send(Message::App(1)).expect("room");
    assert_eq!(wakes(), 1);
    mailbox.ready(Source::Touch);
    assert_eq!(wakes(), 2);
    mailbox.send(Message::App(2)).expect("room");
    assert_eq!(wakes(), 3);
    assert_eq!(mailbox.send(Message::App(3)), Err(Full(Message::App(3))));
    assert_eq!(wakes(), 3, "a refused message wakes no one");
    mailbox.pop();
    mailbox.pop();
    mailbox
        .send_coalesced(7, Message::App(4))
        .expect("room again");
    assert_eq!(wakes(), 4);
}

#[test]
fn a_device_that_says_ready_twice_is_told_once() {
    let mailbox = Mailbox::<2>::new();
    mailbox.ready(Source::Touch);
    mailbox.ready(Source::Touch);
    mailbox.ready(Source::Buttons);
    assert_eq!(mailbox.len(), 2);
    assert_eq!(mailbox.pop(), Some(Message::Ready(Source::Touch)));
    assert_eq!(mailbox.pop(), Some(Message::Ready(Source::Buttons)));
    assert_eq!(mailbox.pop(), None);
}

#[test]
fn a_full_mailbox_never_refuses_a_device_with_input() {
    // A knob's detent or a touch edge fires once: news refused here would
    // be input lost, since the handler has nowhere to keep it.
    let mailbox = Mailbox::<1>::new();
    mailbox.send(Message::App(1)).expect("room");
    assert_eq!(mailbox.send(Message::App(2)), Err(Full(Message::App(2))));
    mailbox.ready(Source::Touch);
    assert_eq!(mailbox.send(Message::Ready(Source::Buttons)), Ok(()));
    assert_eq!(mailbox.refused(), 1, "only the program's message");
    assert_eq!(mailbox.len(), 3);
    // Input first: the queue full of other messages does not hold it back.
    assert_eq!(mailbox.pop(), Some(Message::Ready(Source::Touch)));
    assert_eq!(mailbox.pop(), Some(Message::Ready(Source::Buttons)));
    assert_eq!(mailbox.pop(), Some(Message::App(1)));
    assert_eq!(mailbox.pop(), None);
}

#[test]
fn readiness_sent_coalesced_is_a_flag_too() {
    // The key is for queued messages: readiness under one is still told
    // once and never refused, however it is sent.
    let mailbox = Mailbox::<1>::new();
    mailbox.send(Message::App(1)).expect("room");
    assert_eq!(
        mailbox.send_coalesced(7, Message::Ready(Source::Touch)),
        Ok(())
    );
    mailbox.ready(Source::Touch);
    assert_eq!(
        mailbox.send_coalesced(7, Message::Ready(Source::Touch)),
        Ok(())
    );
    assert_eq!(mailbox.refused(), 0);
    assert_eq!(mailbox.pop(), Some(Message::Ready(Source::Touch)));
    assert_eq!(mailbox.pop(), Some(Message::App(1)));
    assert_eq!(mailbox.pop(), None);
}

#[test]
fn a_coalesced_message_replaces_the_one_waiting_under_its_key() {
    let mailbox = Mailbox::<2>::new();
    mailbox.send_coalesced(7, Message::App(1)).expect("room");
    mailbox.send(Message::App(9)).expect("room");
    mailbox
        .send_coalesced(7, Message::App(2))
        .expect("replaces, so no room is needed");
    assert_eq!(mailbox.pop(), Some(Message::App(2)), "keeps its place");
    assert_eq!(mailbox.pop(), Some(Message::App(9)));
}

#[test]
fn damage_merges_what_touches_and_keeps_apart_what_does_not() {
    let mut d = LineDamage::new();
    d.add(10, 4);
    d.add(20, 2);
    d.add(14, 2);
    assert_eq!(d.ranges(), [(10, 16), (20, 22)], "adjacent lines merge");
    d.add(15, 6);
    assert_eq!(d.ranges(), [(10, 22)], "a bridge merges both");
    assert_eq!(d.lines(), 12);
    d.add(0, 0);
    assert_eq!(d.ranges(), [(10, 22)], "no lines, no damage");
    d.clear();
    assert!(d.is_empty());
}

#[test]
fn damage_past_its_ranges_merges_the_closest_instead_of_growing() {
    let mut d = LineDamage::new();
    for i in 0..8 {
        d.add(i * 10, 1);
    }
    assert_eq!(d.ranges().len(), 8);
    // Closest to the range at 50.
    d.add(52, 1);
    assert_eq!(d.ranges().len(), 8);
    assert!(d.ranges().contains(&(50, 53)), "{:?}", d.ranges());
}

#[test]
fn bands_are_cut_to_the_buffer_and_clipped_to_the_panel() {
    let mut d = LineDamage::new();
    d.add(2, 3);
    d.add(20, 10);
    let bands: Vec<Band> = d.bands(24, 2).collect();
    assert_eq!(
        bands,
        [
            Band { top: 2, rows: 2 },
            Band { top: 4, rows: 1 },
            Band { top: 20, rows: 2 },
            Band { top: 22, rows: 2 },
        ]
    );
}
