//! The Week in Chess : un numéro par semaine, en PGN zippé, à l'adresse
//! `https://theweekinchess.com/zips/twicNNNNg.zip` depuis le n° 920 (juillet 2012).
//!
//! La page `/twic` liste les derniers numéros (numéro, date, nombre de parties) ;
//! le dernier paru est vérifié en demandant le suivant (requête HEAD), au cas où la
//! page ne serait pas encore à jour. Chaque numéro est un lot, noté dans la base
//! sous [`LAST_KEY`] : « depuis le dernier téléchargé » reprend au suivant.

use std::io::{Cursor, Read};

use serde::{Deserialize, Serialize};

use super::{FetchError, Http, Job, MAX_BODY, Stage};

pub const SITE: &str = "https://theweekinchess.com";
/// Premier numéro disponible en PGN.
pub const FIRST_ISSUE: u32 = 920;
/// Clé de `import_sources` : plus grand numéro importé dans la base.
pub const LAST_KEY: &str = "twic.last";
/// Nombre de numéros au-delà de celui de la page vérifiés un par un.
const MAX_PROBES: u32 = 8;

/// Un numéro listé sur la page de TWIC.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Issue {
    pub number: u32,
    /// AAAA-MM-JJ.
    pub date: String,
    pub games: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TwicInfo {
    pub first: u32,
    /// Dernier numéro paru.
    pub latest: u32,
    /// Derniers numéros connus par la page (du plus récent au plus ancien), avec leur
    /// date : de quoi retrouver le numéro d'une date (estimation d'une semaine par
    /// numéro au-delà).
    pub issues: Vec<Issue>,
    /// Plus grand numéro déjà importé dans la base.
    pub last_imported: Option<u32>,
}

/// Numéros à importer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(tag = "mode", rename_all = "camelCase")]
pub enum TwicRange {
    /// Depuis le début (n° 920).
    All,
    /// Depuis ce numéro (l'interface convertit une date en numéro).
    From { issue: u32 },
    /// Depuis le numéro qui suit le dernier importé dans la base.
    Next,
    /// Seulement le dernier paru.
    Latest,
}

pub fn zip_url(site: &str, issue: u32) -> String {
    format!("{site}/zips/twic{issue}g.zip")
}

/// Numéros du tableau de la page `/twic` : cellules « numéro », « AAAA-MM-JJ »,
/// « parties » qui se suivent. Les liens `twicNNNNg.zip` sans date comptent aussi
/// (date vide), pour connaître le dernier numéro si le tableau change de forme.
pub fn parse_issues(html: &str) -> Vec<Issue> {
    let cells: Vec<&str> = html
        .split("<td")
        .skip(1)
        .filter_map(|c| {
            let c = &c[c.find('>')? + 1..];
            Some(c[..c.find("</td>")?].trim())
        })
        .collect();
    let mut issues = Vec::new();
    for w in cells.windows(3) {
        let (Ok(number), date) = (w[0].parse::<u32>(), w[1]) else { continue };
        if number >= FIRST_ISSUE && is_date(date) {
            issues.push(Issue { number, date: date.to_owned(), games: w[2].parse().unwrap_or(0) });
        }
    }
    let mut rest = html;
    while let Some(i) = rest.find("zips/twic") {
        rest = &rest[i + 9..];
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if rest[digits.len()..].starts_with("g.zip")
            && let Ok(number) = digits.parse::<u32>()
            && number >= FIRST_ISSUE
            && !issues.iter().any(|i| i.number == number)
        {
            issues.push(Issue { number, date: String::new(), games: 0 });
        }
    }
    issues.sort_by_key(|i| std::cmp::Reverse(i.number));
    issues.dedup_by_key(|i| i.number);
    issues
}

fn is_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}

