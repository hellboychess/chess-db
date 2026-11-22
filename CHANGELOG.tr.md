# Chess DB: yenilikler

Windows için bir satranç partisi veritabanı programı; ChessBase ile lichess arasında bir yerde konumlanır.
En yeni değişiklikler en üstte. Güncellemek için Chess DB'yi kapatın, ardından yeni kurulum programını çalıştırın: veritabanlarınız ve ayarlarınız korunur.

## 22 Kasım 2026 (öğleden sonra)

**İnternetten içe aktarma**
- Yeni “İnternetten içe aktar” penceresi: Ana sayfadaki **İnternet** düğmesinden ya da Dosya menüsünden; bir Veritabanı penceresinde Dosya menüsünden ya da **İnternet** düğmesinden açılır.
- Hedef veritabanını seçersiniz: mevcut bir veritabanı ya da bu iş için oluşturulan **yeni bir veritabanı**. Yeni veritabanına önerilen bir ad verilir (“The Week in Chess”, ya da “Lichess” veya “Chess.com” ve ardından oyuncunun kullanıcı adı).
- **The Week in Chess**: 2012'den beri tüm sayılar (920. sayıdan itibaren), yalnızca son sayı, bir sayıdan ya da bir tarihten itibaren sayılar, ya da son içe aktarmadan sonra çıkan yeni sayılar. Her veritabanı, aldığı son sayıyı hatırlar.
- **Bir Lichess ya da Chess.com oyuncusunun oyunları**: kullanıcı adını arayın; oyuncunun kartı görünür (unvanı, oyun sayısı ve zaman kontrollerine göre derecelendirmesi). Ardından tüm oyunlarını, belirli bir tarihten sonrakileri ya da son içe aktarmadan sonraki yeni oyunları içe aktarabilirsiniz. Zaman kontrollerini (Bullet, Blitz, Hızlı, Klasik, Yazışmalı) seçebilir, yalnızca dereceli oyunları alabilir ve her hamlenin saat süresini saklayıp saklamayacağınıza karar verebilirsiniz. Veritabanında zaten bulunan oyunlar atlanır; varyantlar (Chess960 gibi) hiçbir zaman içe aktarılmaz.
- İçe aktarma sırasında pencere gizlenebilir: durum çubuğu ilerlemeyi gösterir, bir tıklama pencereyi yeniden açar. **Durdur** düğmesi, şimdiye kadar içe aktarılanları korur.

## 22 Kasım 2026 (sabah)

**Diller**
- Arayüz **Fransızca, İngilizce ve Türkçe** olarak kullanılabilir; Ayarlar'dan seçilir (değişiklik anında olur, yeniden başlatmaya gerek yoktur). Varsayılan, Windows'un dilidir.
- **Açılış adlarının** dili ayrıca ayarlanabilir (örneğin arayüz Fransızca, açılış adları İngilizce).
- Analizin yazdığı yorumlar (“Büyük hata. En iyi hamle Nc3 idi.”) arayüzün diline uyar.
- Kurulum programı Fransızca, İngilizce ve Türkçe.

**Oyuncular**
- Bir oyuncunun üzerinde sağ tık menüsü.
- **Oyuncu raporu**: bir web sayfasında oyuncunun skoru, zaman kontrolleri, sık oynadığı açılışlar, en sık rakipleri ve en güçlü karşılaşmaları (her renk için) gösterilir. Sayfadaki bağlantılar oyunları Chess DB'de açar.
- Hamle ve alma sesleri lichess'ten alındı.

## 21 Kasım 2026

- Windows için ilk **kurulum programı**.

## 19 Kasım 2026

**Analiz**
- lichess tarzında **bir oyunun tamamının analizi**: tahtanın altında değerlendirme eğrisi, her oyuncunun yanlışlıkları, hataları ve büyük hataları, doğruluk oranı ve varyant olarak eklenen en iyi hamle. Analiz veritabanına kaydedilir.
- **Seçilmiş birkaç oyunun ya da bütün bir veritabanının** analizi; başlamadan önce tahmini süre gösterilir.
- Motor için üç analiz profili (Hızlı, Dengeli, Derin) ve motor seçeneklerinin açıklamaları.
- En iyi hamlenin oku; değerlendirmeli PGN dışa aktarma.

**Tahta ve giriş**
- Çizilen oklar ve daireler oyunda saklanır.
- Hamle işareti (!!, !, ?…) lichess'te olduğu gibi tahtada gösterilir.
- Yalnızca bir hamlesi olan bir taşa tıklamak o hamleyi oynar; piyon terfisi isteğe bağlı olarak otomatik vezire yapılır.
- Her pencerede hızlı işlemler çubuğu ve açıklama işaretleri çubuğu.
- **Hamleden önce yorum** (Ctrl+Shift+A).

**Veritabanları**
- Her oyunun **zaman kontrolü** (blitz, hızlı, klasik): renkli liste ve zaman kontrolüne göre arama; ters arama.
- Bir veritabanında **yinelenen oyunları arama**.
- **Turnuvalar** sekmesi; geçici **Pano** veritabanı (bir turnuvanın ya da bir oyuncunun tüm oyunları, sağ tıkla tek hamlede).

## 18 Kasım 2026

- **lichess tarzı Oyun penceresi**: tahtanın etrafında oyuncular ve Elo puanları, değerlendirme çubuğu, Motor bölgesi, Referans bölgesi (pozisyonun oyunları).
- **Veritabanı bakımı**: sıkıştırma, yedek kopya ve geri yükleme, yeniden adlandırma, silme.
- **Bir veritabanına kopyalama** (seçili oyunlar ya da bir pozisyondaki tüm oyunlar).
- Çok büyük veritabanlarının hızlı açılması (11,7 milyon oyunluk denemede).

## 17 Kasım 2026

- **Kaydet** (Ctrl+S) ile bir oyunu kaydetme, oyun bilgileri, yeni oyun, geri alınabilir silme.
- PGN olarak **kopyalama, yapıştırma, dışa aktarma** (bir oyun, bir seçim ya da bir veritabanı).
- **Çok ölçütlü arama** (oyuncular, turnuva, tarihler, Elo, ECO, sonuç…).
- **Açılış ağacı** ve pozisyonun istatistikleri.
- **Pozisyon arama** ve açılış adları (lichess sınıflandırması; Türkçe arayüzde adlar İngilizcedir).
- **UCI motorları** (Stockfish, Lc0…): birden çok hat, varyant olarak ekleme.
- **Oyuncular** sekmesi, çoklu veritabanları ve ayrı pencereler (Ana sayfa, Veritabanı, Oyun).
- Etkileşimli tahta, eksiksiz notasyon (varyantlar, yorumlar, işaretler), ChessBase tarzı notasyon menüsü.

## 16 Kasım 2026

- İlk sürümler: PGN dosyalarının içe aktarılması (yorumlar, varyantlar ve işaretlerle birlikte), oyun listesi, tahta ve notasyon.
