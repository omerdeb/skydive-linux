![Cam bir dock üzerinde Skydive Linux](hero.png)

<div align="center">

# Skydive Linux

**Wayland üzerinde KDE Plasma için yerel sesli, hızlı masaüstü asistanı.**

[![CI](https://github.com/omerdeb/skydive-linux/actions/workflows/test.yml/badge.svg)](https://github.com/omerdeb/skydive-linux/actions/workflows/test.yml)
[![GitHub stars](https://img.shields.io/github/stars/omerdeb/skydive-linux?style=flat)](https://github.com/omerdeb/skydive-linux/stargazers)
[![Lisans: Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-blue.svg)](../LICENSE)
[![Rust](https://img.shields.io/badge/Rust-native-orange.svg)](../Cargo.toml)
[![KDE Plasma 6 Wayland](https://img.shields.io/badge/KDE%20Plasma%206-Wayland-1d99f3.svg)](../README.md)
[![Yerel Whisper GPU](https://img.shields.io/badge/Whisper-Vulkan%20GPU-16a34a.svg)](../README.md#build)

Linux masaüstünüze ne yapacağını söyleyin ya da yazın. Skydive ekranın üstünde parlak bir bulut olarak durur, siz kapatana kadar dinler ve kendi siyah imleciyle basacağı yere gidip işi bitince geri döner. Fareniz yerinde kalır. [English](../README.md)

[![Skydive Linux 40 sn sesli tanıtım filmi](demo-preview.webp)](demo-tr.mp4)

Sesli izle: [Türkçe 40 sn (16:9 · 1080p60)](demo-tr.mp4) · [English 40s (16:9 · 1080p60)](demo.mp4) · [Dikey (9:16)](demo-vertical.mp4)

</div>

![Skydive kendi imleciyle hesap makinesinin tuşuna basarken](bar.png)

## Neden Skydive Linux?

| | Skydive Linux | Genel masaüstü / tarayıcı ajanları |
| --- | --- | --- |
| **Ses tanıma** | Vulkan GPU'da yerel Whisper `large-v3-turbo`; kulaklık ve dummy ses akışlarını yok sayar | Yalnız bulut ses API'si ya da yalnız metin |
| **Fare kontrolü** | Önce AT-SPI ile farenize dokunmadan tıklar; yalnız gerektiğinde imleci ödünç alır; siz dokununca duraklar | Fiziksel imlecinizi ele geçirir |
| **Görünüm ve bulanıklık** | GTK layer-shell + gerçek KWin bulanıklığı (`org_kde_kwin_blur_manager`) + bulut ve imleç | Electron kaplamaları ya da terminal pencereleri |
| **Hız ve yerel komutlar** | Hızlı KWin `FakeInput` eylemleri; uygulama, site, medya, ses, pencere ve hesap işleri modelsiz anında | Her komutu yavaş model döngüsünden geçirir |
| **Sağlayıcılar** | Kendi API anahtarınız (OpenRouter, OpenAI, Anthropic, Google, Ollama, özel) ya da mevcut aboneliğiniz (ChatGPT, Claude Code, Copilot, Kimi, Grok, Mistral, Qwen, OpenCode) | Tek satıcıya ya da yalnız API faturalamasına kilitli |
| **Gizlilik ve lisans** | Şifre alanları karartılır; ses GPU'nuzdan çıkmaz; konuşma yalnız bellekte tutulur; Apache-2.0 | Kapalı kaynak ya da yoğun telemetri |

## Neler yapar

- **Tek kısayol, süren konuşma.** `Ctrl+Alt+Space` tuşuna basınca dinleyerek (veya Ayarlar'dan seçtiyseniz yazarak) açılır ve siz kapatana kadar dinlemeyi sürdürür. Basılı tutup konuşup bırakınca tek istek gönderilir. Çalışırken yeni bir şey söylerseniz işi ona göre değiştirir; "dur", "iptal" ve "onayla" sesle söylenebilir. İsterseniz adıyla çağırmayı açabilirsiniz.
- **Basit işler anında.** Uygulama ve site açma, arama, medya tuşları, ses, pencere işleri ve hesaplama için model de anahtar da gerekmez.
- **Gerisi seçtiğiniz modelle.** OpenRouter, OpenAI, Anthropic, Google, Ollama, uyumlu herhangi bir adres ya da mevcut aboneliğiniz.
- **Sesiniz bilgisayarda kalır.** Whisper `large-v3-turbo` ekran kartında çalışır. Konuşunca yüklenir, beş dakika boş kalınca bırakılır (isterseniz hep hazır tutulur). Siz konuşurken hoparlör sesi kısılır, sonra geri açılır; kulaklık ve dummy akışları takip dinlemesinde yok sayılır.
- **Fareniz sizde kalır.** Düğmelere ve boş metin kutularına erişilebilirlik (AT-SPI) üzerinden fareye dokunmadan basar. Yalnız fareyle olabilen yerlerde imleci hızlı KWin eylemleriyle kısaca ödünç alıp geri bırakır.
- **Karar sizde.** Gönderme, ödeme, kalıcı silme, çöp, kapatma, kopyalama, terminal/sistem ve şifre onaylarını tek tek seçebilirsiniz. Siz tıklayınca ya da bir tuşa basınca duraklar, bırakınca sürer; iki kez `Esc` (ya da kısayol) durdurur.
- **Üç çalışma biçimi, hız ve talimatlar.** Yap, kırmızı el çizimiyle nereye basacağını göster ya da önizle. Ayarlar'dan işlem hızını (yavaş, dengeli, hızlı), açılış biçimini, yazma/yapıştırma tercihini, adım sınırını ve kalıcı talimatlarınızı seçebilirsiniz.
- **Gerçek bulanık cam.** KDE Plasma'da KWin, durum etiketi, çubuk ve onay kartının arkasını gerçek olarak bulanıklaştırır.
- **MCP.** `skydive-linux --mcp` aynı yetenekleri diğer yapay zekâ araçlarına açar.

| Önce sorma | Nereye basacağını gösterme |
| --- | --- |
| ![Bulanık cam onay kartı](confirmation.png) | ![Düğme etrafında kırmızı el çizimi](guide.png) |

![Ayarlar — Eylemler](settings.png)

## Kurulum

Debian 13 ve üstünde, [son sürümden](https://github.com/omerdeb/skydive-linux/releases/latest) `.deb` paketini indir ve kaydettiğin klasörde şunu çalıştır:

```sh
sudo apt install ./skydive-linux_0.4.0_amd64.deb
```

Menüden **Skydive Linux**'u açın. İlk açılışta Ayarlar gelir: **ChatGPT ile devam et** deyip anahtarsız, kendi planınızla kullanın ya da başka bir sağlayıcının anahtarını yapıştırın. İkisi de sistem anahtarlığında saklanır.

Başka bir aboneliğiniz varsa satıcısının kendi programını kurup onda giriş yapın, sonra Ayarlar'da sağlayıcı olarak seçin: Claude (`claude auth login`), GitHub Copilot (`copilot login`), Kimi (`kimi login`), SuperGrok (`grok login`), Mistral (`vibe`), Qwen (`qwen`); GLM, MiniMax ve ötekiler için OpenCode (`opencode auth login`). Skydive o programı çalıştırır, ekranı, fareyi ve klavyeyi ona verir. Şimdiye dek Claude Code ve OpenCode ile denendi; ötekiler belgelerine göre yazıldı.

Google AI Pro ve Ultra listede yok: Google bu planların başka uygulamalardan kullanılmasına izin vermiyor. Gemini, API anahtarıyla çalışır.

Fareye ve klavyeye dokunduğunuzu fark edip duraklaması için kullanıcınızın `/dev/input` okuyabilmesi gerekir: `sudo usermod -aG input $USER`, sonra oturumu yenileyin. Bu izinle çalıştırdığınız her program da onları okuyabilir. İzin yoksa `Esc` ve kısayol yine durdurur.

## Katkıda bulunma

Katkılara açığız — başlangıç görevlerinin çoğu saf Rust mantığı, paketleme veya belgeler üzerinedir ve **tamamen başsız (headless)** çalışır (`cargo test --locked`; KDE Plasma veya GPU gerekmez):

- Başlamadan önce [CONTRIBUTING.md](../CONTRIBUTING.md) dosyasını okuyun (sorun üstlenmeden veya PR açmadan önce depoya yıldız verin).
- 5 dakikalık başlangıç rehberi için [Tartışma #1](https://github.com/omerdeb/skydive-linux/discussions/1) başlığına göz atın.
- Açık [`good first issue`](https://github.com/omerdeb/skydive-linux/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22) görevlerinden birini seçin.

Kaynaktan derleme, gizlilik ve teşekkürler için [README](../README.md).
