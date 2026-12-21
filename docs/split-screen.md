# Split screen

[Nightjar docs](index.md) › [For developers](index.md#for-developers) · [Code map](code-map.md) · [Features](features.md)

Split screen plays two games from two different PCs on one screen at once: side by side, or one above the other. Each side is a stream of its own, from its own PC, with its own controllers, its own sound output and its own microphone. Any Moonlight-compatible host works; nothing on the PC changes.

This page says what the player gets and how both clients build it.

## What the player gets

- **Two PCs, one screen.** Pick a PC and a game for each side. The two sides need two different PCs: a PC streams one game to a device at a time.
- **Side by side or top and bottom.** Side by side cuts the screen vertically and each side streams half the width; top and bottom cuts it horizontally and each side streams half the height. A 3840×2160 layout gives each side 1920×2160 side by side, or 3840×1080 top and bottom. The layout is chosen at the start.
- **One resolution and one bitrate.** The setup page has a resolution for the whole screen (the screen's own, 4K, 1440p, 1080p or 720p) and a bitrate for the whole screen (Automatic, or a number of Mbps). Each side streams half the resolution, and the sides share the bitrate: 1500 Mbps at 50 % gives each side 750 Mbps. Automatic gives each side its share of what a stream of the whole screen would start at. The share is a slider (10 % to 90 %, in steps of 5 %), and moving it during the stream changes both sides' bitrate at once on PCs that take bitrate changes.
- **A profile per PC.** Each side also picks a profile for everything else (frame rate, codec, HDR, decoder, controllers and the rest), so each PC keeps its own settings.
- **Sound and microphone per side.** Each side plays on the output it is given and takes the microphone it is given; the system default is the default.
- **The screen selector.** When both sides play, the selector shows every controller, and the keyboard and mouse together, under the side it plays on. Each input moves itself: press left or right (up or down when the screen is cut across) on a controller to move that controller, and the arrow keys to move the keyboard and mouse. A controller rumbles as it arrives on a side. The first two controllers start one on each side, and the keyboard and mouse on the first. The Control Center opens the selector again at any time; the streams keep running.
- **One Control Center.** It opens over the whole screen with a tab for each side and a **Split screen** section (the selector, the bitrate share, adding or ending a side). A side's own Control Center buttons (its controller's menu combo, for example) open it on that side's tab.
- **When a side ends, the other takes the screen.** It reconnects at the whole screen's resolution and the whole bitrate, and plays alone. A side that drops and reconnects by itself comes back in its half.
- **Start it from Home or during a stream.** **Split screen** on Home opens the setup page; the Control Center's split screen row on a stream that is not split adds a second PC's game beside it, and the stream reconnects in its half once both play.

## How the desktop client builds it

The streaming engine (`protocol/client`) is one value per session, so both sides run in the one process. The desktop app keeps the side that has the keyboard and mouse (or whose Control Center tab is open) in `App::streaming`, as a stream alone, and the other side in `app::split::SplitScreen`. Each frame:

1. The other side's stream is pumped beside the app's frame: its notices, its pictures and its end (`App::split_step`).
2. The app waits for events until either side's next picture (`split_wait`). A controller's events go to the side that has it (`App::split_route_event`); the window's and the audio devices' go to both.
3. The side in `App::streaming` presents as a stream alone does, with its pacing, V-Sync or VRR, phase lock and Frame Warp, but draws its picture into its half (`stream::split::SplitView`). Inside that present, after its own picture and before the overlay, the other side draws its newest picture into the other half with the same drawing a stream alone uses (`Streaming::draw_split_side`, `Streaming::draw_picture`): its own plane pass, upscaler, 3D LUT and HDR conversion. The window is presented once.

Nothing is copied that a stream alone would not copy: each side draws straight into its half of the window's back buffer. The window stays one opaque image the size of the screen, so Wayland compositors still scan it out directly and Windows still flips it independently. A frame is made whenever either side has a picture due (`Streaming::split_due`), so each side's picture goes out at the first refresh after it is due, as a stream's alone does; with VRR the display refreshes for either side while both rates together fit under its top rate. Each side sends its PC phase-lock reports against the one display, so two PCs that take phase lock time their frames to the same refresh. The divider is the window's black clear between the halves (`split_screen::divider_px`).

Each side has its own controllers: `App::pads` for the side in `App::streaming` and `SplitScreen::other_pads` for the other. Each PC numbers its own players from one, and its rumble reaches its own controllers. A controller moves between the sides as if it were unplugged from one and plugged into the other (`App::split_move_pad`). SDL's one event filter serves both sides (`direct_motion`): a controller's event goes to the side that holds it, and while the frame waits to present each side lends its controllers to its own filter, so both sides' controllers reach their PCs at once, as a stream's alone do. Each side's statistics and toasts stay in its own half (`stream_hud::stats_in`, `toast_in`). The first side's start makes the renderer for what either side needs (HDR, 10-bit, full chroma, PyroWave, an upscaler), so nothing remakes it while a side plays.

The sides start one after the other through the launcher's ordinary start, run from the stream's frame (`App::poll_attempt`): the first side plays in its half while the second connects, and the empty half says what starts; a side steps aside into the other slot only once the new side's stream begins. A side that drops and reconnects does the same, beside the side still playing. The side's settings are its PC's settings over its own profile, with its half of the resolution, its share of the bitrate, and its sound output and microphone (`App::apply_split_side`); its frame rate is its own. A waiting side's pictures stay on the renderer, so nothing remakes the renderer while one waits (`App::stream_holds_renderer`).

On Linux without a desktop (KMS), the side that presents holds the display planes (`kms_scanout::peer`): its picture on one plane in its half, the other side's on a second plane of the same CRTC in the other half (`plan::split_candidates`, two overlay planes over a black primary first), and the overlay above both, put out in one atomic commit with no copy and no draw. The layout test shows the side's own first picture on both planes before the planes are taken. A side that stops presenting lets the display go (`Scanout::disengage`), and the new side's next picture takes it again. A commit that changes the second plane waits for the refresh. Both sides must decode to the same format on the GPU's VA-API surfaces; otherwise, and on a card with too few planes, the planes give up and the renderer draws both sides, as it does a stream alone.

When one side ends for good, the app ends it and the other reconnects at the whole screen's size and bitrate (`Streaming::take_whole_screen`), with every controller back on it.

From the command line, `nightjar --host <pc> --app <game> --split-host <pc> --split-app <game> [--split-layout side-by-side|top-bottom] [--split-share <percent>] [--split-resolution <W>x<H>] [--split-bitrate <Kbps>]` starts split screen as a frontend would.

## How the Android client builds it

Android's engine (`protocol/android`) keeps one session per process, as Dual screen mode does, so each side runs in its own process: the first in the Game activity, the second in a game process of its own (`:split`). The Game activity holds both sides' video surfaces in one window and hands the second one to the second process, which decodes straight into it; Android's compositor shows both, so each side keeps its own hardware decoder, HDR and timing. The Game activity reads every input and sends each controller's, and the keyboard and mouse's, to the side it plays on; each process plays its sound on its own output and records from its own microphone.

## Shared rules

Both clients take their sizes, rectangles, bitrates and who plays where from `nightjar_policy::split_screen` (`protocol/policy/src/split_screen.rs`), and its tests are the narrowest check of them.

## Limits

- One display refreshes at one rate. With VRR, both sides' pictures go out at their own time while their frame rates together fit under the display's top rate. Above it (two 120 fps streams on a 120 Hz display), the side that does not present reports its phase against the other side's presents, so two PCs that take phase lock land their frames on the same present; a PC that does not take phase lock can have a frame wait up to a refresh.
