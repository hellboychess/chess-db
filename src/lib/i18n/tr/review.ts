// Section du catalogue turc : analyse de partie et de base (traduction de ../fr/review.ts).

import type { Translation } from "../types";
import type { review as fr } from "../fr/review";

export const review = {
  // --- Profils d'analyse (review.ts) ---
  "review.profile.fast": "Hızlı",
  "review.profile.balanced": "Dengeli",
  "review.profile.balancedRecommended": "Dengeli (önerilen)",
  "review.profile.deep": "Derin",
  "review.help.fast":
    "Hızlı tarama: oyun başına birkaç saniyede büyük hataları bulur, ama daha ince hataları kaçırabilir. Çok sayıda oyunu ayıklamak için idealdir.",
  "review.help.balanced":
    "Doğru denge; lichess analizine benzer: hatalar ve yanlışlıklar güvenilir biçimde bulunur. Önerilir.",
  "review.help.deep":
    "Çok ayrıntılı analiz, Dengeli'den yaklaşık 10 kat daha uzun sürer: yalnızca önemli oyunlarınız ya da karmaşık pozisyonlar için ayırın. Bir veritabanının tamamında saatler, hatta günler sürebilir; bilgisayar bu süre boyunca tam güçle çalışır.",

  // --- Durées, temps fixes, mémoire (review.ts) ---
  "review.unit.seconds": "{n} s",
  "review.unit.minutes": "{n} dk",
  "review.unit.hours": "{n} sa",
  "review.unit.hoursMinutes": "{h} sa {min} dk",
  "review.unit.days": "{n} g",
  "review.unit.daysHours": "{d} g {h} sa",
  "review.quality.perMove": "hamle başına {time}",
  "review.hash.mb": "{n} MB",
  "review.hash.gb": "{n} GB",

  // --- Fenêtre d'analyse (ReviewDialog) ---
  "review.dialog.titleGame": "Oyunu analiz et",
  "review.dialog.titleBase": "Analiz: {what}",
  "review.dialog.start": "Analizi başlat",
  "review.dialog.startAnyway": "Yine de başlat",
  "review.dialog.noMove": "Analiz edilecek hamle yok.",
  "review.engine.none": "Hiçbir motor kurulu değil. {add}",
  "review.engine.add": "Motor ekle…",
  "review.field.engine": "Motor",
  "review.field.quality": "Kalite",
  "review.quality.fixed": "Hamle başına sabit süre",
  "review.field.cores": "Çekirdekler",
  "review.field.workers": "Paralel motorlar",
  "review.hint.perEngine": { one: "Tek motor, seçilen {cores} çekirdeği kullanır.", other: "{count} paralel motor, her biri {cores} çekirdek." },
  "review.field.hash": "Bellek (Hash)",
  "review.hash.total": "Toplam bellek: {size}.",
  "review.hint.thinks": "Motor, oyunun her pozisyonunda {time} düşünür.",
  "review.duration.estimate": "Tahmini süre: {duration}.",
  "review.duration.positions": "Tahmini süre: {positions} pozisyon için {duration}.",
  "review.duration.games": {
    one: "Tahmini süre: {count} oyun için {duration}.",
    other: "Tahmini süre: {count} oyun için {duration}.",
  },
  "review.duration.long":
    "Bu uzun sürer: bilgisayar bu süre boyunca hesaplayacak. Analizi istediğiniz zaman durdurabilirsiniz; tamamlanan oyunlar kaydedilmiş kalır ve yeni bir analiz kaldığı yerden devam eder.",
  "review.base.counting": "Oyunlar sayılıyor…",
  "review.base.estimate": "{games}.",
  "review.base.estimateSkipped": "{games}, bunlardan {skipped}.",
  "review.base.skipped": {
    one: "{count} zaten analiz edilmiş (atlandı)",
    other: "{count} zaten analiz edilmiş (atlandı)",
  },
  "review.base.redo": "Zaten analiz edilmiş oyunları da yeniden yap",
  "review.base.annotateHint":
    "Analiz edilen her oyun, veritabanında açıklamalı sürümüyle değiştirilir: ?!, ? ve ?? işaretleri, “Hata. En iyi hamle Nc3 idi.” yorumu ve motor hattı bir varyant olarak. Mevcut açıklamalar korunur. Daha önce analiz edilmiş oyunlar da yeni bir analiz yapılmadan açıklamalarını alır.",
  "review.base.allDone": "Bu oyunların tümü zaten analiz edilmiş.",

  // --- Courbe sous l'échiquier (ReviewChart) ---
  "review.chart.section": "Oyun analizi",
  "review.chart.label": "Oyun değerlendirme grafiği",
  "review.chart.progress": "Analiz: {done} / {total} pozisyon",
  "review.chart.progressLeft": "Analiz: {done} / {total} pozisyon · yaklaşık {left} kaldı",
  "review.chart.summary": "{engine} · {quality}",
  "review.chart.summaryUnsaved": "{engine} · {quality} · kaydedilmedi",
  "review.chart.analyzedOn": "{date} tarihinde analiz edildi",
  "review.chart.stale": "eski",
  "review.chart.staleTitle": "Analizden bu yana oyunun hamleleri değişti",
  "review.chart.annotate": "Açıklama ekle",
  "review.chart.annotated": "Açıklamalar eklendi",
  "review.chart.annotateTitle":
    "?!, ? ve ?? işaretleri, yorum ve motor hattı bir varyant olarak; sonradan kaydedilecek (Ctrl+S)",
  "review.chart.redo": "Yeniden yap…",
  "review.chart.hide": "Grafiği gizle",
  "review.chart.hideTitle": "Grafiği gizle (yeniden görmek için Motorlar › Oyunu analiz et)",
  "review.chart.start": "Başlangıç",
  "review.chart.tip": "{move} · {evaluation}",
  "review.phase.middlegame": "Oyun ortası",
  "review.phase.endgame": "Oyun sonu",

  // --- Bilan par joueur (ReviewSummary) ---
  "review.summary.label": "Analiz özeti",
  "review.summary.inaccuracy": { one: "yanlışlık", other: "yanlışlık" },
  "review.summary.mistake": { one: "hata", other: "hata" },
  "review.summary.blunder": { one: "büyük hata", other: "büyük hata" },
  "review.summary.nextTitle": "Bu türdeki sonraki hamleye git",
  "review.summary.accuracyTitle": "Oyunun doğruluğu",
  "review.summary.percent": "%{n}",
  "review.summary.acpl": "Ort. kayıp",
  "review.summary.acplTitle": "Ortalama kayıp, santipiyon cinsinden",
  "review.summary.phaseTitle": "Doğruluk: {phase}",
  "review.phase.opening": "Açılış",
  "review.phase.middle": "Orta",
  "review.ai.comment": "Yapay zekâ yorumlarını ekle",
  "review.ai.noProvider": "Etkin bir yapay zekâ sağlayıcısı yok: Ayarlar > Yapay zekâ bölümünden birini seçin.",
  "review.ai.level": "Yapay zekâ düşünmesi",
  "review.ai.low": "Düşük",
  "review.ai.medium": "Orta",
  "review.ai.high": "Yüksek",
  "review.ai.noReasoning": "Bu model düşünme düzeyinin ayarlanmasına izin vermiyor: düzeyin etkisi yok.",
  "review.ai.estimating": "Maliyet tahmin ediliyor…",
  "review.ai.estimateFailed": "Maliyet tahmin edilemiyor.",
  "review.ai.tokens": "Analizden önceki tahmin: yaklaşık {input} jeton gönderilir, {output} alınır (en çok {max}).",
  "review.ai.cost": "Tahmini maliyet: {cost} (en çok {max}), {date} fiyatları.",
  "review.ai.subscription": "Claude Code aboneliği: jeton başına maliyet yok.",
  "review.ai.noPrice": "Model fiyatı bilinmiyor: maliyet tahmin edilmedi.",
  "review.ai.requests": { one: "{count} istek", other: "{count} istek" },
  "review.ai.redo": "Daha önce bir yapay zekâ tarafından yorumlanan oyunları da yorumla",
  "review.ai.baseTokens": "Yorumlanacak {games}: toplam yaklaşık {input} jeton gönderilir, {output} alınır (en çok {max}), oyun başına bir istek.",
  "review.ai.baseSubscription": "Claude Code aboneliği: jeton başına maliyet yok, ama bu {requests} aboneliğin kullanım sınırlarına sayılır; bir sınıra ulaşılırsa toplu işlem durur.",
  "review.ai.baseNone": "Yorumlanacak oyun yok: yapay zekâ hepsini zaten yorumladı.",
  "review.ai.confirmTitle": "Yapay zekâ ile yorumlansın mı?",
  "review.ai.confirmText": "Motor analizinden sonra yapay zekâ veritabanındaki {games} yorumlayacak; yorumları mevcut olanlara eklenir.",
  "review.ai.confirmGo": "Başlat",
} as const satisfies Translation<typeof fr>;
