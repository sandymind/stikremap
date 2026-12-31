//! Profil disimpan di stik-remap.json, di samping exe.
use crate::{tr};
use crate::{baca_ini, Aturan};
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeMap, BTreeSet}, path::{Path, PathBuf}};
use crate::hid::Tata;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Profil { pub nama: String, pub aturan: Vec<Aturan>, pub sembunyikan: bool }

impl Profil { pub fn baru(nama: String) -> Profil { Profil { nama, aturan: vec![Aturan::default()], sembunyikan: true } } }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Konfig {
    pub profil: Vec<Profil>,
    pub pilih: usize,
    /// Nama buatan pengguna, per perangkat.
    #[serde(default)] pub julukan: BTreeMap<String, String>,
    /// Susunan tombol hasil "Kenali tombol", per VID:PID.
    #[serde(default)] pub tata: BTreeMap<String, Tata>,
    #[serde(default)] pub gelap: bool,
    /// false = English.
    #[serde(default)] pub indonesia: bool,
    /// Stik (instance HID) yang langsung dikonversi begitu tersambung.
    #[serde(default)] pub otomatis: BTreeSet<String>,
    #[serde(default = "ya")] pub sembunyikan_konversi: bool,
    #[serde(default = "ya")] pub notifikasi: bool,
}

fn ya() -> bool { true }

impl Konfig { pub fn dari(profil: Vec<Profil>, pilih: usize) -> Konfig { Konfig { profil, pilih, julukan: BTreeMap::new(), tata: BTreeMap::new(), gelap: false, indonesia: false, otomatis: BTreeSet::new(), sembunyikan_konversi: true, notifikasi: true } } }

/// Bahasa tersimpan, dibaca sebelum pengaturan lain supaya pesan paling awal pun sesuai.
pub fn bahasa_tersimpan() -> bool {
    std::fs::read(lokasi()).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()).is_some_and(|v| v["indonesia"] == true)
}

pub fn lokasi() -> PathBuf { std::env::current_exe().unwrap_or_default().with_file_name("stik-remap.json") }

/// Berkas yang rusak dilaporkan, bukan ditimpa diam-diam.
pub fn muat(file: &Path) -> (Konfig, Option<String>) {
    let mut awal = Konfig::dari(vec![Profil::baru("Controller 1".into())], 0);
    match std::fs::read_to_string(file) {
        Ok(isi) => match serde_json::from_str::<Konfig>(&isi) {
            Ok(mut k) if !k.profil.is_empty() => { k.pilih = k.pilih.min(k.profil.len() - 1); (k, None) }
            _ => {
                let cadangan = file.with_extension("rusak.json");
                let _ = std::fs::rename(file, &cadangan);
                (awal, Some(tr!("The old settings were damaged and have been kept as {}", "Pengaturan lama rusak dan disimpan sebagai {}", cadangan.display())))
            }
        },
        Err(_) => {
            if let Some(a) = std::fs::read_to_string(file.with_extension("ini")).ok().and_then(|i| baca_ini(&i).ok()).filter(|a| !a.is_empty()) {
                awal.profil[0].aturan = a;
            }
            (awal, None)
        }
    }
}

pub fn simpan(file: &Path, k: &Konfig) -> Result<(), String> {
    let sementara = file.with_extension("tmp");
    std::fs::write(&sementara, serde_json::to_string_pretty(k).map_err(|e| e.to_string())?)
        .and_then(|_| std::fs::rename(&sementara, file)).map_err(|e| tr!("Could not save the settings: {e}", "Pengaturan gagal disimpan: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn folder(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("stikremap-{n}-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); d }

    #[test] fn simpan_lalu_muat() {
        let f = folder("a").join("stik-remap.json");
        let mut k = Konfig::dari(vec![Profil::baru("T4 Pro".into()), Profil { nama: "Lain".into(), aturan: vec![Aturan { dari: 0x40, ke: 0x100 }], sembunyikan: false }], 1);
        k.julukan.insert("USB\\X".into(), "Punyaku".into()); k.tata.insert("0079:0006".into(), vec![(3, 0x1000)]);
        simpan(&f, &k).unwrap(); assert_eq!(muat(&f), (k, None));
        std::fs::remove_dir_all(f.parent().unwrap()).unwrap();
    }
    #[test] fn pengaturan_versi_1_0_terbaca() {
        let d = folder("d"); let f = d.join("stik-remap.json");
        std::fs::write(&f, r#"{"profil":[{"nama":"Stik 1","aturan":[{"dari":64,"ke":256}],"sembunyikan":true}],"pilih":0}"#).unwrap();
        let (k, pesan) = muat(&f); assert!(k.sembunyikan_konversi && k.otomatis.is_empty()); assert_eq!((k.profil[0].aturan[0], pesan), (Aturan { dari: 64, ke: 256 }, None));
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test] fn ini_lama_diimpor() {
        let d = folder("b"); std::fs::write(d.join("stik-remap.ini"), "# x\nL3 = LB\n").unwrap();
        assert_eq!(muat(&d.join("stik-remap.json")).0.profil[0].aturan, [Aturan { dari: 0x40, ke: 0x100 }]);
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test] fn berkas_rusak_dicadangkan() {
        let d = folder("c"); let f = d.join("stik-remap.json"); std::fs::write(&f, "{rusak").unwrap();
        assert!(muat(&f).1.is_some()); assert!(d.join("stik-remap.rusak.json").exists());
        std::fs::remove_dir_all(d).unwrap();
    }
}
