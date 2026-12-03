# Chess DB: özellikler

Chess DB, Windows için bir satranç partisi veritabanı programıdır. Milyonlarca oyunu düzenler, bir anda arar ve bir motorla incelemenize yardımcı olur. Veritabanı yönetimi için ChessBase'den, oyunların gösterimi ve analizi için lichess'ten esinlenmiştir.

Programın üç tür penceresi vardır: **Ana sayfa** (veritabanlarınızın listesi), açık her veritabanı için bir **Veritabanı** penceresi (oyunlarının listesi) ve açık her oyun için bir **Oyun** penceresi. Her pencerenin kendi menüleri, bir araç çubuğu ve bir durum çubuğu vardır; **Pencere** menüsü (ya da Ctrl+Tab) pencereler arasında geçiş yapar. **F1** pencerenin klavye kısayollarını gösterir.

## Kurulum ve diller

- Windows kurulum programı; Fransızca, İngilizce ve Türkçe.
- Arayüz **Fransızca, İngilizce veya Türkçe** olarak kullanılabilir; Ayarlar'dan seçilir. Varsayılan, Windows'un dilidir. Değişiklik anında olur.
- **Açılış adları** ayrı bir dilde seçilebilir (örneğin arayüz Fransızca, açılış adları İngilizce). Türkçe açılış adları yoktur: Türkçe arayüzde İngilizce adlar gösterilir.
- Tema: **koyu** ya da **açık**.

## Ana sayfa: veritabanlarınız

