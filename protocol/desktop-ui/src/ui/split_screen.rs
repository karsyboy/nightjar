//! Split screen's setup page and its screen selector (`docs/split-screen.md`): a PC and a game for
//! each side, how the screen is cut, the whole screen's resolution and bitrate, which the sides
//! share, the bitrate share, and each side's profile, sound output and microphone.
//! The page only draws and returns [`Command::StartSplit`]; the app starts the streams.

use super::*;
use nightjar_policy::split_screen::{
    self as policy, Input, Layout, SHARE_EVEN, SHARE_MAX, SHARE_MIN, SHARE_STEP, Side,
};

/// What one side streams, ready to start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SideSetup {
    pub host: u64,
    pub app: i32,
    /// The profile for this side's own settings; None: the profile a stream would use now.
    pub profile: Option<u64>,
    /// The sound output's name; empty: the system's default.
    pub audio_output: String,
    /// The microphone's name; empty: the system's default.
    pub microphone: String,
}

/// What split screen starts with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SplitSetup {
    pub layout: Layout,
    /// The first side's share of the bitrate, in percent.
    pub share: u8,
    /// The whole screen's resolution, which each side streams half of; None: the screen's own.
    pub resolution: Option<(u32, u32)>,
    /// The whole screen's bitrate in Kbps, which the sides share; 0: Automatic, what a stream of
    /// the whole screen would start at.
    pub bitrate_kbps: u32,
    pub sides: [SideSetup; 2],
}

/// One side as the page edits it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SideDraft {
    pub host: Option<u64>,
    pub app: Option<i32>,
    pub profile: Option<u64>,
    pub audio_output: String,
    pub microphone: String,
}

/// The page's choices, kept while Nightjar runs so a second split screen starts where the first
/// was set up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SplitDraft {
    pub layout: Layout,
    pub share: u8,
    pub resolution: Option<(u32, u32)>,
    pub bitrate_kbps: u32,
    pub sides: [SideDraft; 2],
}

impl Default for SplitDraft {
    fn default() -> Self {
        Self {
            layout: Layout::SideBySide,
            share: SHARE_EVEN,
            resolution: None,
            bitrate_kbps: 0,
            sides: Default::default(),
        }
    }
}

impl SplitDraft {
    /// The setup, once both sides have a PC and a game on two different PCs; else what is missing.
    pub fn setup(&self) -> Result<SplitSetup, &'static str> {
        policy::check_pair(self.sides[0].host.as_ref(), self.sides[1].host.as_ref())
            .map_err(policy::PairRefusal::en)?;
        let side = |d: &SideDraft| -> Result<SideSetup, &'static str> {
            Ok(SideSetup {
                host: d
                    .host
                    .ok_or(policy::PairRefusal::Missing(Side::First).en())?,
                app: d
                    .app
                    .ok_or(policy::PairRefusal::Missing(Side::First).en())?,
                profile: d.profile,
                audio_output: d.audio_output.clone(),
                microphone: d.microphone.clone(),
            })
        };
        Ok(SplitSetup {
            layout: self.layout,
            share: policy::normalize_share(self.share),
            resolution: self.resolution,
            bitrate_kbps: self.bitrate_kbps,
            sides: [side(&self.sides[0])?, side(&self.sides[1])?],
        })
    }

    /// Two paired PCs start one on each side, the first two of the list.
    fn fill_hosts(&mut self, paired: &[u64]) {
        for (index, side) in self.sides.iter_mut().enumerate() {
            if side.host.is_some_and(|h| !paired.contains(&h)) {
                *side = SideDraft::default();
            }
            if side.host.is_none() {
                side.host = paired.get(index).copied();
            }
        }
    }
}

/// The resolutions the page offers for the whole screen, after the screen's own.
pub const RESOLUTIONS: [(u32, u32); 4] = [(3840, 2160), (2560, 1440), (1920, 1080), (1280, 720)];

/// What a stream of the whole screen starts at with the sides' settings: the higher of the two,
/// where Automatic is turned off from.
fn whole_screen_kbps(bases: &[Settings; 2], draft: &SplitDraft, screen: Display) -> u32 {
    let (width, height) = draft.resolution.unwrap_or((screen.width, screen.height));
    bases
        .iter()
        .map(|base| {
            let mut whole = base.clone();
            (whole.width, whole.height, whole.native_scale) = (width, height, 100);
            stream_mode_default_bitrate(&whole, screen)
        })
        .max()
        .unwrap_or_default()
}

