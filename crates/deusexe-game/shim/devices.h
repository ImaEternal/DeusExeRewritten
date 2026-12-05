#pragma once

#ifdef __cplusplus
extern "C" {
#endif

typedef struct DeusExeDevices DeusExeDevices;
DeusExeDevices* DeusExeCreateDevices(void);
void DeusExeDestroyDevices(DeusExeDevices* devices);

#ifdef __cplusplus
}
#endif
