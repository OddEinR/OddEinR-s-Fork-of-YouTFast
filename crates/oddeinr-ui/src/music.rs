//! The YouTube / YouTube Music workspace. Music keeps its own query and
//! results, and plays through the application's libmpv player, audio only.

use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};

use egui::{CornerRadius, Label, Sense};
use oddeinr_app::{Action, State};
use oddeinr_core::model::{Video, View};
use oddeinr_i18n::{Locale, gettext};
use oddeinr_youtube::music::{Answer, Song, spawn_search};

#[derive(Default)]
struct Music {
    on: bool,
    query: String,
    pending: Option<Receiver<Answer>>,
    answer: Option<Answer>,
    /// Music switched audio-only on, so leaving switches it off again.
    forced_audio: bool,
}

fn shared(ctx: &egui::Context) -> Arc<Mutex<Music>> {
    ctx.data_mut(|data| {
        data.get_temp_mut_or_insert_with(egui::Id::unique("oddeinr-music"), || {
            Arc::new(Mutex::new(Music::default()))
        })
        .clone()
    })
}

/// Runs `change` on the Music state. A poisoned lock is still usable here.
fn with<T>(ctx: &egui::Context, change: impl FnOnce(&mut Music) -> T) -> T {
    let music = shared(ctx);
    let mut music = music
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    change(&mut music)
}

pub(super) fn active(ctx: &egui::Context) -> bool {
    with(ctx, |music| music.on)
}

pub(super) fn query(ctx: &egui::Context) -> String {
    with(ctx, |music| music.query.clone())
}

pub(super) fn set_query(ctx: &egui::Context, query: String) {
    with(ctx, |music| music.query = query);
}

/// Searches Music for the current query.
pub(super) fn submit(ctx: &egui::Context) {
    with(ctx, |music| {
        let query = music.query.trim().to_owned();
        if !query.is_empty() {
            let repaint = ctx.clone();
            music.answer = None;
            music.pending = Some(spawn_search(query, move || repaint.request_repaint()));
        }
    });
}

fn leave(ctx: &egui::Context, state: &State, actions: &mut Vec<Action>) {
    let forced = with(ctx, |music| {
        music.on = false;
        std::mem::take(&mut music.forced_audio)
    });
    if forced && state.audio_only {
        actions.push(Action::ToggleAudioOnly);
    }
}

/// Going to a YouTube page by any other route (shortcut, palette, mini
/// player) leaves Music.
pub(super) fn leave_on_navigation(ctx: &egui::Context, state: &State, actions: &mut Vec<Action>) {
    let leaving = actions.iter().any(|action| {
        matches!(
            action,
            Action::Navigate(_)
                | Action::Back
                | Action::Forward
                | Action::ReturnToWatch
                | Action::Search(_)
        )
    });
    if leaving && active(ctx) {
        leave(ctx, state, actions);
    }
}

/// The menu under the brand mark.
pub(super) fn menu(response: &egui::Response, state: &State, actions: &mut Vec<Action>) {
    egui::Popup::menu(response).show(|ui| {
        ui.set_min_width(180.0);
        let on = active(ui.ctx());
        if ui.selectable_label(!on, "YouTube").clicked() {
            leave(ui.ctx(), state, actions);
            actions.push(Action::Navigate(View::Home));
        }
        if ui.selectable_label(on, "YouTube Music").clicked() {
            with(ui.ctx(), |music| music.on = true);
        }
    });
}

pub(super) fn show(ui: &mut egui::Ui, state: &mut State, actions: &mut Vec<Action>) {
    let locale: Locale = state.settings.language;
    let ctx = ui.ctx().clone();
    let shared = shared(&ctx);
    let mut music = shared
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(answer) = music.pending.as_ref().and_then(|p| p.try_recv().ok()) {
        music.answer = Some(answer);
        music.pending = None;
    }
    let mut chosen = None;
    egui::CentralPanel::default().show(ui, |ui| {
        ui.heading("YouTube Music");
        ui.add_space(8.0);
        if music.pending.is_some() {
            ui.label(gettext(locale, "Searching…").as_ref());
            return;
        }
        match &music.answer {
            Some(Err(())) => {
                ui.label(gettext(locale, "Could not reach YouTube Music.").as_ref());
            }
            Some(Ok(songs)) if songs.is_empty() => {
                ui.label(gettext(locale, "No songs found.").as_ref());
            }
            Some(Ok(songs)) => {
                egui::ScrollArea::vertical()
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        for (index, song) in songs.iter().enumerate() {
                            if row(ui, song) {
                                chosen = Some(songs[index..].to_vec());
                            }
                        }
                    });
            }
            None => {}
        }
    });
    let Some(songs) = chosen else {
        return;
    };
    if !state.audio_only {
        music.forced_audio = true;
        actions.push(Action::ToggleAudioOnly);
    }
    let mut videos = songs.iter().map(video);
    if let Some(first) = videos.next() {
        actions.push(Action::Open(first));
        // The rest of the results play next.
        state.queue = videos.collect();
        state.refresh_autoplay();
    }
}

fn video(song: &Song) -> Video {
    let mut video = Video::from_id(song.video_id.clone());
    video.title = song.title.clone();
    video.channel = song.detail.split(" • ").next().map(str::to_owned);
    video.duration = song.detail.rsplit(" • ").next().and_then(seconds);
    video
}

/// `3:33` or `1:02:03` as seconds.
fn seconds(clock: &str) -> Option<f64> {
    if !clock.contains(':') {
        return None;
    }
    clock.split(':').try_fold(0.0, |total, part| {
        part.parse::<u32>()
            .ok()
            .map(|n| total * 60.0 + f64::from(n))
    })
}

/// One result; true when clicked.
fn row(ui: &mut egui::Ui, song: &Song) -> bool {
    let background = ui.painter().add(egui::Shape::Noop);
    let inner = ui.horizontal(|ui| {
        ui.set_min_width(ui.available_width());
        let size = egui::vec2(48.0, 48.0);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        if let Some(url) = &song.thumbnail
            && ui.is_rect_visible(rect)
        {
            oddeinr_app::images::remote(ui, url)
                .corner_radius(CornerRadius::ZERO)
                .paint_at(ui, rect);
        }
        ui.vertical(|ui| {
            ui.add(Label::new(egui::RichText::new(&song.title).strong()).selectable(false));
            ui.add(Label::new(egui::RichText::new(&song.detail).weak()).selectable(false));
        });
    });
    let response = inner.response.interact(Sense::click());
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        ui.painter().set(
            background,
            egui::Shape::rect_filled(
                response.rect,
                CornerRadius::ZERO,
                ui.visuals().widgets.hovered.weak_bg_fill,
            ),
        );
    }
    response.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_text_becomes_seconds() {
        assert_eq!(seconds("3:33"), Some(213.0));
        assert_eq!(seconds("1:02:03"), Some(3723.0));
        assert_eq!(seconds("Album"), None);
    }
}
