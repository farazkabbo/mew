package app.neb.ide;

import java.io.*;
import java.util.*;

public final class WatchProtocolTest {
  static int checks;
  static final String ID = "00000000-0000-4000-8000-000000000001";

  static void ok(boolean value) {
    checks++;
    if (!value) throw new AssertionError();
  }

  static String run(Map<String, Object> reply, String after) throws Exception {
    var input = new ByteArrayOutputStream();
    Wire.write(input, reply);
    var request = new ByteArrayOutputStream();
    String result =
        WatchProtocol.waitForEdit(
            new ByteArrayInputStream(input.toByteArray()), request, 123, after);
    ok(
        Wire.read(new ByteArrayInputStream(request.toByteArray()))
            .equals(Map.of("type", "watch", "version", 1L, "idePid", 123L, "after", after)));
    return result;
  }

  public static void main(String[] args) throws Exception {
    ok(
        ID.equals(
            run(Map.of("type", "availability", "version", 1L, "available", 1L, "edit", ID), "")));
    ok(run(Map.of("type", "availability", "version", 1L, "available", 0L, "edit", ""), "") == null);
    for (Map<String, Object> bad :
        List.<Map<String, Object>>of(
            Map.of("type", "availability", "version", 1L, "available", 2L, "edit", ID),
            Map.of("type", "availability", "version", 2L, "available", 1L, "edit", ID),
            Map.of("type", "commit", "version", 1L, "available", 1L, "edit", ID),
            Map.of("type", "availability", "version", 1L, "available", 1L, "edit", "bad"),
            Map.of("type", "availability", "version", 1L, "available", 0L, "edit", ID),
            Map.of(
                "type",
                "availability",
                "version",
                1L,
                "available",
                1L,
                "edit",
                ID,
                "text",
                "not allowed"))) {
      try {
        run(bad, "");
        throw new AssertionError();
      } catch (IllegalArgumentException expected) {
        checks++;
      }
    }
    try {
      run(Map.of("type", "availability", "version", 1L, "available", 1L, "edit", ID), ID);
      throw new AssertionError();
    } catch (IllegalArgumentException expected) {
      checks++;
    }
    System.out.println("Metadata watch checks passed: " + checks);
  }
}
