// Section du catalogue turc : messages du Rust (commands), voir backend.ts et ../README.md (traduction de ../fr/backend-commands.ts).

import type { Translation } from "../types";
import type { backend_commands as fr } from "../fr/backend-commands";

export const backend_commands = {
  "backend.cmd.importBusy":
    "Bu veritabanında bir içe aktarma sürüyor; bittikten sonra tekrar deneyin.",
  "backend.cmd.indexMissing":
    "Bu veritabanının pozisyon dizini henüz oluşturulmadı.",
  "backend.cmd.nothingToPaste":
    "Pano bir oyun içermiyor (bir oyun veya PGN metni kopyalayın).",
  "backend.cmd.baseBusy":
    "Veritabanı başka bir işle meşgul; birazdan tekrar deneyin.",
  "backend.cmd.oldFormat":
    "Bu veritabanı eski bir biçimdeydi (sürüm {version}). “{path}” konumuna ayrıldı; yorumları ve varyantlarıyla oyunlarınıza yeniden kavuşmak için PGN dosyalarınızı yeniden içe aktarın.",
  "backend.cmd.baseNotFound": "“{path}” veritabanı bulunamadı.",
  "backend.cmd.openFailed": "“{path}” açılamadı: {error}",
  "backend.cmd.libraryWriteFailed":
    "Veritabanı listesi kaydedilemedi: {error}",
  "backend.cmd.windowClosed": "Bu pencere kapatıldı.",
  "backend.cmd.importInterrupted": "İçe aktarma görevi kesintiye uğradı: {error}",
  "backend.cmd.invalidPosition": "Geçersiz pozisyon: {error}",
  "backend.cmd.saveFailed": "Kaydedilemedi: {error}",
  "backend.cmd.gameNotFoundAfterSave":
    "Kaydettikten sonra oyun bulunamadı: {game}",
  "backend.cmd.saveInterrupted": "Kaydetme kesintiye uğradı: {error}",
  "backend.cmd.deleteFailed": "Silinemedi: {error}",
  "backend.cmd.deleteInterrupted": "Silme kesintiye uğradı: {error}",
  "backend.cmd.clipboardWriteFailed":
    "Panoya yazılamadı: {error}",
  "backend.cmd.clipboardUnavailable": "Pano erişilemiyor: {error}",
  "backend.cmd.clipboardReadFailed":
    "Panodan okunamadı: {error}",
  "backend.cmd.gameError": "Oyun {game}: {error}",
  "backend.cmd.noGamesToCopy": "Kopyalanacak oyun yok.",
  "backend.cmd.copyInterrupted": "Kopyalama kesintiye uğradı: {error}",
  "backend.cmd.pgnUnreadable": "Okunamayan PGN: {error}",
  "backend.cmd.pasteFailed": "Yapıştırılamadı: {error}",
  "backend.cmd.copiedReadFailed":
    "Kopyalanan oyunlar okunamadı: {error}",
  "backend.cmd.pasteInterrupted": "Yapıştırma kesintiye uğradı: {error}",
  "backend.cmd.writeFailed": "“{path}” yazılamadı: {error}",
  "backend.cmd.exportInterrupted": "Dışa aktarma kesintiye uğradı: {error}",
  "backend.cmd.fileWriteFailed": "“{path}” yazılamadı: {error}",
  "backend.cmd.readFailed": "“{path}” okunamadı: {error}",
  "backend.cmd.readInterrupted": "Okuma kesintiye uğradı: {error}",
  "backend.cmd.soundTooBig":
    "“{path}” bir hamle sesi için çok büyük (en fazla 5 MB).",
  "backend.cmd.playerNotFound": "Oyuncu bulunamadı (no: {id}).",
  "backend.cmd.clipboardCreateFailed":
    "Pano oluşturulamadı: {error}",
  "backend.cmd.gamesReadFailed": "Oyunlar okunamadı: {error}",
  "backend.cmd.clipboardCopyFailed":
    "Panoya kopyalanamadı: {error}",
  "backend.cmd.playerNoName": "Bu oyuncunun adı yok.",
  "backend.cmd.gameNoTournament": "Bu oyunun turnuva adı yok.",
  "backend.cmd.gameNotFound": "Oyun bulunamadı.",
  "backend.cmd.noGamesToSend":
    "Panoya gönderilecek oyun yok.",
  "backend.cmd.clipboardPlaceFailed":
    "Pano hazırlanamadı: {error}",
  "backend.cmd.clipboardInterrupted": "Pano işlemi kesintiye uğradı: {error}",
  "backend.cmd.indexBuildFailed":
    "Pozisyon dizini oluşturulamadı: {error}",
  "backend.cmd.indexBuildInterrupted":
    "Pozisyon dizini oluşturma kesintiye uğradı: {error}",
  "backend.cmd.indexDeleteFailed": "Dizin silinemedi: {error}",
  "backend.cmd.verifyFailed": "Doğrulanamadı: {error}",
  "backend.cmd.verifyInterrupted": "Doğrulama kesintiye uğradı: {error}",
  "backend.cmd.searchInterrupted": "Arama kesintiye uğradı: {error}",
  "backend.cmd.treeInterrupted": "Ağaç hesabı kesintiye uğradı: {error}",
  "backend.cmd.replaceFailed":
    "Veritabanının yeni sürümü yerine konamadı: {error}",
  "backend.cmd.backupFailed": "Yedek kopya oluşturulamadı: {error}",
  "backend.cmd.computeInterrupted": "Hesaplama kesintiye uğradı: {error}",
  "backend.cmd.compactFailed": "Sıkıştırılamadı: {error}",
  "backend.cmd.compactInterrupted": "Sıkıştırma kesintiye uğradı: {error}",
  "backend.cmd.backupInterrupted": "Yedek kopya oluşturma kesintiye uğradı: {error}",
  "backend.cmd.fileError": "“{path}”: {error}",
  "backend.cmd.restoreFailed": "Geri yüklenemedi: {error}",
  "backend.cmd.restoreInterrupted": "Geri yükleme kesintiye uğradı: {error}",
  "backend.cmd.baseWindowOpen":
    "“{name}” veritabanının penceresi açık: önce onu kapatın.",
  "backend.cmd.nameTaken":
    "Bu konumda “{name}” adlı bir veritabanı veya klasör zaten var.",
  "backend.cmd.renameFailed":
    "“{path}” klasörünün adı değiştirilemedi: {error}",
  "backend.cmd.renamedNameNotSaved":
    "Klasörün adı değiştirildi, ancak yeni ad kaydedilemedi: {error}",
  "backend.cmd.renameInterrupted": "Yeniden adlandırma kesintiye uğradı: {error}",
  "backend.cmd.engineReadInterrupted":
    "Motor okuması kesintiye uğradı: {error}",
  "backend.cmd.engineStartInterrupted":
    "Motorun başlatılması kesintiye uğradı: {error}",
  "backend.cmd.engineStopInterrupted": "Motorun durdurulması kesintiye uğradı: {error}",
  "backend.cmd.startPositionUnreadable":
    "Başlangıç pozisyonu okunamıyor: {error}",
  "backend.cmd.analysisSaveFailed":
    "Analiz kaydedilemedi: {error}",
  "backend.cmd.analysisSaveInterrupted":
    "Analizin kaydedilmesi kesintiye uğradı: {error}",
  "backend.cmd.analysisDeleteFailed":
    "Analiz silinemedi: {error}",
  "backend.cmd.analysisDeleteInterrupted":
    "Analizin silinmesi kesintiye uğradı: {error}",
  "backend.cmd.analysisReadInterrupted":
    "Analizin okunması kesintiye uğradı: {error}",
  "backend.cmd.oneGameExpected": "Bir oyun bekleniyordu.",
  "backend.cmd.gameUnreadable": "Okunamayan oyun: {error}",
  "backend.cmd.estimateInterrupted": "Tahmin kesintiye uğradı: {error}",
  "backend.cmd.gameChanged": "Yorum yapılırken oyun değiştirildi.",
  "backend.cmd.prepInterrupted": "Hazırlık kesintiye uğradı: {error}",
  "backend.cmd.linkInvalid": "Tanınmayan bağlantı: {url}",
  "backend.cmd.linkGameNotFound": "{id} numaralı oyun “{path}” içinde yok.",
  "backend.cmd.reportBadName": "Geçersiz rapor adı.",
  "backend.cmd.reportWriteFailed": "“{path}” raporu yazılamadı: {error}",
  "backend.cmd.reportOpenFailed": "“{path}” raporu kaydedildi ancak tarayıcı açamadı: {error}",
  "backend.cmd.onlineBusy":
    "Bu veritabanında zaten bir İnternet'ten içe aktarma sürüyor.",
  "backend.cmd.onlineCancelled": "İçe aktarma iptal edildi.",
  "backend.cmd.onlineNotFound": "{url} adresinde bir şey yok (sayfa bulunamadı).",
  "backend.cmd.onlineTooManyRequests":
    "Site, birkaç dakika beklemeden sonra da isteği reddediyor ({url}). Daha sonra yeniden deneyin.",
  "backend.cmd.onlineStatus": "Site {status} hatasıyla yanıt verdi ({url}).",
  "backend.cmd.onlineTooLarge": "Yanıt çok büyük ({url}).",
  "backend.cmd.onlineNetwork":
    "Siteye ulaşılamadı ({url}): {error}",
  "backend.cmd.twicNothingImported":
    "Bu veritabanına henüz The Week in Chess sayısı aktarılmadı.",
  "backend.cmd.twicNoPgn": "The Week in Chess {issue}. sayısında PGN dosyası yok.",
  "backend.cmd.twicBadZip": "The Week in Chess {issue}. sayısı okunamıyor: {error}",
  "backend.cmd.onlinePlayerInvalidName":
    "“{name}” geçerli bir kullanıcı adı değil (yalnızca harf, rakam, _ ve -).",
  "backend.cmd.onlinePlayerNotFound": "“{name}” oyuncusu bu sitede bulunamadı.",
  "backend.cmd.onlinePlayerNothingImported":
    "Bu veritabanına henüz “{name}” oyuncusunun hiçbir oyunu aktarılmadı.",
  "backend.cmd.onlinePlayerBadDate": "Geçersiz tarih: “{date}”.",
  "backend.cmd.onlinePlayerBadResponse": "Siteden okunamayan yanıt: {error}",
  "backend.cmd.printOpenFailed": "PDF açılamıyor “{path}”: {error}",
  "backend.cmd.printWriteFailed": "PDF yazılamıyor “{path}”: {error}",
  "backend.cmd.printNoGames": "Yazdırılacak oyun yok",
  "backend.cmd.printNotAvailable": "PDF yazdırma henüz kullanılamıyor",
} as const satisfies Translation<typeof fr>;
