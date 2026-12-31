#![windows_subsystem = "windows"]
mod panel;
mod tentang;
use eframe::egui::{self, Align, Color32, Layout, RichText, Stroke, Vec2};
use panel::{Kebundaran, BIRU, HIJAU};
use std::{collections::{HashMap, HashSet}, path::PathBuf, sync::{mpsc, Arc, Mutex}, time::{Duration, Instant}};
use stik_remap::{baca, beritahu::{Pantau, Pemberitahu}, bluetooth, drift::{Drift, Tahap, Tingkat}, getar, hid::{self, Hid, Info, Tata}, hidhide, id_slot, konfig::{self, Konfig, Profil}, mesin::{slot_kita, Mesin, Status, Sumber}, nama, pembaruan::{Keadaan, Pembaruan, BISA_JALAN, VERSI}, slot_terisi, Aturan, Stik, TOMBOL};

const MERAH: Color32 = Color32::from_rgb(214, 69, 65);
const URL_VIGEM: &str = "https://github.com/nefarius/ViGEmBus/releases/latest";
const URL_HIDHIDE: &str = "https://github.com/nefarius/HidHide/releases/latest";

struct Rekam { baris: usize, bit: u32 }

/// Urutan pertanyaan "Kenali tombol".
const LANGKAH: [(&str, &str); 13] = [
    ("A", "A (bawah, Silang)"), ("B", "B (kanan, Lingkaran)"), ("X", "X (kiri, Kotak)"), ("Y", "Y (atas, Segitiga)"),
    ("LB", "LB / L1"), ("RB", "RB / R1"), ("LT", "LT / L2"), ("RT", "RT / R2"), ("L3", "L3 (klik analog kiri)"), ("R3", "R3 (klik analog kanan)"),
    ("VIEW", "Select / Share"), ("MENU", "Start / Options"), ("HOME", "Home / PS"),
];
struct Kenali { langkah: usize, tata: Tata, dilepas: bool }

#[derive(Clone, PartialEq)]
enum Pilihan { X(u32), H(String) }

struct Baris { pilihan: Pilihan, info: Option<Info>, id: (u16, u16), stik: Option<Stik> }

