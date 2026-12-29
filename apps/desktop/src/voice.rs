//! Sound: what Lumi needs to listen and speak, how to get it, and the button that
//! plays a text. All of it runs on this computer.

use app_core::AppCore;
use app_core::api::{
    AudioDeviceView, AudioDevices, AudioTestReport, AudioTestRequest, DownloadRequest,
    DownloadState, Downloadable, EngineId, EngineState, ModelRoleView, ModelView, ServerEvent,
    SpeakRequest,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    Context, Div, FocusHandle, FontWeight, Role, Subscription, Window, div, px, relative,
};

use crate::backend::Backend;
use crate::tokens::*;
use crate::ui::{Icon, Look, chip, icon, labelled, note, passage, primary, problem, say, success};

/// How long the microphone test listens.
const TEST_MS: u32 = 3_000;
const METER_BARS: u8 = 12;

/// What this program can do with sound now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sound {
    /// This build can use a microphone and speakers.
    pub built: bool,
    /// Lumi hears the learner.
    pub hears: bool,
    /// Lumi speaks, and listening tasks can be played.
    pub speaks: bool,
}

impl Sound {
    pub fn of(core: &AppCore) -> Self {
        let engines = core.snapshot().engines;
        let has = |id| {
            let engine = engines.iter().find(|engine| engine.id == id);
            engine.is_some_and(|engine| engine.state != EngineState::Unavailable)
        };
        let built = has(EngineId::AudioInput) && has(EngineId::AudioOutput);
        Self {
            built,
            hears: built && has(EngineId::Vad) && has(EngineId::Stt),
            speaks: built && has(EngineId::Tts),
        }
    }

    pub fn ready(self) -> bool {
        self.hears && self.speaks
    }
}

/// The loudness of the microphone as a row of bars. The words next to it say the
/// same, so a screen reader is told nothing here.
pub fn meter(level: f32, look: Look) -> Div {
    let t = look.theme;
    // Loudness is felt as the root of the level.
    let lit = level.clamp(0., 1.).sqrt() * f32::from(METER_BARS);
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(3.))
        .children((0..METER_BARS).map(|at| {
            div()
                .w(px(5.))
                .h(px(18.))
                .rounded(RADIUS_PILL)
                .bg(if f32::from(at) < lit {
                    t.text
                } else {
                    t.border
                })
        }))
}

// ---- playing a text ------------------------------------------------------------

/// The button that plays a text aloud, and stops it again.
pub struct Listen {
    backend: Backend,
    what: SpeakRequest,
    /// How often it can still be played, when that is limited.
    left: Option<u32>,
    state: Playing,
    /// The one line that plays, when it is not the whole text.
    line: Option<usize>,
    /// What to play once the present sound has stopped.
    next: Option<Option<usize>>,
    problem: Option<String>,
    pub focus: FocusHandle,
    _stop: Subscription,
}

#[derive(Clone, Copy, PartialEq)]
enum Playing {
    No,
    /// The voice is being loaded.
    Soon,
    Yes,
}

