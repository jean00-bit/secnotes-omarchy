#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    notas_seguras_lib::crypto::harden_process();
    notas_seguras_lib::run();
}
