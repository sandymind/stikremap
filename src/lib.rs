//! Logika mapping tombol dan akses XInput.
pub mod bahasa;
pub mod beritahu;
pub mod bluetooth;
pub mod drift;
pub mod driver;
pub mod hid;
pub mod hidhide;
pub mod konfig;
pub mod mesin;
pub mod pembaruan;

use bahasa::tl;

pub const LT: u32 = 1 << 16;
pub const RT: u32 = 1 << 17;

pub const TOMBOL: [(&str, u32); 17] = [
    ("LB", 0x0100), ("LT", LT), ("L3", 0x0040),
    ("RB", 0x0200), ("RT", RT), ("R3", 0x0080),
    ("A", 0x1000), ("B", 0x2000), ("X", 0x4000), ("Y", 0x8000),
    ("ATAS", 0x0001), ("BAWAH", 0x0002), ("KIRI", 0x0004), ("KANAN", 0x0008),
    ("VIEW", 0x0020), ("MENU", 0x0010), ("HOME", 0x0400),
];

/// `ke` = 0 berarti tombol asalnya dimatikan.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Aturan { pub dari: u32, pub ke: u32 }

/// Nama tombol untuk ditampilkan; nama di `TOMBOL` dipakai di berkas pengaturan.
pub fn label(n: &'static str) -> &'static str {
    match n { "ATAS" => tl("UP", n), "BAWAH" => tl("DOWN", n), "KIRI" => tl("LEFT", n), "KANAN" => tl("RIGHT", n), _ => n }
}

pub fn nama(bit: u32) -> String {
    TOMBOL.iter().filter(|t| bit & t.1 != 0).map(|t| label(t.0)).collect::<Vec<_>>().join("+")
}

fn baca_tombol(teks: &str) -> Result<u32, String> {
    teks.split('+').try_fold(0, |bit, n| {
        let n = n.trim().to_uppercase();
        TOMBOL.iter().find(|t| t.0 == n).map(|t| bit | t.1).ok_or_else(|| format!("tombol \"{n}\" tidak dikenal"))
    })
}

/// Membaca format stik-remap.ini dari versi 0.1.
pub fn baca_ini(isi: &str) -> Result<Vec<Aturan>, String> {
    isi.trim_start_matches('\u{feff}').lines().map(str::trim)
        .filter(|b| !b.is_empty() && !b.starts_with('#'))
        .map(|b| {
            let (dari, ke) = b.split_once('=').ok_or("tanda = tidak ada")?;
            Ok(Aturan { dari: baca_tombol(dari)?, ke: baca_tombol(ke)? })
        }).collect()
}

/// Semua aturan dinilai dari tombol asli, sehingga tukar tombol (A = B, B = A) aman.
pub fn terapkan(aturan: &[Aturan], asli: u32) -> u32 {
    let (mut buang, mut tambah) = (0, 0);
    for a in aturan.iter().filter(|a| a.dari != 0 && asli & a.dari == a.dari) {
        buang |= a.dari;
        tambah |= a.ke;
    }
    (asli & !buang) | tambah
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Stik { pub paket: u32, pub tombol: u16, pub lt: u8, pub rt: u8, pub lx: i16, pub ly: i16, pub rx: i16, pub ry: i16 }

impl Stik {
    pub fn bit(&self) -> u32 {
        self.tombol as u32 | if self.lt > 60 { LT } else { 0 } | if self.rt > 60 { RT } else { 0 }
    }

    /// Pelatuk tetap analog, kecuali diubah oleh sebuah aturan.
    pub fn petakan(&self, aturan: &[Aturan]) -> Stik {
        let hasil = terapkan(aturan, self.bit());
        let pelatuk = |bit: u32, asli: u8| {
            let dari = aturan.iter().any(|a| a.dari == bit);
            match hasil & bit != 0 {
                true if self.bit() & bit == 0 => 255,
                true if dari => 255,
                false if dari || self.bit() & bit != 0 => 0,
                _ => asli,
            }
        };
        Stik { tombol: hasil as u16, lt: pelatuk(LT, self.lt), rt: pelatuk(RT, self.rt), ..*self }
    }
}

// XInputGetStateEx (ordinal 100) ikut melaporkan HOME dan menulis 4 byte lebih banyak.
#[repr(C)]
#[derive(Default)]
struct StikEx { stik: Stik, cadangan: u32 }

#[link(name = "xinput1_4", kind = "raw-dylib")]
extern "system" {
    #[link_ordinal(100)]
    fn XInputGetStateEx(slot: u32, s: *mut StikEx) -> u32;
    fn XInputSetState(slot: u32, getar: *mut [u16; 2]) -> u32;
    #[link_ordinal(108)]
    fn XInputGetCapabilitiesEx(satu: u32, slot: u32, bendera: u32, c: *mut [u16; 32]) -> u32;
}

pub fn baca(slot: u32) -> Option<Stik> {
    let mut s = StikEx::default();
    (slot < 4 && unsafe { XInputGetStateEx(slot, &mut s) } == 0).then_some(s.stik)
}

/// (VID, PID) stik di sebuah slot. Data ini berada setelah XINPUT_CAPABILITIES (20 byte).
pub fn id_slot(slot: u32) -> Option<(u16, u16)> {
    let mut c = [0u16; 32];
    (unsafe { XInputGetCapabilitiesEx(1, slot, 0, &mut c) } == 0).then_some((c[10], c[11]))
}

pub fn slot_terisi() -> [bool; 4] { [0, 1, 2, 3].map(|s| baca(s).is_some()) }

/// Mencari slot yang baru terisi sejak `sebelum`. Nomor dari ViGEm (get_user_index)
/// tidak dipakai karena terbukti bisa menunjuk ke stik lain.
pub fn tunggu_slot_baru(sebelum: [bool; 4]) -> Option<u32> {
    for _ in 0..100 {
        if let Some(s) = (0..4).find(|s| !sebelum[*s as usize] && baca(*s).is_some()) { return Some(s); }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    None
}

pub fn getar(slot: u32, besar: u8, kecil: u8) {
    let mut g = [besar as u16 * 257, kecil as u16 * 257];
    unsafe { XInputSetState(slot, &mut g) };
}

#[cfg(test)]
mod tests {
    use super::*;
    fn peta(ini: &str, asli: u32) -> u32 { terapkan(&baca_ini(ini).unwrap(), asli) }
    fn stik(tombol: u16, lt: u8) -> Stik { Stik { tombol, lt, ..Default::default() } }

    #[test] fn l3_jadi_lb() { assert_eq!(peta("L3 = LB", 0x0040), 0x0100); }
    #[test] fn tombol_lain_tetap() { assert_eq!(peta("L3 = LB", 0x1040), 0x1100); assert_eq!(peta("L3 = LB", 0x8200), 0x8200); }
    #[test] fn kombinasi_harus_lengkap() { assert_eq!(peta("l3 + r3 = lb", 0x40), 0x40); assert_eq!(peta("l3 + r3 = lb", 0xC0), 0x100); }
    #[test] fn tukar_tombol() { assert_eq!(peta("A = B\nB = A", 0x1000), 0x2000); assert_eq!(peta("A = B\nB = A", 0x3000), 0x3000); }
    #[test] fn salah_tulis_ditolak() { assert!(baca_ini("L9 = LB").is_err()); assert!(baca_ini("L3 LB").is_err()); }
    #[test] fn tombol_dimatikan() { assert_eq!(terapkan(&[Aturan { dari: 0x8000, ke: 0 }], 0x9000), 0x1000); }
    #[test] fn aturan_kosong_diabaikan() { assert_eq!(terapkan(&[Aturan { dari: 0, ke: 0x100 }], 0), 0); }
    #[test] fn pelatuk_tetap_analog() { assert_eq!(stik(0, 30).petakan(&[]).lt, 30); assert_eq!(stik(0x40, 200).petakan(&baca_ini("L3 = LB").unwrap()).lt, 200); }
    #[test] fn tombol_jadi_pelatuk() { let a = baca_ini("L3 = LT").unwrap(); assert_eq!(stik(0x40, 0).petakan(&a).lt, 255); assert_eq!(stik(0, 0).petakan(&a).lt, 0); }
    #[test] fn pelatuk_jadi_tombol() { let h = stik(0, 200).petakan(&baca_ini("LT = LB").unwrap()); assert_eq!((h.tombol, h.lt), (0x100, 0)); assert_eq!(stik(0, 30).petakan(&baca_ini("LT = LB").unwrap()).lt, 0); }
    #[test] fn nama_kombinasi() { assert_eq!(nama(0xC0), "L3+R3"); assert_eq!(nama(0), ""); }
}