impl Listen {
    pub fn new(
        backend: Backend,
        what: SpeakRequest,
        left: Option<u32>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Self {
        backend.listen(window, cx, Self::heard);
        Self {
            backend,
            what,
            left,
            state: Playing::No,
            line: None,
            next: None,
            problem: None,
            focus: cx.focus_handle(),
            // The next task starts in silence.
            _stop: cx.on_release(|listen, _| {
                if listen.state != Playing::No {
                    listen.backend.hush();
                }
            }),
        }
    }

    fn heard(&mut self, event: ServerEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.state == Playing::No {
            return;
        }
        match event {
            ServerEvent::Playing { playing: true, .. } => self.state = Playing::Yes,
            ServerEvent::Playing { playing: false, .. } => {
                self.state = Playing::No;
                if let Some(line) = self.next.take() {
                    self.play(line, window, cx);
                }
            }
            ServerEvent::Error {
                session_id: None, ..
            } => {
                self.state = Playing::No;
                self.problem = Some(Look::of(cx).copy.sound_failed.to_owned());
            }
            _ => return,
        }
        cx.notify();
    }

    pub fn playing(&self, line: usize) -> bool {
        self.state != Playing::No && self.line == Some(line)
    }

    /// Plays the whole text or one line of it. What plays already stops.
    pub fn play(&mut self, line: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        match self.state {
            Playing::Soon => return,
            Playing::Yes => {
                self.next = (self.line != line).then_some(line);
                return self.backend.hush();
            }
            Playing::No => {}
        }
        self.state = Playing::Soon;
        self.line = line;
        self.problem = None;
        cx.notify();
        let mut what = self.what.clone();
        if let SpeakRequest::Activity { line: only, .. } = &mut what {
            *only = line.and_then(|line| u32::try_from(line).ok());
        }
        self.backend.run(
            window,
            cx,
            |core| async move { core.speak(what).await },
            |listen, accepted, _, cx| {
                match accepted {
                    Ok(_) => listen.left = listen.left.map(|left| left.saturating_sub(1)),
                    Err(error) => {
                        tracing::warn!(%error, "a text could not be played");
                        listen.state = Playing::No;
                        listen.problem = Some(Look::of(cx).copy.sound_failed.to_owned());
                    }
                }
                cx.notify();
            },
        );
    }
}

impl Render for Listen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let (t, copy) = (look.theme, look.copy);
        let state = if self.line.is_some() {
            Playing::No
        } else {
            self.state
        };
        let (sign, label) = match state {
            Playing::No => (Icon::Play, copy.play),
            Playing::Soon => (Icon::Play, copy.play_soon),
            Playing::Yes => (Icon::Stop, copy.play_stop),
        };
        let spent = self.left == Some(0) && self.state == Playing::No;
        div()
            .flex()
            .flex_col()
            .gap(SPACE_2)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(SPACE_4)
                    .child(
                        chip("play", label, look)
                            .track_focus(&self.focus)
                            .h(CONTROL_HEIGHT)
                            .gap(SPACE_2)
                            .flex_row_reverse()
                            .disabled(spent || self.state == Playing::Soon)
                            .child(icon(sign, px(20.), t.text))
                            .on_click(
                                cx.listener(|listen, _, window, cx| listen.play(None, window, cx)),
                            ),
                    )
                    .children(
                        self.left
                            .map(|left| note("plays-left", copy.plays_left(left), look)),
                    ),
            )
            .children(self.problem.clone().map(|why| problem(why, look)))
    }
}

// ---- getting ready -------------------------------------------------------------

/// Gets the speech models, then lets the learner choose and try the microphone.
pub struct Setup {
    backend: Backend,
    /// The models to get, one for each part of the voice that is missing. `None`
    /// while the list is read, an empty list when this version offers none.
    offer: Option<Result<Vec<ModelView>, String>>,
    fetching: bool,
    paused: bool,
    problem: Option<String>,
    devices: Option<Result<AudioDevices, String>>,
    /// Whose list is open: 0 for the microphones, 1 for the speakers.
    changing: Option<usize>,
    change: [FocusHandle; 2],
    testing: bool,
    level: f32,
    report: Option<Result<AudioTestReport, String>>,
}

/// The first model that can be downloaded for each missing part. The order of the
/// manifest says which one the project recommends.
fn pick(models: Vec<ModelView>, missing: &[ModelRoleView]) -> Vec<ModelView> {
    let picked: Vec<ModelView> = missing
        .iter()
        .filter_map(|role| {
            let mut fitting = models.iter().filter(|model| model.role == *role);
            fitting.find(|model| model.downloadable == Downloadable::Yes)
        })
        .cloned()
        .collect();
    // A part of a voice is of no use.
    if picked.len() == missing.len() {
        picked
    } else {
        Vec::new()
    }
}

/// The device in use: the learner's choice, or else the computer's own.
fn current(devices: &[AudioDeviceView]) -> Option<usize> {
    let chosen = devices.iter().position(|device| device.is_selected);
    chosen.or_else(|| devices.iter().position(|device| device.is_default))
}

impl Setup {
    pub fn new(backend: Backend, window: &mut Window, cx: &mut Context<Self>) -> Self {
        backend.listen(window, cx, Self::heard);
        let mut setup = Self {
            fetching: backend.fetched().is_some(),
            backend,
            offer: None,
            paused: false,
            problem: None,
            devices: None,
            changing: None,
            change: [cx.focus_handle(), cx.focus_handle()],
            testing: false,
            level: 0.,
            report: None,
        };
        setup.look(window, cx);
        setup
    }

    fn sound(&self) -> Sound {
        Sound::of(self.backend.core())
    }

