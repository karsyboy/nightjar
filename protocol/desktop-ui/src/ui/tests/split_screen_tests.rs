//! Split screen's setup page (`ui::split_screen`): what it starts and how it looks.

use super::*;

fn named(id: i32, name: &str) -> nightjar_policy::http::App {
    nightjar_policy::http::App {
        name: name.into(),
        ..game(id)
    }
}

/// Two paired PCs with their games, on the split screen page.
fn two_pcs() -> Frames {
    crate::theme::own_palette();
    let ctx = egui::Context::default();
    crate::theme::apply(&ctx);
    let mut l = launcher(false, true);
    l.go(Screen::SplitScreen);
    let mut hosts = Hosts::without_discovery(
        vec![
            record("Living room", true, false),
            record("Office", true, false),
        ],
        Arc::new(|| {}),
    );
    hosts.list[0].apps = Apps::Loaded(Arc::new(vec![named(1, "Racing"), named(2, "Puzzle")]));
    hosts.list[1].apps = Apps::Loaded(Arc::new(vec![named(7, "Shooter")]));
    let mut f = Frames::over(ctx, l, hosts);
    f.size = vec2(1280.0, 1400.0);
    f.settle();
    f
}

#[test]
fn the_page_puts_one_pc_on_each_side_and_waits_for_two_games() {
    let mut f = two_pcs();
    let (first, second) = (f.hosts.list[0].id, f.hosts.list[1].id);
    assert_eq!(f.l.split_draft.sides[0].host, Some(first));
    assert_eq!(f.l.split_draft.sides[1].host, Some(second));
    assert!(f.drawn.iter().any(|t| t == "Start split screen"));
    assert!(f.l.split_draft.setup().is_err(), "no games picked yet");
    f.l.split_draft.sides[0].app = Some(2);
    f.l.split_draft.sides[1].app = Some(7);
    f.l.split_draft.share = 60;
    f.settle();
    let setup = f.l.split_draft.setup().expect("ready to start");
    assert_eq!(
        (setup.sides[0].app, setup.sides[1].app, setup.share),
        (2, 7, 60)
    );
}

#[test]
fn the_bitrate_is_automatic_or_the_settings_slider() {
    let mut f = two_pcs();
    let shows = |f: &Frames, text: &str| f.drawn.iter().any(|t| t == text);
    assert!(shows(&f, "Automatic bitrate"));
    assert!(!shows(&f, "Bitrate"), "no slider while it is automatic");
    // Down from the top reaches the switch; A turns it off and starts from what Automatic gives.
    press_down_to(&mut f, "Automatic bitrate");
    f.press(Key::Enter);
    f.settle();
    let started = f.l.split_draft.bitrate_kbps;
    assert!(started > 0);
    assert!(shows(&f, "Bitrate"));
    // The slider under it moves with left and right, and up and down leave it.
    f.press(Key::ArrowDown);
    f.settle();
    let slider = f.ctx.memory(|m| m.focused()).expect("the slider");
    f.press(Key::ArrowRight);
    f.settle();
    assert!(f.l.split_draft.bitrate_kbps > started);
    let raised = f.l.split_draft.bitrate_kbps;
    f.press(Key::ArrowDown);
    f.settle();
    assert_ne!(f.ctx.memory(|m| m.focused()), Some(slider));
    assert_eq!(f.l.split_draft.bitrate_kbps, raised);
}

fn text_rect(f: &Frames, text: &str) -> Option<Rect> {
    f.placed
        .iter()
        .find(|(t, ..)| t == text)
        .map(|(_, rect, _)| *rect)
}

/// Presses Down until the switch beside `label` has the selection.
fn press_down_to(f: &mut Frames, label: &str) {
    for _ in 0..12 {
        let named = f
            .ctx
            .memory(|m| m.focused())
            .and_then(|id| f.ctx.read_response(id))
            .is_some_and(|r| {
                text_rect(f, label).is_some_and(|t| r.rect.y_range().contains(t.center().y))
            });
        if named {
            return;
        }
        f.press(Key::ArrowDown);
    }
    panic!("Down does not reach {label}");
}

#[test]
fn a_controller_walks_the_whole_page_to_start() {
    let mut f = two_pcs();
    f.l.split_draft.sides[0].app = Some(1);
    f.l.split_draft.sides[1].app = Some(7);
    f.l.split_draft.bitrate_kbps = 40_000;
    f.settle();
    let before = f.l.split_draft.clone();
    let mut commands = Vec::new();
    for _ in 0..40 {
        f.press(Key::ArrowDown);
        f.settle();
        let on_start = f
            .ctx
            .memory(|m| m.focused())
            .and_then(|id| f.ctx.read_response(id))
            .zip(text_rect(&f, "Start split screen"))
            .is_some_and(|(r, t)| r.rect.contains(t.center()));
        if on_start {
            commands = f.press(Key::Enter);
            break;
        }
    }
    assert_eq!(f.l.split_draft, before, "walking past a control leaves it");
    assert!(
        commands.iter().any(|c| matches!(c, Command::StartSplit(_))),
        "Down reaches Start split screen"
    );
}

#[test]
fn home_offers_split_screen_beside_the_pc_picker_with_two_pcs() {
    let mut f = two_pcs();
    f.l.go(Screen::Home);
    f.settle();
    let button = Id::unique("top-split-screen");
    let split = f.ctx.read_response(button).expect("the button").rect;
    let bar_middle = split.center().y;
    assert!(bar_middle < 80.0, "in the top bar: {split:?}");
    f.click_at(split.center(), egui::PointerButton::Primary);
    f.settle();
    assert_eq!(f.l.screen, Screen::SplitScreen);
    // One PC has nothing to share the screen with.
    f.hosts.list.pop();
    f.l.go(Screen::Home);
    f.settle();
    assert!(f.ctx.read_response(button).is_none());
}

#[test]
fn split_screen_needs_two_paired_pcs() {
    crate::theme::own_palette();
    let ctx = egui::Context::default();
    crate::theme::apply(&ctx);
    let mut l = launcher(false, true);
    l.go(Screen::SplitScreen);
    let hosts = Hosts::without_discovery(vec![record("Living room", true, false)], Arc::new(|| {}));
    let mut f = Frames::over(ctx, l, hosts);
    f.settle();
    assert!(
        f.drawn
            .iter()
            .any(|t| t.contains("Split screen needs two paired PCs"))
    );
    assert!(!f.drawn.iter().any(|t| t == "Start split screen"));
}

#[test]
#[ignore = "writes PNGs with NIGHTJAR_SHOTS"]
fn split_screen_page_screenshots() {
    let dir = std::path::PathBuf::from(std::env::var_os("NIGHTJAR_SHOTS").unwrap());
    std::fs::create_dir_all(&dir).unwrap();
    let mut f = two_pcs();
    f.shots = true;
    f.settle();
    f.shoot(&dir, "split-setup-empty");
    f.l.split_draft.sides[0].app = Some(1);
    f.l.split_draft.sides[1].app = Some(7);
    f.l.split_draft.layout = nightjar_policy::split_screen::Layout::TopBottom;
    f.l.split_draft.share = 65;
    f.settle();
    f.shoot(&dir, "split-setup-ready");
    f.l.split_draft.bitrate_kbps = 60_000;
    f.settle();
    f.shoot(&dir, "split-setup-bitrate");
    f.l.go(Screen::Home);
    f.size = vec2(1280.0, 800.0);
    f.settle();
    f.shoot(&dir, "split-home");
    f.size = vec2(420.0, 800.0);
    f.settle();
    f.shoot(&dir, "split-home-narrow");
}
