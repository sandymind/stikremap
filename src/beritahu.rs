//! Notifikasi Windows saat stik tersambung atau terputus.
use crate::hid::Info;
use std::{mem::{size_of, zeroed}, ptr::{null, null_mut}, time::{Duration, Instant}};
use windows_sys::Win32::{Foundation::HWND, UI::{Shell::*, WindowsAndMessaging::*}};

/// Stik XInput bisa berganti nomor IG saat pindah slot, jadi dikenali lewat induknya.
fn kunci(i: &Info) -> &str { if i.xinput { &i.induk } else { &i.hid } }

/// Pencatat stik yang tersambung. Yang hilang baru dilaporkan bila absen dua kali berturut-turut.
#[derive(Default)]
pub struct Pantau { ada: Vec<(Info, u8)>, siap: bool }

impl Pantau {
    /// Mengembalikan (stik, tersambung).
    pub fn periksa(&mut self, kini: &[Info]) -> Vec<(Info, bool)> {
        let mut hasil = Vec::new();
        for i in kini.iter().filter(|i| !i.buatan) {
            match self.ada.iter_mut().find(|(l, _)| kunci(l) == kunci(i)) {
                Some(l) => *l = (i.clone(), 0),
                None => { self.ada.push((i.clone(), 0)); if self.siap { hasil.push((i.clone(), true)); } }
            }
        }
        self.ada.retain_mut(|(l, absen)| {
            if kini.iter().any(|i| kunci(i) == kunci(l)) { return true; }
            *absen += 1;
            if *absen >= 2 { hasil.push((l.clone(), false)); }
            *absen < 2
        });
        self.siap = true;
        hasil
    }
}

fn salin(tujuan: &mut [u16], s: &str) { let n = tujuan.len() - 1; for (t, c) in tujuan.iter_mut().zip(s.encode_utf16().take(n)) { *t = c; } }

/// Harus dipakai dari satu utas saja, karena jendelanya milik utas pembuatnya.
pub struct Pemberitahu { jendela: HWND, ikon: HICON, hapus: Option<Instant> }

impl Pemberitahu {
    pub fn baru(rgba: &[u8], sisi: i32) -> Pemberitahu {
        let bgra: Vec<u8> = rgba.chunks(4).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
        let topeng = vec![0u8; (sisi * sisi / 8) as usize];
        let kelas: Vec<u16> = "STATIC\0".encode_utf16().collect();
        unsafe {
            Pemberitahu {
                jendela: CreateWindowExW(0, kelas.as_ptr(), null(), 0, 0, 0, 0, 0, HWND_MESSAGE, null_mut(), null_mut(), null()),
                ikon: CreateIcon(null_mut(), sisi, sisi, 1, 32, topeng.as_ptr(), bgra.as_ptr()), hapus: None,
            }
        }
    }
    fn data(&self) -> NOTIFYICONDATAW {
        let mut d: NOTIFYICONDATAW = unsafe { zeroed() };
        (d.cbSize, d.hWnd, d.uID) = (size_of::<NOTIFYICONDATAW>() as u32, self.jendela, 1);
        d
    }
    pub fn tampilkan(&mut self, judul: &str, isi: &str) -> bool {
        self.bersihkan();
        let mut d = self.data();
        (d.uFlags, d.hIcon, d.hBalloonIcon) = (NIF_ICON | NIF_TIP | NIF_INFO, self.ikon, self.ikon);
        d.dwInfoFlags = NIIF_USER | NIIF_LARGE_ICON;
        salin(&mut d.szTip, "StikRemap");
        salin(&mut d.szInfoTitle, judul);
        salin(&mut d.szInfo, isi);
        self.hapus = Some(Instant::now() + Duration::from_secs(8));
        unsafe { Shell_NotifyIconW(NIM_ADD, &d) != 0 }
    }
    fn bersihkan(&mut self) { if self.hapus.take().is_some() { unsafe { Shell_NotifyIconW(NIM_DELETE, &self.data()) }; } }
    /// Dipanggil berkala: melayani pesan jendela dan membuang ikon tray sesudah notifikasinya selesai.
    pub fn layani(&mut self) {
        unsafe { let mut m: MSG = zeroed(); while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 { DispatchMessageW(&m); } }
        if self.hapus.is_some_and(|t| Instant::now() >= t) { self.bersihkan(); }
    }
}

impl Drop for Pemberitahu { fn drop(&mut self) { self.bersihkan(); unsafe { DestroyIcon(self.ikon); DestroyWindow(self.jendela); } } }

#[cfg(test)]
mod tests {
    use super::*;
    fn stik(hid: &str, induk: &str, xinput: bool, buatan: bool) -> Info { Info { jalur: String::new(), hid: hid.into(), induk: induk.into(), produk: String::new(), pabrik: String::new(), vid: 0, pid: 0, xinput, buatan } }
    #[test] fn sambung_dan_putus() {
        let (a, b, v) = (stik("A", "", false, false), stik("B1", "X", true, false), stik("V", "01", true, true));
        let mut p = Pantau::default();
        assert!(p.periksa(&[a.clone()]).is_empty(), "stik yang sudah ada saat dibuka tidak dilaporkan");
        assert_eq!(p.periksa(&[a.clone(), b.clone(), v]), [(b.clone(), true)]);
        assert!(p.periksa(&[a.clone(), stik("B2", "X", true, false)]).is_empty(), "pindah slot bukan sambungan baru");
        assert!(p.periksa(&[a.clone()]).is_empty(), "hilang sekejap diabaikan");
        assert_eq!(p.periksa(&[a.clone()]), [(stik("B2", "X", true, false), false)]);
        assert!(p.periksa(&[a]).is_empty());
    }
}
