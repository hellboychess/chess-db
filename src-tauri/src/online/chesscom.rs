//! Parties d'un joueur Chess.com (API publique) : liste des mois
//! (`/pub/player/{pseudo}/games/archives`), puis un mois par requête, en JSON
//! (cadence, règles, partie classée, fin de partie, PGN). Un mois = un lot. Les
//! requêtes vont l'une après l'autre, comme le demande Chess.com ; ses données sont
//! rafraîchies toutes les 12 à 24 heures.

use serde::Deserialize;

use super::player::{
    Fetched, PlayerImport, PlayerProfile, PlayerSite, Speed, SpeedStat, check_username, clean_pgn, date_ms,
    import_batch, period_start, player_error, tag_value,
};
use super::{FetchError, Http, Job, Stage};

pub const API: &str = "https://api.chess.com";
/// Tags retirés : position finale et lien vers la page de l'ouverture, propres à
/// chaque partie (ils grossiraient la table des valeurs de tags sans servir).
const DROP_TAGS: &[&str] = &["CurrentPosition", "ECOUrl"];

#[derive(Deserialize)]
struct Player {
    username: String,
    title: Option<String>,
    url: Option<String>,
    joined: Option<i64>,
    #[serde(default)]
    status: String,
}

#[derive(Deserialize, Default)]
struct Stats {
    chess_bullet: Option<Stat>,
    chess_blitz: Option<Stat>,
    chess_rapid: Option<Stat>,
    chess_daily: Option<Stat>,
}

#[derive(Deserialize)]
struct Stat {
    last: Option<Rating>,
    #[serde(default)]
    record: Record,
}

#[derive(Deserialize)]
struct Rating {
    rating: u32,
}

#[derive(Deserialize, Default)]
struct Record {
    #[serde(default)]
    win: u64,
    #[serde(default)]
    loss: u64,
    #[serde(default)]
    draw: u64,
}

pub fn profile(http: &Http, api: &str, username: &str) -> Result<PlayerProfile, String> {
    let url = format!("{api}/pub/player/{}", username.to_lowercase());
    let player: Player = http.get_json(&url, &mut |_| {}).map_err(player_error(username, &url))?;
    let stats_url = format!("{url}/stats");
    let stats: Stats = match http.get_json(&stats_url, &mut |_| {}) {
        Ok(s) => s,
        Err(FetchError::NotFound) => Stats::default(),
        Err(e) => return Err(e.message(&stats_url)),
    };
    let stat = |speed: Speed, s: Option<Stat>| {
        let s = s.unwrap_or(Stat { last: None, record: Record::default() });
        let games = s.record.win + s.record.loss + s.record.draw;
        SpeedStat { speed, games, rating: s.last.map(|r| r.rating).filter(|_| games > 0) }
    };
    Ok(PlayerProfile {
        site: PlayerSite::ChessCom,
        url: player.url.clone().unwrap_or_else(|| format!("https://www.chess.com/member/{}", player.username)),
        username: player.username,
        title: player.title,
        created: player.joined.map(|s| s * 1000),
        closed: player.status.starts_with("closed"),
        speeds: vec![
            stat(Speed::Bullet, stats.chess_bullet),
            stat(Speed::Blitz, stats.chess_blitz),
            stat(Speed::Rapid, stats.chess_rapid),
            stat(Speed::Correspondence, stats.chess_daily),
        ],
        last_imported: None,
    })
}

#[derive(Deserialize)]
struct Archives {
    archives: Vec<String>,
}

#[derive(Deserialize)]
struct Month {
    #[serde(default)]
    games: Vec<CcGame>,
}

#[derive(Deserialize)]
struct CcGame {
    #[serde(default)]
    url: String,
    #[serde(default)]
    pgn: String,
    /// Fin de la partie, en secondes depuis 1970.
    #[serde(default)]
    end_time: i64,
    #[serde(default)]
    rated: bool,
    #[serde(default)]
    time_class: String,
    #[serde(default)]
    time_control: String,
    #[serde(default)]
    rules: String,
}

impl CcGame {
    /// Cadence d'après Chess.com ; une partie « rapid » de 25 minutes estimées ou plus
    /// est comptée en longue, comme sur Lichess.
    fn speed(&self) -> Option<Speed> {
        match self.time_class.as_str() {
            "bullet" => Some(Speed::Bullet),
            "blitz" => Some(Speed::Blitz),
            "daily" => Some(Speed::Correspondence),
            "rapid" => {
                let mut parts = self.time_control.split('+').map(|p| p.parse::<u64>().ok());
                match (parts.next().flatten(), parts.next().flatten()) {
                    (Some(base), inc) if Speed::of_clock(base, inc.unwrap_or(0)) == Speed::Classical => {
                        Some(Speed::Classical)
                    }
                    _ => Some(Speed::Rapid),
                }
            }
            _ => None,
        }
    }
}