impl Baris {
    fn kunci(&self) -> String { self.info.as_ref().map_or_else(|| format!("XINPUT:{:04X}:{:04X}", self.id.0, self.id.1), |i| i.hid.clone()) }
    fn nama(&self) -> String { self.info.as_ref().map_or_else(|| hid::model(self.id.0, self.id.1).unwrap_or("Stik Xbox").into(), Info::nama) }
    fn rincian(&self) -> String {
        let merek = self.info.as_ref().map_or_else(|| hid::merek(self.id.0).unwrap_or("Merek tidak dikenal").into(), Info::merek);
        let tiru = if hid::sering_ditiru(self.id.0, self.id.1) { " (bisa jadi merek lain)" } else { "" };
        let sambungan = self.info.as_ref().map_or("", |i| i.sambungan());
        let mode = if let Pilihan::X(s) = self.pilihan { format!("mode Xbox, slot {}", s + 1) } else { "mode HID".into() };
        [format!("{merek}{tiru}"), sambungan.into(), mode, format!("ID {:04X}:{:04X}", self.id.0, self.id.1)].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("  |  ")
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Tab { Perbaiki, Konversi, Uji }

/// Satu stik asli yang sedang diteruskan ke stik virtual, untuk perbaikan, konversi, atau keduanya.
struct Jalan { pilihan: Pilihan, nama: String, mesin: Mesin, sembunyi: Option<Vec<String>>, perbaiki: bool, konversi: bool,
    /// Stik tersambung sesudah disembunyikan, jadi tidak ada program yang sempat membukanya.
    bersih: bool,
    /// Alamat Bluetooth, bila stiknya bisa diputus dari sini.
    alamat: Option<u64>,
}

/// Satu stik sebagaimana dilihat game.
struct Terlihat { pilihan: Pilihan, judul: String, rincian: String, virt: bool, stik: Option<Stik> }

struct Aplikasi {
    file: PathBuf, konfig: Konfig, tersimpan: Konfig, ubah_terakhir: Instant,
    tentang: tentang::Tentang, pembaruan: Pembaruan,
    tab: Tab, jalan: Vec<Jalan>, sudah_otomatis: HashSet<String>,
    /// Stik otomatis yang disembunyikan lebih awal, dan apakah saat itu belum tersambung.
    pra: HashMap<String, bool>, uji: Option<Pilihan>, pernah_uji: u32,
    pilihan: Option<Pilihan>, slot_lama: [bool; 4], id_slot: [(u16, u16); 4], pernah: u32, rekam: Option<Rekam>, kenali: Option<Kenali>,
    pemindai: mpsc::Receiver<Vec<Info>>, perangkat: Vec<Info>, pembaca: Vec<Arc<Hid>>, pilih_perangkat: Option<String>,
    hasil_cek: Option<mpsc::Receiver<Result<String, String>>>, cek_lagi: Option<Instant>, tersembunyi: String, asing_sejak: Option<Instant>,
    ada_vigem: bool, ada_hidhide: bool, pesan: Option<String>, kabar: Option<String>,
    menutup: bool,
    lihat_keluar: bool, kebundaran: Option<Kebundaran>, drift: Option<Drift>,
    /// Salinan pengaturan untuk utas pemindai, yang tetap berjalan saat jendela di-minimize.
    untuk_notif: Arc<Mutex<Konfig>>,
    /// Slot yang sedang digetarkan, dan kapan harus berhenti.
    getar: Option<(u32, Option<Instant>)>,
}

impl Aplikasi {
    fn baru(ctx: &egui::Context, diperbarui: bool) -> Self {
        let file = konfig::lokasi();
        let (konfig, mut pesan) = konfig::muat(&file);
        let ada_hidhide = hidhide::cli().is_some();
        if ada_hidhide { if let Err(e) = hidhide::izinkan_diri() { pesan = Some(e); } }
        let (kirim, pemindai) = mpsc::channel();
        let untuk_notif = Arc::new(Mutex::new(konfig.clone()));
        let k = untuk_notif.clone();
        std::thread::spawn(move || {
            let mut lama = None;
            let i = ikon();
            let (mut pantau, mut notif) = (Pantau::default(), Pemberitahu::baru(&i.rgba, i.width as i32));
            loop {
                let kini = hid::daftar();
                let ubah = pantau.periksa(&kini);
                if !ubah.is_empty() { notif_stik(&mut notif, &k.lock().unwrap(), &ubah); }
                notif.layani();
                if lama.as_ref() != Some(&kini) { if kirim.send(kini.clone()).is_err() { break; } lama = Some(kini); }
                std::thread::sleep(Duration::from_secs(1));
            }
        });
        let mut a = Aplikasi {
            file, tersimpan: konfig.clone(), konfig, ubah_terakhir: Instant::now(), 
            tentang: tentang::Tentang::baru(ctx), pembaruan: Pembaruan::baru(),
            tab: Tab::Perbaiki, jalan: vec![], sudah_otomatis: HashSet::new(), pra: HashMap::new(), uji: None, pernah_uji: 0,
            pilihan: None, slot_lama: [false; 4], id_slot: [(0, 0); 4], pernah: 0, rekam: None, kenali: None,
            pemindai, perangkat: vec![], pembaca: vec![], pilih_perangkat: None,
            hasil_cek: None, cek_lagi: None, tersembunyi: String::new(), asing_sejak: None,
            ada_vigem: vigem_client::Client::connect().is_ok(), ada_hidhide, pesan, kabar: None,
            menutup: false, lihat_keluar: true, kebundaran: None, drift: None, untuk_notif, getar: None,
        };
        if diperbarui && a.pesan.is_none() { a.kabar = Some(format!("StikRemap sudah diperbarui ke versi {VERSI}.")); }
        if !a.konfig.otomatis.is_empty() {
            let ada: Vec<String> = hid::daftar().into_iter().map(|i| i.hid).collect();
            for id in a.konfig.otomatis.clone() { let belum = !ada.contains(&id); a.sembunyikan_awal(id, belum); }
        }
        a
    }

    /// Browser membuka stik begitu tersambung, jadi stik otomatis harus tersembunyi sebelum itu.
    fn sembunyikan_awal(&mut self, id: String, belum_tersambung: bool) {
        if !self.ada_hidhide || !self.ada_vigem || !self.konfig.sembunyikan_konversi { return; }
        match hidhide::sembunyikan(&[&id]) { Ok(()) => { self.pra.insert(id, belum_tersambung); } Err(e) => self.pesan = Some(e) }
    }

    fn batal_awal(&mut self, id: &str) {
        if self.pra.remove(id).is_some() { if let Err(e) = hidhide::tampilkan(&[id]) { self.pesan = Some(e); } }
        self.cek_lagi = Some(Instant::now());
    }

    fn profil(&mut self) -> &mut Profil { let i = self.konfig.pilih; &mut self.konfig.profil[i] }

    fn stik_xbox(&self) -> Vec<&Info> { self.perangkat.iter().filter(|p| p.xinput).collect() }

    /// Windows tidak menyebutkan perangkat mana yang mengisi sebuah slot, jadi hanya dipasangkan bila tidak ambigu.
    fn info_slot(&self, slot: u32, slot_asli: &[u32]) -> Option<Info> {
        let id = self.id_slot[slot as usize];
        let mut cocok = self.perangkat.iter().filter(|p| p.xinput && (p.vid, p.pid) == id);
        let satu = cocok.next()?;
        (cocok.next().is_none() && slot_asli.iter().filter(|s| self.id_slot[**s as usize] == id).count() == 1).then(|| satu.clone())
    }

    fn baris(&self) -> Vec<Baris> {
        let kita = slot_kita();
        let slot: Vec<u32> = (0..4).filter(|s| self.slot_lama[*s as usize] && !kita[*s as usize]).collect();
        let xbox = slot.iter().map(|s| Baris { pilihan: Pilihan::X(*s), info: self.info_slot(*s, &slot), id: self.id_slot[*s as usize], stik: baca(*s) });
        let lain = self.pembaca.iter().map(|h| Baris { pilihan: Pilihan::H(h.info.hid.clone()), info: Some(h.info.clone()), id: (h.info.vid, h.info.pid), stik: h.baca() });
        xbox.chain(lain).collect()
    }

    fn pembaca_terpilih(&self) -> Option<Arc<Hid>> {
        let Some(Pilihan::H(id)) = &self.pilihan else { return None };
        self.pembaca.iter().find(|h| h.info.hid == *id).cloned()
    }

    fn sasaran(&self) -> Option<Info> {
        match self.pilihan.as_ref()? {
            Pilihan::H(_) => self.pembaca_terpilih().map(|h| h.info.clone()),
            p => self.baris().into_iter().find(|b| b.pilihan == *p).and_then(|b| b.info).or_else(|| match self.stik_xbox()[..] {
                [satu] => Some(satu.clone()),
                ref banyak => banyak.iter().find(|i| Some(&i.hid) == self.pilih_perangkat.as_ref()).map(|i| (*i).clone()),
            }),
        }
    }

    fn perbaikan(&self) -> Option<&Jalan> { self.jalan.iter().find(|j| j.perbaiki) }
    fn cari_jalan(&self, p: &Pilihan) -> Option<usize> { self.jalan.iter().position(|j| j.pilihan == *p) }

    fn sembunyi(&self, i: &Info) -> bool { self.tersembunyi.contains(&format!("\"{}\"", i.hid.to_uppercase())) }

    fn judul(&self, b: &Baris) -> String {
        match self.konfig.julukan.get(&b.kunci()).filter(|j| !j.is_empty()) { Some(j) => format!("{j}  ({})", b.nama()), None => b.nama() }
    }

    fn sembunyikan(&mut self, i: &Info) -> Result<Vec<String>, String> {
        hidhide::sembunyikan(&i.untuk_disembunyikan())?;
        self.cek_lagi = Some(Instant::now());
        Ok(i.untuk_disembunyikan().into_iter().map(String::from).collect())
    }

    fn aktifkan(&mut self) {
        self.pesan = None;
        self.rekam = None;
        self.kenali = None;
        let Some(pilihan) = self.pilihan.clone() else { return };
        let aturan = self.profil().aturan.clone();
        if !aturan.iter().any(|a| a.dari != 0) { self.pesan = Some("Isi dulu tombol asal di bagian Pemindahan tombol.".into()); return; }
        let sumber = match (&pilihan, self.pembaca_terpilih()) { (Pilihan::X(s), _) => Sumber::XInput(*s), (_, Some(h)) => Sumber::Hid(h), _ => return };
        let ada = self.cari_jalan(&pilihan);
        let mut sembunyi = None;
        if self.profil().sembunyikan && self.ada_hidhide && ada.is_none_or(|i| self.jalan[i].sembunyi.is_none()) {
            let Some(i) = self.sasaran() else { self.pesan = Some("Pilih dulu stik yang akan disembunyikan di bagian 3.".into()); return; };
            match self.sembunyikan(&i) { Ok(d) => sembunyi = Some(d), Err(e) => { self.pesan = Some(e); return; } }
        }
        self.henti_getar();
        self.lihat_keluar = true;
        if let Some(i) = ada {
            // Stik yang sudah dikonversi cukup ditambahi aturan; stik virtualnya tetap satu.
            let j = &mut self.jalan[i];
            j.mesin.atur(&aturan);
            j.perbaiki = true;
            if sembunyi.is_some() { j.sembunyi = sembunyi; }
            return;
        }
        let alamat = self.pembaca_terpilih().and_then(|h| bluetooth::alamat(&h.info.induk));
        let nama = self.baris().iter().find(|b| b.pilihan == pilihan).map_or("stik".into(), |b| self.judul(b));
        self.jalan.push(Jalan { pilihan, nama, mesin: Mesin::mulai(sumber, aturan), sembunyi, perbaiki: true, konversi: false, bersih: false, alamat });
    }

    fn hentikan(&mut self) {
        self.henti_getar();
        let Some(i) = self.jalan.iter().position(|j| j.perbaiki) else { return };
        self.jalan[i].perbaiki = false;
        if self.jalan[i].konversi { self.jalan[i].mesin.atur(&[]); } else { self.lepas(i); }
    }

    fn konversi(&mut self, h: &Arc<Hid>) {
        self.pesan = None;
        self.sudah_otomatis.insert(h.info.hid.clone());
        let pilihan = Pilihan::H(h.info.hid.clone());
        if let Some(i) = self.cari_jalan(&pilihan) { self.jalan[i].konversi = true; return; }
        let bersih = self.pra.remove(&h.info.hid).unwrap_or(false);
        let mut sembunyi = None;
        if self.konfig.sembunyikan_konversi && self.ada_hidhide {
            match self.sembunyikan(&h.info) { Ok(d) => sembunyi = Some(d), Err(e) => { self.pesan = Some(e); return; } }
        }
        let nama = self.baris().iter().find(|b| b.pilihan == pilihan).map_or_else(|| h.info.nama(), |b| self.judul(b));
        self.henti_getar();
        self.jalan.push(Jalan { pilihan, nama, mesin: Mesin::mulai(Sumber::Hid(h.clone()), vec![]), sembunyi, perbaiki: false, konversi: true, bersih, alamat: bluetooth::alamat(&h.info.induk) });
    }

    fn henti_konversi(&mut self, p: &Pilihan) {
        let Some(i) = self.cari_jalan(p) else { return };
        self.jalan[i].konversi = false;
        if !self.jalan[i].perbaiki { self.lepas(i); }
    }

    fn henti_getar(&mut self) { if let Some((s, _)) = self.getar.take() { getar(s, 0, 0); } }

    fn lepas(&mut self, i: usize) {
        self.henti_getar();
        let j = self.jalan.remove(i);
        if let (true, Some(s)) = (self.pilihan.as_ref() == Some(&j.pilihan), j.mesin.slot_asli()) { self.pilihan = Some(Pilihan::X(s)); }
        drop(j.mesin);
        if let Some(d) = j.sembunyi { if let Err(e) = hidhide::tampilkan(&d.iter().map(String::as_str).collect::<Vec<_>>()) { self.pesan = Some(e); } }
        self.asing_sejak = None;
        self.cek_lagi = Some(Instant::now());
    }

    fn segarkan(&mut self) {
        while let Some((i, e)) = self.jalan.iter().enumerate().find_map(|(i, j)| if let Status::Gagal(e) = j.mesin.status() { Some((i, e)) } else { None }) {
            let nama = self.jalan[i].nama.clone();
            self.lepas(i);
            self.pesan = Some(format!("{nama}: {e}"));
        }
        for j in &mut self.jalan { if j.sembunyi.is_some() && j.mesin.status() == Status::StikTerputus { j.bersih = true; } }
        // Setelah dicolok ulang, stik Xbox bisa pindah slot.
        for i in 0..self.jalan.len() {
            let Some(s) = self.jalan[i].mesin.slot_asli().map(Pilihan::X).filter(|s| *s != self.jalan[i].pilihan) else { continue };
            let lama = std::mem::replace(&mut self.jalan[i].pilihan, s.clone());
            if self.pilihan.as_ref() == Some(&lama) { self.pilihan = Some(s); }
        }
        if self.getar.is_some_and(|(_, t)| t.is_some_and(|t| Instant::now() >= t)) { self.henti_getar(); }
        let slot = slot_terisi();
        if slot != self.slot_lama {
            self.slot_lama = slot;
            self.id_slot = [0, 1, 2, 3].map(|s| id_slot(s).unwrap_or_default());
            self.asing_sejak = None;
        }
        while let Ok(semua) = self.pemindai.try_recv() {
            // Stik virtual buatan ViGEm bukan stik yang bisa diperbaiki.
            self.perangkat = semua.into_iter().filter(|p| !p.buatan).collect();
            let lain: Vec<Info> = self.perangkat.iter().filter(|p| !p.xinput).cloned().collect();
            // Pembaca yang sedang dipakai mesin dipertahankan supaya bisa tersambung lagi.
            let jalan = &self.jalan;
            self.pembaca.retain(|h| { let ada = lain.contains(&h.info) || jalan.iter().any(|j| j.pilihan == Pilihan::H(h.info.hid.clone())); if !ada { h.tutup(); } ada });
            // Stik yang dicolok lagi boleh dikonversi otomatis lagi.
            let pergi: Vec<String> = self.sudah_otomatis.iter().filter(|id| !lain.iter().any(|i| i.hid == **id)).cloned().collect();
            for id in pergi {
                self.sudah_otomatis.remove(&id);
                if self.konfig.otomatis.contains(&id) && self.cari_jalan(&Pilihan::H(id.clone())).is_none() { self.sembunyikan_awal(id, true); }
            }
            for i in lain {
                if self.pembaca.iter().any(|h| h.info.hid == i.hid) { continue; }
                let tata = self.konfig.tata.get(&i.kunci_tata()).cloned().unwrap_or_else(|| hid::tata_bawaan(i.vid));
                self.pembaca.push(Hid::buka(i.clone(), tata));
            }
            self.cek_lagi = Some(Instant::now());
        }
        if self.ada_vigem && !self.konfig.otomatis.is_empty() {
            let baru = self.pembaca.iter().find(|h| self.konfig.otomatis.contains(&h.info.hid) && !self.sudah_otomatis.contains(&h.info.hid) && h.baca().is_some()).cloned();
            if let Some(h) = baru { self.konversi(&h); }
        }
        if self.ada_hidhide && self.hasil_cek.is_none() && self.cek_lagi.is_some_and(|t| Instant::now() >= t) {
            self.cek_lagi = None;
            let (kirim, terima) = mpsc::channel();
            std::thread::spawn(move || kirim.send(hidhide::tersembunyi()));
            self.hasil_cek = Some(terima);
        }
        if let Some(h) = self.hasil_cek.as_ref().and_then(|r| r.try_recv().ok()) {
            self.hasil_cek = None;
            match h { Ok(p) => self.tersembunyi = p, Err(e) => self.pesan = Some(e) }
        }
        if self.konfig != self.tersimpan && self.ubah_terakhir.elapsed() > Duration::from_millis(600) { self.simpan(); }
    }

    fn simpan(&mut self) {
        if let Err(e) = konfig::simpan(&self.file, &self.konfig) { self.pesan = Some(e); }
        self.tersimpan = self.konfig.clone();
        *self.untuk_notif.lock().unwrap() = self.konfig.clone();
    }

    fn proses_rekam(&mut self, bit: u32) {
        let Some(r) = &mut self.rekam else { return };
        r.bit |= bit;
        if bit == 0 && r.bit != 0 {
            let (i, b) = (r.baris, r.bit);
            self.rekam = None;
            if let Some(a) = self.profil().aturan.get_mut(i) { a.dari = b; }
        }
    }

    fn proses_kenali(&mut self) {
        let Some(h) = self.pembaca_terpilih() else { self.kenali = None; return };
        let Some(k) = &mut self.kenali else { return };
        let tombol = h.mentah().map_or(0, |m| m.tombol);
        if tombol == 0 { k.dilepas = true; }
        else if k.dilepas {
            k.dilepas = false;
            let nomor = tombol.trailing_zeros() as u8 + 1;
            if !k.tata.iter().any(|t| t.0 == nomor) {
                if let Some(t) = TOMBOL.iter().find(|t| t.0 == LANGKAH[k.langkah].0) { k.tata.push((nomor, t.1)); }
                k.langkah += 1;
            }
        }
        if k.langkah >= LANGKAH.len() {
            let tata = self.kenali.take().unwrap().tata;
            // Semua dilewati berarti tidak ada yang dikenali; susunan lama dipertahankan.
            if tata.is_empty() { return; }
            h.atur_tata(tata.clone());
            self.konfig.tata.insert(h.info.kunci_tata(), tata);
            self.pernah = 0;
        }
    }

    fn kepala(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("StikRemap").size(24.0).strong());
            for j in &self.jalan { status(ui, j); }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.checkbox(&mut self.konfig.gelap, "Gelap").changed() { ui.ctx().set_theme(tema(self.konfig.gelap)); }
                ui.checkbox(&mut self.konfig.notifikasi, "Notifikasi").on_hover_text("Beri tahu lewat Windows saat stik tersambung atau terputus, selama StikRemap terbuka");
                if ui.button("Tentang").clicked() { self.tentang.buka = true; }
                if let Keadaan::Tersedia(r) = self.pembaruan.keadaan() {
                    if ui.add(egui::Button::new(RichText::new(format!("Update {}", r.versi)).color(Color32::WHITE)).fill(BIRU)).clicked() { self.tentang.buka = true; }
                }
            });
        });
        let lama = self.tab;
        ui.horizontal(|ui| for (t, n) in [(Tab::Perbaiki, "1. Perbaiki tombol"), (Tab::Konversi, "2. Konversi ke Xbox"), (Tab::Uji, "3. Uji hasil akhir")] {
            ui.selectable_value(&mut self.tab, t, RichText::new(n).size(15.0));
        });
        if self.tab != lama {
            self.henti_getar();
            (self.rekam, self.kenali, self.drift) = (None, None, None);
            self.kebundaran = self.kebundaran.is_some().then(Kebundaran::default);
        }
        if let Some(k) = self.kabar.clone() { ui.horizontal(|ui| { ui.colored_label(HIJAU, k); if ui.small_button("Tutup kabar").clicked() { self.kabar = None; } }); }
        if let Some(p) = self.pesan.clone() {
            ui.horizontal_wrapped(|ui| { ui.colored_label(MERAH, p); if ui.small_button("Tutup").clicked() { self.pesan = None; } });
        }
        if !self.ada_vigem {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(MERAH, "ViGEmBus belum terpasang. Driver ini wajib untuk membuat stik virtual.");
                ui.hyperlink_to("Unduh", URL_VIGEM);
                if ui.small_button("Cek lagi").clicked() { self.ada_vigem = vigem_client::Client::connect().is_ok(); }
            });
        }
    }

    fn kepala_perbaikan(&mut self, ui: &mut egui::Ui, ada_stik: bool) {
        ui.horizontal(|ui| {
            ui.label("Profil");
            let k = &mut self.konfig;
            let lama = k.pilih;
            egui::ComboBox::from_id_salt("profil").width(170.0).selected_text(k.profil[k.pilih].nama.clone())
                .show_ui(ui, |ui| for i in 0..k.profil.len() { let n = k.profil[i].nama.clone(); ui.selectable_value(&mut k.pilih, i, n); });
            if ui.button("+ Baru").clicked() { k.profil.push(Profil::baru(format!("Stik {}", k.profil.len() + 1))); k.pilih = k.profil.len() - 1; }
            if ui.add_enabled(k.profil.len() > 1, egui::Button::new("Hapus")).clicked() { k.profil.remove(k.pilih); k.pilih = k.pilih.min(k.profil.len() - 1); }
            if k.pilih != lama { self.rekam = None; }
            ui.label("Nama");
            let nama = &mut self.profil().nama;
            ui.add(egui::TextEdit::singleline(nama).desired_width(150.0).char_limit(40));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let jalan = self.perbaikan().is_some();
                if tombol_utama(ui, jalan, "Aktifkan", jalan || (self.ada_vigem && ada_stik)) { if jalan { self.hentikan() } else { self.aktifkan() } }
            });
        });
    }

    fn daftar_stik(&mut self, ui: &mut egui::Ui, baris: &[Baris]) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("1. Stik yang tersambung ({})", baris.len())).size(16.0).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| if ui.button("Ulangi uji").clicked() { self.pernah = 0; });
        });
        if baris.is_empty() { ui.label("Belum ada stik. Colok lewat kabel atau dongle, atau sambungkan lewat Bluetooth."); }
        for b in baris {
            let kini = self.pilihan.as_ref() == Some(&b.pilihan);
            let judul = self.judul(b);
            kotak_stik(ui, kini, &judul, &b.rincian(), |ui| {
                if self.perbaikan().is_none() && !kini && ui.button("Pilih").clicked() {
                    self.henti_getar();
                    self.pilihan = Some(b.pilihan.clone());
                    self.drift = None;
                    self.kebundaran = self.kebundaran.is_some().then(Kebundaran::default);
                    (self.pernah, self.rekam, self.kenali) = (0, None, None);
                }
                tanda_tekan(ui, b.stik);
                if b.info.as_ref().is_some_and(|i| self.sembunyi(i)) { ui.weak("tersembunyi dari game"); }
            });
        }
    }

    fn bagian_kenali(&mut self, ui: &mut egui::Ui) {
        let Some(h) = self.pembaca_terpilih().filter(|_| self.perbaikan().is_none()) else { return };
        if let Some(k) = &mut self.kenali {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(BIRU, format!("Tekan {}  ({}/{})", LANGKAH[k.langkah].1, k.langkah + 1, LANGKAH.len()));
                if ui.button("Lewati (rusak atau tidak ada)").clicked() { k.langkah += 1; }
            });
            if ui.button("Batal").clicked() { self.kenali = None; }
            return;
        }
        ui.horizontal_wrapped(|ui| {
            let nomor: Vec<String> = (0..64).filter(|n| h.mentah().is_some_and(|m| m.tombol >> n & 1 == 1)).map(|n| (n + 1).to_string()).collect();
            if ui.button("Kenali tombol").on_hover_text("Pakai ini bila nama tombol yang menyala tidak sesuai").clicked() { self.kenali = Some(Kenali { langkah: 0, tata: vec![], dilepas: false }); }
            let kunci = h.info.kunci_tata();
            if self.konfig.tata.contains_key(&kunci) && ui.button("Kembali ke susunan bawaan").clicked() { self.konfig.tata.remove(&kunci); h.atur_tata(hid::tata_bawaan(h.info.vid)); }
            ui.weak(if nomor.is_empty() { "Tombol salah nama? Klik Kenali tombol.".into() } else { format!("Nomor tombol: {}", nomor.join(", ")) });
        });
    }

    fn bagian_stik(&mut self, ui: &mut egui::Ui, baris: &[Baris], asli: Option<Stik>, keluar: Option<Stik>) {
        self.daftar_stik(ui, baris);
        if let Some(b) = baris.iter().find(|b| Some(&b.pilihan) == self.pilihan.as_ref()) {
            ui.horizontal(|ui| {
                ui.label("Beri nama stik ini");
                let kunci = b.kunci();
                let mut teks = self.konfig.julukan.get(&kunci).cloned().unwrap_or_default();
                if ui.add(egui::TextEdit::singleline(&mut teks).hint_text("misalnya GameSir T4 Pro").desired_width(220.0).char_limit(40)).changed() {
                    if teks.is_empty() { self.konfig.julukan.remove(&kunci); } else { self.konfig.julukan.insert(kunci, teks); }
                }
            });
        }
        let lihat_keluar = keluar.is_some() && self.lihat_keluar;
        let Some(s) = (if lihat_keluar { keluar } else { asli }) else { return };
        let slot = match &self.pilihan { Some(Pilihan::X(s)) => Some(*s), _ => None };
        if keluar.is_some() {
            ui.horizontal(|ui| {
                ui.label("Tampilkan");
                ui.selectable_value(&mut self.lihat_keluar, true, "Yang diterima game");
                ui.selectable_value(&mut self.lihat_keluar, false, "Stik asli");
            });
        }
        self.panel_uji(ui, &s, (!lihat_keluar).then_some(self.pernah), slot);
        if !lihat_keluar { ui.weak("Tekan semua tombol satu per satu. Garis hijau: pernah terbaca. Tetap abu-abu setelah ditekan: kemungkinan rusak."); }
        self.bagian_kenali(ui);
    }

    fn panel_uji(&mut self, ui: &mut egui::Ui, s: &Stik, pernah: Option<u32>, slot: Option<u32>) {
        if let Some(k) = &mut self.kebundaran { k.catat(s); }
        if let Some(d) = &mut self.drift { d.catat(s, ui.input(|i| i.time)); }
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_width(400.0);
                panel::kartu(ui, s, pernah);
                panel::analog(ui, s, self.kebundaran.as_ref());
                ui.horizontal(|ui| {
                    let mut uji = self.kebundaran.is_some();
                    if ui.toggle_value(&mut uji, "Uji kebundaran").on_hover_text("Putar analog penuh beberapa kali. Makin kecil galatnya, makin baik.").changed() { self.kebundaran = uji.then(Kebundaran::default); }
                    if ui.button("Cek drift").on_hover_text("Periksa apakah analog bergeser sendiri saat dilepas").clicked() { self.drift = Some(Drift::default()); }
                    ui.add_enabled_ui(slot.is_some(), |ui| {
                        let mut mulai = None;
                        if ui.button("Getar 1 detik").clicked() { mulai = Some(Some(Instant::now() + Duration::from_secs(1))); }
                        let mut terus = self.getar.is_some_and(|(_, t)| t.is_none());
                        if ui.toggle_value(&mut terus, "Getar terus").changed() { if terus { mulai = Some(None); } else { self.henti_getar(); } }
                        if let (Some(s), Some(t)) = (slot, mulai) { getar(s, 255, 255); self.getar = Some((s, t)); }
                    }).response.on_disabled_hover_text("Getaran hanya untuk stik mode Xbox");
                });
            });
            panel::gambar(ui, s);
        });
        self.panel_drift(ui);
    }

    fn panel_drift(&mut self, ui: &mut egui::Ui) {
        let Some(d) = &mut self.drift else { return };
        let (mut tutup, mut ulang) = (false, false);
        let warna = if d.tahap == Tahap::Selesai { ui.visuals().widgets.noninteractive.bg_stroke } else { Stroke::new(1.5, BIRU) };
        egui::Frame::new().stroke(warna).corner_radius(8).inner_margin(8).show(ui, |ui| {
            match d.tahap {
                Tahap::Lepas => {
                    ui.label(RichText::new(format!("Cek drift 1/2: lepaskan kedua analog, jangan disentuh ({:.0})", d.sisa().ceil())).strong());
                    ui.weak("Mencatat posisi analog saat diam.");
                }
                Tahap::Gerakkan => {
                    let [l, r] = d.kembali();
                    ui.label(RichText::new(format!("Cek drift 2/2: dorong tiap analog sampai mentok, lalu lepaskan. L {l}/{n}, R {r}/{n}", n = stik_remap::drift::ULANG)).strong());
                    ui.weak("Dorong ke arah yang berbeda-beda. Setelah dilepas, tunggu angkanya bertambah.");
                    ui.horizontal(|ui| {
                        if ui.button("Lihat hasil sekarang").clicked() { d.akhiri(); }
                        tutup = ui.button("Batal").clicked();
                    });
                }
                Tahap::Selesai => {
                    for (nama, h) in ["Analog L", "Analog R"].iter().zip(d.hasil()) {
                        let warna = match h.tingkat { Tingkat::Normal => HIJAU, Tingkat::Ringan => BIRU, _ => MERAH };
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("{nama}: {}", h.judul())).strong().color(warna));
                            ui.weak(format!("geser {:.0}%, goyang {:.0}%{}", h.pusat * 100.0, h.goyang * 100.0, if h.kembali == 0 { ", belum didorong" } else { "" }));
                        });
                        ui.label(h.saran());
                    }
                    ui.weak("Kalau analog tersentuh saat tahap 1, ulangi. Sebagian stik punya deadzone bawaan yang menutupi drift kecil.");
                    ui.horizontal(|ui| { ulang = ui.button("Ulangi cek").clicked(); tutup = ui.button("Tutup hasil").clicked(); });
                }
            }
        });
        if tutup { self.drift = None; } else if ulang { self.drift = Some(Drift::default()); }
    }

    fn tab_konversi(&mut self, ui: &mut egui::Ui, baris: &[Baris]) {
        ui.label(RichText::new("Ubah stik non-Xbox menjadi stik Xbox (XInput)").size(16.0).strong());
        ui.weak("Untuk stik PS4, PS5, stik USB lama, atau stik yang lewat Bluetooth terbaca sebagai DualShock 4, seperti GameSir Nova Lite 2.");
        let mut ada = false;
        for b in baris {
            let Pilihan::H(id) = &b.pilihan else { continue };
            ada = true;
            let kini = self.cari_jalan(&b.pilihan).filter(|i| self.jalan[*i].konversi);
            let judul = self.judul(b);
            kotak_stik(ui, kini.is_some(), &judul, &b.rincian(), |ui| {
                if tombol_utama(ui, kini.is_some(), "Konversi", kini.is_some() || self.ada_vigem) {
                    if kini.is_some() { self.henti_konversi(&b.pilihan); }
                    else if let Some(h) = self.pembaca.iter().find(|h| h.info.hid == *id).cloned() { self.konversi(&h); }
                }
                let mut oto = self.konfig.otomatis.contains(id);
                if ui.checkbox(&mut oto, "Otomatis").on_hover_text("Langsung dikonversi setiap stik ini tersambung selama StikRemap terbuka").changed() {
                    if oto { self.konfig.otomatis.insert(id.clone()); } else { self.konfig.otomatis.remove(id); self.batal_awal(id); }
                }
                tanda_tekan(ui, b.stik);
            });
            if let Some(j) = self.cari_jalan(&b.pilihan).map(|i| &self.jalan[i]) {
                ui.horizontal(|ui| {
                    status(ui, j);
                    if j.perbaiki { ui.label("Perbaikan tombol dari tab 1 ikut dipakai."); }
                });
                if let Some(e) = saran_sambung(ui, j) { self.pesan = Some(e); }
            }
        }
        if !ada { ui.label("Belum ada stik non-Xbox yang tersambung. Nyalakan stik lewat Bluetooth, atau colok lewat USB."); }
        for b in baris.iter().filter(|b| matches!(b.pilihan, Pilihan::X(_))) { ui.weak(format!("{} sudah mode Xbox, tidak perlu dikonversi.", self.judul(b))); }
        ui.separator();
        ui.add_enabled(self.ada_hidhide, egui::Checkbox::new(&mut self.konfig.sembunyikan_konversi, "Sembunyikan stik asli selama dikonversi, supaya game hanya melihat satu stik"));
        if !self.ada_hidhide { ui.horizontal(|ui| { ui.label("HidHide belum terpasang, jadi game bisa melihat dua stik."); ui.hyperlink_to("Unduh", URL_HIDHIDE); }); }
        ui.weak("Paling mudah: centang Otomatis, buka StikRemap lebih dulu, baru nyalakan stiknya. Game langsung melihat satu stik saja.");
        ui.weak("Nama tombol tertukar? Pilih stiknya di tab 1, lalu klik Kenali tombol. Hasilnya juga dipakai di sini.");
    }

    /// Semua stik yang tidak disembunyikan, termasuk stik virtual.
    fn terlihat(&self, baris: &[Baris]) -> (Vec<Terlihat>, Vec<String>) {
        let mut hasil = Vec::new();
        for j in &self.jalan {
            let Some(s) = j.mesin.slot_virtual() else { continue };
            let guna = [(j.perbaiki, "perbaikan tombol"), (j.konversi, "konversi ke Xbox")].iter().filter(|g| g.0).map(|g| g.1).collect::<Vec<_>>().join(" + ");
            hasil.push(Terlihat { pilihan: Pilihan::X(s), judul: format!("Stik Xbox virtual dari {}", j.nama), rincian: format!("{guna}  |  mode Xbox, slot {}", s + 1), virt: true, stik: baca(s) });
        }
        let mut sembunyi = Vec::new();
        for b in baris {
            let judul = self.judul(b);
            if b.info.as_ref().is_some_and(|i| self.sembunyi(i)) || self.cari_jalan(&b.pilihan).is_some_and(|i| self.jalan[i].sembunyi.is_some()) { sembunyi.push(judul); continue; }
            let catatan = if matches!(b.pilihan, Pilihan::H(_)) { "  |  tidak dikenali game yang hanya mendukung Xbox" } else { "" };
            hasil.push(Terlihat { pilihan: b.pilihan.clone(), judul, rincian: b.rincian() + catatan, virt: false, stik: b.stik });
        }
        (hasil, sembunyi)
    }

    fn tab_uji(&mut self, ui: &mut egui::Ui, baris: &[Baris]) {
        let (semua, sembunyi) = self.terlihat(baris);
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("Yang terbaca oleh game ({})", semua.len())).size(16.0).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| if ui.button("Ulangi uji").clicked() { self.pernah_uji = 0; });
        });
        if !semua.iter().any(|t| Some(&t.pilihan) == self.uji.as_ref()) { self.uji = semua.first().map(|t| t.pilihan.clone()); self.pernah_uji = 0; }
        if semua.is_empty() { ui.label("Belum ada stik yang terbaca oleh game."); }
        for t in &semua {
            let kini = self.uji.as_ref() == Some(&t.pilihan);
            kotak_stik(ui, kini, &t.judul, &t.rincian, |ui| {
                if !kini && ui.button("Pilih").clicked() {
                    self.henti_getar();
                    self.uji = Some(t.pilihan.clone());
                    self.pernah_uji = 0;
                    self.drift = None;
                    self.kebundaran = self.kebundaran.is_some().then(Kebundaran::default);
                }
                tanda_tekan(ui, t.stik);
            });
        }
        if !sembunyi.is_empty() { ui.weak(format!("Disembunyikan dari game: {}", sembunyi.join(", "))); }
        for j in &self.jalan { if let Some(e) = saran_sambung(ui, j) { self.pesan = Some(e); } }
        if semua.iter().any(|t| t.virt) && self.jalan.iter().any(|j| j.sembunyi.is_none()) {
            ui.colored_label(MERAH, "Stik asli ikut terlihat, jadi game bisa menerima tombol dua kali. Nyalakan opsi Sembunyikan stik asli.");
        }
        let Some((t, s)) = semua.iter().find(|t| Some(&t.pilihan) == self.uji.as_ref()).and_then(|t| Some((t, t.stik?))) else { return };
        self.pernah_uji |= s.bit();
        // Getaran hanya bisa diteruskan ke stik asli yang mode Xbox.
        let slot = match t.pilihan { Pilihan::X(s) if !self.jalan.iter().any(|j| j.mesin.slot_virtual() == Some(s) && j.mesin.slot_asli().is_none()) => Some(s), _ => None };
        ui.separator();
        self.panel_uji(ui, &s, Some(self.pernah_uji), slot);
        ui.weak("Tekan semua tombol satu per satu. Garis hijau: pernah terbaca.");
    }

    fn bagian_mapping(&mut self, ui: &mut egui::Ui, ada_stik: bool) {
        ui.label(RichText::new("2. Pemindahan tombol").size(16.0).strong());
        ui.weak("Kiri: tombol sehat yang akan Anda tekan. Kanan: tombol yang diterima game.");
        let rekam = self.rekam.as_ref().map(|r| (r.baris, r.bit));
        let (mut hapus, mut mulai) = (None, None);
        for (i, a) in self.profil().aturan.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                let teks = if a.dari == 0 { "(pilih)".into() } else { nama(a.dari) };
                egui::ComboBox::from_id_salt(("dari", i)).width(130.0).selected_text(teks)
                    .show_ui(ui, |ui| for (n, b) in TOMBOL { ui.selectable_value(&mut a.dari, b, n); });
                match rekam {
                    Some((r, b)) if r == i => {
                        let t = if b == 0 { "Tekan tombol di stik...".into() } else { nama(b) };
                        if ui.button(RichText::new(t).color(BIRU)).clicked() { mulai = Some(None); }
                    }
                    _ => if ui.add_enabled(ada_stik, egui::Button::new("Rekam")).on_hover_text("Tekan satu tombol atau kombinasi di stik").clicked() { mulai = Some(Some(i)); }
                }
                ui.label("menjadi");
                let teks = if a.ke == 0 { "(matikan)".into() } else { nama(a.ke) };
                egui::ComboBox::from_id_salt(("ke", i)).width(110.0).selected_text(teks).show_ui(ui, |ui| {
                    ui.selectable_value(&mut a.ke, 0, "(matikan)");
                    for (n, b) in TOMBOL { ui.selectable_value(&mut a.ke, b, n); }
                });
                if ui.button("Hapus").clicked() { hapus = Some(i); }
            });
        }
        if let Some(i) = hapus { self.profil().aturan.remove(i); self.rekam = None; }
        if let Some(m) = mulai { self.rekam = m.map(|baris| Rekam { baris, bit: 0 }); }
        if ui.button("+ Tambah").clicked() { self.profil().aturan.push(Aturan::default()); }
    }

    fn bagian_sembunyi(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("3. Sembunyikan stik asli").size(16.0).strong());
        if !self.ada_hidhide {
            ui.horizontal_wrapped(|ui| {
                ui.label("HidHide belum terpasang, jadi game bisa melihat dua stik.");
                ui.hyperlink_to("Unduh", URL_HIDHIDE);
                if ui.small_button("Cek lagi").clicked() { self.ada_hidhide = hidhide::cli().is_some(); self.cek_lagi = Some(Instant::now()); }
            });
            return;
        }
        let diam = self.perbaikan().is_none();
        ui.add_enabled_ui(diam, |ui| {
            ui.checkbox(&mut self.profil().sembunyikan, "Sembunyikan stik asli selama aktif, supaya game hanya melihat satu stik");
            let xbox: Vec<Info> = self.stik_xbox().into_iter().cloned().collect();
            if xbox.len() > 1 && matches!(self.pilihan, Some(Pilihan::X(_))) && self.profil().sembunyikan {
                ui.label("Ada beberapa stik Xbox. Pilih yang rusak:");
                for i in xbox { ui.radio_value(&mut self.pilih_perangkat, Some(i.hid.clone()), format!("{}  {}", self.konfig.julukan.get(&i.hid).cloned().unwrap_or_else(|| i.nama()), i.induk)); }
            }
        });
        if diam {
            let mut buka = None;
            for i in self.perangkat.iter().filter(|i| self.sembunyi(i) && !self.jalan.iter().any(|j| j.sembunyi.as_ref().is_some_and(|d| d.contains(&i.hid)))) {
                ui.horizontal(|ui| { ui.label(format!("{} masih tersembunyi dari game.", i.nama())); if ui.button("Tampilkan lagi").clicked() { buka = Some(i.clone()); } });
            }
            if let Some(i) = buka { if let Err(e) = hidhide::tampilkan(&i.untuk_disembunyikan()) { self.pesan = Some(e); } self.cek_lagi = Some(Instant::now()); }
            if self.slot_lama.iter().zip(slot_kita()).filter(|(isi, kita)| **isi && !kita).count() > self.stik_xbox().len() {
                // Beri waktu, karena Windows memperbarui kedua daftar tidak bersamaan.
                if self.asing_sejak.get_or_insert_with(Instant::now).elapsed() > Duration::from_secs(4) {
                    ui.colored_label(MERAH, "Terdeteksi stik virtual dari aplikasi lain, misalnya stik-remap.exe versi lama. Tutup dulu aplikasi itu.");
                }
            } else { self.asing_sejak = None; }
        } else if self.perbaikan().is_some_and(|j| j.sembunyi.is_some()) {
            ui.weak("Game atau browser yang sudah terbuka perlu dibuka ulang, atau cabut lalu colok lagi stiknya.");
        }
    }
}

