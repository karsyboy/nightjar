package com.limelight;

import com.limelight.ui.ActionSheet;

/**
 * A split screen side's screen selector (see {@link SplitScreen}), shown on both sides at once while it is
 * open: where each controller and the keyboard and mouse are moved to a side. The Control Center's split
 * screen tab opens it. Main thread only.
 */
final class SplitSelector {
    private final GameSplitSide game;
    private ActionSheet selector;

    SplitSelector(GameSplitSide game) {
        this.game = game;
    }

    private String sideName(int side) {
        boolean across = SplitScreen.layout(game.getIntent()) == SplitScreen.Layout.TOP_BOTTOM;
        return game.getString(side == 0 ? (across ? R.string.split_screen_top : R.string.split_screen_left)
                : (across ? R.string.split_screen_bottom : R.string.split_screen_right));
    }

    /** A side's name in the Control Center, with what it plays: {@code Left · Hades}. */
    String sideTitle(int side) {
        String playing = game.split.gameOf(side);
        return playing.isEmpty() ? sideName(side) : sideName(side) + " · " + playing;
    }

    /** Opens, fills or closes the selector as the coordinator says. */
    void refresh() {
        boolean open = game.split.selectorOpen() && !game.split.alone();
        if (!open) {
            if (selector != null) {
                ActionSheet closing = selector;
                selector = null;
                closing.dismiss();
            }
            return;
        }
        if (game.isFinishing() || game.isDestroyed()) return;
        if (selector == null) {
            selector = new ActionSheet(game, game.getString(R.string.split_screen_who_plays_where), true);
            selector.subtitle().setSingleLine(false);
            selector.setOnClosed(() -> {
                // Closed here (Back, a tap outside): closed on both sides.
                if (selector != null) {
                    selector = null;
                    game.split.setSelector(false);
                }
            });
            fillSelector();
            selector.show();
        } else {
            fillSelector();
        }
    }

    private void fillSelector() {
        selector.clearActions();
        selector.setSubtitle(game.getString(R.string.split_screen_selector_help));
        addInput(R.drawable.ic_keyboard, game.getString(R.string.split_screen_keyboard_mouse), "keyboard_mouse");
        for (Object[] pad : game.split.pads()) {
            addInput(R.drawable.ic_gamepad, (String) pad[1], "pad:" + pad[0]);
        }
        selector.addFooterAction(R.drawable.ic_check, game.getString(R.string.pad_edit_done), false)
                .setOnClickListener(v -> game.split.setSelector(false));
    }

    private void addInput(int icon, String name, String input) {
        int at = game.split.sideOf(input);
        int side = at == SplitSide.ANY ? 0 : at;
        selector.addAction(icon, name, sideName(side))
                .setOnClickListener(v -> game.split.place(input, 1 - side));
    }

    String shareText(int share) {
        return game.getString(R.string.split_screen_share_value, sideName(0), share, sideName(1), 100 - share);
    }

    void dismiss() {
        if (selector != null) {
            ActionSheet closing = selector;
            selector = null;
            closing.dismiss();
        }
    }
}
