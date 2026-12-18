//! The root view: playlist state, playback, covers, persistence and the
//! overlays.
//!
//! `SkaldApp` is the only place that owns mutable state. The modules in
//! [`crate::ui`] are views over it and never touch the player directly.

use crate::actions::{
    About, AddFiles, AddFolder, CloseOverlay, CopyPlaylistFiles, ExportPlaylist, MoveSelectedDown,
    MoveSelectedUp, PlayPause, PlaySelected, RemoveSelected, SelectAll, SelectNext, SelectPrevious,
    ToggleEqualizer,
};
use crate::library::tags::{self, CoverEdit, Metadata};
use crate::library::{self, Track, format_clock};
use crate::player::{Event, Player};
use crate::settings::{self, PlayerState, PlaylistState, Settings, WindowState};
use crate::ui::eq_overlay::gain_at_window_y;
use crate::ui::metadata_overlay::{FIELD_LABELS, apply_text_key};
use crate::ui::now_playing::{
    CLOCK_EDIT_MAX, SEEK_PAGE, SEEK_STEP, Step, VOLUME_EDIT_MAX, VOLUME_PAGE, VOLUME_STEP,
    VOLUME_WIDTH, apply_step, edit_text, fraction_at, main_x, parse_clock, parse_volume_percent,
    step_for_key, volume_x,
};
use crate::ui::row_menu::{MENU_HEIGHT, MENU_WIDTH};
use crate::ui::shell::{self, SPECTRUM_COLUMNS};
use crate::ui::theme::{
    FONT_FAMILY, Palette, ROW_HEIGHT, VISIBLE_ROWS, palette_for, scroll_to_show, wash_rgba,
};
use gpui::prelude::*;
use gpui::{
    AnyElement, Bounds, Context, ExternalPaths, FocusHandle, MouseButton, Pixels, Point, Render,
    RenderImage, ScrollDelta, SharedString, Window, div, point, px,
};
use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Which modal card is on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overlay {
    Equalizer,
    About,
}

/// Which horizontal slider is hovered, focused, edited or dragged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slider {
    Volume,
    Progress,
}

/// What a track row carries while it is dragged inside the list.
pub struct RowDrag {
    pub index: usize,
    pub label: SharedString,
}

/// The right-click popup on a playlist row: the row it belongs to and where
/// the pointer opened it, in window coordinates.
pub struct RowMenu {
    pub index: usize,
    pub position: Point<Pixels>,
}

/// One playlist tab. The active tab keeps its rows in [`SkaldApp`]'s own
/// fields and only stores its name here; an inactive tab keeps its whole view
/// state parked in this struct.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Playlist {
    pub name: String,
    pub tracks: Vec<Track>,
    pub selected: HashSet<usize>,
    pub current: Option<usize>,
    pub scroll: usize,
    pub position: f64,
}

impl Playlist {
    pub fn named(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Default::default()
        }
    }
}

/// The right-click popup on a playlist tab: the tab it belongs to and where the
/// pointer opened it, in window coordinates.
pub struct TabMenu {
    pub index: usize,
    pub position: Point<Pixels>,
}

/// The rename form: the tab being renamed and the name being typed.
pub struct PlaylistRename {
    pub index: usize,
    pub text: String,
}

/// What `startup` read back for one playlist: its rows in saved order and the
/// track and position it was left on.
struct RestoredPlaylist {
    last_track: Option<PathBuf>,
    last_position_ms: u64,
    tracks: Vec<Track>,
}

/// The metadata form: the row it edits, the fields being typed into, the
/// pending cover change and the preview of the cover slot.
pub struct MetadataEditor {
    pub index: usize,
    pub fields: Metadata,
    pub focus: usize,
    pub loaded: bool,
    pub saving: bool,
    pub error: Option<String>,
    pub cover: CoverEdit,
    pub preview: Option<Arc<RenderImage>>,
    pub has_cover: bool,
}

pub struct SkaldApp {
    pub(crate) tracks: Vec<Track>,
    pub(crate) selected: HashSet<usize>,
    pub(crate) current: Option<usize>,
    pub(crate) scroll: usize,
    pub(crate) position: f64,
    /// Every playlist tab in order. Entry `active` only carries the current
    /// tab's name: its rows live in the fields above until `park_active` runs.
    pub(crate) playlists: Vec<Playlist>,
    pub(crate) active: usize,
    pub(crate) settings: Settings,
    pub(crate) player: Option<Player>,
    pub(crate) paused: bool,
    pub(crate) loaded: bool,
    pub(crate) audio_error: Option<String>,
    pub(crate) cover: Option<Arc<RenderImage>>,
    pub(crate) background: Option<Arc<RenderImage>>,
    pub(crate) spectrum_image: Option<Arc<RenderImage>>,
    pub(crate) luminance: Option<f32>,
    pub(crate) overlay: Option<Overlay>,
    pub(crate) row_menu: Option<RowMenu>,
    pub(crate) tab_menu: Option<TabMenu>,
    pub(crate) editor: Option<MetadataEditor>,
    pub(crate) rename: Option<PlaylistRename>,
    pub(crate) drag: Option<Slider>,
    pub(crate) slider_hover: Option<Slider>,
    pub(crate) slider_focus: Option<Slider>,
    pub(crate) slider_edit: Option<Slider>,
    pub(crate) slider_edit_text: String,
    pub(crate) slider_edit_fresh: bool,
    pub(crate) eq_drag: Option<usize>,
    pub(crate) drop_slot: Option<usize>,
    pub(crate) tab_drop_slot: Option<usize>,
    pending_collapse: Option<usize>,
    pub(crate) loading: usize,
    pub(crate) settings_dirty: bool,
    pub(crate) state_dirty: bool,
    pub(crate) focus: FocusHandle,
    config: PathBuf,
    spectrum_history: VecDeque<Vec<f32>>,
    spectrum_pending: VecDeque<Vec<f32>>,
    spectrum_accum: f64,
    last_tick: Instant,
    scroll_fraction: f32,
    cover_generation: u64,
    editor_generation: u64,
    ticks: u64,
    ticking: bool,
    pending_playlists: Vec<PlaylistState>,
}

impl SkaldApp {
    pub(crate) fn new(cx: &mut Context<Self>) -> Self {
        let config = settings::config_dir();
        if let Err(error) = settings::ensure_first_run(&config) {
            log::warn!("could not create {}: {error:#}", config.display());
        }
        let settings = Settings::load(&config);
        let PlayerState {
            playlists: saved,
            active,
            ..
        } = PlayerState::load(&config);
        let mut playlists = Vec::with_capacity(saved.len());
        let mut pending_playlists = Vec::with_capacity(saved.len());
        for playlist in saved {
            playlists.push(Playlist::named(playlist.name.clone()));
            pending_playlists.push(PlaylistState {
                name: playlist.name,
                tracks: playlist
                    .tracks
                    .into_iter()
                    .filter(|path| path.is_file())
                    .collect(),
                last_track: playlist.last_track,
                last_position_ms: playlist.last_position_ms,
            });
        }

        Self {
            tracks: Vec::new(),
            selected: HashSet::new(),
            current: None,
            scroll: 0,
            position: 0.0,
            playlists,
            active,
            settings,
            player: None,
            paused: true,
            loaded: false,
            audio_error: None,
            cover: None,
            background: None,
            spectrum_image: None,
            spectrum_pending: VecDeque::with_capacity(SPECTRUM_COLUMNS),
            spectrum_accum: 0.0,
            last_tick: Instant::now(),
            luminance: None,
            overlay: None,
            row_menu: None,
            tab_menu: None,
            editor: None,
            rename: None,
            drag: None,
            slider_hover: None,
            slider_focus: None,
            slider_edit: None,
            slider_edit_text: String::new(),
            slider_edit_fresh: false,
            eq_drag: None,
            drop_slot: None,
            tab_drop_slot: None,
            pending_collapse: None,
            loading: 0,
            settings_dirty: false,
            state_dirty: false,
            focus: cx.focus_handle(),
            config,
            spectrum_history: VecDeque::with_capacity(SPECTRUM_COLUMNS),
            scroll_fraction: 0.0,
            cover_generation: 0,
            editor_generation: 0,
            ticks: 0,
            ticking: false,
            pending_playlists,
        }
    }

