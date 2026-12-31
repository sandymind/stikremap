//! Update dari GitHub Releases: cek versi, unduh, cocokkan SHA-256, uji jalan, lalu tukar exe.
//! Windows mengizinkan exe yang sedang berjalan diganti namanya, jadi selalu ada satu exe yang utuh.
use crate::{bahasa::tl, tr};
use sha2::{Digest, Sha256};
use std::{fs, io::{Read, Write}, os::windows::process::CommandExt, path::{Path, PathBuf}, process::Command, sync::{Arc, Mutex}, thread::sleep, time::{Duration, Instant}};

pub const VERSI: &str = env!("CARGO_PKG_VERSION");
const REPO: &str = "https://github.com/sandymind/stikremap/";
/// Kode keluar `--check-start`: bukti exe baru bisa jalan di komputer ini.
pub const BISA_JALAN: i32 = 42;

#[derive(Clone, Debug, PartialEq)]
pub struct Rilis { pub versi: String, pub halaman: String, unduh: String, sha: String, ukuran: u64 }

#[derive(Clone, Debug, PartialEq)]
pub enum Keadaan { Mengecek, Terbaru, GagalCek, Tersedia(Rilis), Mengunduh(u8), Memasang, SiapUlang, GagalPasang(Rilis, String) }

/// Hanya untuk uji: server rilis tiruan di komputer sendiri.
fn api_uji() -> Option<String> { std::env::var("STIKREMAP_RELEASES_API").ok().filter(|a| a.starts_with("http://127.0.0.1:")) }

fn sah(url: &str) -> bool {
    match api_uji() { Some(a) => a.rsplit_once('/').is_some_and(|(d, _)| url.starts_with(&format!("{d}/"))), None => url.starts_with(REPO) }
}

fn agen(batas: u64) -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).build();
    ureq::Agent::config_builder().timeout_connect(Some(Duration::from_secs(8))).timeout_global(Some(Duration::from_secs(batas)))
        .https_only(api_uji().is_none()).tls_config(tls).user_agent(format!("StikRemap/{VERSI}")).build().new_agent()
}

fn angka(s: &str) -> [u64; 3] {
    let mut v = [0; 3];
    for (t, a) in v.iter_mut().zip(s.split(|c: char| !c.is_ascii_digit()).filter(|x| !x.is_empty())) { *t = a.parse().unwrap_or(0); }
    v
}

/// `None` bila versi ini sudah yang terbaru.
fn baca_rilis(d: &serde_json::Value) -> Result<Option<Rilis>, String> {
    let tag = d["tag_name"].as_str().ok_or("rilis tidak dikenali")?;
    if angka(tag) <= angka(VERSI) { return Ok(None); }
    let halaman = d["html_url"].as_str().filter(|u| sah(u)).map_or_else(|| format!("{REPO}releases/latest"), String::from);
    let a = d["assets"].as_array().into_iter().flatten().find(|a| a["name"].as_str().is_some_and(|n| n.to_lowercase().ends_with(".exe"))).ok_or("rilis tanpa exe")?;
    let unduh = a["browser_download_url"].as_str().filter(|u| sah(u)).ok_or("alamat unduhan tidak dikenal")?;
    let sha = a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).filter(|h| h.len() == 64).ok_or("rilis tanpa sidik jari")?;
    let ukuran = a["size"].as_u64().filter(|u| *u > 0).ok_or("rilis tanpa ukuran")?;
    Ok(Some(Rilis { versi: tag.trim_start_matches(['v', 'V']).into(), halaman, unduh: unduh.into(), sha: sha.to_lowercase(), ukuran }))
}

fn cari() -> Result<Option<Rilis>, String> {
    let url = api_uji().unwrap_or_else(|| "https://api.github.com/repos/sandymind/stikremap/releases/latest".into());
    let d = agen(12).get(&url).header("Accept", "application/vnd.github+json").call().map_err(|e| e.to_string())?.body_mut().read_json().map_err(|e| e.to_string())?;
    baca_rilis(&d)
}

/// Exe pendamping di folder yang sama, misalnya StikRemap.new.exe.
fn samping(exe: &Path, jenis: &str) -> PathBuf { exe.with_file_name(format!("{}.{jenis}.exe", exe.file_stem().unwrap_or_default().to_string_lossy())) }

