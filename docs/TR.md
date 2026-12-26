# Skydive Linux

Linux masaüstünüze ne yapacağını söyleyin ya da yazın. Skydive ekranı görür, tıklar, yazar ve yanıtlar. Fareye dokunduğunuz an durur.

Rust ile yazıldı. Wayland üzerinde KDE Plasma için yapıldı. [English](../README.md)

![Çubuk](bar.png)

## Neler yapar

- **Tek kısayol.** `Ctrl+Alt+Space` tuşuna kısa basınca çubuk açılır. Basılı tutup konuşun, bırakınca gönderilir. Çalışırken aynı tuş durdurur.
- **Basit işler anında.** Uygulama ve site açma, arama, medya tuşları, ses, pencere işleri ve hesaplama için model de anahtar da gerekmez.
- **Gerisi seçtiğiniz modelle.** OpenRouter, OpenAI, Anthropic, Google, Ollama ya da uyumlu herhangi bir adres.
- **Sesiniz bilgisayarda kalır.** Whisper large-v3-turbo ekran kartında çalışır. Konuşunca yüklenir, beş dakika boş kalınca bırakılır.
- **Karar sizde.** Silmeden, göndermeden, ödemeden ve komut çalıştırmadan önce sorar. Fare, klavye ya da `Esc` durdurur.
- **Üç çalışma biçimi.** Yap, nereye basacağımı göster ya da yalnız ne yapacağını söyle.
- **MCP.** `skydive-linux --mcp` aynı yetenekleri diğer yapay zekâ araçlarına açar.

## Kurulum

Debian 13 ve üstünde, `./tools/build-deb` ile oluşan paketle:

```sh
sudo apt install ./dist/skydive-linux_0.4.0_amd64.deb
```

Menüden **Skydive Linux**'u açın. İlk açılışta Ayarlar gelir: **ChatGPT ile devam et** deyip anahtarsız, kendi planınızla kullanın ya da başka bir sağlayıcının anahtarını yapıştırın. İkisi de sistem anahtarlığında saklanır.

Başka bir aboneliğiniz varsa satıcısının kendi programını kurup onda giriş yapın, sonra Ayarlar'da sağlayıcı olarak seçin: Claude (`claude auth login`), GitHub Copilot (`copilot login`), Kimi (`kimi login`), SuperGrok (`grok login`), Mistral (`vibe`), Qwen (`qwen`); GLM, MiniMax ve ötekiler için OpenCode (`opencode auth login`). Skydive o programı çalıştırır, ekranı, fareyi ve klavyeyi ona verir. Şimdiye dek Claude Code ve OpenCode ile denendi; ötekiler belgelerine göre yazıldı.

Google AI Pro ve Ultra listede yok: Google bu planların başka uygulamalardan kullanılmasına izin vermiyor. Gemini, API anahtarıyla çalışır.

Fareye ve klavyeye dokunduğunuzu fark etmesi için kullanıcınızın `/dev/input` okuyabilmesi gerekir: `sudo usermod -aG input $USER`, sonra oturumu yenileyin. Bu izinle çalıştırdığınız her program da onları okuyabilir. İzin yoksa `Esc` ve kısayol yine durdurur.

Kaynaktan derleme, gizlilik ve teşekkürler için [README](../README.md).
