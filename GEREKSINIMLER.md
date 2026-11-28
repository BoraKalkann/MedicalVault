# MedVault — Gereksinimler

Aile içinde e-Nabız'dan indirilen PDF raporları (tahlil, MR/radyoloji, epikriz, reçete) kaybolmasın diye
tek bilgisayarda, şifreli ve çevrimdışı saklayan masaüstü uygulaması. Kullanıcı bilgisayardan pek anlamayan
biri (ör. baba): uygulama tek exe ile açılmalı, hiçbir şey kurdurmamalı, yavaş PC'de hızlı çalışmalı.

## 1. Teknoloji kararları

| Karar | Seçim | Neden |
|---|---|---|
| Masaüstü çatısı | Tauri 2 (Rust) | Tek exe; Windows'taki WebView2'yi kullanır, Electron gibi tarayıcı gömmez (daha küçük, daha az RAM). |
| Arayüz | React (hafif, düz CSS) | PDF'ler WebView2'nin kendi görüntüleyicisiyle uygulama içinde gösterilebilir. Ağır bileşen kütüphanesi yok. |
| Veritabanı | SQLite, exe'ye gömülü | Sunucusuz, kurulumsuz, tek dosya. Tam metin arama (FTS5) dahili. |
| Dağıtım | Taşınabilir exe + yanında veri klasörü | Kurulum yok; klasörü kopyalamak = yedek. |

## 2. Fonksiyonel gereksinimler

| No | Gereksinim | Ayrıntı |
|---|---|---|
| F1 | İlk kurulum | İlk açılışta tam 6 rakamlı PIN belirlenir (iki kez girilir), 20 karakterlik kurtarma kodu üretilip ekranda gösterilir; "Kurtarma kodunu yedekledim" işaretlenmeden geçilmez. Kod bir daha gösterilmez. |
| F2 | Kilit ekranı | Her açılışta PIN sorulur; PIN olmadan hiçbir veri okunamaz. 5 yanlış denemede 60 sn bekleme (sayaç diskte, yeniden başlatma sıfırlamaz). Otomatik kilit yok. |
| F3 | Şifre işlemleri | Şifre değiştirme; şifre unutulursa kurtarma koduyla yeni şifre belirleme. |
| F4 | Kişiler | PIN'den sonra Kişiler ekranı açılır. Kişi yoksa önce kişi eklenir (ad, soyad; e-Nabız'daki gibi). Kişi kartında tahlil ve radyoloji sayısı. Kişi sayfasında "Düzenle": ad/soyad düzeltme; aynı pencerede "Kişiyi sil". Silme, belge sayısını gösteren onayla; kişi, bütün belgeleri ve şifreli PDF'leri kalıcı silinir (saklanacak belgeler önce başka kişiye taşınır). |
| F5 | Belge ekleme | Kişi sayfasında, PDF'i "PDF ekle" ile seçerek veya pencereye sürükleyerek; aynı anda birden fazla dosya. Aynı PDF ikinci kez eklenmez (SHA-256), atlandığı bildirilir. |
| F6 | Otomatik okuma | Form yok: e-Nabız tahlil (yeni, eski ve Almanca biçim) ve Teleradyoloji raporundan ad soyad, tarih, sağlık tesisi; radyolojide ayrıca klinik ve tetkik adı okunur, tür de PDF'ten anlaşılır ve belge doğru sekmeye gider. PDF'teki isim açık kişiyle uyuşmazsa sorulur (başka kayıtlı kişiye ekle / yine de ekle / ekleme). Tanınmayan PDF'te tür, tarih, başlık, hastane, bölüm elle girilir. |
| F7 | Listeleme | Kişi sayfasında Tahliller ve Radyoloji sekmeleri; liste BELGE TARİHİNE göre yeniden eskiye (eklenme sırası değil), yıllara ayrılmış. |
| F8 | Arama ve filtre | Başlık, hastane, bölüm, not, dosya adı ve PDF metninin tamamında arama (Türkçe karaktersiz yazım da bulur: "ure" → "Üre"). Arama yalnız açık kişinin, açık sekmedeki türde belgelerinde yapılır (tahlil ve radyoloji karışmaz); sonuçta eşleşen kelime vurgulu bir parça görünür. Tarih aralığı filtresi sonra. |
| F9 | PDF önizleme | Belgeye tıklanınca solda PDF (WebView2 görüntüleyicisi), sağda bilgi paneli. PDF uygulamaya özel `vault://` adresinden verilir; şifresi bellekte çözülür, diske şifresiz kopya ve önbellek yazılmaz, kasa kilitliyse verilmez. |
| F11 | Düzenleme ve silme | Belge bilgilerini düzeltme (kişi, tür, tarih, sağlık tesisi; radyolojide tetkik adı ve bölüm). Kişi değişirse belge o kişiye taşınır. Silme onaylı ve kalıcı: kayıt ve şifreli PDF silinir. |

