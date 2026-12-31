//! Pengenalan stik yang tersambung, dan pembacaan stik non-XInput langsung lewat HID.
//! HID dipakai karena, tidak seperti Windows.Gaming.Input, tetap terbaca saat game berada di depan.
use crate::{bahasa::tl};
use crate::{Stik, LT, RT};
use std::{ffi::c_void, mem::{size_of, zeroed}, ptr::{null, null_mut}, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Arc, Mutex}, time::Duration};
use windows_sys::Win32::{
    Devices::{DeviceAndDriverInstallation::*, HumanInterfaceDevice::*},
    Foundation::{CloseHandle, GetLastError, ERROR_IO_PENDING, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0},
    Storage::FileSystem::{CreateFileW, ReadFile, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING},
    System::{IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED}, Threading::{CreateEventW, WaitForSingleObject}},
};

/// Pasangan (nomor tombol mentah, bit tombol Xbox).
pub type Tata = Vec<(u8, u32)>;

const SONY: u16 = 0x054C;

#[derive(Clone, Debug, PartialEq)]
pub struct Info {
    pub jalur: String, pub hid: String, pub induk: String, pub produk: String, pub pabrik: String,
    pub vid: u16, pub pid: u16, pub xinput: bool, pub buatan: bool,
}

impl Info {
    pub fn kunci_tata(&self) -> String { format!("{:04X}:{:04X}", self.vid, self.pid) }
    pub fn sambungan(&self) -> &'static str { if self.induk.to_uppercase().starts_with("BTH") { "Bluetooth" } else { "USB" } }
    /// Perangkat yang perlu disembunyikan. Stik XInput juga dibaca lewat perangkat induknya.
    pub fn untuk_disembunyikan(&self) -> Vec<&str> { if self.xinput { vec![&self.hid, &self.induk] } else { vec![&self.hid] } }
    pub fn nama(&self) -> String {
        match model(self.vid, self.pid) { Some(m) => m.into(), None if !self.produk.is_empty() => self.produk.clone(), None => tl("Unnamed controller", "Stik tanpa nama").into() }
    }
    pub fn merek(&self) -> String {
        match merek(self.vid) { Some(m) => m.into(), None if !self.pabrik.is_empty() => self.pabrik.clone(), None => tl("Unknown brand", "Merek tidak dikenal").into() }
    }
}

pub fn merek(vid: u16) -> Option<&'static str> {
    Some(match vid {
        0x045E => "Microsoft", 0x054C => "Sony", 0x057E => "Nintendo", 0x046D => "Logitech", 0x3537 => "GameSir",
        0x2DC8 => "8BitDo", 0x1532 => "Razer", 0x0E6F => "PDP", 0x20D6 | 0x24C6 => "PowerA", 0x0F0D => "Hori",
        0x044F => "Thrustmaster", 0x0738 => "Mad Catz", 0x1038 => "SteelSeries", 0x28DE => "Valve", 0x0B05 => "ASUS",
        0x146B | 0x3285 => "Nacon", 0x10F5 => "Turtle Beach", 0x0955 => "NVIDIA", 0x18D1 => "Google", 0x1949 => "Amazon",
        0x11C0 | 0x20BC => "Betop", 0x2563 => "ShanWan", 0x0079 => tl("DragonRise (generic controller chip)", "DragonRise (chip stik generik)"), 0x0810 => tl("Generic USB controller", "Stik USB generik"),
        _ => return None,
    })
}

pub fn model(vid: u16, pid: u16) -> Option<&'static str> {
    Some(match (vid, pid) {
        (0x045E, 0x028E) => "Xbox 360 Controller", (0x045E, 0x02D1 | 0x02DD | 0x02E3 | 0x02EA | 0x02FD | 0x0B00) => "Xbox One Controller",
        (0x045E, 0x0B12 | 0x0B13) => "Xbox Series Controller",
        (SONY, 0x0268) => "DualShock 3", (SONY, 0x05C4 | 0x09CC) => "DualShock 4", (SONY, 0x0CE6) => "DualSense", (SONY, 0x0DF2) => "DualSense Edge",
        (0x057E, 0x2009) => "Switch Pro Controller",
        _ => return None,
    })
}

/// Identitas ini sering dipakai stik merek lain supaya dikenali game.
pub fn sering_ditiru(vid: u16, pid: u16) -> bool { matches!((vid, pid), (0x045E, 0x028E) | (SONY, 0x05C4 | 0x09CC) | (0x057E, 0x2009)) }

fn w(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
fn dari_w(b: &[u16]) -> String { String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())]).trim().to_string() }

