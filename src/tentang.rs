//! Pop up "Tentang" yang muncul saat aplikasi dibuka, dengan status update dan tautan dukungan.
use stik_remap::{bahasa::tl, tr};
use crate::{BIRU, HIJAU, MERAH};
use eframe::egui::{self, Align, Color32, ColorImage, Layout, RichText, TextureHandle, Vec2};
use stik_remap::pembaruan::{Keadaan, Pembaruan, VERSI};

pub const IKON: &[u8] = include_bytes!("../assets/icon.png");
const LOGO: &[u8] = include_bytes!("../assets/sandymind-logo-white.png");
const QRIS: &[u8] = include_bytes!("../assets/qris.jpg");

/// Gambar diperkecil lebih dulu ke ukuran tampilnya supaya tetap tajam.
fn muat(ctx: &egui::Context, nama: &str, isi: &[u8], lebar: f32) -> Option<TextureHandle> {
    let g = image::load_from_memory(isi).ok()?;
    let l = ((lebar * ctx.pixels_per_point()).round() as u32).min(g.width());
    let g = g.resize(l, u32::MAX, image::imageops::FilterType::Lanczos3).to_rgba8();
    Some(ctx.load_texture(nama, ColorImage::from_rgba_unmultiplied([g.width() as usize, g.height() as usize], &g), egui::TextureOptions::LINEAR))
}

fn gambar(ui: &mut egui::Ui, t: &Option<TextureHandle>, lebar: f32, warna: Color32) {
    if let Some(t) = t { let u = t.resolution_vec2(); ui.add(egui::Image::new((t.id(), Vec2::new(lebar, lebar * u.y / u.x))).tint(warna)); }
}

pub struct Tentang { pub buka: bool, qris: bool, lisensi: bool, logo: Option<TextureHandle>, ikon: Option<TextureHandle>, gambar_qris: Option<TextureHandle> }

impl Tentang {
    pub fn baru(ctx: &egui::Context) -> Self { Tentang { buka: true, qris: false, lisensi: false, logo: muat(ctx, "logo", LOGO, 200.0), ikon: muat(ctx, "ikon", IKON, 30.0), gambar_qris: None } }

    pub fn tampil(&mut self, ctx: &egui::Context, p: &Pembaruan) {
        if !self.buka { return; }
        let r = egui::Modal::new(egui::Id::unique("tentang")).show(ctx, |ui| {
            ui.set_width(364.0);
            ui.vertical_centered(|ui| {
                ui.add_space(12.0);
                gambar(ui, &self.logo, 200.0, ui.visuals().strong_text_color());
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.add_space((ui.available_width() - 142.0) / 2.0);
                    gambar(ui, &self.ikon, 30.0, Color32::WHITE);
                    ui.label(RichText::new("StikRemap").size(20.0).strong());
                });
                ui.weak(tr!("Version {VERSI}", "Versi {VERSI}"));
                pembaruan(ui, p);
                ui.add_space(6.0);
                ui.label(tl("Move a broken controller button to another one, turn non-Xbox controllers into Xbox ones (XInput), and test buttons and stick drift.", "Memindahkan tombol stik yang rusak ke tombol lain, mengubah stik non-Xbox menjadi stik Xbox (XInput), dan menguji tombol serta drift analog."));
                ui.add_space(8.0);
                if tombol(ui, tl("Sandy Mind Website   sandymind.my.id", "Website Sandy Mind   sandymind.my.id"), None) { ui.ctx().open_url(egui::OpenUrl::new_tab("http://sandymind.my.id/")); }
                if tombol(ui, tl("Support via Saweria", "Dukung via Saweria"), Some((Color32::from_rgb(250, 174, 43), Color32::from_rgb(29, 35, 48)))) { ui.ctx().open_url(egui::OpenUrl::new_tab("https://saweria.co/sandymind")); }
                if tombol(ui, tl("Support via QRIS", "Dukung via QRIS"), Some((Color32::from_rgb(232, 35, 47), Color32::WHITE))) { self.qris = true; }
                ui.add_space(6.0);
                ui.weak(tl("© 2026 Sandy Mind · Made in Palu", "© 2026 Sandy Mind · Dibuat di Palu"));
                if ui.link(tl("Driver licenses", "Lisensi driver")).clicked() { self.lisensi = true; }
                ui.add_space(4.0);
                ui.button(tl("Close", "Tutup")).clicked()
            }).inner
        });
        if !self.qris && !self.lisensi && (r.inner || r.should_close()) { self.buka = false; }
        if self.qris { self.tampil_qris(ctx); }
        if self.lisensi { self.tampil_lisensi(ctx); }
    }

    fn tampil_lisensi(&mut self, ctx: &egui::Context) {
        let r = egui::Modal::new(egui::Id::unique("lisensi")).show(ctx, |ui| {
            ui.set_width(560.0);
            ui.label(tl("StikRemap includes the original installers of these drivers by Nefarius Software Solutions e.U.", "StikRemap menyertakan pemasang asli kedua driver ini, buatan Nefarius Software Solutions e.U."));
            egui::ScrollArea::vertical().max_height((ctx.content_rect().height() - 180.0).clamp(150.0, 480.0)).show(ui, |ui| for (n, t) in stik_remap::driver::LISENSI { ui.strong(n); ui.label(RichText::new(t).size(11.0)); ui.separator(); });
            ui.button(tl("Back", "Kembali")).clicked()
        });
        if r.inner || r.should_close() { self.lisensi = false; }
    }

    fn tampil_qris(&mut self, ctx: &egui::Context) {
        let tinggi = (ctx.content_rect().height() - 130.0).clamp(200.0, 560.0);
        let lebar = tinggi * 909.0 / 1280.0;
        if self.gambar_qris.is_none() { self.gambar_qris = muat(ctx, "qris", QRIS, 400.0); }
        let r = egui::Modal::new(egui::Id::unique("qris")).show(ctx, |ui| {
            ui.set_width(lebar.max(300.0));
            ui.vertical_centered(|ui| {
                gambar(ui, &self.gambar_qris, lebar, Color32::WHITE);
                ui.weak(tl("Scan with any Indonesian e-wallet or banking app. Thank you!", "Scan pakai e-wallet atau m-banking apa saja. Terima kasih!"));
                ui.button(tl("Back", "Kembali")).clicked()
            }).inner
        });
        if r.inner || r.should_close() { self.qris = false; }
    }
}