## 3. Fonksiyonel olmayan gereksinimler

| No | Gereksinim | Hedef |
|---|---|---|
| N1 | Kurulum | Tek exe; kurulum ve yönetici izni yok. Veri, exe'nin yanındaki `MedVault-Data/` klasöründe. |
| N2 | Hedef makine | Windows 10/11 64-bit (hedef PC 64-bit; 32-bit derleme gerekmiyor), 4 GB RAM, HDD. |
| N3 | Performans | Açılış ≤ 3 sn (HDD), RAM ≤ 200 MB, exe ≤ 15 MB. Adım 1 ölçümü (geliştirme PC'si, SSD): 0.4 sn, 131 MB, 4.1 MB. Low-end ölçümü Adım 7'de. |
| N4 | Şifreleme | PC başına tek PIN (tam 6 rakam; riski bilinerek seçildi: kopyalanan veri klasörüne çevrimdışı deneme yapılabilir). XChaCha20-Poly1305; Argon2id 64 MB, 10 tur (geliştirme PC'sinde ~0.4 sn/deneme). Rastgele ana anahtar; şifreden (Argon2id) ve kurtarma kodundan türetilen anahtarlarla ayrı ayrı sarılır. PDF'ler ve veritabanı bu anahtarla şifreli. Veritabanı bellekte açılır, diske tek parça şifreli yazılır (SQLCipher yok, ek derleme aracı gerekmez). |
| N5 | Düz veri diske yazılmaz | Önizleme bellekten yapılır; uygulama şifresiz dosya yazmaz. |
| N6 | Çevrimdışı | Hiçbir ağ bağlantısı yok; veri bilgisayardan çıkmaz. |
| N7 | Sağlamlık | Ekleme/silme yarıda kesilse (elektrik gitse) veri bozulmaz. |
| N8 | Arayüz | Türkçe, büyük yazı, sade; en sık işler (ekle, bul, aç) ≤ 3 tık. |

## 4. Kapsam dışı

e-Nabız entegrasyonu (halka açık API yok), DICOM/MR görüntü görüntüleyici, bulut veya PC'ler arası senkron,
mobil uygulama, taranmış belgede metin tanıma (OCR).
Uygulama içi dışa aktarma/yazdırma (eski F10) ve yedekleme/geri yükleme (eski F12): Bora'nın kararıyla
çıkarıldı (2026-11-23).

## 5. Sonraki sürüm (Adım 7'den sonra)

| No | Özellik | Ayrıntı |
|---|---|---|
| S1 | Yarı otomatik e-Nabız içe aktarma | Uygulama içi pencerede kullanıcı e-Nabız'a kendisi giriş yapar; indirdiği PDF otomatik arşive eklenir, tarih/hastane PDF metninden önerilir. Şifre saklanmaz, tam otomatik bot yok. |
| S2 | Asistan (isteğe bağlı) | Model Claude Sonnet 5.5 (`claude-sonnet-5-5`). Arayüz: kilit ekranı dışındaki her ekranın sağ alt köşesinde duran bir düğme; tıklayınca küçük-orta boy pencere açılır, bir daha tıklayınca kapanır (tam ekran ya da ayrı sekme değil). Pencere bulunulan kişiyle açılır, kişi pencereden değiştirilebilir. Varsayılan kapalı; ilk açılışta bir kez açık onay. Hem genel tıbbi soruları hem kişinin kendi verisiyle ilgili soruları cevaplar ("2023'te şekerim kaçtı", "TSH'im nasıl gidiyor", "bu rapor ne diyor"). Veriye uygulamanın araçlarıyla erişir (tahlil değer araması, belge metni); yalnız soruyla ilgili değerler ya da rapor metni gönderilir. Ad soyad, TC ve doğum tarihi gönderilmez; rapor metninden kimlik satırları önce ayıklanır. Her cevabın altında gönderilen verinin dökümü görünür. Sağlık dışı sorulara (ör. "muz hangi renk") cevap vermez, yalnız sağlık konularında yardımcı olabileceğini söyler; yiyeceğin sağlığa etkisi sağlık sorusu sayılır. Genel tedavi ve yaşam tarzı sorularını cevaplar ("TSH nasıl düşer": nedenleri, kullanılan tedavi türleri, beslenme, doktorun neye bakacağı). Kişiye özel teşhis koymaz; ilaç başlatma, bırakma ya da doz değiştirme önermez, bunları doktora yönlendirir; acil belirtide 112'ye yönlendirir. Sohbetler kasada şifreli saklanır. API anahtarı kasada şifreli durur, exe'ye gömülmez. |
| S3 | Tahlil değerleri ve grafik | e-Nabız tahlil PDF'indeki satırlar (tahlil, sonuç, birim, referans) ayrı `sonuclar` tablosuna ayrıştırılır; bir değerin zaman içindeki grafiği çizilir. Zorluk: PDF'te sonuçlar iki kez geçiyor, referanslar çok satırlı olabiliyor, "< 0.40" gibi değerler var. Değerlerin okunması ve değer araması Adım 5'te yapıldı (`lab.rs`). Grafik de yapıldı (2026-11-23): değer aramasında tahlil grubunun başında, aynı birimde en az 2 sayısal ölçüm varsa; nokta tıklanınca rapor açılır. |

## 6. Kısıtlar ve riskler

- **WebView2:** Windows 10/11'de genelde yüklü; yoksa uygulama açılmaz.
- **SmartScreen:** İmzasız exe ilk açılışta uyarı verir; ilk açılışı kurulumu yapan kişi geçer.
- **Kayıp:** Şifre ve kurtarma kodu birlikte kaybolursa veri kurtarılamaz (gerçek şifrelemenin bedeli).
- **Yedek:** Uygulama içi yedekleme yok. Bilgisayar bozulursa veri gider; yedek için exe'nin yanındaki `MedVault-Data/` klasörü elle kopyalanmalı (şifreli olduğu için kopyası da okunamaz).

## 7. Yol haritası

| Adım | İş |
|---|---|
| 0 | Bu dosya |
| 1 | Tauri iskeleti: boş pencere, exe boyutu ve RAM ölçümü |
| 2 | Veri katmanı: SQLite şeması, veri klasörü |
| 3 | Şifre: kurulum, kilit ekranı, şifreleme, kurtarma kodu |
| 4 | Kişiler, PDF'ten otomatik belge ekleme, kişi sayfasında tarihe göre listeler |
| 5 | PDF önizleme, arama, belge ve kişi düzenleme/silme |
| ~~6~~ | ~~Dışa aktarma ve yedekleme~~ (çıkarıldı, 2026-11-23) |
| 7 | Paketleme ve low-end makinede test |
