// What the compositor and the upscaler say to each other over a SOCK_SEQPACKET pair (one message per packet, host byte
// order, file descriptors as SCM_RIGHTS). The compositor is the only client; closing the socket ends the upscaler.
// The Rust side is cosmic-comp/src/backend/render/auto_fsr/protocol.rs: change both together and raise VERSION.
#pragma once
#include <cstdint>
namespace autofsr {
constexpr uint32_t VERSION = 3, INPUTS = 2, MAX_OUTPUTS = 14, MAX_PICTURES = 8, MAX_MODIFIERS = 32;
enum Type : uint32_t { SETUP = 1, READY = 2, FRAME = 3, QUEUED = 4, FAILED = 5 };
enum Encoding : uint32_t { SRGB = 0, PQ = 1 };
enum Work : uint32_t { ENLARGE = 1, BETWEEN = 2 }; // FSR (without it both sizes are the same); pictures between the pictures
// compositor -> upscaler: sizes in pixels, modifiers the compositor can draw to and sample
struct Setup { uint32_t type, version, width, height, outWidth, outHeight, encoding, modifierCount, work, outputs; uint64_t modifiers[MAX_MODIFIERS]; };
// upscaler -> compositor: INPUTS + Setup::outputs images, one descriptor and one plane each, DRM format AB30 (10 bit, R in the low bits)
struct Plane { uint32_t stride, offset; uint64_t modifier; };
struct Ready { uint32_t type, videoMemoryMiB; Plane planes[INPUTS + MAX_OUTPUTS]; };
// compositor -> upscaler, with a sync file: the input is drawn when it signals
// `count` pictures, each into its output: time 1 is this picture, 0 the last one, between them one is made for that moment
struct Frame { uint32_t type, input, count, reset; float milliseconds, sharpness; uint32_t output[MAX_PICTURES]; float time[MAX_PICTURES]; };
// upscaler -> compositor, once for every Frame and in their order, with a sync file: its outputs are finished and its input free when it signals. gpuMs: an earlier frame's
struct Queued { uint32_t type, input; float gpuMs, motionMs; };
struct Failed { uint32_t type; char text[252]; };
}
