//! Parties d'un joueur Lichess : `GET /api/games/user/{pseudo}` en NDJSON
//! (`pgnInJson=true`), des plus anciennes aux plus récentes (`sort=dateAsc`), par
//! paquets de [`PAGE`] parties à partir de `since` (instant de création de la partie,
//! en millisecondes). Un paquet = un lot ; le suivant repart après la dernière partie.
//! Sans compte, Lichess envoie une vingtaine de parties par seconde.

use std::collections::HashMap;

use serde::Deserialize;

use super::player::{
    Fetched, PlayerImport, PlayerProfile, PlayerSite, Speed, SpeedStat, check_username, clean_pgn, import_batch,
    period_start, player_error,
};
use super::{FetchError, Http, Job, MAX_BODY, Stage};

pub const SITE: &str = "https://lichess.org";
/// Parties par requête : une quinzaine de secondes de téléchargement.
pub const PAGE: usize = 300;
/// Tags retirés : GameId répète l'adresse de la partie (Site).
const DROP_TAGS: &[&str] = &["GameId"];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct User {
    username: String,
    title: Option<String>,
    url: Option<String>,
    created_at: Option<i64>,
    #[serde(default)]
    disabled: bool,
    #[serde(default)]
    tos_violation: bool,
    #[serde(default)]
    perfs: HashMap<String, Perf>,
}

#[derive(Deserialize)]
struct Perf {
    #[serde(default)]
    games: u64,
    rating: Option<u32>,
}

