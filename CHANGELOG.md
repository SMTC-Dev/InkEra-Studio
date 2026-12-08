# CHANGELOG

---

**Oluşturulma Tarihi:** 2026-02-12
**Son Değiştirilme Tarihi:** 2026-11-17
**Düzenleyen:** Samet Cırık & Google Gemini

---

## 2026-12-08

- **Eklenenler**
  - **Parametrik Fırça ve Silgi Motoru (`src/main/rust/src/tool.rs`, `lib.rs`):** Fırça ucuna sertlik (`hardness` + *smoothstep* geçişi), adım aralığı (`spacing_ratio`), opaklık (`opacity`), minimum basınç oranı (`min_size_ratio`) ve deterministik kağıt dokusu (`grain`) parametreleri ile `setBrushParams` FFI bağlaması eklendi; silgi aracının aktif fırça ucunun form ve doku ayarlarını ortak kullanması sağlandı.
  - **`.inkbrush` Preset Sistemi (`BrushService.java`):** `~/.config/inkera/brushes/presets/` dizinini kategori bazlı tarayan ve ilk açılışta 5 varsayılan fırçayı (`G-Pen Classic`, `Maru-Pen İnce`, `Kurşun Kalem 2B`, `Kömür (Charcoal)`, `Yumuşak Fırça`) QR paylaşımına uygun hafif JSON formatında oluşturan servis eklendi.
  - **Çizim Ekranı Fırça / Silgi Seçici (`WorkspaceController`, `workspace_main.fxml`):** Sol araç paneline `.inkbrush` önayar seçici eklendi ve hız tabanlı basınç hassasiyetinin seçili fırça profiline göre dinamik güncellenmesi sağlandı.

- **Düzeltilenler**
  - **Java Modül Erişimi (`module-info.java`):** Gson'un `.inkbrush` serileştirme/okuma işlemlerinde `InaccessibleObjectException` hatasını gidermek için `com.inkera.services` paketi `com.google.gson` modülüne açıldı.

---

## 2026-12-03

- **Eklenenler**
  - **Tam Alan 3D Sahne Görünümü & Kamera Kontrolü (`ThreeDEditorWindow`):** Ortadaki sabit beyaz kanvas kaldırıldı; sol alan tam boyutlu koyu (`#181819`) 3D render görünümüne dönüştürüldü, fare sürükleme/scroll ve sağ paneldeki kamera kaydırıcılarıyla pozlama senkronize edildi ve `A4 Dikey`, `A4 Yatay`, `16:9` oran çerçeveleri eklendi.
  - **Zemin Perspektif Grid'i ve Seçimi (`drawGroundGrid`):** Rust tarafına zemin grid çizimi eklendi; grid sıklığı ayarlanabilir hale getirildi ve grid verisinin InkEra 3D formatına aktarılıp aktarılmayacağı radio button ile seçilebilir yapıldı.
  - **InkEra 3D Formatı (`.i3d`):** `~/.config/inkera/3d/` altında sahne, kamera, grid ve keskin kenar ayarlarını `I3D1` ikili başlığı ve JSON üstveri yapısında saklayan hafif format yazımı eklendi.
  - **Yırtılmasız Önizleme Döngüsü (`renderScenePreview` & `AnimationTimer`):** Önizleme çizimi tek FFI çağrısında birleştirildi ve `AnimationTimer` ile frame başına senkronize edilerek sürükleme sırasında ekran yırtılması ve gereksiz kanvas sıfırlama logları giderildi.
  - **Z-Buffer Derinlik Elemesi ve Gradyan Işık Yüzeyi (`src/main/rust/src/lib.rs`):** Arka çizgiler kapalıyken (`!show_back_lines`) piksel bazlı derinlik tamponu (`zbuf`) ile gizli yüzey/iç detay elemesi, ön/dış kenar çizimi ve yalnızca Gradyan modunda yüzey tonlaması eklendi.
  - **Binary `.ink3d` Formatı (`i3d_format.rs`) ve Klasörlü 3D Galeri (`ThreeDGalleryController`):** Eski JSON tabanlı `.i3d` yapısı `zlib` sıkıştırmalı ikili `I3D2` formatına (`.ink3d`) taşındı; `~/.config/inkera/3d/` altında iç içe klasör/grup oluşturma ve gezinti desteği eklendi.
  - **Proxy/LOD Hızlı Önizleme ve Alt-Orta Toast (`ThreeDEditorWindow`, `style.css`):** Fare sürükleme/scroll sırasında 12 bin kenarlık hafif proxy ile akıcı hareket, bırakıldığında alt-ortada `ProgressBar` toast'ı ile tam detay (Z-Buffer) geçişi eklendi.
  - **Genişletilmiş 3D Kontrolleri ve GLB/OBJ Desteği (`mesh_loader.rs`, `ThreeDEditorWindow`):** GLB `byteStride`/sıra bağımsız okuma düzeltildi ve Wavefront `.obj` (çokgen fan triangülasyonu + negatif indeks destekli) eklendi; orta tıkla kamera taşıma (pan), çizgi kalınlığı, ayrı çizgi/ışık materyali renk seçicileri ve tüm slider'lara sayısal giriş kutuları eklendi.
  - **2D Çizim Ekranına `.ink3d` Rehber Aktarımı (`WorkspaceController`, `renderI3dToNewLayer`):** Sağ araç çubuğundaki 3D rehber butonu (`cubeGuideBtn`) doğrudan `~/.config/inkera/3d/` klasöründen `.ink3d` seçip aktif tuval çözünürlüğüne orantılı şekilde yeni bir şeffaf katmana (`3D: ...`) aktaracak hale getirildi.