struct Pegangan(HANDLE);
impl Drop for Pegangan { fn drop(&mut self) { unsafe { CloseHandle(self.0) }; } }
struct Urai(PHIDP_PREPARSED_DATA);
impl Drop for Urai { fn drop(&mut self) { unsafe { HidD_FreePreparsedData(self.0) }; } }

fn buka(jalur: &str, akses: u32) -> Option<Pegangan> {
    let h = unsafe { CreateFileW(w(jalur).as_ptr(), akses, FILE_SHARE_READ | FILE_SHARE_WRITE, null(), OPEN_EXISTING, FILE_FLAG_OVERLAPPED, null_mut()) };
    (h != INVALID_HANDLE_VALUE).then_some(Pegangan(h))
}

fn kemampuan(h: &Pegangan) -> Option<(Urai, HIDP_CAPS)> {
    unsafe {
        let mut p = zeroed();
        if HidD_GetPreparsedData(h.0, &mut p) == 0 { return None; }
        let (p, mut c) = (Urai(p), zeroed());
        (HidP_GetCaps(p.0, &mut c) == HIDP_STATUS_SUCCESS).then_some((p, c))
    }
}

/// Naik dari perangkat HID sampai perangkat fisiknya.
fn cari_induk(mut dev: u32) -> String {
    let mut id = String::new();
    for _ in 0..6 {
        let mut b = [0u16; 300];
        unsafe {
            if CM_Get_Parent(&mut dev, dev, 0) != CR_SUCCESS || CM_Get_Device_IDW(dev, b.as_mut_ptr(), b.len() as u32, 0) != CR_SUCCESS { break; }
        }
        id = dari_w(&b);
        let u = id.to_uppercase();
        if !u.starts_with("HID\\") && !u.contains("&IG_") && !u.contains("&MI_") { break; }
    }
    id
}

/// Stik virtual ViGEm bernomor seri pendek, misalnya USB\VID_045E&PID_028E\01.
fn buatan_vigem(induk: &str) -> bool {
    induk.rsplit('\\').next().is_some_and(|s| s.len() <= 3 && s.bytes().all(|c| c.is_ascii_digit()))
}

pub fn daftar() -> Vec<Info> {
    let mut hasil: Vec<Info> = Vec::new();
    unsafe {
        let mut guid = zeroed();
        HidD_GetHidGuid(&mut guid);
        let set = SetupDiGetClassDevsW(&guid, null(), null_mut(), DIGCF_PRESENT | DIGCF_DEVICEINTERFACE);
        for i in 0.. {
            let mut antar: SP_DEVICE_INTERFACE_DATA = zeroed();
            antar.cbSize = size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;
            if SetupDiEnumDeviceInterfaces(set, null(), &guid, i, &mut antar) == 0 { break; }
            let mut buf = [0u64; 256];
            let rinci = buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*rinci).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            let mut dev: SP_DEVINFO_DATA = zeroed();
            dev.cbSize = size_of::<SP_DEVINFO_DATA>() as u32;
            if SetupDiGetDeviceInterfaceDetailW(set, &antar, rinci, size_of_val(&buf) as u32, null_mut(), &mut dev) == 0 { continue; }
            let teks = std::slice::from_raw_parts((buf.as_ptr() as *const u8).add(4) as *const u16, buf.len() * 4 - 2);
            let jalur = dari_w(teks);
            let Some(h) = buka(&jalur, 0) else { continue };
            let Some((_, c)) = kemampuan(&h) else { continue };
            // Generic Desktop: 4 = joystick, 5 = gamepad.
            if c.UsagePage != 1 || !matches!(c.Usage, 4 | 5) { continue; }
            let mut a: HIDD_ATTRIBUTES = zeroed();
            a.Size = size_of::<HIDD_ATTRIBUTES>() as u32;
            HidD_GetAttributes(h.0, &mut a);
            let string = |f: unsafe extern "system" fn(HANDLE, *mut c_void, u32) -> u8| {
                let mut b = [0u16; 127];
                if f(h.0, b.as_mut_ptr() as *mut c_void, 254) != 0 { dari_w(&b) } else { String::new() }
            };
            let mut id = [0u16; 300];
            SetupDiGetDeviceInstanceIdW(set, &dev, id.as_mut_ptr(), id.len() as u32, null_mut());
            let (hid, induk) = (dari_w(&id), cari_induk(dev.DevInst));
            let xinput = hid.to_uppercase().contains("&IG_");
            if xinput && hasil.iter().any(|x| x.xinput && x.induk == induk) { continue; }
            hasil.push(Info { buatan: buatan_vigem(&induk), produk: string(HidD_GetProductString), pabrik: string(HidD_GetManufacturerString), vid: a.VendorID, pid: a.ProductID, jalur, hid, induk, xinput });
        }
        SetupDiDestroyDeviceInfoList(set);
    }
    hasil.sort_by(|a, b| a.hid.cmp(&b.hid));
    hasil
}

