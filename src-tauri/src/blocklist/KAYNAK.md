# Kelime listeleri

Asistana verilen ismi denetleyen küfür/hakaret listeleri repoda tutulmaz. Listeler yoksa
uygulama yine derlenir, ama isim filtresi kapalıdır (derlemede uyarı çıkar) ve küfür testleri atlanır.

Filtreyi açmak için bu klasöre şu dosyaları koyun (her satırda bir kelime ya da ifade):

- `en.txt`: LDNOOBW listesindeki `en` dosyası
- `tr.txt`: LDNOOBW listesindeki `tr` dosyası
- `ek.txt`: (isteğe bağlı) ek Türkçe kelimeler
- `test.txt`: (isteğe bağlı) `cargo test`te yakalanması beklenen örnekler

LDNOOBW: "List of Dirty, Naughty, Obscene, and Otherwise Bad Words",
https://github.com/LDNOOBW/List-of-Dirty-Naughty-Obscene-and-Otherwise-Bad-Words
Lisans: Creative Commons Attribution 4.0 International (CC BY 4.0), https://creativecommons.org/licenses/by/4.0/

Listeler yalnız asistana verilen ismi denetlemek için kullanılır; sohbet mesajlarına uygulanmaz
(listelerde tıbbi sorularda geçen anatomik kelimeler de var).
