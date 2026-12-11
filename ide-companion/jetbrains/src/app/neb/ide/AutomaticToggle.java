package app.neb.ide;

import com.intellij.ide.util.PropertiesComponent;
import com.intellij.openapi.actionSystem.*;

public final class AutomaticToggle extends ToggleAction {
  @Override
  public ActionUpdateThread getActionUpdateThread() {
    return ActionUpdateThread.EDT;
  }

  @Override
  public boolean isSelected(AnActionEvent event) {
    return PropertiesComponent.getInstance().getBoolean(AutomaticEditing.ENABLED, false);
  }

  @Override
  public void setSelected(AnActionEvent event, boolean selected) {
    AutomaticEditing.get().stop();
    PropertiesComponent.getInstance().setValue(AutomaticEditing.ENABLED, false);
    try {
      if (selected) Trust.select(event.getProject());
      PropertiesComponent.getInstance().setValue(AutomaticEditing.ENABLED, selected);
      if (selected) AutomaticEditing.get().startIfEnabled();
    } catch (Exception ignored) {
      ApplyPreparedEdit.notice(
          event.getProject(), "Automatic editing remains off because Neb was not trusted.");
    }
  }
}
