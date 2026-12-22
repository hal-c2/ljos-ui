//! The platform services a scenario stands in for: the clipboard, system
//! dialogs, drags in and out, permissions, sensors, positions and the
//! links the program opens.

use ljos_runtime::Clock as _;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use ljos_engine::Engine;

use super::{HostSetting, LjosBackend, drop_action, failed};
use crate::backend::{Backend as _, BackendError, HeardSound, Platform, Result};

/// The program's tap on a microphone, kept while the scenario's program
/// listens, and what it heard.
pub(super) struct Ear {
    _tap: ljos_media::MicrophoneTap,
    heard: Arc<Mutex<Heard>>,
}

/// What a tap heard so far, counted as it hears it.
#[derive(Default)]
struct Heard {
    sound: HeardSound,
    /// The first channel's last sample, to count where it crosses zero.
    last: f32,
}

impl Heard {
    fn hear(&mut self, frame: &ljos_media::AudioFrame<'_>) {
        let channels = usize::from(frame.channels().max(1));
        for sample in frame.samples() {
            self.sound.loudest = self.sound.loudest.max(sample.abs());
        }
        for first in frame.samples().iter().step_by(channels) {
            if self.last < 0.0 && *first >= 0.0 {
                self.sound.cycles += 1;
            }
            self.last = *first;
        }
        self.sound.frames += frame.frames() as u64;
        self.sound.sample_rate = frame.sample_rate();
    }
}

impl LjosBackend {
    fn ear(&mut self) -> Result<&Ear> {
        self.live()?
            .ear
            .as_ref()
            .ok_or_else(|| failed("the program has no tap on a microphone"))
    }
}

impl Platform for LjosBackend {
    fn set_clipboard(&mut self, text: &str) -> Result<()> {
        let live = self.live()?;
        ljos_quick::Clipboard::of(&live.engine).set_text(&live.engine, text);
        live.settle()
    }

    fn set_clipboard_html(&mut self, html: &str) -> Result<()> {
        use ljos_text::rich::{ParseOptions, RichText, TextFormat};
        let live = self.live()?;
        let doc = RichText::parse(TextFormat::Rich, html, &ParseOptions::default(), &|c| {
            Some(c.into())
        });
        // The characters as a plain text editor takes them: paragraphs on
        // lines, an image as nothing.
        let text: String = doc.text().chars().filter(|c| *c != '\u{FFFC}').collect();
        ljos_quick::Clipboard::of(&live.engine).set_text(&live.engine, &text);
        ljos_platform::Platform::of(&live.engine)
            .clipboard()
            .set_html(html, &text)
            .map_err(failed)?;
        live.settle()
    }

    fn clipboard(&mut self) -> Result<String> {
        let live = self.live()?;
        Ok(ljos_quick::Clipboard::of(&live.engine).text())
    }

    fn system_dialogs(&mut self) -> Result<Vec<(String, String)>> {
        Ok(self.platform.shown())
    }

    fn answer_system_dialog(&mut self, answer: crate::backend::SystemDialogAnswer) -> Result<()> {
        self.desktop_only("answers a system dialog");
        self.platform.answer(answer)?;
        let live = self.live()?;
        ljos_platform::Platform::of(&live.engine).finish(&live.engine);
        live.settle()
    }

    fn unheard_system_answers(&mut self) -> Result<Vec<String>> {
        Ok(self.platform.unheard())
    }

    fn system_back(&mut self, step: crate::backend::BackSwipe, progress: f64) -> Result<()> {
        self.desktop_only("swipes back with the system");
        use crate::backend::BackSwipe;
        use ljos_quick::BackStep;
        let step = match step {
            BackSwipe::Started => BackStep::Started,
            BackSwipe::Progressed => BackStep::Progressed,
            BackSwipe::Cancelled => BackStep::Cancelled,
            BackSwipe::Invoked => BackStep::Invoked,
        };
        let live = self.live()?;
        let taken = ljos_quick::deliver_back(&live.engine, step, progress);
        live.settle()?;
        self.back_taken = Some(taken);
        Ok(())
    }

    fn back_taken(&mut self) -> Result<bool> {
        self.back_taken
            .ok_or_else(|| BackendError::Failed("the system's Back was not pressed".into()))
    }

    fn open_link(&mut self, url: &str) -> Result<()> {
        let live = self.live()?;
        use crate::backend::LinkOutcome;
        use ljos_quick::Delivery;
        let taken = match ljos_quick::deliver_url(&live.engine, url) {
            Delivery::Taken => LinkOutcome::Taken,
            Delivery::Waiting => LinkOutcome::Waiting,
            Delivery::NotTaken => LinkOutcome::LeftToSystem,
        };
        live.settle()?;
        self.link_taken = Some(taken);
        Ok(())
    }

