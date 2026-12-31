//! Pemeriksaan drift analog: posisi saat dilepas, getaran nilai, dan kembalinya ke tengah.
use crate::{bahasa::tl, tr};
use crate::Stik;

/// Lama diam yang dicatat (detik), sesudah jeda supaya jari sempat lepas.
const JEDA: f64 = 1.0;
const DIAM: f64 = 3.0;
pub const ULANG: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tahap { Lepas, Gerakkan, Selesai }

#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub enum Tingkat { Normal, Ringan, Sedang, Parah }

#[derive(Clone, Debug, PartialEq)]
pub struct Hasil { pub pusat: f32, pub goyang: f32, pub kembali: usize, pub tingkat: Tingkat }

impl Hasil {
    fn baru(pusat: f32, goyang: f32, kembali: usize) -> Hasil {
        // Game memakai deadzone sekitar 0.24; lewat dari itu karakter bergerak sendiri.
        let t = if pusat > 0.24 || goyang > 0.25 { Tingkat::Parah } else if pusat > 0.15 || goyang > 0.10 { Tingkat::Sedang } else if pusat > 0.08 || goyang > 0.05 { Tingkat::Ringan } else { Tingkat::Normal };
        Hasil { pusat, goyang, kembali, tingkat: t }
    }
    /// Deadzone (persen) yang menutupi drift ini, dibulatkan ke atas per 5.
    pub fn deadzone(&self) -> u32 { (((self.pusat + self.goyang / 2.0) * 100.0 + 2.0) / 5.0).ceil() as u32 * 5 }
    pub fn judul(&self) -> &'static str {
        match self.tingkat { Tingkat::Normal => tl("No drift", "Tidak drift"), Tingkat::Ringan => tl("Slight drift", "Drift ringan"), Tingkat::Sedang => tl("Moderate drift", "Drift sedang"), Tingkat::Parah => tl("Severe drift", "Drift parah") }
    }
    pub fn saran(&self) -> String {
        let d = self.deadzone();
        match self.tingkat {
            Tingkat::Normal => tl("The stick is fine, no need to replace it.", "Analog masih bagus, tidak perlu diganti.").into(),
            Tingkat::Ringan => tr!("No need to replace it yet. Recalibrate the controller, or set a deadzone of about {d}% in the game.", "Belum perlu diganti. Kalibrasi ulang stiknya, atau atur deadzone di game sekitar {d}%."),
            Tingkat::Sedang => tr!("Try recalibrating, and clean around the stick with contact cleaner. Meanwhile, set a deadzone of about {d}% in the game. If nothing changes, replace the stick.", "Coba kalibrasi dan bersihkan sela analog dengan contact cleaner. Sementara itu atur deadzone di game sekitar {d}%. Kalau tetap sama, ganti analognya."),
            Tingkat::Parah => tl("Replace the stick module. Pick one that fits your controller model; Hall effect and TMR types resist drift better. It usually needs soldering, so take it to a repair shop if you are not used to that.", "Sebaiknya ganti modul analognya. Pilih yang cocok dengan model stik; jenis Hall effect atau TMR lebih tahan drift. Penggantiannya perlu solder, jadi bawa ke tukang servis bila belum terbiasa.").into(),
        }
    }
}

#[derive(Clone, Default)]
struct Sumbu { min: [f32; 2], maks: [f32; 2], ada: bool, pusat: f32, goyang: f32, didorong: bool, acuan: [f32; 2], sejak: f64, kembali: usize }

impl Sumbu {
    fn diam(&mut self, v: [f32; 2]) {
        if !self.ada { (self.min, self.maks, self.ada) = (v, v, true); }
        for i in 0..2 { self.min[i] = self.min[i].min(v[i]); self.maks[i] = self.maks[i].max(v[i]); }
        self.pusat = self.pusat.max(panjang(v));
        self.goyang = (self.maks[0] - self.min[0]).max(self.maks[1] - self.min[1]);
    }
    /// Setelah didorong penuh, posisi yang bertahan 0,35 detik di dekat tengah dianggap posisi lepas.
    fn gerak(&mut self, v: [f32; 2], t: f64) {
        if panjang(v) > 0.8 { self.didorong = true; }
        if panjang([v[0] - self.acuan[0], v[1] - self.acuan[1]]) > 0.04 { (self.acuan, self.sejak) = (v, t); }
        if self.didorong && panjang(v) < 0.5 && t - self.sejak >= 0.35 {
            self.pusat = self.pusat.max(panjang(v));
            self.kembali += 1;
            self.didorong = false;
        }
    }
}

