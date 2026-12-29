#ifndef NEB_SOURCE_CONSENT_PHASE_H
#define NEB_SOURCE_CONSENT_PHASE_H

#include <stdbool.h>

typedef enum {
  NebConsentOpening,
  NebConsentPromptActive,
  NebConsentRestoring,
  NebConsentRestored,
  NebConsentInvalid,
} NebConsentPhase;

typedef enum {
  NebConsentOriginal,
  NebConsentPrompt,
  NebConsentOther,
} NebConsentOwner;

static inline NebConsentPhase neb_consent_activation(NebConsentPhase phase,
                                                     NebConsentOwner owner) {
  if (phase == NebConsentOpening && owner == NebConsentPrompt)
    return NebConsentPromptActive;
  if (phase == NebConsentRestoring && owner == NebConsentOriginal)
    return NebConsentRestored;
  return NebConsentInvalid;
}

static inline bool neb_consent_focus_event(bool sampled_original, bool observed_original,
                                           bool missing_at_owned_modal) {
  return (sampled_original && observed_original) || missing_at_owned_modal;
}

static inline bool neb_consent_can_confirm(NebConsentPhase phase) {
  return phase == NebConsentPromptActive;
}

static inline NebConsentPhase neb_consent_begin_restore(NebConsentPhase phase) {
  return neb_consent_can_confirm(phase) ? NebConsentRestoring : NebConsentInvalid;
}

static inline bool neb_consent_can_send(NebConsentPhase phase) {
  return phase == NebConsentRestored;
}

static inline bool neb_consent_authorized(NebConsentPhase phase, bool approved) {
  return approved && neb_consent_can_send(phase);
}

#endif
