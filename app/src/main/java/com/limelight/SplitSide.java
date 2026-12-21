package com.limelight;

import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.ServiceConnection;
import android.os.Bundle;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.Message;
import android.os.Messenger;
import android.os.Parcelable;
import android.os.RemoteException;
import android.view.InputDevice;
import android.view.InputEvent;
import android.view.KeyEvent;
import android.view.MotionEvent;

import com.limelight.binding.input.ControllerHandler;

import org.json.JSONArray;
import org.json.JSONException;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * A split screen side's link to the other side, in that side's process (see {@link SplitScreen}): it
 * binds {@link SplitScreenService}, keeps which inputs are this side's, hands the other side's input
 * straight to it, plays the input the other side hands here, and tells the stream when the other side
 * ended or the bitrate share moved. Main thread only.
 */
final class SplitSide implements ServiceConnection {
    /** Who an input belongs to: no side said, so whichever side receives it plays it. */
    static final int ANY = -1;

    private final GameSplitSide game;
    private final int side;
    private final Messenger mine = new Messenger(new Handler(Looper.getMainLooper(), this::handle));
    private Messenger coordinator;
    private Messenger peer;
    private boolean bound;
    /** {input key, side}: "keyboard_mouse" or "pad:<id>", as the shared rules write them. */
    private final Map<String, Integer> placed = new HashMap<>();
    /** The connected pads, {id, name}, for the selector. */
    private final List<Object[]> pads = new ArrayList<>();
    private int share;
    private boolean selector;
    private boolean alone;
    private int[] ownPads = new int[0];

    SplitSide(GameSplitSide game) {
        this.game = game;
        this.side = SplitScreen.side(game.getIntent());
        this.share = game.getIntent().getIntExtra(SplitScreen.EXTRA_SHARE, 50);
        this.alone = game.getIntent().getBooleanExtra(SplitScreen.EXTRA_ALONE, false);
        readPlaced(game.getIntent().getStringExtra(SplitScreen.EXTRA_PLACED));
        ownPads = padsOf(side);
    }

    int side() {
        return side;
    }

    boolean alone() {
        return alone;
    }

    void bind() {
        bound = game.bindService(new Intent(game, SplitScreenService.class), this,
                Context.BIND_AUTO_CREATE | Context.BIND_IMPORTANT);
    }

    /**
     * This side's activity goes. With {@code ended} its stream is over and the other side is told, so
     * it takes the whole screen; otherwise the activity is only made again (a reconnect in place).
     */
    void release(boolean ended) {
        if (ended) send(SplitScreenService.MSG_ENDED, side, null);
        if (bound) {
            game.unbindService(this);
            bound = false;
        }
        coordinator = null;
        peer = null;
    }

    @Override
    public void onServiceConnected(ComponentName name, IBinder service) {
        coordinator = new Messenger(service);
        Bundle hello = new Bundle();
        hello.putInt(SplitScreen.EXTRA_SHARE, share);
        hello.putString(SplitScreen.EXTRA_PLACED, game.getIntent().getStringExtra(SplitScreen.EXTRA_PLACED));
        hello.putBoolean(SplitScreen.EXTRA_SELECTOR, game.getIntent().getBooleanExtra(SplitScreen.EXTRA_SELECTOR, false));
        Message msg = Message.obtain(null, SplitScreenService.MSG_HELLO, side, 0);
        msg.replyTo = mine;
        msg.setData(hello);
        try {
            coordinator.send(msg);
        } catch (RemoteException e) {
            coordinator = null;
        }
    }

    @Override
    public void onServiceDisconnected(ComponentName name) {
        coordinator = null;
        peer = null;
    }

    private void send(int what, int arg1, Bundle data) {
        if (coordinator == null) return;
        Message msg = Message.obtain(null, what, arg1, 0);
        if (data != null) msg.setData(data);
        try {
            coordinator.send(msg);
        } catch (RemoteException e) {
            coordinator = null;
        }
    }

    /** Moves an input ({@code "keyboard_mouse"} or {@code "pad:<id>"}) to a side. */
    void place(String input, int toSide) {
        Bundle data = new Bundle();
        data.putString(SplitScreenService.KEY_INPUT, input);
        send(SplitScreenService.MSG_PLACE, toSide, data);
    }

    /** The first side's share of the bitrate, in percent; both sides change theirs at once. */
    void setShare(int percent) {
        send(SplitScreenService.MSG_SHARE, percent, null);
    }

    void setSelector(boolean open) {
        send(SplitScreenService.MSG_SELECTOR, open ? 1 : 0, null);
    }

    int share() {
        return share;
    }

    boolean selectorOpen() {
        return selector;
    }

    /** The connected pads, {id, name}, in the order Android lists them. */
    List<Object[]> pads() {
        return pads;
    }

    /** Which side an input plays on, or {@link #ANY}. */
    int sideOf(String input) {
        Integer at = placed.get(input);
        return at == null ? ANY : at;
    }

    private boolean handle(Message msg) {
        switch (msg.what) {
            case SplitScreenService.MSG_STATE:
                readState(msg.getData());
                return true;
            case SplitScreenService.MSG_ALONE:
                takeWholeScreen();
                return true;
            case SplitScreenService.MSG_INPUT:
                play(msg.getData());
                return true;
            default:
                return false;
        }
    }

