//! Panel uji bergaya penguji gamepad: nilai tombol, analog, dan gambar stik.
use stik_remap::{bahasa::tl, tr};
use eframe::egui::{self, epaint::CubicBezierShape, pos2, vec2, Align2, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind, Ui, Vec2};
use stik_remap::{Stik, LT, RT, TOMBOL};

pub const HIJAU: Color32 = Color32::from_rgb(34, 160, 84);
pub const BIRU: Color32 = Color32::from_rgb(47, 111, 228);
const SEKTOR: usize = 48;

/// Jarak terjauh analog di tiap arah, untuk uji kebundaran.
#[derive(Clone)]
pub struct Kebundaran { kiri: [f32; SEKTOR], kanan: [f32; SEKTOR] }

impl Default for Kebundaran { fn default() -> Self { Kebundaran { kiri: [0.0; SEKTOR], kanan: [0.0; SEKTOR] } } }

fn satuan(v: i16) -> f32 { (v as f32 / 32767.0).max(-1.0) }

fn catat(sektor: &mut [f32; SEKTOR], x: i16, y: i16) {
    let v = vec2(satuan(x), satuan(y));
    let r = v.length();
    if r < 0.3 { return; }
    let i = (v.angle().rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU * SEKTOR as f32) as usize % SEKTOR;
    sektor[i] = sektor[i].max(r);
}

/// Rata-rata selisih dari lingkaran sempurna, setelah semua arah pernah dilewati.
fn galat(sektor: &[f32; SEKTOR]) -> Option<f32> {
    sektor.iter().all(|r| *r > 0.0).then(|| sektor.iter().map(|r| (r - 1.0).abs()).sum::<f32>() / SEKTOR as f32 * 100.0)
}

impl Kebundaran {
    pub fn catat(&mut self, s: &Stik) { catat(&mut self.kiri, s.lx, s.ly); catat(&mut self.kanan, s.rx, s.ry); }
}

fn nilai(s: &Stik, bit: u32) -> f32 {
    match bit { LT => s.lt as f32 / 255.0, RT => s.rt as f32 / 255.0, b => (s.bit() & b != 0) as u8 as f32 }
}

/// Kartu nilai. Garis kiri hijau berarti tombol pernah terbaca.
pub fn kartu(ui: &mut Ui, s: &Stik, pernah: Option<u32>) {
    egui::Grid::new("kartu").spacing(vec2(6.0, 6.0)).show(ui, |ui| {
        for (i, (nama, bit)) in TOMBOL.iter().enumerate() {
            let v = nilai(s, *bit);
            let (r, _) = ui.allocate_exact_size(vec2(56.0, 38.0), Sense::hover());
            let vis = ui.visuals();
            let ditekan = v > 0.05;
            let garis = if pernah.is_some_and(|p| p & bit != 0) { HIJAU } else { vis.widgets.inactive.bg_fill };
            let p = ui.painter();
            if ditekan { p.rect_filled(r, CornerRadius::same(4), BIRU); }
            p.rect_filled(Rect::from_min_size(r.min, vec2(4.0, r.height())), CornerRadius::same(1), garis);
            let (label, angka) = if ditekan { (Color32::WHITE, Color32::WHITE) } else { (vis.weak_text_color(), vis.strong_text_color()) };
            p.text(r.min + vec2(9.0, 3.0), Align2::LEFT_TOP, stik_remap::label(nama), FontId::proportional(11.0), label);
            p.text(r.min + vec2(9.0, 17.0), Align2::LEFT_TOP, format!("{v:.2}"), FontId::proportional(15.0), angka);
            if i % 6 == 5 { ui.end_row(); }
        }
    });
}

pub fn analog(ui: &mut Ui, s: &Stik, k: Option<&Kebundaran>) {
    ui.horizontal(|ui| {
        for (judul, x, y, sektor) in [(tl("Stick L", "Analog L"), s.lx, s.ly, k.map(|k| &k.kiri)), (tl("Stick R", "Analog R"), s.rx, s.ry, k.map(|k| &k.kanan))] {
            ui.vertical(|ui| {
                ui.set_width(74.0);
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.weak(judul);
                for (n, v) in [("X", x), ("Y", y)] { ui.weak(RichText::new(n).small()); ui.label(RichText::new(format!("{:.3}", satuan(v))).size(15.0)); }
                if let Some(sektor) = sektor { ui.label(galat(sektor).map_or(tl("Rotate fully", "Putar penuh").into(), |g| tr!("Error {g:.1}%", "Galat {g:.1}%"))); }
            });
            let (r, _) = ui.allocate_exact_size(Vec2::splat(112.0), Sense::hover());
            let (c, jari) = (r.center(), 50.0);
            let garis = Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color);
            let p = ui.painter();
            if let Some(sektor) = sektor {
                let titik = |i: usize| c + Vec2::angled(-(i as f32 + 0.5) / SEKTOR as f32 * std::f32::consts::TAU) * sektor[i % SEKTOR] * jari;
                for i in 0..SEKTOR { if sektor[i] > 0.0 { p.add(Shape::convex_polygon(vec![c, titik(i), titik(i + 1)], BIRU.gamma_multiply(0.25), Stroke::NONE)); } }
            }
            p.circle_stroke(c, jari, garis);
            p.line_segment([c - vec2(jari, 0.0), c + vec2(jari, 0.0)], garis);
            p.line_segment([c - vec2(0.0, jari), c + vec2(0.0, jari)], garis);
            let t = c + vec2(satuan(x), -satuan(y)) * jari;
            p.line_segment([c, t], Stroke::new(1.5, BIRU));
            p.circle_filled(t, 5.0, BIRU);
        }
    });
}