    fn link_taken(&mut self) -> Result<crate::backend::LinkOutcome> {
        self.link_taken
            .ok_or_else(|| BackendError::Failed("the application was opened at no link".into()))
    }

    fn own_code_takes_links(&mut self, scheme: &str) -> Result<()> {
        let got = Rc::default();
        if let Some(live) = self.live.as_ref() {
            take_own_links(&live.engine, scheme, &got);
        }
        self.own_links = Some((scheme.to_owned(), got));
        Ok(())
    }

    fn own_code_links(&mut self) -> Result<Vec<String>> {
        let (_, got) = self.own_links.as_ref().ok_or_else(|| {
            BackendError::Failed("the application's own code takes no links".into())
        })?;
        Ok(got.borrow().clone())
    }

    fn system_dialogs_stay(&mut self) -> Result<()> {
        self.platform.dialogs_stay();
        Ok(())
    }

    fn drag_from_outside(&mut self, step: &crate::backend::OutsideDrag) -> Result<()> {
        self.desktop_only("drags something in from another application");
        use crate::backend::OutsideDrag;
        use ljos_platform::{DragData, ExternalDrag};
        let actions = self.outside_actions;
        let live = self.live()?;
        let drag = match step {
            OutsideDrag::Enter { formats, at } => {
                live.outside_at = *at;
                ExternalDrag::Entered {
                    data: DragData::from_formats(formats.iter().map(|(f, d)| (f, d.as_bytes()))),
                    at: Some(*at),
                    actions,
                }
            }
            OutsideDrag::Offer { formats, at } => ExternalDrag::Offered {
                formats: formats.clone(),
                at: *at,
                actions,
            },
            OutsideDrag::Move(at) => {
                live.outside_at = *at;
                ExternalDrag::moved(*at)
            }
            OutsideDrag::Propose(name) => {
                let proposed = drop_action(name)?;
                self.outside_actions.proposed = proposed;
                let live = self.live()?;
                ExternalDrag::Moved {
                    at: live.outside_at,
                    actions: Some(ljos_platform::DragActions {
                        allowed: actions.allowed,
                        proposed,
                    }),
                }
            }
            OutsideDrag::Leave => ExternalDrag::Left,
            // What it carries was said when it came in.
            OutsideDrag::Drop => ExternalDrag::Dropped {
                data: DragData::default(),
                at: None,
            },
        };
        let live = self.live()?;
        live.outside_taken = ljos_platform::external_drag(&live.engine, &drag);
        live.settle()
    }

    fn outside_drag_action(&mut self) -> Result<Option<String>> {
        Ok(self.live()?.outside_taken.map(|a| a.name().to_owned()))
    }

    fn outside_drags_allow(&mut self, allowed: &[String], proposed: &str) -> Result<()> {
        self.outside_actions = ljos_platform::DragActions {
            allowed: allowed
                .iter()
                .map(|a| drop_action(a))
                .collect::<Result<_>>()?,
            proposed: drop_action(proposed)?,
        };
        Ok(())
    }

    fn drags_out(&mut self) -> Result<()> {
        self.platform.carry_drags_out();
        if let Some(live) = &self.live {
            self.platform.install_drag_out(&live.engine);
        }
        Ok(())
    }

    fn drag_out_asked(&mut self) -> Result<Option<crate::backend::DragOutAsked>> {
        self.live()?.settle()?;
        Ok(self
            .platform
            .drag_out()
            .and_then(|out| out.asked())
            .map(|drag| crate::backend::DragOutAsked {
                formats: drag
                    .data
                    .formats()
                    .into_iter()
                    .map(|f| {
                        let data = drag.data.data(&f).unwrap_or_default();
                        (f, data)
                    })
                    .collect(),
                allowed: drag
                    .actions
                    .allowed
                    .iter()
                    .map(|a| a.name().to_owned())
                    .collect(),
                proposed: drag.actions.proposed.name().to_owned(),
            }))
    }

    fn drag_out_given_up(&mut self) -> Result<bool> {
        self.live()?.settle()?;
        Ok(self.platform.drag_out().is_some_and(|out| out.given_up()))
    }

    fn drag_out_ends(&mut self, action: Option<&str>) -> Result<()> {
        self.desktop_only("ends a drag out of the window");
        let action = action.map(drop_action).transpose()?;
        let out = self
            .platform
            .drag_out()
            .cloned()
            .ok_or_else(|| BackendError::Failed("the window system carries no drags".into()))?;
        let live = self.live()?;
        if !out.end(&live.engine, action) {
            return Err(BackendError::Failed(
                "no drag out of the window is under way".into(),
            ));
        }
        live.settle()
    }

