//! Essai de l'import TWIC sur le vrai site, dans une base temporaire :
//! `cargo run --release --example twic_probe [nombre de numéros, 1 par défaut]`.

use std::time::Instant;

use chess_db_lib::online::twic::{self, TwicRange};
use chess_db_lib::online::{Cancel, FetchError, Http, Job, Stage};
use chess_db_lib::storage::Database;

struct ProbeJob {
    http: Http,
    db: Database,
}

impl Job for ProbeJob {
    fn http(&self) -> &Http {
        &self.http
    }
    fn stage(&mut self, stage: Stage, current: u64, total: u64, label: &str) {
        println!("  {stage:?} {current}/{total} {label}");
    }
    fn download(&mut self, url: &str, accept: Option<&str>, limit: u64) -> Result<Vec<u8>, FetchError> {
        self.http.get_bytes(url, accept, limit, &mut |_, _| {}, &mut |w| println!("  attente {w:?}"))
    }
    fn source(&self, key: &str) -> Result<Option<String>, String> {
        self.db.import_source(key).map_err(|e| e.to_string())
    }
    fn import_lot(&mut self, pgn: &[u8], marks: &[(&str, &str)]) -> Result<u64, String> {
        let r = self.db.import_pgn_marked(pgn, |_| {}, marks).map_err(|e| e.to_string())?;
        println!("  {} parties ({} avec erreur), {} Ko", r.games, r.games_with_errors, pgn.len() / 1024);
        Ok(r.games)
    }
    fn skipped(&mut self, _: u64) {}
    fn known_urls(&self, urls: &[&str]) -> Result<std::collections::HashSet<String>, String> {
        self.db.known_urls(urls.iter().copied()).map_err(|e| e.to_string())
    }
}

fn main() {
    let count: u32 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(1);
    let http = Http::new(Cancel::new());
    let start = Instant::now();
    let info = twic::info(&http, twic::SITE, None).expect("page TWIC");
    println!(
        "dernier numéro {} ; page : {} numéros, du {} ({}) au {} ({}) ; {:?}",
        info.latest,
        info.issues.len(),
        info.issues.last().map_or(0, |i| i.number),
        info.issues.last().map_or("", |i| &i.date),
        info.issues.first().map_or(0, |i| i.number),
        info.issues.first().map_or("", |i| &i.date),
        start.elapsed()
    );
    let dir = tempfile::tempdir().unwrap();
    let mut job = ProbeJob { http: Http::new(Cancel::new()), db: Database::open(dir.path()).unwrap() };
    let start = Instant::now();
    twic::import(&mut job, twic::SITE, TwicRange::From { issue: info.latest + 1 - count }).unwrap();
    println!("{} parties en {:?}, marque {:?}", job.db.len(), start.elapsed(), job.db.import_source(twic::LAST_KEY).unwrap());
    let accents: Vec<String> = (0..job.db.len())
        .filter_map(|i| job.db.game(i).ok())
        .flat_map(|g| [g.header.white, g.header.black])
        .filter(|n| !n.is_ascii())
        .take(5)
        .collect();
    println!("noms non ASCII : {accents:?}");
}