- **Düzeltilenler / Optimizasyonlar**
  - **Ön-Hesaplanmış Silüet Adayları (`mesh_loader.rs` & `lib.rs`):** Her karede yeniden kurulan `HashMap` kaldırıldı; komşu üçgen normalleri model yüklenirken tek seferde `SilhouetteCandidate` listesine çıkarılarak kare başına silüet taraması `O(N)` düz döngüye indirildi.
  - **Sıfır Kopya (Zero-Copy) ve Kalıcı Tamponlar (`InkEraEngine`):** `renderScenePreview` içindeki üçgen/kenar `clone()` çağrıları kaldırıldı; yeniden kullanılabilir `zbuf` ve `silhouette_buf` tamponları ile kare başına bellek ayırma yükü ortadan kaldırıldı.
  - **Erken Eleme ve Kesik Çizgi İyileştirmesi:** Ekran dışı üçgen/kenarlar için erken eleme (`frustum reject`) eklendi; `draw_single_z_tested_edge` içinde 0.5px örnekleme ve `z_bias` ayarıyla Z-Buffer kaynaklı çizgi kopmaları azaltıldı.

---

## 2026-12-02

- **Eklenenler**
  - **Rust Çizim & Katman Motoru (`src/main/rust`):** C++ tabanlı motor (`src/main/cpp`) Rust (`cdylib` + `flate2` zlib sıkıştırma) üzerine taşındı; JavaFX tarafıyla Project Panama (FFM API) üzerinden sıfır kopya (`Arena` / `MemorySegment`) iletişim ve `catch_unwind` koruması eklendi.
  - **3D Rotasyon ve Küp Rehberi (`src/main/rust/src/math3d.rs`):** `(i, j, k) * Rx(A) * Ry(B) * Rz(C)` matris dönüşümü, perspektif/ortografik izdüşüm (`project_to_canvas`), tel kafes küp çizimi (`draw_wireframe_cube`) ve birim testleri (`cargo test`) eklendi; çizim ekranındaki sağ araç çubuğuna (`workspace_main.fxml`, `WorkspaceController`) küp rehberi butonu (`cubeGuideBtn`) bağlandı.
  - **GLB / STL Mesh Yükleyici ve Keskin Kenar Çıkarıcı (`src/main/rust/src/mesh_loader.rs`):** Binary/ASCII STL ve glTF 2.0 binary (GLB) dosyalarını okuyan, bounding box merkezine/ölçeğine normalize eden ve normal açı eşiğine göre keskin kenarları (`extract_feature_edges`) çıkaran modül ile `loadGuideMesh` / `renderGuideMesh` FFI fonksiyonları eklendi.
  - **3D Sahneler Sekmesi ve Bağımsız 3D Sahne Masası:** Ana menüye **3D** sekmesi (`home.fxml`, `HomeController`), `~/.config/inkera/3d` kayıtlarını listeleyen `3d_gallery.fxml` + `ThreeDGalleryController` ve GLB/STL yükleme, X/Y/Z rotasyon, ölçek, perspektif ve keskin kenar açısı ayarları sunan bağımsız `ThreeDEditorWindow` penceresi eklendi.

