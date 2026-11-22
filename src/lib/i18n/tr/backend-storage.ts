// Section du catalogue turc : messages du Rust (storage), voir backend.ts et ../README.md (traduction de ../fr/backend-storage.ts).

import type { Translation } from "../types";
import type { backend_storage as fr } from "../fr/backend-storage";

export const backend_storage = {
  // --- Erreurs de la base (storage/mod.rs, DbError) ---
  "backend.db.io": "G/Ç hatası: {error}",
  "backend.db.sqlite": "SQLite hatası: {error}",
  "backend.db.corrupt": "bozuk veritabanı: {detail}",
  "backend.db.notFound": "oyun bulunamadı, numara: {id}",
  "backend.db.oldFormat": "veritabanı {format} biçiminde, eski bir biçim: PGN dosyalarınızı yeni bir veritabanına yeniden içe aktarın (biçim {version})",
  "backend.db.unreadableGame": "okunamayan oyun: {error}",
  "backend.db.truncatedAtImport": "oyun içe aktarılırken kesilmiş",
  "backend.db.oneGameExpected": {
    one: "bir oyun bekleniyordu, {count} tane bulundu",
    other: "bir oyun bekleniyordu, {count} tane bulundu",
  },
  "backend.db.pgnReadInterrupted": {
    one: "PGN okuma {count} oyundan sonra kesintiye uğradı: {error}",
    other: "PGN okuma {count} oyundan sonra kesintiye uğradı: {error}",
  },
  "backend.db.exportInterrupted": "dışa aktarma kesintiye uğradı",
  "backend.db.basePathUnreadable": "veritabanı yolu okunamıyor",
  "backend.db.copyPathUnreadable": "kopyanın yolu okunamıyor",

  // --- Maintenance : compactage, sauvegarde, restauration (maintenance.rs) ---
  "backend.db.compactChanged": "sıkıştırma sırasında veritabanı değiştirildi",
  "backend.db.compactIncomplete": "sıkıştırma tamamlanmadı",
  "backend.db.swapIncomplete": "veritabanının yeni sürümü eksik",
  "backend.db.notBackup": "bu dosya bir Chess DB yedek kopyası değil veya eksik",
  "backend.db.backupDamaged": "yedek kopya bozuk ({file} sağlama toplamıyla eşleşmiyor)",

  // --- Détails techniques de corruption (paramètres des messages ci-dessus) ---
  "backend.db.detail.gameError": "oyun {id}: {error}",
  "backend.db.detail.positionInvalid": "geçersiz pozisyon: {error}",
  "backend.db.detail.offsetOutOfGames": "games.bin dışında ofset: {offset}",
  "backend.db.detail.extrasInvalid": "ofset {offset} konumundaki extras girdisi geçersiz",
  "backend.db.detail.extrasTruncated": "ofset {offset} konumundaki extras girdisi kesilmiş",
  "backend.db.detail.extrasEntryTruncated": "extras.bin: ofset {offset} konumundaki girdi kesilmiş",
  "backend.db.detail.tooShort": "{name} çok kısa: {actual} bayt, {len} bekleniyordu",
  "backend.db.detail.fileShort": "{file} beklenenden kısa",
  "backend.db.detail.gamesRead": "{read} oyun okundu, {expected} bekleniyordu",
  "backend.db.detail.indexShort": "{games} oyun için index.bin çok kısa",
  "backend.db.detail.indexInterrupted": "dizin oluşturma kesintiye uğradı",
  "backend.db.detail.sortInterrupted": "sıralama kesintiye uğradı",
  "backend.db.detail.table": "tablo {table}: {error}",

  // --- Index des positions : état affiché dans la fenêtre Maintenance (positions.rs) ---
  "backend.db.index.notBuilt": "Dizin henüz oluşturulmadı.",
  "backend.db.index.unreadable": "Dizin dosyası okunamıyor.",
  "backend.db.index.incomplete": "Dizin dosyası eksik veya bozuk.",
  "backend.db.index.gamesMismatch": "Dizin {indexed} oyunu kapsıyor, veritabanında ise {games} oyun var: oyun eklendi veya çıkarıldı.",
  "backend.db.index.modified": "Dizin oluşturulduktan sonra veritabanı değiştirildi.",
  "backend.db.index.openingsMissing": "Tanınan açılışlar eksik.",
  "backend.db.index.openingsChanged": "Dizin oluşturulduktan sonra programın açılış tablosu değişti.",

  // --- Vérification de la base (verify.rs) ---
  "backend.db.verify.movesBeyond": "games.bin sonunun ötesinde hamleler",
  "backend.db.verify.extrasTruncated": "extras.bin içinde kesilmiş etiketler ve açıklamalar",
  "backend.db.verify.extraTagsUnreadable": "ek etiketler okunamıyor",
  "backend.db.verify.unknownName": "bilinmeyen oyuncu, turnuva veya yer adı",
  "backend.db.verify.badResultOrEco": "geçersiz sonuç veya ECO kodu",
  "backend.db.verify.fenUnreadable": "okunamayan başlangıç FEN'i: {error}",
  "backend.db.verify.fenMissing": "başlangıç FEN'i yok",
  "backend.db.verify.moveUnreadable": "okunamayan hamle, yarım hamle no: {ply}",
  "backend.db.verify.sample": "Oyun {game}: {problem}",
  "backend.db.verify.indexSkipped": "Pozisyon dizini yok veya eski: denetlenmedi (yeniden oluşturulacak).",
  "backend.db.verify.indexChecked": "Pozisyon dizini, veritabanına dağılmış {checked} oyunda denetlendi: {result}.",
  "backend.db.verify.noAnomaly": "anormallik yok",
  "backend.db.verify.problems": {
    one: "{count} oyun uygun değil, dizini yeniden oluşturun",
    other: "{count} oyun uygun değil, dizini yeniden oluşturun",
  },
  "backend.db.verify.indexUnreadable": "Pozisyon dizini okunamıyor: yeniden oluşturun.",
} as const satisfies Translation<typeof fr>;