    fn drag_out_comes_back(&mut self, at: (f64, f64)) -> Result<()> {
        self.desktop_only("brings a drag back into the window");
        let asked = self
            .platform
            .drag_out()
            .and_then(|out| out.asked())
            .ok_or_else(|| {
                BackendError::Failed("no drag out of the window was asked for".into())
            })?;
        let live = self.live()?;
        live.outside_at = at;
        live.outside_taken = ljos_platform::external_drag(
            &live.engine,
            &ljos_platform::ExternalDrag::Entered {
                data: asked.data,
                at: Some(at),
                actions: asked.actions,
            },
        );
        live.settle()
    }

    fn copy_elsewhere(&mut self, text: &str) -> Result<()> {
        let live = self.live()?;
        // Straight to the clipboard, behind the application's back.
        ljos_platform::Platform::of(&live.engine)
            .clipboard()
            .set_text(ljos_platform::ClipboardMode::Clipboard, text)
            .map_err(failed)?;
        live.settle()
    }

    fn copy_picture_elsewhere(&mut self, width: u32, height: u32) -> Result<()> {
        let live = self.live()?;
        let rgba = vec![0; width as usize * height as usize * 4];
        ljos_platform::Platform::of(&live.engine)
            .clipboard()
            .set_image(ljos_platform::ClipboardImage {
                width: width as usize,
                height: height as usize,
                rgba,
            })
            .map_err(failed)?;
        live.settle()
    }

    fn permissions_ask(&mut self) -> Result<()> {
        if self.live.is_some() {
            return Err(failed(
                "say that the system asks for permissions before the QML",
            ));
        }
        self.platform.permissions_ask();
        Ok(())
    }

    fn add_sensor(&mut self, kind: &str) -> Result<()> {
        if self.live.is_some() {
            return Err(failed("say what sensors the system has before the QML"));
        }
        self.platform.add_sensor(kind)
    }

    fn sensor_reads(&mut self, kind: &str, values: &[f64]) -> Result<()> {
        self.desktop_only("gives a sensor reading");
        let timestamp = self.live()?.clock.now().as_micros();
        self.platform.sensor_reads(kind, timestamp, values)?;
        let live = self.live()?;
        ljos_platform::Platform::of(&live.engine).finish(&live.engine);
        live.settle()
    }

    fn add_camera(&mut self, name: &str) -> Result<()> {
        if self.live.is_some() {
            return Err(failed("say what cameras the system has before the QML"));
        }
        self.platform.add_camera(name);
        Ok(())
    }

    fn camera_captures(&mut self, name: &str, width: u32, height: u32) -> Result<()> {
        self.desktop_only("gives a camera picture");
        self.live()?;
        self.platform.camera_captures(name, width, height)?;
        let live = self.live()?;
        ljos_platform::Platform::of(&live.engine).finish(&live.engine);
        live.settle()
    }

    fn camera_disconnected(&mut self, name: &str) -> Result<()> {
        self.live()?;
        self.platform.camera_disconnected(name)?;
        let live = self.live()?;
        ljos_platform::Platform::of(&live.engine).finish(&live.engine);
        live.settle()
    }

    fn add_microphone(&mut self, name: &str, hertz: f64, level: f32) -> Result<()> {
        if self.live.is_some() {
            return Err(failed("say what microphones the system has before the QML"));
        }
        self.platform.add_microphone(name, hertz, level);
        Ok(())
    }

    fn microphone_disconnected(&mut self, name: &str) -> Result<()> {
        self.live()?;
        self.platform.microphone_disconnected(name)?;
        let live = self.live()?;
        ljos_platform::Platform::of(&live.engine).finish(&live.engine);
        live.settle()
    }

    fn microphones_capturing(&mut self) -> Result<Vec<String>> {
        Ok(self.platform.microphones_capturing())
    }

    fn use_fake_media_devices(&mut self) -> Result<()> {
        if self.live.is_some() {
            return Err(failed("say what devices the system has before the QML"));
        }
        self.platform.use_fake_devices();
        Ok(())
    }

    fn add_speaker(&mut self) -> Result<()> {
        if self.live.is_some() {
            return Err(failed("say what speaker the system has before the QML"));
        }
        self.platform.add_speaker();
        Ok(())
    }

    fn speaker_plays(&mut self, ms: u64) -> Result<(u32, Vec<f32>)> {
        // What came before is another step's.
        self.platform.speaker_played()?;
        self.advance(ms)?;
        self.platform.speaker_played()
    }