- **Değiştirilenler / Kaldırılanlar**
  - **C++ Motorun Kaldırılması:** Eski C++ kaynakları ve CMake yapılandırması (`src/main/cpp`) bu kopyadan kaldırılarak yerini Rust motoruna bıraktı.

---

## 2026-11-17

- **Eklenenler**
    - **Pürüzsüz Fırça Motoru (Anti-Aliasing):** C++ tarafındaki fırça ucuna (`Pencil.hpp`), yarıçap hesaplamalarına dayalı gerçek *SrcOver* Alpha Blending ve kenar yumuşatma (anti-aliasing) eklendi.
    - **Yumuşak Silgi (Destination Out):** Silgi modu için opaklık değerini kademeli olarak düşüren ve lekeleri (artifacts) engelleyen yeni bir alfa eksiltme algoritması yazıldı.
    - **Krita Tarzı Araç Geçişi:** `E` tuşuna basıldığında aktif araç ile silgi arasında geçiş yapan (Toggle) pratik kısayol yapısı entegre edildi.
    - **Space ile Canvas Pan (Grab):** `Space` tuşuna basılı tutarken tuvalde gezinmeyi (mouse drag) sağlayan endüstri standardı navigasyon eklendi.
    - **Hıza Bağlı Fırça Kalınlığı (G-Pen):** Fırçanın hızı arttıkça (iki nokta arasındaki süreye bağlı olarak) çizginin inceldiği, yavaşladıkça kalınlaştığı G-Pen dinamikleri `WorkspaceController`'a eklendi.
    - **Akümülatör Destekli Spacing:** Bresenham algoritması kaldırılarak yerine fırça adımlarını (spacing) bir hafızada (accumulator) tutan ve piksellerin üst üste binip siyah lekeler oluşturmasını kesin olarak engelleyen yeni `Tool.hpp` çizgi algoritması yazıldı.
    - **Kavis Yumuşatma (Bezier Interpolation):** Tabletten (veya fareden) gelen ayrık ve doğrusal noktaları, Quadratic Bezier kavislerine dönüştürerek köşeli (çokgen) çizim hatalarını yok eden *Spline Smoothing* sistemi Java tarafında kodlandı.

- **Düzeltilenler / Optimizasyonlar**
    - **Undo/Redo Bellek Sızıntısı:** Silme, taşıma veya adlandırma işlemlerinde başarısız çağrıların Undo geçmişini kirletmesi (boş snapshot alması) ve Redo sınırını (MAX_UNDO_STEPS) aşması düzeltildi.
    - **Katman Hiyerarşisi:** C++ alt katmanı ile JavaFX UI katmanı arasındaki indeks tersliği düzeltildi. Artık listede en üstte olan katman, tuvalde de gerçekten en üstte render ediliyor.
    - **Çift FXML Çakışması:** Sistemde büyük/küçük harf duyarlılığından kaynaklanan çift `Gallery.fxml` / `gallery.fxml` hatası temizlendi.
    - **Kopyala/Yapıştır Hataları:** Fırça kısayollarında yanlışlıkla tetiklenen "PNG Dışa Aktar" (Export) blokları temizlendi.
    - **JavaFX Dosya Import Hatası:** `WorkspaceController` içinde eksik olan `java.io.File` importu eklendi.

