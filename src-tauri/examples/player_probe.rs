//! Essai de l'import des parties d'un joueur sur les vrais sites, dans une base
//! temporaire : `cargo run --release --example player_probe -- lichess DrNykterstein 2026-01-01`
//! (site lichess|chesscom, pseudo, date de début). Importe, puis relance « depuis le
//! dernier import » (rien ne doit venir) et « depuis la date » (tout doit être écarté).

use std::collections::HashSet;
use std::time::Instant;

use chess_db_lib::online::player::{self, Period, PlayerImport, PlayerSite};
use chess_db_lib::online::{Cancel, FetchError, Http, Job, Stage};
use chess_db_lib::storage::Database;

struct ProbeJob {
    http: Http,
    db: Database,
    skipped: u64,
}

impl Job for ProbeJob {
    fn http(&self) -> &Http {
        &self.http
    }
    fn stage(&mut self, stage: Stage, current: u64, total: u64, label: &str) {
        if stage != Stage::Importing {
            println!("  {stage:?} {current}/{total} {label}");
        }
    }
    fn download(&mut self, url: &str, accept: Option<&str>, limit: u64) -> Result<Vec<u8>, FetchError> {
        self.http.get_bytes(url, accept, limit, &mut |_, _| {}, &mut |w| println!("  attente {w:?}"))
    }
    fn source(&self, key: &str) -> Result<Option<String>, String> {
        self.db.import_source(key).map_err(|e| e.to_string())
    }
    fn import_lot(&mut self, pgn: &[u8], marks: &[(&str, &str)]) -> Result<u64, String> {
        let r = self.db.import_pgn_marked(pgn, |_| {}, marks).map_err(|e| e.to_string())?;
        println!("  {} parties ({} avec erreur), marque {:?}", r.games, r.games_with_errors, marks);
        Ok(r.games)
    }
    fn skipped(&mut self, n: u64) {
        self.skipped += n;
    }
    fn known_urls(&self, urls: &[&str]) -> Result<HashSet<String>, String> {
        self.db.known_urls(urls.iter().copied()).map_err(|e| e.to_string())
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let site = if args.first().map(String::as_str) == Some("chesscom") { PlayerSite::ChessCom } else { PlayerSite::Lichess };
    let user = args.get(1).cloned().unwrap_or_else(|| "DrNykterstein".into());
    let date = args.get(2).cloned().unwrap_or_else(|| "2026-01-01".into());

    let http = Http::new(Cancel::new());
    match player::profile(&http, site, &user, None) {
        Ok(p) => println!("{p:?}"),
        Err(e) => println!("profil : {e}"),
    }
    let dir = tempfile::tempdir().unwrap();
    let mut job = ProbeJob { http, db: Database::open(dir.path()).unwrap(), skipped: 0 };
    for period in [Period::Since { date: date.clone() }, Period::Next, Period::Since { date }] {
        let options = PlayerImport { site, username: user.clone(), period: period.clone(), speeds: vec![], rated_only: false, clocks: true };
        let start = Instant::now();
        let r = player::import(&mut job, &options);
        println!("{period:?} : {r:?}, {} parties dans la base, {} écartées, {:?}", job.db.len(), job.skipped, start.elapsed());
    }
    if !job.db.is_empty() {
        let pgn = job.db.export_pgn(0).unwrap();
        println!("--- première partie ---\n{}", &pgn[..pgn.len().min(700)]);
    }
}
