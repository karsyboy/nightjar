package com.limelight.ui;

/**
 * An activity that shows a stream full screen. AdaptiveLayout asks it which safe area the video
 * keeps: a full-panel stream (native, follow-screen or stretched) spans the whole display,
 * camera cutout included; the cutout-safe presets and windowed streams keep their insets.
 */
public interface StreamWindow {
    /** True when the video should cover the whole panel, cutout included. */
    boolean usesFullDisplayForVideo();

    /** True for Safe fit: the video also keeps clear of rounded screen corners and the swipe-home strip. */
    default boolean keepsCornersClear() {
        return false;
    }

    /**
     * True in split screen or a free-form window smaller than the display. A multi-window
     * activity whose window still covers the whole display streams like a full-screen one.
     */
    boolean isWindowedStream();

    /**
     * The window token this stream's dialogs stand on instead of its own, or null: a split screen side's own windows end
     * at its half, so its dialogs stand on a screen over both.
     */
    default android.os.IBinder dialogToken() {
        return null;
    }

    /** Has a dialog's window, not shown yet, stand where {@code owner}'s dialogs do ({@link #dialogToken}). */
    static void stand(android.view.Window window, android.app.Activity owner) {
        android.os.IBinder token = owner instanceof StreamWindow ? ((StreamWindow) owner).dialogToken() : null;
        if (token != null && window != null) window.getAttributes().token = token;
    }

    /** Called when Safe Fit / cutout / hinge padding changes on the stream's root frame. */
    default void onSafeAreaChanged(int left, int top, int right, int bottom) {
    }
}