---

## 2026-05-03

- **Eklenenler**
    - **C++ Çizim Motoru:** Project Panama kullanılarak JavaFX ile sıfır gecikmeli (zero-copy) iletişim kuran, yüksek performanslı C++ render motoru entegre edildi.
    - **Çoklu Katman (Layer) Mimarisi:** `LayerManager` sınıfı ile desteklenen, her biri kendi piksel belleğine (vector<uint32_t>) sahip bağımsız katman sistemi oluşturuldu.
    - **Gelişmiş Katman Paneli (UI):** Arayüze katmanları görünür/görünmez yapma, silme ve sürükle-bırak (Drag & Drop) ile hiyerarşi değiştirme yeteneklerine sahip özel hücre (Custom ListCell) yapısı eklendi.
    - **Bresenham Çizgi Algoritması:** Yüksek hızlı fare/kalem hareketlerinde (polling rate kaynaklı) oluşan piksel boşluklarını matematiksel olarak kusursuzca dolduran algoritma motor seviyesinde uygulandı.

- **Düzeltilenler / Optimizasyonlar**
    - **Dinamik Zoom Koruması:** Culling sorununu ve GPU doku sınırını (8192x8192) aşmayı önlemek için, kanvas boyutuna göre kendini otomatik limitleyen matematiksel zoom koruması getirildi.
    - **Bölgesel Render (Regional Rendering):** JavaFX tarafındaki bellek darboğazını ve yarım saniyelik kasmaları çözmek için, `AnimationTimer` destekli 60 FPS sabitleyici ve C++ tarafında sadece "Kirli Dikdörtgen" (Dirty Region) alanını işleyen üst düzey optimizasyon kodlandı.
    - **Linux/Wayland Donanım İvmelendirmesi:** Arch Linux ve Mesa sürücülerinde yaşanan `NullPointerException`, ekranda yırtılma (tearing) ve donanımsal reddedilme sorunları; JavaFX'in `es2` (OpenGL) motoru ve `forceGPU` bayrakları zorlanarak kalıcı olarak çözüldü.

---

## 2026-05-01

- **Eklenenler**
    - **Grafik Tablet Ayarları:** Ayarlar menüsüne donanım yapılandırması için özel bir sekme eklendi.
    - **İnteraktif Basınç Eğrisi:** Kalem basınç hassasiyetini görsel olarak ayarlamak için sürüklenebilir Kuadratik Bezier eğrisi (1:1 doğrusal referans çizgisi ve sıfırlama işlevi ile birlikte) eklendi.
    - **Dinamik Fırça Önizlemesi:** Basınç eğrisindeki ayarlamaları dalgalı bir fırça darbesi olarak anlık gösteren gerçek zamanlı matematiksel bezier çözücü sisteme entegre edildi.
    - **Donanım Tarayıcı:** Gelecekteki Huion 420 / OpenTabletDriver entegrasyonları için "USB Portlarını Tara" simülasyonu ve dinamik durum göstergeleri (Taranıyor -> Bağlandı) eklendi.
    - **Yerelleştirme (i18n):** Rusça (`ru`) çeviriler tamamlandı ve manga endüstrisi terminolojisine uygun (örn. 連載中 - Devam Ediyor) Japonca (`ja`) dil desteği eklendi.

