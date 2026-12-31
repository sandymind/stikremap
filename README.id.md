<div align="center">

<img src="assets/icon.png" width="88" alt="">

# StikRemap

**Tombol stik rusak? Pindahkan ke tombol lain.**<br>
Aplikasi Windows gratis untuk memperbaiki, mengonversi, dan menguji stik game.

<a href="https://github.com/sandymind/stikremap/releases/latest/download/StikRemap.exe"><img src="https://img.shields.io/badge/Unduh-Windows-3B82F6?style=for-the-badge" alt="Unduh untuk Windows" height="40"></a>

Windows 10/11 (64-bit) · satu file exe, tanpa instalasi · English dan Indonesia

[Read in English](README.md)

<img src="docs/layar.png" width="760" alt="Tab Uji hasil akhir: nilai tiap tombol, posisi analog, dan gambar stik yang menyala sesuai tombol">

</div>

## Yang bisa dilakukan

- **Memindahkan tombol rusak.** Misalnya LB mati, lalu tombol belakang yang mengirim L3 dijadikan LB. Kombinasi tombol juga bisa.
- **Mengonversi stik non-Xbox ke Xbox (XInput).** Untuk stik PS4, PS5, stik USB lama, atau stik Bluetooth yang terbaca sebagai DualShock 4.
- **Menguji stik.** Semua tombol, posisi analog, kebundaran, dan getaran.
- **Memeriksa drift analog**, lengkap dengan saran: cukup atur deadzone, dibersihkan, atau diganti.
- **Memberi tahu** saat stik tersambung atau terputus.
- **Memperbarui diri** dengan satu klik saat ada versi baru.

## Cara memasang

1. Unduh [StikRemap.exe](https://github.com/sandymind/stikremap/releases/latest/download/StikRemap.exe), taruh di folder biasa seperti Documents, lalu buka. Pengaturannya disimpan di folder yang sama.
2. Kalau drivernya belum ada, klik **Pasang driver** dan izinkan saat Windows bertanya. Tidak perlu mengunduh apa pun lagi.
3. Nyalakan ulang PC sekali.

StikRemap menyertakan pemasang asli dua driver: [ViGEmBus](https://github.com/nefarius/ViGEmBus) untuk membuat stik Xbox virtual (**wajib**), dan [HidHide](https://github.com/nefarius/HidHide) supaya game tidak melihat stik asli dan stik virtual sekaligus (**disarankan**). Kalau sudah terpasang, StikRemap memakai yang ada. Keduanya bisa dihapus kapan saja lewat Setelan Windows > Aplikasi.

Kalau muncul *"Windows protected your PC"*, klik **More info → Run anyway**. Exe ini belum memakai tanda tangan digital.

Aplikasi terbuka dalam bahasa Inggris. Untuk menggantinya, klik **Indonesia** di kanan atas.

## Game atau browser melihat dua stik?

Program yang sudah terbuka masih memegang stik aslinya. Sambungkan ulang stiknya setelah StikRemap aktif; untuk stik Bluetooth ada tombol **Putuskan Bluetooth stik ini**. Paling mudah: buka StikRemap lebih dulu, baru nyalakan stiknya.

## Batasan

- Windows hanya mendukung 4 stik Xbox sekaligus, termasuk stik virtual.
- Getaran game diteruskan ke stik mode Xbox saja, belum ke stik hasil konversi.
- Stik asli disembunyikan hanya selama StikRemap aktif, dan muncul lagi saat aplikasi ditutup.

## Membangun sendiri

Butuh [Rust](https://rustup.rs/) (MSVC) di Windows.

```powershell
cargo build --release
cargo test
```

`cargo run --example uji` menguji perbaikan tombol dari ujung ke ujung dengan stik virtual (butuh ViGEmBus).

## Perangkat lunak pihak ketiga

[ViGEmBus](https://github.com/nefarius/ViGEmBus) 1.22.0 ([BSD-3-Clause](assets/driver/LICENSE-ViGEmBus.txt)) dan [HidHide](https://github.com/nefarius/HidHide) 1.5.230 ([MIT](assets/driver/LICENSE-HidHide.txt)) buatan Nefarius Software Solutions e.U. disertakan tanpa diubah. StikRemap tidak berafiliasi dengan mereka.

---

Dibuat oleh **Sandy Mind** · [sandymind.my.id](http://sandymind.my.id/) · Dukung lewat [Saweria](https://saweria.co/sandymind)
