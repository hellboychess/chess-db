// Tous les textes à l'écran, par langue. La version turque sort du même montage (SPEC.md § 3).
// Termes turcs repris du catalogue du logiciel (src/lib/i18n/tr) : destekli analiz, büyük hata,
// doğruluk, veritabanı, Koyu / Açık.
export type Lang = 'fr' | 'tr';

export type Texts = {
  s1Title: string; s1Sub: string; s2Label: string; s2Title: string; s3Label: string; s3Title: string; s3Sub: string;
  s3Sources: string[]; s3Badge: string; s4Label: string; s4Title: string; s4Count: string; s6Label: string; s6Title: string; s6Sub: string;
  s7Label: string; s7Title: string; s7Sub: string; s7Event: string; s7Pct: (n: number) => string; s8Title: string; s9Line: string;
};

export const TEXTS: Record<Lang, Texts> = {
  fr: {
    s1Title: 'Des millions de parties.',
    s1Sub: 'Une seule fenêtre pour les comprendre.',
    s2Label: 'Base de 11 741 260 parties',
    s2Title: 'Toute la base, sans attendre.',
    s3Label: 'Import',
    s3Title: 'Lichess, Chess.com, TWIC, PGN.',
    s3Sub: 'Vos parties arrivent dans votre base.',
    s3Sources: ['Lichess', 'Chess.com', 'TWIC', 'Fichiers PGN'],
    s3Badge: 'Votre base',
    s4Label: 'Recherche',
    s4Title: 'Un joueur, en un instant.',
    s4Count: '11 741 260 → 7 857',
    s6Label: 'Heumas · analyse assistée',
    s6Title: 'Tenez une pièce.',
    s6Sub: 'Vert : le meilleur coup. Rouge : à éviter.',
    s7Label: 'Analyse de partie',
    s7Title: 'Chaque erreur, trouvée.',
    s7Sub: 'Précision de chaque joueur.',
    s7Event: 'gaffe',
    s7Pct: (n: number) => `${n} %`,
    s8Title: 'Sombre ou clair.',
    s9Line: 'Windows · Français · English · Türkçe',
  },
  tr: {
    s1Title: 'Milyonlarca oyun.',
    s1Sub: 'Hepsini anlamak için tek pencere.',
    s2Label: '11.741.260 oyunluk veritabanı',
    s2Title: 'Tüm veritabanı, beklemeden.',
    s3Label: 'İçe aktarma',
    s3Title: 'Lichess, Chess.com, TWIC, PGN.',
    s3Sub: 'Oyunlarınız veritabanınıza gelir.',
    s3Sources: ['Lichess', 'Chess.com', 'TWIC', 'PGN dosyaları'],
    s3Badge: 'Veritabanınız',
    s4Label: 'Arama',
    s4Title: 'Bir oyuncu, bir anda.',
    s4Count: '11.741.260 → 7.857',
    s6Label: 'Heumas · destekli analiz',
    s6Title: 'Bir taşı basılı tutun.',
    s6Sub: 'Yeşil en iyi hamle, kırmızı kötü.',
    s7Label: 'Oyun analizi',
    s7Title: 'Her hata bulunur.',
    s7Sub: 'Her oyuncunun doğruluğu.',
    s7Event: 'büyük hata',
    s7Pct: (n: number) => `%${n}`,
    s8Title: 'Koyu ya da açık.',
    s9Line: 'Windows · Français · English · Türkçe',
  },
};
