//! Mesure de l'export PGN de toute une base (parties non supprimées), par lots de
//! 2 000 parties comme la commande `export_games`.
//!
//! Usage : cargo run --release --example export_bench -- <dossier_base> [fichier.pgn]
//!
//! La base n'est que lue. Affiche la durée, la taille et le CRC32 de la sortie (pour
//! vérifier qu'elle ne change pas d'un octet) ; l'écrit dans le fichier s'il est donné.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::time::Instant;

use chess_db_lib::storage::{Database, FLAG_DELETED};

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = args.next().expect("usage : export_bench <dossier_base> [fichier.pgn]");
    let out = args.next();
    let db = Database::open(&dir).expect("ouverture de la base");
    let ids: Vec<u64> = db.records().filter(|(_, r)| r.flags & FLAG_DELETED == 0).map(|(id, _)| id as u64).collect();
    println!("Base : {} parties, {} à exporter", db.len(), ids.len());
    let mut w = out.map(|p| BufWriter::with_capacity(1 << 20, File::create(p).expect("création du fichier")));
    let mut crc = crc32fast::Hasher::new();
    let mut bytes = 0u64;
    let t = Instant::now();
    let mut text = String::new();
    for (i, chunk) in ids.chunks(2000).enumerate() {
        text.clear();
        db.export_pgns(chunk, &mut text).map_err(|(id, e)| format!("partie {} : {e}", id + 1)).unwrap();
        crc.update(text.as_bytes());
        bytes += text.len() as u64;
        if let Some(w) = &mut w {
            w.write_all(text.as_bytes()).expect("écriture");
        }
        if i % 500 == 0 {
            eprintln!("  {} parties, {:.0} s", (i + 1) * 2000, t.elapsed().as_secs_f64());
        }
    }
    if let Some(mut w) = w {
        w.flush().unwrap();
        w.get_ref().sync_all().unwrap();
    }
    let s = t.elapsed().as_secs_f64();
    println!(
        "Export : {:.1} s, {:.2} Go, {:.1} Mo/s, CRC32 {:08x}",
        s,
        bytes as f64 / 1e9,
        bytes as f64 / 1e6 / s,
        crc.finalize()
    );
}