fn notif_stik(n: &mut Pemberitahu, k: &Konfig, ubah: &[(Info, bool)]) {
    if !k.notifikasi { return; }
    let sebut = |i: &Info| format!("{} ({})", k.julukan.get(&i.hid).filter(|j| !j.is_empty()).cloned().unwrap_or_else(|| i.nama()), i.sambungan());
    let isi = ubah.iter().map(|(i, ada)| if ubah.len() > 1 { format!("{}: {}", if *ada { "Tersambung" } else { "Terputus" }, sebut(i)) } else { sebut(i) }).collect::<Vec<_>>().join("\n");
    n.tampilkan(match ubah { [(_, true)] => "Stik tersambung", [(_, false)] => "Stik terputus", _ => "Stik berubah" }, &isi);
}

fn status(ui: &mut egui::Ui, j: &Jalan) {
    let (teks, warna) = match j.mesin.status() {
        Status::Aktif => ("Aktif", HIJAU),
        Status::StikTerputus => ("Terputus, sambungkan lagi", MERAH),
        _ => ("Menyiapkan...", BIRU),
    };
    ui.label(RichText::new(format!("{}: {teks}", j.nama)).color(warna));
}

/// Mengembalikan pesan galat bila stik gagal diputus.
fn saran_sambung(ui: &mut egui::Ui, j: &Jalan) -> Option<String> {
    j.sembunyi.as_ref()?;
    let status = j.mesin.status();
    if status == Status::StikTerputus {
        ui.colored_label(BIRU, if j.alamat.is_some() { format!("Sekarang tekan tombol Home di {} untuk menyambungkannya lagi.", j.nama) } else { format!("Sekarang colok lagi {}.", j.nama) });
    }
    if j.bersih || status != Status::Aktif { return None; }
    let mut galat = None;
    egui::Frame::new().stroke(Stroke::new(1.5, MERAH)).corner_radius(8).inner_margin(8).show(ui, |ui| {
        ui.label(RichText::new(format!("Satu langkah lagi: sambungkan ulang {}", j.nama)).strong());
        ui.label("Tanpa ini, Chrome atau game yang sudah terbuka masih membaca stik aslinya, jadi terlihat dobel.");
        match j.alamat {
            Some(a) => if ui.button("Putuskan Bluetooth stik ini").clicked() {
                if let Err(e) = bluetooth::putuskan(a) { galat = Some(format!("Stik gagal diputus (kode {e}). Matikan stiknya secara manual, lalu nyalakan lagi.")); }
            },
            None => { ui.label("Cabut stiknya, tunggu sebentar, lalu colok lagi."); }
        }
    });
    galat
}