pub fn profile(http: &Http, site: &str, username: &str) -> Result<PlayerProfile, String> {
    let url = format!("{site}/api/user/{username}");
    let user: User = http.get_json(&url, &mut |_| {}).map_err(player_error(username, &url))?;
    let perf = |names: &[&str]| {
        let games = names.iter().filter_map(|n| user.perfs.get(*n)).map(|p| p.games).sum::<u64>();
        // Classement de la cadence principale (bullet plutôt qu'ultrabullet).
        let rating = user.perfs.get(names[0]).filter(|_| games > 0).and_then(|p| p.rating);
        (games, rating)
    };
    let speeds = [
        (Speed::Bullet, perf(&["bullet", "ultraBullet"])),
        (Speed::Blitz, perf(&["blitz"])),
        (Speed::Rapid, perf(&["rapid"])),
        (Speed::Classical, perf(&["classical"])),
        (Speed::Correspondence, perf(&["correspondence"])),
    ]
    .into_iter()
    .map(|(speed, (games, rating))| SpeedStat { speed, games, rating })
    .collect();
    Ok(PlayerProfile {
        site: PlayerSite::Lichess,
        url: user.url.clone().unwrap_or_else(|| format!("{SITE}/@/{}", user.username)),
        username: user.username,
        title: user.title,
        created: user.created_at,
        closed: user.disabled || user.tos_violation,
        speeds,
        last_imported: None,
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Game {
    id: String,
    created_at: i64,
    #[serde(default)]
    variant: String,
    #[serde(default)]
    pgn: String,
}

/// Valeur de `perfType` : les cadences voulues, jamais les variantes (Chess960…).
fn perf_types(options: &PlayerImport) -> String {
    let mut perfs = Vec::new();
    for speed in Speed::ALL {
        if options.wants(speed) {
            perfs.extend_from_slice(match speed {
                Speed::Bullet => &["ultraBullet", "bullet"][..],
                Speed::Blitz => &["blitz"],
                Speed::Rapid => &["rapid"],
                Speed::Classical => &["classical"],
                Speed::Correspondence => &["correspondence"],
            });
        }
    }
    perfs.join(",")
}

pub fn import(job: &mut impl Job, site: &str, options: &PlayerImport) -> Result<(), String> {
    import_paged(job, site, options, PAGE)
}

pub(crate) fn import_paged(job: &mut impl Job, site: &str, options: &PlayerImport, page: usize) -> Result<(), String> {
    let user = check_username(&options.username)?;
    let key = PlayerSite::Lichess.mark_key(user);
    let mut mark: Option<i64> = job.source(&key)?.and_then(|v| v.parse().ok());
    let mut since = period_start(&options.period, mark, user)?;
    let perfs = perf_types(options);
    for lot in 1.. {
        if job.is_cancelled() {
            return Err(FetchError::Cancelled.message(site));
        }
        job.stage(Stage::Downloading, lot, 0, user);
        let mut url = format!(
            "{site}/api/games/user/{user}?since={since}&max={page}&sort=dateAsc&pgnInJson=true&clocks={}&evals=false&opening=false&perfType={perfs}",
            options.clocks
        );
        if options.rated_only {
            url.push_str("&rated=true");
        }
        let bytes = job.download(&url, Some("application/x-ndjson"), MAX_BODY).map_err(player_error(user, &url))?;
        let games = parse_ndjson(&bytes)?;
        let Some(last) = games.iter().map(|g| g.created_at).max() else { break };
        let count = games.len();
        let fetched = games
            .into_iter()
            .filter(|g| matches!(g.variant.as_str(), "standard" | "fromPosition" | ""))
            .map(|g| Fetched {
                urls: vec![format!("{SITE}/{}", g.id), format!("{SITE}/game/{}", g.id)],
                pgn: clean_pgn(&g.pgn, DROP_TAGS, true),
            })
            .collect();
        let new_mark = mark.map_or(last, |m| m.max(last));
        import_batch(job, fetched, &key, new_mark)?;
        mark = Some(new_mark);
        since = last + 1;
        if count < page {
            break;
        }
    }
    Ok(())
}

fn parse_ndjson(bytes: &[u8]) -> Result<Vec<Game>, String> {
    let text = String::from_utf8_lossy(bytes);
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).map_err(|e| crate::msg!("backend.cmd.onlinePlayerBadResponse", error = e.to_string())))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::online::player::Period;
    use crate::online::tests::{TestJob, serve};

    fn game(id: &str, created: i64, variant: &str) -> String {
        let pgn = format!(
            "[Event \"Rated blitz game\"]\n[Site \"https://lichess.org/game/{id}\"]\n[White \"Moi\"]\n[Black \"Lui\"]\n[Result \"1-0\"]\n[GameId \"{id}\"]\n\n1. e4 e5 1-0\n\n\n"
        );
        serde_json::json!({"id": id, "createdAt": created, "variant": variant, "pgn": pgn}).to_string() + "\n"
    }

    fn options(period: Period) -> PlayerImport {
        PlayerImport {
            site: PlayerSite::Lichess,
            username: "Moi".into(),
            period,
            speeds: vec![Speed::Blitz, Speed::Bullet],
            rated_only: true,
            clocks: false,
        }
    }

    #[test]
    fn pages_marks_and_duplicates() {
        let dir = tempfile::tempdir().unwrap();
        let mut job = TestJob::new(dir.path());
        // Déjà dans la base (adresse ancienne forme, sans /game/).
        job.db
            .import_pgn(&b"[Site \"https://lichess.org/BBB\"]\n[Result \"*\"]\n\n1. d4 *\n"[..], |_| {})
            .unwrap();
        let (site, seen) = serve(vec![
            (200, vec![], (game("AAA", 1000, "standard") + &game("BBB", 2000, "standard")).into_bytes()),
            (200, vec![], game("CCC", 3000, "chess960").into_bytes()),
        ]);
        import_paged(&mut job, &site, &options(Period::All), 2).unwrap();
        // AAA importée, BBB déjà là, CCC (Chess960) écartée.
        assert_eq!(job.db.len(), 2);
        assert_eq!(job.skipped, 1);
        assert_eq!(job.db.import_source("lichess:moi").unwrap().as_deref(), Some("3000"));
        let g = job.db.game(1).unwrap();
        assert_eq!(g.header.site, "https://lichess.org/game/AAA");
        let seen = seen.lock().unwrap();
        assert!(seen[0].starts_with(
            "GET /api/games/user/Moi?since=0&max=2&sort=dateAsc&pgnInJson=true&clocks=false&evals=false&opening=false&perfType=ultraBullet,bullet,blitz&rated=true "
        ), "{}", seen[0]);
        assert!(seen[0].to_ascii_lowercase().contains("accept: application/x-ndjson"));
        assert!(seen[1].contains("since=2001&"), "{}", seen[1]);
        drop(seen);

        // Depuis le dernier import : rien de neuf.
        let (site, seen) = serve(vec![(200, vec![], vec![])]);
        import_paged(&mut job, &site, &options(Period::Next), 2).unwrap();
        assert!(seen.lock().unwrap()[0].contains("since=3001&"));
        assert_eq!(job.db.len(), 2);
    }

    #[test]
    fn since_date_and_unknown_player() {
        let dir = tempfile::tempdir().unwrap();
        let mut job = TestJob::new(dir.path());
        let err = import_paged(&mut job, "http://127.0.0.1:9", &options(Period::Next), 2).unwrap_err();
        assert!(crate::i18n::is_msg(&err, "backend.cmd.onlinePlayerNothingImported"));
        let (site, seen) = serve(vec![(404, vec![], vec![])]);
        let err = import_paged(&mut job, &site, &options(Period::Since { date: "2018-12-15".into() }), 2).unwrap_err();
        assert!(crate::i18n::is_msg(&err, "backend.cmd.onlinePlayerNotFound"), "{err}");
        assert!(seen.lock().unwrap()[0].contains("since=1544832000000&"));
    }

    #[test]
    fn profile_of_a_player() {
        let user = serde_json::json!({
            "username": "DrNykterstein", "title": "GM", "createdAt": 1544100290814i64,
            "url": "https://lichess.org/@/DrNykterstein",
            "perfs": {"ultraBullet": {"games": 92, "rating": 2406}, "bullet": {"games": 9585, "rating": 3263},
                      "blitz": {"games": 609, "rating": 3194}, "rapid": {"games": 0, "rating": 2500},
                      "chess960": {"games": 129, "rating": 2541}}
        });
        let (site, _) = serve(vec![(200, vec![], user.to_string().into_bytes()), (404, vec![], vec![])]);
        let http = Http::new(crate::online::Cancel::new());
        let p = profile(&http, &site, "drnykterstein").unwrap();
        assert_eq!(p.username, "DrNykterstein");
        assert_eq!(p.title.as_deref(), Some("GM"));
        assert_eq!(p.speeds[0], SpeedStat { speed: Speed::Bullet, games: 9677, rating: Some(3263) });
        assert_eq!(p.speeds[2], SpeedStat { speed: Speed::Rapid, games: 0, rating: None });
        let err = profile(&http, &site, "personne").unwrap_err();
        assert!(crate::i18n::is_msg(&err, "backend.cmd.onlinePlayerNotFound"));
    }
}