/// Isi laporan sebelum disusun menjadi tata letak Xbox. Sumbu bernilai 0..1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mentah { pub tombol: u64, pub hat: Option<u8>, pub x: Option<f32>, pub y: Option<f32>, pub z: Option<f32>, pub rx: Option<f32>, pub ry: Option<f32>, pub rz: Option<f32>, pub gas: Option<f32>, pub rem: Option<f32> }

/// Susunan bawaan. Stik lama tidak seragam, jadi pengguna bisa mengubahnya lewat "Kenali tombol".
pub fn tata_bawaan(vid: u16) -> Tata {
    let urut: &[&str] = match vid {
        // Susunan HID ala Android: A B C X Y Z ...
        0x3537 | 0x2DC8 | 0x20BC | 0x11C0 => &["A", "B", "", "X", "Y", "", "LB", "RB", "LT", "RT", "VIEW", "MENU", "HOME", "L3", "R3"],
        0x0079 | 0x0810 | 0x2563 => &["Y", "B", "A", "X", "LB", "RB", "LT", "RT", "VIEW", "MENU", "L3", "R3", "HOME"],
        // Sony, Logitech mode D, dan kebanyakan stik lain.
        _ => &["X", "A", "B", "Y", "LB", "RB", "LT", "RT", "VIEW", "MENU", "L3", "R3", "HOME"],
    };
    urut.iter().enumerate().filter_map(|(i, n)| crate::TOMBOL.iter().find(|t| t.0 == *n).map(|t| (i as u8 + 1, t.1))).collect()
}

pub fn susun(m: &Mentah, tata: &Tata) -> Stik {
    let mut bit = tata.iter().filter(|(n, _)| (1..=64).contains(n) && m.tombol >> (n - 1) & 1 != 0).fold(0, |b, t| b | t.1);
    // Atas=1, bawah=2, kiri=4, kanan=8; hat berputar searah jarum jam dari atas.
    if let Some(h) = m.hat { bit |= [1, 9, 8, 10, 2, 6, 4, 5].get(h as usize).copied().unwrap_or(0); }
    let sumbu = |v: Option<f32>| v.map_or(0, |v| { let n = v * 65535.0 - 32768.0; if n.abs() < 300.0 { 0 } else { n as i16 } });
    let balik = |v: Option<f32>| sumbu(v.map(|v| 1.0 - v));
    // Z/Rz biasanya analog kanan; kalau begitu Rx/Ry adalah pelatuk. Selain itu Rx/Ry analog kanan.
    let kanan_z = m.z.is_some() && m.rz.is_some();
    let (kx, ky, pl, pr) = if kanan_z { (m.z, m.rz, m.rx.or(m.rem), m.ry.or(m.gas)) } else { (m.rx, m.ry, m.rem, m.gas) };
    let pelatuk = |v: Option<f32>, b: u32| match v { Some(v) => (v * 255.0) as u8, None if bit & b != 0 => 255, None => 0 };
    Stik { paket: 0, tombol: bit as u16, lt: pelatuk(pl, LT), rt: pelatuk(pr, RT), lx: sumbu(m.x), ly: balik(m.y), rx: sumbu(kx), ry: balik(ky) }
}

/// Laporan lengkap DualShock 4 / DualSense lewat Bluetooth, yang muncul bila aplikasi lain (misalnya Steam) mengaktifkannya.
fn sony_bt(vid: u16, l: &[u8]) -> Option<Mentah> {
    if vid != SONY || l.len() < 13 { return None; }
    let (s, l2, r2, t) = match l[0] { 0x11 => (&l[3..7], l[10], l[11], &l[7..10]), 0x31 => (&l[2..6], l[6], l[7], &l[9..12]), _ => return None };
    let f = |b: u8| Some(b as f32 / 255.0);
    let tombol = (t[0] >> 4) as u64 | (t[1] as u64) << 4 | ((t[2] & 3) as u64) << 12;
    Some(Mentah { tombol, hat: Some(t[0] & 15), x: f(s[0]), y: f(s[1]), z: f(s[2]), rz: f(s[3]), rx: f(l2), ry: f(r2), gas: None, rem: None })
}

