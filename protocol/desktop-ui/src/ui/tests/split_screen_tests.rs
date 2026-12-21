//! Split screen's setup page (`ui::split_screen`): what it starts and how it looks.

use super::harness::*;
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
}
