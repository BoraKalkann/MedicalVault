# MedVault

Aile içinde e-Nabız'dan indirilen PDF raporlarını (tahlil, radyoloji, epikriz, reçete) tek bilgisayarda,
şifreli ve çevrimdışı saklayan Windows masaüstü uygulaması. Tauri 2 (Rust) + React.

- PIN ile açılan kasa: XChaCha20-Poly1305 + Argon2id, kurtarma kodu
- Kişi başına belgeler, PDF uygulama içinde bellekte gösterilir
- Tahlil değeri arama ve değer grafiği
- İsteğe bağlı asistan (Claude API, kendi API anahtarınızla); kimlik bilgileri gönderilmeden önce ayıklanır

Ayrıntılı gereksinimler: [GEREKSINIMLER.md](GEREKSINIMLER.md)

## Geliştirme

Gerekenler: Node.js, Rust (stable), Windows'ta WebView2.

```sh
npm install
npm run tauri dev
```

Testler:

```sh
cd src-tauri
cargo test
```

Release derlemesi ve dağıtım paketi:

```sh
npm run tauri build
python dagitim/paketle.py [çıktı klasörü]
```

## Asistan adı filtresi

Asistana verilen ismi denetleyen küfür listeleri repoda yok. Listeler olmadan uygulama derlenir,
ama filtre kapalıdır. Nasıl ekleneceği: [src-tauri/src/blocklist/KAYNAK.md](src-tauri/src/blocklist/KAYNAK.md)

## Lisans

[PolyForm Noncommercial 1.0.0](LICENSE): kişisel ve ticari olmayan amaçla kullanılabilir,
değiştirilip paylaşılabilir; satış ve ticari kullanım serbest değildir. Ticari kullanım için izin isteyin.

Küfür listeleri (LDNOOBW) bu lisansa dahil değildir; CC BY 4.0.