    /// Restores every saved playlist and the last track of each, in the order
    /// the paths were saved. Called once the view is attached to a window, so
    /// background tasks can report back.
    pub(crate) fn startup(&mut self, cx: &mut Context<Self>) {
        let pending = std::mem::take(&mut self.pending_playlists);
        if pending.iter().all(|playlist| playlist.tracks.is_empty()) {
            return;
        }
        self.loading += 1;
        cx.spawn(async move |this, cx| {
            let restored = cx
                .background_executor()
                .spawn(async move {
                    pending
                        .into_iter()
                        .map(|playlist| RestoredPlaylist {
                            tracks: library::read_tracks(&playlist.tracks),
                            last_track: playlist.last_track,
                            last_position_ms: playlist.last_position_ms,
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.finish_restore(restored, cx);
            });
        })
        .detach();
    }

    /// Fills each playlist from what `startup` read back and restores the
    /// remembered track of each.
    fn finish_restore(&mut self, restored: Vec<RestoredPlaylist>, cx: &mut Context<Self>) {
        let mut restored_any = false;
        for (index, entry) in restored.into_iter().enumerate() {
            if index >= self.playlists.len() {
                break;
            }
            let RestoredPlaylist {
                last_track,
                last_position_ms,
                tracks,
            } = entry;
            restored_any |= !tracks.is_empty();
            let position = last_position_ms as f64 / 1000.0;
            let last_index = last_track
                .and_then(|path| tracks.iter().position(|track| track.path == path))
                .or((!tracks.is_empty()).then_some(0));
            if index == self.active {
                self.tracks = tracks;
                if let Some(current) = last_index {
                    self.set_current(current, cx);
                    self.position = position.max(0.0);
                }
            } else {
                let playlist = &mut self.playlists[index];
                playlist.tracks = tracks;
                playlist.current = last_index;
                playlist.position = position.max(0.0);
            }
        }
        self.loading = self.loading.saturating_sub(1);
        if restored_any {
            self.save_state();
        }
        cx.notify();
    }

    pub(crate) fn palette(&self) -> Palette {
        palette_for(self.luminance)
    }

    pub(crate) fn is_playing(&self) -> bool {
        self.player
            .as_ref()
            .is_some_and(|player| player.is_playing())
    }

    pub(crate) fn duration(&self) -> f64 {
        self.current
            .and_then(|index| self.tracks.get(index))
            .map(|track| track.duration)
            .unwrap_or(0.0)
    }

    pub(crate) fn max_scroll(&self) -> usize {
        self.tracks.len().saturating_sub(VISIBLE_ROWS)
    }

    // ---------------------------------------------------------------- overlays

    pub(crate) fn toggle_overlay(&mut self, overlay: Overlay, cx: &mut Context<Self>) {
        self.overlay = if self.overlay == Some(overlay) {
            None
        } else {
            Some(overlay)
        };
        cx.notify();
    }

    pub(crate) fn close_overlay(&mut self, cx: &mut Context<Self>) {
        let mut closed = self.overlay.take().is_some();
        if self.row_menu.take().is_some() {
            closed = true;
        }
        if self.tab_menu.take().is_some() {
            closed = true;
        }
        if self.editor.is_some() {
            self.close_editor(cx);
            closed = true;
        }
        if self.rename.is_some() {
            self.close_rename(cx);
            closed = true;
        }
        if closed {
            cx.notify();
        }
    }

    // --------------------------------------------------------------- metadata

    /// Opens the right-click popup for row `index` at the pointer, kept inside
    /// the window so neither edge can hide it.
    pub(crate) fn open_row_menu(
        &mut self,
        index: usize,
        position: Point<Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if index >= self.tracks.len() || self.editor.is_some() {
            return;
        }
        let viewport = window.viewport_size();
        let max_x = (f32::from(viewport.width) - MENU_WIDTH).max(0.0);
        let max_y = (f32::from(viewport.height) - MENU_HEIGHT).max(0.0);
        let x = f32::from(position.x).clamp(0.0, max_x);
        let y = f32::from(position.y).clamp(0.0, max_y);
        self.row_menu = Some(RowMenu {
            index,
            position: point(px(x), px(y)),
        });
        cx.notify();
    }

    pub(crate) fn close_row_menu(&mut self, cx: &mut Context<Self>) {
        if self.row_menu.take().is_some() {
            cx.notify();
        }
    }

    /// Opens the metadata form for row `index` and reads its tags off the UI
    /// thread; the form shows `Loading tags…` until the read lands.
    pub(crate) fn open_metadata_editor(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(path) = self.tracks.get(index).map(|track| track.path.clone()) else {
            return;
        };
        self.row_menu = None;
        let generation = self.editor_generation.wrapping_add(1);
        self.editor_generation = generation;
        self.editor = Some(MetadataEditor {
            index,
            fields: Metadata::default(),
            focus: 0,
            loaded: false,
            saving: false,
            error: None,
            cover: CoverEdit::Keep,
            preview: None,
            has_cover: false,
        });
        cx.notify();

        cx.spawn(async move |this, cx| {
            let snapshot = cx
                .background_executor()
                .spawn(async move { tags::read(&path) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.editor_generation != generation {
                    return;
                }
                let Some(editor) = this.editor.as_mut() else {
                    return;
                };
                editor.loaded = true;
                match snapshot {
                    Ok(snapshot) => {
                        editor.fields = snapshot.metadata;
                        editor.has_cover = snapshot.cover.is_some();
                        editor.preview = snapshot.cover.as_deref().and_then(cover_preview);
                    }
                    Err(error) => {
                        log::warn!("could not read the tags: {error:#}");
                        editor.error = Some(format!("Could not read the tags: {error}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn close_editor(&mut self, cx: &mut Context<Self>) {
        self.editor_generation = self.editor_generation.wrapping_add(1);
        if let Some(editor) = self.editor.take() {
            if let Some(preview) = editor.preview {
                cx.drop_image(preview, None);
            }
            cx.notify();
        }
    }

    pub(crate) fn cancel_metadata(&mut self, cx: &mut Context<Self>) {
        if self.editor.is_some() {
            self.close_editor(cx);
        }
    }

    pub(crate) fn set_editor_focus(&mut self, field: usize, cx: &mut Context<Self>) {
        if let Some(editor) = self.editor.as_mut()
            && field < FIELD_LABELS.len()
        {
            editor.focus = field;
            cx.notify();
        }
    }

    /// Picks a JPEG or PNG for the cover slot and swaps it into the preview.
    pub(crate) fn pick_cover(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = self.editor.as_ref() else {
            return;
        };
        if editor.saving {
            return;
        }
        let generation = self.editor_generation;
        let future = rfd::AsyncFileDialog::new()
            .set_title("Choose Cover Art")
            .add_filter("Images", &["jpg", "jpeg", "png"])
            .pick_file();
        cx.spawn(async move |this, cx| {
            let Some(handle) = future.await else {
                return;
            };
            let path = handle.path().to_path_buf();
            let bytes = cx
                .background_executor()
                .spawn(async move { std::fs::read(&path) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.editor_generation != generation {
                    return;
                }
                let Some(editor) = this.editor.as_mut() else {
                    return;
                };
                match bytes {
                    Ok(bytes) => match cover_preview(&bytes) {
                        Some(preview) => {
                            if let Some(old) = editor.preview.replace(preview) {
                                cx.drop_image(old, None);
                            }
                            editor.cover = CoverEdit::Set(bytes);
                            editor.has_cover = true;
                            editor.error = None;
                        }
                        None => {
                            editor.error = Some("Could not read that image".to_string());
                        }
                    },
                    Err(error) => {
                        log::warn!("could not read the chosen cover: {error}");
                        editor.error = Some("Could not read that image".to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn remove_cover(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = self.editor.as_mut() else {
            return;
        };
        if editor.saving || !editor.loaded {
            return;
        }
        if let Some(preview) = editor.preview.take() {
            cx.drop_image(preview, None);
        }
        editor.cover = CoverEdit::Remove;
        editor.has_cover = false;
        editor.error = None;
        cx.notify();
    }

    /// Writes the form to the file off the UI thread, then refreshes the row
    /// and the playing cover from what the file now says.
    pub(crate) fn save_metadata(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = self.editor.as_mut() else {
            return;
        };
        if editor.saving || !editor.loaded {
            return;
        }
        let index = editor.index;
        let Some(path) = self.tracks.get(index).map(|track| track.path.clone()) else {
            return;
        };
        let fields = editor.fields.clone();
        let cover = editor.cover.clone();
        let shown_path = path.clone();
        editor.saving = true;
        editor.error = None;
        cx.notify();

        let generation = self.editor_generation;
        let target = self.active;
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    tags::write(&path, &fields, cover)?;
                    library::read_track(&path)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                let same_editor = this.editor_generation == generation;
                match result {
                    Ok(track) => {
                        // The file changed on disk, so the row and the cover
                        // follow it even if the form was closed mid-write. A
                        // tab switch mid-write parks the row in the playlist
                        // the edit started on.
                        let active_row =
                            index < this.tracks.len() && this.tracks[index].path == shown_path;
                        if this.active == target && active_row {
                            this.tracks[index] = track;
                            if this.current == Some(index) {
                                this.load_cover(cx);
                            }
                        } else if this.active != target
                            && let Some(playlist) = this.playlists.get_mut(target)
                            && index < playlist.tracks.len()
                            && playlist.tracks[index].path == shown_path
                        {
                            playlist.tracks[index] = track;
                        }
                        if same_editor {
                            this.close_editor(cx);
                        }
                    }
                    Err(error) => {
                        log::warn!(
                            "could not write the tags of {}: {error:#}",
                            shown_path.display()
                        );
                        if same_editor && let Some(editor) = this.editor.as_mut() {
                            editor.saving = false;
                            editor.error = Some(format!("Could not save the tags: {error}"));
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    // --------------------------------------------------------------- playlists

    /// Moves the live rows into the active playlist's slot, so `playlists` can
    /// be mutated. The name stays in `playlists[active]` throughout.
    fn park_active(&mut self) {
        let slot = &mut self.playlists[self.active];
        slot.tracks = std::mem::take(&mut self.tracks);
        slot.selected = std::mem::take(&mut self.selected);
        slot.current = self.current.take();
        slot.scroll = self.scroll;
        self.scroll = 0;
        slot.position = self.position;
        self.position = 0.0;
    }

    /// Moves the active playlist's slot back into the live fields.
    fn load_active(&mut self) {
        let slot = &mut self.playlists[self.active];
        self.tracks = std::mem::take(&mut slot.tracks);
        self.selected = std::mem::take(&mut slot.selected);
        self.current = slot.current.take();
        self.scroll = slot.scroll;
        slot.scroll = 0;
        self.position = slot.position;
        slot.position = 0.0;
        self.pending_collapse = None;
    }

    /// Silences audio and forgets the loaded track, so the next playlist starts
    /// paused with its remembered track and position.
    ///
    /// `Player::stop` terminates the decode thread for good, which would leave
    /// every later `play` on a dropped channel; pausing keeps the thread alive
    /// and the next `play` flushes the ring and opens the new track.
    fn stop_playback(&mut self, cx: &mut Context<Self>) {
        if let Some(player) = &self.player {
            player.pause();
        }
        self.loaded = false;
        self.paused = true;
        self.clear_spectrum(cx);
    }

    pub(crate) fn activate_playlist(&mut self, index: usize, cx: &mut Context<Self>) {
        if index == self.active || index >= self.playlists.len() {
            return;
        }
        self.park_active();
        self.active = index;
        self.load_active();
        self.stop_playback(cx);
        self.load_cover(cx);
        self.save_state();
        cx.notify();
    }

    pub(crate) fn add_playlist(&mut self, cx: &mut Context<Self>) {
        let names: Vec<String> = self
            .playlists
            .iter()
            .map(|playlist| playlist.name.clone())
            .collect();
        let name = next_playlist_name(&names);
        self.park_active();
        self.playlists.push(Playlist::named(name));
        self.active = self.playlists.len() - 1;
        self.load_active();
        self.stop_playback(cx);
        self.load_cover(cx);
        self.save_state();
        cx.notify();
    }

    pub(crate) fn close_playlist(&mut self, index: usize, cx: &mut Context<Self>) {
        if index >= self.playlists.len() {
            return;
        }
        let was_active = index == self.active;
        self.park_active();
        self.playlists.remove(index);
        if self.playlists.is_empty() {
            self.playlists
                .push(Playlist::named(settings::DEFAULT_PLAYLIST_NAME));
            self.active = 0;
        } else if index < self.active {
            self.active -= 1;
        } else if was_active {
            self.active = self.active.min(self.playlists.len() - 1);
        }
        self.load_active();
        if was_active {
            self.stop_playback(cx);
            self.load_cover(cx);
        }
        self.save_state();
        cx.notify();
    }

    /// Moves the dragged tab to `slot`, where `slot` counts tabs in the current
    /// order: zero is before the first tab and `playlists.len()` the end.
    pub(crate) fn move_playlist(&mut self, from: usize, slot: usize, cx: &mut Context<Self>) {
        let count = self.playlists.len();
        if from >= count {
            return;
        }
        let new_order = reorder_playlists(count, from, slot);
        self.tab_drop_slot = None;
        if new_order.iter().enumerate().all(|(step, row)| *row == step) {
            // Dropped beside itself: nothing to write, but the hairline has to
            // go away.
            cx.notify();
            return;
        }

        // `new_order[step]` is the tab that ends up at `step`; invert it so the
        // active tab can be told where it went.
        let mut moved_to = vec![usize::MAX; count];
        for (step, row) in new_order.iter().enumerate() {
            moved_to[*row] = step;
        }

        self.park_active();
        let old = std::mem::take(&mut self.playlists);
        self.playlists = new_order.iter().map(|row| old[*row].clone()).collect();
        self.active = moved_to[self.active];
        self.load_active();
        self.save_state();
        cx.notify();
    }

    /// Renames the playlist at `index`, ignoring a blank name. Returns whether
    /// the tab changed.
    pub(crate) fn rename_playlist(&mut self, index: usize, name: &str) -> bool {
        let name = name.trim();
        if name.is_empty() {
            return false;
        }
        let Some(playlist) = self.playlists.get_mut(index) else {
            return false;
        };
        if playlist.name == name {
            return false;
        }
        playlist.name = name.to_string();
        true
    }

    /// Opens the right-click popup for tab `index` at the pointer, kept inside
    /// the window so neither edge can hide it.
    pub(crate) fn open_tab_menu(
        &mut self,
        index: usize,
        position: Point<Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if index >= self.playlists.len() || self.editor.is_some() || self.rename.is_some() {
            return;
        }
        let viewport = window.viewport_size();
        let max_x = (f32::from(viewport.width) - MENU_WIDTH).max(0.0);
        let max_y = (f32::from(viewport.height) - MENU_HEIGHT).max(0.0);
        let x = f32::from(position.x).clamp(0.0, max_x);
        let y = f32::from(position.y).clamp(0.0, max_y);
        self.tab_menu = Some(TabMenu {
            index,
            position: point(px(x), px(y)),
        });
        cx.notify();
    }

    pub(crate) fn close_tab_menu(&mut self, cx: &mut Context<Self>) {
        if self.tab_menu.take().is_some() {
            cx.notify();
        }
    }

    /// Opens the rename modal on the tab's current name.
    pub(crate) fn open_rename(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(playlist) = self.playlists.get(index) else {
            return;
        };
        self.tab_menu = None;
        self.rename = Some(PlaylistRename {
            index,
            text: playlist.name.clone(),
        });
        cx.notify();
    }

    pub(crate) fn close_rename(&mut self, cx: &mut Context<Self>) {
        if self.rename.take().is_some() {
            cx.notify();
        }
    }

    /// Writes the typed name to the tab. A blank name keeps the old one.
    pub(crate) fn commit_rename(&mut self, cx: &mut Context<Self>) {
        let Some(rename) = self.rename.take() else {
            return;
        };
        if self.rename_playlist(rename.index, &rename.text) {
            self.save_state();
        }
        cx.notify();
    }

    pub(crate) fn handle_rename_key(&mut self, event: &gpui::KeyDownEvent, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let modifiers = event.keystroke.modifiers;
        if modifiers.control || modifiers.platform || modifiers.alt {
            return;
        }
        if key == "enter" {
            self.commit_rename(cx);
            return;
        }
        let Some(rename) = self.rename.as_mut() else {
            return;
        };
        if let Some(next) = apply_text_key(&rename.text, key, event.keystroke.key_char.as_deref()) {
            rename.text = next;
            cx.notify();
        }
    }

    // ---------------------------------------------------------------- playlist

    pub(crate) fn click_row(
        &mut self,
        index: usize,
        modifiers: gpui::Modifiers,
        click_count: usize,
        cx: &mut Context<Self>,
    ) {
        if index >= self.tracks.len() {
            return;
        }
        let extend = modifiers.shift || modifiers.platform || modifiers.control;
        if extend {
            if !self.selected.insert(index) {
                self.selected.remove(&index);
            }
            self.pending_collapse = None;
        } else if self.selected.len() > 1 && self.selected.contains(&index) {
            // Keep the block together so a drag can carry all of it; a plain
            // click collapses it again on release.
            self.pending_collapse = Some(index);
        } else {
            self.selected.clear();
            self.selected.insert(index);
            self.pending_collapse = None;
        }
        if click_count >= 2 {
            self.play_index(index, 0.0, cx);
        }
        cx.notify();
    }

    /// Collapses a multi-row selection that was held together for a drag when
    /// the press turned out to be a plain click.
    pub(crate) fn collapse_selection(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.pending_collapse.take() == Some(index) {
            self.selected.clear();
            self.selected.insert(index);
            cx.notify();
        }
    }

    pub(crate) fn scroll_by(&mut self, delta: ScrollDelta, cx: &mut Context<Self>) {
        // Positive wheel deltas mean "scroll up" in GPUI, matching the
        // platform's natural direction; the list counts rows downwards.
        let rows = match delta {
            ScrollDelta::Lines(delta) => -delta.y,
            ScrollDelta::Pixels(delta) => -f32::from(delta.y) / ROW_HEIGHT,
        };
        self.scroll_fraction += rows;
        let steps = self.scroll_fraction.trunc() as i32;
        if steps == 0 {
            return;
        }
        self.scroll_fraction -= steps as f32;
        let next = if steps < 0 {
            self.scroll.saturating_sub(steps.unsigned_abs() as usize)
        } else {
            (self.scroll + steps as usize).min(self.max_scroll())
        };
        if next != self.scroll {
            self.scroll = next;
            cx.notify();
        }
    }

    pub(crate) fn select_relative(&mut self, delta: i32, cx: &mut Context<Self>) {
        if self.tracks.is_empty() {
            return;
        }
        let anchor = self
            .selected
            .iter()
            .min()
            .copied()
            .or(self.current)
            .unwrap_or(0);
        let target = (anchor as i64 + delta as i64).clamp(0, self.tracks.len() as i64 - 1) as usize;
        self.selected.clear();
        self.selected.insert(target);
        self.scroll = scroll_to_show(self.scroll, self.tracks.len(), target);
        cx.notify();
    }

    /// Selects every row so the whole playlist can be removed or moved at once.
    pub(crate) fn select_all(&mut self, cx: &mut Context<Self>) {
        if self.tracks.is_empty() {
            return;
        }
        self.selected = (0..self.tracks.len()).collect();
        self.pending_collapse = None;
        cx.notify();
    }

    pub(crate) fn play_selected(&mut self, cx: &mut Context<Self>) {
        if let Some(index) = self.selected.iter().min().copied() {
            self.play_index(index, 0.0, cx);
        } else {
            self.toggle_playback(cx);
        }
    }

    pub(crate) fn remove_selected(&mut self, cx: &mut Context<Self>) {
        if self.selected.is_empty() || self.tracks.is_empty() {
            return;
        }
        let removed: HashSet<usize> = self
            .selected
            .iter()
            .copied()
            .filter(|index| *index < self.tracks.len())
            .collect();
        if removed.is_empty() {
            return;
        }

        let old_current = self.current;
        let mut kept = Vec::with_capacity(self.tracks.len() - removed.len());
        let mut new_current = None;
        for (index, track) in std::mem::take(&mut self.tracks).into_iter().enumerate() {
            if removed.contains(&index) {
                continue;
            }
            if old_current == Some(index) {
                new_current = Some(kept.len());
            }
            kept.push(track);
        }
        self.tracks = kept;
        self.selected.clear();

        if old_current.is_some() && new_current.is_none() {
            self.current = None;
            self.position = 0.0;
            self.loaded = false;
            self.paused = true;
            if let Some(player) = &self.player {
                player.stop();
            }
            self.clear_cover(cx);
        } else {
            self.current = new_current;
        }

        self.scroll = self.scroll.min(self.max_scroll());
        self.state_dirty = true;
        cx.notify();
    }

    /// Moves the whole selection up (`-1`) or down (`1`) by one row without
    /// changing the selection. The playlist order is remembered by
    /// `state.json`, so the move survives a restart.
    pub(crate) fn move_selected(&mut self, delta: i32, cx: &mut Context<Self>) {
        let count = self.tracks.len();
        if count < 2 || self.selected.is_empty() || !matches!(delta, -1 | 1) {
            return;
        }
        let old_selection: HashSet<usize> = self
            .selected
            .iter()
            .copied()
            .filter(|index| *index < count)
            .collect();
        if old_selection.is_empty() {
            return;
        }

        let mut order: Vec<usize> = (0..count).collect();
        move_selected_order(&mut order, &old_selection, delta);
        if order.iter().enumerate().all(|(step, row)| *row == step) {
            return; // the selection was already at the edge, nothing moved
        }

        // `order[step]` is the row that ends up at `step`; invert it so each
        // tracked row can be told where it went.
        let mut moved_to = vec![usize::MAX; count];
        for (step, row) in order.iter().enumerate() {
            moved_to[*row] = step;
        }

        let old_tracks = self.tracks.clone();
        self.tracks = order.iter().map(|row| old_tracks[*row].clone()).collect();
        self.selected = old_selection.iter().map(|row| moved_to[*row]).collect();
        self.current = self.current.map(|row| moved_to[row]);

        // `Alt+Up`/`Alt+Down` repeat at the key rate, so this path only marks
        // the state dirty; the tick flushes it once the keys settle.
        self.state_dirty = true;
        cx.notify();
    }

    /// Moves the dragged row, or the whole selection when the dragged row is
    /// part of it, to `slot`. `slot` counts rows in the current playlist: zero
    /// is the top and `tracks.len()` the end.
    pub(crate) fn drop_rows(&mut self, dragged: usize, slot: usize, cx: &mut Context<Self>) {
        let count = self.tracks.len();
        if dragged >= count {
            return;
        }
        let moving: HashSet<usize> = if self.selected.contains(&dragged) {
            self.selected
                .iter()
                .copied()
                .filter(|index| *index < count)
                .collect()
        } else {
            HashSet::from([dragged])
        };

        let order: Vec<usize> = (0..count).collect();
        let new_order = reorder_order(&order, &moving, slot);
        if new_order.iter().enumerate().all(|(step, row)| *row == step) {
            return; // dropped back where it started, nothing to write
        }

        // `new_order[step]` is the row that ends up at `step`; invert it so each
        // tracked row can be told where it went.
        let mut moved_to = vec![usize::MAX; count];
        for (step, row) in new_order.iter().enumerate() {
            moved_to[*row] = step;
        }

        let old_tracks = self.tracks.clone();
        self.tracks = new_order
            .iter()
            .map(|row| old_tracks[*row].clone())
            .collect();
        self.selected = moving.iter().map(|row| moved_to[*row]).collect();
        self.current = self.current.map(|row| moved_to[row]);
        // Dropping in the strip below the last visible row lands the block just
        // past the fold; reveal it instead of letting it disappear.
        self.scroll = scroll_to_show(self.scroll, count, first_moved(&new_order, &moving));
        self.drop_slot = None;
        self.save_state();
        cx.notify();
    }

    // ---------------------------------------------------------------- playback

    pub(crate) fn toggle_playback(&mut self, cx: &mut Context<Self>) {
        let index = match self.current {
            Some(index) if index < self.tracks.len() => Some(index),
            _ => self
                .selected
                .iter()
                .min()
                .copied()
                .or(if self.tracks.is_empty() {
                    None
                } else {
                    Some(0)
                }),
        };
        let Some(index) = index else {
            return;
        };

        if self.loaded
            && self.current == Some(index)
            && let Some(player) = &self.player
        {
            if self.paused {
                player.resume();
                self.paused = false;
            } else {
                player.pause();
                self.paused = true;
                self.state_dirty = true;
            }
            cx.notify();
            return;
        }

        let start = if self.current == Some(index) {
            let duration = self.duration();
            if duration > 0.0 && self.position >= duration - 0.25 {
                0.0
            } else {
                self.position
            }
        } else {
            0.0
        };
        self.play_index(index, start, cx);
    }

    fn play_index(&mut self, index: usize, start: f64, cx: &mut Context<Self>) {
        if index >= self.tracks.len() {
            return;
        }
        if self.current != Some(index) {
            self.set_current(index, cx);
        }
        self.position = start.max(0.0);
        let path = self.tracks[index].path.clone();
        if self.ensure_player() {
            if let Some(player) = &self.player {
                player.play(path, self.position);
            }
            self.paused = false;
            self.loaded = true;
            self.audio_error = None;
        }
        self.state_dirty = true;
        cx.notify();
    }

    fn ensure_player(&mut self) -> bool {
        if self.player.is_none() {
            match Player::new(self.settings.volume, self.settings.eq) {
                Ok(player) => self.player = Some(player),
                Err(error) => {
                    log::error!("audio unavailable: {error:#}");
                    self.audio_error = Some(format!("Audio unavailable: {error}"));
                    return false;
                }
            }
        }
        true
    }

    fn set_current(&mut self, index: usize, cx: &mut Context<Self>) {
        if index >= self.tracks.len() {
            return;
        }
        self.current = Some(index);
        self.position = 0.0;
        self.scroll = scroll_to_show(self.scroll, self.tracks.len(), index);
        self.clear_spectrum(cx);
        self.load_cover(cx);
        self.state_dirty = true;
        cx.notify();
    }

    // ---------------------------------------------------------------- sliders

    /// Whether the halo and the live value chip show for `slider`.
    pub(crate) fn slider_active(&self, slider: Slider) -> bool {
        self.slider_hover == Some(slider)
            || self.slider_focus == Some(slider)
            || self.drag == Some(slider)
    }

    pub(crate) fn set_slider_hover(
        &mut self,
        slider: Slider,
        hovered: bool,
        cx: &mut Context<Self>,
    ) {
        let next = if hovered {
            Some(slider)
        } else if self.slider_hover == Some(slider) {
            None
        } else {
            self.slider_hover
        };
        if next != self.slider_hover {
            self.slider_hover = next;
            cx.notify();
        }
    }

    /// Sets the level of `slider` from a window x, shared by drag, keyboard and
    /// typed values.
    pub(crate) fn set_volume_fraction(&mut self, fraction: f32, cx: &mut Context<Self>) {
        self.settings.volume = fraction.clamp(settings::MIN_VOLUME, settings::MAX_VOLUME);
        if let Some(player) = &self.player {
            player.set_volume(self.settings.volume);
        }
        self.settings_dirty = true;
        cx.notify();
    }

    pub(crate) fn seek_to_seconds(&mut self, seconds: f64, cx: &mut Context<Self>) {
        let duration = self.duration();
        if duration <= 0.0 {
            return;
        }
        self.position = seconds.clamp(0.0, duration);
        self.clear_spectrum(cx);
        if self.loaded
            && let Some(player) = &self.player
        {
            player.seek(self.position);
        }
        self.state_dirty = true;
        cx.notify();
    }

    pub(crate) fn set_volume_at(&mut self, x: Pixels, window: &Window, cx: &mut Context<Self>) {
        let left = volume_x(f32::from(window.viewport_size().width));
        let fraction = fraction_at(f32::from(x), left, VOLUME_WIDTH);
        self.set_volume_fraction(fraction, cx);
    }

    pub(crate) fn seek_at(&mut self, x: Pixels, window: &Window, cx: &mut Context<Self>) {
        let duration = self.duration();
        if duration <= 0.0 {
            return;
        }
        let (left, width) = main_x(f32::from(window.viewport_size().width));
        let fraction = f64::from(fraction_at(f32::from(x), left, width - 2.0));
        self.seek_to_seconds(fraction * duration, cx);
    }

    /// Click-to-jump and drag start in one motion.
    pub(crate) fn begin_slider_drag(
        &mut self,
        slider: Slider,
        x: Pixels,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        self.commit_slider_edit(cx);
        self.slider_focus = Some(slider);
        self.drag = Some(slider);
        self.slide_to(slider, x, window, cx);
        cx.notify();
    }

    /// Follows the cursor during a drag. The window-level listener calls this
    /// from anywhere in the window, so the drag never breaks at the bar's edge.
    pub(crate) fn drag_slider_to(&mut self, x: Pixels, window: &Window, cx: &mut Context<Self>) {
        if let Some(slider) = self.drag {
            self.slide_to(slider, x, window, cx);
        }
    }

    fn slide_to(&mut self, slider: Slider, x: Pixels, window: &Window, cx: &mut Context<Self>) {
        match slider {
            Slider::Volume => self.set_volume_at(x, window, cx),
            Slider::Progress => self.seek_at(x, window, cx),
        }
    }

    pub(crate) fn end_slider_drag(&mut self, cx: &mut Context<Self>) {
        match self.drag.take() {
            Some(Slider::Volume) => {
                self.settings_dirty = true;
                cx.notify();
            }
            Some(Slider::Progress) => {
                self.save_position();
                cx.notify();
            }
            None => {}
        }
    }

    pub(crate) fn focus_next_slider(&mut self, cx: &mut Context<Self>) {
        self.slider_focus = match self.slider_focus {
            None => Some(Slider::Volume),
            Some(Slider::Volume) => Some(Slider::Progress),
            Some(Slider::Progress) => None,
        };
        cx.notify();
    }

    pub(crate) fn nudge_slider(&mut self, slider: Slider, step: Step, cx: &mut Context<Self>) {
        match slider {
            Slider::Volume => {
                let volume = apply_step(
                    f64::from(self.settings.volume),
                    f64::from(settings::MIN_VOLUME),
                    f64::from(settings::MAX_VOLUME),
                    step,
                    f64::from(VOLUME_STEP),
                    f64::from(VOLUME_PAGE),
                );
                self.set_volume_fraction(volume as f32, cx);
            }
            Slider::Progress => {
                let position = apply_step(
                    self.position,
                    0.0,
                    self.duration(),
                    step,
                    SEEK_STEP,
                    SEEK_PAGE,
                );
                self.seek_to_seconds(position, cx);
            }
        }
    }

    pub(crate) fn begin_slider_edit(&mut self, slider: Slider, cx: &mut Context<Self>) {
        self.drag = None;
        self.slider_focus = Some(slider);
        self.slider_edit = Some(slider);
        self.slider_edit_fresh = true;
        self.slider_edit_text = match slider {
            Slider::Volume => (self.settings.volume.clamp(0.0, 1.0) * 100.0)
                .round()
                .to_string(),
            Slider::Progress => format_clock(self.position),
        };
        cx.notify();
    }

    pub(crate) fn commit_slider_edit(&mut self, cx: &mut Context<Self>) {
        let Some(slider) = self.slider_edit.take() else {
            return;
        };
        let fresh = std::mem::take(&mut self.slider_edit_fresh);
        let text = std::mem::take(&mut self.slider_edit_text);
        // Opening a field and clicking away without typing must not round the
        // current value off the seeded text.
        if fresh {
            cx.notify();
            return;
        }
        match slider {
            Slider::Volume => {
                if let Some(fraction) = parse_volume_percent(&text) {
                    self.set_volume_fraction(fraction, cx);
                }
            }
            Slider::Progress => {
                if let Some(seconds) = parse_clock(&text) {
                    self.seek_to_seconds(seconds, cx);
                }
            }
        }
        cx.notify();
    }

    pub(crate) fn cancel_slider_edit(&mut self, cx: &mut Context<Self>) {
        if self.slider_edit.take().is_some() {
            self.slider_edit_text.clear();
            self.slider_edit_fresh = false;
            cx.notify();
        }
    }

    /// Typing into a value field, stepping a focused slider, and Tab between the
    /// two. Bindings resolve before key listeners, so the action handlers above
    /// step aside while a field is being edited.
    pub(crate) fn handle_slider_key(&mut self, event: &gpui::KeyDownEvent, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let modifiers = event.keystroke.modifiers;

        if key == "tab" {
            self.commit_slider_edit(cx);
            self.focus_next_slider(cx);
            return;
        }

        if let Some(slider) = self.slider_edit {
            if modifiers.control || modifiers.platform || modifiers.alt {
                return;
            }
            match key {
                "enter" => self.commit_slider_edit(cx),
                "escape" => self.cancel_slider_edit(cx),
                _ => {
                    let allow_colon = slider == Slider::Progress;
                    let max_len = if allow_colon {
                        CLOCK_EDIT_MAX
                    } else {
                        VOLUME_EDIT_MAX
                    };
                    let replacing = self.slider_edit_fresh && key != "backspace" && key != "delete";
                    let base = if replacing {
                        String::new()
                    } else {
                        self.slider_edit_text.clone()
                    };
                    if let Some(text) = edit_text(&base, key, max_len, allow_colon) {
                        self.slider_edit_fresh = false;
                        self.slider_edit_text = text;
                        cx.notify();
                    }
                }
            }
            return;
        }

        if let Some(slider) = self.slider_focus {
            if key == "escape" {
                self.slider_focus = None;
                cx.notify();
                return;
            }
            if let Some(step) = step_for_key(key) {
                self.nudge_slider(slider, step, cx);
            }
        }
    }

    pub(crate) fn save_position(&mut self) {
        self.state_dirty = true;
    }

    /// True while a value field is being typed into. Key bindings resolve before
    /// the field's key listener, so playlist and playback shortcuts check this
    /// and step aside, otherwise Backspace would delete rows mid-edit.
    pub(crate) fn shortcuts_blocked(&self) -> bool {
        self.slider_edit.is_some()
            || self.editor.is_some()
            || self.row_menu.is_some()
            || self.tab_menu.is_some()
            || self.rename.is_some()
    }

    pub(crate) fn set_eq_gain_at(
        &mut self,
        index: usize,
        y: Pixels,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if index >= self.settings.eq.len() {
            return;
        }
        let gain = gain_at_window_y(f32::from(window.viewport_size().height), f32::from(y));
        self.settings.eq[index] = gain;
        if let Some(player) = &self.player {
            player.set_eq(self.settings.eq);
        }
        self.settings_dirty = true;
        cx.notify();
    }

    // ------------------------------------------------------------------ import

    pub(crate) fn add_folder(&mut self, cx: &mut Context<Self>) {
        let future = rfd::AsyncFileDialog::new()
            .set_title("Add Folder")
            .pick_folders();
        cx.spawn(async move |this, cx| {
            let Some(handles) = future.await else {
                return;
            };
            let paths: Vec<PathBuf> = handles
                .into_iter()
                .map(|handle| handle.path().to_path_buf())
                .collect();
            let _ = this.update(cx, |this, cx| {
                this.import_paths(paths, cx);
            });
        })
        .detach();
    }

    pub(crate) fn add_files(&mut self, cx: &mut Context<Self>) {
        let future = rfd::AsyncFileDialog::new()
            .set_title("Add Files")
            .add_filter("Audio", &["flac", "wav", "mp3"])
            .pick_files();
        cx.spawn(async move |this, cx| {
            let Some(handles) = future.await else {
                return;
            };
            let paths: Vec<PathBuf> = handles
                .into_iter()
                .map(|handle| handle.path().to_path_buf())
                .collect();
            let _ = this.update(cx, |this, cx| {
                this.import_paths(paths, cx);
            });
        })
        .detach();
    }

    // ------------------------------------------------------------------ export

    pub(crate) fn export_playlist(&mut self, cx: &mut Context<Self>) {
        if self.tracks.is_empty() {
            show_notice(
                rfd::MessageLevel::Info,
                "Nothing to export",
                "The playlist is empty. Add a folder or some files first.".to_string(),
                cx,
            );
            return;
        }

        let tracks = self.tracks.clone();
        let future = rfd::AsyncFileDialog::new()
            .set_title("Export Playlist")
            .add_filter("M3U playlist", &["m3u"])
            .set_file_name("playlist.m3u")
            .save_file();
        cx.spawn(async move |_, cx| {
            let Some(handle) = future.await else {
                return;
            };
            let path = handle.path().to_path_buf();
            let result = cx
                .background_executor()
                .spawn(async move { library::export::write_m3u(&tracks, &path) })
                .await;
            match result {
                Ok(path) => log::info!("exported the playlist to {}", path.display()),
                Err(error) => {
                    log::warn!("could not export the playlist: {error:#}");
                    notice_dialog(
                        rfd::MessageLevel::Error,
                        "Export failed",
                        format!("Could not write the playlist: {error:#}"),
                    )
                    .show()
                    .await;
                }
            }
        })
        .detach();
    }

    pub(crate) fn copy_playlist_files(&mut self, cx: &mut Context<Self>) {
        if self.tracks.is_empty() {
            show_notice(
                rfd::MessageLevel::Info,
                "Nothing to copy",
                "The playlist is empty. Add a folder or some files first.".to_string(),
                cx,
            );
            return;
        }

        let tracks = self.tracks.clone();
        let future = rfd::AsyncFileDialog::new()
            .set_title("Copy Playlist Files")
            .pick_folder();
        cx.spawn(async move |_, cx| {
            let Some(handle) = future.await else {
                return;
            };
            let destination = handle.path().to_path_buf();
            let result = cx
                .background_executor()
                .spawn(async move { library::export::copy_files(&tracks, &destination) })
                .await;
            match result {
                Ok(report) if report.skipped == 0 => {
                    log::info!("copied {} playlist files", report.copied);
                }
                Ok(report) => {
                    log::warn!(
                        "copied {} files and skipped {}",
                        report.copied,
                        report.skipped
                    );
                    notice_dialog(
                        rfd::MessageLevel::Warning,
                        "Copy finished with problems",
                        format!(
                            "Copied {} of {} files. The others are missing or unreadable.",
                            report.copied,
                            report.copied + report.skipped
                        ),
                    )
                    .show()
                    .await;
                }
                Err(error) => {
                    log::warn!("could not copy the playlist files: {error:#}");
                    notice_dialog(
                        rfd::MessageLevel::Error,
                        "Copy failed",
                        format!("Could not copy the playlist files: {error:#}"),
                    )
                    .show()
                    .await;
                }
            }
        })
        .detach();
    }

    fn import_paths(&mut self, inputs: Vec<PathBuf>, cx: &mut Context<Self>) {
        if inputs.is_empty() {
            return;
        }
        self.loading += 1;
        let target = self.active;
        let mut seen: HashSet<PathBuf> = self
            .tracks
            .iter()
            .map(|track| path_key(&track.path))
            .collect();

        cx.spawn(async move |this, cx| {
            let scanned = cx
                .background_executor()
                .spawn(async move { library::scan(&inputs) })
                .await;
            let _ = this.update(cx, |this, cx| {
                let fresh: Vec<Track> = scanned
                    .into_iter()
                    .filter(|track| seen.insert(path_key(&track.path)))
                    .collect();
                let added = !fresh.is_empty();

                // The import lands in the playlist that was active when it
                // started, even if the user switched tabs while it scanned.
                if this.active == target {
                    this.tracks.extend(fresh);
                    if this.current.is_none() && !this.tracks.is_empty() {
                        this.set_current(0, cx);
                    }
                } else if let Some(playlist) = this.playlists.get_mut(target) {
                    playlist.tracks.extend(fresh);
                } else {
                    log::warn!(
                        "dropping {} imported tracks: the playlist was closed",
                        fresh.len()
                    );
                }
                this.loading = this.loading.saturating_sub(1);
                if added {
                    this.save_state();
                }
                cx.notify();
            });
        })
        .detach();
    }

    // ------------------------------------------------------------------- cover

    fn load_cover(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self
            .current
            .and_then(|index| self.tracks.get(index))
            .map(|track| track.path.clone())
        else {
            self.clear_cover(cx);
            return;
        };

        let generation = self.cover_generation.wrapping_add(1);
        self.cover_generation = generation;
        cx.spawn(async move |this, cx| {
            let cover = cx
                .background_executor()
                .spawn(async move { library::load_cover(&path) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.cover_generation != generation {
                    return;
                }
                match cover {
                    Some(cover) => {
                        if let Some(old) = this.cover.take() {
                            cx.drop_image(old, None);
                        }
                        if let Some(old) = this.background.take() {
                            cx.drop_image(old, None);
                        }
                        this.luminance = Some(cover.luminance);
                        let palette = palette_for(Some(cover.luminance));
                        this.background = Some(shell::render_image(library::background_bitmap(
                            &cover.image,
                            wash_rgba(palette.overlay),
                        )));
                        this.cover = Some(shell::render_image(cover.image));
                    }
                    None => this.clear_cover(cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn clear_cover(&mut self, cx: &mut Context<Self>) {
        self.cover_generation = self.cover_generation.wrapping_add(1);
        if let Some(old) = self.cover.take() {
            cx.drop_image(old, None);
        }
        if let Some(old) = self.background.take() {
            cx.drop_image(old, None);
        }
        self.luminance = None;
        cx.notify();
    }

    // -------------------------------------------------------------- persistence

    fn persist_settings(&self) {
        if let Err(error) = self.settings.save(&self.config) {
            log::warn!("could not save settings: {error:#}");
        }
    }

    fn persist_state(&self) {
        let state = PlayerState {
            playlists: self.saved_playlists(),
            active: self.active,
            ..Default::default()
        };
        if let Err(error) = state.save(&self.config) {
            log::warn!("could not save state: {error:#}");
        }
    }

    /// Every playlist as it is saved, in tab order. The active tab comes from
    /// the live fields, the others from their parked slot.
    fn saved_playlists(&self) -> Vec<PlaylistState> {
        let mut saved = Vec::with_capacity(self.playlists.len());
        for (index, playlist) in self.playlists.iter().enumerate() {
            let (tracks, current, position) = if index == self.active {
                (self.tracks.as_slice(), self.current, self.position)
            } else {
                (
                    playlist.tracks.as_slice(),
                    playlist.current,
                    playlist.position,
                )
            };
            saved.push(PlaylistState {
                name: playlist.name.clone(),
                tracks: tracks.iter().map(|track| track.path.clone()).collect(),
                last_track: current
                    .and_then(|row| tracks.get(row))
                    .map(|track| track.path.clone()),
                last_position_ms: (position.max(0.0) * 1000.0) as u64,
            });
        }
        saved
    }

    /// Writes the playlists right away, so a one-shot edit survives even if the
    /// process goes away before the next periodic flush. Drops, imports and the
    /// tab operations call this: a serialise plus fsync per key repeat would
    /// stall the UI thread, so reorders and removals stay on the dirty flag.
    fn save_state(&mut self) {
        self.persist_state();
        self.state_dirty = false;
    }

    /// Called from the window's close callback: keep the frame the user left.
    pub(crate) fn remember_window(&mut self, bounds: Bounds<Pixels>) {
        self.settings.window = Some(WindowState::new(
            f32::from(bounds.origin.x),
            f32::from(bounds.origin.y),
            f32::from(bounds.size.width),
            f32::from(bounds.size.height),
        ));
        self.settings_dirty = true;
    }

    /// Flush both files and stop the audio thread before the window goes away.
    pub(crate) fn shutdown(&mut self) {
        if let Some(player) = &self.player {
            player.pause();
        }
        self.persist_settings();
        self.persist_state();
    }

    /// The custom close button: flush exactly like the native close did, then
    /// remove the window.
    pub(crate) fn close_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.remember_window(window.bounds());
        self.shutdown();
        window.remove_window();
        cx.quit();
    }

    /// Drops queued and displayed spectrum data, for example after a seek.
    fn clear_spectrum(&mut self, cx: &mut Context<Self>) {
        self.spectrum_pending.clear();
        self.spectrum_accum = 0.0;
        if !self.spectrum_history.is_empty() {
            self.spectrum_history.clear();
            if let Some(old) = self.spectrum_image.take() {
                cx.drop_image(old, None);
            }
        }
    }

    // -------------------------------------------------------------------- tick

    fn start_ticker(&mut self, cx: &mut Context<Self>) {
        if self.ticking {
            return;
        }
        self.ticking = true;
        cx.spawn(async move |this, cx| {
            loop {
                // Match the display refresh so spectrum columns appear as they
                // are decoded instead of arriving in 50 ms batches.
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
                let alive = this.update(cx, |this, cx| {
                    this.tick(cx);
                });
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        let mut dirty = false;
        // A drag that ended outside the list never reaches the drop handler.
        if self.drop_slot.is_some() && !cx.has_active_drag() {
            self.drop_slot = None;
            dirty = true;
        }
        if self.tab_drop_slot.is_some() && !cx.has_active_drag() {
            self.tab_drop_slot = None;
            dirty = true;
        }
        let mut events = Vec::new();
        let mut interval = 1.0 / 43.0;
        let now = Instant::now();
        let elapsed = now.saturating_duration_since(self.last_tick);
        self.last_tick = now;

        if let Some(player) = &self.player {
            if self.drag != Some(Slider::Progress) && self.loaded {
                let position = player.position_seconds();
                if (position - self.position).abs() > 0.0005 {
                    self.position = position;
                    dirty = true;
                }
            }
            interval = player.spectrum_interval_seconds();
            while let Some(event) = player.try_event() {
                events.push(event);
            }
            // The decoder emits a packet's columns in a burst. Queue them and
            // release one column per hop so the waterfall scrolls continuously
            // instead of jumping several pixels at a time.
            while let Some(column) = player.try_spectrum() {
                if self.spectrum_pending.len() >= SPECTRUM_COLUMNS {
                    self.spectrum_pending.pop_front();
                }
                self.spectrum_pending.push_back(column);
            }
        }

        let mut columns = 0usize;
        if self.is_playing() {
            self.spectrum_accum += elapsed.as_secs_f64().min(0.25);
            while self.spectrum_accum >= interval {
                let Some(column) = self.spectrum_pending.pop_front() else {
                    self.spectrum_accum = 0.0;
                    break;
                };
                if self.spectrum_history.len() >= SPECTRUM_COLUMNS {
                    self.spectrum_history.pop_front();
                }
                self.spectrum_history.push_back(column);
                self.spectrum_accum -= interval;
                columns += 1;
            }
        } else {
            self.spectrum_pending.clear();
            self.spectrum_accum = 0.0;
        }

        if columns > 0 {
            if let Some(old) = self.spectrum_image.take() {
                cx.drop_image(old, None);
            }
            self.spectrum_image = Some(shell::spectrum_bitmap(&self.spectrum_history));
            dirty = true;
        }

        for event in events {
            match event {
                Event::Ended => {
                    let next = self
                        .current
                        .map(|index| index + 1)
                        .filter(|index| *index < self.tracks.len());
                    match next {
                        Some(index) => self.play_index(index, 0.0, cx),
                        None => {
                            self.position = self.duration();
                            self.paused = true;
                            self.loaded = false;
                            self.state_dirty = true;
                        }
                    }
                    dirty = true;
                }
                Event::Error(message) => {
                    log::warn!("playback error: {message}");
                    self.audio_error = Some(message);
                    self.paused = true;
                    self.loaded = false;
                    dirty = true;
                }
            }
        }

        self.ticks = self.ticks.wrapping_add(1);
        if self.settings_dirty {
            self.settings_dirty = false;
            self.persist_settings();
        }
        if self.state_dirty && self.ticks.is_multiple_of(120) {
            self.state_dirty = false;
            self.persist_state();
        }
        if dirty {
            cx.notify();
        }
    }
}

impl Drop for SkaldApp {
    fn drop(&mut self) {
        self.persist_settings();
        self.persist_state();
    }
}

impl Render for SkaldApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.start_ticker(cx);
        let palette = self.palette();

        let sidebar = self.render_sidebar(cx);
        let body = div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(self.render_main(cx));
        // The empty-library card sits under the tabs, so the tab strip of an
        // empty playlist stays clickable.
        let body: AnyElement = if self.tracks.is_empty() && self.loading == 0 {
            body.child(self.render_add_overlay(cx)).into_any_element()
        } else {
            body.into_any_element()
        };
        let main: AnyElement = div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .child(self.render_playlist_tabs(cx))
            .child(body)
            .into_any_element();

        let mut root = div()
            .relative()
            .size_full()
            .font_family(FONT_FAMILY)
            .track_focus(&self.focus)
            .child(shell::backdrop(self.background.clone(), palette))
            .child(shell::stage(sidebar, main))
            .capture_any_mouse_down(cx.listener(|this, _: &gpui::MouseDownEvent, _, cx| {
                this.commit_slider_edit(cx);
                if this.slider_focus.take().is_some() {
                    cx.notify();
                }
            }))
            .on_mouse_move(
                cx.listener(|this, event: &gpui::MouseMoveEvent, window, cx| {
                    this.drag_slider_to(event.position.x, window, cx);
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.end_slider_drag(cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.end_slider_drag(cx)),
            )
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                if this.rename.is_some() {
                    this.handle_rename_key(event, cx);
                } else if this.editor.is_some() {
                    this.handle_editor_key(event, cx);
                } else {
                    this.handle_slider_key(event, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &AddFolder, _, cx| {
                if !this.shortcuts_blocked() {
                    this.add_folder(cx)
                }
            }))
            .on_action(cx.listener(|this, _: &AddFiles, _, cx| {
                if !this.shortcuts_blocked() {
                    this.add_files(cx)
                }
            }))
            .on_action(cx.listener(|this, _: &ExportPlaylist, _, cx| {
                if !this.shortcuts_blocked() {
                    this.export_playlist(cx)
                }
            }))
            .on_action(cx.listener(|this, _: &CopyPlaylistFiles, _, cx| {
                if !this.shortcuts_blocked() {
                    this.copy_playlist_files(cx)
                }
            }))
            .on_action(cx.listener(|this, _: &ToggleEqualizer, _, cx| {
                if !this.shortcuts_blocked() {
                    this.toggle_overlay(Overlay::Equalizer, cx)
                }
            }))
            .on_action(cx.listener(|this, _: &About, _, cx| {
                if !this.shortcuts_blocked() {
                    this.toggle_overlay(Overlay::About, cx)
                }
            }))
            .on_action(cx.listener(|this, _: &CloseOverlay, _, cx| this.close_overlay(cx)))
            .on_action(cx.listener(|this, _: &PlayPause, _, cx| {
                if !this.shortcuts_blocked() {
                    this.toggle_playback(cx)
                }
            }))
            .on_action(cx.listener(|this, _: &PlaySelected, _, cx| {
                if !this.shortcuts_blocked() {
                    this.play_selected(cx)
                }
            }))
            .on_action(cx.listener(|this, _: &RemoveSelected, _, cx| {
                if !this.shortcuts_blocked() {
                    this.remove_selected(cx)
                }
            }))
            .on_action(cx.listener(|this, _: &SelectAll, _, cx| {
                if !this.shortcuts_blocked() {
                    this.select_all(cx)
                }
            }))
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| {
                if !this.shortcuts_blocked() {
                    this.select_relative(-1, cx)
                }
            }))
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| {
                if !this.shortcuts_blocked() {
                    this.select_relative(1, cx)
                }
            }))
            .on_action(cx.listener(|this, _: &MoveSelectedUp, _, cx| {
                if !this.shortcuts_blocked() {
                    this.move_selected(-1, cx)
                }
            }))
            .on_action(cx.listener(|this, _: &MoveSelectedDown, _, cx| {
                if !this.shortcuts_blocked() {
                    this.move_selected(1, cx)
                }
            }))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                this.import_paths(paths.paths().to_vec(), cx);
            }))
            .on_action(|_: &crate::actions::Quit, _, cx| cx.quit());

        if let Some(overlay) = self.overlay {
            root = root.child(match overlay {
                Overlay::Equalizer => self.render_eq_overlay(cx),
                Overlay::About => self.render_about_overlay(cx),
            });
        }
        if let Some(menu) = self.render_row_menu(cx) {
            root = root.child(menu);
        }
        if let Some(menu) = self.render_tab_menu(cx) {
            root = root.child(menu);
        }
        if self.editor.is_some() {
            root = root.child(self.render_metadata_overlay(cx));
        }
        if self.rename.is_some() {
            root = root.child(self.render_rename_overlay(cx));
        }

        root.child(self.render_titlebar(cx))
    }
}

/// Applies one step of a playlist move to `order`, where `order[step]` holds
/// the row currently shown at `step` and `selected` holds those rows. Every
/// selected row swaps with the available row above (negative delta) or below
/// (positive delta), so a block keeps its internal order and the selection
/// stays together.
fn move_selected_order(order: &mut [usize], selected: &HashSet<usize>, delta: i32) {
    let count = order.len();
    if delta < 0 {
        for step in 1..count {
            let above = order[step - 1];
            let moving = order[step];
            if selected.contains(&moving) && !selected.contains(&above) {
                order.swap(step - 1, step);
            }
        }
    } else {
        for step in (0..count - 1).rev() {
            let below = order[step + 1];
            let moving = order[step];
            if selected.contains(&moving) && !selected.contains(&below) {
                order.swap(step, step + 1);
            }
        }
    }
}

/// Rebuilds `order` with every row in `moving` moved together to `slot`,
/// keeping the moving rows' own order and the order of the rows around them.
/// `slot` counts rows in the current playlist: zero is the top, `order.len()`
/// the end.
fn reorder_order(order: &[usize], moving: &HashSet<usize>, slot: usize) -> Vec<usize> {
    let mut kept: Vec<usize> = order
        .iter()
        .copied()
        .filter(|row| !moving.contains(row))
        .collect();
    let at = order
        .iter()
        .take(slot.min(order.len()))
        .filter(|row| !moving.contains(*row))
        .count();
    let moved = order.iter().copied().filter(|row| moving.contains(row));
    kept.splice(at..at, moved);
    kept
}

/// The step where the moved block starts in `new_order`, so the list can be
/// scrolled to reveal it after a drop.
fn first_moved(new_order: &[usize], moving: &HashSet<usize>) -> usize {
    new_order
        .iter()
        .position(|row| moving.contains(row))
        .unwrap_or(0)
}

/// The name a new tab gets: the first unused `Playlist N`, counting from one.
fn next_playlist_name(existing: &[String]) -> String {
    let mut number = 1;
    loop {
        let name = format!("Playlist {number}");
        if !existing.iter().any(|taken| *taken == name) {
            return name;
        }
        number += 1;
    }
}

/// Tab order as a result of moving the tab at `from` to `slot`, where `slot`
/// counts tabs in the current order: zero is before the first tab and `count`
/// the end. `order[step]` is the old index of the tab that ends up at `step`.
fn reorder_playlists(count: usize, from: usize, slot: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (0..count).collect();
    if from >= count {
        return order;
    }
    let moved = order.remove(from);
    let at = if slot > from { slot - 1 } else { slot };
    order.insert(at.min(order.len()), moved);
    order
}

fn path_key(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Turns cover bytes into a texture for the editor's preview.
fn cover_preview(bytes: &[u8]) -> Option<Arc<RenderImage>> {
    let image = image::load_from_memory(bytes).ok()?.into_rgba8();
    Some(shell::render_image(image))
}

/// A native message dialog describing how an export went.
fn notice_dialog(
    level: rfd::MessageLevel,
    title: &'static str,
    description: String,
) -> rfd::AsyncMessageDialog {
    rfd::AsyncMessageDialog::new()
        .set_level(level)
        .set_title(title)
        .set_description(description)
}

/// Reports an outcome that never started, such as an empty playlist. The
/// dialog is awaited on a detached task so the UI thread never blocks on it.
fn show_notice(
    level: rfd::MessageLevel,
    title: &'static str,
    description: String,
    cx: &mut Context<SkaldApp>,
) {
    let dialog = notice_dialog(level, title, description);
    cx.spawn(async move |_, _| {
        dialog.show().await;
    })
    .detach();
}

#[cfg(test)]
mod tests {
    //! Tests for the pure playlist-row and tab-order helpers.
    //!
    //! The CH-25 playlist collection lives in `SkaldApp` (`playlists`, `active`)
    //! and its add/close/rename/activate/import operations plus
    //! `shortcuts_blocked` need a GPUI `Context` or `Window`, so the headless
    //! tests below cover the pure helpers those methods use:
    //! `reorder_playlists` and `next_playlist_name`. The persisted collection's
    //! invariants are covered through `PlayerState` in `src/settings/mod.rs`
    //! and `src/repo_tests.rs`; per-playlist track isolation and import
    //! de-duplication await a pure model surface.

    use super::*;

    fn selection(values: &[usize]) -> HashSet<usize> {
        values.iter().copied().collect()
    }

    /// The playlist as a result of moving the selection one step.
    fn run(delta: i32, selected: &[usize], count: usize) -> Vec<usize> {
        let mut order: Vec<usize> = (0..count).collect();
        move_selected_order(&mut order, &selection(selected), delta);
        order
    }

    #[test]
    fn a_single_row_moves_one_step() {
        assert_eq!(run(-1, &[3], 6), vec![0, 1, 3, 2, 4, 5]);
        assert_eq!(run(1, &[1], 5), vec![0, 2, 1, 3, 4]);
    }

    #[test]
    fn a_selected_block_keeps_its_order() {
        assert_eq!(run(-1, &[3, 4], 6), vec![0, 1, 3, 4, 2, 5]);
        assert_eq!(run(1, &[1, 2], 5), vec![0, 3, 1, 2, 4]);
    }

    #[test]
    fn non_adjacent_rows_each_take_one_step() {
        assert_eq!(run(-1, &[1, 5], 6), vec![1, 0, 2, 3, 5, 4]);
    }

    #[test]
    fn rows_without_room_to_move_stay_put() {
        assert_eq!(run(-1, &[0, 2], 4), vec![0, 2, 1, 3]);
        assert_eq!(run(1, &[4], 5), vec![0, 1, 2, 3, 4]);
        assert_eq!(run(-1, &[0], 3), vec![0, 1, 2]);
    }

    /// The playlist as a result of dropping the selection on `slot`.
    fn drop_at(slot: usize, selected: &[usize], count: usize) -> Vec<usize> {
        let order: Vec<usize> = (0..count).collect();
        reorder_order(&order, &selection(selected), slot)
    }

    #[test]
    fn a_dropped_row_lands_at_the_slot() {
        assert_eq!(drop_at(0, &[3], 6), vec![3, 0, 1, 2, 4, 5]);
        assert_eq!(drop_at(2, &[4], 6), vec![0, 1, 4, 2, 3, 5]);
        assert_eq!(drop_at(6, &[0], 6), vec![1, 2, 3, 4, 5, 0]);
    }

    #[test]
    fn a_dropped_block_keeps_its_order() {
        assert_eq!(drop_at(0, &[2, 3], 5), vec![2, 3, 0, 1, 4]);
        assert_eq!(drop_at(5, &[1, 2], 5), vec![0, 3, 4, 1, 2]);
    }

    #[test]
    fn a_slot_past_the_end_clamps_to_the_end() {
        assert_eq!(drop_at(99, &[1], 4), vec![0, 2, 3, 1]);
    }

    #[test]
    fn dropping_a_block_back_in_place_changes_nothing() {
        assert_eq!(drop_at(1, &[1, 2], 5), vec![0, 1, 2, 3, 4]);
        assert_eq!(drop_at(0, &[0], 3), vec![0, 1, 2]);
    }

    #[test]
    fn the_reveal_targets_the_first_moved_row() {
        let order = drop_at(0, &[3], 6);
        assert_eq!(first_moved(&order, &selection(&[3])), 0);
        let order = drop_at(2, &[4], 6);
        assert_eq!(first_moved(&order, &selection(&[4])), 2);
        let order = drop_at(6, &[0], 6);
        assert_eq!(first_moved(&order, &selection(&[0])), 5);
    }

    #[test]
    fn new_playlists_get_the_first_free_name() {
        assert_eq!(next_playlist_name(&[]), "Playlist 1");
        assert_eq!(next_playlist_name(&["Default".to_string()]), "Playlist 1");
        assert_eq!(
            next_playlist_name(&["Playlist 1".to_string(), "Playlist 3".to_string()]),
            "Playlist 2"
        );
    }

    #[test]
    fn a_new_playlist_name_is_never_empty_or_already_taken() {
        let existing = vec!["Default".to_string(), "Playlist 1".to_string()];
        let name = next_playlist_name(&existing);
        assert!(!name.trim().is_empty());
        assert!(!existing.iter().any(|taken| *taken == name));
        assert_eq!(name, "Playlist 2");
    }

    /// The tab order as a result of moving the tab at `from` to `slot`.
    fn moved_tab(from: usize, slot: usize, count: usize) -> Vec<usize> {
        reorder_playlists(count, from, slot)
    }

    #[test]
    fn a_moved_tab_lands_at_the_slot_it_was_dropped_on() {
        assert_eq!(moved_tab(3, 0, 6), vec![3, 0, 1, 2, 4, 5]);
        assert_eq!(moved_tab(0, 6, 6), vec![1, 2, 3, 4, 5, 0]);
        assert_eq!(moved_tab(1, 3, 4), vec![0, 2, 1, 3]);
    }

    #[test]
    fn a_tab_dropped_beside_itself_stays_put() {
        assert_eq!(moved_tab(1, 1, 4), vec![0, 1, 2, 3]);
        assert_eq!(moved_tab(1, 2, 4), vec![0, 1, 2, 3]);
        assert_eq!(moved_tab(0, 0, 3), vec![0, 1, 2]);
    }

    #[test]
    fn a_moved_tab_reorders_three_tabs_in_both_directions() {
        // Three tabs A, B, C: moving C to the front gives C, A, B; moving A to
        // the end gives B, C, A.
        assert_eq!(moved_tab(2, 0, 3), vec![2, 0, 1]);
        assert_eq!(moved_tab(0, 3, 3), vec![1, 2, 0]);
    }

    #[test]
    fn a_tab_destination_past_the_end_clamps_to_the_last_slot() {
        assert_eq!(moved_tab(0, 99, 3), vec![1, 2, 0]);
        assert_eq!(moved_tab(1, 99, 3), vec![0, 2, 1]);
    }

    #[test]
    fn an_out_of_range_tab_move_is_ignored() {
        assert_eq!(moved_tab(3, 0, 3), vec![0, 1, 2]);
        assert_eq!(moved_tab(99, 1, 3), vec![0, 1, 2]);
    }
}
