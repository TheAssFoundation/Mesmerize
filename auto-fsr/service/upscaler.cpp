// mesmerize-upscaler: FSR 4.1.2 and frame generation for one surface of the compositor, in a process of its own. It reads no files but AMD's
// library, opens no network and gets its pictures as GPU images. MIT licence, see ../LICENSE.
#include "fsr_gpu.hpp"
#include "protocol.h"
#include <csignal>
#include <drm_fourcc.h>
#include <poll.h>
#include <sys/prctl.h>
#include <sys/socket.h>
#include <unistd.h>
using namespace autofsr;
static const std::vector<uint32_t> lumaSpv =
#include "luma.inc"
    ;
static const std::vector<uint32_t> flowSpv =
#include "flow.inc"
    ;
static const std::vector<uint32_t> regSpv =
#include "reg.inc"
    ;
static const std::vector<uint32_t> denseSpv =
#include "dense.inc"
    ;
static const std::vector<uint32_t> copySpv =
#include "copy.inc"
    ;
static const std::vector<uint32_t> splatSpv =
#include "splat.inc"
    ;
static const std::vector<uint32_t> halfwaySpv =
#include "halfway.inc"
    ;
static const std::vector<uint32_t> betweenSpv =
#include "between.inc"
    ;
static const std::vector<uint32_t> cutSpv =
#include "cut.inc"
    ;
static int sock = 3;
static VkMemoryPropertyFlags sharedMemory = VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT;
// What not every driver offers, each with a way around it: shaders writing shared images, fences as files taken in and given out
static bool storage = true, fenceIn = true, fenceOut = true;
constexpr float TOO_SLOW = 25; // ms per picture
template <class T> static void send(const T& m, const std::vector<int>& fds) { iovec v{(void*)&m, sizeof m}; char c[CMSG_SPACE(sizeof(int) * 16)]{}; msghdr h{}; h.msg_iov = &v; h.msg_iovlen = 1; if (!fds.empty()) { h.msg_control = c; h.msg_controllen = CMSG_SPACE(sizeof(int) * fds.size()); auto* x = CMSG_FIRSTHDR(&h); x->cmsg_level = SOL_SOCKET; x->cmsg_type = SCM_RIGHTS; x->cmsg_len = CMSG_LEN(sizeof(int) * fds.size()); memcpy(CMSG_DATA(x), fds.data(), sizeof(int) * fds.size()); }
  if (sendmsg(sock, &h, MSG_NOSIGNAL) < 0) { if (errno == EPIPE || errno == ECONNRESET) _exit(0); perror("auto-fsr: sendmsg"); _exit(1); } for (int f : fds) close(f); }
static size_t receive(void* p, size_t n, int& fd) { fd = -1; iovec v{p, n}; char c[CMSG_SPACE(sizeof(int) * 4)]; msghdr h{}; h.msg_iov = &v; h.msg_iovlen = 1; h.msg_control = c; h.msg_controllen = sizeof c; ssize_t r; while ((r = recvmsg(sock, &h, MSG_CMSG_CLOEXEC)) < 0 && errno == EINTR) {} if (r <= 0) return 0;
  for (auto* x = CMSG_FIRSTHDR(&h); x; x = CMSG_NXTHDR(&h, x)) if (x->cmsg_type == SCM_RIGHTS) for (size_t i = 0; i < (x->cmsg_len - CMSG_LEN(0)) / sizeof(int); i++) { int f; memcpy(&f, CMSG_DATA(x) + i * sizeof(int), sizeof f); if (fd < 0) fd = f; else close(f); } return size_t(r); }
