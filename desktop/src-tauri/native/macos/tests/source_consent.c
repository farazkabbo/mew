#include "../source_consent_phase.h"

#include <assert.h>

int main(void) {
  assert(neb_consent_focus_event(true, true, false));
  assert(neb_consent_focus_event(false, false, true));
  assert(!neb_consent_focus_event(true, false, false)); // another control and back
  assert(!neb_consent_focus_event(false, true, false)); // lost focus while source owns activation
  NebConsentPhase phase = NebConsentOpening;
  assert(!neb_consent_can_confirm(phase));
  phase = neb_consent_activation(phase, NebConsentPrompt);
  assert(neb_consent_can_confirm(phase));
  phase = neb_consent_begin_restore(phase);
  assert(!neb_consent_can_send(phase));
  assert(neb_consent_can_send(neb_consent_activation(phase, NebConsentOriginal)));
  phase = neb_consent_activation(phase, NebConsentOriginal);
  // Echoed producer ACKs and even a complete focus round trip cannot grant native consent.
  assert(!neb_consent_authorized(NebConsentOpening, true));
  assert(!neb_consent_authorized(phase, false));
  assert(neb_consent_authorized(phase, true));

  // The same source returning does not erase an intervening unrelated activation.
  phase = neb_consent_activation(NebConsentOpening, NebConsentPrompt);
  phase = neb_consent_activation(phase, NebConsentOther);
  assert(!neb_consent_can_confirm(phase));
  phase = neb_consent_begin_restore(phase);
  assert(!neb_consent_can_send(neb_consent_activation(phase, NebConsentOriginal)));

  // Even the original source cannot preempt the application-owned restore.
  phase = neb_consent_activation(NebConsentPromptActive, NebConsentOriginal);
  assert(!neb_consent_can_send(neb_consent_begin_restore(phase)));
  assert(!neb_consent_can_send(neb_consent_activation(NebConsentRestored, NebConsentPrompt)));
  return 0;
}
