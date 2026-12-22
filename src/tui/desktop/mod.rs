//! The planner in a window: the `scotfree-desktop` binary's arguments and
//! the launch it makes of them, and the skin that draws the shared tree
//! through bevy's own renderer on a grid of cells one monospace glyph
//! each.

#[cfg(any(test, target_os = "android"))]
mod android;
mod areas;
mod bars;
mod basis;
mod browse;
mod card;
mod charts;
mod chrome;
mod fields;
#[cfg(any(test, target_os = "android"))]
mod keyboard;
mod material;
mod menus;
mod overlays;
mod overview;
mod pill;
#[cfg(test)]
mod split;
mod tabs;
mod widgets;

use std::time::Duration;

use crate::client::environment::state_dir;
use anyhow::bail;
use bevy_a11y::AccessibilityPlugin;
use bevy_app::{
    App, AppExit, PanicHandlerPlugin, PostUpdate, PreUpdate, Startup, TaskPoolPlugin, Update,
};
use bevy_asset::{AssetPlugin, Assets, Handle};
use bevy_camera::{Camera2d, CameraPlugin, ClearColor};
use bevy_core_pipeline::CorePipelinePlugin;
use bevy_diagnostic::FrameCountPlugin;
use bevy_ecs::change_detection::{DetectChanges, DetectChangesMut};
use bevy_ecs::message::MessageReader;
use bevy_ecs::prelude::{
    Added, Changed, Commands, Component, IntoScheduleConfigs, Or, Query, Res, ResMut, Single, With,
    Without,
};
use bevy_image::ImagePlugin;
use bevy_input::InputPlugin;
use bevy_input_focus::tab_navigation::TabNavigationPlugin;
use bevy_input_focus::{InputDispatchPlugin, InputFocusPlugin};
use bevy_math::Vec2;
use bevy_mesh::MeshPlugin;
use bevy_render::RenderPlugin;
use bevy_sprite_render::SpriteRenderPlugin;
use bevy_text::{EmSize, Font, FontSize, LineHeight, RemSize, TextFont, TextPlugin};
use bevy_time::TimePlugin;
use bevy_transform::TransformPlugin;
use bevy_ui::{IsDefaultUiCamera, Node, UiPlugin, UiSystems};
use bevy_ui_render::UiRenderPlugin;
use bevy_window::{
    PrimaryWindow, Window, WindowCloseRequested, WindowPlugin, WindowResizeConstraints,
};
use bevy_winit::{UpdateMode, WinitPlugin, WinitSettings};
use clap::Args;
use plurimus::bevy_ui_widgets::UiWidgetsPlugins;
use plurimus::ratatui_core::text::Line;
use plurimus::render::CameraSystems;
use plurimus::terminal::{CellSize, TerminalSize};

use crate::tui::TuiArgs;
use crate::tui::command::{self, defer_named};
use crate::tui::edit::{Said, TextField};
use crate::tui::guard::{MIN_SIZE, Notice};
use crate::tui::theme::Theme;
use crate::tui::watch::POLL_SECONDS;

/// Arguments of the desktop binary: the `tui` command's, and the light
/// variant.
#[derive(Args, Debug)]
pub struct DesktopArgs {
    /// What to open, and where else the tax tables are.
    #[command(flatten)]
    pub tui: TuiArgs,
    /// Wear a theme family's light variant.
    #[arg(long)]
    pub light: bool,
}

const TITLE: &str = "ScotFree";
/// The Wayland app id and X11 `WM_CLASS` a Linux launcher entry matches the
/// window by; the same id as the macOS bundle.
const APP_ID: &str = "io.github.slightlyfunnydeal.scotfree";
const LOG_FILE: &str = "desktop.log";
/// The face every glyph is drawn in, embedded so a window needs no font
/// of the machine's. Its licence is beside it, and `FONTLOG.txt`, which
/// names the symbols added to it.
const FACE: &[u8] = include_bytes!("../../../data/fonts/Inconsolata-Regular.ttf");
const FONT_SIZE: f32 = 16.0;
/// A cell: the face advances half its size, and a row leaves a quarter
/// of the size between lines; nothing measures the face at runtime.
const CELL: Vec2 = Vec2::new(FONT_SIZE / 2.0, FONT_SIZE * 1.25);

/// A figure the window says at twice the size, which the pins leave as
/// said: a glyph is then two cells wide and two tall, so it stays on the
/// grid. Only on text the window spawns itself, never on a shared node.
#[derive(Component, Debug, Default)]
pub(super) struct Figure;

/// The logical pixels a grid of `cols` by `rows` cells takes.
fn in_pixels(cols: u16, rows: u16) -> Vec2 {
    Vec2::new(f32::from(cols), f32::from(rows)) * CELL
}