constexpr VkFormat SHARED = VK_FORMAT_A2B10G10R10_UNORM_PACK32;
// an image the compositor can use: exported as a DMA-BUF of one plane
static I shared(uint32_t w, uint32_t h, const std::vector<uint64_t>& modifiers, Plane& plane, int& fd) { auto p = std::make_shared<Img>(); p->w = w; p->h = h; auto& c = p->info; c.imageType = VK_IMAGE_TYPE_2D; c.format = SHARED; c.extent = {w, h, 1}; c.mipLevels = c.arrayLayers = 1; c.samples = VK_SAMPLE_COUNT_1_BIT; c.tiling = VK_IMAGE_TILING_DRM_FORMAT_MODIFIER_EXT; c.usage = VK_IMAGE_USAGE_SAMPLED_BIT | VK_IMAGE_USAGE_TRANSFER_DST_BIT | (storage ? VK_IMAGE_USAGE_STORAGE_BIT : 0); c.initialLayout = VK_IMAGE_LAYOUT_UNDEFINED;
  VkImageDrmFormatModifierListCreateInfoEXT l{VK_STRUCTURE_TYPE_IMAGE_DRM_FORMAT_MODIFIER_LIST_CREATE_INFO_EXT, nullptr, uint32_t(modifiers.size()), modifiers.data()}; VkExternalMemoryImageCreateInfo e{VK_STRUCTURE_TYPE_EXTERNAL_MEMORY_IMAGE_CREATE_INFO, &l, VK_EXTERNAL_MEMORY_HANDLE_TYPE_DMA_BUF_BIT_EXT}; c.pNext = &e; VK(vkCreateImage(dev, &c, nullptr, &p->i)); c.pNext = nullptr;
  VkMemoryRequirements r; vkGetImageMemoryRequirements(dev, p->i, &r); VkMemoryDedicatedAllocateInfo d{VK_STRUCTURE_TYPE_MEMORY_DEDICATED_ALLOCATE_INFO, nullptr, p->i, nullptr}; VkExportMemoryAllocateInfo x{VK_STRUCTURE_TYPE_EXPORT_MEMORY_ALLOCATE_INFO, &d, VK_EXTERNAL_MEMORY_HANDLE_TYPE_DMA_BUF_BIT_EXT}; VkMemoryAllocateInfo a{VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO, &x, r.size, memType(r.memoryTypeBits, sharedMemory)}; VK(vkAllocateMemory(dev, &a, nullptr, &p->m)); VK(vkBindImageMemory(dev, p->i, p->m, 0));
  VkImageViewCreateInfo v{VK_STRUCTURE_TYPE_IMAGE_VIEW_CREATE_INFO}; v.image = p->i; v.viewType = VK_IMAGE_VIEW_TYPE_2D; v.format = SHARED; v.subresourceRange = {VK_IMAGE_ASPECT_COLOR_BIT, 0, 1, 0, 1}; VK(vkCreateImageView(dev, &v, nullptr, &p->v));
  auto getMod = (PFN_vkGetImageDrmFormatModifierPropertiesEXT)vkGetDeviceProcAddr(dev, "vkGetImageDrmFormatModifierPropertiesEXT"); VkImageDrmFormatModifierPropertiesEXT m{VK_STRUCTURE_TYPE_IMAGE_DRM_FORMAT_MODIFIER_PROPERTIES_EXT}; VK(getMod(dev, p->i, &m)); VkImageSubresource s{VK_IMAGE_ASPECT_MEMORY_PLANE_0_BIT_EXT, 0, 0}; VkSubresourceLayout y; vkGetImageSubresourceLayout(dev, p->i, &s, &y); plane = {uint32_t(y.rowPitch), uint32_t(y.offset), m.drmFormatModifier};
  auto getFd = (PFN_vkGetMemoryFdKHR)vkGetDeviceProcAddr(dev, "vkGetMemoryFdKHR"); VkMemoryGetFdInfoKHR g{VK_STRUCTURE_TYPE_MEMORY_GET_FD_INFO_KHR, nullptr, p->m, VK_EXTERNAL_MEMORY_HANDLE_TYPE_DMA_BUF_BIT_EXT}; VK(getFd(dev, &g, &fd)); return p; }
