//! Daftar stik seperti yang dilihat program baru tanpa izin HidHide, misalnya game atau browser.
use stik_remap::{baca, hid, id_slot};
fn main() {
    for s in 0..4 { if baca(s).is_some() { println!("slot {}: {:04X?}", s + 1, id_slot(s)); } }
    for i in hid::daftar() { println!("{} | {} | {:04X}:{:04X} | xinput={} virtual={} | {}", i.nama(), i.sambungan(), i.vid, i.pid, i.xinput, i.buatan, i.hid); }
}