- **Veritabanlarım**: programın veritabanlarınızı sakladığı klasör (değiştirilebilir), artı başka klasörlerden **eklenen** veritabanları ve **son kullanılanlar**.
- Yeni veritabanı oluşturma, mevcut bir veritabanı ekleme, yeniden adlandırma, listeden kaldırma ya da silme (Windows Geri Dönüşüm Kutusu'na taşınır).
- **Referans veritabanı**: açılış ağacının ve her pozisyonun referans oyunlarının kullandığı veritabanı (örneğin büyük bir usta veritabanı). Yıldız işaretiyle belirtilir.
- Bir veritabanının **yedek kopyası** ve bu kopyadan **geri yükleme**.
- Veritabanı listesinde filtre (Ctrl+F).

## Oyun eklemek

- **PGN dosyalarını içe aktarma**, çok büyük olanları da (milyonlarca oyun), yorumlar, varyantlar ve açıklama işaretleriyle birlikte. Okunamayan oyunlar işaretlenir.
- **İnternetten içe aktarma** (**İnternet** düğmesi), mevcut bir veritabanına ya da yeni bir veritabanına:
  - **The Week in Chess**: 2012'den beri tüm sayılar, yalnızca son sayı, bir sayıdan ya da bir tarihten itibaren sayılar, ya da son içe aktarmadan sonra çıkan yeni sayılar;
  - **Lichess ya da Chess.com oyuncusunun oyunları**: oyuncu kartı (unvanı, oyunları ve zaman kontrollerine göre derecelendirmesi), ardından tüm oyunları, bir tarihten itibaren olanları ya da son içe aktarmadan sonrakileri; zaman kontrolü seçimi, yalnızca dereceli oyunlar, saat süresinin saklanıp saklanmayacağı. Veritabanında zaten bulunan oyunlar atlanır.
- **Yapıştırma**: başka bir veritabanından kopyalanan oyunlar ya da başka bir yerde (bir site, ChessBase…) kopyalanan bir PGN metni.

## Veritabanı penceresi: oyun listesi

- Milyonlarca oyunla bile hızlı liste: numara, Beyaz, Elo, Siyah, Elo, sonuç, turnuva, tarih, açılış ve ECO kodu, hamle sayısı, VCS sütunu (varyantlı, yorumlu ya da işaretli oyun).
- Her sütuna göre sıralama; başlıkların altında filtreler; kompakt ya da ferah görünüm.
- **Zaman kontrolü** (blitz, hızlı, klasik) her oyun için gösterilir: hızlı ve blitz oyunların satırları renkli, listenin altında bir açıklama bulunur.
- Sağda **önizleme**: seçilen oyunun küçük bir tahtası ve hamleleri (fare tekerleği ya da oklarla ilerleyin).
- **Oyuncular** sekmesi: her oyuncunun oyun sayısı, en yüksek Elo'su ve etkin olduğu yıllar. Oyuncunun kartı turnuva turnuva skorunu gösterir; Enter tuşu oyunlarını açar.
- **Turnuvalar** sekmesi: her turnuva her baskı için, yeri ve oyun sayısıyla (Rilton Cup gibi iki yıla yayılan turnuvalar tanınır).
- **Oyuncu raporu**: skor, zaman kontrolleri, sık oynanan açılışlar, en sık rakipler ve en güçlü karşılaşmalar, her renk için. Bağlantıları oyunları Chess DB'de açar.

## Arama

- Araç çubuğunda **hızlı oyuncu araması** (Ctrl+F), iki renkle birlikte.
- **Çok ölçütlü arama** (F3): oyuncular (renk önemli ya da değil), turnuva, yer, sonuç, tarihler, Elo (iki oyuncunun, birinin ya da ortalamanın), ECO kodları, hamle sayısı, zaman kontrolleri, pozisyon. **Ters** arama (eşleşmeyen oyunlar) yapılabilir; son aramalar saklanır.
- **Pozisyon arama**: önizlemedeki pozisyondan geçen oyunlar (aktarmalar dahil) ya da girilen bir pozisyon (Ctrl+E). Bulunan oyunların skoru da gösterilir.
- **Yinelenen oyunları arama**: yinelenen oyunlar silinmek üzere işaretlenir, açıklamalı sürüm korunur.

## Birden çok oyunla çalışmak

- **Çoklu seçim** (Shift, Ctrl, Ctrl+A).
- Veritabanları arasında **kopyalama ve yapıştırma**. Kopyalama, oyunları PGN olarak Windows panosuna da koyar.
- **Bir veritabanına kopyalama**: bir seçim ya da bir pozisyondaki tüm oyunlar; mevcut bir veritabanına ya da yeni bir veritabanına.
- Bir oyunu, bir seçimi, filtrelenmiş listeyi ya da tüm veritabanını **PGN olarak dışa aktarma**.
- Oyunları **silme**: üstü çizili kalırlar ve sıkıştırmaya kadar geri yüklenebilirler; gizleme seçeneği de vardır.
- **Pano veritabanı**: sağ tıkla bir turnuvanın ya da bir oyuncunun tüm oyunlarını geçici bir veritabanında toplar; bu veritabanı daha sonra kalıcı olarak kaydedilebilir.
- **Veritabanı bakımı**: pozisyon dizini, denetim, sıkıştırma (silinmiş oyunları kalıcı olarak kaldırır).

## Oyun penceresi

**Tahta**
- Fare ile oynama: tıkla-tıkla, sürükle ya da yalnızca bir taşın gidebildiği karenin üzerine tıklayın. Tek hamlesi olan bir taş tek tıklamada oynanır.
- **Heumas**, ChessBase'deki yardımlı giriş: bir taşa tıklamak en iyi hamlesini, bir kareye tıklamak o kareye giden en iyi hamleyi oynatır; sağ tıklayıp aynı yere yeniden tıklamak sıradaki öneriyi verir. Derinlik ayarlanabilir.
- **Destekli analiz**: bir taşı basılı tutarken, varış kareleri yeşilden (en iyi) kırmızıya (kötü) renklenir.
- Oyunda bulunmayan bir hamle bir **varyant** oluşturur.
- **Oklar ve daireler** (sağ tık), oyunda saklanır.
- Hamle işareti (!!, !, !?, ?!, ?, ??) lichess'teki gibi renkli olarak tahtada gösterilir.
- Oyuncular ve Elo puanları tahtanın üstünde ve altında; sonuç renkli gösterilir.
- Tahta döndürülebilir; taş simgeleri ve kare renkleri seçilebilir; taşların hızı ayarlanabilir; hamle ve alma sesleri (ya da kendi seslerinizi) kullanılabilir.
- **Pozisyon girişi** (taşların kurulması).

**Notasyon**
- **Sütunlar** halinde ya da **satır** halinde; ana varyant kalın, varyantlar parantez içinde, alt varyantlar italik.
- Varyantlar, hamleden önce ve sonra yorumlar, değerlendirme ve işaretler (ChessBase işaretleri dahil).
- ChessBase tarzı bağlam menüsü: işaretler, yorum, bir varyantı terfi ettirme ya da silme, devamını silme, hepsini temizleme.
- Katlanabilir varyantlar (her varyantın başındaki üçgen).
- **Açıklama işaretleri çubuğu**: tek tıklamayla açıklama.
- Klavyeyle gezinme: oklar, Home, End, komşu varyant (Shift+↑ / Shift+↓); ilerlerken varyant menüsü.

**Kaydetme**
- **Kaydet** (Ctrl+S) oyunu kendi veritabanına kaydeder; **Farklı kaydet** başka bir veritabanına ya da yeni bir veritabanına kaydeder. **Oyun bilgileri** (Ctrl+H) ve **yeni oyun** de buradadır.
- Değiştirilmiş bir oyun kapatılırken soru sorulur.
- Oyunu PGN olarak kopyalama (Ctrl+C); bir sitede ya da ChessBase'de kopyalanmış bir oyunu açma (Ctrl+V).

**Tahtanın çevresindeki bölgeler**
- **Motor**, **Açılış ağacı**, **Referans** (aynı pozisyondaki oyunlar, referans veritabanında, en iyiler ya da en yeniler) ve **Notasyon**: her bölge sola, sağa ya da alta taşınabilir, sekmelere alınabilir, boyutlandırılabilir ya da kapatılabilir.
- **Açılış ağacı**: pozisyonda oynanan hamleler, oyun sayısı, skor, ortalama Elo ve dikkat çeken oyuncular.
- Notasyonun başında **açılış** adı (lichess sınıflandırması).

## PDF ya da Word olarak yazdırmak

- **Oyun penceresi**: **Dosya › Yazdır…** oyunu ekrandaki haliyle (kaydedilmemiş değişiklikler dahil) bir belgeye dönüştürür, seçtiğiniz yere kaydeder ve açar.
- **Veritabanı penceresi**: oyunları seçin, sonra **Dosya › N oyunu yazdır…** ya da **bir satıra sağ tıklayıp › N oyunu yazdır…**. Bir kutu **başlık** (zorunlu, varsayılan veritabanının adı) ve isteğe bağlı bir **alt başlık** sorar; başlık ilk sayfanın üstüne ortalanır, ardından oyunlar iki sütunda art arda gelir ve bir çizgiyle ayrılır.
- **PDF ya da Word**: biçim, kaydetme kutusunda dosya türüyle seçilir (**PDF belgeleri** ya da **Word belgeleri**, .docx). Word dosyası düzenlenebilir; EB Garamond yazı tipi içine gömülüdür, bu yüzden her bilgisayarda aynı görünür. PDF, Windows'un görüntüleme motoru (WebView2) ile, yazdırma kutusu açılmadan üretilir.
- **Kitap sayfa düzeni**: A4, iki sütun metin, EB Garamond yazı tipi, notasyonda ve yorumlarda figürinler; PDF'de ve Word'de aynı düzen.
- **Diyagramlar**: yalnızca sizin işaretlediğiniz hamlelerden sonra (aşağıya bakın). Program, motorla analiz edilmiş bir oyunda bile kendiliğinden diyagram eklemez.
- **"Diyagram" işareti**: ana hattaki bir hamlenin ardından diyagram zorlamak için, açıklama işaretleri çubuğundaki **Diyagram** düğmesi ya da **hamleye sağ tıklayıp › Diyagram**. Notasyonda küçük bir tahta simgesi görünür; işaret oyunda saklanır (hamleden sonraki yorumda `[#]`).
- **Diyagram boyutu**: **Ayarlar › Yazdırma › Diyagram boyutu**: sütuna uyarlanmış (varsayılan), sütunun bir yüzdesi ya da cm veya px cinsinden sabit genişlik. Sütundan geniş bir sabit genişlik sütun genişliğine (8,05 cm) indirilir.
- **Figürinler**: **FigurineCB** yazı tipi bilgisayarda kuruluysa ve lisansı PDF'ye gömülmesine izin veriyorsa kullanılır; aksi halde programla gelen yazı tipi.

## Motorlar ve analiz

- **UCI motorları** (Stockfish, Lc0…): birden çok motor, ayarlanabilir seçenekler; acemiler için açıklamalı.
- **Canlı analiz**: 1 ile 8 arasında hat, derinlik ve hız, **değerlendirme çubuğu**, en iyi hamlenin oku. Bir motor hattı çift tıklamayla varyant olarak eklenir.
- **Tehdit** (x tuşu): rakibin, sıra ona geçseydi oynayacağı en iyi hamle.
- lichess tarzında **bir oyunun tamamının analizi**: tahtanın altında değerlendirme eğrisi, her oyuncunun yanlışlıkları, hataları ve büyük hataları, doğruluk oranı. En iyi hamle, bir açıklamayla birlikte varyant olarak eklenir. Analiz veritabanına kaydedilir ve motoru yeniden çalıştırmadan tekrar gösterilir.
- Bir **seçimin** ya da bir **bütün veritabanının** analizi; başlamadan önce tahmini süre gösterilir.
- Bir motorun **belleği (Hash)** bilgisayarın RAM'inin yarısıyla sınırlanır: çok büyük bir değer başlatılırken bu sınıra indirilir (motorlar penceresi bunu uyarır); böylece motor başlayamaz hale gelmez.
- Bir motor bir hatayla durursa, mesajı motor panelinde gösterilir ("hatayla durdu: …").
- **Hızlı**, **Dengeli** ve **Derin** analiz profilleri ya da hamle başına sabit süre.
- Değerlendirmeli PGN dışa aktarma ([%eval], lichess tarafından okunur).

## Yapay zekâ

**Ayarlar › Yapay zekâ**: yapay zekâ sağlayıcılarının listesi ve etkin olan.

- **Sunulan sağlayıcılar**: Anthropic, OpenAI, Mistral, OpenRouter, Gemini, "Diğer
  (OpenAI uyumlu)" (adresi siz yazarsınız) ve "Claude (abonelik)". Her sağlayıcının adresi önceden
  doldurulur ve değiştirilebilir; birkaç sağlayıcı ekleyebilirsiniz, yalnızca biri etkindir.
- **API anahtarı**: yapıştırın, sonra **Anahtarı kaydet**. Kaydedildikten sonra bir daha gösterilmez
  ("anahtar kayıtlı" / "anahtar yok"). **Anahtarı sil** onu siler; bir sağlayıcıyı silmek anahtarını da siler.
- **Anahtar nerede**: Windows Kimlik Bilgileri Yöneticisi'nde, asla bir dosyada değil. Sağlayıcı
  ayarları (ad, adres, model, etkin) `%APPDATA%\com.chessdb.app` altındaki `ai.json` dosyasındadır
  ve hiçbir anahtar içermez. Elle görmek ya da kaldırmak için: Denetim Masası › Kimlik Bilgileri
  Yöneticisi › Windows Kimlik Bilgileri › Genel Kimlik Bilgileri; kaydın adı
  `<sağlayıcı kimliği>.chess-db` biçimindedir (örneğin `p-18f3a…-0.chess-db`); kullanıcı adı
  sağlayıcının kimliği, hizmet `chess-db`'dir.
- **Model**: liste sağlayıcıdan istenir (**Listeyi yenile**). Her model, belirteç cinsinden bağlam
  boyutunu ve milyon belirteç başına fiyatını (girdi / çıktı) gösterir; fiyat sağlayıcı
  verirse ondan, yoksa programla gelen herkese açık fiyat tablosundan alınır. Fiyat bilinmiyorsa
  "fiyat bilinmiyor" yazar.
- **Dene**: seçilen modele kısa bir soru sorar ve yanıtını, gerçek modeli ve süreyi ya da başarısızlığın
  nedenini gösterir (anahtar reddedildi, adrese ulaşılamadı, 60 sn'lik süre aşıldı).

**Claude (abonelik)**
- Kurduğunuz ve oturum açtığınız Claude Code'u kullanır: önce onu kurup oturum açmanız gerekir.
  **Denetle** bulunup bulunmadığını, sürümünü ve oturumun açık olup olmadığını gösterir.
- Aboneliğinizin sınırları geçerlidir; hiçbir API anahtarı kullanılmaz (ortamınızdaki olası API
  değişkenleri ona aktarılmaz). Model dört takma addan seçilir: Claude Code'unki, sonnet, opus, haiku.
- Chess DB oturumunuzu asla görmez: yalnızca `claude` programını başlatır, soruyu verir ve yanıtını
  okur. Claude Code'un kimlik bilgileri dosyasını okumaz.

## Ayarlar

Dil ve açılış adları, tema, taş simgeleri, kare renkleri, koordinatlar, taşların hızı, tahtadaki işaretler, en iyi hamlenin oku, sağ tık (hamleyi geri alma ya da çizim), Heumas (derinlik, destekli analiz), piyon terfisinin otomatik vezire yapılması, sütun ya da satır halinde notasyon ve yazı tipi, sesler ve ses düzeyi, kompakt ya da ferah liste, referans veritabanı, otomatik pozisyon dizini, PGN dışa aktarmasında değerlendirmeler, yazdırmada diyagram boyutu.