fn tombol_utama(ui: &mut egui::Ui, jalan: bool, mulai: &str, boleh: bool) -> bool {
    let (t, w) = if jalan { ("Hentikan", MERAH) } else { (mulai, BIRU) };
    ui.add_enabled(boleh, egui::Button::new(RichText::new(t).size(16.0).color(Color32::WHITE)).fill(w).min_size(Vec2::new(110.0, 32.0))).clicked()
}

fn tanda_tekan(ui: &mut egui::Ui, s: Option<Stik>) {
    match s { None => { ui.colored_label(MERAH, "tidak terbaca"); } Some(s) if s.bit() != 0 => { ui.colored_label(BIRU, "ditekan"); } _ => {} }
}

fn kotak_stik(ui: &mut egui::Ui, kini: bool, judul: &str, rincian: &str, kanan: impl FnOnce(&mut egui::Ui)) {
    let bingkai = if kini { Stroke::new(1.5, BIRU) } else { ui.visuals().widgets.noninteractive.bg_stroke };
    egui::Frame::new().stroke(bingkai).corner_radius(8).inner_margin(8).show(ui, |ui| ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(judul).strong());
            ui.weak(rincian);
        });
        ui.with_layout(Layout::right_to_left(Align::Center), kanan);
    }));
}

fn tema(gelap: bool) -> egui::Theme { if gelap { egui::Theme::Dark } else { egui::Theme::Light } }

