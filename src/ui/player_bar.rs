//! Player bar (T1.17): ⏮ ⏯ ⏭ transport + mute/volume + five-state indicator.

use crate::app::MyRadioApp;
use crate::audio::{Command, PlayerState};
use egui::Ui;

pub fn draw(app: &mut MyRadioApp, ui: &mut Ui) {
    ui.horizontal(|ui| {
        // --- transport (FR-02) ---
        if ui
            .add(egui::Button::new("⏮").min_size(egui::vec2(36.0, 28.0)))
            .clicked()
        {
            app.engine.send(Command::Prev);
        }
        let play_icon = match &app.state {
            PlayerState::Playing | PlayerState::Buffering | PlayerState::Reconnecting { .. } => "⏸",
            _ => "▶",
        };
        if ui
            .add(egui::Button::new(play_icon).min_size(egui::vec2(44.0, 28.0)))
            .clicked()
        {
            app.toggle_play();
        }
        if ui
            .add(egui::Button::new("⏭").min_size(egui::vec2(36.0, 28.0)))
            .clicked()
        {
            app.engine.send(Command::Next);
        }

        ui.separator();

        // --- state indicator (SPEC §6.4) + now playing (FR-06) ---
        let ctx = ui.ctx().clone();
        app.draw_now_playing(ui, &ctx);

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // --- volume (FR-03) ---
            let mut vol = app.volume as f32;
            if ui
                .add(egui::Slider::new(&mut vol, 0.0..=100.0).text("音量"))
                .changed()
            {
                let new_vol = vol.round() as u8;
                app.set_volume(new_vol);
                if app.muted && new_vol > 0 {
                    app.set_muted(false); // dragging the slider unmutes
                }
            }
            let mute_icon = if app.muted { "🔇" } else { "🔊" };
            if ui.small_button(mute_icon).clicked() {
                app.set_muted(!app.muted);
            }
        });
    });
}