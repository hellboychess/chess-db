//! Essai du client HTTP de l'import en ligne sur les vrais sites (HTTPS, User-Agent,
//! codes de réponse) : `cargo run --example online_probe`.

use chess_db_lib::online::{Cancel, Http, MAX_BODY};

fn main() {
    let http = Http::new(Cancel::new());
    for n in [919, 920, 1671] {
        let url = format!("https://theweekinchess.com/zips/twic{n}g.zip");
        println!("{url} : existe = {:?}", http.exists(&url));
    }
    let url = "https://theweekinchess.com/zips/twic1671g.zip";
    let start = std::time::Instant::now();
    match http.get_bytes(url, None, MAX_BODY, &mut |_, _| {}, &mut |w| println!("attente {w:?}")) {
        Ok(b) => println!("{url} : {} octets en {:?}, signature zip = {}", b.len(), start.elapsed(), b.starts_with(b"PK")),
        Err(e) => println!("{url} : {e:?}"),
    }
    let url = "https://api.chess.com/pub/player/hikaru/games/archives";
    match http.get_json::<serde_json::Value>(url, &mut |_| {}) {
        Ok(v) => println!("{url} : {} mois", v["archives"].as_array().map_or(0, |a| a.len())),
        Err(e) => println!("{url} : {e:?}"),
    }
    let url = "https://api.chess.com/pub/player/ce-pseudo-n-existe-pas-1234567/games/archives";
    println!("{url} : {:?}", http.get_text(url, &mut |_| {}).map(|t| t.len()));
}