impl eframe::App for Aplikasi {
    /// Tetap dipanggil saat jendela di-minimize, supaya konversi otomatis tidak berhenti bekerja.
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.segarkan();
        // Stik dilepas rapi lewat on_exit; versi baru menunggu sampai proses ini selesai.
        if self.pembaruan.keadaan() == Keadaan::SiapUlang && !self.menutup && self.pembaruan.buka_ulang() {
            self.menutup = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ctx.request_repaint_after(Duration::from_millis(200));
    }

    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let baris = self.baris();
        if self.perbaikan().is_none() && !baris.iter().any(|b| Some(&b.pilihan) == self.pilihan.as_ref()) {
            self.pilihan = baris.first().map(|b| b.pilihan.clone());
            (self.pernah, self.rekam, self.kenali) = (0, None, None);
        }
        let ada_stik = !baris.is_empty();
        let asli = baris.iter().find(|b| Some(&b.pilihan) == self.pilihan.as_ref()).and_then(|b| b.stik);
        let keluar = self.pilihan.as_ref().and_then(|p| self.cari_jalan(p)).and_then(|i| self.jalan[i].mesin.slot_virtual()).and_then(baca);
        let bit = asli.map_or(0, |s| s.bit());
        self.pernah |= bit;
        let sebelum = self.konfig.clone();
        if self.kenali.is_some() { self.proses_kenali(); } else { self.proses_rekam(bit); }
        egui::CentralPanel::default().show(ui, |ui| egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            self.kepala(ui);
            ui.separator();
            match self.tab {
                Tab::Perbaiki => {
                    self.kepala_perbaikan(ui, ada_stik);
                    self.bagian_stik(ui, &baris, asli, keluar);
                    ui.separator();
                    self.bagian_mapping(ui, ada_stik);
                    ui.separator();
                    self.bagian_sembunyi(ui);
                }
                Tab::Konversi => self.tab_konversi(ui, &baris),
                Tab::Uji => self.tab_uji(ui, &baris),
            }
        }));
        self.tentang.tampil(ui.ctx(), &self.pembaruan);
        if sebelum != self.konfig { self.ubah_terakhir = Instant::now(); }
        if let Some(j) = self.perbaikan() { j.mesin.atur(&self.konfig.profil[self.konfig.pilih].aturan); }
        ui.ctx().request_repaint_after(Duration::from_millis(16));
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        while !self.jalan.is_empty() { self.lepas(0); }
        for id in self.pra.keys().cloned().collect::<Vec<_>>() { self.batal_awal(&id); }
        if self.konfig != self.tersimpan { self.simpan(); }
    }
}

