package app.neb.ide;

import com.intellij.ide.util.PropertiesComponent;
import com.intellij.openapi.actionSystem.AnAction;
import com.intellij.openapi.actionSystem.AnActionEvent;
import com.intellij.openapi.ui.Messages;

/** Explicitly forgets the old build pin after a Neb update. Does not trust a replacement. */
public final class ResetTrust extends AnAction {
  @Override
  public void actionPerformed(AnActionEvent event) {
    AutomaticEditing.get().stop();
    PropertiesComponent.getInstance().setValue(AutomaticEditing.ENABLED, false);
    PropertiesComponent props = PropertiesComponent.getInstance();
    for (String key : new String[] {"neb.ide.app", "neb.ide.app.hash", "neb.ide.helper.hash"}) {
      props.unsetValue(key);
    }
    Messages.showInfoMessage(
        event.getProject(),
        "Saved Neb trust removed. The next Apply command will ask you to select and verify Neb.app"
            + " again.",
        "Neb Companion");
  }
}
