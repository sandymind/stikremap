//! Pemasang resmi ViGEmBus dan HidHide yang dibawa di dalam exe, dijalankan tanpa jendela.
//! Hanya proses pemasangnya yang meminta izin administrator; StikRemap sendiri tetap berjalan biasa.
use crate::{bahasa::tl, tr};
use sha2::{Digest, Sha256};
use std::{fs, os::windows::{ffi::OsStrExt, process::CommandExt}, path::{Path, PathBuf}, process::Command, thread::sleep, time::{Duration, Instant}};
use windows_sys::Win32::{Foundation::{CloseHandle, GetLastError, ERROR_CANCELLED}, System::Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE},
    UI::Shell::{SHGetFolderPathW, ShellExecuteExW, CSIDL_PROGRAM_FILES, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW}};

pub const PERINTAH: &str = "--install-drivers";
pub const LISENSI: [(&str, &str); 2] = [("ViGEmBus 1.22.0", include_str!("../assets/driver/LICENSE-ViGEmBus.txt")), ("HidHide 1.5.230", include_str!("../assets/driver/LICENSE-HidHide.txt"))];

pub struct Paket { pub kunci: &'static str, pub nama: &'static str, berkas: &'static str, sha: &'static str, isi: &'static [u8] }

/// Berkas asli dari halaman rilis nefarius, tidak diubah.
pub const PAKET: [Paket; 2] = [
    Paket { kunci: "vigembus", nama: "ViGEmBus", berkas: "ViGEmBus_1.22.0_x64_x86_arm64.exe", sha: "89220a7865076b342892f98865f3499fb7c4cfd673159e89d352c360fd014c6a", isi: include_bytes!("../assets/driver/ViGEmBus_1.22.0_x64_x86_arm64.exe") },
    Paket { kunci: "hidhide", nama: "HidHide", berkas: "HidHide_1.5.230_x64.exe", sha: "f4bbbcb82e6258641b887c74bc81c4c5f66e4aa811808dfc304347687b7605f6", isi: include_bytes!("../assets/driver/HidHide_1.5.230_x64.exe") },
];

/// Hasil per paket, dikirim ke StikRemap yang biasa lewat kode keluar proses administrator.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hasil { gagal: [bool; 2], pub restart: bool, kode: u16 }

const TANDA: u32 = 0x40;

impl Hasil {
    fn ke_kode(self) -> u32 { (self.kode as u32) << 16 | TANDA | self.gagal[0] as u32 | (self.gagal[1] as u32) << 1 | (self.restart as u32) << 2 }
    fn dari_kode(k: u32) -> Option<Hasil> { (k & 0xFFF8 == TANDA).then_some(Hasil { gagal: [k & 1 != 0, k & 2 != 0], restart: k & 4 != 0, kode: (k >> 16) as u16 }) }
    fn catat(&mut self, i: usize, hasil: Result<i32, String>) {
        match hasil {
            Ok(0) => {}
            // Berhasil, tetapi Windows perlu dinyalakan ulang.
            Ok(3010 | 1641) => self.restart = true,
            Ok(k) => { self.gagal[i] = true; self.kode = k as u16; }
            Err(_) => self.gagal[i] = true,
        }
        // Penyaring HidHide baru menempel ke stik setelah Windows dinyalakan ulang.
        if i == 1 && !self.gagal[1] { self.restart = true; }
    }
    pub fn galat(&self) -> Option<String> {
        let n: Vec<_> = PAKET.iter().zip(self.gagal).filter(|p| p.1).map(|p| p.0.nama).collect();
        if n.is_empty() { return None; }
        let (n, k) = (n.join(tl(" and ", " dan ")), self.kode);
        Some(match k {
            1618 => tr!("{n} was not installed because another installation is running. Wait for it to finish, then try again.", "{n} belum terpasang karena ada pemasangan lain yang sedang berjalan. Tunggu selesai, lalu coba lagi."),
            0 => tr!("{n} could not be installed.", "{n} gagal dipasang."),
            _ => tr!("{n} could not be installed (code {k}).", "{n} gagal dipasang (kode {k})."),
        })
    }
}

fn sidik(isi: &[u8]) -> String { Sha256::digest(isi).iter().map(|b| format!("{b:02x}")).collect() }

fn siapkan(p: &Paket, folder: &Path) -> Result<PathBuf, String> {
    let f = folder.join(p.berkas);
    fs::write(&f, p.isi).map_err(|e| e.to_string())?;
    if sidik(&fs::read(&f).map_err(|e| e.to_string())?) != p.sha { return Err("sidik jari".into()); }
    Ok(f)
}

fn jalankan(f: &Path, folder: &Path) -> Result<i32, String> {
    let mut p = Command::new(f).args(["/exenoui", "/qn", "/norestart"]).current_dir(folder).creation_flags(0x0800_0000).spawn().map_err(|e| e.to_string())?;
    let mulai = Instant::now();
    loop {
        if let Some(k) = p.try_wait().map_err(|e| e.to_string())? { return Ok(k.code().unwrap_or(-1)); }
        // Pemasangan driver tidak boleh dihentikan di tengah jalan, jadi hanya berhenti menunggu.
        if mulai.elapsed() > Duration::from_secs(600) { return Err("terlalu lama".into()); }
        sleep(Duration::from_millis(200));
    }
}

/// Dijalankan di proses administrator. Mengembalikan kode keluarnya.
pub fn pasang_sebagai_admin(daftar: &str) -> u32 {
    let mut h = Hasil::default();
    let mut jalur = [0u16; 260];
    // Program Files hanya bisa ditulisi administrator, jadi pemasangnya tidak bisa ditukar program lain.
    let ada = unsafe { SHGetFolderPathW(std::ptr::null_mut(), CSIDL_PROGRAM_FILES as i32, std::ptr::null_mut(), 0, jalur.as_mut_ptr()) } == 0;
    let n = jalur.iter().position(|c| *c == 0).unwrap_or(0);
    let folder = Path::new(&String::from_utf16_lossy(&jalur[..n])).join(format!("StikRemap-driver-{}", std::process::id()));
    let siap = ada && fs::create_dir(&folder).is_ok();
    for (i, p) in PAKET.iter().enumerate().filter(|(_, p)| daftar.split(',').any(|d| d == p.kunci)) {
        h.catat(i, if siap { siapkan(p, &folder).and_then(|f| jalankan(&f, &folder)) } else { Err("folder".into()) });
    }
    if siap { for _ in 0..10 { if fs::remove_dir_all(&folder).is_ok() { break; } sleep(Duration::from_millis(300)); } }
    h.ke_kode()
}

/// Meminta izin administrator lalu menunggu sampai selesai. `None` bila izinnya ditolak.
pub fn pasang(kunci: &[&str]) -> Result<Option<Hasil>, String> {
    let w = |s: &std::ffi::OsStr| s.encode_wide().chain([0]).collect::<Vec<u16>>();
    let exe = w(std::env::current_exe().map_err(|e| e.to_string())?.as_os_str());
    let (kata, arg) = (w("runas".as_ref()), w(format!("{PERINTAH} {}", kunci.join(",")).as_ref()));
    unsafe {
        let mut i: SHELLEXECUTEINFOW = std::mem::zeroed();
        i.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
        i.fMask = SEE_MASK_NOCLOSEPROCESS;
        (i.lpVerb, i.lpFile, i.lpParameters, i.nShow) = (kata.as_ptr(), exe.as_ptr(), arg.as_ptr(), 1);
        if ShellExecuteExW(&mut i) == 0 {
            let e = GetLastError();
            return if e == ERROR_CANCELLED { Ok(None) } else { Err(tr!("The installer could not start (code {e}).", "Pemasang tidak bisa dijalankan (kode {e}).")) };
        }
        if i.hProcess.is_null() { return Err(tl("The installer could not start.", "Pemasang tidak bisa dijalankan.").into()); }
        WaitForSingleObject(i.hProcess, INFINITE);
        let mut k = 0;
        GetExitCodeProcess(i.hProcess, &mut k);
        CloseHandle(i.hProcess);
        Hasil::dari_kode(k).map(Some).ok_or_else(|| tr!("The installer stopped unexpectedly (code {k}).", "Pemasang berhenti tiba-tiba (kode {k})."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn pemasang_asli_dan_utuh() { for p in &PAKET { assert_eq!(sidik(p.isi), p.sha, "{}", p.nama); assert!(p.isi.starts_with(b"MZ")); } }
    #[test] fn ditulis_utuh() {
        let d = std::env::temp_dir().join(format!("stikremap-uji-{}", std::process::id()));
        fs::create_dir(&d).unwrap();
        for p in &PAKET { assert_eq!(fs::read(siapkan(p, &d).unwrap()).unwrap(), p.isi); }
        let palsu = Paket { sha: PAKET[1].sha, ..PAKET[0] };
        assert!(siapkan(&palsu, &d).is_err());
        fs::remove_dir_all(&d).unwrap();
    }
    #[test] fn kode_pulang_pergi() {
        for v in [false, true] { for h in [false, true] { for r in [false, true] { for kode in [0, 1603, 1618] {
            let a = Hasil { gagal: [v, h], restart: r, kode };
            assert_eq!(Hasil::dari_kode(a.ke_kode()), Some(a));
        } } } }
        // Kode keluar proses yang mati sendiri tidak boleh dianggap berhasil.
        for k in [0, 1, 42, 0xC000_0005, 0xC000_013A, 101] { assert_eq!(Hasil::dari_kode(k), None, "{k}"); }
    }
    #[test] fn arti_kode() {
        let mut h = Hasil::default(); h.catat(0, Ok(0)); assert_eq!((h.galat(), h.restart), (None, false));
        h.catat(1, Ok(0)); assert_eq!((h.galat(), h.restart), (None, true));
        let mut h = Hasil::default(); h.catat(0, Ok(3010)); assert!(h.galat().is_none() && h.restart);
        let mut h = Hasil::default(); h.catat(1, Ok(1603)); assert!(h.galat().unwrap().contains("HidHide") && !h.restart);
    }
}
