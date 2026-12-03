// Section du catalogue turc : messages envoyés par le Rust (clé + paramètres, voir src-tauri/src/i18n.rs) (traduction de ../fr/backend.ts). Un paramètre `error` contient souvent le message du système (langue de Windows) ou un autre message du Rust, traduit lui aussi.

import type { Translation } from "../types";
import type { backend as fr } from "../fr/backend";

export const backend = {
  // --- Fichiers ---
  "backend.io.createDir": "“{path}” oluşturulamadı: {error}",

  // --- Moteurs (engine.rs) ---
  "backend.engine.notFound": "Motor programı bulunamadı: {path}",
  "backend.engine.launchFailed": "Motor başlatılamadı: {error}",
  "backend.engine.noStdin": "Motor girişi kullanılamıyor",
  "backend.engine.noStdout": "Motor çıkışı kullanılamıyor",
  "backend.engine.notUci": "Bu program bir UCI motoru gibi yanıt vermiyor.",
  "backend.engine.noAnswer": "Motor yanıt vermiyor: {error}",
  "backend.engine.stopped": "Motor durdu.",
  "backend.engine.noProgram": "Bir motorun programı yok.",
  "backend.engine.unknown": "Bu motor artık motor listesinde değil.",
  "backend.engine.badPosition": "Okunamayan pozisyon: {error}",

  // --- Fournisseurs d'IA (ai/mod.rs) ---
  "backend.ai.saveFailed": "Yapay zekâ sağlayıcı listesi kaydedilemedi: {error}",
  "backend.ai.keyStore": "Kimlik bilgisi yöneticisi kullanılamıyor: {error}",
  "backend.ai.unknown": "Bu sağlayıcı artık yapay zekâ sağlayıcı listesinde değil.",
  "backend.ai.noActive": "Etkin bir yapay zekâ sağlayıcısı yok: Ayarlar > Yapay zekâ bölümünden birini seçin.",
  "backend.ai.emptyKey": "API anahtarı boş.",
  "backend.ai.timeout": "Sağlayıcı zamanında yanıt vermedi.",
  "backend.ai.connect": "Sağlayıcıya ulaşılamıyor: {error}",
  "backend.ai.auth": "Anahtar sağlayıcı tarafından reddedildi (kod {status}): {detail}",
  "backend.ai.noModel": "Model sağlayıcıda bulunamadı: {detail}",
  "backend.ai.rateLimit": "Çok fazla istek ya da kota doldu: {detail}",
  "backend.ai.httpError": "Sağlayıcı hatası (kod {status}): {detail}",
  "backend.ai.badReply": "Okunamayan yanıt, JSON değil: {text}",
  "backend.ai.truncated": "Yanıt belirteç sınırında kesildi (düşünme düzeyi: {level}); daha düşük bir düzey seçin.",
  "backend.ai.truncatedPlain": "Yanıt belirteç sınırında kesildi.",
  "backend.ai.claudeNotInstalled": "Claude Code bu bilgisayarda kurulu değil.",
  "backend.ai.claudeLoggedOut": "Claude Code oturum açmamış: bir terminalde `claude` komutunu çalıştırın, sonra /login yazın.",
  "backend.ai.claudeUnknown": "Claude Code oturumunun açık olup olmadığı anlaşılamıyor.",
  "backend.ai.claudeError": "Claude Code bir hata döndürdü: {detail}",
  "backend.ai.claudeExit": "Claude Code durdu (kod {code}): {detail}",
  "backend.ai.noModelChosen": "Bu sağlayıcı için model seçilmedi.",
  "backend.ai.noBaseUrl": "Sağlayıcı adresi boş.",

  // --- Bibliothèque des bases (library.rs) ---
  "backend.library.nameEmpty": "Veritabanına bir ad verin.",
  "backend.library.nameTooLong": "Ad çok uzun (en fazla {max} karakter).",
  "backend.library.nameChar": "“{char}” karakteri veritabanı adında kullanılamaz.",
  "backend.library.nameDot": "Ad nokta ile bitemez.",
  "backend.library.trashCancelled": "Silme iptal edildi.",
  "backend.library.trashFailed": "“{path}” Geri Dönüşüm Kutusu'na taşınamadı (kod {code}).",
  "backend.library.noTrash": "Geri Dönüşüm Kutusu burada kullanılamıyor: “{path}” öğesini elle silin.",
  "backend.library.exists": "Veritabanlarım içinde “{name}” adlı bir veritabanı veya klasör zaten var.",
  "backend.library.notBase": "“{path}” bir Chess DB veritabanı değil (meta.sqlite dosyası bulunamadı).",

  // --- Position saisie (position.rs) ---
  "backend.position.badFen": "Okunamayan FEN: {error}",
  "backend.position.impossible": "Olanaksız pozisyon.",
  "backend.position.refused": "Olanaksız pozisyon: {reasons}.",
  "backend.position.emptyBoard": "tahta boş",
  "backend.position.missingKing": "bir şah eksik",
  "backend.position.tooManyKings": "bir tarafın birden fazla şahı var",
  "backend.position.pawnsOnBackRank": "bir piyon ilk veya son sıradadır",
  "backend.position.oppositeCheck": "hamle sırası olmayan taraf şah altında",
  "backend.position.impossibleCheck": "bu şah durumuna ulaşılması mümkün değil",
  "backend.position.tooMuchMaterial": "bir tarafın taşı fazla",
  "backend.position.castlingRemoved": "İmkânsız rok hakları kaldırıldı.",
  "backend.position.epRemoved": "İmkânsız geçerken alma karesi kaldırıldı.",

  // --- Analyse de partie (review.rs) ---
  "backend.review.cancelled": "Analiz durduruldu.",
  "backend.review.unreadableMove": "okunamayan hamle, yarım hamle no: {ply}",
  "backend.review.badNullMove": "yarım hamle no: {ply} için olanaksız boş hamle",
  "backend.review.illegalMove": "yarım hamle no: {ply} için yasa dışı hamle: {uci}",
  "backend.review.engineTimeout": "{name} motoru yanıt vermiyor.",
  "backend.review.engineStopped": "{name} motoru durdu.",
} as const satisfies Translation<typeof fr>;
