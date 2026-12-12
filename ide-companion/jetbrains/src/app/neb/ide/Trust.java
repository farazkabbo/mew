package app.neb.ide;

import com.intellij.ide.util.PropertiesComponent;
import com.intellij.openapi.project.Project;
import com.intellij.openapi.ui.Messages;
import java.io.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.concurrent.*;
import java.util.regex.*;
import javax.swing.JFileChooser;

final class Trust {
  // Empty for development packaging: a release build must set a real Apple Team ID here.
  static final String RELEASE_TEAM = "";
  static final String APP_ID = "app.mew.desktop", HELPER_ID = "app.mew.desktop.browser-host";

  record Pin(Path app, Path helper, String appHash, String helperHash) {}

  static String field(String output, String key) {
    Matcher m = Pattern.compile("(?m)^" + Pattern.quote(key) + "=(.+)$").matcher(output);
    Core.require(m.find());
    String v = m.group(1).trim();
    Core.require(!m.find());
    return v;
  }

  static String inspect(Path p, String id) throws Exception {
    command("--verify", "--strict", p.toString());
    String info = command("--display", "--verbose=4", p.toString());
    Core.require(field(info, "Identifier").equals(id));
    String hash = field(info, "CDHash");
    Core.require(hash.matches("[0-9a-f]{40,64}"));
    if (!RELEASE_TEAM.isEmpty()) Core.require(field(info, "TeamIdentifier").equals(RELEASE_TEAM));
    return hash;
  }

  static String command(String... args) throws Exception {
    String[] cmd = new String[args.length + 1];
    cmd[0] = "/usr/bin/codesign";
    System.arraycopy(args, 0, cmd, 1, args.length);
    Process p = new ProcessBuilder(cmd).redirectErrorStream(true).start();
    var task =
        new FutureTask<byte[]>(
            () -> {
              try (InputStream in = p.getInputStream()) {
                byte[] b = in.readNBytes(16385);
                Core.require(b.length <= 16384);
                return b;
              }
            });
    Thread t = new Thread(task, "Neb signature verification");
    t.setDaemon(true);
    t.start();
    try {
      Core.require(p.waitFor(3, TimeUnit.SECONDS));
      Core.require(p.exitValue() == 0);
      return new String(task.get(1, TimeUnit.SECONDS), StandardCharsets.UTF_8);
    } finally {
      p.destroyForcibly();
      task.cancel(true);
    }
  }

  static Pin resolve(Path chosen) throws Exception {
    Path app = chosen.toRealPath();
    Core.require(app.getFileName().toString().equals("Neb.app") && Files.isDirectory(app));
    Path expected = app.resolve("Contents/MacOS/neb-browser-host"), helper = expected.toRealPath();
    Core.require(
        helper.equals(expected) && Files.isRegularFile(helper) && Files.isExecutable(helper));
    return new Pin(app, helper, inspect(app, APP_ID), inspect(helper, HELPER_ID));
  }

  static Pin saved() throws Exception {
    PropertiesComponent props = PropertiesComponent.getInstance();
    String path = props.getValue("neb.ide.app");
    Core.require(path != null);
    Pin pin = resolve(Path.of(path));
    Core.require(
        pin.appHash.equals(props.getValue("neb.ide.app.hash"))
            && pin.helperHash.equals(props.getValue("neb.ide.helper.hash")));
    return pin;
  }

  static Pin select(Project project) throws Exception {
    PropertiesComponent props = PropertiesComponent.getInstance();
    String path = props.getValue("neb.ide.app");
    if (path != null) {
      Pin pin = resolve(Path.of(path));
      Core.require(
          pin.appHash.equals(props.getValue("neb.ide.app.hash"))
              && pin.helperHash.equals(props.getValue("neb.ide.helper.hash")));
      return pin;
    }
    JFileChooser chooser = new JFileChooser("/Applications");
    chooser.setDialogTitle("Select the trusted Neb.app");
    chooser.setFileSelectionMode(JFileChooser.FILES_AND_DIRECTORIES);
    if (chooser.showOpenDialog(null) != JFileChooser.APPROVE_OPTION)
      throw new IllegalArgumentException();
    Pin pin = resolve(chooser.getSelectedFile().toPath());
    String notice =
        RELEASE_TEAM.isEmpty()
            ? "DEVELOPMENT TRUST: no release publisher is configured. Only continue if you built"
                + " and trust this app. Updates require clearing the saved pin.\n"
            : "Trust this signed Neb app?\n";
    int answer =
        Messages.showYesNoDialog(
            project,
            notice
                + pin.app
                + "\nApp CDHash: "
                + pin.appHash
                + "\nHelper CDHash: "
                + pin.helperHash,
            "Trust Neb Companion",
            Messages.getWarningIcon());
    Core.require(answer == Messages.YES);
    props.setValue("neb.ide.app", pin.app.toString());
    props.setValue("neb.ide.app.hash", pin.appHash);
    props.setValue("neb.ide.helper.hash", pin.helperHash);
    return pin;
  }

  static Process launch(Pin pin) throws Exception {
    return launch(pin, false);
  }

  static Process launch(Pin pin, boolean watch) throws Exception {
    Pin current = resolve(pin.app);
    Core.require(current.equals(pin));
    return new ProcessBuilder(pin.helper.toString(), watch ? "--editor-watch" : "--editor")
        .redirectError(ProcessBuilder.Redirect.DISCARD)
        .start();
  }
}