/// Runs the planner in a window until it is quit.
///
/// # Errors
///
/// Where the tables, the history or the log cannot be set up, the session
/// cannot open, or the app exits with an error.
pub fn run(args: &DesktopArgs) -> anyhow::Result<()> {
    let launch = crate::tui::native_launch(&args.tui, args.light)?;
    let mut app = App::new();
    add_window(&mut app);
    crate::tui::build_shared(&mut app, launch, skin).map_err(anyhow::Error::msg)?;
    crate::tui::install_log(&app, state_dir().map(|dir| dir.join(LOG_FILE)))?;
    match app.run() {
        AppExit::Success => Ok(()),
        AppExit::Error(code) => bail!("desktop exited with error code {code}"),
    }
}

/// Bevy's window, renderer, text and picking from the granular crates, as
/// plurimus's own windowed example assembles them; nothing of bevy's
/// logging, since the journal is the process's subscriber. This comes
/// before the shared tree adds plurimus's core, which spawns a virtual
/// window only where none is there by then.
fn add_window(app: &mut App) {
    let (cols, rows) = chrome::floor_cells();
    let floor = in_pixels(cols, rows);
    app.add_plugins((
        PanicHandlerPlugin,
        TaskPoolPlugin::default(),
        FrameCountPlugin,
        TimePlugin,
        TransformPlugin,
        InputPlugin,
        InputFocusPlugin,
        InputDispatchPlugin,
        TabNavigationPlugin,
        WindowPlugin {
            primary_window: Some(Window {
                title: TITLE.into(),
                name: Some(APP_ID.into()),
                resolution: floor.as_uvec2().into(),
                resize_constraints: WindowResizeConstraints {
                    min_width: floor.x,
                    min_height: floor.y,
                    ..WindowResizeConstraints::default()
                },
                ..Window::default()
            }),
            close_when_requested: false,
            ..WindowPlugin::default()
        },
        AccessibilityPlugin,
        AssetPlugin::default(),
        WinitPlugin::default(),
    ));
    app.add_plugins((
        RenderPlugin::default(),
        ImagePlugin::default(),
        MeshPlugin,
        CameraPlugin,
        CorePipelinePlugin,
        SpriteRenderPlugin,
        TextPlugin,
        UiPlugin,
        UiRenderPlugin,
        UiWidgetsPlugins,
    ));
}

/// The window's look over the shared tree: one cell size every `Rem` and
/// `Em` resolve to, the face every text is set in, the theme's ground,
/// and the frame's size in cells for what lays itself out by it.
fn skin(app: &mut App) {
    app.world_mut()
        .resource_mut::<Assets<Font>>()
        .insert(&Handle::<Font>::default(), Font::from_bytes(FACE.to_vec()))
        .expect("the default font handle is live");
    app.insert_resource(RemSize(CELL.y));
    app.insert_resource(CellSize {
        x: CELL.x,
        y: CELL.y,
    });
    app.add_plugins((
        areas::plugin,
        bars::plugin,
        basis::plugin,
        browse::plugin,
        charts::plugin,
        card::plugin,
        chrome::plugin,
        tabs::plugin,
        widgets::plugin,
        menus::plugin,
        overview::plugin,
        fields::plugin,
        material::plugin,
        overlays::plugin,
    ));
    #[cfg(target_os = "android")]
    app.add_plugins((android::plugin, keyboard::plugin));
    app.add_systems(Startup, spawn_camera);
    app.add_systems(
        PreUpdate,
        (
            size_in_cells.before(CameraSystems::SyncSize),
            size_in_words,
            ask_on_close,
        ),
    );
    app.add_systems(Update, clear_to_the_ground);
    app.insert_resource(sleep_when_idle());
    app.add_systems(
        PostUpdate,
        (
            (pin_fonts, pin_line_heights).before(UiSystems::Content),
            size_ems.after(UiSystems::Content).before(UiSystems::Layout),
        ),
    );
}

/// The window's camera draws its UI: the shell's terminal camera is a
/// bevy camera too, at the same order, and draws nothing in a window.
fn spawn_camera(mut commands: Commands) {
    commands.spawn((Camera2d, IsDefaultUiCamera));
}

/// How often the window draws: for an input, for whatever asks for the
/// next frame - work beside the frames, while it runs - and once a beat,
/// the file watch's, in and out of focus alike, since the plan is edited
/// elsewhere while the window is not focused.
fn sleep_when_idle() -> WinitSettings {
    let idle = UpdateMode::reactive_low_power(Duration::from_secs_f32(POLL_SECONDS));
    WinitSettings {
        focused_mode: idle,
        unfocused_mode: idle,
    }
}

