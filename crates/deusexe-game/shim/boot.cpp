#include <Windows.h>
#include <CommCtrl.h>
#include <cmath>
#include <cstring>
#include <cwchar>

#ifndef SendMessageX
#define SendMessageX(h,m,w,l) ::SendMessageW((h),(m),(WPARAM)(w),(LPARAM)(l))
#define SendMessageLX(h,m,w,l) ::SendMessageW((h),(m),(WPARAM)(w),(LPARAM)(l))
#endif

#pragma pack(push, 4)
#include "Core.h"
#include "Engine.h"
#include "Extension.h"
#include "DeusEx.h"
#pragma pack(pop)

__declspec(dllimport) void __cdecl InitWindowing();

// Ensure `BorderlessFullscreenWindow` and `GUIScalingFix` strings live in the binary for capability detection.
static const char* const kCapBorderless = "BorderlessFullscreenWindow";
static const char* const kCapGuiScale   = "GUIScalingFix";
static const wchar_t* const kSection    = L"DeusExe";

static int   g_GuiScale = 0;
static int   g_LastSizeX = 0;
static int   g_LastSizeY = 0;
typedef void (UObject::*NativeFn)(FFrame&, void* const);
static NativeFn g_OrigPreRenderWindows = nullptr;

class XRootWindowHack : public XRootWindow {
public:
    void ApplyGuiScale(UCanvas* pCanvas) {
        if (g_GuiScale <= 0 || !pCanvas) return;
        if (hMultiplier != g_GuiScale || vMultiplier != g_GuiScale
            || g_LastSizeX != pCanvas->X || g_LastSizeY != pCanvas->Y)
        {
            ResizeRoot(pCanvas);
            const float fScale = static_cast<float>(g_GuiScale);
            width *= hMultiplier / fScale;
            height *= vMultiplier / fScale;
            clipRect.clipWidth = width;
            clipRect.clipHeight = height;
            if (winGC) winGC->SetClipRect(clipRect);
            hMultiplier = g_GuiScale;
            vMultiplier = g_GuiScale;
            for (XWindow* pChild = GetBottomChild(); pChild != nullptr; pChild = pChild->GetHigherSibling()) {
                pChild->Hide();
                pChild->Show();
            }
            g_LastSizeX = pCanvas->X;
            g_LastSizeY = pCanvas->Y;
        }
    }
};

struct APlayerPawnExtHook : public APlayerPawnExt {
    void HookPreRenderWindows(FFrame& Stack, RESULT_DECL) {
        FFrame OrigStack = Stack;
        P_GET_OBJECT(UCanvas, pCanvas);
        P_FINISH;
        if (g_OrigPreRenderWindows) {
            (this->*g_OrigPreRenderWindows)(OrigStack, Result);
        }
        if (rootWindow) {
            static_cast<XRootWindowHack*>(rootWindow)->ApplyGuiScale(pCanvas);
        }
    }
};

static void SetBorderless(HWND hWnd, bool allMonitors) {
    if (!hWnd) return;
    LONG style = GetWindowLongW(hWnd, GWL_STYLE);
    style = (style & ~(WS_CAPTION | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU)) | WS_POPUP | WS_VISIBLE;
    SetWindowLongW(hWnd, GWL_STYLE, style);
    if (allMonitors) {
        SetWindowPos(hWnd, HWND_TOP,
            GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN),
            SWP_FRAMECHANGED | SWP_SHOWWINDOW);
    } else {
        MONITORINFO mi{};
        mi.cbSize = sizeof(mi);
        HMONITOR mon = MonitorFromWindow(hWnd, MONITOR_DEFAULTTONEAREST);
        if (GetMonitorInfoW(mon, &mi)) {
            SetWindowPos(hWnd, HWND_TOP,
                mi.rcMonitor.left, mi.rcMonitor.top,
                mi.rcMonitor.right - mi.rcMonitor.left, mi.rcMonitor.bottom - mi.rcMonitor.top,
                SWP_FRAMECHANGED | SWP_SHOWWINDOW);
        }
    }
}

static float CalcAutoFov(int w, int h) {
    if (w <= 0 || h <= 0) return 75.0f;
    const float kBaseFovRad = 75.0f * (3.14159265f / 180.0f);
    const float f = std::atan(std::tan(kBaseFovRad * 0.5f) * (static_cast<float>(w) / static_cast<float>(h)) * 0.75f) * 2.0f;
    return f * (180.0f / 3.14159265f);
}