// between the compositor (another driver as far as Vulkan knows) and this queue
static void hand(const I& i, uint32_t family, bool take, bool keep) { VkImageMemoryBarrier m{VK_STRUCTURE_TYPE_IMAGE_MEMORY_BARRIER}; m.srcAccessMask = take ? 0 : VK_ACCESS_MEMORY_WRITE_BIT; m.dstAccessMask = take ? VK_ACCESS_MEMORY_READ_BIT | VK_ACCESS_MEMORY_WRITE_BIT : 0; m.oldLayout = take && !keep ? VK_IMAGE_LAYOUT_UNDEFINED : VK_IMAGE_LAYOUT_GENERAL; m.newLayout = VK_IMAGE_LAYOUT_GENERAL; m.srcQueueFamilyIndex = take ? VK_QUEUE_FAMILY_FOREIGN_EXT : family; m.dstQueueFamilyIndex = take ? family : VK_QUEUE_FAMILY_FOREIGN_EXT; m.image = i->i; m.subresourceRange = {VK_IMAGE_ASPECT_COLOR_BIT, 0, 1, 0, 1};
  if (take && !keep) m.srcQueueFamilyIndex = m.dstQueueFamilyIndex = VK_QUEUE_FAMILY_IGNORED; vkCmdPipelineBarrier(cmd, VK_PIPELINE_STAGE_ALL_COMMANDS_BIT, VK_PIPELINE_STAGE_ALL_COMMANDS_BIT, 0, 0, nullptr, 0, nullptr, 1, &m); }
