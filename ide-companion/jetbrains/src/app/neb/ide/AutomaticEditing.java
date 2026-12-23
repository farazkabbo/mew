package app.neb.ide;

import com.intellij.ide.util.PropertiesComponent;
import com.intellij.openapi.Disposable;
import com.intellij.openapi.application.ApplicationManager;
import com.intellij.openapi.application.ModalityState;
import java.util.concurrent.*;

/** One bounded metadata waiter per IDE process, never one per editor/project. */
public final class AutomaticEditing implements Disposable {
  static final String ENABLED = "neb.ide.automatic";
  private final AutomaticState state = new AutomaticState();
  private final ScheduledExecutorService worker =
      Executors.newSingleThreadScheduledExecutor(
          r -> {
            Thread thread = new Thread(r, "Neb automatic source edit");
            thread.setDaemon(true);
            return thread;
          });
  private ScheduledFuture<?> task;
  private volatile Process watch;
  private String seen = "";

  static AutomaticEditing get() {
    return ApplicationManager.getApplication().getService(AutomaticEditing.class);
  }

  synchronized void startIfEnabled() {
    if (!System.getProperty("os.name", "").startsWith("Mac")
        || task != null
        || !PropertiesComponent.getInstance().getBoolean(ENABLED, false)) return;
    state.enable();
    task = worker.scheduleWithFixedDelay(this::poll, 0, 3, TimeUnit.SECONDS);
  }

  synchronized void stop() {
    state.disable();
    if (task != null) {
      task.cancel(true);
      task = null;
    }
    Process process = watch;
    if (process != null) process.destroyForcibly();
  }

  private void poll() {
    long token = state.begin();
    if (token == 0) return;
    boolean handedOff = false;
    Process child = null;
    AutomaticSource[] source = {null};
    try {
      Trust.Pin pin = Trust.saved();
      if (!state.current(token)) return;
      ApplicationManager.getApplication()
          .invokeAndWait(
              () ->
                  source[0] =
                      AutomaticSource.capture(
                          () -> state.current(token), () -> state.finish(token)),
              ModalityState.nonModal());
      if (source[0] == null || !state.current(token)) return;
      child = Trust.launch(pin, true);
      watch = child;
      if (!state.current(token)) return;
      String edit =
          WatchProtocol.waitForEdit(
              child.getInputStream(), child.getOutputStream(), ProcessHandle.current().pid(), seen);
      if (edit == null || !state.current(token)) return;
      seen = edit; // Retire this ID even if context changed: never retry it in a new document.
      handedOff = true;
      ApplicationManager.getApplication()
          .invokeLater(
              () -> {
                try {
                  ApplyPreparedEdit.beginAutomatic(source[0].context, pin, edit);
                } catch (RuntimeException ignored) {
                  source[0].context.finished.run();
                }
              },
              ModalityState.nonModal());
    } catch (Exception ignored) {
      // Missing app, stale pins and closed transports confer no authority. Never prompt here.
    } finally {
      if (child != null) child.destroyForcibly();
      if (watch == child) watch = null;
      if (!handedOff) {
        if (source[0] != null) source[0].close();
        state.finish(token);
      }
    }
  }

  @Override
  public void dispose() {
    stop();
    worker.shutdownNow();
  }
}
