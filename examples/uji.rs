//! Uji menyeluruh: stik virtual A berperan sebagai stik asli, keluaran Mesin dibaca lewat XInput.
use std::{thread::sleep, time::{Duration, Instant}};
use stik_remap::{baca, baca_ini, mesin::{Mesin, Status, Sumber}, slot_terisi, tunggu_slot_baru, Aturan, Stik};
use vigem_client::*;

fn sampai(ms: u64, f: impl Fn() -> bool) -> Option<f64> {
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(ms) { if f() { return Some(t.elapsed().as_secs_f64() * 1000.0); } sleep(Duration::from_micros(200)); }
    None
}

fn main() {
    let mut gagal = 0;
    let mut cek = |nama: &str, h: Option<f64>| match h { Some(t) => println!("LULUS {nama}: {t:.1} ms"), None => { gagal += 1; println!("GAGAL {nama}"); } };
    let mut a = Xbox360Wired::new(Client::connect().unwrap(), TargetId::XBOX360_WIRED);
    let awal = slot_terisi();
    a.plugin().unwrap(); a.wait_ready().unwrap();
    let sa = tunggu_slot_baru(awal).expect("slot untuk stik uji");
    sleep(Duration::from_millis(300));

    let mut aturan = baca_ini("L3+R3 = LB\nX = LT").unwrap();
    aturan.push(Aturan { dari: 0x8000, ke: 0 });
    let m = Mesin::mulai(Sumber::XInput(sa), aturan);
    cek("mesin aktif", sampai(8000, || m.status() == Status::Aktif));
    let Some(sb) = m.slot_virtual() else { println!("status {:?}", m.status()); std::process::exit(1) };
    println!("sumber slot {sa}, keluaran slot {sb}");
    cek("slot virtual bukan slot asli", (sb != sa).then_some(0.0));

    // Getaran dari game harus sampai ke stik asli.
    let (tx, rx) = std::sync::mpsc::channel();
    a.request_notification().unwrap().spawn_thread(move |_, d| { let _ = tx.send((d.large_motor, d.small_motor)); });
    sleep(Duration::from_millis(100));
    stik_remap::getar(sb, 255, 255);
    cek("getaran diteruskan ke stik asli", sampai(1000, || rx.try_iter().any(|g| g == (255, 255))));
    stik_remap::getar(sb, 0, 0);
    cek("getaran berhenti", sampai(1000, || rx.try_iter().any(|g| g == (0, 0))));
    let mut kirim = |a: &mut Xbox360Wired<Client>, nama: &str, masuk: u16, lt: u8, harap: u16, harap_lt: u8| {
        a.update(&XGamepad { buttons: XButtons { raw: masuk }, left_trigger: lt, thumb_lx: -12345, ..Default::default() }).unwrap();
        cek(nama, sampai(500, || baca(sb).is_some_and(|s: Stik| s.tombol == harap && s.lt == harap_lt && s.lx == -12345)));
    };
    kirim(&mut a, "L3+R3 jadi LB", 0xC0, 77, 0x100, 77);
    kirim(&mut a, "L3 saja tetap", 0x40, 0, 0x40, 0);
    kirim(&mut a, "X jadi LT", 0x4000, 0, 0, 255);
    kirim(&mut a, "Y dimatikan, A tetap", 0x9000, 0, 0x1000, 0);
    m.atur(&baca_ini("A = B").unwrap());
    kirim(&mut a, "ganti aturan saat aktif", 0x1000, 0, 0x2000, 0);
    // Tombol masih ditekan ketika stik dicabut.
    a.unplug().unwrap();
    let lepas = sampai(5000, || m.status() == Status::StikTerputus && baca(sb).is_some_and(|s| s.tombol == 0));
    sleep(Duration::from_millis(1000));
    a.plugin().unwrap(); a.wait_ready().unwrap();
    let sambung = sampai(8000, || m.status() == Status::Aktif);
    kirim(&mut a, "mapping jalan setelah colok ulang", 0x1000, 0, 0x2000, 0);
    cek("tombol dilepas saat stik dicabut", lepas);
    cek("stik tersambung lagi", sambung);
    drop(m);
    cek("stik virtual hilang saat berhenti", sampai(3000, || baca(sb).is_none()));
    drop(a);
    println!("HASIL: {}", if gagal == 0 { "SEMUA LULUS".into() } else { format!("{gagal} GAGAL") });
    std::process::exit(gagal.min(1));
}
