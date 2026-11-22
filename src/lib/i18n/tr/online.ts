// Section du catalogue turc : import depuis Internet (traduction de ../fr/online.ts), voir ../README.md.

import type { Translation } from "../types";
import type { online as fr } from "../fr/online";

export const online = {
  "online.title": "İnternetten içe aktar",
  "online.titleNamed": "İnternetten “{name}” veritabanına aktar",
  "online.tabs": "Kaynak",
  "online.tab.twic": "The Week in Chess",
  "online.tab.lichess": "Lichess",
  "online.tab.chessCom": "Chess.com",
  "online.import": "İçe aktar",
  "online.loading": "Siteye bağlanılıyor…",
  "online.retry": "Yeniden dene",

  // --- The Week in Chess ---
  "online.twic.intro":
    "Haftalık turnuvaların oyunları; 2012'den beri her pazartesi bir sayı (920. sayı).",
  "online.twic.latest": "Son sayı: {issue}. sayı, {date} tarihli.",
  "online.twic.latestNoDate": "Son sayı: {issue}. sayı.",
  "online.twic.inBase": "Bu veritabanında: {issue}. sayıya kadar.",
  "online.twic.notInBase": "Bu veritabanına henüz hiçbir TWIC sayısı aktarılmadı.",
  "online.twic.next": "Son içe aktarmadan sonraki yeni sayılar",
  "online.twic.nextRange": "{from}. sayıdan {to}. sayıya",
  "online.twic.issue": "{issue}. sayı",
  "online.twic.upToDate": "veritabanı güncel",
  "online.twic.nextNone": "henüz hiçbir sayı içe aktarılmadı",
  "online.twic.latestOnly": "Yalnızca son sayı",
  "online.twic.fromIssue": "Şu sayıdan itibaren",
  "online.twic.fromDate": "Şu tarihten itibaren",
  "online.twic.dateIssue": "{issue}. sayı, {date} tarihinde yayımlandı",
  "online.twic.dateIssueAbout": "{issue}. sayı, yaklaşık {date} tarihinde yayımlandı",
  "online.twic.all": "Baştan itibaren hepsi",
  "online.twic.allHint": "{first}. sayıdan {latest}. sayıya",
  "online.twic.summary": {
    one: "İndirilecek {count} sayı ({from}. sayı), birkaç saniye.",
    other: "İndirilecek {count} sayı ({from}. sayıdan {to}. sayıya), yaklaşık {time}.",
  },
  "online.twic.nothing": "İndirilecek bir şey yok.",
  "online.twic.overlap":
    "{from}. sayıdan {to}. sayıya kadar olan sayılar bu veritabanında zaten var: oyunları çift olacak.",

  // --- Joueur Lichess ou Chess.com ---
  "online.player.username": "Kullanıcı adı",
  "online.player.placeholder": "ör. {example}",
  "online.player.search": "Ara",
  "online.player.searchFirst": "Önce oyuncuyu arayın.",
  "online.player.joined": "{date} tarihinde katıldı",
  "online.player.closed": "Hesap kapalı",
  "online.player.page": "Profilini görüntüle",
  "online.player.speed": "Zaman kontrolü",
  "online.player.games": "Oyunlar",
  "online.player.rating": "Derecelendirme",
  "online.player.inBase": "Bu veritabanında: oyunları {date} tarihine kadar.",
  "online.player.notInBase": "Bu oyuncunun hiçbir oyunu bu veritabanına henüz aktarılmadı.",
  "online.player.period": "Oyunlar",
  "online.player.next": "Son içe aktarmadan sonraki yeni oyunlar",
  "online.player.all": "Tüm oyunları",
  "online.player.since": "Şu tarihten itibaren",
  "online.player.speeds": "Zaman kontrolleri",
  "online.player.ratedOnly": "Yalnızca dereceli oyunlar",
  "online.player.clocks": "Her hamlenin saat süresini sakla",
  "online.player.variants": "Varyantlar (Chess960…) hiçbir zaman içe aktarılmaz.",
  "online.player.duplicates": "Veritabanında zaten bulunan oyunlar atlanır.",
  "online.player.lichessTime":
    "Yaklaşık {count} oyun: Lichess saniyede yaklaşık yirmi oyun gönderir, {time} sürer.",
  "online.player.chessComTime": "Chess.com oyunları ay ay gönderir.",
  "online.player.chessComClassical": "Chess.com'da: 25 dakika ve üzeri “rapid” oyunlar.",

  "online.speed.bullet": "Bullet",
  "online.speed.blitz": "Blitz",
  "online.speed.rapid": "Hızlı",
  "online.speed.classical": "Klasik",
  "online.speed.correspondence": "Yazışmalı",

  // --- Import en cours ---
  "online.running.title": "İnternetten içe aktarma",
  "online.running.into": "“{name}” veritabanına",
  "online.stage.listing": "İndirilecek içerik aranıyor…",
  "online.stage.downloading": "{label} indiriliyor…",
  "online.stage.downloadingBytes": "{label} indiriliyor: {size}",
  "online.stage.waiting": "Site bekleme istiyor: {seconds} sn sonra yeniden denenecek.",
  "online.stage.importing": "{label} içe aktarılıyor…",
  "online.stage.indexing": "Yeni oyunların pozisyon dizini oluşturuluyor…",
  "online.stage.indexingPercent": "Yeni oyunların pozisyon dizini: %{percent}",
  "online.running.step": "{current} / {total}",
  "online.running.games": "İçe aktarılan oyunlar",
  "online.running.elapsed": "Geçen süre",
  "online.running.browse":
    "Bu pencereyi gizleyip bu sürede veritabanına göz atabilirsiniz: durum çubuğu içe aktarmayı izler.",
  "online.hide": "Gizle",
  "online.cancel": "Durdur",
  "online.cancelling": "Durduruluyor…",
  "online.status": "İnternetten içe aktarma: {label}",
  "online.status.step": "İnternetten içe aktarma: {label} ({current} / {total})",

  // --- Bilan ---
  "online.done.finished": "İçe aktarma tamamlandı",
  "online.done.cancelled": "İçe aktarma durduruldu",
  "online.done.interrupted": "İçe aktarma kesildi",
  "online.done.none": "Hiçbir oyun içe aktarılmadı.",
  "online.done.games": {
    one: "{time} sürede {count} oyun içe aktarıldı.",
    other: "{time} sürede {count} oyun içe aktarıldı.",
  },
  "online.done.upToDate": "Yeni bir şey yok: veritabanı güncel.",
  "online.done.skipped": {
    one: "Veritabanında zaten bulunan {count} oyun atlandı.",
    other: "Veritabanında zaten bulunan {count} oyun atlandı.",
  },
  "online.done.errors": {
    one: "{count} oyunda geçersiz bir hamle var: oyun ondan hemen önce durur.",
    other: "{count} oyunda geçersiz bir hamle var: oyunlar ondan hemen önce durur.",
  },
  "online.done.resume":
    "Şimdiye kadar içe aktarılan oyunlar veritabanında kalır. Devam etmek için içe aktarmayı “son içe aktarmadan itibaren” seçeneğiyle yeniden başlatın.",
  "online.done.again": "Yeni bir içe aktarma",
  "online.failed": "İçe aktarma yapılamadı",
  "online.failed.notModified": "Veritabanında hiçbir değişiklik yapılmadı.",
  "online.back": "Geri",
} as const satisfies Translation<typeof fr>;