    fn tap_microphone(&mut self, path: &str) -> Result<()> {
        let live = self.live()?;
        let input = live.find(path)?;
        // The old tap goes first, as a program that taps again lets go.
        live.ear = None;
        let heard = Arc::new(Mutex::new(Heard::default()));
        let into = Arc::clone(&heard);
        let tap = ljos_media::tap_microphone(&live.engine, input, move |frame| {
            into.lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .hear(frame);
        })
        .map_err(failed)?;
        live.ear = Some(Ear { _tap: tap, heard });
        ljos_platform::Platform::of(&live.engine).finish(&live.engine);
        live.settle()
    }

    fn stop_tapping_microphone(&mut self) -> Result<()> {
        let live = self.live()?;
        if live.ear.take().is_none() {
            return Err(failed("the program has no tap on a microphone"));
        }
        ljos_platform::Platform::of(&live.engine).finish(&live.engine);
        live.settle()
    }

    fn forget_heard_sound(&mut self) -> Result<()> {
        let ear = self.ear()?;
        *ear.heard
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Heard::default();
        Ok(())
    }

    fn heard_sound(&mut self) -> Result<HeardSound> {
        let ear = self.ear()?;
        let heard = ear
            .heard
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Ok(heard.sound.clone())
    }

    fn system_position(&mut self, latitude: f64, longitude: f64, altitude: f64) -> Result<()> {
        self.desktop_only("gives a position");
        if self.live.is_some() {
            return Err(failed("say where the system is before the QML"));
        }
        self.platform.system_position(latitude, longitude, altitude);
        Ok(())
    }

    fn system_position_moves(
        &mut self,
        latitude: f64,
        longitude: f64,
        altitude: f64,
    ) -> Result<()> {
        self.desktop_only("moves the position");
        self.platform
            .position_moves(latitude, longitude, altitude)?;
        let live = self.live()?;
        ljos_platform::Platform::of(&live.engine).finish(&live.engine);
        live.settle()
    }

    fn platform_os(&mut self, os: &str) -> Result<()> {
        if self.live.is_some() {
            return Err(failed("say which system it is before the QML"));
        }
        self.platform.set_os(os);
        Ok(())
    }

    fn title_bar_over_window(&mut self, height: f64) -> Result<()> {
        if self.live.is_some() {
            return Err(failed("say what the title bar covers before the QML"));
        }
        self.platform.set_title_bar(height);
        Ok(())
    }

    fn system_menu_bar(&mut self) -> Result<()> {
        if self.live.is_some() {
            return Err(failed(
                "say that the system shows menu bars of its own before the QML",
            ));
        }
        self.platform.system_menu_bar();
        Ok(())
    }

    fn system_menu_bar_shown(&mut self) -> Result<Option<ljos_platform::SystemBar>> {
        Ok(self.platform.system_menu_bar_shown())
    }

    fn choose_in_system_menu_bar(&mut self, path: &[String]) -> Result<()> {
        self.desktop_only("chooses in the system menu bar");
        let bar = self
            .platform
            .system_menu_bar_shown()
            .ok_or_else(|| failed("the system shows no menu bar"))?;
        let parts: Vec<&str> = path.iter().map(String::as_str).collect();
        let item = bar
            .item(&parts)
            .ok_or_else(|| failed(format!("no item {path:?} in\n{bar}")))?;
        // As the system does: a disabled item cannot be chosen.
        let (id, enabled) = (item.id, item.enabled);
        let live = self.live()?;
        if enabled {
            ljos_controls::system_menu::choose(&live.engine, id);
        }
        live.settle()
    }

    fn choose_in_application_menu(&mut self, text: &str) -> Result<()> {
        self.desktop_only("chooses in the application menu");
        let bar = self
            .platform
            .system_menu_bar_shown()
            .ok_or_else(|| failed("the system shows no menu bar"))?;
        let item = bar.application_item(text).map(|i| i.id);
        let live = self.live()?;
        match (text, item) {
            ("Quit", _) => ljos_controls::system_menu::quit(&live.engine),
            (_, Some(id)) => {
                ljos_controls::system_menu::choose(&live.engine, id);
            }
            (_, None) => return Err(failed(format!("no {text:?} in the application menu"))),
        }
        live.settle()
    }

    fn system_toolbars(&mut self) -> Result<()> {
        if self.live.is_some() {
            return Err(failed(
                "say that the system shows toolbars of its own before the QML",
            ));
        }
        self.platform.system_toolbars();
        Ok(())
    }

    fn system_toolbars_shown(&mut self) -> Result<Vec<ljos_platform::SystemToolbar>> {
        Ok(self.platform.system_toolbars_shown())
    }

