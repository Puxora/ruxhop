#pragma once
#include <stdint.h>
typedef struct RLHandle RLHandle;
RLHandle *rl_open(const uint8_t *key, const char *config);
char *rl_call(RLHandle *handle, const char *command);
void rl_free(char *text);
void rl_close(RLHandle *handle);