/// What the shell lays itself out by: the window in whole cells.
fn size_in_cells(window: Single<&Window, With<PrimaryWindow>>, mut size: ResMut<TerminalSize>) {
    let whole = (window.resolution.size() / CELL).floor();
    size.set_if_neq(TerminalSize::new(whole.x as u16, whole.y as u16));
}

/// Says what the window is too small for, and its own size, in pixels
/// rounded down, so a window short of the size needed never says it has it.
fn size_in_words(
    window: Single<&Window, With<PrimaryWindow>>,
    mut notice: Single<&mut Said, With<Notice>>,
) {
    let needed = in_pixels(MIN_SIZE.cols, MIN_SIZE.rows);
    let now = window.resolution.size().floor();
    notice.set_if_neq(Said(Line::raw(format!(
        "window too small: {} × {} needed, {} × {} now",
        needed.x, needed.y, now.x, now.y
    ))));
}

/// Every node's em is a cell's width, where bevy would make it the font
/// size of a text node and leave the rest at its default.
fn size_ems(mut nodes: Query<&mut EmSize, (With<Node>, Or<(Added<Node>, Changed<EmSize>)>)>) {
    for mut em in &mut nodes {
        em.set_if_neq(EmSize(CELL.x));
    }
}

/// Every text and span but a figure is set at the one size, whatever font
/// it was given for its weight or style; a size set back to bevy's own is
/// pinned again.
fn pin_fonts(mut fonts: Query<&mut TextFont, (Changed<TextFont>, Without<Figure>)>) {
    for mut font in &mut fonts {
        if !matches!(font.font_size, FontSize::Px(size) if size == FONT_SIZE) {
            font.font_size = FontSize::Px(FONT_SIZE);
        }
    }
}

/// Every line but a figure's and a form field's is a row tall.
fn pin_line_heights(
    mut heights: Query<&mut LineHeight, (Changed<LineHeight>, Without<Figure>, Without<TextField>)>,
) {
    for mut height in &mut heights {
        height.set_if_neq(LineHeight::Px(CELL.y));
    }
}

fn clear_to_the_ground(theme: Res<Theme>, mut clear: ResMut<ClearColor>) {
    if theme.is_changed() {
        clear.0 = theme.ground();
    }
}