#[link(name = "kernel32", kind = "raw-dylib")]
extern "system" { fn CreateMutexW(a: *const u8, milik: i32, nama: *const u16) -> isize; fn GetLastError() -> u32; fn CloseHandle(h: isize) -> i32; }
#[link(name = "user32", kind = "raw-dylib")]
extern "system" { fn MessageBoxW(h: isize, teks: *const u16, judul: *const u16, jenis: u32) -> i32; }

fn utf16(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
fn kotak(teks: &str) { unsafe { MessageBoxW(0, utf16(teks).as_ptr(), utf16("StikRemap").as_ptr(), 0x40) }; }

fn ikon() -> egui::IconData {
    let g = image::load_from_memory(tentang::IKON).expect("ikon").resize(64, 64, image::imageops::FilterType::Lanczos3).to_rgba8();
    egui::IconData { width: g.width(), height: g.height(), rgba: g.into_raw() }
}

/// Setelah update, versi lama diberi waktu untuk melepas stik dan keluar.
fn satu_satunya(tunggu: bool) -> bool {
    for _ in 0..if tunggu { 120 } else { 1 } {
        unsafe {
            let h = CreateMutexW(std::ptr::null(), 0, utf16("StikRemap-tunggal").as_ptr());
            if GetLastError() != 183 { return true; }
            CloseHandle(h);
        }
        if tunggu { std::thread::sleep(Duration::from_millis(250)); }
    }
    false
}

fn main() {
    let arg = std::env::args().nth(1).unwrap_or_default();
    if arg == "--check-start" { std::process::exit(BISA_JALAN); }
    let diperbarui = arg == "--updated";
    if !satu_satunya(diperbarui) { kotak("StikRemap sudah terbuka."); return; }
    let opsi = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([830.0, 840.0]).with_min_inner_size([810.0, 420.0]).with_icon(ikon()),
        ..Default::default()
    };
    let hasil = eframe::run_native("StikRemap", opsi, Box::new(|cc| {
        cc.egui_ctx.all_styles_mut(|s| {
            s.spacing.item_spacing = Vec2::new(8.0, 8.0);
            s.spacing.button_padding = Vec2::new(10.0, 5.0);
        });
        let a = Aplikasi::baru(&cc.egui_ctx, diperbarui);
        cc.egui_ctx.set_theme(tema(a.konfig.gelap));
        Ok(Box::new(a))
    }));
    if let Err(e) = hasil { kotak(&format!("StikRemap gagal dibuka: {e}")); }
}