struct Nilai { halaman: u16, usage: u16, min: i64, max: i64, bit: u16 }

fn daftar_nilai(p: &Urai, c: &HIDP_CAPS) -> Vec<Nilai> {
    let mut n = c.NumberInputValueCaps;
    let mut v: Vec<HIDP_VALUE_CAPS> = vec![unsafe { zeroed() }; n as usize];
    if n == 0 || unsafe { HidP_GetValueCaps(HidP_Input, v.as_mut_ptr(), &mut n, p.0) } != HIDP_STATUS_SUCCESS { return vec![]; }
    v.iter().take(n as usize).flat_map(|v| {
        let (a, b) = unsafe { if v.IsRange != 0 { (v.Anonymous.Range.UsageMin, v.Anonymous.Range.UsageMax) } else { (v.Anonymous.NotRange.Usage, v.Anonymous.NotRange.Usage) } };
        let min = v.LogicalMin as i64;
        // Banyak stik menulis batas 255 sebagai -1.
        let max = if (v.LogicalMax as i64) <= min { (1i64 << v.BitSize.clamp(1, 32)) - 1 } else { v.LogicalMax as i64 };
        (a..=b).map(move |usage| Nilai { halaman: v.UsagePage, usage, min, max, bit: v.BitSize })
    }).collect()
}

fn urai_laporan(p: &Urai, nilai: &[Nilai], l: &mut [u8], m: &mut Mentah) {
    unsafe {
        let (mut u, mut n) = ([0u16; 128], 128u32);
        if HidP_GetUsages(HidP_Input, 9, 0, u.as_mut_ptr(), &mut n, p.0, l.as_mut_ptr(), l.len() as u32) == HIDP_STATUS_SUCCESS {
            m.tombol = u[..n as usize].iter().filter(|u| (1..=64).contains(*u)).fold(0, |b, u| b | 1 << (u - 1));
        }
        for v in nilai {
            let mut x = 0u32;
            if HidP_GetUsageValue(HidP_Input, v.halaman, 0, v.usage, &mut x, p.0, l.as_ptr(), l.len() as u32) != HIDP_STATUS_SUCCESS { continue; }
            let mut x = x as i64;
            if v.min < 0 && v.bit < 32 && x >> (v.bit - 1) & 1 == 1 { x -= 1 << v.bit; }
            let f = Some(((x - v.min) as f32 / (v.max - v.min) as f32).clamp(0.0, 1.0));
            match (v.halaman, v.usage) {
                (1, 0x30) => m.x = f, (1, 0x31) => m.y = f, (1, 0x32) => m.z = f, (1, 0x33) => m.rx = f, (1, 0x34) => m.ry = f, (1, 0x35) => m.rz = f,
                (1, 0x39) => m.hat = (v.min..=v.max).contains(&x).then(|| ((x - v.min) * if v.max - v.min == 3 { 2 } else { 1 }) as u8),
                (2, 0xC4) => m.gas = f, (2, 0xC5) => m.rem = f,
                _ => {}
            }
        }
    }
}

/// Pembaca satu stik HID di utas latar. Bila terputus, terus mencoba membukanya lagi.
pub struct Hid { pub info: Info, isi: Mutex<Option<Mentah>>, tata: Mutex<Tata>, berhenti: AtomicBool }

impl Hid {
    pub fn buka(info: Info, tata: Tata) -> Arc<Hid> {
        let h = Arc::new(Hid { info, isi: Mutex::new(None), tata: Mutex::new(tata), berhenti: AtomicBool::new(false) });
        let lemah = Arc::downgrade(&h);
        std::thread::spawn(move || while let Some(h) = lemah.upgrade() {
            if h.berhenti.load(Relaxed) { break; }
            h.baca_terus();
            *h.isi.lock().unwrap() = None;
            drop(h);
            std::thread::sleep(Duration::from_millis(400));
        });
        h
    }
    pub fn tutup(&self) { self.berhenti.store(true, Relaxed); }
    pub fn mentah(&self) -> Option<Mentah> { *self.isi.lock().unwrap() }
    pub fn baca(&self) -> Option<Stik> { self.mentah().map(|m| susun(&m, &self.tata.lock().unwrap())) }
    pub fn atur_tata(&self, t: Tata) { *self.tata.lock().unwrap() = t; }

