//! Dua bahasa: English (bawaan) dan Indonesia.
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

static INDONESIA: AtomicBool = AtomicBool::new(false);

pub fn atur(indonesia: bool) { INDONESIA.store(indonesia, Relaxed); }
pub fn indonesia() -> bool { INDONESIA.load(Relaxed) }

/// Teks tetap: `tl("English", "Indonesia")`.
pub fn tl(en: &'static str, id: &'static str) -> &'static str { if indonesia() { id } else { en } }

/// Teks berisi nilai, dengan tata tulis `format!` untuk tiap bahasa.
#[macro_export]
macro_rules! tr {
    ($en:literal, $id:literal $($sisa:tt)*) => { if $crate::bahasa::indonesia() { format!($id $($sisa)*) } else { format!($en $($sisa)*) } };
}
