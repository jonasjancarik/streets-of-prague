// Native signed NGX uses SDK exports. The legacy worker still uses the driver ABI.
#define WIN32_LEAN_AND_MEAN
#include <vulkan/vulkan.h>
#include <windows.h>
#define NGX_SNIPPET_BUILD 1
#include <cstdio>
#include <cstring>
#include <initializer_list>
#include <nvsdk_ngx_vk.h>
#include <type_traits>

static HMODULE core, nr;
static NVSDK_NGX_Parameter *params;
static NVSDK_NGX_Handle *feature;
static VkDevice device;
#define API(module, name)                                                      \
  reinterpret_cast<decltype(&NVSDK_NGX_VULKAN_##name)>(                        \
      GetProcAddress(module, "NVSDK_NGX_VULKAN_" #name))
#define CALL(module, name, ...)                                                \
  do {                                                                         \
    auto fn = API(module, name);                                               \
    if (!fn)                                                                   \
      return ERROR_PROC_NOT_FOUND;                                             \
    auto r = fn(__VA_ARGS__);                                                  \
    static bool logged = false;                                                \
    if ((sdk && strcmp(#name, "EvaluateFeature") != 0) || !logged || NVSDK_NGX_FAILED(r))                                        \
      fprintf(stderr, #name " = 0x%08x\n", unsigned(r));                       \
    logged = true;                                                             \
    if (NVSDK_NGX_FAILED(r))                                                   \
      return unsigned(r);                                                      \
  } while (0)

static bool sdk;
extern "C" unsigned init_nr(const wchar_t *driver, const wchar_t *data,
                            VkInstance instance, VkPhysicalDevice gpu,
                            VkDevice dev, PFN_vkGetInstanceProcAddr gi,
                            PFN_vkGetDeviceProcAddr gd, unsigned use_sdk) {
  device = dev;
  sdk = use_sdk != 0;
  if (sdk) {
    // Local export library links NVIDIA's unmodified nvsdk_ngx_d.lib.
    if (!core)
      core = LoadLibraryExW(L"ngxsdk.dll", nullptr,
                            LOAD_LIBRARY_SEARCH_APPLICATION_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32);
    if (!core)
      return GetLastError();
    nr = core;
    using Init = NVSDK_NGX_Result (NVSDK_CONV *)(
        const char *, NVSDK_NGX_EngineType, const char *, const wchar_t *,
        VkInstance, VkPhysicalDevice, VkDevice, PFN_vkGetInstanceProcAddr,
        PFN_vkGetDeviceProcAddr, const NVSDK_NGX_FeatureCommonInfo *, NVSDK_NGX_Version);
    auto init = reinterpret_cast<Init>(GetProcAddress(core, "NVSDK_NGX_VULKAN_Init_with_ProjectID"));
    if (!init)
      return ERROR_PROC_NOT_FOUND;
    for (auto name : {"NVSDK_NGX_Parameter_SetUI","NVSDK_NGX_Parameter_SetI",
                      "NVSDK_NGX_Parameter_SetF","NVSDK_NGX_Parameter_SetVoidPointer"})
      if (!GetProcAddress(core, name))
        return ERROR_PROC_NOT_FOUND;
    auto r = init("37e20bbb-3bb7-4c81-861e-76c9283eafdc", NVSDK_NGX_ENGINE_TYPE_CUSTOM,
                  "0.1.0", data, instance, gpu, dev, gi, gd, nullptr, NVSDK_NGX_Version_API);
    fprintf(stderr, "NGX Vulkan SDK Init_with_ProjectID = 0x%08x\n", unsigned(r));
    if (NVSDK_NGX_FAILED(r))
      return unsigned(r);
  } else {
    core = LoadLibraryExW(driver, nullptr,
                          LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32);
    if (!core)
      return GetLastError();
    nr = core;
    CALL(core, Init_Ext2, 0ULL, data, instance, gpu, dev, gi, gd,
         NVSDK_NGX_Version_API, nullptr);
  }
  CALL(core, GetCapabilityParameters, &params);
  if (!sdk && GetEnvironmentVariableW(L"SOP_NR_DIRECT", nullptr, 0)) {
    nr = LoadLibraryExW(L"nvngx_dlssnr.dll", nullptr,
                        LOAD_LIBRARY_SEARCH_APPLICATION_DIR |
                            LOAD_LIBRARY_SEARCH_SYSTEM32);
    if (!nr)
      return GetLastError();
    fprintf(stderr, "Standalone Vulkan model\n");
    CALL(nr, Init_Ext2, 0ULL, data, instance, gpu, dev, gi, gd,
         NVSDK_NGX_Version_API, params);
  }
  return 0;
}

// Windows x64 NGX is built with MSVC. MinGW overload order differs.
// Call the actual SDK Set slots by parameter type using their native
// signatures.
template <typename T> static void put(const char *key, T value) {
  constexpr int slot = std::is_same_v<T, void *>     ? 0
                       : std::is_same_v<T, int>      ? 3
                       : std::is_same_v<T, unsigned> ? 4
                       : std::is_same_v<T, float>    ? 6
                                                     : -1;
  static_assert(slot >= 0);
  using Fn = void (*)(NVSDK_NGX_Parameter *, const char *, T);
  if (sdk) {
    constexpr auto name = std::is_same_v<T, void *> ? "NVSDK_NGX_Parameter_SetVoidPointer"
                          : std::is_same_v<T, int> ? "NVSDK_NGX_Parameter_SetI"
                          : std::is_same_v<T, unsigned> ? "NVSDK_NGX_Parameter_SetUI"
                          : "NVSDK_NGX_Parameter_SetF";
    reinterpret_cast<Fn>(GetProcAddress(core, name))(params, key, value);
    return;
  }
  auto table = *reinterpret_cast<Fn **>(params);
  table[slot](params, key, value);
}
extern "C" void tune_nr(const float *levels) {
  put("DLSSNR.Intensity", levels[0]);
  put("DLSSNR.LocalStructureStrength", levels[1]);
  put("DLSSNR.LocalToneStrength", levels[2]);
  put("DLSSNR.SkinStructureStrength", levels[3]);
}

extern "C" unsigned create_nr(VkCommandBuffer cmd, unsigned w, unsigned h,
                              unsigned preset) {
  put("CreationNodeMask", 1u);
  put("VisibilityNodeMask", 1u);
  put("DLSSNR.Intensity", 1.f);
  put("DLSSNR.Style", 0);
  put("DLSSNR.LocalStructureStrength", 1.f);
  put("DLSSNR.LocalToneStrength", 1.f);
  put("DLSSNR.SkinStructureStrength", 1.f);
  put("DLSSNR.UseAutoMask", 0u);
#define RECT(x)                                                                \
  put("DLSSNR." x "SubrectBaseX", 0u);                                         \
  put("DLSSNR." x "SubrectBaseY", 0u);                                         \
  put("DLSSNR." x "SubrectWidth", w);                                          \
  put("DLSSNR." x "SubrectHeight", h)
  RECT("Color");
  RECT("Depth");
  RECT("MVec");
  RECT("Output");
  put("Width", w);
  put("Height", h);
  put("OutWidth", w);
  put("OutHeight", h);
  put("DLSSNR.Width", w);
  put("DLSSNR.Height", h);
  put("DLSSNR.Enabled", 1u);
  put("DLSSNR.Hint.Render.Preset", preset);
  put("DLSSNR.UICorrection", 1u);
  put("DLSSNR.ControlMask", static_cast<void *>(nullptr));
  CALL(nr, CreateFeature1, device, cmd, static_cast<NVSDK_NGX_Feature>(18),
       params, &feature);
  wchar_t path[1024] = {};
  auto model = GetModuleHandleW(L"nvngx_dlssnr.dll");
  if (!model || !GetModuleFileNameW(model, path, 1024))
    return ERROR_MOD_NOT_FOUND;
  fprintf(stderr, "Model: %ls\n", path);
  return 0;
}

struct Image {
  VkImage image;
  VkImageView view;
  VkFormat format;
};
extern "C" unsigned eval_nr(VkCommandBuffer cmd, const Image *images,
                            unsigned w, unsigned h, unsigned reset) {
  const char *names[] = {"DLSSNR.Color", "DLSSNR.Depth", "DLSSNR.MVec",
                         "DLSSNR.Output"};
  NVSDK_NGX_Resource_VK resources[4] = {};
  for (int i = 0; i < 4; i++) {
    auto &r = resources[i];
    r.Type = NVSDK_NGX_RESOURCE_VK_TYPE_VK_IMAGEVIEW;
    r.ReadWrite = i == 3 || i == 0;
    r.Resource.ImageViewInfo = {images[i].view,
                                images[i].image,
                                {VK_IMAGE_ASPECT_COLOR_BIT, 0, 1, 0, 1},
                                images[i].format,
                                w,
                                h};
    put(names[i], static_cast<void *>(&r));
  }
  put("DLSSNR.DepthInverted", 0u);
  put("DLSSNR.Reset", reset);
  put("DLSSNR.MVecScaleX", 1.f);
  put("DLSSNR.MVecScaleY", 1.f);
  CALL(nr, EvaluateFeature, cmd, feature, params, nullptr);
  return 0;
}
extern "C" unsigned close_nr() {
  CALL(nr, ReleaseFeature, feature);
  if (nr != core) {
    CALL(nr, Shutdown1, device);
  }
  CALL(core, DestroyParameters, params);
  if (nr == core) {
    CALL(core, Shutdown1, device);
  }
  params = nullptr;
  feature = nullptr;
  return 0;
}