/// The window's close button asks what the `quit` command asks, so an
/// unsaved draft is not lost to it.
fn ask_on_close(mut closing: MessageReader<WindowCloseRequested>, mut commands: Commands) {
    if closing.read().next().is_some() {
        defer_named(&mut commands, command::QUIT);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use bevy_ecs::hierarchy::ChildOf;
    use bevy_ecs::prelude::{Entity, With, Without, World};
    use bevy_ecs::system::RunSystemOnce;
    use plurimus::input::VirtualWindow;
    use plurimus::widget::UiWidget;
    use plurimus::widgets::{Button, ListBox};

    use super::*;
    use crate::tui::chart::SeriesChart;
    use crate::tui::layout::Rule;
    use crate::tui::nav::{Page, SurfaceRoot};
    use crate::tui::pane::Framed;
    use crate::tui::support::{
        SIZE, headless_app, headless_app_dressed, redrawn, scratch_dir, show,
    };

    /// The page a widget stands on, climbing to its surface's root.
    fn page_of(world: &World, mut entity: Entity) -> Option<Page> {
        loop {
            if let Some(SurfaceRoot(surface)) = world.get::<SurfaceRoot>(entity) {
                return *surface;
            }
            entity = world.get::<ChildOf>(entity)?.parent();
        }
    }

    /// The window has no other font to fall back on, so a symbol the face
    /// lacks is drawn as nothing. Braille is a chart's in the terminal; the
    /// window draws its own.
    #[test]
    fn the_face_has_a_cell_wide_glyph_for_every_symbol_of_the_frames() {
        let face = ttf_parser::Face::parse(FACE, 0).unwrap();
        let cell = face.units_per_em() / 2;
        let is_drawn = |symbol| {
            let glyph = face.glyph_index(symbol);
            glyph.and_then(|glyph| face.glyph_hor_advance(glyph)) == Some(cell)
        };
        let frames = concat!(env!("CARGO_MANIFEST_DIR"), "/src/tui/snapshots");
        // The marks of the window alone, which no frame holds.
        let mut said = String::from("✗×");
        for frame in std::fs::read_dir(frames).unwrap() {
            said += &std::fs::read_to_string(frame.unwrap().path()).unwrap();
        }
        assert!(said.contains('⇥'), "the frames were read");
        let missing: BTreeSet<char> = said
            .chars()
            .filter(|symbol| !symbol.is_control() && !('\u{2800}'..='\u{28ff}').contains(symbol))
            .filter(|&symbol| !is_drawn(symbol))
            .collect();
        assert!(missing.is_empty(), "the window cannot draw {missing:?}");
    }

    #[test]
    fn a_figure_keeps_its_size_through_the_pins_and_the_rest_is_pinned() {
        let mut world = World::new();
        let doubled = FONT_SIZE * 2.0;
        let figure = world
            .spawn((Figure, TextFont::from_font_size(doubled)))
            .id();
        let plain = world.spawn(TextFont::from_font_size(doubled)).id();
        world.run_system_once(pin_fonts).unwrap();
        let size = |entity: Entity| world.get::<TextFont>(entity).unwrap().font_size;
        assert_eq!(size(figure), FontSize::Px(doubled));
        assert_eq!(size(plain), FontSize::Px(FONT_SIZE));
    }

    /// The window draws a pane's frame, a chart's plot, a rule, a list
    /// and a button itself and nothing else ratatui draws, so no page may
    /// hold another widget.
    #[test]
    fn every_page_s_widgets_are_what_the_window_draws() {
        let mut app = headless_app(SIZE);
        for page in Page::ALL {
            show(&mut app, page);
        }
        let world = app.world_mut();
        let mut widgets = world.query_filtered::<Entity, (
            With<UiWidget>,
            Without<Framed>,
            Without<SeriesChart>,
            Without<Rule>,
            Without<ListBox>,
            Without<Button>,
        )>();
        let strays: Vec<(Entity, Page)> = widgets
            .iter(world)
            .filter_map(|widget| page_of(world, widget).map(|page| (widget, page)))
            .collect();
        assert!(
            strays.is_empty(),
            "widgets the window does not draw: {strays:?}"
        );
    }

    /// The window hangs a frame's line and title in the pane they frame, so
    /// a page that clears a pane of its own takes them with it.
    #[test]
    fn the_window_opens_on_a_folder_and_keeps_every_frame() {
        let mut app = headless_app_dressed(scratch_dir(), SIZE, |app| {
            app.add_plugins((chrome::plugin, tabs::plugin, widgets::plugin));
        });
        app.update();
    }

    #[test]
    fn a_small_window_says_the_pixels_it_needs_and_has_and_wraps_to_fit() {
        let mut app = headless_app(SIZE);
        app.add_systems(
            PreUpdate,
            (size_in_cells.before(CameraSystems::SyncSize), size_in_words),
        );
        let world = app.world_mut();
        let mut windows = world.query_filtered::<Entity, With<PrimaryWindow>>();
        let window = windows.single(world).unwrap();
        // Plurimus sizes a window of its own by the cells, not the cells by it.
        world.entity_mut(window).remove::<VirtualWindow>();
        for (width, height, now) in [(1023.5, 700.0, "1023 × 700"), (360.0, 800.0, "360 × 800")] {
            let mut sized = app.world_mut().get_mut::<Window>(window).unwrap();
            // Only a scaled screen has half pixels.
            sized.resolution.set_scale_factor(2.0);
            sized.resolution.set(width, height);
            let frame = redrawn(&mut app);
            let said: Vec<&str> = frame.split_whitespace().collect();
            assert_eq!(
                said.join(" "),
                format!("window too small: 1024 × 640 needed, {now} now"),
                "{frame}"
            );
        }
    }

    #[test]
    fn the_window_s_camera_draws_the_ui_beside_the_terminal_camera() {
        use bevy_ui::DefaultUiCamera;
        use bevy_window::PrimaryWindow;
        use plurimus::render::TerminalCamera;

        let mut world = World::new();
        world.spawn((Window::default(), PrimaryWindow));
        // The shell's frame spawns its camera first, which bevy_ui's
        // tie-break between cameras of one order then favours.
        world.spawn(TerminalCamera::default());
        world.run_system_once(spawn_camera).unwrap();
        let window_s = world
            .query_filtered::<Entity, With<Camera2d>>()
            .single(&world)
            .unwrap();
        let drawing = world
            .run_system_once(|cameras: DefaultUiCamera| cameras.get())
            .unwrap();
        assert_eq!(drawing, Some(window_s));
    }

    #[test]
    fn a_form_field_keeps_the_line_its_box_fits_when_every_other_line_is_a_row() {
        let mut world = World::new();
        let field = world.spawn((TextField, LineHeight::Px(1.0))).id();
        let label = world.spawn(LineHeight::Px(1.0)).id();
        world.run_system_once(pin_line_heights).unwrap();
        assert_eq!(world.get::<LineHeight>(field), Some(&LineHeight::Px(1.0)));
        assert_eq!(
            world.get::<LineHeight>(label),
            Some(&LineHeight::Px(CELL.y))
        );
    }
}