    fn baca_terus(&self) {
        const GENERIC_READ: u32 = 0x8000_0000;
        let Some(h) = buka(&self.info.jalur, GENERIC_READ) else { return };
        let Some((p, c)) = kemampuan(&h) else { return };
        let nilai = daftar_nilai(&p, &c);
        let acara = Pegangan(unsafe { CreateEventW(null(), 1, 0, null()) });
        let mut l = vec![0u8; c.InputReportByteLength as usize];
        // Stik yang diam tidak selalu mengirim laporan, jadi langsung dianggap tersambung.
        let mut m = Mentah::default();
        *self.isi.lock().unwrap() = Some(m);
        loop {
            let mut o: OVERLAPPED = unsafe { zeroed() };
            o.hEvent = acara.0;
            let mut n = 0;
            unsafe {
                if ReadFile(h.0, l.as_mut_ptr(), l.len() as u32, null_mut(), &mut o) == 0 {
                    if GetLastError() != ERROR_IO_PENDING { return; }
                    while WaitForSingleObject(acara.0, 200) != WAIT_OBJECT_0 {
                        if self.berhenti.load(Relaxed) {
                            // Penyangga harus tetap hidup sampai pembatalan benar-benar selesai.
                            CancelIoEx(h.0, &o);
                            GetOverlappedResult(h.0, &o, &mut n, 1);
                            return;
                        }
                    }
                }
                if GetOverlappedResult(h.0, &o, &mut n, 1) == 0 || self.berhenti.load(Relaxed) { return; }
            }
            match sony_bt(self.info.vid, &l[..n as usize]) { Some(s) => m = s, None => urai_laporan(&p, &nilai, &mut l[..], &mut m) }
            *self.isi.lock().unwrap() = Some(m);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn m() -> Mentah { let t = Some(0.5); Mentah { x: t, y: t, z: t, rz: t, ..Default::default() } }

    #[test] fn susunan_ps4() {
        let t = tata_bawaan(SONY);
        assert_eq!(susun(&Mentah { tombol: 0b10, ..m() }, &t).tombol, 0x1000);
        assert_eq!(susun(&Mentah { tombol: 1 << 4, ..m() }, &t).tombol, 0x100);
        assert_eq!(susun(&Mentah { tombol: 1 << 12, ..m() }, &t).tombol, 0x400);
    }
    #[test] fn hat_delapan_arah() {
        let h = |h| susun(&Mentah { hat: h, ..m() }, &vec![]).tombol;
        assert_eq!([h(Some(0)), h(Some(1)), h(Some(2)), h(Some(4)), h(Some(6)), h(Some(8)), h(None)], [1, 9, 8, 2, 4, 0, 0]);
    }
    #[test] fn arah_analog() {
        let s = susun(&Mentah { x: Some(1.0), y: Some(0.0), z: Some(0.0), rz: Some(1.0), ..Default::default() }, &vec![]);
        assert_eq!((s.lx, s.ly, s.rx, s.ry), (32767, 32767, -32768, -32768));
        let s = susun(&m(), &vec![]); assert_eq!((s.lx, s.ly, s.rx, s.ry), (0, 0, 0, 0));
    }
    #[test] fn pelatuk_digital_dan_analog() {
        let t = tata_bawaan(0x0079);
        assert_eq!(susun(&Mentah { tombol: 1 << 6, ..m() }, &t).lt, 255);
        assert_eq!(susun(&Mentah { rx: Some(0.5), ..m() }, &t).lt, 127);
        let tanpa_z = Mentah { z: None, rz: None, rx: Some(1.0), ry: Some(0.5), ..m() };
        assert_eq!((susun(&tanpa_z, &t).rx, susun(&tanpa_z, &t).lt), (32767, 0));
    }
    #[test] fn laporan_bluetooth_sony() {
        let mut l = [0u8; 78]; l[0] = 0x11; l[3..7].fill(128); l[7] = 0x28; l[8] = 0x01; l[10] = 255;
        let s = susun(&sony_bt(SONY, &l).unwrap(), &tata_bawaan(SONY));
        assert_eq!((s.tombol, s.lt, s.rt), (0x1100, 255, 0));
        let mut l = [0u8; 78]; l[0] = 0x31; l[2..6].fill(128); l[9] = 0x82; l[7] = 255;
        let s = susun(&sony_bt(SONY, &l).unwrap(), &tata_bawaan(SONY));
        assert_eq!((s.tombol, s.lt, s.rt), (0x8008, 0, 255));
        l[0] = 1; assert!(sony_bt(SONY, &l).is_none());
    }
    #[test] fn stik_virtual_dikenali() { assert!(buatan_vigem(r"USB\VID_045E&PID_028E\01")); assert!(!buatan_vigem(r"USB\VID_045E&PID_028E\5&1A2B3C4D&0&1")); }
}
