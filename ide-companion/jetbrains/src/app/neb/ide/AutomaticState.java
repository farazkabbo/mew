package app.neb.ide;

/** Epoch ownership prevents a disabled/replaced watcher from authorizing a queued edit. */
final class AutomaticState {
  private long epoch;
  private boolean enabled;
  private boolean busy;

  synchronized void enable() {
    enabled = true;
    busy = false;
    epoch++;
  }

  synchronized void disable() {
    enabled = false;
    busy = false;
    epoch++;
  }

  synchronized long begin() {
    if (!enabled || busy) return 0;
    busy = true;
    return ++epoch;
  }

  synchronized boolean current(long token) {
    return enabled && busy && epoch == token;
  }

  synchronized void finish(long token) {
    if (epoch == token) {
      busy = false;
      epoch++;
    }
  }
}