fn panjang(v: [f32; 2]) -> f32 { v[0].hypot(v[1]) }

pub struct Drift { pub tahap: Tahap, mulai: Option<f64>, kini: f64, s: [Sumbu; 2] }

impl Default for Drift { fn default() -> Self { Drift { tahap: Tahap::Lepas, mulai: None, kini: 0.0, s: Default::default() } } }

impl Drift {
    /// `t` waktu dalam detik.
    pub fn catat(&mut self, k: &Stik, t: f64) {
        let mulai = *self.mulai.get_or_insert(t);
        self.kini = t;
        let v = [[k.lx, k.ly], [k.rx, k.ry]].map(|a| a.map(|n| (n as f32 / 32767.0).clamp(-1.0, 1.0)));
        for (s, v) in self.s.iter_mut().zip(v) {
            match self.tahap { Tahap::Lepas if t - mulai >= JEDA => s.diam(v), Tahap::Gerakkan => s.gerak(v, t), _ => {} }
        }
        if self.tahap == Tahap::Lepas && t - mulai >= JEDA + DIAM {
            self.tahap = Tahap::Gerakkan;
            for s in &mut self.s { s.sejak = t; }
        }
        if self.tahap == Tahap::Gerakkan && self.s.iter().all(|s| s.kembali >= ULANG) { self.tahap = Tahap::Selesai; }
    }
    pub fn sisa(&self) -> f64 { (JEDA + DIAM - (self.kini - self.mulai.unwrap_or(self.kini))).max(0.0) }
    pub fn kembali(&self) -> [usize; 2] { [0, 1].map(|i| self.s[i].kembali.min(ULANG)) }
    pub fn akhiri(&mut self) { self.tahap = Tahap::Selesai; }
    pub fn hasil(&self) -> [Hasil; 2] { [0, 1].map(|i| Hasil::baru(self.s[i].pusat, self.s[i].goyang, self.s[i].kembali)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn stik(l: f32, r: f32) -> Stik { Stik { lx: (l * 32767.0) as i16, rx: (r * 32767.0) as i16, ..Default::default() } }
    /// `lepas` = posisi analog kiri saat diam, `balik` = sesudah didorong.
    fn jalankan(lepas: f32, goyang: f32, balik: f32) -> Drift {
        let (mut d, mut t, mut n) = (Drift::default(), 0.0, 0);
        while d.tahap == Tahap::Lepas { n += 1; d.catat(&stik(lepas + if n % 2 == 0 { goyang } else { 0.0 }, 0.0), t); t += 0.016; }
        for _ in 0..ULANG {
            for _ in 0..20 { d.catat(&stik(1.0, 1.0), t); t += 0.016; }
            for _ in 0..40 { d.catat(&stik(balik, 0.01), t); t += 0.016; }
        }
        d
    }
    #[test] fn analog_bagus() { let d = jalankan(0.02, 0.01, 0.03); assert_eq!(d.tahap, Tahap::Selesai); assert_eq!(d.hasil().map(|h| h.tingkat), [Tingkat::Normal; 2]); }
    #[test] fn drift_saat_diam() { let h = jalankan(0.3, 0.0, 0.3).hasil(); assert_eq!((h[0].tingkat, h[1].tingkat), (Tingkat::Parah, Tingkat::Normal)); }
    #[test] fn drift_hanya_saat_kembali() { let h = jalankan(0.0, 0.0, 0.2).hasil(); assert_eq!((h[0].tingkat, h[0].kembali), (Tingkat::Sedang, 3)); assert_eq!(h[0].deadzone(), 25); }
    #[test] fn nilai_bergetar() { assert_eq!(jalankan(0.0, 0.12, 0.0).hasil()[0].tingkat, Tingkat::Sedang); }
    #[test] fn jeda_awal_diabaikan() { let mut d = Drift::default(); d.catat(&stik(1.0, 0.0), 0.0); d.catat(&stik(1.0, 0.0), 0.5); for i in 0..200 { d.catat(&stik(0.0, 0.0), 1.0 + i as f64 * 0.016); } assert_eq!(d.hasil()[0].tingkat, Tingkat::Normal); }
    #[test] fn ditahan_bukan_kembali() { let mut d = jalankan(0.0, 0.0, 0.0); d.tahap = Tahap::Gerakkan; let n = d.s[0].kembali; for i in 0..200 { d.catat(&stik(0.95, 0.0), 100.0 + i as f64 * 0.016); } assert_eq!(d.s[0].kembali, n); }
}