fn unduh(r: &Rilis, ke: &Path, maju: impl Fn(u8)) -> Result<(), String> {
    let mut jawab = agen(1800).get(&r.unduh).call().map_err(|e| tr!("Download failed: {e}", "Unduhan gagal: {e}"))?;
    let mut isi = jawab.body_mut().as_reader();
    let mut f = fs::File::create(ke).map_err(|e| tr!("Can't write to the StikRemap folder: {e}", "Folder StikRemap tidak bisa ditulisi: {e}"))?;
    let (mut hash, mut total, mut buf) = (Sha256::new(), 0u64, vec![0u8; 64 * 1024]);
    loop {
        let n = isi.read(&mut buf).map_err(|e| tr!("Download interrupted: {e}", "Unduhan terputus: {e}"))?;
        if n == 0 { break; }
        total += n as u64;
        if total > r.ukuran { return Err(tl("The download has the wrong size.", "Ukuran unduhan tidak cocok.").into()); }
        hash.update(&buf[..n]);
        f.write_all(&buf[..n]).map_err(|e| tr!("Could not save: {e}", "Gagal menyimpan: {e}"))?;
        maju((total * 100 / r.ukuran) as u8);
    }
    f.sync_all().map_err(|e| tr!("Could not save: {e}", "Gagal menyimpan: {e}"))?;
    let sha: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if total != r.ukuran || sha != r.sha { return Err(tl("The download is damaged, so it was not installed.", "File unduhan rusak, jadi tidak dipasang.").into()); }
    Ok(())
}

fn coba_jalan(exe: &Path) -> Result<(), String> {
    let mut p = Command::new(exe).arg("--check-start").creation_flags(0x0800_0000).spawn().map_err(|e| tr!("The new version can't run: {e}", "Versi baru tidak bisa dijalankan: {e}"))?;
    let mulai = Instant::now();
    loop {
        match p.try_wait() {
            Ok(Some(k)) if k.code() == Some(BISA_JALAN) => return Ok(()),
            Ok(None) if mulai.elapsed() < Duration::from_secs(30) => sleep(Duration::from_millis(100)),
            _ => { let _ = p.kill(); let _ = p.wait(); return Err(tl("The new version can't run on this computer.", "Versi baru tidak bisa dijalankan di komputer ini.").into()); }
        }
    }
}

fn tukar(exe: &Path) -> Result<(), String> {
    let (baru, lama) = (samping(exe, "new"), samping(exe, "old"));
    let _ = fs::remove_file(&lama);
    fs::rename(exe, &lama).map_err(|e| tr!("Could not install: {e}", "Gagal memasang: {e}"))?;
    // Antivirus bisa menahan file baru sebentar.
    for _ in 0..20 { if fs::rename(&baru, exe).is_ok() { return Ok(()); } sleep(Duration::from_millis(250)); }
    let _ = fs::rename(&lama, exe);
    Err(tl("Could not install: another program is holding the new file.", "Gagal memasang: file baru ditahan program lain.").into())
}

pub struct Pembaruan { exe: PathBuf, k: Arc<Mutex<Keadaan>> }

