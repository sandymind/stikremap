//! Utas latar yang menyalin stik asli ke stik virtual sambil menerapkan mapping.
use crate::{bahasa::tl, tr};
use crate::{baca, getar, hid::Hid, slot_terisi, tunggu_slot_baru, Aturan, Stik};
use std::sync::{atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering::Relaxed}, Arc, Mutex};
use std::{thread::{sleep, JoinHandle}, time::Duration};
use vigem_client::{Client, TargetId, XButtons, XGamepad, Xbox360Wired};

#[derive(Clone)]
pub enum Sumber { XInput(u32), Hid(Arc<Hid>) }

const KOSONG: u32 = u32::MAX;

#[derive(Clone, Debug, PartialEq)]
pub enum Status { Menyiapkan, Aktif, StikTerputus, Gagal(String) }

struct Bersama { aturan: Mutex<Vec<Aturan>>, status: Mutex<Status>, berhenti: AtomicBool, asli: AtomicU32, virt: AtomicU32 }

pub struct Mesin { b: Arc<Bersama>, utas: Option<JoinHandle<()>> }

#[link(name = "winmm", kind = "raw-dylib")]
extern "system" { fn timeBeginPeriod(ms: u32) -> u32; fn timeEndPeriod(ms: u32) -> u32; }

fn isi(v: &AtomicU32) -> Option<u32> { Some(v.load(Relaxed)).filter(|s| *s != KOSONG) }

impl Mesin {
    pub fn mulai(sumber: Sumber, aturan: Vec<Aturan>) -> Mesin {
        let slot = if let Sumber::XInput(s) = sumber { s } else { KOSONG };
        let b = Arc::new(Bersama { aturan: Mutex::new(aturan), status: Mutex::new(Status::Menyiapkan), berhenti: AtomicBool::new(false), asli: AtomicU32::new(slot), virt: AtomicU32::new(KOSONG) });
        let c = b.clone();
        let utas = std::thread::spawn(move || {
            unsafe { timeBeginPeriod(1) };
            if let Err(e) = c.jalan(sumber) { *c.status.lock().unwrap() = Status::Gagal(e); }
            c.virt.store(KOSONG, Relaxed);
            unsafe { timeEndPeriod(1) };
        });
        Mesin { b, utas: Some(utas) }
    }
    pub fn atur(&self, aturan: &[Aturan]) { *self.b.aturan.lock().unwrap() = aturan.to_vec(); }
    pub fn status(&self) -> Status { self.b.status.lock().unwrap().clone() }
    /// Hanya terisi untuk stik XInput.
    pub fn slot_asli(&self) -> Option<u32> { isi(&self.b.asli) }
    pub fn slot_virtual(&self) -> Option<u32> { isi(&self.b.virt) }
}

impl Drop for Mesin {
    fn drop(&mut self) {
        self.b.berhenti.store(true, Relaxed);
        if let Some(u) = self.utas.take() { let _ = u.join(); }
    }
}

fn gamepad(s: &Stik) -> XGamepad {
    XGamepad { buttons: XButtons { raw: s.tombol }, left_trigger: s.lt, right_trigger: s.rt, thumb_lx: s.lx, thumb_ly: s.ly, thumb_rx: s.rx, thumb_ry: s.ry }
}

/// Slot yang diisi stik virtual kita (bit per slot). PASANG dipegang selama stik virtual muncul
/// atau hilang, supaya mesin lain tidak mengiranya stik asli yang baru dicolok.
static VIRTUAL: AtomicU8 = AtomicU8::new(0);
static PASANG: Mutex<()> = Mutex::new(());

pub fn slot_kita() -> [bool; 4] { let v = VIRTUAL.load(Relaxed); [0, 1, 2, 3].map(|s| v >> s & 1 == 1) }

fn kunci() -> std::sync::MutexGuard<'static, ()> { PASANG.lock().unwrap_or_else(|e| e.into_inner()) }

fn slot_fisik() -> [bool; 4] {
    let _k = kunci();
    let (isi, kita) = (slot_terisi(), slot_kita());
    [0, 1, 2, 3].map(|s| isi[s] && !kita[s])
}

