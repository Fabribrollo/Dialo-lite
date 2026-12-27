#include "livekit/filtro_captura.h"

#include <algorithm>
#include <array>
#include <atomic>
#include <string>

#include "common_audio/resampler/push_sinc_resampler.h"
#include "modules/audio_processing/audio_buffer.h"

namespace livekit_ffi {
namespace {

constexpr size_t kMuestras = 480;

std::atomic<void (*)(float*)> filtro_actual{nullptr};

class FiltroCaptura final : public webrtc::CustomProcessing {
 public:
  void Initialize(int, int) override { Preparar(0); }

  void Process(webrtc::AudioBuffer* audio) override {
    auto* filtro = filtro_actual.load();
    const size_t muestras = audio->num_frames();
    if (!filtro || muestras == 0 || audio->num_channels() == 0) return;

    float* voz = audio->channels()[0];
    if (muestras == kMuestras) {
      filtro(voz);
    } else {
      if (muestras != muestras_) Preparar(muestras);
      subir_->Resample(voz, muestras, cuadro_.data(), kMuestras);
      filtro(cuadro_.data());
      bajar_->Resample(cuadro_.data(), kMuestras, voz, muestras);
    }
    for (size_t canal = 1; canal < audio->num_channels(); ++canal) {
      std::copy_n(voz, muestras, audio->channels()[canal]);
    }
  }

  std::string ToString() const override { return "FiltroCaptura"; }

 private:
  void Preparar(size_t muestras) {
    muestras_ = muestras;
    subir_.reset();
    bajar_.reset();
    if (muestras == 0) return;
    subir_ = std::make_unique<webrtc::PushSincResampler>(muestras, kMuestras);
    bajar_ = std::make_unique<webrtc::PushSincResampler>(kMuestras, muestras);
  }

  size_t muestras_ = 0;
  std::array<float, kMuestras> cuadro_{};
  std::unique_ptr<webrtc::PushSincResampler> subir_;
  std::unique_ptr<webrtc::PushSincResampler> bajar_;
};

}

std::unique_ptr<webrtc::CustomProcessing> CrearFiltroCaptura() {
  return std::make_unique<FiltroCaptura>();
}

}

extern "C" void dialo_filtro_captura(void (*filtro)(float*)) {
  livekit_ffi::filtro_actual.store(filtro);
}
