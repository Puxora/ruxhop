#pragma once
#include <stdint.h>
typedef struct RuxHopHandle RuxHopHandle;
RuxHopHandle *ruxhop_open(const uint8_t *key, const char *config);
char *ruxhop_call(RuxHopHandle *handle, const char *command);
void ruxhop_free(char *text);
void ruxhop_close(RuxHopHandle *handle);
