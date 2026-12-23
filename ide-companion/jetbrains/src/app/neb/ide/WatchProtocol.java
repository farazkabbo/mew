package app.neb.ide;

import java.io.*;
import java.util.Map;

/** Metadata availability never supplies mutation authority. Seen IDs are not retried. */
final class WatchProtocol {
  static String waitForEdit(InputStream input, OutputStream output, long pid, String after)
      throws IOException {
    if (!after.isEmpty()) Transaction.uuid(after);
    Wire.write(output, Map.of("type", "watch", "version", 1L, "idePid", pid, "after", after));
    var response = Wire.read(input);
    Wire.exact(response, "type", "version", "available", "edit");
    Core.require(
        "availability".equals(response.get("type")) && Wire.number(response, "version") == 1);
    long available = Wire.number(response, "available");
    String id = Wire.string(response, "edit");
    Core.require(available == 0 || available == 1);
    if (available == 0) {
      Core.require(id.isEmpty());
      return null;
    }
    Transaction.uuid(id);
    Core.require(!id.equals(after));
    return id;
  }
}