/// Melepas tanda setelah slotnya benar-benar kosong. Dibuat sebelum target, jadi dibuang sesudahnya.
struct Tanda(Option<u32>);
impl Drop for Tanda {
    fn drop(&mut self) {
        let Some(s) = self.0 else { return };
        let _k = kunci();
        for _ in 0..100 { if baca(s).is_none() { break; } sleep(Duration::from_millis(10)); }
        VIRTUAL.fetch_and(!(1 << s), Relaxed);
    }
}

impl Bersama {
    fn jalan(self: &Arc<Self>, mut sumber: Sumber) -> Result<(), String> {
        let klien = Client::connect().map_err(|_| tl("ViGEmBus is not installed or could not be opened", "ViGEmBus belum terpasang atau tidak bisa dibuka").to_string())?;
        let mut tanda = Tanda(None);
        let mut target = Xbox360Wired::new(klien, TargetId::XBOX360_WIRED);
        let pasang = kunci();
        let sebelum = slot_terisi();
        if !match &sumber { Sumber::XInput(s) => sebelum[*s as usize], Sumber::Hid(h) => h.baca().is_some() } { return Err(tl("the selected controller is no longer connected", "stik yang dipilih sudah tidak tersambung").into()); }
        target.plugin().map_err(|e| tr!("could not create the virtual controller: {e}", "gagal membuat stik virtual: {e}"))?;
        target.wait_ready().map_err(|e| tr!("the virtual controller is not ready: {e}", "stik virtual tidak siap: {e}"))?;
        let virt = tunggu_slot_baru(sebelum).ok_or(tl("no slot left for the virtual controller (Windows supports only 4)", "stik virtual tidak mendapat slot (Windows hanya mendukung 4 stik)"))?;
        VIRTUAL.fetch_or(1 << virt, Relaxed);
        tanda.0 = Some(virt);
        drop(pasang);
        self.virt.store(virt, Relaxed);
        *self.status.lock().unwrap() = Status::Aktif;

        if let Ok(n) = target.request_notification() {
            let b = self.clone();
            n.spawn_thread(move |_, d| if let Some(s) = isi(&b.asli) { getar(s, d.large_motor, d.small_motor) });
        }

        let putus = |e| tr!("the virtual controller was disconnected: {e}", "stik virtual terputus: {e}");
        let mut terkirim = None;
        while !self.berhenti.load(Relaxed) {
            if let Some(s) = match &sumber { Sumber::XInput(s) => baca(*s), Sumber::Hid(h) => h.baca() } {
                let hasil = Stik { paket: 0, ..s.petakan(&self.aturan.lock().unwrap()) };
                if terkirim != Some(hasil) {
                    target.update(&gamepad(&hasil)).map_err(putus)?;
                    terkirim = Some(hasil);
                }
                sleep(Duration::from_millis(1));
                continue;
            }
            // Lepas semua tombol agar tidak ada yang tersangkut di game.
            self.asli.store(KOSONG, Relaxed);
            target.update(&XGamepad::default()).map_err(putus)?;
            terkirim = None;
            *self.status.lock().unwrap() = Status::StikTerputus;
            // Hanya stik yang baru dicolok yang diterima, bukan stik pemain lain.
            let mut lama = slot_fisik();
            while !self.berhenti.load(Relaxed) {
                sleep(Duration::from_millis(200));
                if let Sumber::Hid(h) = &sumber {
                    if h.baca().is_none() { continue; }
                    *self.status.lock().unwrap() = Status::Aktif;
                    break;
                }
                let kini = slot_fisik();
                if let Some(s) = (0..4).find(|s| kini[*s] && !lama[*s]) {
                    sumber = Sumber::XInput(s as u32);
                    self.asli.store(s as u32, Relaxed);
                    *self.status.lock().unwrap() = Status::Aktif;
                    break;
                }
                lama = kini;
            }
        }
        if let Some(s) = isi(&self.asli) { getar(s, 0, 0); }
        Ok(())
    }
}