/// The words of a layout, as both clients show them.
pub fn layout_label(layout: Layout) -> &'static str {
    match layout {
        Layout::SideBySide => en("Side by side"),
        Layout::TopBottom => en("Top and bottom"),
    }
}

/// The words of a side for this layout.
pub fn side_label(side: Side, layout: Layout) -> &'static str {
    match (layout, side) {
        (Layout::SideBySide, Side::First) => en("Left"),
        (Layout::SideBySide, Side::Second) => en("Right"),
        (Layout::TopBottom, Side::First) => en("Top"),
        (Layout::TopBottom, Side::Second) => en("Bottom"),
    }
}

/// The share slider's words: each side's percent.
pub fn share_line(layout: Layout, share: u8) -> String {
    let share = policy::normalize_share(share);
    format!(
        "{} {share} % · {} {} %",
        tr(side_label(Side::First, layout)),
        tr(side_label(Side::Second, layout)),
        100 - share
    )
}

impl Launcher {
    /// The split screen setup page.
    pub(in crate::ui) fn split_page(
        &mut self,
        ui: &mut Ui,
        view: &View,
        commands: &mut Vec<Command>,
    ) {
        let paired: Vec<&Host> = view.hosts.list.iter().filter(|h| h.paired()).collect();
        let ids: Vec<u64> = paired.iter().map(|h| h.id).collect();
        self.split_draft.fill_hosts(&ids);
        ui.label(
            RichText::new(tr(
                "Two games from two PCs on one screen. Each side streams half of the resolution chosen here and a share of the bitrate.",
            ))
            .font(regular(text::BODY))
            .color(ON_SURFACE_VARIANT),
        );
        ui.add_space(space::M);
        if paired.len() < 2 {
            ui.label(
                RichText::new(tr(
                    "Split screen needs two paired PCs. Pair another PC first.",
                ))
                .font(semibold(text::BODY))
                .color(ON_SURFACE),
            );
            return;
        }
        let profiles: Vec<(u64, String)> = self
            .profiles
            .entries
            .iter()
            .map(|p| (p.id, p.name.clone()))
            .collect();
        let profile_name = |id: Option<u64>, none: &str| -> String {
            id.and_then(|id| profiles.iter().find(|(p, _)| *p == id))
                .map_or_else(|| tr(none).to_owned(), |(_, name)| name.clone())
        };
        // Each side streams with its profile's settings, or the ones a stream would use now.
        let bases = Side::BOTH.map(|side| {
            let profile = self.split_draft.sides[side.index()].profile;
            match profile.and_then(|id| self.profiles.entries.iter().find(|p| p.id == id)) {
                Some(p) => p.settings.apply(&self.settings),
                None => self.settings.clone(),
            }
        });
        let draft = &mut self.split_draft;
        section(ui, tr("Screen"));
        let layout_row = row(
            ui,
            "Layout",
            "Side by side cuts the screen down the middle; top and bottom cuts it across.",
            |ui| {
                Combo::from_id_salt("split-layout")
                    .selected_text(tr(layout_label(draft.layout)))
                    .show_ui(ui, |ui| {
                        for layout in [Layout::SideBySide, Layout::TopBottom] {
                            ui.selectable_value(
                                &mut draft.layout,
                                layout,
                                tr(layout_label(layout)),
                            );
                        }
                    })
                    .response
            },
        );
        let screen = self.display;
        row(
            ui,
            "Resolution",
            "The whole screen's: each side streams half of it.",
            |ui| {
                let label = |r: Option<(u32, u32)>| match r {
                    None => trf("Screen's own ({}×{})", &[&screen.width, &screen.height]),
                    Some((w, h)) => format!("{w}×{h}"),
                };
                Combo::from_id_salt("split-resolution")
                    .selected_text(label(draft.resolution))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut draft.resolution, None, label(None));
                        for size in RESOLUTIONS {
                            ui.selectable_value(
                                &mut draft.resolution,
                                Some(size),
                                label(Some(size)),
                            );
                        }
                    })
                    .response
            },
        );
        // As in Settings: an automatic bitrate, or one from the same slider.
        let recommended = whole_screen_kbps(&bases, draft, screen);
        let mut automatic = draft.bitrate_kbps == 0;
        row(
            ui,
            "Automatic bitrate",
            "The whole screen's, shared by both sides. Automatic gives what a stream of the whole screen would start at.",
            |ui| {
                let r = toggle(ui, &mut automatic);
                if r.changed() {
                    draft.bitrate_kbps = if automatic { 0 } else { recommended };
                }
                r
            },
        );
        if !automatic {
            let pyrowave = bases.iter().any(|s| s.codec.is_pyrowave());
            let max_mbps = crate::stream_overlay_widgets::slider_ceiling(
                ui.ctx(),
                nightjar_policy::bitrate::max_bitrate_kbps(pyrowave),
                draft.bitrate_kbps,
            ) as f32
                / 1000.0;
            let mut mbps = draft.bitrate_kbps as f32 / 1000.0;
            row(
                ui,
                "Bitrate",
                "Video bandwidth per second. Higher looks sharper; lower it if the stream stutters or drops frames.",
                |ui| {
                    let r = log_slider(
                        ui,
                        &mut mbps,
                        0.5..=max_mbps,
                        0.5,
                        mbps_text,
                        |rail| rail.logarithmic(true).step_by(0.5),
                        |field| field.suffix(" Mbps").max_decimals(1).speed(0.5),
                    );
                    if r.changed() {
                        draft.bitrate_kbps = (mbps * 1000.0).round() as u32;
                    }
                    r
                },
            );
        }
        row(
            ui,
            "Bitrate share",
            "How the bitrate is shared between the sides. It can change during the stream.",
            |ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(share_line(draft.layout, draft.share))
                            .font(regular(text::LABEL))
                            .color(ON_SURFACE),
                    );
                    slider(
                        ui,
                        &mut draft.share,
                        SHARE_MIN..=SHARE_MAX,
                        f64::from(SHARE_STEP),
                        percent,
                        |rail| rail.step_by(f64::from(SHARE_STEP)),
                        |field| field.suffix("%"),
                    )
                })
                .inner
            },
        );
        let playback = (crate::platform_hooks::hooks().audio_playback_devices)();
        let recording = (crate::platform_hooks::hooks().audio_recording_devices)();
        let layout = draft.layout;
        for side in Side::BOTH {
            let d = &mut draft.sides[side.index()];
            ui.add_space(space::M);
            section(ui, tr(side_label(side, layout)));
            let salt = side.index();
            let before = d.host;
            row(ui, "PC", "The PC this side streams from.", |ui| {
                let shown = d
                    .host
                    .and_then(|id| paired.iter().find(|h| h.id == id))
                    .map_or_else(
                        || tr("Pick a PC").to_owned(),
                        |h| h.display_name().to_owned(),
                    );
                Combo::from_id_salt(("split-pc", salt))
                    .selected_text(shown)
                    .show_ui(ui, |ui| {
                        for host in &paired {
                            ui.selectable_value(&mut d.host, Some(host.id), host.display_name());
                        }
                    })
                    .response
            });
            if d.host != before {
                d.app = None;
            }
            let host = d.host.and_then(|id| paired.iter().find(|h| h.id == id));
            if let Some(host) = host
                && matches!(host.apps, Apps::NotLoaded)
            {
                commands.push(Command::LoadApps(host.id));
            }
            row(
                ui,
                "Game",
                "The game this side plays, resumed if it already runs.",
                |ui| match host.map(|h| &h.apps) {
                    Some(Apps::Loaded(apps)) => {
                        let games: Vec<_> =
                            apps.iter().filter(|a| !a.is_control_action()).collect();
                        let shown = d
                            .app
                            .and_then(|id| games.iter().find(|a| a.id == id))
                            .map_or_else(|| tr("Pick a game").to_owned(), |a| a.name.clone());
                        Combo::from_id_salt(("split-game", salt))
                            .selected_text(shown)
                            .show_ui(ui, |ui| {
                                for app in games {
                                    ui.selectable_value(&mut d.app, Some(app.id), &app.name);
                                }
                            })
                            .response
                    }
                    Some(Apps::Failed(why)) => ui.label(
                        RichText::new(trf("The PC's games could not be read: {}", &[why]))
                            .font(regular(text::LABEL))
                            .color(ON_SURFACE_VARIANT),
                    ),
                    Some(_) => ui.label(
                        RichText::new(tr("Reading the PC's games…"))
                            .font(regular(text::LABEL))
                            .color(ON_SURFACE_VARIANT),
                    ),
                    None => ui.label(""),
                },
            );
            row(
                ui,
                "PC profile",
                "This PC's settings, its frame rate too, for everything but the resolution and bitrate.",
                |ui| {
                    Combo::from_id_salt(("split-profile", salt))
                        .selected_text(profile_name(d.profile, en("Profile in use")))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut d.profile, None, tr("Profile in use"));
                            for (id, name) in &profiles {
                                ui.selectable_value(&mut d.profile, Some(*id), name);
                            }
                        })
                        .response
                },
            );
            row(ui, "Sound output", "Where this side's sound plays.", |ui| {
                device_combo(ui, ("split-out", salt), &mut d.audio_output, &playback)
            });
            row(
                ui,
                "Microphone",
                "Which microphone this side's PC hears.",
                |ui| device_combo(ui, ("split-mic", salt), &mut d.microphone, &recording),
            );
        }
        ui.add_space(space::L);
        let ready = draft.setup();
        // A controller starts on the page's first row.
        self.focus_item(&layout_row, "split-layout", true);
        // Under the rows' controls, where Down from the last of them goes.
        let row = vec2(ui.available_width(), super::design_tokens::LAYOUT_TOUCH_MIN);
        let end = egui::Layout::right_to_left(Align::Center);
        ui.allocate_ui_with_layout(row, end, |ui| {
            let start = ui
                .add_enabled_ui(ready.is_ok(), |ui| {
                    primary_button(ui, tr("Start split screen"))
                })
                .inner;
            self.focus_item(&start, "split-start", false);
            if start.clicked()
                && let Ok(setup) = self.split_draft.setup()
            {
                commands.push(Command::StartSplit(Box::new(setup)));
            }
            if let Err(why) = &ready {
                ui.label(
                    RichText::new(tr(why))
                        .font(regular(text::LABEL))
                        .color(ON_SURFACE_VARIANT),
                );
            }
        });
    }
}

