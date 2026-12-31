//! Uji menyeluruh non-Xbox: stik PS4 virtual -> pembaca HID -> Mesin -> stik Xbox virtual.
use std::{thread::sleep, time::{Duration, Instant}};
use stik_remap::{baca, baca_ini, hid::{self, Hid}, id_slot, mesin::{Mesin, Status, Sumber}};
use vigem_client::*;

fn sampai(ms: u64, f: impl Fn() -> bool) -> Option<f64> {
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(ms) { if f() { return Some(t.elapsed().as_secs_f64() * 1000.0); } sleep(Duration::from_micros(200)); }
    None
}

fn main() {
    let mut gagal = 0;
    let mut cek = |nama: &str, h: Option<f64>| match h { Some(t) => println!("LULUS {nama}: {t:.1} ms"), None => { gagal += 1; println!("GAGAL {nama}"); } };
    let sebelum = hid::daftar();
    println!("--- stik saat ini");
    for d in &sebelum { println!("{} | {} | {} | {:04X}:{:04X} | xinput={} virtual={} | produk={:?} pabrik={:?} | induk {}", d.nama(), d.merek(), d.sambungan(), d.vid, d.pid, d.xinput, d.buatan, d.produk, d.pabrik, d.induk); }
    for s in 0..4 { if let Some((v, p)) = id_slot(s) { println!("slot {s}: {v:04X}:{p:04X}"); } }
    let mut a = DualShock4Wired::new(Client::connect().unwrap(), TargetId::DUALSHOCK4_WIRED);
    a.plugin().unwrap(); a.wait_ready().unwrap();
    let cari = || hid::daftar().into_iter().find(|d| !sebelum.iter().any(|s| s.hid == d.hid));
    cek("stik PS4 terdaftar", sampai(5000, || cari().is_some()));
    let info = cari().expect("stik PS4");
    println!("ditemukan: {} | {} | virtual={}", info.nama(), info.merek(), info.buatan);
    let tata = hid::tata_bawaan(info.vid);
    let h = Hid::buka(info, tata);
    cek("stik PS4 terbaca", sampai(3000, || h.baca().is_some()));
    let m = Mesin::mulai(Sumber::Hid(h.clone()), baca_ini("L3 = LB").unwrap());
    cek("mesin aktif", sampai(8000, || m.status() == Status::Aktif));
    let Some(v) = m.slot_virtual() else { println!("{:?}", m.status()); std::process::exit(1) };
    let netral = DS4Report { thumb_lx: 128, thumb_ly: 128, thumb_rx: 128, thumb_ry: 128, buttons: 8, special: 0, trigger_l: 0, trigger_r: 0 };
    let mut kirim = |a: &mut DualShock4Wired<Client>, nama: &str, r: DS4Report, f: &dyn Fn(stik_remap::Stik) -> bool| {
        a.update(&r).unwrap();
        let h = sampai(500, || baca(v).is_some_and(f));
        if h.is_none() { println!("  terbaca {:?}", baca(v)); }
        cek(nama, h);
    };
    kirim(&mut a, "L3 jadi LB", DS4Report { buttons: 0x4008, ..netral }, &|s| s.tombol == 0x100);
    kirim(&mut a, "Silang = A, Lingkaran = B", DS4Report { buttons: 0x0068, ..netral }, &|s| s.tombol == 0x3000);
    kirim(&mut a, "Kotak = X, Segitiga = Y", DS4Report { buttons: 0x0098, ..netral }, &|s| s.tombol == 0xC000);
    kirim(&mut a, "D-pad kanan + Options", DS4Report { buttons: 0x2002, ..netral }, &|s| s.tombol == 0x18);
    kirim(&mut a, "tombol PS = HOME", DS4Report { special: 1, ..netral }, &|s| s.tombol == 0x400);
    kirim(&mut a, "pelatuk analog", DS4Report { buttons: 0x0408, trigger_l: 200, ..netral }, &|s| s.lt == 200 && s.rt == 0);
    kirim(&mut a, "analog kiri atas-kanan", DS4Report { thumb_lx: 255, thumb_ly: 0, ..netral }, &|s| s.lx > 32000 && s.ly > 32000 && s.rx == 0);
    kirim(&mut a, "analog kanan kiri-bawah", DS4Report { thumb_rx: 0, thumb_ry: 255, ..netral }, &|s| s.rx < -32000 && s.ry < -32000 && s.lx == 0);
    kirim(&mut a, "netral", netral, &|s| s.tombol == 0 && s.lx == 0 && s.ly == 0 && s.lt == 0);
    a.update(&DS4Report { buttons: 0x0028, ..netral }).unwrap(); sleep(Duration::from_millis(50));
    a.unplug().unwrap();
    cek("tombol dilepas saat dicabut", sampai(5000, || m.status() == Status::StikTerputus && baca(v).is_some_and(|s| s.tombol == 0)));
    drop(m);
    cek("stik virtual hilang saat berhenti", sampai(3000, || baca(v).is_none()));
    h.tutup();
    println!("HASIL: {}", if gagal == 0 { "SEMUA LULUS".into() } else { format!("{gagal} GAGAL") });
    std::process::exit(gagal.min(1));
}
