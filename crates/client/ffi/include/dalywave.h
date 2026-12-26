// Ядро DalyWave для Swift и C#. Договор — crates/client/ffi/src/lib.rs.
#ifndef DALYWAVE_H
#define DALYWAVE_H

#include <stddef.h>
#include <stdint.h>

#ifndef __clang__
#define _Nonnull
#define _Nullable
#endif

#ifdef __cplusplus
extern "C" {
#endif

typedef struct DwClient DwClient;
typedef struct DwSlot DwSlot;

// Колбэки приходят из потоков ядра; данные живут только до возврата из колбэка.
typedef struct DwHost {
    void *_Nullable ctx;
    // Событие для экранов: имя и JSON.
    void (*_Nonnull event)(void *_Nullable ctx, const char *_Nonnull name,
                           const uint8_t *_Nonnull json, size_t len);
    // Ответ на dw_call: ok = 1 — тело ответа, 0 — ошибка {status, code, message}.
    void (*_Nonnull reply)(void *_Nullable ctx, uint64_t id, int32_t ok,
                           const uint8_t *_Nonnull json, size_t len);
    // Вопрос к системе: ответить сразу через dw_answer(slot, …) или не отвечать.
    void (*_Nonnull ask)(void *_Nullable ctx, const char *_Nonnull what,
                         const uint8_t *_Nonnull json, size_t len, DwSlot *_Nonnull slot);
} DwHost;

// Запустить ядро. NULL — не вышло, причина уже пришла событием "fatal".
DwClient *_Nullable dw_start(const uint8_t *_Nonnull config, size_t len, DwHost host);
// Вызов с ответом. body может быть NULL.
void dw_call(DwClient *_Nonnull client, uint64_t id, const char *_Nonnull name,
             const uint8_t *_Nullable json, size_t len);
// Сообщение ядру без ответа: visible, network, route, act, …
void dw_signal(DwClient *_Nonnull client, const char *_Nonnull name,
               const uint8_t *_Nullable json, size_t len);
// Досчитать прослушивание и отправить неотправленное (до 3,5 с). Ядро после этого ещё работает.
// На компьютере — только при настоящем выходе: загрузчик возвращает задание серверу и останавливается
// насовсем (ещё до 18 с), готовое обновление ставится (macOS, до 30 с) — docs/native/desktop.md.
void dw_close(DwClient *_Nonnull client);
// Остановить ядро. Указатель после этого недействителен.
void dw_stop(DwClient *_Nonnull client);
void dw_answer(DwSlot *_Nonnull slot, const uint8_t *_Nonnull json, size_t len);

#ifdef __cplusplus
}
#endif
#endif