struct Slot { VkCommandBuffer cmd{}; VkQueryPool stamps{}; VkFence done{}; VkSemaphore wait{}, signal{}; bool used{}; };
static void copy(const I& a, const I& b) { barrier(); VkImageCopy c{{VK_IMAGE_ASPECT_COLOR_BIT, 0, 0, 1}, {}, {VK_IMAGE_ASPECT_COLOR_BIT, 0, 0, 1}, {}, {b->w, b->h, 1}}; vkCmdCopyImage(cmd, a->i, VK_IMAGE_LAYOUT_GENERAL, b->i, VK_IMAGE_LAYOUT_GENERAL, 1, &c); barrier(); }
int main(int argc, char** argv) { std::string dll; int64_t minor = -1; for (int i = 1; i + 1 < argc; i += 2) { std::string k = argv[i]; if (k == "--library") dll = argv[i + 1]; else if (k == "--render-minor") minor = atoll(argv[i + 1]); else if (k == "--test-cpu-visible") sharedMemory |= VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT; else if (k == "--test-plain-driver") storage = fenceIn = fenceOut = false; else if (k == "--socket") sock = atoi(argv[i + 1]); }
  prctl(PR_SET_PDEATHSIG, SIGTERM); prctl(PR_SET_DUMPABLE, 1); onFailure = [](const std::string& s) { Failed f{FAILED, {}}; snprintf(f.text, sizeof f.text, "%s", s.c_str()); send(f, {}); };
  Setup in{}; int fd; if (receive(&in, sizeof in, fd) != sizeof in || in.type != SETUP) return 1; if (in.version != VERSION) die("compositor and upscaler are of different versions"); const uint32_t w = in.width, h = in.height, W = in.outWidth, H = in.outHeight; if (w < 64 || h < 64 || W < w || H < h || W > 7680 || H > 4320 || W > w * 4 || H > h * 4 || !(in.work & (ENLARGE | BETWEEN)) || (!(in.work & ENLARGE) && (w != W || h != H)) || in.modifierCount > MAX_MODIFIERS || !in.outputs || in.outputs > MAX_OUTPUTS) die("sizes this cannot upscale");
  const bool enlarge = in.work & ENLARGE, generate = in.work & BETWEEN;
  VkApplicationInfo ai{VK_STRUCTURE_TYPE_APPLICATION_INFO}; ai.pApplicationName = "mesmerize-upscaler"; ai.apiVersion = VK_API_VERSION_1_3; VkInstanceCreateInfo ic{VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO}; ic.pApplicationInfo = &ai; VK(vkCreateInstance(&ic, nullptr, &inst)); uint32_t family;
  openGpu(minor, true, {VK_EXT_IMAGE_DRM_FORMAT_MODIFIER_EXTENSION_NAME, VK_EXT_EXTERNAL_MEMORY_DMA_BUF_EXTENSION_NAME, VK_KHR_EXTERNAL_MEMORY_FD_EXTENSION_NAME, VK_KHR_EXTERNAL_SEMAPHORE_FD_EXTENSION_NAME, VK_EXT_QUEUE_FAMILY_FOREIGN_EXTENSION_NAME}, family);
  VkDrmFormatModifierPropertiesListEXT ml{VK_STRUCTURE_TYPE_DRM_FORMAT_MODIFIER_PROPERTIES_LIST_EXT}; VkFormatProperties2 fp2{VK_STRUCTURE_TYPE_FORMAT_PROPERTIES_2, &ml}; vkGetPhysicalDeviceFormatProperties2(gpu, SHARED, &fp2); std::vector<VkDrmFormatModifierPropertiesEXT> mp(ml.drmFormatModifierCount); ml.pDrmFormatModifierProperties = mp.data(); vkGetPhysicalDeviceFormatProperties2(gpu, SHARED, &fp2);
  auto shareable = [&](VkFormatFeatureFlags need) { std::vector<uint64_t> v; for (auto& m : mp) { bool known = false; for (uint32_t i = 0; i < in.modifierCount; i++) known |= in.modifiers[i] == m.drmFormatModifier; if (known && m.drmFormatModifierPlaneCount == 1 && (m.drmFormatModifierTilingFeatures & need) == need) v.push_back(m.drmFormatModifier); } if (v.size() > 1) std::erase(v, uint64_t(DRM_FORMAT_MOD_LINEAR)); return v; };
  std::vector<uint64_t> mods; if (storage) mods = shareable(VK_FORMAT_FEATURE_SAMPLED_IMAGE_BIT | VK_FORMAT_FEATURE_STORAGE_IMAGE_BIT); if (mods.empty()) { storage = false; mods = shareable(VK_FORMAT_FEATURE_SAMPLED_IMAGE_BIT | VK_FORMAT_FEATURE_TRANSFER_DST_BIT); } if (mods.empty()) die("no image layout both sides can use");
  VkPhysicalDeviceExternalSemaphoreInfo xi{VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_EXTERNAL_SEMAPHORE_INFO, nullptr, VK_EXTERNAL_SEMAPHORE_HANDLE_TYPE_SYNC_FD_BIT}; VkExternalSemaphoreProperties xp{VK_STRUCTURE_TYPE_EXTERNAL_SEMAPHORE_PROPERTIES}; vkGetPhysicalDeviceExternalSemaphoreProperties(gpu, &xi, &xp); fenceIn &= !!(xp.externalSemaphoreFeatures & VK_EXTERNAL_SEMAPHORE_FEATURE_IMPORTABLE_BIT); fenceOut &= !!(xp.externalSemaphoreFeatures & VK_EXTERNAL_SEMAPHORE_FEATURE_EXPORTABLE_BIT);
  if (enlarge && ffxvkLoad(dll.c_str())) die(std::string("AMD's library: ") + ffxvkError()); Pass lp(lumaSpv, "ts"), fp(flowSpv, "tttts"), dp(denseSpv, "tttsss"), rp(regSpv, "ttts"), sp(splatSpv, "ts"), hp(halfwaySpv, "tttts"), bp(betweenSpv, "tttst"), zp(cutSpv, "ttts");
  // motion is looked for in a picture of 1440 lines at most: at 4K that is as good and four times as fast
  uint32_t less = 1; while (!enlarge && h / less > 1440) less++; Flow flow(w / less, h / less, lp, fp, dp, rp); std::unique_ptr<Between> half; if (generate) half = std::make_unique<Between>(flow, sp, hp, bp, zp); std::unique_ptr<Fsr> fsr; if (enlarge) fsr = std::make_unique<Fsr>(FSR4, w, h, W, H, in.encoding == PQ ? Fsr::Pq : Fsr::Srgb, false);
  Ready ready{READY, uint32_t(fsr ? fsr->vram : 0), {}}; std::vector<int> fds; std::vector<I> pic; for (uint32_t i = 0; i < INPUTS + in.outputs; i++) { int f; pic.push_back(shared(i < INPUTS ? w : W, i < INPUTS ? h : H, mods, ready.planes[i], f)); fds.push_back(f); }
  // `done`: the last two pictures at the size of the screen, in turn; without FSR the ones that came in
  Pass cp(copySpv, "ts"); I color = enlarge ? img(w, h, SHARED) : nullptr, done[2], flat = flow.depth, last = storage ? nullptr : img(W, H, SHARED); for (int i = 0; i < (generate ? 2 : 1); i++) done[i] = img(W, H, enlarge ? VK_FORMAT_R16G16B16A16_SFLOAT : SHARED); if (!generate) done[1] = done[0]; int turn = 0;
  // the picture `a` to the compositor's image `o`
  auto give = [&](const I& a, const I& o) { int z = 0; if (storage) cp.run({a, o}, z, W, H); else { cp.run({a, last}, z, W, H); copy(last, o); } };
  auto make = [&](const I& o, float t) { if (storage) half->run(flow, done[turn], done[turn ^ 1], o, t); else { half->run(flow, done[turn], done[turn ^ 1], last, t); copy(last, o); } };
  I practice = img(W, H, SHARED); auto work = [&](bool reset) { turn ^= 1; flow.run(enlarge ? color : done[turn], 0, false, enlarge); barrier(); if (fsr) fsr->run(color, flat, flow.mv, nullptr, done[turn], 0, 0, .5f, reset, 16); if (half) { half->look(flow); half->run(flow, done[turn], done[turn ^ 1], practice, .5f); } };
  // one picture for nothing: the driver compiles what is not in its cache now, before anybody waits for a picture
  begin(); { int z = 0; VkClearColorValue d{{.01f}}; VkImageSubresourceRange r{VK_IMAGE_ASPECT_COLOR_BIT, 0, 1, 0, 1}; barrier(); vkCmdClearColorImage(cmd, flat->i, VK_IMAGE_LAYOUT_GENERAL, &d, 1, &r); barrier(); cp.run({done[0], flow.react}, z, 8, 8); if (fsr) { flow.run(color, 0, false); barrier(); fsr->run(color, flat, flow.mv, nullptr, done[0], 0, 0, 0, true, 16); } work(false); } submit(); flow.n = 0;
  // a GPU this is too much for is found out now, by the best of three pictures
  float best = 1e9f; for (int i = 0; i < 3; i++) { begin(); stamp(); work(false); stamp(); submit(); best = std::min(best, float(ms(0, 1))); } flow.n = 0; practice = nullptr;
  const char* limit = getenv("MESMERIZE_UPSCALER_LIMIT_MS"); if (best > (limit ? float(atof(limit)) : TOO_SLOW)) { char t[160]; snprintf(t, sizeof t, "this GPU would need %.0f ms per picture, which is too slow", best); die(t); }
  fprintf(stderr, "auto-fsr: %s, %s%s%s%s, %.1f ms per picture%s%s\n", props.deviceName, enlarge ? "FSR 4.1.2" : "", generate ? " frame generation" : "", standIn ? " with the network of family " : "", standIn ? standIn : "", best, storage ? "" : ", shared images by copy", fenceIn && fenceOut ? "" : ", no fence files");
  constexpr int SLOTS = 3; Slot slots[SLOTS]; for (auto& s : slots) { VkCommandBufferAllocateInfo c{VK_STRUCTURE_TYPE_COMMAND_BUFFER_ALLOCATE_INFO, nullptr, pool, VK_COMMAND_BUFFER_LEVEL_PRIMARY, 1}; VK(vkAllocateCommandBuffers(dev, &c, &s.cmd)); VkQueryPoolCreateInfo q{VK_STRUCTURE_TYPE_QUERY_POOL_CREATE_INFO}; q.queryType = VK_QUERY_TYPE_TIMESTAMP; q.queryCount = 256; VK(vkCreateQueryPool(dev, &q, nullptr, &s.stamps)); VkFenceCreateInfo f{VK_STRUCTURE_TYPE_FENCE_CREATE_INFO}; VK(vkCreateFence(dev, &f, nullptr, &s.done)); VkSemaphoreCreateInfo si{VK_STRUCTURE_TYPE_SEMAPHORE_CREATE_INFO}; VK(vkCreateSemaphore(dev, &si, nullptr, &s.wait)); VkExportSemaphoreCreateInfo e{VK_STRUCTURE_TYPE_EXPORT_SEMAPHORE_CREATE_INFO, nullptr, VK_EXTERNAL_SEMAPHORE_HANDLE_TYPE_SYNC_FD_BIT}; if (fenceOut) si.pNext = &e; VK(vkCreateSemaphore(dev, &si, nullptr, &s.signal)); }
  auto importFd = (PFN_vkImportSemaphoreFdKHR)vkGetDeviceProcAddr(dev, "vkImportSemaphoreFdKHR"); auto exportFd = (PFN_vkGetSemaphoreFdKHR)vkGetDeviceProcAddr(dev, "vkGetSemaphoreFdKHR"); send(ready, fds);
  float gpuMs = 0, motionMs = 0; bool first = true;
  for (uint64_t n = 0;; n++) { Frame f{}; size_t got = receive(&f, sizeof f, fd); if (!got) break; bool sense = got == sizeof f && f.type == FRAME && f.input < INPUTS && f.count && f.count <= MAX_PICTURES; for (uint32_t i = 0, seen = 0; sense && i < f.count; i++) { sense = f.output[i] < in.outputs && !(seen >> f.output[i] & 1) && f.time[i] >= 0 && f.time[i] <= 1 && (generate || f.time[i] == 1); if (sense) seen |= 1u << f.output[i]; } if (!sense) die("a message that makes no sense"); Slot& s = slots[n % SLOTS]; cmd = s.cmd; stamps = s.stamps;
    if (s.used) { VkResult r = vkWaitForFences(dev, 1, &s.done, true, 2'000'000'000); if (r != VK_SUCCESS) die(r == VK_TIMEOUT ? "the GPU did not finish within two seconds" : "the GPU was reset"); VK(vkResetFences(dev, 1, &s.done)); motionMs = ms(0, 1); gpuMs = ms(0, 2); }
   
    bool wait = fd >= 0; if (wait && !fenceIn) { pollfd p{fd, POLLIN, 0}; if (poll(&p, 1, 2000) != 1) die("the desktop did not finish a picture within two seconds"); close(fd); wait = false; } if (wait) { VkImportSemaphoreFdInfoKHR i{VK_STRUCTURE_TYPE_IMPORT_SEMAPHORE_FD_INFO_KHR, nullptr, s.wait, VK_SEMAPHORE_IMPORT_TEMPORARY_BIT, VK_EXTERNAL_SEMAPHORE_HANDLE_TYPE_SYNC_FD_BIT, fd}; VK(importFd(dev, &i)); }
    const I& a = pic[f.input]; begin(); hand(a, family, true, true); stamp(); int z = 0; if (f.reset) flow.n = 0; turn ^= 1; const I& seen = enlarge ? color : done[turn]; cp.run({a, seen}, z, w, h); flow.run(seen, 0, false, enlarge); stamp();
    barrier();
    if (fsr) fsr->run(color, flat, flow.mv, nullptr, done[turn], 0, 0, std::clamp(f.sharpness, 0.f, 1.f), f.reset || first, std::clamp(f.milliseconds, 1.f, 200.f));
    if (half && !f.reset && !first) half->look(flow);
    for (uint32_t i = 0; i < f.count; i++) { const I& m = pic[INPUTS + f.output[i]]; float t = f.reset || first ? 1 : f.time[i]; hand(m, family, true, false); if (t == 0 || t == 1) give(done[turn ^ (t == 0)], m); else make(m, t); hand(m, family, false, true); }
    stamp(); hand(a, family, false, true); VK(vkEndCommandBuffer(cmd)); first = false;
    VkPipelineStageFlags st = VK_PIPELINE_STAGE_ALL_COMMANDS_BIT; VkSubmitInfo q{VK_STRUCTURE_TYPE_SUBMIT_INFO}; q.waitSemaphoreCount = wait; q.pWaitSemaphores = &s.wait; q.pWaitDstStageMask = &st; q.commandBufferCount = 1; q.pCommandBuffers = &cmd; q.signalSemaphoreCount = fenceOut; q.pSignalSemaphores = &s.signal; VK(vkQueueSubmit(queue, 1, &q, s.done)); s.used = true; int sig = -1; if (!fenceOut) { if (vkWaitForFences(dev, 1, &s.done, true, 2'000'000'000) != VK_SUCCESS) die("the GPU did not finish within two seconds"); } else { VkSemaphoreGetFdInfoKHR g{VK_STRUCTURE_TYPE_SEMAPHORE_GET_FD_INFO_KHR, nullptr, s.signal, VK_EXTERNAL_SEMAPHORE_HANDLE_TYPE_SYNC_FD_BIT}; VK(exportFd(dev, &g, &sig)); } send(Queued{QUEUED, f.input, gpuMs, motionMs}, sig >= 0 ? std::vector<int>{sig} : std::vector<int>{}); }
  vkDeviceWaitIdle(dev); if (fsr) ffxDestroyContext(&fsr->c, nullptr); return 0; }
