package app.neb.ide;

import com.intellij.openapi.actionSystem.*;
import com.intellij.openapi.application.*;
import com.intellij.openapi.command.WriteCommandAction;
import com.intellij.openapi.editor.*;
import com.intellij.openapi.fileEditor.*;
import com.intellij.openapi.project.Project;
import com.intellij.openapi.ui.Messages;
import com.intellij.openapi.vfs.*;
import com.intellij.openapi.wm.*;
import java.awt.*;
import java.util.concurrent.*;
import java.util.concurrent.atomic.AtomicBoolean;
import javax.swing.*;

public final class ApplyPreparedEdit extends AnAction {
  static final AtomicBoolean ACTIVE = new AtomicBoolean();
  private static final ScheduledExecutorService TIMER =
      Executors.newSingleThreadScheduledExecutor(
          r -> {
            Thread t = new Thread(r, "Neb edit deadline");
            t.setDaemon(true);
            return t;
          });

  @Override
  public ActionUpdateThread getActionUpdateThread() {
    return ActionUpdateThread.EDT;
  }

  @Override
  public void update(AnActionEvent e) {
    Editor editor = e.getData(CommonDataKeys.EDITOR);
    e.getPresentation()
        .setEnabledAndVisible(
            System.getProperty("os.name", "").startsWith("Mac")
                && e.getProject() != null
                && editor != null
                && editor.getEditorKind() == EditorKind.MAIN_EDITOR);
  }

  @Override
  public void actionPerformed(AnActionEvent event) {
    Project project = event.getProject();
    if (project == null || !ACTIVE.compareAndSet(false, true)) return;
    try {
      // First use may open a chooser; only snapshot after trust UI closes and focus returns.
      Trust.Pin pin = Trust.select(project);
      ApplicationManager.getApplication()
          .invokeLater(() -> begin(project, pin), ModalityState.nonModal());
    } catch (Exception e) {
      ACTIVE.set(false);
      notice(project, "Neb helper is not trusted. No edit was made.");
    }
  }

  private void begin(Project project, Trust.Pin pin) {
    begin(project, pin, () -> true, false, () -> {});
  }

  static void beginAutomatic(Context context, Trust.Pin pin, String prepared) {
    if (!context.current.getAsBoolean() || !context.valid() || !ACTIVE.compareAndSet(false, true)) {
      context.finished.run();
      return;
    }
    context.prepared = prepared;
    ApplicationManager.getApplication()
        .executeOnPooledThread(() -> new ApplyPreparedEdit().exchange(context, pin));
  }

  private void begin(
      Project project,
      Trust.Pin pin,
      java.util.function.BooleanSupplier current,
      boolean automatic,
      Runnable finished) {
    try {
      Editor editor = FileEditorManager.getInstance(project).getSelectedTextEditor();
      Core.require(editor != null);
      Context context = new Context(project, editor, current, automatic, finished);
      Core.require(context.guard().main() && context.valid());
      ApplicationManager.getApplication().executeOnPooledThread(() -> exchange(context, pin));
    } catch (Exception e) {
      ACTIVE.set(false);
      finished.run();
      if (!automatic)
        notice(project, "Focus a writable main source editor before applying Neb's prepared edit.");
    }
  }

  private void exchange(Context c, Trust.Pin pin) {
    Process process = null;
    ScheduledFuture<?> initial = null;
    final ScheduledFuture<?>[] offerDeadline = {null};
    try {
      process = Trust.launch(pin);
      Process child = process;
      initial = TIMER.schedule(child::destroyForcibly, 10, TimeUnit.SECONDS);
      boolean applied =
          Transaction.run(
              process.getInputStream(),
              process.getOutputStream(),
              c.snapshot,
              ProcessHandle.current().pid(),
              new Transaction.Target() {
                public boolean validate() {
                  boolean[] valid = {false};
                  ApplicationManager.getApplication()
                      .invokeAndWait(() -> valid[0] = c.valid(), ModalityState.nonModal());
                  return valid[0];
                }

                public boolean apply(String text, long expiry, long mono) {
                  boolean[] applied = {false};
                  ApplicationManager.getApplication()
                      .invokeAndWait(
                          () -> {
                            if (System.nanoTime() >= mono) return;
                            WriteCommandAction.runWriteCommandAction(
                                c.project,
                                "Apply Neb's Prepared Edit",
                                null,
                                () -> {
                                  try {
                                    Core.require(System.nanoTime() < mono);
                                    Core.apply(
                                        c.guard(),
                                        c.snapshot,
                                        expiry,
                                        System.currentTimeMillis(),
                                        () -> {
                                          c.editor
                                              .getDocument()
                                              .replaceString(
                                                  c.snapshot.start(), c.snapshot.end(), text);
                                          applied[0] = true;
                                        });
                                  } catch (IllegalArgumentException ignored) {
                                  }
                                });
                          },
                          ModalityState.nonModal());
                  return applied[0];
                }
              },
              () -> offerDeadline[0] = TIMER.schedule(child::destroyForcibly, 5, TimeUnit.SECONDS),
              c.prepared,
              c.capturedAtUnixMs);
      feedback(
          c,
          applied
              ? "Neb's prepared edit was applied. Undo reverses it."
              : "Prepared edit refused because the source context changed.");
    } catch (Exception e) {
      feedback(
          c,
          "Prepared edit did not complete. Check the source editor; an uncertain edit is never"
              + " retried automatically.");
    } finally {
      if (initial != null) initial.cancel(false);
      if (offerDeadline[0] != null) offerDeadline[0].cancel(false);
      if (process != null) process.destroyForcibly();
      ACTIVE.set(false);
      c.finished.run();
    }
  }