/// Année et mois d'une adresse d'archive (`…/games/2014/01`).
fn year_month(url: &str) -> Option<(i64, i64)> {
    let mut parts = url.trim_end_matches('/').rsplit('/');
    let m = parts.next()?.parse().ok()?;
    let y = parts.next()?.parse().ok()?;
    (1..=12).contains(&m).then_some((y, m))
}

/// Premier instant du mois suivant (millisecondes).
fn month_end_ms(y: i64, m: i64) -> i64 {
    let (y, m) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    date_ms(&format!("{y:04}-{m:02}-01")).unwrap_or(i64::MAX)
}

pub fn import(job: &mut impl Job, api: &str, options: &PlayerImport) -> Result<(), String> {
    let user = check_username(&options.username)?;
    let lower = user.to_lowercase();
    let key = PlayerSite::ChessCom.mark_key(user);
    let mut mark: Option<i64> = job.source(&key)?.and_then(|v| v.parse().ok());
    let start = period_start(&options.period, mark, user)?;

    job.stage(Stage::Listing, 0, 0, user);
    let url = format!("{api}/pub/player/{lower}/games/archives");
    let archives: Archives = job.json(&url).map_err(player_error(user, &url))?;
    let mut months: Vec<(i64, i64)> = archives
        .archives
        .iter()
        .filter_map(|u| year_month(u))
        .filter(|&(y, m)| month_end_ms(y, m) > start)
        .collect();
    months.sort_unstable();
    months.dedup();

    let total = months.len() as u64;
    for (k, (y, m)) in months.into_iter().enumerate() {
        if job.is_cancelled() {
            return Err(FetchError::Cancelled.message(api));
        }
        job.stage(Stage::Downloading, k as u64 + 1, total, &format!("{y:04}-{m:02}"));
        let url = format!("{api}/pub/player/{lower}/games/{y:04}/{m:02}");
        let month: Month = job.json(&url).map_err(player_error(user, &url))?;
        let last = month.games.iter().map(|g| g.end_time * 1000).max();
        let fetched = month
            .games
            .into_iter()
            .filter(|g| {
                g.rules == "chess"
                    && !g.pgn.is_empty()
                    && g.end_time * 1000 >= start
                    && (g.rated || !options.rated_only)
                    && g.speed().is_some_and(|s| options.wants(s))
            })
            .map(|g| {
                let mut urls = vec![g.url.clone()];
                if let Some(link) = tag_value(&g.pgn, "Link")
                    && link != g.url
                {
                    urls.push(link.to_owned());
                }
                urls.retain(|u| !u.is_empty());
                Fetched { urls, pgn: clean_pgn(&g.pgn, DROP_TAGS, options.clocks) }
            })
            .collect();
        let new_mark = match (mark, last) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        };
        // Mois vide : rien à noter.
        if let Some(new_mark) = new_mark {
            import_batch(job, fetched, &key, new_mark)?;
            mark = Some(new_mark);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::online::player::Period;
    use crate::online::tests::{TestJob, serve};

    fn game(id: u64, end: i64, class: &str, control: &str, rules: &str, rated: bool) -> serde_json::Value {
        let link = format!("https://www.chess.com/game/live/{id}");
        serde_json::json!({
            "url": link, "end_time": end, "time_class": class, "time_control": control,
            "rules": rules, "rated": rated,
            "pgn": format!("[Event \"Live Chess\"]\n[Site \"Chess.com\"]\n[White \"moi\"]\n[Black \"lui\"]\n[Result \"1-0\"]\n[CurrentPosition \"x\"]\n[ECOUrl \"y\"]\n[Link \"{link}\"]\n\n1. e4 {{[%clk 0:03:00]}} 1... e5 {{[%clk 0:02:59]}} 1-0\n"),
        })
    }

    fn month(games: Vec<serde_json::Value>) -> Vec<u8> {
        serde_json::json!({ "games": games }).to_string().into_bytes()
    }

    fn options(period: Period, speeds: Vec<Speed>) -> PlayerImport {
        PlayerImport { site: PlayerSite::ChessCom, username: "Moi".into(), period, speeds, rated_only: false, clocks: false }
    }

    #[test]
    fn months_filters_and_marks() {
        let dir = tempfile::tempdir().unwrap();
        let mut job = TestJob::new(dir.path());
        let (api, seen) = serve(vec![
            (200, vec![], br#"{"archives":["https://api.chess.com/pub/player/moi/games/2014/01","https://api.chess.com/pub/player/moi/games/2014/02"]}"#.to_vec()),
            (
                200,
                vec![],
                month(vec![
                    game(1, 1_389_052_479, "blitz", "180", "chess", true),
                    game(2, 1_389_052_500, "blitz", "180", "chess960", true),
                    game(3, 1_389_052_600, "bullet", "60", "chess", true),
                    game(4, 1_389_052_700, "rapid", "1800", "chess", false),
                ]),
            ),
            (200, vec![], month(vec![game(5, 1_391_300_000, "blitz", "300+2", "chess", true)])),
        ]);
        import(&mut job, &api, &options(Period::All, vec![Speed::Blitz, Speed::Classical])).unwrap();
        // 1 (blitz), 4 (rapid 30 min = longue), 5 (blitz) ; pas la Chess960 ni le bullet.
        assert_eq!(job.db.len(), 3);
        assert_eq!(job.db.import_source("chesscom:moi").unwrap().as_deref(), Some("1391300000000"));
        let pgn = job.db.export_pgn(0).unwrap();
        assert!(!pgn.contains("CurrentPosition") && !pgn.contains("ECOUrl") && !pgn.contains("%clk"), "{pgn}");
        assert!(pgn.contains("[Link \"https://www.chess.com/game/live/1\"]"));
        let seen = seen.lock().unwrap();
        assert!(seen[0].starts_with("GET /pub/player/moi/games/archives "));
        assert!(seen[2].starts_with("GET /pub/player/moi/games/2014/02 "));
        drop(seen);

        // Depuis le dernier import : seul février est relu ; la partie 5 (pas plus
        // récente que la marque) est écartée par sa date, la 6 est nouvelle.
        let (api, seen) = serve(vec![
            (200, vec![], br#"{"archives":["https://api.chess.com/pub/player/moi/games/2014/01","https://api.chess.com/pub/player/moi/games/2014/02"]}"#.to_vec()),
            (
                200,
                vec![],
                month(vec![
                    game(5, 1_391_300_000, "blitz", "300+2", "chess", true),
                    game(6, 1_391_400_000, "blitz", "300+2", "chess", true),
                ]),
            ),
        ]);
        import(&mut job, &api, &options(Period::Next, vec![])).unwrap();
        assert_eq!(job.db.len(), 4);
        assert_eq!(seen.lock().unwrap().len(), 2);
        assert_eq!(job.db.import_source("chesscom:moi").unwrap().as_deref(), Some("1391400000000"));

        // Une partie déjà présente (même lien) est laissée de côté.
        let (api, _) = serve(vec![
            (200, vec![], br#"{"archives":["https://api.chess.com/pub/player/moi/games/2014/02"]}"#.to_vec()),
            (200, vec![], month(vec![game(6, 1_391_400_000, "blitz", "300+2", "chess", true)])),
        ]);
        import(&mut job, &api, &options(Period::Since { date: "2014-02-01".into() }, vec![])).unwrap();
        assert_eq!(job.db.len(), 4);
        assert_eq!(job.skipped, 1);
    }

    #[test]
    fn unknown_player_and_profile() {
        let dir = tempfile::tempdir().unwrap();
        let mut job = TestJob::new(dir.path());
        let (api, _) = serve(vec![(404, vec![], vec![])]);
        let err = import(&mut job, &api, &options(Period::All, vec![])).unwrap_err();
        assert!(crate::i18n::is_msg(&err, "backend.cmd.onlinePlayerNotFound"), "{err}");

        let (api, seen) = serve(vec![
            (200, vec![], br#"{"username":"hikaru","title":"GM","joined":1389043258,"status":"premium","url":"https://www.chess.com/member/Hikaru"}"#.to_vec()),
            (200, vec![], br#"{"chess_bullet":{"last":{"rating":3394},"record":{"win":10,"loss":2,"draw":1}},"chess_daily":{"last":{"rating":2239},"record":{"win":0,"loss":0,"draw":0}}}"#.to_vec()),
        ]);
        let http = Http::new(crate::online::Cancel::new());
        let p = profile(&http, &api, "Hikaru").unwrap();
        assert!(seen.lock().unwrap()[0].starts_with("GET /pub/player/hikaru "));
        assert_eq!(p.created, Some(1_389_043_258_000));
        assert_eq!(p.speeds[0], SpeedStat { speed: Speed::Bullet, games: 13, rating: Some(3394) });
        assert_eq!(p.speeds[1], SpeedStat { speed: Speed::Blitz, games: 0, rating: None });
        assert_eq!(p.speeds[3], SpeedStat { speed: Speed::Correspondence, games: 0, rating: None });
        assert!(!p.closed);
    }

    #[test]
    fn archive_months() {
        assert_eq!(year_month("https://api.chess.com/pub/player/x/games/2014/01"), Some((2014, 1)));
        assert_eq!(year_month("https://api.chess.com/pub/player/x/games/2014/13"), None);
        assert_eq!(month_end_ms(2014, 12), date_ms("2015-01-01").unwrap());
    }
}
