package app.neb.ide;

import com.intellij.openapi.Disposable;
import com.intellij.openapi.application.*;
import com.intellij.openapi.editor.*;
import com.intellij.openapi.editor.event.*;
import com.intellij.openapi.fileEditor.*;
import com.intellij.openapi.project.ProjectManager;
import com.intellij.openapi.util.Disposer;
import java.awt.*;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.function.BooleanSupplier;
import javax.swing.SwingUtilities;

/** A source lease captured before availability, invalidated even by switch-away-and-back. */
final class AutomaticSource implements AutoCloseable {
  final ApplyPreparedEdit.Context context;
  private final Disposable lifetime;
  private final AtomicBoolean fresh;
  private final AtomicBoolean closed = new AtomicBoolean();

  private AutomaticSource(
      ApplyPreparedEdit.Context context, Disposable lifetime, AtomicBoolean fresh) {
    this.context = context;
    this.lifetime = lifetime;
    this.fresh = fresh;
  }

  static AutomaticSource capture(BooleanSupplier current, Runnable finished) {
    Component focus = KeyboardFocusManager.getCurrentKeyboardFocusManager().getFocusOwner();
    if (focus == null || !current.getAsBoolean()) return null;
    for (var project : ProjectManager.getInstance().getOpenProjects()) {
      if (project.isDisposed()) continue;
      Editor editor = FileEditorManager.getInstance(project).getSelectedTextEditor();
      if (editor == null
          || editor.getEditorKind() != EditorKind.MAIN_EDITOR
          || !SwingUtilities.isDescendingFrom(focus, editor.getContentComponent())) continue;
      Disposable lifetime = Disposer.newDisposable("Neb automatic source lease");
      Disposer.register(AutomaticEditing.get(), lifetime);
      boolean kept = false;
      try {
        AtomicBoolean fresh = new AtomicBoolean(true);
        AutomaticSource[] source = {null};
        var context =
            new ApplyPreparedEdit.Context(
                project,
                editor,
                () -> fresh.get() && current.getAsBoolean(),
                true,
                () -> {
                  finished.run();
                  if (source[0] != null) source[0].close();
                });
        source[0] = new AutomaticSource(context, lifetime, fresh);
        if (!context.valid()) {
          source[0].close();
          return null;
        }
        project
            .getMessageBus()
            .connect(lifetime)
            .subscribe(
                FileEditorManagerListener.FILE_EDITOR_MANAGER,
                new FileEditorManagerListener() {
                  @Override
                  public void selectionChanged(FileEditorManagerEvent event) {
                    fresh.set(false);
                  }
                });
        editor
            .getDocument()
            .addDocumentListener(
                new DocumentListener() {
                  @Override
                  public void beforeDocumentChange(DocumentEvent event) {
                    fresh.set(false);
                  }
                },
                lifetime);
        editor
            .getSelectionModel()
            .addSelectionListener(
                new SelectionListener() {
                  @Override
                  public void selectionChanged(SelectionEvent event) {
                    fresh.set(false);
                  }
                },
                lifetime);
        editor
            .getCaretModel()
            .addCaretListener(
                new CaretListener() {
                  @Override
                  public void caretPositionChanged(CaretEvent event) {
                    fresh.set(false);
                  }

                  @Override
                  public void caretAdded(CaretEvent event) {
                    fresh.set(false);
                  }

                  @Override
                  public void caretRemoved(CaretEvent event) {
                    fresh.set(false);
                  }
                },
                lifetime);
        kept = true;
        return source[0];
      } finally {
        if (!kept && !Disposer.isDisposed(lifetime)) Disposer.dispose(lifetime);
      }
    }
    return null;
  }

  @Override
  public void close() {
    fresh.set(false);
    if (closed.compareAndSet(false, true))
      ApplicationManager.getApplication()
          .invokeLater(
              () -> {
                if (!Disposer.isDisposed(lifetime)) Disposer.dispose(lifetime);
              },
              ModalityState.any());
  }
}
