#!/usr/bin/env python3
"""Teach the text renderers of COSMIC programs the outlined fonts (../mesmerize-outline-fonts).

Usage: text-outline.py FOLDER...   patches every copy of cryoglyph (graphics card) and iced's tiny_skia (software)
renderer below the folders, normally the private CARGO_HOME of a package build after `cargo fetch`. Fails when one of
the two is missing or looks different, so a build never silently loses the outline.

It also keeps programs with the software renderer from crashing when a display changes its scale (RESIZE below), and
ends a program whose display is gone instead of letting it write errors for ever (DISPATCH below).

The font's table MzOl holds the outline colour (4 bytes) and for every glyph the number of its outline glyph (2 bytes,
0 = none). All outlines of a text are drawn first, then all letters, so no outline ever covers a letter. Fonts without
the table are drawn as before. Letters about as dark (or as light) as the outline get none: black text on an accent
button would only turn into a blob.
"""
import sys
from pathlib import Path

HELPER = '''
/// Mesmerize: the outline that belongs to a glyph of an outlined font: its glyph and its colour. `font` remembers the
/// last font asked for, so that text in an ordinary font costs one comparison per glyph.
fn outline_of(
    font_system: &mut cosmic_text::FontSystem,
    font: &mut Option<(cosmic_text::fontdb::ID, Vec<u8>)>,
    key: &cosmic_text::CacheKey,
    text: [u8; 3],
) -> Option<(u16, [u8; 3])> {
    if font.as_ref().is_none_or(|(id, _)| *id != key.font_id) {
        let table = font_system
            .get_font(key.font_id, key.font_weight)
            .and_then(|font| font.as_swash().table(u32::from_be_bytes(*b"MzOl")).map(<[u8]>::to_vec))
            .unwrap_or_default();
        *font = Some((key.font_id, table));
    }
    let (_, table) = font.as_ref()?;
    let outline = [*table.first()?, *table.get(1)?, *table.get(2)?];
    let luma = |[r, g, b]: [u8; 3]| (299 * i32::from(r) + 587 * i32::from(g) + 114 * i32::from(b)) / 1000;
    if (luma(outline) - luma(text)).abs() < 48 {
        return None;
    }
    let at = 4 + 2 * usize::from(key.glyph_id);
    let glyph = u16::from_be_bytes([*table.get(at)?, *table.get(at + 1)?]);
    (glyph != 0).then_some((glyph, outline))
}
'''

CRYOGLYPH = [
    ('''                .skip_while(|run| !is_run_visible(run))
                .take_while(is_run_visible);

            for run in layout_runs {
                for glyph in run.glyphs.iter() {
                    let physical_glyph =
                        glyph.physical((text_area.left, text_area.top), text_area.scale);
''', '''                .skip_while(|run| !is_run_visible(run))
                .take_while(is_run_visible)
                .collect::<Vec<_>>();

            let mut outline_font = None;
            for (outline, run) in [true, false]
                .into_iter()
                .flat_map(|outline| layout_runs.iter().map(move |run| (outline, run)))
            {
                for glyph in run.glyphs.iter() {
                    let mut physical_glyph =
                        glyph.physical((text_area.left, text_area.top), text_area.scale);

                    let mut outline_color = None;
                    if outline {
                        let text = glyph.color_opt.unwrap_or(text_area.default_color);
                        let Some((id, color)) = outline_of(
                            font_system,
                            &mut outline_font,
                            &physical_glyph.cache_key,
                            [text.r(), text.g(), text.b()],
                        ) else {
                            continue;
                        };
                        physical_glyph.cache_key.glyph_id = id;
                        outline_color = Some(color);
                    }
'''),
    ('''                        None => text_area.default_color,
                    };
''', '''                        None => text_area.default_color,
                    };
                    let color = match outline_color {
                        Some([r, g, b]) => cosmic_text::Color::rgba(r, g, b, color.a()),
                        None => color,
                    };
'''),
]

TINY_SKIA = [
    ('''    for run in buffer.layout_runs() {
        for glyph in run.glyphs {
            let physical_glyph = glyph.physical(
                (position.x, position.y),
                transformation.scale_factor(),
            );

            if let Some((buffer, placement)) = glyph_cache.allocate(
                physical_glyph.cache_key,
                glyph.color_opt.map(from_color).unwrap_or(color),
''', '''    let mut outline_font = None;
    for (outline, run) in [true, false]
        .into_iter()
        .flat_map(|outline| buffer.layout_runs().map(move |run| (outline, run)))
    {
        for glyph in run.glyphs {
            let mut physical_glyph = glyph.physical(
                (position.x, position.y),
                transformation.scale_factor(),
            );

            let mut glyph_color =
                glyph.color_opt.map(from_color).unwrap_or(color);
            if outline {
                let [r, g, b, _] = glyph_color.into_rgba8();
                let Some((id, [r, g, b])) = outline_of(
                    font_system,
                    &mut outline_font,
                    &physical_glyph.cache_key,
                    [r, g, b],
                ) else {
                    continue;
                };
                physical_glyph.cache_key.glyph_id = id;
                glyph_color = Color::from_rgb8(r, g, b);
            }

            if let Some((buffer, placement)) = glyph_cache.allocate(
                physical_glyph.cache_key,
                glyph_color,
'''),
]