  private static void feedback(Context context, String text) {
    if (!context.automatic) {
      notice(context.project, text);
      return;
    }
    if (!context.current.getAsBoolean()) return;
    ApplicationManager.getApplication()
        .invokeLater(
            () -> {
              if (!context.project.isDisposed()) {
                com.intellij.notification.NotificationGroupManager.getInstance()
                    .getNotificationGroup("Neb IDE")
                    .createNotification(
                        text, com.intellij.notification.NotificationType.INFORMATION)
                    .notify(context.project);
              }
            },
            ModalityState.nonModal());
  }

  static void notice(Project p, String text) {
    ApplicationManager.getApplication()
        .invokeLater(
            () -> {
              if (p == null || !p.isDisposed())
                Messages.showInfoMessage(p, text, "Neb Prepared Edit");
            },
            ModalityState.nonModal());
  }

  static final class Context {
    final java.util.function.BooleanSupplier current;
    final boolean automatic;
    String prepared;
    final long capturedAtUnixMs;
    final Runnable finished;
    final Project project;
    final Editor editor;
    final Document document;
    final VirtualFile file;
    final IdeFrame frame;
    final Window window;
    final Core.Snapshot snapshot;

    Context(
        Project p,
        Editor e,
        java.util.function.BooleanSupplier current,
        boolean automatic,
        Runnable finished) {
      this.current = current;
      this.automatic = automatic;
      this.finished = finished;
      project = p;
      editor = e;
      document = e.getDocument();
      file = FileDocumentManager.getInstance().getFile(document);
      frame = WindowManager.getInstance().getIdeFrame(p);
      window = SwingUtilities.getWindowAncestor(e.getContentComponent());
      snapshot = snapshot();
      capturedAtUnixMs = System.currentTimeMillis();
    }

    Core.Snapshot snapshot() {
      return new Core.Snapshot(
          document.getText(),
          editor.getSelectionModel().getSelectionStart(),
          editor.getSelectionModel().getSelectionEnd(),
          document.getModificationStamp());
    }

    Core.Guard guard() {
      Component focus = KeyboardFocusManager.getCurrentKeyboardFocusManager().getFocusOwner();
      Window active = KeyboardFocusManager.getCurrentKeyboardFocusManager().getActiveWindow();
      return new Core.Guard(
          editor.getEditorKind() == EditorKind.MAIN_EDITOR,
          !project.isDisposed()
              && FileEditorManager.getInstance(project).getSelectedTextEditor() == editor
              && editor.getDocument() == document,
          file != null
              && file.isValid()
              && file.isInLocalFileSystem()
              && file.getFileSystem() instanceof LocalFileSystem
              && file.isWritable()
              && document.isWritable()
              && FileDocumentManager.getInstance().getFile(document) == file,
          focus != null
              && SwingUtilities.isDescendingFrom(focus, editor.getContentComponent())
              && active == window,
          frame != null
              && WindowManager.getInstance().getIdeFrame(project) == frame
              && window != null
              && window == SwingUtilities.getWindowAncestor(editor.getContentComponent())
              && SwingUtilities.isDescendingFrom(
                  editor.getContentComponent(), frame.getComponent()),
          current.getAsBoolean()
              && !project.isDisposed()
              && !editor.isDisposed()
              && !editor.isViewer()
              && ModalityState.current().equals(ModalityState.nonModal())
              && editor.getCaretModel().getCaretCount() == 1,
          snapshot());
    }

    boolean valid() {
      try {
        Core.apply(guard(), snapshot, Long.MAX_VALUE, 0, () -> {});
        return true;
      } catch (RuntimeException e) {
        return false;
      }
    }
  }
}