    private void readState(Bundle data) {
        data.setClassLoader(Messenger.class.getClassLoader());
        peer = data.getParcelable(SplitScreenService.KEY_PEER);
        int newShare = data.getInt(SplitScreenService.KEY_SHARE, share);
        boolean newSelector = data.getBoolean(SplitScreenService.KEY_SELECTOR, false);
        readPlaced(data.getString(SplitScreenService.KEY_PLACED));
        pads.clear();
        try {
            JSONArray list = new JSONArray(data.getString(SplitScreenService.KEY_PADS, "[]"));
            for (int i = 0; i < list.length(); i++) {
                JSONArray pad = list.getJSONArray(i);
                pads.add(new Object[] {pad.getInt(0), pad.getString(1)});
            }
        } catch (JSONException ignored) {
            // No names: the selector names pads by number.
        }
        int[] now = padsOf(side);
        int[] gained = missing(now, ownPads);
        int[] lost = missing(ownPads, now);
        ownPads = now;
        if (game.controllerHandler != null && (gained.length > 0 || lost.length > 0)) {
            game.controllerHandler.padsMoved(gained, lost);
        }
        if (newShare != share) {
            share = newShare;
            if (!alone) game.splitShareChanged();
        }
        selector = newSelector;
        game.splitStateChanged();
    }

    private void readPlaced(String json) {
        placed.clear();
        if (json == null) return;
        try {
            JSONArray list = new JSONArray(json);
            for (int i = 0; i < list.length(); i++) {
                JSONArray entry = list.getJSONArray(i);
                placed.put(entry.getString(0), entry.getInt(1));
            }
        } catch (JSONException ignored) {
            // Nothing placed: each side plays what it receives.
        }
    }

    private int[] padsOf(int which) {
        List<Integer> ids = new ArrayList<>();
        for (Map.Entry<String, Integer> entry : placed.entrySet()) {
            if (entry.getValue() == which && entry.getKey().startsWith("pad:")) {
                try {
                    ids.add(Integer.parseInt(entry.getKey().substring(4)));
                } catch (NumberFormatException ignored) {
                    // Not a pad of this device.
                }
            }
        }
        int[] out = new int[ids.size()];
        for (int i = 0; i < out.length; i++) out[i] = ids.get(i);
        return out;
    }

    private static int[] missing(int[] from, int[] in) {
        List<Integer> out = new ArrayList<>();
        outer:
        for (int id : from) {
            for (int other : in) if (other == id) continue outer;
            out.add(id);
        }
        int[] result = new int[out.size()];
        for (int i = 0; i < result.length; i++) result[i] = out.get(i);
        return result;
    }

    /** Whether this side plays with a pad: its own, or any once it is alone. */
    boolean ownsPad(int deviceId) {
        if (alone) return true;
        int at = sideOf("pad:" + deviceId);
        return at == ANY || at == side;
    }

    /** Whether the keyboard and mouse play on this side. */
    boolean ownsKeyboard() {
        int at = sideOf("keyboard_mouse");
        return alone || at == ANY || at == side;
    }

    /**
     * Which side an event belongs to: a pad's, the side it plays on; a keyboard's or mouse's, the side
     * they play on; the touch screen's, the side touched (so this one). {@link #ANY} for anything else.
     */
    int ownerOf(InputEvent event) {
        if (alone) return ANY;
        InputDevice device = event.getDevice();
        if (device == null || device.isVirtual()) return ANY;
        int source = event.getSource();
        if ((source & InputDevice.SOURCE_TOUCHSCREEN) == InputDevice.SOURCE_TOUCHSCREEN) return ANY;
        if (ControllerHandler.isPlayerPad(device)) return sideOf("pad:" + device.getId());
        if ((source & (InputDevice.SOURCE_KEYBOARD | InputDevice.SOURCE_MOUSE | InputDevice.SOURCE_TOUCHPAD
                | InputDevice.SOURCE_MOUSE_RELATIVE)) != 0) {
            return sideOf("keyboard_mouse");
        }
        return ANY;
    }

    /**
     * Hands an event that is the other side's over to it. Returns whether it is the other side's: such
     * an event never plays here, even when the other side cannot be reached.
     */
    boolean forward(InputEvent event) {
        int owner = ownerOf(event);
        if (owner == ANY || owner == side) return false;
        if (peer != null) {
            Bundle data = new Bundle();
            data.putParcelable(SplitScreenService.KEY_EVENT, (Parcelable) event);
            Message msg = Message.obtain(null, SplitScreenService.MSG_INPUT);
            msg.setData(data);
            try {
                peer.send(msg);
            } catch (RemoteException e) {
                peer = null;
            }
        }
        return true;
    }

    private void play(Bundle data) {
        data.setClassLoader(InputEvent.class.getClassLoader());
        Parcelable event = data.getParcelable(SplitScreenService.KEY_EVENT);
        if (event instanceof KeyEvent) {
            game.playForwardedKey((KeyEvent) event);
        } else if (event instanceof MotionEvent) {
            game.playForwardedMotion((MotionEvent) event);
        }
    }

    /** The other side ended: this one reconnects across the whole screen, at the whole bitrate. */
    private void takeWholeScreen() {
        if (alone) return;
        alone = true;
        game.getIntent().putExtra(SplitScreen.EXTRA_ALONE, true);
        game.splitTakeWholeScreen();
    }
}