# A second, unrelated repair of the same file set, here because every recipe already runs this script: iced's software
# renderer ended the whole program ("Create pixel map") when the scale or size of a display changed between two frames.
RESIZE = [
    ('''    let physical_size = viewport.physical_size();

    let mut buffer = surface
''', '''    let physical_size = viewport.physical_size();

    // Mesmerize: nothing can be drawn into an empty surface; skip the frame.
    if physical_size.width == 0 || physical_size.height == 0 {
        return Ok(());
    }

    let mut buffer = surface
'''),
    ('''        let mut pixels = tiny_skia::PixmapMut::from_bytes(
            bytemuck::cast_slice_mut(&mut buffer),
            physical_size.width,
            physical_size.height,
        )
        .expect("Create pixel map");
''', '''        // Mesmerize: while the scale or size of an output changes, the buffer can still have the
        // old size for a frame. That is not a reason to panic: report the surface as outdated, the
        // caller configures it for the new size and draws again.
        let Some(mut pixels) = tiny_skia::PixmapMut::from_bytes(
            bytemuck::cast_slice_mut(&mut buffer),
            physical_size.width,
            physical_size.height,
        ) else {
            return Err(compositor::SurfaceError::Outdated);
        };
'''),
]

# A third one, from upstream iced (495d6e5 by Frederic Laing, "exit on terminal dispatch errors", MIT) for programs that
# are pinned to an older iced: without it the window loop of a program whose compositor is gone logs "SCTK dispatch
# error" as fast as it can, for ever. Programs with a newer iced have it already and are left alone.
DISPATCH = [
    ('''impl SctkEventLoop {
    pub(crate) fn new(
''', '''struct ExitNotifier {
    sender: mpsc::UnboundedSender<Control>,
    proxy: winit::event_loop::EventLoopProxy,
}

impl Drop for ExitNotifier {
    fn drop(&mut self) {
        _ = self.sender.unbounded_send(Control::Crash(
            crate::Error::EventLoop(winit::error::EventLoopError::ExitFailure(
                1,
            )),
        ));
        self.proxy.wake_up();
    }
}

impl SctkEventLoop {
    pub(crate) fn new(
'''),
    ('''            std::thread::spawn(move || {
                let _display = connection.display();
''', '''            std::thread::spawn(move || {
                let mut _exit_notifier = None;
                let _display = connection.display();
'''),
    ('''                        log::error!("SCTK dispatch error: {err}");
''', '''                        log::error!("SCTK dispatch error: {err}");
                        _exit_notifier = Some(ExitNotifier {
                            sender: state.state.events_sender.clone(),
                            proxy: state.state.proxy.clone(),
                        });
                        return Err(Error::Calloop(err));
'''),
]
CRASH = [
    ('''                                self.error = Some(error);
                                event_loop.exit();
''', '''                                self.error = Some(error);
                                event_loop.exit();
                                break; // Mesmerize: display gone
'''),
]


def patch(path, edits, helper=HELPER, done="outline_of", what="text outline"):
    text = path.read_text()
    if done in text:
        return print("already patched:", path)
    for old, new in edits:
        if text.count(old) != 1:
            sys.exit(f"{path}: looks different from what this patch knows")
        text = text.replace(old, new)
    path.write_text(text + helper)
    print(f"{what}:", path)


found = {"cryoglyph": 0, "tiny_skia": 0}
for folder in map(Path, sys.argv[1:]):
    if folder.resolve().is_relative_to(Path.home() / ".cargo"):
        sys.exit("refusing to change the shared ~/.cargo; build with a private CARGO_HOME")
    for path in folder.rglob("src/text_render.rs"):
        if "cryoglyph" in str(path):
            patch(path, CRYOGLYPH)
            found["cryoglyph"] += 1
    for path in folder.rglob("tiny_skia/src/text.rs"):
        patch(path, TINY_SKIA)
        patch(path.parent / "window/compositor.rs", RESIZE, "", "Mesmerize: while the scale", "no crash on resize")
        found["tiny_skia"] += 1
    for path in folder.rglob("winit/src/platform_specific/wayland/event_loop/mod.rs"):
        if "_exit_notifier" not in path.read_text():
            patch(path, DISPATCH, "", "_exit_notifier", "ends when the display is gone")
            patch(path.parents[3] / "lib.rs", CRASH, "", "Mesmerize: display gone", "ends when the display is gone")
if not all(found.values()):
    sys.exit(f"not every renderer was found: {found}")
