[![Skydive Linux’a iniyor: penguen, Skydive bulutundan bir paraşütle iniyor. Tıklayınca film açılır](demo-preview-tr.webp)](demo-tr.mp4)

<div align="center">

# Skydive Linux

**Linux için yerel sesli, hızlı masaüstü asistanı: Plasma, GNOME, Xfce, Cinnamon, MATE, Sway ve ötekiler.**

[![CI](https://github.com/omerdeb/skydive-linux/actions/workflows/test.yml/badge.svg)](https://github.com/omerdeb/skydive-linux/actions/workflows/test.yml)
[![GitHub stars](https://raw.githubusercontent.com/omerdeb/omerdeb/output/skydive-linux-stars.svg)](https://github.com/omerdeb/skydive-linux/stargazers)
[![İndirme](https://raw.githubusercontent.com/omerdeb/omerdeb/output/skydive-linux-downloads-tr.svg)](https://github.com/omerdeb/skydive-linux/releases)
[![Lisans: Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-blue.svg)](../LICENSE)
[![Rust](https://img.shields.io/badge/Rust-native-orange.svg)](../Cargo.toml)
[![KDE, GNOME, Xfce, Cinnamon, MATE, Sway](https://img.shields.io/badge/Masa%C3%BCst%C3%BC-KDE%20%C2%B7%20GNOME%20%C2%B7%20Xfce%20%C2%B7%20Cinnamon%20%C2%B7%20MATE%20%C2%B7%20Sway-1d99f3.svg)](#hangi-masaüstlerinde-çalışır)
[![Yerel Whisper GPU](https://img.shields.io/badge/Whisper-Vulkan%20GPU-16a34a.svg)](../README.md#build)
[![İyi İlk Sorunlar](https://img.shields.io/github/issues/omerdeb/skydive-linux/good%20first%20issue?label=good%20first%20issues&color=7057ff)](https://github.com/omerdeb/skydive-linux/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22)
[![PR'lar Açık](https://img.shields.io/badge/PR-a%C3%A7%C4%B1k-brightgreen.svg)](../CONTRIBUTING.md)
[![Katkıda Bulunanlar](https://img.shields.io/github/contributors/omerdeb/skydive-linux?label=katk%C4%B1da%20bulunanlar&color=blue)](https://github.com/omerdeb/skydive-linux/graphs/contributors)

Linux masaüstünüze ne yapacağını söyleyin ya da yazın. Skydive ekranın üstünde parlak bir bulut olarak durur, siz kapatana kadar dinler ve kendi siyah imleciyle basacağı yere gidip işi bitince geri döner. Fareniz yerinde kalır. [English](../README.md)

Filmi sesli izleyin: [Türkçe](demo-tr.mp4) · [English](demo.mp4) (40 saniye)

</div>

![KDE Plasma'da Skydive, ikinci el araba sayfasında en yüksek fiyatı kendi imleciyle yazarken](bar.png)

## Neler isteyebilirsiniz

- "Bir milyonu geçmeyen temiz bir araba bul, satıcıya yaz."
- "Pasaportumu ve şarj aletini valiz listesine ekle."
- "Tatil klasörümü aç, pencereyi sol yarıya koy."
- "Müziği kıs, hava durumunu aç."
- "Duvar kâğıdını nereden değiştiriyorum? Göster."

Öteki masaüstlerinde:

| GNOME | Xfce | Cinnamon |
| --- | --- | --- |
| ![GNOME'da mektuba yazarken](gnome.png) | ![Xfce'de istek çubuğu](xfce.png) | ![Cinnamon'da klasör açarken](cinnamon.png) |

## Neden Skydive Linux?

| | Skydive Linux | Genel masaüstü / tarayıcı ajanları |
| --- | --- | --- |
| **Ses tanıma** | Vulkan GPU'da yerel Whisper `large-v3-turbo`; kulaklık ve dummy ses akışlarını yok sayar | Yalnız bulut ses API'si ya da yalnız metin |
| **Fare kontrolü** | Önce AT-SPI ile farenize dokunmadan tıklar; yalnız gerektiğinde imleci ödünç alır; siz dokununca duraklar | Fiziksel imlecinizi ele geçirir |
| **Görünüm ve bulanıklık** | GTK layer-shell + gerçek KWin bulanıklığı (`org_kde_kwin_blur_manager`) + bulut ve imleç | Electron kaplamaları ya da terminal pencereleri |
| **Hız ve yerel komutlar** | Her masaüstünde yerli giriş (KWin, wlroots, X11, portal); uygulama, site, medya, ses, pencere ve hesap işleri modelsiz anında | Her komutu yavaş model döngüsünden geçirir |
| **Sağlayıcılar** | Kendi API anahtarınız (OpenRouter, OpenAI, Anthropic, Google, Ollama, özel) ya da mevcut aboneliğiniz (ChatGPT, Claude Code, Copilot, Kimi, Grok, Mistral, Qwen, OpenCode) | Tek satıcıya ya da yalnız API faturalamasına kilitli |
| **Gizlilik ve lisans** | Öndeki penceredeki şifre alanları karartılır; siz seçmedikçe sesiniz bilgisayardan çıkmaz; konuşma yalnız bellekte tutulur; Apache-2.0 | Kapalı kaynak ya da yoğun telemetri |

## Neler yapar

- **Tek kısayol, süren konuşma.** `Ctrl+Alt+Space` tuşuna basınca dinleyerek (veya Ayarlar'dan seçtiyseniz yazarak) açılır ve siz kapatana kadar dinlemeyi sürdürür. Basılı tutup konuşup bırakınca tek istek gönderilir. Çalışırken yeni bir şey söylerseniz işi ona göre değiştirir; "dur", "iptal" ve "onayla" sesle söylenebilir. İsterseniz adıyla çağırmayı açabilirsiniz.
- **Basit işler anında.** Uygulama ve site açma, arama, medya tuşları, ses, pencere işleri ve hesaplama için model de anahtar da gerekmez.
- **Gerisi seçtiğiniz modelle.** OpenRouter, OpenAI, Anthropic, Google, Ollama, uyumlu herhangi bir adres ya da mevcut aboneliğiniz.
- **İsterseniz ikinci bir bakış.** Her adımın sözcükleri zaten denetlenir. Kendi çalıştırdığınız küçük bir karar modeli (örn. [MOBIUS-1 Flash](https://huggingface.co/vllm-sr/mobius-1-flash-INT4)) basılacak yere de bakar; yalnız simgeden oluşan bir gönder düğmesi için de sorulur. Yalnız soru ekler, hiçbir soruyu kaldırmaz. **Ayarlar > Onaylar**'dan adresi girilince açılır. Modelin kendisiyle henüz denenmedi. [Ayrıntılar](../README.md#decision-model)
- **Sesiniz bilgisayarda kalır.** Whisper `large-v3-turbo` ekran kartında çalışır. Konuşunca yüklenir, beş dakika boş kalınca bırakılır (isterseniz hep hazır tutulur). Siz konuşurken hoparlör sesi kısılır, sonra geri açılır; kulaklık ve dummy akışları takip dinlemesinde yok sayılır.
- **Fareniz sizde kalır.** Düğmelere ve boş metin kutularına erişilebilirlik (AT-SPI) üzerinden fareye dokunmadan basar. Yalnız fareyle olabilen yerlerde imleci kısaca ödünç alıp geri bırakır. (GNOME imlecin yerini söylemediği için orada geri koyamaz.)
- **Karar sizde.** Gönderme, ödeme, kalıcı silme, çöp, kapatma, kopyalama, terminal/sistem ve şifre onaylarını tek tek seçebilirsiniz. Siz tıklayınca ya da bir tuşa basınca duraklar, bırakınca sürer; iki kez `Esc` (ya da kısayol) durdurur.
- **Üç çalışma biçimi, hız ve talimatlar.** Yap, kırmızı el çizimiyle nereye basacağını göster ya da önizle. Ayarlar'dan işlem hızını (yavaş, dengeli, hızlı), açılış biçimini, yazma/yapıştırma tercihini, adım sınırını ve kalıcı talimatlarınızı seçebilirsiniz.
- **Gerçek bulanık cam.** KDE Plasma'da KWin, durum etiketi, çubuk ve onay kartının arkasını gerçek olarak bulanıklaştırır.
- **Ne yaptığı bir bakışta belli.** Bulut ve imleç dinlediğini, düşündüğünü, çalıştığını, sizi beklediğini, yapamadığını ve bitirdiğini gösterir. İmleç arkasında iz bırakır, yanında ne yaptığı yazar.

  ![Dinliyor: sesinizi izleyen dalgalar. Düşünüyor: bulutun üstünden ışık geçer. Çalışıyor: imleç dışarıda. Duraklatıldı: sarı. Olmadı: bir kez sallanır ve nedenini söyler. Bitti: yeşil tik](states-tr.png)
- **Birden çok monitör.** Ana monitörde açılır; bulutu başka monitöre çekerseniz orada kalır. “Sağdaki monitörde hallet” deyin, oraya geçer, gerekirse pencereyi de götürür. (GNOME'da paylaştığınız ekranda çalışır.)
- **MCP.** `skydive-linux --mcp` aynı yetenekleri diğer yapay zekâ araçlarına açar. Bulut ve ok her adımı gösterir, oradan durdurabilirsiniz. Göndermeden ya da silmeden önceki soru burada sorulmaz, o iş aracı kullanan programındır.

| Önce sorma | Nereye basacağını gösterme |
| --- | --- |
| ![Satıcıya mesaj göndermeden önce soran onay kartı](confirmation.png) | ![Düğme etrafında kırmızı el çizimi](guide.png) |

![Ayarların ilk sayfası, ChatGPT ile devam et düğmesiyle](settings-tr.png)

## Kurulum

[Son sürümden](https://github.com/omerdeb/skydive-linux/releases/latest) sisteminize uygun dosyayı indirin ve kaydettiğiniz klasörde çalıştırın:

| Sistem | Komut |
| --- | --- |
| Debian 13, Ubuntu 24.04, Mint 22 ve üstü | `sudo apt install ./skydive-linux_0.6.0_amd64.deb` |
| Fedora | `sudo dnf install ./skydive-linux-0.6.0-1.x86_64.rpm` |
| Arch, Manjaro, EndeavourOS | [`PKGBUILD`](../packaging/arch/PKGBUILD) dosyasını boş bir klasöre koyup orada `makepkg -si` |
| Ötekiler ya da root'suz kurulum | `tar xf skydive-linux-0.6.0-x86_64.tar.gz && ./skydive-linux-x86_64/install.sh` |

64 bit Intel ya da AMD işlemci ve glibc 2.39 veya üstü gerekir. Eksik kitaplık varsa `install.sh` adını söyler.

### Hangi masaüstlerinde çalışır

| Masaüstü | Görme, tıklama, yazma | Kısayol |
| --- | --- | --- |
| KDE Plasma, Wayland | izin sormaz | kendiliğinden |
| GNOME 46 ve üstü, Wayland | GNOME ekran paylaşımını sorar; **Uzaktan Etkileşime İzin Ver**'i de açın | 48 ve üstü bir kez sorar, öncekilerde klavye ayarlarınıza eklenir |
| Sway | izin sormaz | çalıştığı sürece kendiliğinden |
| labwc | izin sormaz; pencerelerin yerini bilemez | ayarlarınızda bir tuşa `skydive-linux --talk` verin |
| X11'de Xfce, Cinnamon, MATE, Openbox, i3 ve ötekiler | izin sormaz | kendiliğinden |

Her satır sanal ekranlı, yalıtılmış oturumlarda baştan sona denendi. Hyprland desteği yazıldı ama denenmedi; COSMIC, Budgie ve LXQt hiç denenmedi. Panelin arkasındaki bulanıklık yalnız KDE'de var. Sorun olursa `skydive-linux --doctor` ne bulduğunu söyler.

Menüden **Skydive Linux**'u açın. İlk açılışta Ayarlar gelir: **ChatGPT ile devam et** deyip anahtarsız, kendi planınızla kullanın ya da başka bir sağlayıcının anahtarını yapıştırın. İkisi de sistem anahtarlığında saklanır.

Başka bir aboneliğiniz varsa satıcısının kendi programını kurup onda giriş yapın, sonra Ayarlar'da sağlayıcı olarak seçin: Claude (`claude auth login`), GitHub Copilot (`copilot login`), Kimi (`kimi login`), SuperGrok (`grok login`), Mistral (`vibe`), Qwen (`qwen`); GLM, MiniMax ve ötekiler için OpenCode (`opencode auth login`). Skydive o programı çalıştırır, ekranı, fareyi ve klavyeyi ona verir. Şimdiye dek Claude Code ve OpenCode ile denendi; ötekiler belgelerine göre yazıldı.

Google AI Pro ve Ultra listede yok: Google bu planların başka uygulamalardan kullanılmasına izin vermiyor. Gemini, API anahtarıyla çalışır.

Fareye ve klavyeye dokunduğunuzu fark edip duraklaması için kullanıcınızın `/dev/input` okuyabilmesi gerekir: `sudo usermod -aG input $USER`, sonra oturumu yenileyin. Bu izinle çalıştırdığınız her program da onları okuyabilir. İzin yoksa `Esc` ve kısayol yine durdurur.

## Katkıda bulunma

Katkılara açığız — başlangıç görevlerinin çoğu KDE Plasma, GPU ya da 550 MB konuşma modeli olmadan **tamamen başsız (headless)** çalışır:

1. **Depoya yıldız verin** (dış PR'lar yıldız gerektirir; yıldızsız PR'lar geçici olarak kapatılır, yıldız verince kendiliğinden yeniden açılır).
2. **Hızla hazırlanın:** [GitHub Codespaces](https://codespaces.new/omerdeb/skydive-linux) ile tek tıkta açın ya da yerelde `./tools/setup-voice --libs-only && cargo test --locked` çalıştırın.
3. **Bir [`good first issue`](https://github.com/omerdeb/skydive-linux/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22) seçin**, `/claim` yazıp `main` dalına PR açın.

Katkı alanları:

- **Rust çekirdek, CLI ve testler:** yerel anlık komutlar, ses kısma, ayarlar, gizli bilgi maskeleme ve birim testleri.
- **Masaüstü testi:** Hyprland, COSMIC, Budgie veya LXQt üzerinde deneyip giriş ve ekran görüntüsü davranışını bildirme.
- **Paketleme:** Nix flake, systemd kullanıcı servisi, ARM64 derlemeleri ve dağıtım paketleri.
- **Belgeler ve çeviriler:** rehberler, MCP örnekleri ve farklı dillerde README çevirileri.

Ayrıntılı mimari harita ve PR listesi için [CONTRIBUTING.md](../CONTRIBUTING.md) dosyasına ya da [Tartışma #1](https://github.com/omerdeb/skydive-linux/discussions/1) başlığına göz atın.

<a href="https://github.com/omerdeb/skydive-linux/graphs/contributors"><img src="https://contrib.rocks/image?repo=omerdeb/skydive-linux" alt="Contributors" /></a>

Kaynaktan derleme, gizlilik ve teşekkürler için [README](../README.md).