/// A sound device list: the system's default, the device kept even while it is unplugged, then
/// the devices there are.
fn device_combo(
    ui: &mut Ui,
    salt: (&str, usize),
    chosen: &mut String,
    devices: &[String],
) -> Response {
    let shown = if chosen.is_empty() {
        tr("System default").to_owned()
    } else {
        chosen.clone()
    };
    Combo::from_id_salt(salt)
        .selected_text(shown)
        .show_ui(ui, |ui| {
            ui.selectable_value(chosen, String::new(), tr("System default"));
            if !chosen.is_empty() && !devices.iter().any(|name| name == chosen) {
                let saved = chosen.clone();
                let label = trf("{} (disconnected)", &[&saved]);
                ui.selectable_value(chosen, saved, label);
            }
            for name in devices {
                ui.selectable_value(chosen, name.clone(), name);
            }
        })
        .response
}

/// One input on the screen selector: what it is called and where it plays.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectorInput {
    pub input: Input,
    pub name: String,
    pub side: Side,
}

/// What the screen selector shows: the layout, each side's game and PC, and every input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectorView {
    pub layout: Layout,
    pub sides: [String; 2],
    pub inputs: Vec<SelectorInput>,
}

/// Draws the screen selector over the stream: a column for each side with the inputs that play
/// there, and how to move them. Returns whether Done was clicked.
pub fn selector(ctx: &egui::Context, view: &SelectorView) -> bool {
    let mut done = false;
    let screen = ctx.content_rect();
    egui::Area::new(egui::Id::unique("split-selector"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            ui.painter()
                .rect_filled(screen, CornerRadius::ZERO, Color32::from_black_alpha(170));
            let rects = policy::side_rects(
                (screen.width().round() as i32, screen.height().round() as i32),
                view.layout,
            );
            for side in Side::BOTH {
                let r = rects[side.index()];
                let area = Rect::from_min_size(
                    screen.min + vec2(r.x as f32, r.y as f32),
                    vec2(r.w as f32, r.h as f32),
                )
                .shrink(space::L);
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
                child.vertical_centered(|ui| {
                    ui.label(
                        RichText::new(tr(side_label(side, view.layout)))
                            .font(bold(t_section()))
                            .color(Color32::WHITE),
                    );
                    ui.label(
                        RichText::new(&view.sides[side.index()])
                            .font(regular(text::BODY))
                            .color(Color32::from_gray(210)),
                    );
                    ui.add_space(space::M);
                    let here: Vec<_> = view.inputs.iter().filter(|i| i.side == side).collect();
                    if here.is_empty() {
                        ui.label(
                            RichText::new(tr("Nothing plays here yet"))
                                .font(regular(text::LABEL))
                                .color(Color32::from_gray(170)),
                        );
                    }
                    for input in here {
                        let icon = match input.input {
                            Input::KeyboardMouse => Icon::Keyboard,
                            Input::Pad(_) => Icon::Controller,
                        };
                        // Icon and name as one row, centred under the side's name.
                        let galley = ui.painter().layout_no_wrap(
                            input.name.clone(),
                            semibold(text::BODY),
                            Color32::WHITE,
                        );
                        let size = vec2(22.0 + space::S + galley.size().x, 28.0);
                        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                        let icon_rect = Rect::from_min_size(
                            pos2(rect.left(), rect.center().y - 11.0),
                            Vec2::splat(22.0),
                        );
                        icons::paint(ui.painter(), icon, icon_rect, Color32::WHITE);
                        let text_pos = pos2(
                            icon_rect.right() + space::S,
                            rect.center().y - galley.size().y / 2.0,
                        );
                        ui.painter().galley(text_pos, galley, Color32::WHITE);
                    }
                });
            }
            let hint = match view.layout {
                Layout::SideBySide => tr("Press left or right on a controller to move it. Arrow keys move the keyboard and mouse."),
                Layout::TopBottom => tr("Press up or down on a controller to move it. Arrow keys move the keyboard and mouse."),
            };
            let bottom = Rect::from_min_max(
                pos2(screen.left(), screen.bottom() - 96.0),
                screen.max,
            );
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(bottom));
            child.vertical_centered(|ui| {
                ui.label(
                    RichText::new(hint)
                        .font(regular(text::BODY))
                        .color(Color32::WHITE),
                );
                ui.add_space(space::XS);
                done = primary_button(ui, tr("Done")).clicked();
            });
        });
    done
}

