//! The YouTube / YouTube Music workspace switch.

use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};

use oddeinr_i18n::{Locale, gettext};
use oddeinr_youtube::music::{Answer, Song, spawn_search};

use super::{Action, View};

fn id() -> egui::Id {
    egui::Id::unique("workspace-music")
}

/// Music stays open until the YouTube side navigates to another view.
pub(super) fn active(ctx: &egui::Context, view: View) -> bool {
    ctx.data(|data| data.get_temp::<Option<View>>(id()))
        .flatten()
        == Some(view)
}

/// The menu under the brand mark.
pub(super) fn menu(response: &egui::Response, view: View, actions: &mut Vec<Action>) {
    egui::Popup::menu(response).show(|ui| {
        ui.set_min_width(180.0);
        let music = active(ui.ctx(), view);
        if ui.selectable_label(!music, "YouTube").clicked() {
            ui.ctx()
                .data_mut(|data| data.insert_temp(id(), None::<View>));
            actions.push(Action::Navigate(View::Home));
        }
        if ui.selectable_label(music, "YouTube Music").clicked() {
            ui.ctx().data_mut(|data| data.insert_temp(id(), Some(view)));
        }
    });
}

/// The Music page's own search, separate from the YouTube search bar.
#[derive(Default)]
struct Search {
    query: String,
    pending: Option<Receiver<Answer>>,
    answer: Option<Answer>,
}

pub(super) fn show(ui: &mut egui::Ui, locale: Locale) {
    let id = egui::Id::unique("oddeinr-music-search");
    let search = ui.ctx().data_mut(|data| {
        data.get_temp_mut_or_insert_with(id, || Arc::new(Mutex::new(Search::default())))
            .clone()
    });
    let Ok(mut search) = search.lock() else {
        return;
    };
    if let Some(answer) = search
        .pending
        .as_ref()
        .and_then(|pending| pending.try_recv().ok())
    {
        search.answer = Some(answer);
        search.pending = None;
    }
    egui::CentralPanel::default().show(ui, |ui| {
        ui.heading("YouTube Music");
        let mut submit = false;
        ui.horizontal(|ui| {
            let hint = gettext(locale, "Search songs");
            let field = ui.add(
                egui::TextEdit::singleline(&mut search.query)
                    .hint_text(hint.as_ref())
                    .desired_width(420.0),
            );
            submit = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            submit |= ui.button(gettext(locale, "Search").as_ref()).clicked();
        });
        let query = search.query.trim().to_owned();
        if submit && !query.is_empty() {
            let ctx = ui.ctx().clone();
            search.answer = None;
            search.pending = Some(spawn_search(query, move || ctx.request_repaint()));
        }
        ui.add_space(8.0);
        if search.pending.is_some() {
            ui.label(gettext(locale, "Searching…").as_ref());
            return;
        }
        match &search.answer {
            Some(Err(())) => {
                ui.label(gettext(locale, "Could not reach YouTube Music.").as_ref());
            }
            Some(Ok(songs)) if songs.is_empty() => {
                ui.label(gettext(locale, "No songs found.").as_ref());
            }
            Some(Ok(songs)) => {
                egui::ScrollArea::vertical()
                    .auto_shrink(false)
                    .show(ui, |ui| songs.iter().for_each(|song| row(ui, song)));
            }
            None => {}
        }
    });
}

fn row(ui: &mut egui::Ui, song: &Song) {
    ui.horizontal(|ui| {
        let size = egui::vec2(48.0, 48.0);
        match &song.thumbnail {
            Some(url) => {
                ui.add(egui::Image::from_uri(url.clone()).fit_to_exact_size(size));
            }
            None => {
                ui.allocate_space(size);
            }
        }
        ui.vertical(|ui| {
            ui.strong(&song.title);
            ui.weak(&song.detail);
        });
    });
}