impl Pembaruan {
    pub fn baru() -> Pembaruan {
        let p = Pembaruan { exe: std::env::current_exe().unwrap_or_default(), k: Arc::new(Mutex::new(Keadaan::Mengecek)) };
        let (lama, baru) = (samping(&p.exe, "old"), samping(&p.exe, "new"));
        let _ = fs::remove_file(baru);
        std::thread::spawn(move || for _ in 0..20 { if !lama.exists() || fs::remove_file(&lama).is_ok() { break; } sleep(Duration::from_secs(1)); });
        p.cek();
        let k = p.k.clone();
        std::thread::spawn(move || loop {
            sleep(Duration::from_secs(12 * 3600));
            // Diam-diam: gagal cek berkala tidak perlu mengganggu.
            let boleh = matches!(*k.lock().unwrap(), Keadaan::Terbaru | Keadaan::GagalCek);
            if boleh { if let Ok(Some(r)) = cari() { *k.lock().unwrap() = Keadaan::Tersedia(r); } }
        });
        p
    }
    pub fn keadaan(&self) -> Keadaan { self.k.lock().unwrap().clone() }
    pub fn cek(&self) {
        *self.k.lock().unwrap() = Keadaan::Mengecek;
        let k = self.k.clone();
        std::thread::spawn(move || { let h = cari(); *k.lock().unwrap() = match h { Ok(Some(r)) => Keadaan::Tersedia(r), Ok(None) => Keadaan::Terbaru, Err(_) => Keadaan::GagalCek }; });
    }
    pub fn pasang(&self) {
        let r = match self.keadaan() { Keadaan::Tersedia(r) | Keadaan::GagalPasang(r, _) => r, _ => return };
        *self.k.lock().unwrap() = Keadaan::Mengunduh(0);
        let (k, exe) = (self.k.clone(), self.exe.clone());
        std::thread::spawn(move || {
            let baru = samping(&exe, "new");
            let atur = |x| *k.lock().unwrap() = x;
            let hasil = unduh(&r, &baru, |p| atur(Keadaan::Mengunduh(p))).and_then(|_| { atur(Keadaan::Memasang); coba_jalan(&baru) }).and_then(|_| tukar(&exe));
            if hasil.is_err() { let _ = fs::remove_file(&baru); }
            atur(match hasil { Ok(()) => Keadaan::SiapUlang, Err(e) => Keadaan::GagalPasang(r, e) });
        });
    }
    /// Membuka versi baru. Bila gagal, versi lama dikembalikan dan aplikasi ini tetap berjalan.
    pub fn buka_ulang(&self) -> bool {
        let hasil = Command::new(&self.exe).arg("--updated").spawn();
        if hasil.is_err() {
            let _ = fs::rename(&self.exe, samping(&self.exe, "new")).and_then(|_| fs::rename(samping(&self.exe, "old"), &self.exe));
            *self.k.lock().unwrap() = Keadaan::GagalCek;
        }
        hasil.is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    /// Dijalankan sendirian karena mengubah variabel lingkungan: cargo test unduhan_besar -- --ignored
    #[test] #[ignore] fn unduhan_besar() {
        let isi: Vec<u8> = (0..22_000_000u32).map(|i| (i ^ (i >> 9)) as u8).collect();
        let s = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let asal = format!("http://{}", s.local_addr().unwrap());
        std::env::set_var("STIKREMAP_RELEASES_API", format!("{asal}/rilis"));
        let kirim = isi.clone();
        std::thread::spawn(move || { let (mut c, _) = s.accept().unwrap(); let _ = c.read(&mut [0; 4096]); write!(c, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", kirim.len()).unwrap(); c.write_all(&kirim).unwrap(); });
        let r = Rilis { versi: "9".into(), halaman: String::new(), unduh: format!("{asal}/a.exe"), sha: Sha256::digest(&isi).iter().map(|b| format!("{b:02x}")).collect(), ukuran: isi.len() as u64 };
        let f = std::env::temp_dir().join(format!("stikremap-besar-{}", std::process::id()));
        let h = unduh(&r, &f, |_| {});
        let sama = fs::read(&f).unwrap() == isi;
        let _ = fs::remove_file(&f);
        h.unwrap(); assert!(sama);
    }
    fn rilis(tag: &str, url: &str, digest: &str) -> serde_json::Value {
        json!({"tag_name": tag, "html_url": "https://jahat.example/x", "assets": [{"name": "baca.txt"}, {"name": "StikRemap.exe", "browser_download_url": url, "digest": digest, "size": 5}]})
    }
    #[test] fn urutan_versi() { assert!(angka("v1.10.0") > angka("1.9.9")); assert_eq!(angka("v2"), [2, 0, 0]); }
    #[test] fn rilis_diperiksa() {
        let (url, sha) = ("https://github.com/sandymind/stikremap/releases/download/v99.0.0/StikRemap.exe", format!("sha256:{}", "A".repeat(64)));
        let r = baca_rilis(&rilis("v99.0.0", url, &sha)).unwrap().unwrap();
        assert_eq!((r.versi.as_str(), r.sha, r.halaman.as_str()), ("99.0.0", "a".repeat(64), "https://github.com/sandymind/stikremap/releases/latest"));
        assert_eq!(baca_rilis(&rilis(VERSI, url, &sha)), Ok(None));
        assert!(baca_rilis(&rilis("v99.0.0", "https://github.com/orang/lain/StikRemap.exe", &sha)).is_err());
        assert!(baca_rilis(&rilis("v99.0.0", url, "")).is_err());
    }
    #[test] fn tukar_exe() {
        let d = std::env::temp_dir().join(format!("stikremap-tukar-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        let e = d.join("StikRemap.exe");
        fs::write(&e, "lama").unwrap(); fs::write(samping(&e, "new"), "baru").unwrap();
        tukar(&e).unwrap();
        assert_eq!((fs::read_to_string(&e).unwrap(), fs::read_to_string(d.join("StikRemap.old.exe")).unwrap()), ("baru".into(), "lama".into()));
        fs::remove_dir_all(d).unwrap();
    }
}