pub fn gambar(ui: &mut Ui, s: &Stik) {
    let (r, _) = ui.allocate_exact_size(vec2(360.0, 316.0), Sense::hover());
    let vis = ui.visuals();
    let (tinta, kosong) = (Stroke::new(2.0, vis.strong_text_color()), vis.panel_fill);
    let badan = Stroke::new(2.5, if vis.dark_mode { Color32::from_rgb(70, 96, 128) } else { Color32::from_rgb(196, 216, 238) });
    let p = ui.painter();
    let t = |x: f32, y: f32| r.min + vec2(x, y);
    let bit = s.bit();
    let isi = |b: u32| if bit & b != 0 { BIRU } else { kosong };

    for cermin in [false, true] {
        let m = |x: f32, y: f32| t(if cermin { 360.0 - x } else { x }, y);
        let lengkung = |a: [(f32, f32); 4]| { p.add(CubicBezierShape::from_points_stroke(a.map(|(x, y)| m(x, y)), false, Color32::TRANSPARENT, badan)); };
        p.line_segment([m(180.0, 80.0), m(88.0, 80.0)], badan);
        lengkung([(88.0, 80.0), (58.0, 80.0), (47.0, 96.0), (40.0, 118.0)]);
        lengkung([(40.0, 118.0), (24.0, 165.0), (8.0, 215.0), (6.0, 256.0)]);
        lengkung([(6.0, 256.0), (4.0, 300.0), (34.0, 318.0), (58.0, 292.0)]);
        lengkung([(58.0, 292.0), (80.0, 268.0), (90.0, 242.0), (122.0, 242.0)]);
        p.line_segment([m(122.0, 242.0), m(180.0, 242.0)], badan);
        p.line_segment([m(26.0, 172.0), m(104.0, 243.0)], Stroke::new(1.0, badan.color));
    }

    for (x, v, lb) in [(108.0, s.lt, 0x100), (252.0, s.rt, 0x200)] {
        let pelatuk = Rect::from_center_size(t(x, 24.0), vec2(26.0, 36.0));
        let sudut = CornerRadius { nw: 11, ne: 11, sw: 5, se: 5 };
        p.rect_filled(pelatuk, sudut, kosong);
        let mut penuh = pelatuk;
        penuh.min.y = pelatuk.max.y - pelatuk.height() * v as f32 / 255.0;
        p.with_clip_rect(penuh.intersect(p.clip_rect())).rect_filled(pelatuk, sudut, BIRU);
        p.rect_stroke(pelatuk, sudut, tinta, StrokeKind::Middle);
        p.rect(Rect::from_center_size(t(x, 58.0), vec2(38.0, 12.0)), CornerRadius::same(5), isi(lb), tinta, StrokeKind::Middle);
    }

    let cincin = |c: Pos2| { p.circle_stroke(c, 32.0, badan); };
    for (c, x, y, b) in [(t(90.0, 136.0), s.lx, s.ly, 0x40), (t(226.0, 198.0), s.rx, s.ry, 0x80)] {
        cincin(c);
        p.circle(c + vec2(satuan(x), -satuan(y)) * 9.0, 22.0, isi(b), tinta);
    }
    let (dpad, muka) = (t(134.0, 198.0), t(270.0, 136.0));
    cincin(dpad);
    for (d, b) in [(vec2(0.0, -1.0), 1), (vec2(0.0, 1.0), 2), (vec2(-1.0, 0.0), 4), (vec2(1.0, 0.0), 8)] {
        // Kelopak runcing ke arah pusat.
        let n = d.rot90();
        let titik = [d * 5.0, d * 12.0 + n * 7.0, d * 23.0 + n * 7.0, d * 23.0 - n * 7.0, d * 12.0 - n * 7.0].map(|v| dpad + v);
        p.add(Shape::convex_polygon(titik.to_vec(), isi(b), tinta));
    }
    cincin(muka);
    for (d, b, n) in [(vec2(0.0, 1.0), 0x1000, "A"), (vec2(1.0, 0.0), 0x2000, "B"), (vec2(-1.0, 0.0), 0x4000, "X"), (vec2(0.0, -1.0), 0x8000, "Y")] {
        let c = muka + d * 17.0;
        p.circle(c, 9.5, isi(b), tinta);
        p.text(c, Align2::CENTER_CENTER, n, FontId::proportional(11.0), if bit & b != 0 { Color32::WHITE } else { tinta.color });
    }
    for (c, jari, b) in [(pos2(154.0, 136.0), 8.0, 0x20), (pos2(206.0, 136.0), 8.0, 0x10), (pos2(180.0, 106.0), 11.0, 0x400)] { p.circle(t(c.x, c.y), jari, isi(b), tinta); }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn putar(jari: f32) -> Kebundaran {
        let mut k = Kebundaran::default();
        for i in 0..720 { let a = (i as f32).to_radians() / 2.0; k.catat(&Stik { lx: (a.cos() * jari * 32767.0) as i16, ly: (a.sin() * jari * 32767.0) as i16, ..Default::default() }); }
        k
    }
    #[test] fn lingkaran_sempurna() { assert!(galat(&putar(1.0).kiri).unwrap() < 0.1); }
    #[test] fn analog_kurang_jauh() { let g = galat(&putar(0.9).kiri).unwrap(); assert!((g - 10.0).abs() < 0.2, "{g}"); }
    #[test] fn belum_diputar_penuh() { assert!(galat(&putar(1.0).kanan).is_none()); }
}