    /// Reads what is missing, or the devices when nothing is.
    fn look(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        let sound = self.sound();
        if !sound.built {
            return;
        }
        if sound.ready() {
            self.fetching = false;
            return self.backend.run(
                window,
                cx,
                |core| async move { core.audio_devices().await },
                |setup, devices, _, cx| {
                    let copy = Look::of(cx).copy;
                    setup.devices = Some(devices.map_err(|error| {
                        tracing::warn!(%error, "the audio devices could not be listed");
                        copy.no_devices.to_owned()
                    }));
                    cx.notify();
                },
            );
        }
        self.backend.run(
            window,
            cx,
            |core| async move { core.models().await },
            |setup, list, _, cx| {
                let engines = setup.backend.core().snapshot().engines;
                let missing: Vec<ModelRoleView> = [
                    (EngineId::Vad, ModelRoleView::Vad),
                    (EngineId::Stt, ModelRoleView::Stt),
                    (EngineId::Tts, ModelRoleView::Tts),
                ]
                .into_iter()
                .filter(|(id, _)| {
                    engines
                        .iter()
                        .any(|e| e.id == *id && e.state == EngineState::Unavailable)
                })
                .map(|(_, role)| role)
                .collect();
                let copy = Look::of(cx).copy;
                setup.offer = Some(match list {
                    Ok(list) => Ok(pick(list.models, &missing)),
                    Err(error) => Err(copy.problem(&error)),
                });
                cx.notify();
            },
        );
    }