extern "C" int DeusExeRunGame() {
    (void)kCapBorderless;
    (void)kCapGuiScale;

    GIsStarted = 1;
    GIsServer = 1;
    GIsClient = !ParseParam(appCmdLine(), L"SERVER");
    GIsEditor = 0;
    GIsScriptable = 1;
    GLazyLoad = !GIsClient;

    int fpsLimit = 120;
    UBOOL rawInput = TRUE;
    UBOOL autoFov = TRUE;
    UBOOL borderless = FALSE;
    UBOOL borderlessAll = FALSE;
    UBOOL singleCpu = FALSE;
    GConfig->GetInt(kSection, L"FPSLimit", fpsLimit);
    GConfig->GetInt(kSection, L"GUIScalingFix", g_GuiScale);
    GConfig->GetBool(kSection, L"RawInput", rawInput);
    GConfig->GetBool(kSection, L"UseAutoFOV", autoFov);
    GConfig->GetBool(kSection, L"BorderlessFullscreenWindow", borderless);
    GConfig->GetBool(kSection, L"BorderlessFullscreenWindowAllMonitors", borderlessAll);
    GConfig->GetBool(kSection, L"UseSingleCPU", singleCpu);

    if (singleCpu) SetProcessAffinityMask(GetCurrentProcess(), 0x1);
    if (rawInput) GConfig->SetBool(L"WinDrv.WindowsClient", L"UseDirectInput", FALSE);
    if (borderless) GConfig->SetBool(L"WinDrv.WindowsClient", L"StartupFullscreen", FALSE);

    InitWindowing();
    UClass* pEngineClass = LoadClass<UGameEngine>(nullptr, L"ini:Engine.Engine.GameEngine", nullptr, LOAD_NoFail, nullptr);
    UEngine* pEngine = ConstructObject<UEngine>(pEngineClass);
    if (!pEngine) return 1;
    pEngine->Init();

    // Hook APlayerPawnExt::execPreRenderWindows for GUIScalingFix
    if (g_GuiScale > 0 && GNatives[EXTENSION_PreRenderWindows]) {
        g_OrigPreRenderWindows = GNatives[EXTENSION_PreRenderWindows];
        GNatives[EXTENSION_PreRenderWindows] = static_cast<NativeFn>(&APlayerPawnExtHook::HookPreRenderWindows);
    }

    UViewport* pViewport = (GIsClient && pEngine->Client && pEngine->Client->Viewports.Num() > 0)
        ? pEngine->Client->Viewports(0) : nullptr;
    HWND hWnd = pViewport ? static_cast<HWND>(pViewport->GetWindow()) : nullptr;
    if (borderless && hWnd) SetBorderless(hWnd, borderlessAll != FALSE);

    int lastFovW = 0, lastFovH = 0;
    if (autoFov && pViewport && hWnd) {
        RECT r{};
        GetClientRect(hWnd, &r);
        lastFovW = r.right - r.left;
        lastFovH = r.bottom - r.top;
        wchar_t cmd[32];
        swprintf_s(cmd, L"fov %6.3f", CalcAutoFov(lastFovW, lastFovH));
        pViewport->Exec(cmd);
    }

    LARGE_INTEGER freq{}, oldTime{};
    QueryPerformanceFrequency(&freq);
    QueryPerformanceCounter(&oldTime);

    GIsRunning = 1;
    while (GIsRunning && !GIsRequestingExit) {
        LARGE_INTEGER now{};
        QueryPerformanceCounter(&now);
        const float dt = static_cast<float>(now.QuadPart - oldTime.QuadPart) / static_cast<float>(freq.QuadPart);
        const float maxTick = pEngine->GetMaxTickRate();
        if ((fpsLimit <= 0 || dt >= 1.0f / static_cast<float>(fpsLimit))
            && (maxTick <= 0.0f || dt >= 1.0f / maxTick))
        {
            pEngine->Tick(dt);
            oldTime = now;
        }
        if (pEngine->Client && pEngine->Client->Viewports.Num() == 0) {
            pViewport = nullptr;
            break;
        }
        if (autoFov && pViewport && pViewport->Actor && pViewport->Actor->DesiredFOV == pViewport->Actor->DefaultFOV) {
            if (lastFovW != pViewport->SizeX || lastFovH != pViewport->SizeY) {
                lastFovW = pViewport->SizeX;
                lastFovH = pViewport->SizeY;
                wchar_t cmd[32];
                swprintf_s(cmd, L"fov %6.3f", CalcAutoFov(lastFovW, lastFovH));
                pViewport->Exec(cmd);
            }
        }
        MSG msg{};
        while (PeekMessageW(&msg, nullptr, 0, 0, PM_REMOVE)) {
            if (msg.message == WM_QUIT) GIsRequestingExit = 1;
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if (fpsLimit > 0) Sleep(0);
    }
    GIsRunning = 0;

    if (g_OrigPreRenderWindows) {
        GNatives[EXTENSION_PreRenderWindows] = g_OrigPreRenderWindows;
        g_OrigPreRenderWindows = nullptr;
    }
    return 0;
}
