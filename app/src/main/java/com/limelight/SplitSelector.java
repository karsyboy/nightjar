package com.limelight;

import android.widget.LinearLayout;

import com.limelight.ui.ActionSheet;
import com.limelight.ui.StepSlider;

/**
 * A split screen side's own panels (see {@link SplitScreen}): the screen selector, shown on both sides
 * at once while it is open, where each controller and the keyboard and mouse are moved to a side; and
 * the side's split screen menu from the stream menu: who plays where, the bitrate share, and this
 * side's end. Main thread only.
 */
final class SplitSelector {
    private final GameSplitSide game;
    private ActionSheet selector;
    private ActionSheet menu;

    SplitSelector(GameSplitSide game) {
        this.game = game;
    }

    private String sideName(int side) {
        boolean across = SplitScreen.layout(game.getIntent()) == SplitScreen.Layout.TOP_BOTTOM;
        return game.getString(side == 0 ? (across ? R.string.split_screen_top : R.string.split_screen_left)
                : (across ? R.string.split_screen_bottom : R.string.split_screen_right));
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

    /** The split screen page of this side's stream menu. */
    void showMenu() {
        if (menu != null || game.isFinishing()) return;
        menu = new ActionSheet(game, game.getString(R.string.split_screen), true);
        menu.setOnClosed(() -> menu = null);
        menu.addAction(R.drawable.ic_gamepad, game.getString(R.string.split_screen_who_plays_where))
                .setOnClickListener(v -> {
                    menu.dismiss();
                    game.split.setSelector(true);
                });
        if (!game.split.alone()) {
            LinearLayout group = menu.addRowGroup();
            StepSlider slider = new StepSlider(game);
            slider.setMax((90 - 10) / 5);
            slider.setPosition((game.split.share() - 10) / 5);
            android.widget.TextView value = menu.addSliderRow(group, game.getString(R.string.split_screen_share),
                    shareText(game.split.share()), slider);
            slider.setOnPositionChangeListener((changed, position) -> {
                int share = 10 + position * 5;
                value.setText(shareText(share));
                game.split.setShare(share);
            });
        }
        menu.addDestructiveAction(R.drawable.ic_stop, game.getString(R.string.split_screen_end_side))
                .setOnClickListener(v -> {
                    menu.dismiss();
                    game.menuActions.leaveStream();
                });
        menu.show();
    }

    private String shareText(int share) {
        return game.getString(R.string.split_screen_share_value, sideName(0), share, sideName(1), 100 - share);
    }

    void dismiss() {
        if (selector != null) {
            ActionSheet closing = selector;
            selector = null;
            closing.dismiss();
        }
        if (menu != null) menu.dismiss();
    }
}