/// Split screen in the one Control Center both sides share: which side it shows, each side's
/// game, and what can change during the stream.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardView {
    pub layout: Layout,
    /// The side the Control Center acts on now.
    pub current: Side,
    /// Each side's game.
    pub sides: [String; 2],
    /// The first side's share of the bitrate, in percent.
    pub share: u8,
}

impl CardView {
    /// The switch between the sides, over the Control Center's tabs.
    pub fn switch(&self) -> super::control_center::SideSwitch<'_> {
        super::control_center::SideSwitch {
            sides: Side::BOTH.map(|side| {
                (
                    tr(side_label(side, self.layout)),
                    self.sides[side.index()].as_str(),
                )
            }),
            current: self.current,
        }
    }
}

/// What the Control Center's split screen row asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardAction {
    /// Show this side: the Control Center then acts on it.
    ShowSide(Side),
    /// Open the screen selector.
    Selector,
    /// A new bitrate share.
    Share(u8),
    /// End this side's stream; the other takes the whole screen.
    EndSide(Side),
    /// Turn the stream into split screen's first side, with this PC's game on the second.
    Add { host: u64, app: i32, layout: Layout },
}

/// A PC the Control Center can add as split screen's second side, with its games once read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddHost {
    pub id: u64,
    pub name: String,
    pub games: Option<Vec<(i32, String)>>,
}