/// Dernier numéro existant à partir de `known` (qui existe) : pas doublés tant que le
/// numéro existe, puis recherche dichotomique. Sert quand la page est illisible.
pub fn search_latest(known: u32, mut exists: impl FnMut(u32) -> Result<bool, FetchError>) -> Result<u32, FetchError> {
    let mut lo = known;
    let mut step = 64;
    let mut hi = loop {
        let probe = lo + step;
        if exists(probe)? {
            lo = probe;
            step *= 2;
        } else {
            break probe;
        }
    };
    while hi - lo > 1 {
        let mid = lo + (hi - lo) / 2;
        if exists(mid)? {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Ok(lo)
}

/// Dernier numéro paru et numéros listés par la page.
pub fn info(http: &Http, site: &str, last_imported: Option<u32>) -> Result<TwicInfo, FetchError> {
    let issues = match http.get_text(&format!("{site}/twic"), &mut |_| {}) {
        Ok(html) => parse_issues(&html),
        Err(FetchError::Cancelled) => return Err(FetchError::Cancelled),
        // Page illisible : on cherche le dernier numéro directement.
        Err(_) => Vec::new(),
    };
    let known = issues.first().map(|i| i.number).into_iter().chain(last_imported).max();
    let mut latest = match known {
        Some(n) => n,
        None => search_latest(FIRST_ISSUE, |n| http.exists(&zip_url(site, n)))?,
    };
    // La page peut avoir un numéro de retard.
    for _ in 0..MAX_PROBES {
        if !http.exists(&zip_url(site, latest + 1))? {
            break;
        }
        latest += 1;
    }
    Ok(TwicInfo { first: FIRST_ISSUE, latest, issues, last_imported })
}

/// Texte PGN d'un numéro : les fichiers `.pgn` du zip, à la suite.
pub fn pgn_from_zip(issue: u32, bytes: &[u8]) -> Result<Vec<u8>, String> {
    let bad = |e: &dyn std::fmt::Display| crate::msg!("backend.cmd.twicBadZip", issue = issue as u64, error = e.to_string());
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| bad(&e))?;
    let mut out = Vec::new();
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).map_err(|e| bad(&e))?;
        let name = file.name().map_err(|e| bad(&e))?.to_ascii_lowercase();
        if !file.is_file() || !name.ends_with(".pgn") {
            continue;
        }
        file.read_to_end(&mut out).map_err(|e| bad(&e))?;
        out.extend_from_slice(b"\n\n");
    }
    if out.is_empty() {
        return Err(crate::msg!("backend.cmd.twicNoPgn", issue = issue as u64));
    }
    Ok(out)
}