fn tombol(ui: &mut egui::Ui, teks: &str, warna: Option<(Color32, Color32)>) -> bool {
    let mut t = RichText::new(teks).size(14.0).strong();
    if let Some((_, w)) = warna { t = t.color(w); }
    let mut b = egui::Button::new(t).min_size(Vec2::new(ui.available_width(), 38.0)).corner_radius(10);
    if let Some((l, _)) = warna { b = b.fill(l); }
    ui.add(b).clicked()
}

pub fn pembaruan(ui: &mut egui::Ui, p: &Pembaruan) {
    match p.keadaan() {
        Keadaan::Mengecek => { ui.weak(tl("Checking for updates...", "Mengecek update...")); }
        k @ (Keadaan::Terbaru | Keadaan::GagalCek) => {
            let (t, w) = if k == Keadaan::Terbaru { (tl("You have the latest version", "Anda memakai versi terbaru"), HIJAU) } else { (tl("Couldn't check for updates. Check your internet connection.", "Tidak bisa mengecek update. Periksa internet."), MERAH) };
            ui.colored_label(w, t);
            if ui.link(tl("Check again", "Cek lagi")).clicked() { p.cek(); }
        }
        Keadaan::Tersedia(r) => {
            ui.colored_label(BIRU, tr!("Version {} is available", "Versi {} sudah tersedia", r.versi));
            if ui.add(egui::Button::new(RichText::new(tl("Update now", "Update sekarang")).color(Color32::WHITE)).fill(BIRU)).clicked() { p.pasang(); }
            ui.hyperlink_to(tl("See what's new", "Lihat perubahannya"), r.halaman);
        }
        Keadaan::Mengunduh(n) => { ui.label(tr!("Downloading update... {n}%", "Mengunduh update... {n}%")); ui.add(egui::ProgressBar::new(n as f32 / 100.0).desired_width(260.0)); }
        Keadaan::Memasang | Keadaan::SiapUlang => { ui.label(tl("Installing. StikRemap will open again by itself...", "Memasang. StikRemap akan terbuka lagi sendiri...")); }
        Keadaan::GagalPasang(r, e) => {
            ui.colored_label(MERAH, e);
            ui.with_layout(Layout::top_down(Align::Center), |ui| { if ui.button(tl("Try again", "Coba lagi")).clicked() { p.pasang(); } ui.hyperlink_to(tl("Download in browser", "Unduh lewat browser"), r.halaman); });
        }
    }
}