/// The Control Center's form for adding a second PC to a stream: the PCs, and what is chosen.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AddView {
    pub hosts: Vec<AddHost>,
    pub host: Option<u64>,
    pub app: Option<i32>,
    pub layout: Layout,
}

/// Draws the form for adding a second PC to the stream: the layout, a PC and a game.
pub fn show_add_section(ui: &mut Ui, view: &mut AddView) -> Option<CardAction> {
    use crate::glyphs::Icon as G;
    use crate::menu_style;
    if view.hosts.is_empty() {
        menu_style::note(ui, tr("Split screen needs another paired PC."));
        return None;
    }
    menu_style::note(
        ui,
        tr("Play a second PC's game beside this one: this stream keeps its half."),
    );
    menu_style::row(ui, G::Screen, tr("Layout"), |ui| {
        Combo::from_id_salt("split-add-layout")
            .selected_text(tr(layout_label(view.layout)))
            .show_ui(ui, |ui| {
                for layout in [Layout::SideBySide, Layout::TopBottom] {
                    ui.selectable_value(&mut view.layout, layout, tr(layout_label(layout)));
                }
            })
    });
    let before = view.host;
    menu_style::row(ui, G::Plus, tr("PC"), |ui| {
        let shown = view
            .host
            .and_then(|id| view.hosts.iter().find(|h| h.id == id))
            .map_or_else(|| tr("Pick a PC").to_owned(), |h| h.name.clone());
        Combo::from_id_salt("split-add-pc")
            .selected_text(shown)
            .show_ui(ui, |ui| {
                for host in &view.hosts {
                    ui.selectable_value(&mut view.host, Some(host.id), &host.name);
                }
            })
    });
    if view.host != before {
        view.app = None;
    }
    let games = view
        .host
        .and_then(|id| view.hosts.iter().find(|h| h.id == id))
        .map(|h| h.games.clone());
    match games {
        Some(Some(games)) => {
            menu_style::row(ui, G::Play, tr("Game"), |ui| {
                let shown = view
                    .app
                    .and_then(|id| games.iter().find(|(g, _)| *g == id))
                    .map_or_else(|| tr("Pick a game").to_owned(), |(_, name)| name.clone());
                Combo::from_id_salt("split-add-game")
                    .selected_text(shown)
                    .show_ui(ui, |ui| {
                        for (id, name) in &games {
                            ui.selectable_value(&mut view.app, Some(*id), name);
                        }
                    })
            });
        }
        Some(None) => menu_style::note(ui, tr("Reading the PC's games…")),
        None => {}
    }
    let ready = view.host.zip(view.app);
    let start = ui
        .add_enabled_ui(ready.is_some(), |ui| {
            menu_style::action(ui, G::Plus, tr("Start split screen"), None)
        })
        .inner;
    match ready {
        Some((host, app)) if start.clicked() => Some(CardAction::Add {
            host,
            app,
            layout: view.layout,
        }),
        _ => None,
    }
}

