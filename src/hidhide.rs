//! Pengaturan HidHide lewat HidHideCLI bawaannya.
use crate::{bahasa::tl, tr};
use std::{os::windows::process::CommandExt, path::{Path, PathBuf}, process::{Command, Stdio}, sync::Mutex, thread::sleep, time::{Duration, Instant}};

pub fn cli() -> Option<PathBuf> {
    let p = Path::new(&std::env::var_os("ProgramFiles")?).join(r"Nefarius Software Solutions\HidHide\x64\HidHideCLI.exe");
    p.exists().then_some(p)
}

fn jalankan(arg: &[&str]) -> Result<String, String> {
    let exe = cli().ok_or(tl("HidHide is not installed", "HidHide belum terpasang"))?;
    // HidHide hanya menerima satu program pada satu waktu.
    static ANTRE: Mutex<()> = Mutex::new(());
    let _k = ANTRE.lock().unwrap_or_else(|e| e.into_inner());
    let mut galat = String::new();
    for _ in 0..5 {
        let mut p = Command::new(&exe).args(arg).creation_flags(0x0800_0000).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
        let mulai = Instant::now();
        while p.try_wait().map_err(|e| e.to_string())?.is_none() {
            if mulai.elapsed() > Duration::from_secs(6) { let _ = p.kill(); return Err(tl("HidHide is not responding. Try again, or restart the PC if it keeps happening.", "HidHide tidak merespons. Coba lagi, atau restart PC bila terus terjadi.").into()); }
            sleep(Duration::from_millis(5));
        }
        let k = p.wait_with_output().map_err(|e| e.to_string())?;
        if k.status.success() { return Ok(String::from_utf8_lossy(&k.stdout).into_owned()); }
        galat = String::from_utf8_lossy(&k.stderr).trim().to_string();
        sleep(Duration::from_millis(200));
    }
    Err(tr!("HidHide refused the command. Close HidHide Configuration Client if it is open. {galat}", "HidHide menolak perintah. Tutup HidHide Configuration Client bila sedang terbuka. {galat}"))
}

/// Daftar perangkat tersembunyi, dalam huruf besar. Kosong bila penyembunyian dimatikan.
pub fn tersembunyi() -> Result<String, String> {
    let s = jalankan(&["--cloak-state", "--dev-list"])?.to_uppercase();
    Ok(if s.contains("--CLOAK-ON") { s } else { String::new() })
}

/// Harus dipanggil sebelum XInput dipakai, supaya stik yang sudah tersembunyi tetap terbaca.
pub fn izinkan_diri() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    jalankan(&["--app-reg", &exe.to_string_lossy()]).map(drop)
}

fn untuk_semua<'a>(d: &[&'a str], perintah: &'a str) -> Vec<&'a str> { d.iter().flat_map(|d| [perintah, *d]).collect() }

pub fn sembunyikan(d: &[&str]) -> Result<(), String> {
    izinkan_diri()?;
    let mut arg = untuk_semua(d, "--dev-hide");
    arg.push("--cloak-on");
    jalankan(&arg).map(drop)
}

pub fn tampilkan(d: &[&str]) -> Result<(), String> { jalankan(&untuk_semua(d, "--dev-unhide")).map(drop) }

#[cfg(test)]
mod tests {
    #[test] fn perintah_untuk_semua_perangkat() { assert_eq!(super::untuk_semua(&["H", "U"], "--dev-hide"), ["--dev-hide", "H", "--dev-hide", "U"]); }
}