- **Düzeltilenler**
    - **JavaFX Odak (Focus) Hatası:** Dinamik donanım taraması bittiğinde `ScrollPane`'in istemsizce aşağı kayma sorunu, `Platform.runLater` kullanılarak ve odak zorlanarak çözüldü.
    - **Arayüz Renk Tutarlılığı:** Tablet ayarlarındaki renk paleti agresif kırmızılardan stüdyo standartlarına uygun koyu gri (`#444`) ve kırık beyaz (`#e0e0e0`) tonlarına revize edildi.

---

## 2026-04-30

-  **Eklenenler**
    - **Proje Silme Motoru:** Hem tekli Resim hem de Manga projeleri için iç içe klasör silme (recursive deletion) ve UUID/Yol eşleşmeli JSON kayıt temizleme sistemi uygulandı.
    - **Sağ Tık Menüleri:** Galeri kartlarına, karanlık temaya uygun onay diyalogları içeren "Projeyi Sil" içerik (context) menüleri eklendi.
    - **Yazar Üstverisi (Metadata):** Projeler artık ilgili üstveri ve JSON kayıtlarında "Yazar" alanını kabul ediyor ve saklıyor.

- **Değiştirilenler**
    - **Yeni Proje Diyaloğu:** Standart `TextInputDialog`, stüdyonun karanlık temasına sıkı sıkıya bağlı kalan, çoklu girdiye sahip özel bir `GridPane` diyaloğu ile değiştirildi.
    - **Galeri Arayüzü:** Galeri kartları; başlıkları ve yazar adlarını ortalayacak, uzun metinleri üç nokta (`...`) ile kırpacak şekilde yeniden düzenlendi ve kart görünümünden tarih etiketi kaldırıldı.

---

## 2026-04-29

- **Bölüm & Sayfa Motoru (Print Simulation):**
    - **Matbaa/Forma Mantığı:** Bölümlerin basit bir liste yerine, basılı materyal (çift sayfa/spread) mantığıyla dizilmesini sağlayan dinamik sayfa motoru kodlandı.
    - **Okuma Yönü & Offset:** Yeni bölüm oluşturulurken Manga (Sağdan Sola) veya Çizgi Roman (Soldan Sağa) düzeni seçme özelliği eklendi. İlk sayfanın sağda veya solda başlama durumuna (offset) göre tüm sayfaların dizilimini hesaplayan algoritma kuruldu.
    - **Bölüm İçi Veri Yönetimi:** Bölüme ait okuma yönü ve sayfa sıralaması gibi verilerin, ana JSON'u şişirmemesi için proje içindeki `Episodes/BolumAdi/.inkepisode/meta.json` dosyasına yazılması (Payload/Registry ayrımı) sağlandı.
    - **Recursive Deletion:** Manga detay ekranındaki bölüm kartlarına sağ tık (Context Menu) menüsü eklendi. Özel uyarı penceresiyle birlikte içi dolu bölüm klasörlerini ve JSON kayıtlarını eş zamanlı silen motor yazıldı.

- **UI/UX & Pencere Yönetimi:**
    - **Studio Stabilization:** Uygulama penceresinin yeniden boyutlandırılması (resize/fullscreen) kapatılarak, arayüzün her ekranda stabil kalmasını sağlayan sabit "Premium Studio" (1150x800) çözünürlüğüne geçildi.
    - **KWin Override (Centering Hook):** Linux pencere yöneticilerinin (KWin) JavaFX yaşam döngüsüyle çakışmasını engellemek için, ekran boyutlarını matematiksel olarak hesaplayıp pencereyi zorla merkeze sabitleyen `forceCenterOnScreen` metodu yazıldı.
    - **Karanlık Tema İyileştirmeleri:** Açılır menüler (ComboBox) ve sağ tık (Context Menu) baloncuları Windows/Linux varsayılan görünümünden çıkartılarak stüdyo karanlık temasına entegre edildi.
    - **Bölüm Detay Görünümü:** Manga okuma yönüne göre şekillenen, bölüm kapağını doğru oranda (1:1.41) gölge efektiyle (drop shadow) sabitleyen yeni bir sayfa yönetim arayüzü tasarlandı.

