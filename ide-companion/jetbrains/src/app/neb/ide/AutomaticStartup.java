package app.neb.ide;

import com.intellij.openapi.project.Project;
import com.intellij.openapi.startup.StartupActivity;

/** Startup loads no source and opens no trust UI; opt-in state alone starts the waiter. */
public final class AutomaticStartup implements StartupActivity.DumbAware {
  @Override
  public void runActivity(Project project) {
    AutomaticEditing.get().startIfEnabled();
  }
}
