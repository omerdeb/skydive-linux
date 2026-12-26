![Cam bir dock üzerinde Skydive Linux](hero.png)

# Skydive Linux

Linux masaüstünüze ne yapacağını söyleyin ya da yazın. Skydive ekranın üstünde parlak bir bulut olarak durur ve siz kapatana kadar dinler. Kendi siyah imleci buluttan çıkar, basacağı yere gider, işi bitince geri döner. Fareniz yerinde kalır; tıkladığınızda ya da bir tuşa bastığınızda duraklar.

Rust ile yazıldı. Wayland üzerinde KDE Plasma için yapıldı. [English](../README.md)

![Skydive kendi imleciyle hesap makinesinin tuşuna basarken](bar.png)

[Tanıtım videosu (16:9)](demo.mp4) · [Dikey video (9:16)](demo-vertical.mp4)

## Neler yapar

- **Tek kısayol, süren konuşma.** `Ctrl+Alt+Space` tuşuna basınca dinleyerek (veya Ayarlar'dan seçtiyseniz yazarak) açılır ve siz kapatana kadar dinlemeyi sürdürür. Basılı tutup konuşup bırakınca tek istek gönderilir. Çalışırken yeni bir şey söylerseniz işi ona göre değiştirir; "dur", "iptal" ve "onayla" sesle söylenebilir. İsterseniz adıyla çağırmayı açabilirsiniz.
- **Basit işler anında.** Uygulama ve site açma, arama, medya tuşları, ses, pencere işleri ve hesaplama için model de anahtar da gerekmez.
- **Gerisi seçtiğiniz modelle.** OpenRouter, OpenAI, Anthropic, Google, Ollama, uyumlu herhangi bir adres ya da mevcut aboneliğiniz.
- **Sesiniz bilgisayarda kalır.** Whisper large-v3-turbo ekran kartında çalışır. Konuşunca yüklenir, beş dakika boş kalınca bırakılır (isterseniz hep hazır tutulur). Siz konuşurken hoparlör sesi kısılır, sonra geri açılır.
- **Fareniz sizde kalır.** Düğmelere ve boş metin kutularına erişilebilirlik (AT-SPI) üzerinden fareye dokunmadan basar. Yalnız fareyle olabilen yerlerde imleci kısaca ödünç alıp geri bırakır.
- **Karar sizde.** Gönderme, ödeme, kalıcı silme, çöp, kapatma, kopyalama, terminal/sistem ve şifre onaylarını tek tek seçebilirsiniz. Siz tıklayınca ya da bir tuşa basınca duraklar, bırakınca sürer; iki kez `Esc` (ya da kısayol) durdurur.
- **Üç çalışma biçimi, hız ve talimatlar.** Yap, kırmızı el çizimiyle nereye basacağını göster ya da önizle. Ayarlar'dan işlem hızını (yavaş, dengeli, hızlı), açılış biçimini, yazma/yapıştırma tercihini, adım sınırını ve kalıcı talimatlarınızı seçebilirsiniz.
- **Gerçek bulanık cam.** KDE Plasma'da KWin, durum etiketi, çubuk ve onay kartının arkasını gerçek olarak bulanıklaştırır.
- **MCP.** `skydive-linux --mcp` aynı yetenekleri diğer yapay zekâ araçlarına açar.

| Önce sorma | Nereye basacağını gösterme |
| --- | --- |
| ![Bulanık cam onay kartı](confirmation.png) | ![Düğme etrafında kırmızı el çizimi](guide.png) |

![Ayarlar — Eylemler](settings.png)

## Kurulum

Debian 13 ve üstünde, `./tools/build-deb` ile oluşan paketle:

```sh
sudo apt install ./dist/skydive-linux_0.4.0_amd64.deb
```

Menüden **Skydive Linux**'u açın. İlk açılışta Ayarlar gelir: **ChatGPT ile devam et** deyip anahtarsız, kendi planınızla kullanın ya da başka bir sağlayıcının anahtarını yapıştırın. İkisi de sistem anahtarlığında saklanır.

Başka bir aboneliğiniz varsa satıcısının kendi programını kurup onda giriş yapın, sonra Ayarlar'da sağlayıcı olarak seçin: Claude (`claude auth login`), GitHub Copilot (`copilot login`), Kimi (`kimi login`), SuperGrok (`grok login`), Mistral (`vibe`), Qwen (`qwen`); GLM, MiniMax ve ötekiler için OpenCode (`opencode auth login`). Skydive o programı çalıştırır, ekranı, fareyi ve klavyeyi ona verir. Şimdiye dek Claude Code ve OpenCode ile denendi; ötekiler belgelerine göre yazıldı.

Google AI Pro ve Ultra listede yok: Google bu planların başka uygulamalardan kullanılmasına izin vermiyor. Gemini, API anahtarıyla çalışır.

Fareye ve klavyeye dokunduğunuzu fark edip duraklaması için kullanıcınızın `/dev/input` okuyabilmesi gerekir: `sudo usermod -aG input $USER`, sonra oturumu yenileyin. Bu izinle çalıştırdığınız her program da onları okuyabilir. İzin yoksa `Esc` ve kısayol yine durdurur.

Kaynaktan derleme, gizlilik ve teşekkürler için [README](../README.md).
