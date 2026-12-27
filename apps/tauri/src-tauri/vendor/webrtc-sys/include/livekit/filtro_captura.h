#pragma once

#include <memory>

#include "api/audio/audio_processing.h"

namespace livekit_ffi {

std::unique_ptr<webrtc::CustomProcessing> CrearFiltroCaptura();

}

extern "C" void dialo_filtro_captura(void (*filtro)(float*));
