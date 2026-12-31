//! Uji beberapa stik sekaligus: dua konversi serentak, dan stik Xbox yang dicolok ulang di tengahnya.
use std::{sync::Arc, thread::sleep, time::{Duration, Instant}};
use stik_remap::{baca, baca_ini, hid::{self, Hid}, mesin::{slot_kita, Mesin, Status, Sumber}, slot_terisi, tunggu_slot_baru};
use vigem_client::*;

fn sampai(ms: u64, f: impl Fn() -> bool) -> bool {
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(ms) { if f() { return true; } sleep(Duration::from_millis(1)); }
    false
}
fn ps4() -> (DualShock4Wired<Client>, Arc<Hid>) {
    let lama = hid::daftar();
    let mut a = DualShock4Wired::new(Client::connect().unwrap(), TargetId::DUALSHOCK4_WIRED);
    a.plugin().unwrap(); a.wait_ready().unwrap();
    let cari = || hid::daftar().into_iter().find(|d| !lama.iter().any(|l| l.hid == d.hid));
    assert!(sampai(5000, || cari().is_some()));
    let i = cari().unwrap();
    let h = Hid::buka(i.clone(), hid::tata_bawaan(i.vid));
    assert!(sampai(3000, || h.baca().is_some()));
    (a, h)
}
fn ds4(b: u16) -> DS4Report { DS4Report { thumb_lx: 128, thumb_ly: 128, thumb_rx: 128, thumb_ry: 128, buttons: b, special: 0, trigger_l: 0, trigger_r: 0 } }

fn main() {
    let mut gagal = 0;
    let mut cek = |n: &str, ok: bool| { println!("{} {n}", if ok { "LULUS" } else { "GAGAL" }); gagal += !ok as i32; };
    let tombol = |m: &Mesin, b: u16| { let v = m.slot_virtual(); sampai(500, || v.and_then(baca).is_some_and(|s| s.tombol == b)) };
    let semula = slot_terisi();
    println!("slot terisi semula {semula:?}");
    let ((mut a, ha), (mut b, hb)) = (ps4(), ps4());
    a.update(&ds4(8)).unwrap(); b.update(&ds4(8)).unwrap();
    {
        let (ma, mb) = (Mesin::mulai(Sumber::Hid(ha.clone()), vec![]), Mesin::mulai(Sumber::Hid(hb.clone()), vec![]));
        cek("dua konversi serentak aktif", sampai(9000, || ma.status() == Status::Aktif && mb.status() == Status::Aktif));
        cek("slot berbeda dan ditandai", ma.slot_virtual() != mb.slot_virtual() && slot_kita().iter().filter(|s| **s).count() == 2);
        a.update(&ds4(0x28)).unwrap(); b.update(&ds4(0x48)).unwrap();
        cek("tombol tidak tertukar", tombol(&ma, 0x1000) && tombol(&mb, 0x2000));
        a.update(&ds4(0x4008)).unwrap();
        ma.atur(&baca_ini("L3 = LB").unwrap());
        cek("konversi digabung perbaikan", tombol(&ma, 0x100) && tombol(&mb, 0x2000));
        ma.atur(&[]);
        cek("perbaikan dilepas, konversi tetap", tombol(&ma, 0x40));
    }
    cek("slot dilepas semua", slot_kita() == [false; 4] && slot_terisi() == semula);

    let awal = slot_terisi();
    let mut x = Xbox360Wired::new(Client::connect().unwrap(), TargetId::XBOX360_WIRED);
    x.plugin().unwrap(); x.wait_ready().unwrap();
    let sx = tunggu_slot_baru(awal).unwrap();
    let mx = Mesin::mulai(Sumber::XInput(sx), baca_ini("L3 = LB").unwrap());
    cek("perbaikan stik Xbox aktif", sampai(8000, || mx.status() == Status::Aktif));
    x.unplug().unwrap();
    cek("stik Xbox terputus", sampai(5000, || mx.status() == Status::StikTerputus));
    let mb = Mesin::mulai(Sumber::Hid(hb.clone()), vec![]);
    cek("konversi mulai saat stik Xbox tercabut", sampai(8000, || mb.status() == Status::Aktif));
    sleep(Duration::from_millis(1200));
    cek("stik virtual tidak dikira stik asli", mx.status() == Status::StikTerputus);
    drop(mb);
    sleep(Duration::from_millis(700));
    cek("tetap menunggu setelah konversi berhenti", mx.status() == Status::StikTerputus);
    x.plugin().unwrap(); x.wait_ready().unwrap();
    cek("stik Xbox tersambung lagi", sampai(8000, || mx.status() == Status::Aktif));
    x.update(&XGamepad { buttons: XButtons { raw: 0x40 }, ..Default::default() }).unwrap();
    cek("perbaikan jalan lagi", tombol(&mx, 0x100));
    ha.tutup(); hb.tutup();
    println!("HASIL: {}", if gagal == 0 { "SEMUA LULUS".into() } else { format!("{gagal} GAGAL") });
    std::process::exit(gagal.min(1));
}