/// Draws split screen's rows in the Control Center: what both sides share, and the shown side's end.
pub fn show_section(ui: &mut Ui, view: &CardView) -> Option<CardAction> {
    use crate::glyphs::Icon as G;
    use crate::menu_style;
    let mut out = None;
    if menu_style::action(ui, G::Controller, tr("Who plays where"), None).clicked() {
        out = Some(CardAction::Selector);
    }
    let mut share = view.share;
    super::control_center_cards::stacked(
        ui,
        G::Sliders,
        &format!(
            "{} · {}",
            tr("Bitrate share"),
            share_line(view.layout, share)
        ),
        |ui, _| {
            let response = slider(
                ui,
                &mut share,
                SHARE_MIN..=SHARE_MAX,
                f64::from(SHARE_STEP),
                percent,
                |rail| rail.step_by(f64::from(SHARE_STEP)),
                |field| field.suffix("%"),
            );
            // The PCs hear of a new share once the slider settles, not at every step of a drag.
            if share != view.share && (!response.dragged() || response.drag_stopped()) {
                out = Some(CardAction::Share(share));
            }
        },
    );
    if menu_style::action(ui, G::Leave, tr("End this side"), None).clicked() {
        out = Some(CardAction::EndSide(view.current));
    }
    out
}

fn t_section() -> f32 {
    super::design_tokens::TYPE_SECTION_SIZE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_draft_starts_only_with_two_pcs_and_two_games() {
        let mut draft = SplitDraft::default();
        assert!(draft.setup().is_err());
        draft.fill_hosts(&[1, 2, 3]);
        assert_eq!(
            (draft.sides[0].host, draft.sides[1].host),
            (Some(1), Some(2))
        );
        assert!(draft.setup().is_err(), "no games yet");
        draft.sides[0].app = Some(10);
        draft.sides[1].app = Some(20);
        let setup = draft.setup().expect("ready");
        assert_eq!((setup.sides[0].host, setup.sides[1].app), (1, 20));
        draft.sides[1].host = Some(1);
        assert_eq!(draft.setup(), Err(policy::PairRefusal::SamePc.en()));
    }

    #[test]
    fn an_unpaired_pc_leaves_the_draft() {
        let mut draft = SplitDraft::default();
        draft.fill_hosts(&[1, 2]);
        draft.sides[1].app = Some(5);
        draft.fill_hosts(&[1, 3]);
        assert_eq!(draft.sides[1].host, Some(3));
        assert_eq!(draft.sides[1].app, None);
    }

    #[test]
    fn the_share_reads_as_both_sides() {
        assert_eq!(share_line(Layout::SideBySide, 60), "Left 60 % · Right 40 %");
        assert_eq!(share_line(Layout::TopBottom, 3), "Top 10 % · Bottom 90 %");
    }
}