/// Importe les numéros de `range`, un lot par numéro, jusqu'au dernier paru. Un
/// numéro absent du site (404) est passé.
pub fn import(job: &mut impl Job, site: &str, range: TwicRange) -> Result<(), String> {
    let cancelled = || FetchError::Cancelled.message(site);
    let mut last: Option<u32> = job.source(LAST_KEY)?.and_then(|v| v.parse().ok());
    job.stage(Stage::Listing, 0, 0, "TWIC");
    let latest = info(job.http(), site, last).map_err(|e| e.message(site))?.latest;
    let from = match range {
        TwicRange::All => FIRST_ISSUE,
        TwicRange::From { issue } => issue.max(FIRST_ISSUE),
        TwicRange::Next => last.ok_or_else(|| crate::msg!("backend.cmd.twicNothingImported").to_owned())? + 1,
        TwicRange::Latest => latest,
    };
    if from > latest {
        return Ok(()); // déjà à jour
    }
    let total = (latest - from + 1) as u64;
    for (k, issue) in (from..=latest).enumerate() {
        if job.is_cancelled() {
            return Err(cancelled());
        }
        let label = format!("TWIC {issue}");
        job.stage(Stage::Downloading, k as u64 + 1, total, &label);
        let url = zip_url(site, issue);
        let bytes = match job.download(&url, None, MAX_BODY) {
            Ok(b) => b,
            Err(FetchError::NotFound) => continue,
            Err(e) => return Err(e.message(&url)),
        };
        let pgn = pgn_from_zip(issue, &bytes)?;
        let mark = last.map_or(issue, |l| l.max(issue));
        job.import_lot(&pgn, &[(LAST_KEY, &mark.to_string())])?;
        last = Some(mark);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::online::tests::{TestJob, serve};
    use std::io::Write;

    const PAGE: &str = r#"<table><tr><td><a href="x">1001</a></td></tr>
<tr><td>1001</td>
<td>2013-05-06</td>
<td>2</td>
<td>35</td></tr>
<tr><td>1000</td><td>2013-04-29</td><td>1</td><td>28</td></tr></table>
<p><a href="https://theweekinchess.com/zips/twic1001g.zip">PGN</a>
<a href="https://theweekinchess.com/zips/twic1001c6.zip">CBV</a></p>"#;

    fn zip_of(name: &str, text: &str) -> Vec<u8> {
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        w.start_file(name, opts).unwrap();
        w.write_all(text.as_bytes()).unwrap();
        w.finish().unwrap().into_inner()
    }

    fn game(white: &str) -> String {
        format!("[Event \"TWIC test\"]\n[White \"{white}\"]\n[Black \"B\"]\n[Result \"1-0\"]\n\n1. e4 e5 1-0\n")
    }

    #[test]
    fn page_numbers_and_dates() {
        let issues = parse_issues(PAGE);
        assert_eq!(
            issues,
            vec![
                Issue { number: 1001, date: "2013-05-06".into(), games: 2 },
                Issue { number: 1000, date: "2013-04-29".into(), games: 1 },
            ]
        );
        // Lien seul, sans tableau.
        let only_link = parse_issues(r#"<a href="/zips/twic1671g.zip">"#);
        assert_eq!(only_link[0].number, 1671);
        assert_eq!(only_link[0].date, "");
        assert!(parse_issues("<td>12</td><td>2013-05-06</td>").is_empty());
    }

    #[test]
    fn latest_by_search() {
        for real in [920, 921, 983, 984, 985, 1671, 2500] {
            let mut asked = 0;
            let found = search_latest(FIRST_ISSUE, |n| {
                asked += 1;
                Ok(n <= real)
            });
            assert_eq!(found, Ok(real));
            assert!(asked < 25, "{asked} requêtes pour {real}");
        }
    }

    #[test]
    fn zip_with_several_files() {
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let opts = zip::write::SimpleFileOptions::default();
        w.start_file("twic1000.pgn", opts).unwrap();
        w.write_all(game("A").as_bytes()).unwrap();
        w.start_file("lisezmoi.txt", opts).unwrap();
        w.write_all(b"rien").unwrap();
        w.start_file("EXTRA.PGN", opts).unwrap();
        w.write_all(game("C").as_bytes()).unwrap();
        let bytes = w.finish().unwrap().into_inner();
        let pgn = String::from_utf8(pgn_from_zip(1000, &bytes).unwrap()).unwrap();
        assert!(pgn.contains("\"A\"") && pgn.contains("\"C\"") && !pgn.contains("rien"));
        assert!(pgn_from_zip(1000, b"pas un zip").is_err());
        assert!(pgn_from_zip(1000, &zip_of("a.txt", "x")).is_err());
    }

    #[test]
    fn import_range_then_next() {
        let dir = tempfile::tempdir().unwrap();
        let (site, seen) = serve(vec![
            (200, vec![], PAGE.as_bytes().to_vec()),
            (404, vec![], vec![]), // HEAD twic1002g.zip : pas encore paru
            (200, vec![], zip_of("twic1000.pgn", &game("A"))),
            (200, vec![], zip_of("twic1001.pgn", &(game("B") + "\n" + &game("C")))),
        ]);
        let mut job = TestJob::new(dir.path());
        import(&mut job, &site, TwicRange::From { issue: 1000 }).unwrap();
        assert_eq!(job.db.len(), 3);
        assert_eq!(job.lots, 2);
        assert_eq!(job.db.import_source(LAST_KEY).unwrap().as_deref(), Some("1001"));
        let labels: Vec<_> = job.stages.iter().filter(|s| s.0 == Stage::Downloading).map(|s| (s.1, s.2, s.3.clone())).collect();
        assert_eq!(labels, vec![(1, 2, "TWIC 1000".to_owned()), (2, 2, "TWIC 1001".to_owned())]);
        let seen = seen.lock().unwrap();
        assert!(seen[0].starts_with("GET /twic "));
        assert!(seen[1].starts_with("HEAD /zips/twic1002g.zip "));
        assert!(seen[2].starts_with("GET /zips/twic1000g.zip "));
        drop(seen);

        // Depuis le dernier importé : un nouveau numéro est paru entre-temps (1002),
        // la page ne le liste pas encore.
        let (site, seen) = serve(vec![
            (200, vec![], PAGE.as_bytes().to_vec()),
            (200, vec![], vec![]), // HEAD 1002 : paru
            (404, vec![], vec![]), // HEAD 1003
            (200, vec![], zip_of("twic1002.pgn", &game("D"))),
        ]);
        import(&mut job, &site, TwicRange::Next).unwrap();
        assert_eq!(job.db.len(), 4);
        assert_eq!(job.db.import_source(LAST_KEY).unwrap().as_deref(), Some("1002"));
        assert!(seen.lock().unwrap()[3].starts_with("GET /zips/twic1002g.zip "));

        // Rien de nouveau : aucun téléchargement.
        let (site, seen) = serve(vec![(200, vec![], PAGE.as_bytes().to_vec()), (404, vec![], vec![])]);
        import(&mut job, &site, TwicRange::Next).unwrap();
        assert_eq!(job.db.len(), 4);
        assert_eq!(seen.lock().unwrap().len(), 2);
    }

    #[test]
    fn next_without_history_and_missing_issue() {
        let dir = tempfile::tempdir().unwrap();
        let mut job = TestJob::new(dir.path());
        let (site, _) = serve(vec![(200, vec![], PAGE.as_bytes().to_vec()), (404, vec![], vec![])]);
        let err = import(&mut job, &site, TwicRange::Next).unwrap_err();
        assert!(crate::i18n::is_msg(&err, "backend.cmd.twicNothingImported"));

        // Le n° 1000 manque sur le site : passé, le 1001 est importé.
        let (site, _) = serve(vec![
            (200, vec![], PAGE.as_bytes().to_vec()),
            (404, vec![], vec![]),
            (404, vec![], vec![]),
            (200, vec![], zip_of("twic1001.pgn", &game("B"))),
        ]);
        import(&mut job, &site, TwicRange::From { issue: 1000 }).unwrap();
        assert_eq!(job.db.len(), 1);
        assert_eq!(job.db.import_source(LAST_KEY).unwrap().as_deref(), Some("1001"));
    }

    #[test]
    fn latest_only_keeps_the_highest_mark() {
        let dir = tempfile::tempdir().unwrap();
        let mut job = TestJob::new(dir.path());
        job.db.import_pgn_marked(&b""[..], |_| {}, &[(LAST_KEY, "1005")]).unwrap();
        let (site, _) = serve(vec![
            (200, vec![], PAGE.as_bytes().to_vec()),
            (404, vec![], vec![]),
            (200, vec![], zip_of("twic1001.pgn", &game("B"))),
        ]);
        // La base a déjà 1005 (la page, en retard, s'arrête à 1001) : réimporter 1001 ne
        // fait pas reculer la marque ; 1002 à 1005 sont absents du serveur de test.
        import(&mut job, &site, TwicRange::From { issue: 1001 }).unwrap();
        assert_eq!(job.db.len(), 1);
        assert_eq!(job.db.import_source(LAST_KEY).unwrap().as_deref(), Some("1005"));
    }
}