    fn heard(&mut self, event: ServerEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            ServerEvent::DownloadProgress { state, .. } => match state {
                DownloadState::Running => cx.notify(),
                // The offer stays on screen until all of it is here.
                DownloadState::Done if self.sound().ready() || !self.fetching => {
                    self.look(window, cx);
                }
                DownloadState::Done => cx.notify(),
                DownloadState::Cancelled | DownloadState::Failed => {
                    self.fetching = false;
                    self.paused = state == DownloadState::Cancelled;
                    let failed = state == DownloadState::Failed;
                    self.problem = failed.then(|| Look::of(cx).copy.fetch_failed.to_owned());
                    self.look(window, cx);
                }
            },
            ServerEvent::MicLevel { level, .. } if self.testing => {
                self.level = level;
                cx.notify();
            }
            _ => {}
        }
    }

    /// Downloads what is missing. The licences are on screen next to the button.
    fn fetch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Ok(offer)) = &self.offer else { return };
        let wanted: Vec<_> = offer
            .iter()
            .map(|model| {
                let licence = DownloadRequest {
                    accept_licence: true,
                    license: model.licence.license.clone(),
                    license_url: model.licence.license_url.clone(),
                };
                (model.id.clone(), licence)
            })
            .collect();
        let total = offer.iter().map(|model| model.size_bytes).sum();
        self.fetching = true;
        self.paused = false;
        self.problem = None;
        cx.notify();
        let work = self.backend.fetch(wanted, total);
        self.backend.run(
            window,
            cx,
            |_| work,
            |setup, fetched, window, cx| {
                if let Err(error) = fetched {
                    setup.fetching = false;
                    setup.problem = Some(Look::of(cx).copy.problem(&error));
                    setup.look(window, cx);
                }
            },
        );
    }

    fn pause(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.backend.run(
            window,
            cx,
            |core| async move {
                let list = core.models().await?;
                match list.models.iter().find(|model| model.downloading) {
                    Some(model) => core.cancel_download(&model.id).map(|_| ()),
                    None => Ok(()),
                }
            },
            |_, paused, _, _| {
                if let Err(error) = paused {
                    tracing::warn!(%error, "the download could not be paused");
                }
            },
        );
    }

    /// Records a moment and plays it back, on these devices from now on.
    fn test(
        &mut self,
        input_id: Option<String>,
        output_id: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.testing {
            return;
        }
        self.testing = true;
        self.level = 0.;
        self.report = None;
        cx.notify();
        let request = AudioTestRequest {
            duration_ms: TEST_MS,
            play_back: true,
            input_id,
            output_id,
            remember: true,
        };
        self.backend.run(
            window,
            cx,
            |core| async move {
                let report = core.audio_test(request).await;
                Ok((report, core.audio_devices().await?))
            },
            |setup, tested, _, cx| {
                let copy = Look::of(cx).copy;
                setup.testing = false;
                setup.level = 0.;
                match tested {
                    Ok((report, devices)) => {
                        setup.devices = Some(Ok(devices));
                        setup.report = Some(report.map_err(|error| {
                            tracing::warn!(%error, "the microphone test failed");
                            copy.test_failed.to_owned()
                        }));
                    }
                    Err(error) => {
                        tracing::warn!(%error, "the audio devices could not be listed");
                        setup.report = Some(Err(copy.test_failed.to_owned()));
                    }
                }
                cx.notify();
            },
        );
    }

    fn offer(&self, offer: &[ModelView], look: Look, cx: &Context<Self>) -> Div {
        let (t, copy) = (look.theme, look.copy);
        let rows = offer.iter().enumerate().map(|(at, model)| {
            let name = match model.role {
                ModelRoleView::Vad => copy.part_vad,
                ModelRoleView::Stt => copy.part_stt,
                ModelRoleView::Tts | ModelRoleView::Pron => copy.part_tts,
            };
            let url = model.licence.license_url.clone();
            let licence = copy.licence(&model.licence.license);
            let terms = model.licence.text.as_ref();
            let terms = terms.filter(|_| model.licence.needs_review);
            div()
                .id(("model", at))
                .flex()
                .flex_col()
                .gap(SPACE_2)
                .py(SPACE_3)
                .border_t_1()
                .border_color(t.border)
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_x(SPACE_4)
                        .gap_y(SPACE_2)
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(200.))
                                .child(
                                    div()
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(say("part", name)),
                                )
                                .child(note(
                                    "size",
                                    format!("{} · {licence}", copy.megabytes(model.size_bytes)),
                                    look,
                                )),
                        )
                        .child(
                            chip("licence", copy.read_licence, look)
                                .accessibility_label(format!("{}: {licence}", copy.read_licence))
                                .on_click(move |_, _, cx| cx.open_url(&url)),
                        ),
                )
                // Terms with limits are read here, not behind a link.
                .children(terms.map(|text| {
                    div()
                        .flex()
                        .flex_col()
                        .gap(SPACE_2)
                        .child(note("terms", copy.licence_limits, look))
                        .child(passage(text, look))
                }))
        });
        let action = if self.fetching {
            self.progress(look, cx)
        } else {
            let total = offer.iter().map(|model| model.size_bytes).sum();
            let label = if self.paused {
                copy.fetch_on.to_owned()
            } else {
                copy.fetch(total)
            };
            div()
                .flex()
                .flex_col()
                .items_start()
                .gap(SPACE_3)
                .children(self.problem.clone().map(|why| problem(why, look)))
                .when(self.paused, |part| {
                    part.child(note("paused", copy.fetch_paused, look))
                })
                .child(
                    primary("fetch", label, look)
                        .on_click(cx.listener(|setup, _, window, cx| setup.fetch(window, cx))),
                )
                .child(note("agree", copy.fetch_agree, look))
        };
        div()
            .flex()
            .flex_col()
            .gap(SPACE_5)
            .child(say("why", copy.voice_why))
            .child(div().children(rows))
            .child(action)
    }

    fn progress(&self, look: Look, cx: &Context<Self>) -> Div {
        let (t, copy) = (look.theme, look.copy);
        let (got, total) = self.backend.fetched().unwrap_or_default();
        #[allow(clippy::cast_precision_loss)]
        let part = (got as f32 / total.max(1) as f32).min(1.);
        let line = copy.fetched(got, total);
        div()
            .flex()
            .flex_col()
            .gap(SPACE_3)
            .child(
                div()
                    .id("fetching")
                    .role(Role::ProgressIndicator)
                    .aria_label(line.clone())
                    .aria_min_numeric_value(0.)
                    .aria_max_numeric_value(1.)
                    .aria_numeric_value(f64::from(part))
                    .w_full()
                    .h(px(10.))
                    .rounded(RADIUS_PILL)
                    .bg(t.border)
                    .child(
                        div()
                            .h_full()
                            .w(relative(part))
                            .rounded(RADIUS_PILL)
                            .bg(t.accent),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(SPACE_4)
                    .child(div().child(say("fetched", line)).child(note(
                        "stay",
                        copy.fetch_stay,
                        look,
                    )))
                    .child(
                        chip("pause", copy.fetch_pause, look)
                            .on_click(cx.listener(|setup, _, window, cx| setup.pause(window, cx))),
                    ),
            )
    }

    fn devices(&self, devices: &AudioDevices, look: Look, cx: &Context<Self>) -> Div {
        let copy = look.copy;
        // Only the one in use, because a computer can have ten of them. The others
        // are buttons and not radios: a radio is chosen by an arrow key passing it,
        // and choosing one here starts a recording.
        let list = |at: usize, label: &'static str, devices: &[AudioDeviceView]| {
            let current = current(devices);
            let open = self.changing == Some(at) || current.is_none();
            let word = if open { copy.close } else { copy.change };
            let others = devices
                .iter()
                .enumerate()
                .filter(|(row, _)| open && Some(*row) != current);
            let others = others.map(|(row, device)| {
                let id = device.id.clone();
                chip((label, row), device.name.clone(), look)
                    .min_h(CONTROL_HEIGHT)
                    .py(SPACE_2)
                    .flex()
                    .items_center()
                    .justify_start()
                    .disabled(self.testing)
                    .on_click(cx.listener(move |setup, _, window, cx| {
                        let id = Some(id.clone());
                        let (input, output) = if at == 0 { (id, None) } else { (None, id) };
                        setup.changing = None;
                        setup.change[at].focus(window, cx);
                        setup.test(input, output, window, cx);
                    }))
            });
            labelled(label, look)
                .children(devices.is_empty().then(|| problem(copy.none_found, look)))
                .children(current.map(|current| {
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(SPACE_4)
                        .child(
                            div()
                                .min_w_0()
                                .font_weight(FontWeight::MEDIUM)
                                .child(say((label, devices.len()), devices[current].name.clone())),
                        )
                        .children((devices.len() > 1).then(|| {
                            chip(("change", at), word, look)
                                .accessibility_label(format!("{word}: {label}"))
                                .track_focus(&self.change[at])
                                .on_click(cx.listener(move |setup, _, _, cx| {
                                    setup.changing = (setup.changing != Some(at)).then_some(at);
                                    cx.notify();
                                }))
                        }))
                }))
                .children(others)
        };
        let report = self.report.as_ref().map(|report| match report {
            Ok(report) if report.silent => problem(copy.test_silent, look),
            Ok(report) if report.clipped => problem(copy.test_loud, look),
            Ok(_) => success(copy.test_good, look),
            Err(why) => problem(why.clone(), look),
        });
        let here = !devices.inputs.is_empty() && !devices.outputs.is_empty();
        div()
            .flex()
            .flex_col()
            .gap(SPACE_5)
            .child(say("ready", copy.voice_ready))
            .child(list(0, copy.microphone, &devices.inputs))
            .child(list(1, copy.speaker, &devices.outputs))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(SPACE_4)
                    .child(
                        chip("test", copy.test, look)
                            .h(CONTROL_HEIGHT)
                            .disabled(self.testing || !here)
                            .on_click(cx.listener(|setup, _, window, cx| {
                                setup.test(None, None, window, cx);
                            })),
                    )
                    .child(meter(self.level, look)),
            )
            .child(if self.testing {
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(say("test-now", copy.test_now))
            } else {
                report.unwrap_or_else(|| note("test-hint", copy.test_hint, look))
            })
    }
}