    fn choose_in_system_toolbar(&mut self, text: &str) -> Result<()> {
        self.desktop_only("chooses in a system toolbar");
        let shown = self.platform.system_toolbars_shown();
        let item = shown
            .iter()
            .find_map(|t| t.item_named(text))
            .ok_or_else(|| failed(format!("no item {text:?} in the system's toolbars")))?;
        // As the system does: a disabled item cannot be chosen.
        let (id, enabled) = (item.id, item.enabled);
        let live = self.live()?;
        if enabled {
            ljos_controls::system_toolbar::choose(&live.engine, id);
        }
        live.settle()
    }

    fn opened_urls(&mut self) -> Result<Vec<String>> {
        Ok(self.platform.opened_urls())
    }

    fn permission_requests(&mut self) -> Result<Vec<String>> {
        Ok(self.platform.permission_requests())
    }

    fn answer_permission(&mut self, name: &str, granted: bool) -> Result<()> {
        self.desktop_only("answers a permission request");
        self.platform.answer_permission(name, granted)?;
        let live = self.live()?;
        ljos_platform::Platform::of(&live.engine).finish(&live.engine);
        live.settle()
    }

    fn badge_at_start(&mut self, count: u32) -> Result<()> {
        if self.live.is_some() {
            return Err(failed(
                "say what the application's badge is as it starts before the QML",
            ));
        }
        self.platform.badge_at_start(count);
        Ok(())
    }

    fn badge_shown(&mut self) -> Result<u32> {
        Ok(self.platform.badge_shown())
    }

    fn window_backdrop(&mut self, object: &str) -> Result<Option<crate::backend::BackdropAsked>> {
        let live = self.live()?;
        let win = live.find(object)?;
        let spec = ljos_controls::WindowSystem::of(&live.engine)
            .spec(&live.engine, win)
            .ok_or_else(|| failed(format!("\"{object}\" is no window")))?;
        use ljos_controls::WindowBackdrop as B;
        let kind = match spec.backdrop {
            B::None => return Ok(None),
            B::Blur => "blurred",
            B::Glass => "glass",
        };
        let look = match spec.color_scheme {
            ljos_quick::ColorScheme::Light => "light",
            ljos_quick::ColorScheme::Dark => "dark",
            ljos_quick::ColorScheme::Unknown => "the system's",
        };
        Ok(Some(crate::backend::BackdropAsked { kind, look }))
    }

    fn title_bar_buttons(&mut self, object: &str) -> Result<Vec<&'static str>> {
        let live = self.live()?;
        let win = live.find(object)?;
        let spec = ljos_controls::WindowSystem::of(&live.engine)
            .spec(&live.engine, win)
            .ok_or_else(|| failed(format!("\"{object}\" is no window")))?;
        let b = ljos_controls::TitleBarButtons::of(spec.flags);
        Ok([
            (b.minimize, "minimize"),
            (b.maximize, "maximize"),
            (b.close, "close"),
        ]
        .into_iter()
        .filter_map(|(on, name)| on.then_some(name))
        .collect())
    }

    fn xhr_local_read(&mut self) -> Result<()> {
        self.apply_or_queue(HostSetting::XhrLocalRead)
    }

    fn allow_files(&mut self, write: bool, dir: &str) -> Result<()> {
        let access = if write {
            ljos_platform::FileAccess::Write
        } else {
            ljos_platform::FileAccess::Read
        };
        // The scenario's files are at the root of its sandbox.
        let dir = std::path::PathBuf::from(format!("/{}", dir.trim_start_matches('/')));
        self.apply_or_queue(HostSetting::Files(access, dir))
    }

    fn no_external_drops(&mut self) -> Result<()> {
        self.apply_or_queue(HostSetting::NoExternalDrops)
    }

    fn backdrop_support(&mut self, blur: bool, glass: bool) -> Result<()> {
        self.apply_or_queue(HostSetting::Backdrops(ljos_controls::BackdropSupport {
            blur,
            glass,
        }))
    }
}

/// The application's own code takes the links of `scheme`, as an
/// application that handles links in Rust does, and keeps them in `got`.
pub(super) fn take_own_links(engine: &Engine, scheme: &str, got: &Rc<RefCell<Vec<String>>>) {
    let scheme = scheme.to_owned();
    let got = Rc::clone(got);
    ljos_quick::set_link_handler(engine, move |_, url| {
        let ours = url
            .split_once(':')
            .is_some_and(|(s, _)| s.eq_ignore_ascii_case(&scheme));
        if ours {
            got.borrow_mut().push(url.to_owned());
        }
        ours
    });
}
