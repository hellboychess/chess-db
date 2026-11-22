// Section du catalogue turc : mots et textes partagés par plusieurs fenêtres (voir ../README.md) (traduction de ../fr/common.ts).

import type { Translation } from "../types";
import type { common as fr } from "../fr/common";

export const common = {
  "common.ok": "OK",
  "common.cancel": "İptal",
  "common.close": "Kapat",
  "common.yes": "Evet",
  "common.no": "Hayır",
  "common.save": "Kaydet",
  "common.open": "Aç",
  "common.delete": "Sil",
  "common.rename": "Yeniden adlandır",
  "common.copy": "Kopyala",
  "common.paste": "Yapıştır",
  "common.export": "Dışa aktar",
  "common.import": "İçe aktar",
  "common.create": "Oluştur",
  "common.add": "Ekle",
  "common.remove": "Kaldır",
  "common.choose": "Seç…",
  "common.browse": "Gözat…",
  "common.start": "Başlat",
  "common.stop": "Durdur",
  "common.continue": "Devam et",
  "common.apply": "Uygula",
  "common.search": "Ara",
  "common.loading": "Yükleniyor…",
  "common.none": "Hiçbiri",
  "common.white": "Beyaz",
  "common.black": "Siyah",
  "common.games": { one: "{count} oyun", other: "{count} oyun" },
} as const satisfies Translation<typeof fr>;