impl Render for Setup {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let copy = look.copy;
        let sound = self.sound();
        if !sound.built {
            return div().child(say("not-built", copy.voice_not_built));
        }
        if sound.ready() {
            return match &self.devices {
                None => note("loading", copy.loading, look),
                Some(Ok(devices)) => self.devices(devices, look, cx),
                Some(Err(why)) => problem(why.clone(), look),
            };
        }
        match &self.offer {
            None => note("loading", copy.loading, look),
            Some(Err(why)) => problem(why.clone(), look),
            Some(Ok(offer)) if offer.is_empty() => div().child(say("not-out", copy.voice_not_out)),
            Some(Ok(offer)) => self.offer(offer, look, cx),
        }
    }
}

#[cfg(test)]
mod tests {
    use app_core::api::LicenceView;

    use super::*;

    #[test]
    fn the_offer_is_the_first_usable_model_of_each_part_or_nothing() {
        let model = |id: &str, role, ready| ModelView {
            id: id.to_owned(),
            role,
            engine: String::new(),
            version: String::new(),
            size_bytes: 1,
            licence: LicenceView {
                license: String::new(),
                license_url: String::new(),
                text: None,
                needs_review: false,
            },
            downloadable: if ready {
                Downloadable::Yes
            } else {
                Downloadable::No {
                    reason: String::new(),
                }
            },
            installed: None,
            downloading: false,
            notes: None,
        };
        use ModelRoleView::{Stt, Tts, Vad};
        let models = vec![
            model("vad", Vad, true),
            model("candidate", Stt, false),
            model("small", Stt, true),
            model("big", Stt, true),
        ];
        let names = |picked: Vec<ModelView>| -> Vec<String> {
            picked.into_iter().map(|model| model.id).collect()
        };
        assert_eq!(names(pick(models.clone(), &[Vad, Stt])), ["vad", "small"]);
        assert_eq!(names(pick(models.clone(), &[Stt])), ["small"]);
        assert!(pick(models, &[Vad, Stt, Tts]).is_empty());
    }
}
