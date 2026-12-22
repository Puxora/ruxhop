#pragma once
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
typedef struct RuxHopHandle RuxHopHandle;
RuxHopHandle *ruxhop_open(const uint8_t *key, const char *config);
typedef bool (*RuxHopProxyResolver)(const char *origin, char *output, size_t capacity);
RuxHopHandle *ruxhop_open_with_proxy(const uint8_t *key, const char *config, RuxHopProxyResolver resolver);
char *ruxhop_call(RuxHopHandle *handle, const char *command);
void ruxhop_free(char *text);
void ruxhop_close(RuxHopHandle *handle);
