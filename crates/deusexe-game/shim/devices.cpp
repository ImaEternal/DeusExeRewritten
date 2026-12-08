// Minimal device construction for the engine boundary.
// These classes live in the game's headers and cannot be replaced by zeroed
// memory. The rest of the program stays in Rust.

#include <Windows.h>
#include <CommCtrl.h>
#ifndef SendMessageX
#define SendMessageX(h,m,w,l) ::SendMessageW((h),(m),(WPARAM)(w),(LPARAM)(l))
#define SendMessageLX(h,m,w,l) ::SendMessageW((h),(m),(WPARAM)(w),(LPARAM)(l))
#endif
#pragma pack(push, 4)
#include "Core.h"
#include "FMallocWindows.h"
#include "FOutputDeviceFile.h"
#include "FOutputDeviceWindowsError.h"
#include "FFeedbackContextWindows.h"
#include "FFileManagerWindows.h"
#include "FConfigCacheIni.h"
#pragma pack(pop)

#include <cstdlib>
#include <new>

extern "C" {

struct DeusExeDevices
{
    FMallocWindows*              Malloc;
    FOutputDeviceFile*           Log;
    FOutputDeviceWindowsError*   Error;
    FFeedbackContextWindows*     Feedback;
    FFileManagerWindows*         Files;
    FConfigCache* (*ConfigFactory)();
};

static DeusExeDevices* g_Devices = nullptr;

__declspec(dllexport) DeusExeDevices* DeusExeCreateDevices()
{
    if (g_Devices)
        return g_Devices;

    void* memory = std::malloc(sizeof(DeusExeDevices));
    if (!memory)
        return nullptr;
    DeusExeDevices* devices = new (memory) DeusExeDevices();

    void* mallocMemory = std::malloc(sizeof(FMallocWindows));
    void* logMemory = std::malloc(sizeof(FOutputDeviceFile));
    void* errorMemory = std::malloc(sizeof(FOutputDeviceWindowsError));
    void* feedbackMemory = std::malloc(sizeof(FFeedbackContextWindows));
    void* filesMemory = std::malloc(sizeof(FFileManagerWindows));
    if (!mallocMemory || !logMemory || !errorMemory || !feedbackMemory || !filesMemory)
    {
        std::free(mallocMemory);
        std::free(logMemory);
        std::free(errorMemory);
        std::free(feedbackMemory);
        std::free(filesMemory);
        std::free(memory);
        return nullptr;
    }

    devices->Malloc = new (mallocMemory) FMallocWindows();
    devices->Log = new (logMemory) FOutputDeviceFile();
    devices->Error = new (errorMemory) FOutputDeviceWindowsError();
    devices->Feedback = new (feedbackMemory) FFeedbackContextWindows();
    devices->Files = new (filesMemory) FFileManagerWindows();
    devices->ConfigFactory = &FConfigCacheIni::Factory;
    g_Devices = devices;
    return devices;
}

__declspec(dllexport) void DeusExeDestroyDevices(DeusExeDevices* devices)
{
    if (!devices)
        return;
    devices->Files->~FFileManagerWindows();
    devices->Feedback->~FFeedbackContextWindows();
    devices->Error->~FOutputDeviceWindowsError();
    devices->Log->~FOutputDeviceFile();
    devices->Malloc->~FMallocWindows();
    std::free(devices->Files);
    std::free(devices->Feedback);
    std::free(devices->Error);
    std::free(devices->Log);
    std::free(devices->Malloc);
    if (g_Devices == devices)
        g_Devices = nullptr;
    devices->~DeusExeDevices();
    std::free(devices);
}

}
