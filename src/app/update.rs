use std::time::Duration;

use eframe::egui;

use crate::app::{ui, MacDirViewsApp};

const REPAINT_INTERVAL: Duration = Duration::from_millis(100);

impl MacDirViewsApp {
    /// Al primo frame: capienza del volume di sistema e volumi disponibili.
    fn init_disk_once(&mut self) {
        if self.disk_target.as_os_str().is_empty() {
            self.refresh_disk_usage(crate::system::protection::system_root_path());
        }
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input(|input| input.raw.dropped_files.first().and_then(|file| file.path.clone()));
        if let Some(path) = dropped {
            self.path_input = path.display().to_string();
            self.start_scan_from_input();
        }
    }
}

impl eframe::App for MacDirViewsApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.repaint_ctx.is_none() {
            self.repaint_ctx = Some(ctx.clone());
        }
        self.init_disk_once();
        self.init_archive_once();
        self.handle_dropped_files(ctx);
        self.collect_scan_outcome();
        if self.is_scanning() {
            self.refresh();
            self.update_scanning_status();
            ctx.request_repaint_after(REPAINT_INTERVAL);
        }

        self.collect_sync_report();
        self.collect_disk_result();
        self.collect_delete_result();
        self.collect_junk_results();
        self.collect_duplicates_results();
        self.collect_archive_results();
        if self.is_deleting() || self.junk.is_busy() || self.duplicates.is_busy() || self.is_archive_busy() {
            ctx.request_repaint_after(REPAINT_INTERVAL);
        }

        egui::TopBottomPanel::top("top_bar").show(ctx, |ui| ui::top_bar::show(ui, self));
        if self.scan_root.is_some() {
            egui::TopBottomPanel::top("nav_bar").show(ctx, |ui| ui::nav_bar::show(ui, self));
        }
        egui::TopBottomPanel::bottom("status_bar").show(ctx, |ui| ui::show_status_bar(ui, self));
        if self.scan_root.is_some() {
            egui::SidePanel::right("side_panel")
                .default_width(280.0)
                .width_range(220.0..=480.0)
                .show(ctx, |ui| ui::side_panel::show(ui, self));
        }
        egui::CentralPanel::default().show(ctx, |ui| ui::central::show(ui, self));
        ui::delete_dialog::show(ctx, self);
        ui::fda_guide::show(ctx, self);
        ui::junk_dialog::show(ctx, self);
        ui::duplicates_dialog::show(ctx, self);
        ui::compare_dialog::show(ctx, self);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.stop_live_sync();
        self.junk.cancel_flag.store(true, std::sync::atomic::Ordering::Release);
        self.duplicates.cancel_flag.store(true, std::sync::atomic::Ordering::Release);
        self.cancel_flag.store(true, std::sync::atomic::Ordering::Release);
    }
}

