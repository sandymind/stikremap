//! Memutus stik Bluetooth supaya bisa tersambung ulang dalam keadaan sudah tersembunyi.
//! Browser hanya memeriksa izin saat stik tersambung, jadi menyembunyikan saja tidak cukup.
use std::{ffi::c_void, mem::{size_of, zeroed}, ptr::null_mut};
use windows_sys::Win32::{
    Devices::Bluetooth::{BluetoothFindFirstRadio, BluetoothFindNextRadio, BluetoothFindRadioClose, BLUETOOTH_FIND_RADIO_PARAMS},
    Foundation::{CloseHandle, GetLastError, HANDLE},
    System::IO::DeviceIoControl,
};

const PUTUSKAN: u32 = 0x0041_000C; // IOCTL_BTH_DISCONNECT_DEVICE

/// Alamat dari instance induk, misalnya BTHENUM\{..}_VID&..\7&1A2B3C4D&0&001122334455_C00000000.
pub fn alamat(induk: &str) -> Option<u64> {
    if !induk.to_uppercase().starts_with("BTHENUM\\") { return None; }
    let a = induk.rsplit('&').next()?.split('_').next()?;
    (a.len() == 12).then(|| u64::from_str_radix(a, 16).ok()).flatten().filter(|a| *a != 0)
}

/// Kode galat Windows bila semua adaptor Bluetooth menolak.
pub fn putuskan(alamat: u64) -> Result<(), u32> {
    unsafe {
        let p = BLUETOOTH_FIND_RADIO_PARAMS { dwSize: size_of::<BLUETOOTH_FIND_RADIO_PARAMS>() as u32 };
        let mut radio: HANDLE = zeroed();
        let cari = BluetoothFindFirstRadio(&p, &mut radio);
        if cari == zeroed() { return Err(GetLastError()); }
        let mut hasil;
        loop {
            let mut n = 0;
            let ok = DeviceIoControl(radio, PUTUSKAN, &alamat as *const u64 as *const c_void, 8, null_mut(), 0, &mut n, null_mut()) != 0;
            hasil = if ok { Ok(()) } else { Err(GetLastError()) };
            CloseHandle(radio);
            if ok || BluetoothFindNextRadio(cari, &mut radio) == 0 { break; }
        }
        BluetoothFindRadioClose(cari);
        hasil
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn alamat_dari_induk() {
        assert_eq!(alamat(r"BTHENUM\{00001124-0000-1000-8000-00805F9B34FB}_VID&0002054C_PID&09CC\7&1A2B3C4D&0&001122334455_C00000000"), Some(0x001122334455));
        assert_eq!(alamat(r"USB\VID_045E&PID_028E\5&1A2B3C4D&0&1"), None);
        assert_eq!(alamat(r"BTHENUM\rusak"), None);
    }
    /// Alamat palsu: membuktikan perintahnya sampai ke adaptor tanpa hak admin dan tanpa menyentuh stik.
    #[test] #[ignore] fn alamat_asing_ditolak() { let e = putuskan(0x02_00_00_00_00_01); println!("hasil {e:?}"); assert!(matches!(e, Err(c) if c != 5)); }
}