- **Görsel Motor & Layout Optimizasyonu:**
    - **High-Res Rendering:** Resimlerin piksellenme sorununu çözen donanımsal yumuşatma (`smooth=true`) ve önbellekleme sistemi Manga Galeri ve Detay ekranlarına entegre edildi. CSS sınırlamaları kaldırılarak HD kapaklara (230x324 ve 250x352) geçildi.
    - **Dynamic Grid (3-Column):** Manga Galerisi arayüzü, kapakların yazıları ezmesini engelleyecek şekilde ferahlatılarak (40px boşluk) 3'lü matris yapısına oturtuldu.
    - **Object-Fit Cover Simülasyonu:** Resim Galerisi için, farklı en-boy oranlarındaki resimleri esnetmeden kusursuz 230x230 karelere kırpan `Rectangle` + `ImagePattern` mimarisi hazırlandı.

- **Açık Kaynak & GitHub:**
    - Projenin vizyonunu, özelliklerini ve derleme talimatlarını içeren profesyonel bir `README.md` yazıldı ve global GitHub vitrinine uygun hale getirildi.

---

## 2026-04-28

- **Manga Detay Paneli & Dinamik Veri Yönetimi:**
    - **Gelişmiş Etiket Sistemi (Token Input):** Tıklanabilir, boşluk (Space) tuşuyla yeni kutucuk açan, Enter ile kaydedilen ve odak kaybında otomatik senkronizasyon sağlayan modern etiket düzenleyici implemente edildi.
    - **Görsel Stil Güncellemesi:** Etiket metinleri ve vurgular için stüdyo temasına uygun yeşil (#4caf50) renk şemasına geçildi.
    - **Kapak Resmi Motoru:** `.inkera/poster.png` üzerinden kapak yükleme, değiştirme ve JavaFX image cache sorunlarını aşan (timestamping) dinamik önizleme sistemi kuruldu.
    - **Native Pencere Mimarisi:** Diyalog pencereleri (Yeni Proje, Sinopsis) işletim sistemi (KDE/KWin) pencere yöneticisine devredilerek görsel artefaktlar ve beyaz köşe hataları (glitch) giderildi.
    - **Custom Scrollbar:** Sinopsis alanı için stüdyo karanlık temasıyla uyumlu, hover efektli yeşil kaydırma çubukları tasarlandı.

- **Bug Fixes & Refactoring:**
    - **Persistence Layer:** Verilerin hem merkezi `user-data` registry klasörüne hem de yerel proje dizinindeki `.inkera/meta.json` dosyasına yazılmasını sağlayan çift yönlü kayıt mekanizması kuruldu.
    - **Layout Stabilization:** Manga galerisinde uzun proje isimlerinin grid yapısını bozması, metin sınırlama (ellipsis) ve hizalama güncellemeleriyle çözüldü.

---
## 2026-04-27

- **Mimari Devrim & Proje Yapılandırması:**
    - **Modern Studio Architecture:** Proje tamamen modüler JavaFX 21 yapısına taşındı.
    - **Proje İnşası (Scaffolding):** Yeni seri başlatıldığında kullanıcının seçtiği dizinde otomatik olarak `.inkera/` (gizli meta) ve `Episodes/` klasör hiyerarşisinin kurulması sağlandı.
    - **Dinamik Galeri:** JSON dosyalarını tarayarak otomatik kart üreten ve detay ekranına veri paslayan galeri motoru geliştirildi.

- **GitHub & Versiyon Kontrolü:**
    - **Repository Migration:** Proje GitHub'a (`master` branch) taşındı.
    - **Lisanslama:** Projenin tüm haklarını koruyan ancak kodun incelenmesine izin veren GPLv3 lisans yapısı kuruldu.
    - **Obsidian Entegrasyonu:** Proje kök dizini Obsidian Vault olarak yapılandırıldı; `.obsidian` klasörü `.gitignore` kapsamına alındı.

---

### 2026-02-18

- **Core Development (Çizim Modülü):**
    * Workspace (Çizim Penceresi) arayüzü temel yapısı kuruldu.
    * Ekranın sağ ve sol kısımlarına dikey şerit (strip) şeklinde buton panelleri eklendi.
    * `WorkspaceController` tarafında panellerin dinamik olarak açılıp kapanmasını sağlayan (Toggle) mekanizma geliştirildi.

- **UI/UX & Assets:**
    * Araç çubuklarına (fırça, silgi, katman işlemleri vb.) PNG formatında ikon entegrasyonu denendi.
    * İkonların görüntülenmesindeki teknik aksaklıklar ve görsel uyumsuzluklar nedeniyle **süreç askıya alındı**.
    * **Gelecek Planı:** Tüm ikon kütüphanesinin SVG formatına dönüştürülmesi ve sistematiği basitleştirmek adına "A-B-C-D" şeklinde yeniden isimlendirilmesi kararlaştırıldı.

---

### 2026-02-13

- **Proje Yapısı ve Refactoring:**
    * Kodun okunabilirliğini ve bakımını kolaylaştırmak amacıyla, FXML ve denetleyici (controller) sınıfları kendi paketleri altına taşındı (`com.inkera.view`, `com.inkera.controllers`, `com.inkera.titlebar` vb.).
    * Bu yeniden yapılandırma sonrası ortaya çıkan paket yolu hataları giderildi.

- **Bug Fixes (Hata Düzeltmeleri):**
    * **Uygulama Başlatma Hatası (Critical):** `ClassNotFoundException` hatası, FXML dosyalarındaki `fx:controller` yollarının yeni paket yapılarına göre güncellenmesiyle çözüldü.
    * **FXML Dahil Etme Hatası (Critical):** FXML dosyaları arasındaki iç içe yüklemelerde (`fx:include`) oluşan `FileNotFoundException`, dosya yollarının düzeltilmesiyle giderildi.
    * **Stil Dosyası Bulunamama Sorunu:** Arayüz (`.fxml`) dosyalarının `style.css` dosyasını bulamaması sorunu, göreceli yol (relative path) güncellemeleriyle çözüldü.

---

### 2026-02-12

- **Migration (Teknoloji Göçü):**
    * Proje altyapısı **Java Swing**'den **JavaFX 21**'e taşındı.
    * **Arch Linux / VS Code OSS** ortamı için Maven yapılandırması (`pom.xml`) ve modüler sistem ayarları (`module-info.java`) yapıldı.

- **Backend & Cloud (Bulut Entegrasyonu):**
    * **Firebase Auth (Deneysel):** Google Firebase projesi oluşturuldu ve REST API üzerinden Email/Şifre giriş sistemi kodlandı.
    * *Not: Temel bağlantı sağlandı ancak tam kararlılık testleri henüz tamamlanmadı (Work in Progress).*

- **UI/UX Design (Arayüz Tasarımı):**
    * Uygulama genelinde **Modern Dark Theme** (Koyu Tema) yapısına geçildi.
    * **Layout Stabilization:** Menü butonlarındaki hover efekti kaynaklı titreme (layout shift) sorunu giderildi.
    * Standart pencere kenarlıkları kaldırılarak (`StageStyle.UNDECORATED`), özel tasarım bir **TitleBar** entegre edildi.
    * **Frame/Content Mimarisi:** Ana pencere sabit bir çerçeveye dönüştürülerek sayfa geçişleri optimize edildi.
    * **Manga Yönetim Modülü:** Galeri görünümü, detay ekranı (Split-View) ve bağımsız özet penceresi geliştirildi.
